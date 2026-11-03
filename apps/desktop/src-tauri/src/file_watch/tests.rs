//! 文件监听：事件到信号的对应（含丢事件、根目录变化、报错与说不出路径的事件），以及在临时目录上经真实
//! FSEvents 的监听跟随当前 Workspace、重新开始时要求重新同步、停止后不再发信号。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use durio_protocol::app::{
    DirectoryState, FileWatchEvent, ResyncCause, WatchState, Workspace, WorkspaceView,
};
use notify::event::{CreateKind, EventKind, Flag, ModifyKind, RenameMode};

use super::*;
use crate::run_manager::UiEvent;

const ROOT: &str = "/projects/ws";

fn event(kind: EventKind, paths: &[&str]) -> notify::Event {
    let mut event = notify::Event::new(kind);
    for path in paths {
        event = event.add_path(PathBuf::from(path));
    }
    event
}

fn resync(cause: ResyncCause) -> FileWatchEvent {
    FileWatchEvent::Resync {
        workspace_id: "w1".to_owned(),
        cause,
    }
}

#[test]
fn changed_paths_are_passed_on_as_paths_to_check() {
    let signal = signal(
        "w1",
        Ok(event(
            EventKind::Create(CreateKind::File),
            &["/projects/ws/a.md", "/projects/ws/src"],
        )),
    );

    assert_eq!(
        signal,
        FileWatchEvent::Changed {
            workspace_id: "w1".to_owned(),
            paths: vec![
                "/projects/ws/a.md".to_owned(),
                "/projects/ws/src".to_owned()
            ],
        }
    );
}

#[test]
fn dropped_events_require_a_full_resync() {
    let dropped = event(EventKind::Other, &["/projects/ws"])
        .set_flag(Flag::Rescan)
        .set_info("rescan: kernel dropped");

    assert_eq!(
        signal("w1", Ok(dropped)),
        resync(ResyncCause::Dropped {
            detail: "rescan: kernel dropped".to_owned()
        })
    );
    // 没有附带原因的丢事件同样要求重扫。
    let bare = event(EventKind::Other, &[]).set_flag(Flag::Rescan);
    assert!(matches!(
        signal("w1", Ok(bare)),
        FileWatchEvent::Resync {
            cause: ResyncCause::Dropped { .. },
            ..
        }
    ));
}

#[test]
fn a_change_to_the_workspace_root_itself_requires_a_full_resync() {
    let moved = event(
        EventKind::Modify(ModifyKind::Name(RenameMode::From)),
        &[ROOT],
    )
    .set_info("root changed");

    assert_eq!(signal("w1", Ok(moved)), resync(ResyncCause::RootChanged));
}

#[test]
fn errors_and_events_without_paths_require_a_full_resync() {
    let failed = signal("w1", Err(notify::Error::generic("stream stopped")));
    assert!(
        matches!(&failed, FileWatchEvent::Resync { cause: ResyncCause::Failed { detail }, .. } if detail.contains("stream stopped")),
        "{failed:?}"
    );

    let vague = signal("w1", Ok(event(EventKind::Any, &[])));
    assert!(
        matches!(
            vague,
            FileWatchEvent::Resync {
                cause: ResyncCause::Failed { .. },
                ..
            }
        ),
        "an event that names no path cannot tell which files to check: {vague:?}"
    );
}

// —— 真实 FSEvents ——

type Seen = Arc<Mutex<Vec<FileWatchEvent>>>;

fn watcher() -> (FileWatch, Seen) {
    let seen: Seen = Arc::default();
    let sink = seen.clone();
    let watch = FileWatch::new(Arc::new(move |event: UiEvent| {
        if let UiEvent::FileWatch(signal) = event {
            sink.lock().unwrap().push(signal);
        }
    }));
    (watch, seen)
}

fn view(id: &str, root: &Path, directory: DirectoryState) -> WorkspaceView {
    WorkspaceView {
        workspace: Workspace {
            id: id.to_owned(),
            project_id: "p".to_owned(),
            root_path: root.to_str().unwrap().to_owned(),
            registered_at: 0,
        },
        directory,
    }
}

