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
fn git_metadata_events_reach_a_subdirectory_and_a_linked_worktree() {
    use crate::test_support::git::GitFixture;
    let repo = GitFixture::new();
    repo.write("src/a", "base");
    repo.commit();
    let linked = repo.area.path().join("linked");
    repo.git(&["worktree", "add", "-b", "linked", linked.to_str().unwrap()]);
    for (index, root) in [repo.root.join("src"), linked].iter().enumerate() {
        let (watch, seen) = watcher();
        assert!(matches!(
            watch.follow(Some(&available("w1", root))),
            WatchState::Watching { .. }
        ));
        let branch = format!("metadata-event-{index}");
        repo.git(&["branch", &branch]);
        let reference = repo
            .root
            .join(".git/refs/heads")
            .join(&branch)
            .canonicalize()
            .unwrap();
        let events = wait(&seen, |events| {
            events.iter().any(|event| names(event, &reference))
        });
        assert!(
            events.iter().any(|event| names(event, &reference)),
            "external Git metadata must reach this Workspace: {events:?}"
        );
    }
}

#[tokio::test]
async fn initializing_a_linked_worktree_rebinds_metadata_on_the_next_status_refresh() {
    use crate::test_support::git::GitFixture;
    use durio_protocol::{app::OpenWorkspace, git::GitTreeStatus};
    let repo = GitFixture::new();
    repo.write("a", "base");
    repo.commit();
    let plain = repo.area.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(plain.clone())) }).await
    else {
        panic!("the empty Workspace opens");
    };
    let (watch, seen) = watcher();
    watch.watch_project(&workbench, None).unwrap();
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
        GitTreeStatus::NotRepository { .. }
    ));
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "initialized",
        plain.to_str().unwrap(),
    ]);
    let marker = plain.join(".git").canonicalize().unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|event| names(event, &marker))
    });
    assert!(
        events.iter().any(|event| names(event, &marker)),
        "creating .git triggers status refresh"
    );
    let before = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            matches!(
                event,
                FileWatchEvent::Resync {
                    cause: ResyncCause::Started,
                    ..
                }
            )
        })
        .count();
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    let after = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            matches!(
                event,
                FileWatchEvent::Resync {
                    cause: ResyncCause::Started,
                    ..
                }
            )
        })
        .count();
    assert_eq!(
        after,
        before + 1,
        "binding new metadata requests a read after the watcher is in place"
    );
    repo.git(&["branch", "after-initialization"]);
    let reference = repo
        .root
        .join(".git/refs/heads/after-initialization")
        .canonicalize()
        .unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|event| names(event, &reference))
    });
    assert!(
        events.iter().any(|event| names(event, &reference)),
        "newly discovered commonDir is watched"
    );
}

#[tokio::test]
async fn malformed_git_metadata_does_not_drop_the_workspace_file_watch() {
    use crate::test_support::git::GitFixture;
    use durio_protocol::{app::OpenWorkspace, git::GitTreeStatus};
    let repo = GitFixture::new();
    let (watch, seen) = watcher();
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(repo.root.clone())) }).await
    else {
        panic!("repository opens");
    };
    watch.watch_project(&workbench, None).unwrap();
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    let config = std::fs::read(repo.root.join(".git/config")).unwrap();
    std::fs::write(repo.root.join(".git/config"), b"invalid [ config").unwrap();
    assert!(
        matches!(crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(), GitTreeStatus::Failed { detail } if detail.contains("监听不可用"))
    );
    let file = repo.root.join("still-watched");
    std::fs::write(&file, "file editing still works").unwrap();
    let file = file.canonicalize().unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|event| names(event, &file))
    });
    assert!(
        events.iter().any(|event| names(event, &file)),
        "Git failure must not disable file watching"
    );
    std::fs::write(repo.root.join(".git/config"), config).unwrap();
    assert!(
        matches!(
            crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
            GitTreeStatus::Ready { .. }
        ),
        "repairing metadata clears the failure"
    );
}