fn available(id: &str, root: &Path) -> WorkspaceView {
    view(id, root, DirectoryState::Available { empty: false })
}

/// 等到 `until` 成立（最多 10 秒），返回此刻收到的全部信号。
fn wait(seen: &Seen, until: impl Fn(&[FileWatchEvent]) -> bool) -> Vec<FileWatchEvent> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let now = seen.lock().unwrap().clone();
        if until(&now) || Instant::now() > deadline {
            return now;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn names(event: &FileWatchEvent, path: &Path) -> bool {
    let path = path.to_str().unwrap();
    matches!(event, FileWatchEvent::Changed { paths, .. } if paths.iter().any(|p| p == path))
}

#[test]
fn watching_starts_with_a_resync_and_then_reports_changed_paths_in_the_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (watch, seen) = watcher();

    let state = watch.follow(Some(&available("w1", &root)));

    assert_eq!(
        state,
        WatchState::Watching {
            workspace_id: "w1".to_owned()
        }
    );
    assert_eq!(
        seen.lock().unwrap().first(),
        Some(&resync(ResyncCause::Started)),
        "changes before watching started were not observed"
    );
    let file = root.join("notes.md");
    std::fs::write(&file, b"changed outside\n").unwrap();
    let events = wait(&seen, |events| events.iter().any(|e| names(e, &file)));
    assert!(
        events.iter().any(|e| names(e, &file)),
        "the change reaches the UI as a path to check: {events:?}"
    );
}

#[test]
fn following_the_same_workspace_again_does_not_restart_and_switching_restarts_with_a_resync() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (watch, seen) = watcher();
    let first_root = first.path().canonicalize().unwrap();
    let second_root = second.path().canonicalize().unwrap();

    watch.follow(Some(&available("w1", &first_root)));
    watch.follow(Some(&available("w1", &first_root)));
    let state = watch.follow(Some(&available("w2", &second_root)));

    assert_eq!(
        state,
        WatchState::Watching {
            workspace_id: "w2".to_owned()
        }
    );
    let resyncs: Vec<_> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, FileWatchEvent::Resync { .. }))
        .cloned()
        .collect();
    assert_eq!(
        resyncs,
        vec![
            resync(ResyncCause::Started),
            FileWatchEvent::Resync {
                workspace_id: "w2".to_owned(),
                cause: ResyncCause::Started
            }
        ]
    );
    // 换走之后，原来的目录不再发信号。
    let old = first_root.join("old.md");
    std::fs::write(&old, b"x").unwrap();
    let new = second_root.join("new.md");
    std::fs::write(&new, b"x").unwrap();
    let events = wait(&seen, |events| events.iter().any(|e| names(e, &new)));
    assert!(events.iter().any(|e| names(e, &new)), "{events:?}");
    assert!(!events.iter().any(|e| names(e, &old)), "{events:?}");
}

#[test]
fn without_a_usable_workspace_nothing_is_watched() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (watch, seen) = watcher();
    watch.follow(Some(&available("w1", &root)));

    let unavailable = view(
        "w1",
        &root,
        DirectoryState::Unavailable {
            problem: durio_protocol::app::DirectoryProblem::Missing {
                detail: "gone".to_owned(),
            },
        },
    );
    assert_eq!(watch.follow(Some(&unavailable)), WatchState::NotWatching);
    assert_eq!(watch.follow(None), WatchState::NotWatching);

    let before = seen.lock().unwrap().len();
    let file = root.join("late.md");
    std::fs::write(&file, b"x").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let after = seen.lock().unwrap().clone();
    assert!(
        !after.iter().any(|e| names(e, &file)),
        "a stopped watch sends nothing: {:?}",
        &after[before..]
    );
}

#[test]
fn a_watch_that_cannot_be_set_up_is_reported_as_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().canonicalize().unwrap().join("not-there");
    let (watch, seen) = watcher();

    let state = watch.follow(Some(&available("w1", &gone)));

    assert!(
        matches!(&state, WatchState::Unavailable { workspace_id, .. } if workspace_id == "w1"),
        "{state:?}"
    );
    assert_eq!(seen.lock().unwrap().clone(), vec![]);
}