#[tokio::test]
async fn replacing_a_linked_git_pointer_removes_obsolete_external_metadata_watches() {
    use crate::test_support::git::GitFixture;
    use durio_protocol::{app::OpenWorkspace, git::GitTreeStatus};
    let repo = GitFixture::new();
    repo.write("a", "base");
    repo.commit();
    let linked = repo.area.path().join("linked");
    repo.git(&["worktree", "add", "-b", "linked", linked.to_str().unwrap()]);
    let workbench = repo.workbench();
    let OpenWorkspace::Opened { view, .. } =
        workbench.open(async { Ok(Some(linked.clone())) }).await
    else {
        panic!("linked Workspace opens");
    };
    let (watch, seen) = watcher();
    watch.watch_project(&workbench, None).unwrap();
    crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap();
    std::fs::remove_file(linked.join(".git")).unwrap();
    repo.git_at(&linked, &["init", "-b", "independent"]);
    let before = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            matches!(
                event,
                FileWatchEvent::Resync {
                    cause: ResyncCause::Started,
                    ..
                }
            )
        })
        .count();
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    let after = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|event| {
            matches!(
                event,
                FileWatchEvent::Resync {
                    cause: ResyncCause::Started,
                    ..
                }
            )
        })
        .count();
    assert_eq!(
        after,
        before + 1,
        "removing obsolete metadata also closes the read-before-bind gap"
    );
    assert!(
        matches!(
            crate::git_read::refresh_workspace(&workbench, &watch, &view.workspace.id).unwrap(),
            GitTreeStatus::Ready { .. }
        ),
        "a subsequent refresh must not try to remove an already removed metadata watch"
    );
    seen.lock().unwrap().clear();
    repo.git(&["branch", "obsolete-common-witness"]);
    let old = repo
        .root
        .join(".git/refs/heads/obsolete-common-witness")
        .canonicalize()
        .unwrap();
    let current = linked.join(".git/current-metadata-witness");
    std::fs::write(&current, "current").unwrap();
    let current = current.canonicalize().unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|event| names(event, &current))
    });
    assert!(
        events.iter().any(|event| names(event, &current)),
        "current repository metadata remains observed"
    );
    assert!(
        !events.iter().any(|event| names(event, &old)),
        "the former Repository no longer refreshes this Workspace"
    );
}

#[test]
fn following_the_same_workspace_again_does_not_restart_and_switching_restarts_with_a_resync() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (watch, seen) = watcher();
    let first_root = first.path().canonicalize().unwrap();
    let second_root = second.path().canonicalize().unwrap();
    let started = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    FileWatchEvent::Resync {
                        cause: ResyncCause::Started,
                        ..
                    }
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    };

    watch.follow(Some(&available("w1", &first_root)));
    watch.follow(Some(&available("w1", &first_root)));
    assert_eq!(
        started(),
        vec![resync(ResyncCause::Started)],
        "following the same Workspace and root keeps the existing watch"
    );
    // A root change must restart even if the Workspace identity stays the same.
    watch.follow(Some(&available("w1", &second_root)));
    assert_eq!(
        started().len(),
        2,
        "a different root restarts the same Workspace watch"
    );
    let state = watch.follow(Some(&available("w2", &second_root)));

    assert_eq!(
        state,
        WatchState::Watching {
            workspace_id: "w2".to_owned()
        }
    );
    assert_eq!(
        started(),
        vec![
            resync(ResyncCause::Started),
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

#[tokio::test]
async fn reopening_a_replaced_directory_watches_its_new_workspace_identity_at_the_same_path() {
    use crate::data_area::AppDataArea;
    use crate::store::CoreStore;
    use crate::workspace::{ProtectedDirs, Workbench};
    use durio_protocol::app::OpenWorkspace;

    let base = tempfile::tempdir().unwrap();
    let base = base.path().canonicalize().unwrap();
    let root = base.join("projects/ws");
    let home = base.join("home");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let area = Arc::new(AppDataArea::acquire(&base.join("data")).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Workbench::new(store, ProtectedDirs::new(&home, area.root()));
    let OpenWorkspace::Opened { view: first, .. } =
        workbench.open(async { Ok(Some(root.clone())) }).await
    else {
        panic!("the original directory opens");
    };
    let (watch, seen) = watcher();
    watch.follow(Some(&first));

    std::fs::rename(&root, base.join("projects/retired")).unwrap();
    std::fs::create_dir(&root).unwrap();
    let OpenWorkspace::Opened {
        view: next,
        reused: false,
        ..
    } = workbench.open(async { Ok(Some(root.clone())) }).await
    else {
        panic!("the replacement directory opens as a new Workspace");
    };
    assert_ne!(next.workspace.id, first.workspace.id);
    assert_eq!(next.workspace.root_path, first.workspace.root_path);
    let current = workbench.current().unwrap();
    assert_eq!(
        watch.follow(current.as_ref()),
        WatchState::Watching {
            workspace_id: next.workspace.id.clone()
        }
    );
    assert!(
        seen.lock().unwrap().contains(&FileWatchEvent::Resync {
            workspace_id: next.workspace.id.clone(),
            cause: ResyncCause::Started,
        }),
        "a new identity at the same path starts a fresh watch and requests resync"
    );

    let file = root.join("new.md");
    std::fs::write(&file, b"changed after replacement\n").unwrap();
    let belongs_to_new_workspace = |event: &FileWatchEvent| {
        names(event, &file)
            && matches!(event, FileWatchEvent::Changed { workspace_id, .. } if workspace_id == &next.workspace.id)
    };
    let events = wait(&seen, |events| events.iter().any(belongs_to_new_workspace));
    assert!(
        events.iter().any(belongs_to_new_workspace),
        "changes in the replacement reach the current Workspace: {events:?}"
    );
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

fn names_for(event: &FileWatchEvent, workspace_id: &str, path: &Path) -> bool {
    let path = path.to_str().unwrap();
    matches!(
        event,
        FileWatchEvent::Changed { workspace_id: id, paths }
            if id == workspace_id && paths.iter().any(|p| p == path)
    )
}

#[test]
fn follow_project_watches_multiple_roots_simultaneously_with_accurate_workspace_ids() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let root_a = first.path().canonicalize().unwrap();
    let root_b = second.path().canonicalize().unwrap();
    let (watch, seen) = watcher();

    let views = vec![available("w-a", &root_a), available("w-b", &root_b)];
    let states = watch.follow_project(&views);
    assert_eq!(
        states,
        vec![
            durio_protocol::app::WorkspaceWatchState {
                workspace_id: "w-a".to_owned(),
                state: WatchState::Watching {
                    workspace_id: "w-a".to_owned(),
                },
            },
            durio_protocol::app::WorkspaceWatchState {
                workspace_id: "w-b".to_owned(),
                state: WatchState::Watching {
                    workspace_id: "w-b".to_owned(),
                },
            },
        ]
    );
    let started_count = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    FileWatchEvent::Resync {
                        cause: ResyncCause::Started,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(
        started_count(),
        2,
        "each newly watched root emits its own Started resync"
    );

    // 重复跟进同一组根不会重启任一监听器。
    let repeat = watch.follow_project(&views);
    assert_eq!(repeat, states);
    assert_eq!(
        started_count(),
        2,
        "unchanged roots must not restart or emit extra Started resyncs"
    );

    let file_a = root_a.join("index.ts");
    let file_b = root_b.join("index.ts");
    std::fs::write(&file_a, b"root a\n").unwrap();
    std::fs::write(&file_b, b"root b\n").unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|e| names_for(e, "w-a", &file_a))
            && events.iter().any(|e| names_for(e, "w-b", &file_b))
    });
    assert!(
        events.iter().any(|e| names_for(e, "w-a", &file_a)),
        "root A events carry w-a: {events:?}"
    );
    assert!(
        events.iter().any(|e| names_for(e, "w-b", &file_b)),
        "root B events carry w-b: {events:?}"
    );
    assert!(
        !events.iter().any(|e| names_for(e, "w-b", &file_a)),
        "root A file must never be attributed to w-b: {events:?}"
    );
    assert!(
        !events.iter().any(|e| names_for(e, "w-a", &file_b)),
        "root B file must never be attributed to w-a: {events:?}"
    );
}

#[tokio::test]
async fn watch_project_watches_available_roots_and_isolates_failing_or_unavailable_siblings() {
    use crate::data_area::AppDataArea;
    use crate::store::CoreStore;
    use crate::workspace::{ProtectedDirs, Workbench};
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};

    let base = tempfile::tempdir().unwrap();
    let base = base.path().canonicalize().unwrap();
    let home = base.join("home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let root_a = base.join("projects/alpha");
    let root_b = base.join("projects/beta");
    let root_c = base.join("projects/gamma");
    std::fs::create_dir_all(&root_a).unwrap();
    std::fs::create_dir_all(&root_b).unwrap();
    std::fs::create_dir_all(&root_c).unwrap();
    let area = Arc::new(AppDataArea::acquire(&base.join("data")).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Workbench::new(store, ProtectedDirs::new(&home, area.root()));

    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("alpha opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("beta adds");
    };
    let AddWorkspace::Added { view: ws_c, .. } = workbench
        .add_workspace(&project.id, async { Ok(Some(root_c.clone())) })
        .await
    else {
        panic!("gamma adds");
    };

    // 让 gamma 在磁盘上不可用（被移走）。
    std::fs::remove_dir(&root_c).unwrap();
    let (watch, seen) = watcher();
    let project_state = watch
        .watch_project(&workbench, Some(&project.id))
        .expect("watch_project succeeds");
    assert_eq!(
        project_state.project_id.as_deref(),
        Some(project.id.as_str())
    );
    assert_eq!(project_state.workspaces.len(), 3);
    assert_eq!(
        project_state.workspaces[0].state,
        WatchState::Watching {
            workspace_id: ws_a.workspace.id.clone(),
        }
    );
    assert_eq!(
        project_state.workspaces[1].state,
        WatchState::Watching {
            workspace_id: ws_b.workspace.id.clone(),
        }
    );
    assert_eq!(project_state.workspaces[2].workspace_id, ws_c.workspace.id);
    assert_eq!(project_state.workspaces[2].state, WatchState::NotWatching);

    // 单个根建监听失败（路径不存在）时，同项目另一根仍保持正常监听。
    let missing = base.join("projects/never-existed");
    let mixed = watch.follow_project(&[
        available(&ws_a.workspace.id, &missing),
        available(&ws_b.workspace.id, &root_b),
    ]);
    assert!(
        matches!(&mixed[0].state, WatchState::Unavailable { workspace_id, .. } if workspace_id == &ws_a.workspace.id),
        "broken root reports Unavailable: {mixed:?}"
    );
    assert_eq!(
        mixed[1].state,
        WatchState::Watching {
            workspace_id: ws_b.workspace.id.clone(),
        }
    );
    let witness = root_b.join("sibling-still-alive.txt");
    std::fs::write(&witness, b"alive\n").unwrap();
    let events = wait(&seen, |events| {
        events
            .iter()
            .any(|e| names_for(e, &ws_b.workspace.id, &witness))
    });
    assert!(
        events
            .iter()
            .any(|e| names_for(e, &ws_b.workspace.id, &witness)),
        "sibling root keeps receiving events despite peer watch failure: {events:?}"
    );
}

#[test]
fn unloading_one_linked_worktree_preserves_the_shared_git_metadata_watch_for_the_other() {
    use crate::test_support::git::GitFixture;

    let repo = GitFixture::new();
    repo.write("a.txt", "base\n");
    repo.commit();
    let wt1 = repo.area.path().join("wt-1");
    let wt2 = repo.area.path().join("wt-2");
    repo.git(&["worktree", "add", "-b", "branch-1", wt1.to_str().unwrap()]);
    repo.git(&["worktree", "add", "-b", "branch-2", wt2.to_str().unwrap()]);
    let wt1 = wt1.canonicalize().unwrap();
    let wt2 = wt2.canonicalize().unwrap();

    let (watch, seen) = watcher();
    let both = watch.follow_project(&[available("w-wt1", &wt1), available("w-wt2", &wt2)]);
    assert_eq!(
        both.iter().map(|s| &s.state).collect::<Vec<_>>(),
        vec![
            &WatchState::Watching {
                workspace_id: "w-wt1".to_owned(),
            },
            &WatchState::Watching {
                workspace_id: "w-wt2".to_owned(),
            },
        ]
    );

    // 两个 worktree 共享同一 common .git：先确认两边都收到元数据事件。
    repo.git(&["branch", "shared-before-unload"]);
    let before_ref = repo
        .root
        .join(".git/refs/heads/shared-before-unload")
        .canonicalize()
        .unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|e| names_for(e, "w-wt1", &before_ref))
            && events.iter().any(|e| names_for(e, "w-wt2", &before_ref))
    });
    assert!(
        events.iter().any(|e| names_for(e, "w-wt1", &before_ref))
            && events.iter().any(|e| names_for(e, "w-wt2", &before_ref)),
        "both worktrees receive shared .git metadata events: {events:?}"
    );

    // 卸载 wt-1（只保留 wt-2）；共享 .git 的元数据监听对 wt-2 必须不受任何影响。
    let remaining = watch.follow_project(&[available("w-wt2", &wt2)]);
    assert_eq!(
        remaining,
        vec![durio_protocol::app::WorkspaceWatchState {
            workspace_id: "w-wt2".to_owned(),
            state: WatchState::Watching {
                workspace_id: "w-wt2".to_owned(),
            },
        }]
    );
    seen.lock().unwrap().clear();

    repo.git(&["branch", "shared-after-unload"]);
    let after_ref = repo
        .root
        .join(".git/refs/heads/shared-after-unload")
        .canonicalize()
        .unwrap();
    let after = wait(&seen, |events| {
        events.iter().any(|e| names_for(e, "w-wt2", &after_ref))
    });
    assert!(
        after.iter().any(|e| names_for(e, "w-wt2", &after_ref)),
        "wt-2 must keep receiving shared .git events after wt-1 is unloaded: {after:?}"
    );
    assert!(
        !after.iter().any(|e| matches!(
            e,
            FileWatchEvent::Changed { workspace_id, .. } | FileWatchEvent::Resync { workspace_id, .. }
                if workspace_id == "w-wt1"
        )),
        "unloaded wt-1 must emit no further events: {after:?}"
    );
}

#[test]
fn refresh_git_metadata_for_and_set_external_git_for_only_update_target_workspace() {
    use crate::test_support::git::GitFixture;

    let repo = GitFixture::new();
    repo.write("a.txt", "base\n");
    repo.commit();
    let plain_a = repo.area.path().join("plain-a");
    let plain_b = repo.area.path().join("plain-b");
    std::fs::create_dir(&plain_a).unwrap();
    std::fs::create_dir(&plain_b).unwrap();
    let plain_a = plain_a.canonicalize().unwrap();
    let plain_b = plain_b.canonicalize().unwrap();

    let (watch, seen) = watcher();
    watch.follow_project(&[available("w-a", &plain_a), available("w-b", &plain_b)]);
    seen.lock().unwrap().clear();

    // 把 plain-a 绑定成 linked worktree，并仅刷新 w-a 的外部 Git 元数据监听。
    repo.git(&["worktree", "add", "-b", "wt-a", plain_a.to_str().unwrap()]);
    assert_eq!(
        watch.refresh_git_metadata_for("w-a", &plain_a),
        WatchState::Watching {
            workspace_id: "w-a".to_owned(),
        }
    );
    assert!(
        seen.lock().unwrap().iter().any(|e| matches!(
            e,
            FileWatchEvent::Resync {
                workspace_id,
                cause: ResyncCause::Started
            } if workspace_id == "w-a"
        )),
        "binding new metadata emits Started resync for w-a"
    );
    assert!(
        !seen.lock().unwrap().iter().any(|e| matches!(
            e,
            FileWatchEvent::Resync { workspace_id, .. } if workspace_id == "w-b"
        )),
        "sibling w-b must not be disturbed when refreshing w-a"
    );

    // 未监听的 workspace_id 或 root 不匹配时必须返回 NotWatching，且绝不泄漏新监听器或发射事件。
    let unwatched_dir = repo.area.path().join("unwatched");
    std::fs::create_dir(&unwatched_dir).unwrap();
    let unwatched_dir = unwatched_dir.canonicalize().unwrap();
    seen.lock().unwrap().clear();
    assert_eq!(
        watch.refresh_git_metadata_for("w-unwatched", &unwatched_dir),
        WatchState::NotWatching
    );
    assert_eq!(
        watch.refresh_git_metadata_for("w-a", &plain_b),
        WatchState::NotWatching
    );
    let probe = unwatched_dir.join("probe.txt");
    std::fs::write(&probe, b"must not watch\n").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    let leaked: Vec<_> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|e| match e {
            FileWatchEvent::Changed {
                workspace_id,
                paths,
            } => {
                workspace_id == "w-unwatched"
                    || paths
                        .iter()
                        .any(|p| p.starts_with(unwatched_dir.to_str().unwrap()))
            }
            FileWatchEvent::Resync { workspace_id, .. } => {
                workspace_id == "w-unwatched" || workspace_id == "w-a"
            }
        })
        .cloned()
        .collect();
    assert!(
        leaked.is_empty(),
        "unwatched or mismatched refresh_git_metadata_for must not spawn a watcher or resync: {leaked:?}"
    );

    // 用 set_external_git_for 清除 w-a 的外部监听；未监听的 w-unknown 返回 NotWatching；w-b 照常收到事件。
    assert_eq!(
        watch.set_external_git_for("w-unknown", None),
        WatchState::NotWatching
    );
    assert_eq!(
        watch.set_external_git_for("w-a", None),
        WatchState::Watching {
            workspace_id: "w-a".to_owned(),
        }
    );
    let sibling_file = plain_b.join("untouched.txt");
    std::fs::write(&sibling_file, b"still watched\n").unwrap();
    let events = wait(&seen, |events| {
        events.iter().any(|e| names_for(e, "w-b", &sibling_file))
    });
    assert!(
        events.iter().any(|e| names_for(e, "w-b", &sibling_file)),
        "sibling w-b remains actively watched: {events:?}"
    );
    watch.unwatch_workspace("w-a");
    let sibling_file_2 = plain_b.join("still-here.txt");
    std::fs::write(&sibling_file_2, b"still here\n").unwrap();
    let events_after = wait(&seen, |events| {
        events.iter().any(|e| names_for(e, "w-b", &sibling_file_2))
    });
    assert!(
        events_after
            .iter()
            .any(|e| names_for(e, "w-b", &sibling_file_2)),
        "unwatching w-a preserves w-b: {events_after:?}"
    );
}

#[tokio::test]
async fn refresh_workspace_updates_target_git_metadata_without_disturbing_siblings_or_leaking_watchers()
 {
    use crate::test_support::git::GitFixture;
    use durio_protocol::{
        app::{AddWorkspace, OpenWorkspace},
        git::GitTreeStatus,
    };

    let repo = GitFixture::new();
    repo.write("base.txt", "base\n");
    repo.commit();

    // 项目 1 含两个根：plain（将转为 linked worktree）与 wt_b（已是指向同一 common .git 的 linked worktree）。
    let plain = repo.area.path().join("seam-plain");
    let wt_b = repo.area.path().join("seam-wt-b");
    let other_project_dir = repo.area.path().join("seam-other-project");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::create_dir_all(&other_project_dir).unwrap();
    repo.git(&["worktree", "add", "-b", "seam-b", wt_b.to_str().unwrap()]);
    repo.git_at(&other_project_dir, &["init", "-b", "other"]);

    let workbench = repo.workbench();
    // 先打开并登记另一个项目的 Workspace（后续切回项目 1 后它不在监听集合中）。
    let OpenWorkspace::Opened {
        view: other_view, ..
    } = workbench
        .open(async { Ok(Some(other_project_dir.clone())) })
        .await
    else {
        panic!("other project opens");
    };
    let OpenWorkspace::Opened {
        view: view_a,
        project,
        ..
    } = workbench.open(async { Ok(Some(plain.clone())) }).await
    else {
        panic!("plain opens");
    };
    let AddWorkspace::Added { view: view_b, .. } = workbench
        .add_workspace(&project.id, async { Ok(Some(wt_b.clone())) })
        .await
    else {
        panic!("wt_b adds to project");
    };

    let (watch, seen) = watcher();
    watch.watch_project(&workbench, Some(&project.id)).unwrap();
    seen.lock().unwrap().clear();

    // 1) 将 plain 绑定为 linked worktree，经 git_read::refresh_workspace 仅刷新 view_a 的外部 Git 监听。
    repo.git(&["worktree", "add", "-b", "seam-a", plain.to_str().unwrap()]);
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view_a.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    assert!(
        seen.lock().unwrap().iter().any(|e| matches!(
            e,
            FileWatchEvent::Resync {
                workspace_id,
                cause: ResyncCause::Started
            } if workspace_id == &view_a.workspace.id
        )),
        "binding external metadata for view_a emits Started resync for view_a"
    );
    assert!(
        !seen.lock().unwrap().iter().any(|e| matches!(
            e,
            FileWatchEvent::Resync { workspace_id, .. } if workspace_id == &view_b.workspace.id
        )),
        "refreshing primary view_a must not restart or drop sibling view_b watcher"
    );

    // 刷新非主根 view_b 同样不破坏 view_a；两根同时收到共享 .git 分支创建事件。
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view_b.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    seen.lock().unwrap().clear();
    repo.git(&["branch", "seam-shared-both"]);
    let shared_ref = repo
        .root
        .join(".git/refs/heads/seam-shared-both")
        .canonicalize()
        .unwrap();
    let both_events = wait(&seen, |events| {
        events
            .iter()
            .any(|e| names_for(e, &view_a.workspace.id, &shared_ref))
            && events
                .iter()
                .any(|e| names_for(e, &view_b.workspace.id, &shared_ref))
    });
    assert!(
        both_events
            .iter()
            .any(|e| names_for(e, &view_a.workspace.id, &shared_ref))
            && both_events
                .iter()
                .any(|e| names_for(e, &view_b.workspace.id, &shared_ref)),
        "both worktrees receive shared .git metadata events after refresh_workspace: {both_events:?}"
    );

    // 2) 将 view_a 的 .git 指针替换为独立仓库并 refresh_workspace：view_a 解绑旧共享 .git，
    // 但仍共享该 .git 的兄弟 view_b 必须继续收到事件。
    std::fs::remove_file(plain.join(".git")).unwrap();
    repo.git_at(&plain, &["init", "-b", "independent-a"]);
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &view_a.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    seen.lock().unwrap().clear();
    repo.git(&["branch", "seam-shared-b-only"]);
    let b_only_ref = repo
        .root
        .join(".git/refs/heads/seam-shared-b-only")
        .canonicalize()
        .unwrap();
    let after_detach = wait(&seen, |events| {
        events
            .iter()
            .any(|e| names_for(e, &view_b.workspace.id, &b_only_ref))
    });
    assert!(
        after_detach
            .iter()
            .any(|e| names_for(e, &view_b.workspace.id, &b_only_ref)),
        "sibling view_b keeps receiving shared .git events after view_a detaches: {after_detach:?}"
    );
    assert!(
        !after_detach
            .iter()
            .any(|e| names_for(e, &view_a.workspace.id, &b_only_ref)),
        "detached view_a must stop receiving former shared .git events: {after_detach:?}"
    );

    // 3) 对未监听的其他项目 Workspace 调用 refresh_workspace：状态可读，但绝不泄漏新监听器。
    seen.lock().unwrap().clear();
    assert!(matches!(
        crate::git_read::refresh_workspace(&workbench, &watch, &other_view.workspace.id).unwrap(),
        GitTreeStatus::Ready { .. }
    ));
    let other_probe = other_project_dir.join("probe.txt");
    std::fs::write(&other_probe, b"unwatched\n").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    let leaked: Vec<_> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|e| match e {
            FileWatchEvent::Changed { workspace_id, .. }
            | FileWatchEvent::Resync { workspace_id, .. } => {
                workspace_id == &other_view.workspace.id
            }
        })
        .cloned()
        .collect();
    assert!(
        leaked.is_empty(),
        "refresh_workspace on an unwatched Workspace must never leak a watcher: {leaked:?}"
    );
}
