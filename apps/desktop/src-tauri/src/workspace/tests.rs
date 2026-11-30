//! 打开目录进入工作台：经 [`Workbench::open`] 走与系统面板相同的宿主流程（面板由可控的 future 代替），
//! 在临时目录、合成主目录与临时应用数据区上核对登记、选择、拒绝与目录变化。

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_platform::Platform;
use durio_protocol::app::{
    DirectoryProblem, DirectoryState, NotOpenedReason, OpenWorkspace, ProviderBinding,
    WorkspaceView,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::{CoreStore, NewRun};

struct Fx {
    _base: tempfile::TempDir,
    /// 合成的用户主目录（含凭证库目录）。
    home: PathBuf,
    area: Arc<AppDataArea>,
    /// 测试项目目录的上级；与主目录、应用数据区互不包含。
    projects: PathBuf,
    store: Arc<Mutex<CoreStore>>,
    workbench: Workbench,
}

fn fx() -> Fx {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join("Library").join("Keychains")).unwrap();
    let data = root.join("apps").join("durio-data");
    std::fs::create_dir_all(&data).unwrap();
    let projects = root.join("projects");
    std::fs::create_dir(&projects).unwrap();
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Workbench::new(store.clone(), ProtectedDirs::new(&home, area.root()));
    Fx {
        _base: base,
        home,
        area,
        projects,
        store,
        workbench,
    }
}

impl Fx {
    fn project(&self, name: &str) -> PathBuf {
        let dir = self.projects.join(name);
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    /// 系统面板选中 `path` 后的打开流程。
    async fn open(&self, path: &Path) -> OpenWorkspace {
        let path = path.to_path_buf();
        self.workbench.open(async move { Ok(Some(path)) }).await
    }

    fn current(&self) -> Option<WorkspaceView> {
        self.workbench.current().unwrap()
    }

    fn rows(&self, table: &str) -> i64 {
        self.store.lock().unwrap().row_count_for_test(table)
    }
}

fn opened(outcome: OpenWorkspace) -> (WorkspaceView, bool) {
    match outcome {
        OpenWorkspace::Opened { view, reused, .. } => (view, reused),
        other => panic!("expected the folder to open: {other:?}"),
    }
}

/// 没有打开时的 (selected, resolved, reason)。
fn not_opened(outcome: OpenWorkspace) -> (Option<String>, Option<String>, NotOpenedReason) {
    match outcome {
        OpenWorkspace::NotOpened {
            selected,
            resolved,
            reason,
        } => (selected, resolved, reason),
        other => panic!("expected the folder not to open: {other:?}"),
    }
}

fn shown(path: &Path) -> Option<String> {
    Some(path.to_str().unwrap().to_owned())
}

fn problem(reason: NotOpenedReason) -> DirectoryProblem {
    match reason {
        NotOpenedReason::Directory { problem } => problem,
        other => panic!("expected a directory problem: {other:?}"),
    }
}

fn unavailable(view: &WorkspaceView) -> &DirectoryProblem {
    match &view.directory {
        DirectoryState::Unavailable { problem } => problem,
        other => panic!("expected the folder to be unavailable: {other:?}"),
    }
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[tokio::test]
async fn an_empty_folder_opens_as_the_current_workspace_at_its_real_path_and_shows_it_is_empty() {
    let fx = fx();
    let dir = fx.project("empty");

    let (view, reused) = opened(fx.open(&dir).await);

    assert!(!reused, "a new folder gets a new identity");
    assert_eq!(view.workspace.root_path, dir.to_str().unwrap());
    assert_eq!(view.directory, DirectoryState::Available { empty: true });
    assert_eq!(
        fx.current(),
        Some(view.clone()),
        "it is now the current workspace"
    );
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
    assert_ne!(view.workspace.id, view.workspace.project_id);
}

#[tokio::test]
async fn a_folder_with_files_opens_and_shows_it_is_not_empty() {
    let fx = fx();
    let dir = fx.project("app");
    std::fs::write(dir.join("package.json"), "{}\n").unwrap();

    let (view, _) = opened(fx.open(&dir).await);

    assert_eq!(view.directory, DirectoryState::Available { empty: false });
    assert_eq!(fx.current().unwrap().directory, view.directory);
}

#[tokio::test]
async fn reopening_the_same_folder_by_another_spelling_or_through_a_link_reuses_its_identity() {
    let fx = fx();
    let dir = fx.project("app");
    std::fs::create_dir(dir.join("src")).unwrap();
    let link = fx.projects.join("app-link");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    let (first, _) = opened(fx.open(&dir).await);

    for again in [dir.join("src").join(".."), link] {
        let (view, reused) = opened(fx.open(&again).await);

        assert!(reused, "{again:?} is the same folder");
        assert_eq!(view.workspace, first.workspace, "{again:?}");
    }
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
}

#[tokio::test]
async fn a_folder_chosen_through_a_link_is_registered_at_its_real_path() {
    let fx = fx();
    let real = fx.project("real");
    let link = fx.projects.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let (view, _) = opened(fx.open(&link).await);
    let (again, reused) = opened(fx.open(&real).await);

    assert_eq!(view.workspace.root_path, real.to_str().unwrap());
    assert!(reused);
    assert_eq!(again.workspace.id, view.workspace.id);
}

#[tokio::test]
async fn cancelling_the_panel_records_nothing_and_keeps_the_current_workspace() {
    let fx = fx();
    let (before, _) = opened(fx.open(&fx.project("a")).await);

    let outcome = fx.workbench.open(async { Ok(None) }).await;

    assert_eq!(outcome, OpenWorkspace::Cancelled);
    assert_eq!(fx.current(), Some(before));
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
}

#[tokio::test]
async fn a_chosen_file_is_refused_and_the_current_workspace_stays() {
    let fx = fx();
    let (before, _) = opened(fx.open(&fx.project("a")).await);
    let file = fx.projects.join("notes.txt");
    std::fs::write(&file, "x").unwrap();

    let (selected, resolved, reason) = not_opened(fx.open(&file).await);

    assert_eq!(problem(reason), DirectoryProblem::NotADirectory);
    assert_eq!((selected, resolved), (shown(&file), shown(&file)));
    assert_eq!(fx.current(), Some(before));
    assert_eq!(fx.rows("workspace"), 1);
}

#[tokio::test]
async fn the_home_folder_and_the_folders_above_it_are_refused() {
    let fx = fx();
    let above = fx.home.parent().unwrap().to_path_buf();

    for refused in [fx.home.clone(), above] {
        let (_, resolved, reason) = not_opened(fx.open(&refused).await);

        assert_eq!(reason, NotOpenedReason::HomeDirectory, "{refused:?}");
        assert_eq!(resolved, shown(&refused));
    }
    assert_eq!(fx.current(), None);
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (0, 0));
}

#[tokio::test]
async fn a_refused_location_is_judged_by_its_path_without_being_read() {
    let fx = fx();
    set_mode(&fx.home, 0o000);

    let outcome = fx.open(&fx.home).await;
    set_mode(&fx.home, 0o755);

    assert_eq!(not_opened(outcome).2, NotOpenedReason::HomeDirectory);
}

#[tokio::test]
async fn the_account_home_of_this_user_is_refused() {
    let fx = fx();
    let home = durio_platform::current().user_home().unwrap();
    let workbench = Workbench::new(fx.store.clone(), ProtectedDirs::new(&home, fx.area.root()));

    let outcome = workbench.open(async move { Ok(Some(home)) }).await;

    assert_eq!(not_opened(outcome).2, NotOpenedReason::HomeDirectory);
    assert_eq!(fx.rows("workspace"), 0);
}

#[tokio::test]
async fn the_root_volume_and_system_directories_are_refused() {
    let fx = fx();

    for (path, expected) in [
        ("/", NotOpenedReason::RootVolume),
        ("/System", NotOpenedReason::SystemDirectory),
        ("/Library", NotOpenedReason::SystemDirectory),
        ("/usr/bin", NotOpenedReason::SystemDirectory),
        ("/tmp", NotOpenedReason::SystemDirectory),
    ] {
        let (_, _, reason) = not_opened(fx.open(Path::new(path)).await);

        assert_eq!(reason, expected, "{path}");
    }
    assert_eq!(fx.rows("workspace"), 0);
}

#[tokio::test]
async fn control_data_and_the_folders_that_contain_it_are_refused() {
    let fx = fx();
    let data = fx.area.root().to_path_buf();
    let inside = data.join("blobs");
    std::fs::create_dir_all(&inside).unwrap();
    let keychains = fx.home.join("Library").join("Keychains");

    for refused in [
        data.clone(),
        inside,
        data.parent().unwrap().to_path_buf(),
        keychains.clone(),
        fx.home.join("Library"),
    ] {
        let (_, _, reason) = not_opened(fx.open(&refused).await);

        assert_eq!(reason, NotOpenedReason::ControlData, "{refused:?}");
    }
    assert_eq!(fx.rows("workspace"), 0);
}

#[tokio::test]
async fn an_unreadable_folder_is_refused_as_a_permission_failure_not_a_privacy_denial() {
    let fx = fx();
    let dir = fx.project("locked");
    set_mode(&dir, 0o000);

    let (_, resolved, reason) = not_opened(fx.open(&dir).await);
    set_mode(&dir, 0o700);

    assert!(
        matches!(
            problem(reason.clone()),
            DirectoryProblem::PermissionDenied { .. }
        ),
        "{reason:?}"
    );
    assert_eq!(resolved, shown(&dir));
    assert_eq!(fx.rows("workspace"), 0);
}

#[tokio::test]
async fn a_link_does_not_get_around_a_refusal() {
    let fx = fx();
    let to_home = fx.projects.join("to-home");
    std::os::unix::fs::symlink(&fx.home, &to_home).unwrap();
    let locked = fx.project("locked");
    let to_locked = fx.projects.join("to-locked");
    std::os::unix::fs::symlink(&locked, &to_locked).unwrap();
    set_mode(&locked, 0o000);

    let home = not_opened(fx.open(&to_home).await);
    let unreadable = not_opened(fx.open(&to_locked).await);
    set_mode(&locked, 0o700);

    assert_eq!(home.2, NotOpenedReason::HomeDirectory);
    assert_eq!((home.0, home.1), (shown(&to_home), shown(&fx.home)));
    assert!(
        matches!(
            problem(unreadable.2),
            DirectoryProblem::PermissionDenied { .. }
        ),
        "the real folder is read, nothing else is tried"
    );
    assert_eq!(unreadable.1, shown(&locked));
    assert_eq!(fx.rows("workspace"), 0);
}

#[tokio::test]
async fn a_folder_removed_after_it_was_chosen_is_refused_as_missing() {
    let fx = fx();
    let (before, _) = opened(fx.open(&fx.project("a")).await);
    let gone = fx.project("gone");

    let outcome = fx
        .workbench
        .open(async move {
            std::fs::remove_dir(&gone).unwrap();
            Ok(Some(gone))
        })
        .await;

    let (_, resolved, reason) = not_opened(outcome);
    assert!(
        matches!(problem(reason.clone()), DirectoryProblem::Missing { .. }),
        "{reason:?}"
    );
    assert_eq!(resolved, None);
    assert_eq!(fx.current(), Some(before));
    assert_eq!(fx.rows("workspace"), 1);
}

/// 真实的 [`Workbench::open`]：它在阻塞线程池里的目录核对已经完成、还没回到写库之前，执行 `between`，
/// 再让它继续。唯一的阻塞线程先被占住，所以第一次 poll 必定停在核对上；唤醒只来自核对完成。
fn open_with_a_change_after_the_check(
    fx: &Fx,
    dir: &Path,
    between: impl FnOnce(),
) -> OpenWorkspace {
    use std::sync::mpsc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::time::Duration;
    struct Notify(mpsc::Sender<()>);
    impl Wake for Notify {
        fn wake(self: Arc<Self>) {
            let _ = self.0.send(());
        }
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    let entered = rt.enter();
    let (release, held) = mpsc::channel::<()>();
    let (started, running) = mpsc::channel();
    let blocker = rt.spawn_blocking(move || {
        started.send(()).unwrap();
        held.recv().unwrap();
    });
    running.recv_timeout(Duration::from_secs(10)).unwrap();
    let chosen = dir.to_path_buf();
    let mut opening = Box::pin(fx.workbench.open(async move { Ok(Some(chosen)) }));
    let (notify, woken) = mpsc::channel();
    let waker = Waker::from(Arc::new(Notify(notify)));
    let mut context = Context::from_waker(&waker);

    assert!(opening.as_mut().poll(&mut context).is_pending());
    release.send(()).unwrap();
    woken
        .recv_timeout(Duration::from_secs(10))
        .expect("the check finished");
    between();
    let Poll::Ready(outcome) = opening.as_mut().poll(&mut context) else {
        panic!("the check had already finished");
    };

    drop(opening);
    drop(entered);
    rt.block_on(blocker).unwrap();
    outcome
}

#[test]
fn a_folder_moved_or_replaced_after_its_check_but_before_it_is_saved_is_not_opened() {
    let fx = fx();
    let (before, _) = opened(open_with_a_change_after_the_check(
        &fx,
        &fx.project("kept"),
        || {},
    ));
    let moved = fx.project("moved");
    let replaced = fx.project("replaced");

    let gone = open_with_a_change_after_the_check(&fx, &moved, || {
        std::fs::rename(&moved, fx.projects.join("moved-away")).unwrap();
    });
    let swapped = open_with_a_change_after_the_check(&fx, &replaced, || {
        std::fs::rename(&replaced, fx.projects.join("replaced-away")).unwrap();
        std::fs::create_dir(&replaced).unwrap();
    });

    let (_, resolved, reason) = not_opened(gone);
    assert!(
        matches!(problem(reason.clone()), DirectoryProblem::Missing { .. }),
        "{reason:?}"
    );
    assert_eq!(resolved, shown(&moved));
    assert!(!moved.exists());
    let (_, resolved, reason) = not_opened(swapped);
    assert_eq!(problem(reason), DirectoryProblem::Replaced);
    assert_eq!(resolved, shown(&replaced));
    assert_eq!(fx.current(), Some(before), "the current workspace stays");
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
}

#[test]
fn a_folder_made_unreadable_after_its_check_but_before_it_is_saved_is_not_opened() {
    let fx = fx();
    let (before, _) = opened(open_with_a_change_after_the_check(
        &fx,
        &fx.project("kept"),
        || {},
    ));
    let locked = fx.project("locked");

    let outcome = open_with_a_change_after_the_check(&fx, &locked, || {
        set_mode(&locked, 0o000);
        let denied = std::fs::read_dir(&locked).unwrap_err();
        assert_eq!(denied.kind(), std::io::ErrorKind::PermissionDenied);
    });
    set_mode(&locked, 0o700);

    let (_, resolved, reason) = not_opened(outcome);
    assert!(
        matches!(
            problem(reason.clone()),
            DirectoryProblem::PermissionDenied { .. }
        ),
        "{reason:?}"
    );
    assert_eq!(resolved, shown(&locked));
    assert_eq!(fx.current(), Some(before), "the current workspace stays");
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
}

#[test]
fn an_opened_folder_shows_what_it_held_when_it_was_saved_not_when_it_was_checked() {
    let fx = fx();
    let filled = fx.project("filled");

    let outcome = open_with_a_change_after_the_check(&fx, &filled, || {
        std::fs::write(filled.join("README.md"), "added after the check").unwrap();
    });

    let (view, _) = opened(outcome);
    assert_eq!(view.directory, DirectoryState::Available { empty: false });
    assert_eq!(fx.current(), Some(view));
}

#[tokio::test]
async fn a_failed_save_leaves_no_project_or_workspace_behind_and_keeps_the_current_one() {
    let fx = fx();
    let a = fx.project("a");
    opened(fx.open(&a).await);
    let (before, _) = opened(fx.open(&fx.project("b")).await);
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER no_current_insert BEFORE INSERT ON current_project
           BEGIN SELECT RAISE(ABORT, 'injected current failure'); END;
         CREATE TRIGGER no_current_update BEFORE UPDATE ON current_project
           BEGIN SELECT RAISE(ABORT, 'injected current failure'); END;",
    );
    let c = fx.project("c");

    for (path, kind) in [(a, "reopen"), (c, "new")] {
        let (selected, resolved, reason) = not_opened(fx.open(&path).await);

        let NotOpenedReason::Store { detail } = reason else {
            panic!("{kind}: expected a store failure: {reason:?}");
        };
        assert!(
            detail.contains("injected current failure"),
            "{kind}: {detail}"
        );
        assert_eq!((selected, resolved), (shown(&path), shown(&path)), "{kind}");
        assert_eq!(fx.current(), Some(before.clone()), "{kind}");
        assert_eq!((fx.rows("project"), fx.rows("workspace")), (2, 2), "{kind}");
    }
}

/// 目录树中每个条目的类型、大小、内容与修改时间，以及根目录自身的修改时间。
fn tree(dir: &Path) -> BTreeMap<PathBuf, (bool, u64, Vec<u8>, std::time::SystemTime)> {
    let mut entries = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let meta = std::fs::symlink_metadata(&next).unwrap();
        let bytes = if meta.is_file() {
            std::fs::read(&next).unwrap()
        } else {
            Vec::new()
        };
        if meta.is_dir() {
            pending.extend(std::fs::read_dir(&next).unwrap().map(|e| e.unwrap().path()));
        }
        let key = next.strip_prefix(dir).unwrap().to_path_buf();
        entries.insert(
            key,
            (meta.is_dir(), meta.len(), bytes, meta.modified().unwrap()),
        );
    }
    entries
}

#[tokio::test]
async fn opening_writes_nothing_into_the_folder_and_does_not_initialise_git() {
    let fx = fx();
    let dir = fx.project("app");
    std::fs::create_dir(dir.join("src")).unwrap();
    std::fs::write(dir.join("src").join("main.ts"), "console.log(1);\n").unwrap();
    std::fs::write(dir.join("README.md"), "# app\n").unwrap();
    let before = tree(&dir);

    opened(fx.open(&dir).await);
    opened(fx.open(&dir).await);
    fx.current();

    assert_eq!(tree(&dir), before);
    assert!(!dir.join(".git").exists() && !dir.join(".durio").exists());
}

#[tokio::test]
async fn a_second_open_while_the_panel_is_up_is_turned_away() {
    let fx = fx();
    let (a, b) = (fx.project("a"), fx.project("b"));
    let (panel, choice) = tokio::sync::oneshot::channel::<Option<PathBuf>>();
    let mut first = std::pin::pin!(fx.workbench.open(async move { Ok(choice.await.unwrap()) }));
    assert!(
        futures_util::poll!(first.as_mut()).is_pending(),
        "the panel is up"
    );

    let second = fx.open(&b).await;
    panel.send(Some(a.clone())).unwrap();
    let (view, _) = opened(first.await);

    assert_eq!(
        second,
        OpenWorkspace::NotOpened {
            selected: None,
            resolved: None,
            reason: NotOpenedReason::Busy
        }
    );
    assert_eq!(view.workspace.root_path, a.to_str().unwrap());
    assert_eq!(fx.current(), Some(view));
    assert_eq!(fx.rows("workspace"), 1);
}

#[tokio::test]
async fn a_panel_that_fails_changes_nothing() {
    let fx = fx();
    let (before, _) = opened(fx.open(&fx.project("a")).await);

    let outcome = fx
        .workbench
        .open(async { Err("no main thread".to_owned()) })
        .await;

    assert_eq!(
        not_opened(outcome).2,
        NotOpenedReason::PanelFailed {
            detail: "no main thread".into()
        }
    );
    assert_eq!(fx.current(), Some(before));
}

#[tokio::test]
async fn the_current_workspace_and_its_identity_survive_a_restart() {
    let fx = fx();
    let dir = fx.project("a");
    let (view, _) = opened(fx.open(&dir).await);
    drop(fx.workbench);
    drop(fx.store);

    let reopened = Arc::new(Mutex::new(CoreStore::open(fx.area.clone()).unwrap().0));
    let workbench = Workbench::new(reopened, ProtectedDirs::new(&fx.home, fx.area.root()));

    assert_eq!(workbench.current().unwrap(), Some(view));
}

fn binding() -> ProviderBinding {
    ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "pkg".into(),
        sdk_version: "0".into(),
        adapter_version: "0".into(),
        service_id: None,
        model_service: "svc".into(),
        model_id: "m".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:9/v1".into(),
        relay_endpoint: "http://127.0.0.1:9/runs/r/v1".into(),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

#[tokio::test]
async fn a_folder_that_disappears_shows_unavailable_and_its_history_stays() {
    let fx = fx();
    let dir = fx.project("a");
    let (view, _) = opened(fx.open(&dir).await);
    fx.store
        .lock()
        .unwrap()
        .accept_run(NewRun {
            run_id: "r1",
            workspace_id: &view.workspace.id,
            input: "hi",
            binding: &binding(),
        })
        .unwrap();

    std::fs::remove_dir(&dir).unwrap();
    let now = fx.current().unwrap();

    assert_eq!(now.workspace, view.workspace, "the identity stays");
    assert!(
        matches!(unavailable(&now), DirectoryProblem::Missing { .. }),
        "{:?}",
        now.directory
    );
    let runs = fx.store.lock().unwrap().runs().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].workspace_root, view.workspace.root_path);
}

#[tokio::test]
async fn a_folder_replaced_by_a_link_to_somewhere_else_shows_where_it_now_leads() {
    let fx = fx();
    let dir = fx.project("a");
    let (view, _) = opened(fx.open(&dir).await);
    let elsewhere = fx.project("elsewhere");

    std::fs::remove_dir(&dir).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();

    assert_eq!(
        unavailable(&fx.current().unwrap()),
        &DirectoryProblem::Moved {
            now_at: elsewhere.to_str().unwrap().into()
        }
    );
    assert_eq!(fx.current().unwrap().workspace, view.workspace);
}

#[tokio::test]
async fn a_different_folder_at_the_same_path_does_not_inherit_the_workspace() {
    let fx = fx();
    let dir = fx.project("a");
    let (original, _) = opened(fx.open(&dir).await);
    fx.store
        .lock()
        .unwrap()
        .accept_run(NewRun {
            run_id: "r1",
            workspace_id: &original.workspace.id,
            input: "hi",
            binding: &binding(),
        })
        .unwrap();

    std::fs::rename(&dir, fx.projects.join("a-moved")).unwrap();
    std::fs::create_dir(&dir).unwrap();
    let now = fx.current().unwrap();

    assert_eq!(now.workspace, original.workspace, "the record is kept");
    assert_eq!(unavailable(&now), &DirectoryProblem::Replaced);

    drop(fx.workbench);
    drop(fx.store);
    let store = Arc::new(Mutex::new(CoreStore::open(fx.area.clone()).unwrap().0));
    let workbench = Workbench::new(store.clone(), ProtectedDirs::new(&fx.home, fx.area.root()));
    assert_eq!(
        unavailable(&workbench.current().unwrap().unwrap()),
        &DirectoryProblem::Replaced,
        "what the directory was is kept across a restart"
    );

    let chosen = dir.clone();
    let (replacement, reused) = opened(workbench.open(async move { Ok(Some(chosen)) }).await);

    assert!(!reused);
    assert_eq!(
        replacement.workspace.root_path,
        original.workspace.root_path
    );
    assert_ne!(replacement.workspace.id, original.workspace.id);
    assert_ne!(
        replacement.workspace.project_id,
        original.workspace.project_id
    );
    assert_eq!(workbench.current().unwrap(), Some(replacement.clone()));
    assert_eq!(
        workbench.registrations().unwrap(),
        vec![replacement.workspace.clone(), original.workspace.clone()],
        "the original registration is still listed as it was"
    );
    let runs = store.lock().unwrap().runs().unwrap();
    assert_eq!(
        runs.iter().map(|r| &r.workspace_id).collect::<Vec<_>>(),
        vec![&original.workspace.id],
        "the earlier history stays with the original workspace"
    );
}

/// 与复审 R1 相同的操作：只改目录的时间（macOS 会随之回拨创建时间），不删除、不移动、不复制。
fn change_times_only(dir: &Path) {
    let status = std::process::Command::new("/usr/bin/touch")
        .args(["-t", "202001010000"])
        .arg(dir)
        .status()
        .unwrap();
    assert!(status.success(), "touch: {status}");
}

#[tokio::test]
async fn a_folder_whose_times_were_changed_is_still_the_same_folder() {
    use std::os::unix::fs::MetadataExt;
    let fx = fx();
    let dir = fx.project("a");
    let (original, _) = opened(fx.open(&dir).await);
    let held = std::fs::File::open(&dir).unwrap();
    let before = held.metadata().unwrap();

    change_times_only(&dir);

    let after = held.metadata().unwrap();
    assert_eq!(
        (after.ino(), after.dev()),
        (before.ino(), before.dev()),
        "still the same directory object"
    );
    assert_ne!(
        after.created().unwrap(),
        before.created().unwrap(),
        "macOS moved its creation time"
    );
    assert_eq!(fx.current(), Some(original.clone()));

    drop(fx.workbench);
    drop(fx.store);
    let store = Arc::new(Mutex::new(CoreStore::open(fx.area.clone()).unwrap().0));
    let workbench = Workbench::new(store, ProtectedDirs::new(&fx.home, fx.area.root()));
    assert_eq!(
        workbench.current().unwrap(),
        Some(original.clone()),
        "after a restart"
    );
    let chosen = dir.clone();
    let (again, reused) = opened(workbench.open(async move { Ok(Some(chosen)) }).await);

    assert!(reused);
    assert_eq!(again, original);
    assert_eq!(workbench.registrations().unwrap(), vec![original.workspace]);
}

/// 本测试自己建立并挂载的磁盘镜像；只卸载自己挂载的挂载点。
struct Volume {
    image: PathBuf,
    mount: PathBuf,
    attached: bool,
}

fn hdiutil(args: &[&std::ffi::OsStr]) {
    let out = std::process::Command::new("/usr/bin/hdiutil")
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "hdiutil {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

impl Volume {
    /// 在 `dir` 下建立 `file_system` 格式（hdiutil 的 `-fs` 名称）的镜像，之后挂载在 `mount`。
    fn create(dir: &Path, name: &str, file_system: &str, mount: &Path) -> Self {
        let image = dir.join(format!("{name}.dmg"));
        hdiutil(&[
            "create".as_ref(),
            "-size".as_ref(),
            "64m".as_ref(),
            "-fs".as_ref(),
            file_system.as_ref(),
            "-volname".as_ref(),
            name.as_ref(),
            image.as_os_str(),
        ]);
        Self {
            image,
            mount: mount.to_path_buf(),
            attached: false,
        }
    }

    fn attach(&mut self) {
        hdiutil(&[
            "attach".as_ref(),
            "-nobrowse".as_ref(),
            "-owners".as_ref(),
            "on".as_ref(),
            "-mountpoint".as_ref(),
            self.mount.as_os_str(),
            self.image.as_os_str(),
        ]);
        self.attached = true;
    }

    fn detach(&mut self) {
        hdiutil(&["detach".as_ref(), self.mount.as_os_str()]);
        self.attached = false;
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        if self.attached {
            let _ = std::process::Command::new("/usr/bin/hdiutil")
                .args(["detach".as_ref(), "-force".as_ref(), self.mount.as_os_str()])
                .status();
        }
    }
}

#[tokio::test]
#[ignore = "建立并挂载两个 APFS 磁盘镜像（hdiutil）；由 check:evidence 显式运行"]
async fn another_volume_at_the_same_mount_path_does_not_inherit_the_workspace_and_the_same_volume_again_does()
 {
    let fx = fx();
    let mount = fx.project("mnt");
    let mut a = Volume::create(&fx.projects, "D49R2A", "APFS", &mount);
    let mut b = Volume::create(&fx.projects, "D49R2B", "APFS", &mount);
    // 两个卷根的对象编号都是 2；再把创建时间改到同一时刻，只看编号与创建时间就分不出两个卷。
    b.attach();
    change_times_only(&mount);
    b.detach();
    a.attach();
    change_times_only(&mount);
    let (on_a, _) = opened(fx.open(&mount).await);
    a.detach();

    b.attach();
    let now = fx.current().unwrap();
    assert_eq!(now.workspace, on_a.workspace, "the record is kept");
    assert_eq!(unavailable(&now), &DirectoryProblem::Replaced);
    let (on_b, reused) = opened(fx.open(&mount).await);
    assert!(!reused);
    assert_ne!(on_b.workspace.id, on_a.workspace.id);
    assert_ne!(on_b.workspace.project_id, on_a.workspace.project_id);
    b.detach();

    a.attach();
    assert_eq!(
        unavailable(&fx.current().unwrap()),
        &DirectoryProblem::Replaced
    );
    let (again, reused) = opened(fx.open(&mount).await);
    a.detach();

    assert!(reused, "the same volume mounted again is the same folder");
    assert_eq!(again.workspace, on_a.workspace);
    assert_eq!(
        fx.workbench.registrations().unwrap(),
        vec![on_b.workspace, on_a.workspace]
    );
}

#[tokio::test]
#[ignore = "建立并挂载 exFAT 与 FAT 磁盘镜像（hdiutil）；由 check:evidence 显式运行"]
async fn a_folder_on_a_volume_without_stable_object_ids_is_not_opened() {
    let fx = fx();
    let (before, _) = opened(fx.open(&fx.project("kept")).await);
    let mount = fx.project("mnt");

    for (format, name, file_system) in [("ExFAT", "D49R2X", "exfat"), ("MS-DOS", "D49R2F", "msdos")]
    {
        let mut volume = Volume::create(&fx.projects, name, format, &mount);
        volume.attach();
        let inner = mount.join("project");
        std::fs::create_dir(&inner).unwrap();
        for dir in [&mount, &inner] {
            let (selected, resolved, reason) = not_opened(fx.open(dir).await);
            assert_eq!(
                reason,
                NotOpenedReason::UnidentifiableVolume {
                    file_system: file_system.into()
                }
            );
            assert_eq!((selected, resolved), (shown(dir), shown(dir)), "{format}");
        }
        volume.detach();
    }

    assert_eq!(fx.current(), Some(before), "the current workspace stays");
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (1, 1));
}

#[tokio::test]
async fn a_folder_that_becomes_unreadable_shows_the_permission_failure() {
    let fx = fx();
    let dir = fx.project("a");
    opened(fx.open(&dir).await);

    set_mode(&dir, 0o000);
    let now = fx.current().unwrap();
    set_mode(&dir, 0o700);

    assert!(
        matches!(unavailable(&now), DirectoryProblem::PermissionDenied { .. }),
        "{:?}",
        now.directory
    );
}

#[test]
fn a_registered_path_reads_as_its_directory_state() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let file = root.join("f");
    std::fs::write(&file, "x").unwrap();
    let Ok(Identified::Directory(identity)) = identify(&root) else {
        panic!("the temporary directory has an identity");
    };
    let recorded = Some(identity);

    assert_eq!(
        directory_state(root.to_str().unwrap(), recorded),
        DirectoryState::Available { empty: false }
    );
    assert_eq!(
        directory_state(file.to_str().unwrap(), recorded),
        DirectoryState::Unavailable {
            problem: DirectoryProblem::NotADirectory
        }
    );
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        directory_state(root.to_str().unwrap(), recorded),
        DirectoryState::Available { empty: true }
    );
}

#[tokio::test]
async fn opening_a_folder_in_another_active_project_switches_without_creating_and_returns_notice() {
    let fx = fx();
    let (a, b) = (fx.project("frontend"), fx.project("backend"));
    let (va, _) = opened(fx.open(&a).await);
    fx.workbench
        .rename_project(&va.workspace.project_id, "前端主仓")
        .unwrap();
    opened(fx.open(&b).await);

    // 打开属于另一个活动项目 A 的文件夹：切回 A、不新建，并返回带最新项目名的切换提示。
    let OpenWorkspace::Opened {
        view,
        reused,
        project,
        unarchived,
        notice,
    } = fx.open(&a).await
    else {
        panic!("expected switching back to active project A");
    };
    assert!(reused);
    assert!(!unarchived);
    assert_eq!(view.workspace.id, va.workspace.id);
    assert_eq!(project.id, va.workspace.project_id);
    assert_eq!(project.name, "前端主仓");
    assert_eq!(notice.as_deref(), Some("已切换到所属项目 前端主仓"));
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (2, 2));

    // 已在项目 A 时再次打开同一目录：复用但不产生跨项目切换提示。
    let OpenWorkspace::Opened {
        reused,
        unarchived,
        notice,
        ..
    } = fx.open(&a).await
    else {
        panic!("expected reusing active project A");
    };
    assert!(reused);
    assert!(!unarchived);
    assert_eq!(notice, None);
}

#[tokio::test]
async fn opening_a_folder_of_an_archived_project_auto_unarchives_and_switches_with_q2_notice() {
    let fx = fx();
    let (a, b) = (fx.project("legacy-api"), fx.project("active-web"));
    let (va, _) = opened(fx.open(&a).await);
    let (vb, _) = opened(fx.open(&b).await);
    fx.workbench
        .rename_project(&va.workspace.project_id, "旧版接口")
        .unwrap();

    // 归档空闲的非当前项目 A：当前项目仍是 B。
    let archived = fx
        .workbench
        .archive_project(&va.workspace.project_id, false)
        .unwrap();
    let ArchiveProjectOutcome::Archived {
        project,
        active_resources,
        current_project,
    } = archived
    else {
        panic!("idle project archives immediately: {archived:?}");
    };
    assert!(project.archived_at.is_some());
    assert!(active_resources.is_empty());
    assert_eq!(
        current_project.as_deref().map(|p| p.project.id.as_str()),
        Some(vb.workspace.project_id.as_str())
    );
    assert_eq!(fx.workbench.list_projects(false).unwrap().len(), 1);

    // Q2：打开已归档项目 A 的目录 → 自动取消归档、切换为当前项目、返回恢复提示且不新建重复项目。
    let OpenWorkspace::Opened {
        view,
        reused,
        project,
        unarchived,
        notice,
    } = fx.open(&a).await
    else {
        panic!("expected archived project to auto-unarchive");
    };
    assert!(reused);
    assert!(unarchived);
    assert_eq!(view.workspace.id, va.workspace.id);
    assert_eq!(project.id, va.workspace.project_id);
    assert_eq!(project.archived_at, None);
    assert_eq!(notice.as_deref(), Some("已从归档恢复项目 旧版接口"));
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (2, 2));
    assert_eq!(fx.workbench.list_projects(false).unwrap().len(), 2);
    assert_eq!(
        fx.workbench.current_project().unwrap().unwrap().project.id,
        va.workspace.project_id
    );
}

#[tokio::test]
async fn workbench_multi_project_flow_supports_switching_to_unavailable_project_and_tabs() {
    use durio_protocol::app::{ProjectTab, SaveProjectTabs};
    let fx = fx();
    let (a, b) = (fx.project("alpha"), fx.project("beta"));
    let (va, _) = opened(fx.open(&a).await);
    let (vb, _) = opened(fx.open(&b).await);

    // 移除 alpha 目录：切换回 alpha 仍应成功并诚实报告 DirectoryState::Unavailable。
    std::fs::remove_dir(&a).unwrap();
    let switched = fx
        .workbench
        .switch_project(&va.workspace.project_id)
        .unwrap();
    assert_eq!(switched.project.id, va.workspace.project_id);
    assert_eq!(switched.workspaces.len(), 1);
    assert!(matches!(
        switched.active_workspace.as_ref().unwrap().directory,
        DirectoryState::Unavailable {
            problem: DirectoryProblem::Missing { .. }
        }
    ));

    // list_projects 同时包含两个活动项目及其真实目录状态。
    let listed = fx.workbench.list_projects(false).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].project.id, va.workspace.project_id);
    assert!(matches!(
        listed[0].active_workspace.as_ref().unwrap().directory,
        DirectoryState::Unavailable { .. }
    ));
    assert_eq!(listed[1].project.id, vb.workspace.project_id);
    assert!(matches!(
        listed[1].active_workspace.as_ref().unwrap().directory,
        DirectoryState::Available { .. }
    ));

    // 标签布局经 Workbench 保存与读回。
    let tab = ProjectTab {
        key: format!("{}/README.md", vb.workspace.root_path),
        path: format!("{}/README.md", vb.workspace.root_path),
        workspace_id: Some(vb.workspace.id.clone()),
    };
    let saved = fx
        .workbench
        .save_project_tabs(&SaveProjectTabs {
            project_id: vb.workspace.project_id.clone(),
            tabs: vec![tab.clone()],
            active_key: Some(tab.key.clone()),
        })
        .unwrap();
    assert_eq!(
        fx.workbench.project_tabs(&vb.workspace.project_id).unwrap(),
        Some(saved)
    );
}

#[tokio::test]
async fn opening_a_second_workspace_of_a_multi_workspace_project_selects_it_and_notices_cross_project_switch()
 {
    let fx = fx();
    let (ws1_dir, ws2_dir, other_dir) = (
        fx.project("web"),
        fx.project("api"),
        fx.project("standalone"),
    );
    let (v1, _) = opened(fx.open(&ws1_dir).await);
    fx.workbench
        .rename_project(&v1.workspace.project_id, "全栈项目")
        .unwrap();

    // 在核心库中将 ws2 作为同一项目的第二个活动 Workspace 登记（多 Workspace 结构基础）。
    let ws2_root = check(&ws2_dir, fx.workbench.protected()).unwrap();
    let (vol, obj) = (
        ws2_root.identity().volume,
        ws2_root.identity().object as i64,
    );
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
         VALUES ('ws-api', '{}', '{}', 2, X'{}', {obj});",
        v1.workspace.project_id,
        ws2_root.path(),
        vol.iter().map(|b| format!("{b:02x}")).collect::<String>(),
    ));

    // 已在「全栈项目」内打开 ws2：选中 ws2，不新建项目，无跨项目切换提示。
    let OpenWorkspace::Opened {
        view,
        reused,
        project,
        notice,
        ..
    } = fx.open(&ws2_dir).await
    else {
        panic!("expected opening ws2 inside same project");
    };
    assert!(reused);
    assert_eq!(view.workspace.id, "ws-api");
    assert_eq!(project.active_workspace_id.as_deref(), Some("ws-api"));
    assert_eq!(notice, None);

    // 切到另一项目后，再打开 ws1：切换回「全栈项目」、选中 ws1，并带切换提示。
    opened(fx.open(&other_dir).await);
    let OpenWorkspace::Opened {
        view,
        reused,
        project,
        notice,
        ..
    } = fx.open(&ws1_dir).await
    else {
        panic!("expected switching back to multi-workspace project");
    };
    assert!(reused);
    assert_eq!(view.workspace.id, v1.workspace.id);
    assert_eq!(project.id, v1.workspace.project_id);
    assert_eq!(
        project.active_workspace_id.as_deref(),
        Some(v1.workspace.id.as_str())
    );
    assert_eq!(notice.as_deref(), Some("已切换到所属项目 全栈项目"));
    assert_eq!((fx.rows("project"), fx.rows("workspace")), (2, 3));
}

#[tokio::test]
async fn workbench_archive_requires_confirmation_when_active_run_exists_and_keeps_it_running() {
    let fx = fx();
    let (a, b) = (fx.project("running-app"), fx.project("idle-app"));
    let (va, _) = opened(fx.open(&a).await);
    let (vb, _) = opened(fx.open(&b).await);
    fx.workbench
        .switch_project(&va.workspace.project_id)
        .unwrap();

    fx.store
        .lock()
        .unwrap()
        .accept_run(NewRun {
            run_id: "run-active",
            workspace_id: &va.workspace.id,
            input: "long task",
            binding: &binding(),
        })
        .unwrap();

    let preview = fx
        .workbench
        .archive_project(&va.workspace.project_id, false)
        .unwrap();
    let ArchiveProjectOutcome::NeedsConfirmation {
        active_resources, ..
    } = preview
    else {
        panic!("expected confirmation when active run exists: {preview:?}");
    };
    assert_eq!(active_resources.len(), 1);
    assert_eq!(active_resources[0].id, "run-active");

    let archived = fx
        .workbench
        .archive_project(&va.workspace.project_id, true)
        .unwrap();
    let ArchiveProjectOutcome::Archived {
        project,
        active_resources,
        current_project,
    } = archived
    else {
        panic!("expected archived after confirmation: {archived:?}");
    };
    assert!(project.archived_at.is_some());
    assert_eq!(active_resources.len(), 1);
    assert_eq!(
        current_project.as_deref().map(|p| p.project.id.as_str()),
        Some(vb.workspace.project_id.as_str())
    );
    let run = fx
        .store
        .lock()
        .unwrap()
        .run_detail("run-active")
        .unwrap()
        .unwrap();
    assert_eq!(run.run.status, durio_protocol::app::RunStatus::Accepted);

    let restored = fx
        .workbench
        .unarchive_project(&va.workspace.project_id)
        .unwrap();
    assert_eq!(restored.project.archived_at, None);
    assert_eq!(fx.workbench.list_projects(false).unwrap().len(), 2);
}

fn seed_run_and_batch(store: &Mutex<CoreStore>, workspace_id: &str, run_id: &str, batch_id: &str) {
    let mut store = store.lock().unwrap();
    store
        .accept_run(NewRun {
            run_id,
            workspace_id,
            input: "change file",
            binding: &binding(),
        })
        .unwrap();
    let (root_path, _) = store.workspace_root(workspace_id).unwrap().unwrap();
    let cp_id = format!("cp-{batch_id}");
    let now = crate::shared::now_millis();
    store.inject_failure_for_test(&format!(
        "INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at)
             VALUES ('{cp_id}', '{workspace_id}', '{root_path}', {now});
         INSERT INTO change_batch (id, run_id, seq, workspace_id, state, baseline_id, opened_at, ended_at)
             VALUES ('{batch_id}', '{run_id}', 1, '{workspace_id}', 'released', '{cp_id}', {now}, {now});"
    ));
}

#[tokio::test]
async fn add_workspace_adds_multiple_git_and_non_git_dirs_handles_duplicates_and_auto_activates() {
    use durio_protocol::app::{AddWorkspace, AddWorkspaceRefusal};

    let fx = fx();
    let git = crate::test_support::git::GitFixture::new();
    let frontend = fx.project("frontend");
    git.git_at(&frontend, &["init", "-b", "main"]);
    let backend = fx.project("backend");
    git.git_at(&backend, &["init", "-b", "main"]);
    let docs = fx.project("docs-non-git");
    std::fs::write(docs.join("README.md"), "# docs\n").unwrap();
    let other_active = fx.project("other-active");
    let other_archived = fx.project("other-archived");

    let (va, _) = opened(fx.open(&frontend).await);
    let project_id = va.workspace.project_id.clone();
    fx.workbench
        .rename_project(&project_id, "全栈工作台")
        .unwrap();

    // 1. 将第二个 Git 仓库与第三个非 Git 目录加入同一项目；已有 active_workspace_id 时不覆盖它。
    let add_backend = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(backend.clone())) })
        .await;
    let AddWorkspace::Added {
        view: vb,
        project: p_after_b,
        became_active: b_active,
        ..
    } = add_backend
    else {
        panic!("expected backend added: {add_backend:?}");
    };
    assert!(!b_active, "project already had an active workspace");
    assert_eq!(vb.workspace.project_id, project_id);
    assert_eq!(
        p_after_b.project.active_workspace_id.as_deref(),
        Some(va.workspace.id.as_str())
    );

    let add_docs = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(docs.clone())) })
        .await;
    let AddWorkspace::Added {
        view: vd,
        became_active: d_active,
        ..
    } = add_docs
    else {
        panic!("expected non-git docs dir added: {add_docs:?}");
    };
    assert!(!d_active);
    assert_eq!(vd.workspace.project_id, project_id);

    let listed = fx.workbench.list_project_workspaces(&project_id).unwrap();
    assert_eq!(listed.len(), 3);
    assert_eq!(
        listed
            .iter()
            .map(|item| (item.workspace.id.as_str(), item.active))
            .collect::<Vec<_>>(),
        vec![
            (va.workspace.id.as_str(), true),
            (vb.workspace.id.as_str(), false),
            (vd.workspace.id.as_str(), false),
        ]
    );
    assert!(listed.iter().all(|item| item.relocation.is_none()));

    // 2. 再次添加已在当前项目的目录：直接聚焦该 Workspace 并返回提示，不重复登记。
    let refocus = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(backend.clone())) })
        .await;
    let AddWorkspace::AlreadyInProject {
        view: focused,
        project: p_focused,
        notice,
    } = refocus
    else {
        panic!("expected AlreadyInProject: {refocus:?}");
    };
    assert_eq!(focused.workspace.id, vb.workspace.id);
    assert_eq!(
        p_focused.project.active_workspace_id.as_deref(),
        Some(vb.workspace.id.as_str())
    );
    assert!(notice.contains("已在当前项目中"), "{notice}");
    assert_eq!(
        fx.workbench
            .list_project_workspaces(&project_id)
            .unwrap()
            .len(),
        3
    );

    // 3. 添加已登记在其他活动项目的目录：拒绝重复登记，返回所属项目信息以供切换。
    let (v_other, _) = opened(fx.open(&other_active).await);
    fx.workbench
        .rename_project(&v_other.workspace.project_id, "其他活动项目")
        .unwrap();
    let dup_active = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(other_active.clone())) })
        .await;
    let AddWorkspace::BelongsToOtherProject {
        workspace: owner_ws,
        owner_project,
        owner_archived,
        notice,
    } = dup_active
    else {
        panic!("expected BelongsToOtherProject (active): {dup_active:?}");
    };
    assert_eq!(owner_ws.id, v_other.workspace.id);
    assert_eq!(owner_project.id, v_other.workspace.project_id);
    assert_eq!(owner_project.name, "其他活动项目");
    assert!(!owner_archived);
    assert!(notice.contains("其他活动项目"), "{notice}");

    // 4. 添加已登记在已归档项目的目录：如实披露归属该已归档项目，不静默重复登记也不静默取消归档。
    let (v_arch, _) = opened(fx.open(&other_archived).await);
    fx.workbench
        .rename_project(&v_arch.workspace.project_id, "归档旧项目")
        .unwrap();
    fx.workbench
        .archive_project(&v_arch.workspace.project_id, false)
        .unwrap();
    let dup_archived = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(other_archived.clone())) })
        .await;
    let AddWorkspace::BelongsToOtherProject {
        owner_project: arch_owner,
        owner_archived: is_arch,
        notice: arch_notice,
        ..
    } = dup_archived
    else {
        panic!("expected BelongsToOtherProject (archived): {dup_archived:?}");
    };
    assert_eq!(arch_owner.id, v_arch.workspace.project_id);
    assert!(arch_owner.archived_at.is_some());
    assert!(is_arch);
    assert!(
        arch_notice.contains("已归档项目 归档旧项目"),
        "{arch_notice}"
    );
    assert_eq!(
        fx.workbench.list_projects(false).unwrap().len(),
        2,
        "archived owner project was not silently unarchived"
    );

    // 5. 当目标项目原无 active_workspace_id 时，新加入目录自动成为活动 Workspace。
    fx.store.lock().unwrap().inject_failure_for_test(
        "INSERT INTO project (id, created_at, name, last_opened_at, active_workspace_id)
         VALUES ('empty-proj', 1, '空项目', 1, NULL);",
    );
    let fresh_dir = fx.project("first-dir");
    let added_empty = fx
        .workbench
        .add_workspace("empty-proj", async { Ok(Some(fresh_dir.clone())) })
        .await;
    let AddWorkspace::Added {
        view: v_first,
        project: p_first,
        became_active,
        ..
    } = added_empty
    else {
        panic!("expected Added on empty project: {added_empty:?}");
    };
    assert!(became_active);
    assert_eq!(
        p_first.project.active_workspace_id.as_deref(),
        Some(v_first.workspace.id.as_str())
    );

    // 6. 禁区目录经 workspace::check() 拒绝；向已归档／不存在项目添加在弹出面板前即拒绝。
    let refused_home = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(fx.home.clone())) })
        .await;
    assert!(matches!(
        refused_home,
        AddWorkspace::NotAdded {
            reason: AddWorkspaceRefusal::NotOpened {
                reason: NotOpenedReason::HomeDirectory
            },
            ..
        }
    ));
    let mut panel_opened = false;
    let refused_archived = fx
        .workbench
        .add_workspace(&v_arch.workspace.project_id, async {
            panel_opened = true;
            Ok(Some(fx.project("never-picked")))
        })
        .await;
    assert!(!panel_opened, "panel must not open for an archived project");
    assert!(matches!(
        refused_archived,
        AddWorkspace::NotAdded {
            reason: AddWorkspaceRefusal::ProjectArchived { .. },
            ..
        }
    ));
}

#[tokio::test]
async fn relocate_workspace_distinguishes_same_object_move_and_different_object_copy_per_q3() {
    use durio_protocol::app::{
        RelocateWorkspace, RelocateWorkspaceRefusal, RelocationBatchContinuity,
    };

    let fx = fx();
    let original_dir = fx.project("repo-orig");
    std::fs::write(original_dir.join("main.ts"), "export const v = 1;\n").unwrap();
    let other_dir = fx.project("other-proj");
    let (vo, _) = opened(fx.open(&other_dir).await);
    let (v1, _) = opened(fx.open(&original_dir).await);
    let ws_id = v1.workspace.id.clone();
    let project_id = v1.workspace.project_id.clone();
    seed_run_and_batch(&fx.store, &ws_id, "run-before-move", "batch-before-move");

    // 1. 目录仍可用时拒绝重新定位，且不打开目录面板。
    let mut panel_opened = false;
    let while_available = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async {
            panel_opened = true;
            Ok(Some(fx.project("unused")))
        })
        .await;
    assert!(!panel_opened, "available workspace must not open picker");
    assert!(matches!(
        while_available,
        RelocateWorkspace::NotRelocated {
            reason: RelocateWorkspaceRefusal::WorkspaceStillAvailable { .. },
            ..
        }
    ));

    // 2. 同一目录对象移动（mv）：原目录变为 Unavailable(Missing)。
    let moved_dir = fx.projects.join("repo-moved");
    std::fs::rename(&original_dir, &moved_dir).unwrap();

    // 选择已登记在另一项目的目录时拒绝并返回所属项目信息。
    let conflict = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async { Ok(Some(other_dir.clone())) })
        .await;
    assert!(matches!(
        conflict,
        RelocateWorkspace::NotRelocated {
            reason: RelocateWorkspaceRefusal::AlreadyRegistered {
                ref owner_project,
                owner_archived: false,
                ..
            },
            ..
        } if owner_project.id == vo.workspace.project_id
    ));

    // 选择移动后的同一目录对象：预演返回 same_directory_object == true。
    let preview_move = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async { Ok(Some(moved_dir.clone())) })
        .await;
    let RelocateWorkspace::NeedsConfirmation { preview } = preview_move else {
        panic!("expected relocate preview: {preview_move:?}");
    };
    assert_eq!(preview.workspace.id, ws_id);
    assert_eq!(preview.old_path, original_dir.to_str().unwrap());
    assert_eq!(preview.new_path, moved_dir.to_str().unwrap());
    assert!(
        preview.same_directory_object,
        "mv preserves (volume, object)"
    );
    assert!(preview.original_identity_known);
    assert_eq!(preview.historical_batch_count, 1);

    // 确认后原子更新路径，保留 workspace.id 与历史；历史批次保持可恢复（relocation_identity_broken == false）。
    let relocated_move = fx
        .workbench
        .confirm_relocate_workspace(&ws_id, &preview.confirmation)
        .await;
    let RelocateWorkspace::Relocated {
        view: moved_view,
        old_path,
        same_directory_object,
        relocation,
        ..
    } = relocated_move
    else {
        panic!("expected Relocated after confirm: {relocated_move:?}");
    };
    assert_eq!(moved_view.workspace.id, ws_id);
    assert_eq!(moved_view.workspace.root_path, moved_dir.to_str().unwrap());
    assert_eq!(old_path, original_dir.to_str().unwrap());
    assert!(same_directory_object);
    assert_eq!(
        relocation.batch_restore_continuity,
        RelocationBatchContinuity::Preserved
    );
    assert_eq!(relocation.identity_changed_at, None);
    assert_eq!(relocation.read_only_batch_count, 0);
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-before-move")
            .unwrap(),
        Some(false)
    );

    // 3. 不同目录对象拷贝：新建拷贝目录并删掉旧目录。
    let copied_dir = fx.project("repo-copied");
    std::fs::write(copied_dir.join("main.ts"), "export const v = 1;\n").unwrap();
    std::fs::remove_dir_all(&moved_dir).unwrap();

    let preview_copy = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async { Ok(Some(copied_dir.clone())) })
        .await;
    let RelocateWorkspace::NeedsConfirmation {
        preview: copy_preview,
    } = preview_copy
    else {
        panic!("expected copy preview: {preview_copy:?}");
    };
    assert!(
        !copy_preview.same_directory_object,
        "a copied directory has a different object identity"
    );
    assert!(copy_preview.original_identity_known);
    assert_eq!(copy_preview.historical_batch_count, 1);

    let relocated_copy = fx
        .workbench
        .confirm_relocate_workspace(&ws_id, &copy_preview.confirmation)
        .await;
    let RelocateWorkspace::Relocated {
        view: copied_view,
        same_directory_object: copy_same,
        relocation: copy_reloc,
        ..
    } = relocated_copy
    else {
        panic!("expected Relocated for copy: {relocated_copy:?}");
    };
    assert_eq!(copied_view.workspace.id, ws_id);
    assert_eq!(
        copied_view.workspace.root_path,
        copied_dir.to_str().unwrap()
    );
    assert!(!copy_same);
    assert_eq!(
        copy_reloc.batch_restore_continuity,
        RelocationBatchContinuity::ReadOnlyBeforeBreak
    );
    assert_eq!(
        copy_reloc.identity_changed_at,
        Some(copy_reloc.relocated_at)
    );
    assert_eq!(copy_reloc.read_only_batch_count, 1);
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-before-move")
            .unwrap(),
        Some(true),
        "Q3: pre-relocation batch must be marked read-only / non-restorable"
    );

    // 4. 重新定位后新产生的批次保持可恢复；随后再做同对象移动时，旧断点与只读标记保持不变。
    seed_run_and_batch(&fx.store, &ws_id, "run-after-copy", "batch-after-copy");
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-after-copy")
            .unwrap(),
        Some(false),
        "batches created after relocation stay restorable"
    );
    let moved_again = fx.projects.join("repo-copied-moved");
    std::fs::rename(&copied_dir, &moved_again).unwrap();
    let RelocateWorkspace::NeedsConfirmation { preview: p3 } = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async { Ok(Some(moved_again.clone())) })
        .await
    else {
        panic!("expected preview for subsequent move");
    };
    assert!(p3.same_directory_object);
    let RelocateWorkspace::Relocated {
        relocation: r3,
        same_directory_object: s3,
        ..
    } = fx
        .workbench
        .confirm_relocate_workspace(&ws_id, &p3.confirmation)
        .await
    else {
        panic!("expected confirm for subsequent move");
    };
    assert!(s3);
    assert_eq!(r3.identity_changed_at, copy_reloc.identity_changed_at);
    assert!(r3.relocated_at > copy_reloc.relocated_at);
    assert_eq!(r3.read_only_batch_count, 1);
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-before-move")
            .unwrap(),
        Some(true)
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-after-copy")
            .unwrap(),
        Some(false)
    );
    let listed = fx.workbench.list_project_workspaces(&project_id).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].relocation, Some(r3));
}

#[tokio::test]
async fn relocate_never_auto_reuses_replaced_directory_and_detects_toctou_target_swap() {
    use durio_protocol::app::{AddWorkspace, RelocateWorkspace, RelocateWorkspaceRefusal};

    let fx = fx();
    let dir = fx.project("repo-replaced");
    let (v1, _) = opened(fx.open(&dir).await);
    let ws_id = v1.workspace.id.clone();

    // 原路径上的目录被替换：不可用原因为 Replaced，绝不自动复用旧身份。
    let moved_orig = fx.projects.join("repo-original-away");
    std::fs::rename(&dir, &moved_orig).unwrap();
    std::fs::create_dir(&dir).unwrap();
    assert_eq!(
        unavailable(&fx.current().unwrap()),
        &DirectoryProblem::Replaced
    );

    // 经 add_workspace 添加被替换路径上的新目录不会复用旧 workspace（分配全新 id）。
    let (other_ws, _) = opened(fx.open(&fx.project("other")).await);
    let added = fx
        .workbench
        .add_workspace(&other_ws.workspace.project_id, async {
            Ok(Some(dir.clone()))
        })
        .await;
    let AddWorkspace::Added {
        view: replacement, ..
    } = added
    else {
        panic!(
            "replaced path at different object identity must register fresh workspace: {added:?}"
        );
    };
    assert_ne!(replacement.workspace.id, ws_id);

    // TOCTOU：预演和确认之间若新目录被调包成另一个目录对象，确认必须拒绝并报 TargetChanged。
    let target = fx.project("relocate-target");
    let RelocateWorkspace::NeedsConfirmation { preview } = fx
        .workbench
        .preview_relocate_workspace(&ws_id, async { Ok(Some(target.clone())) })
        .await
    else {
        panic!("expected preview on unavailable replaced workspace");
    };
    assert!(!preview.same_directory_object);
    let swapped_away = fx.projects.join("relocate-target-away");
    std::fs::rename(&target, &swapped_away).unwrap();
    std::fs::create_dir(&target).unwrap();

    let after_swap = fx
        .workbench
        .confirm_relocate_workspace(&ws_id, &preview.confirmation)
        .await;
    assert!(matches!(
        after_swap,
        RelocateWorkspace::NotRelocated {
            reason: RelocateWorkspaceRefusal::TargetChanged { .. },
            ..
        }
    ));
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .workspace_root(&ws_id)
            .unwrap()
            .unwrap()
            .0,
        dir.to_str().unwrap(),
        "failed confirmation leaves original workspace untouched"
    );
}

#[tokio::test]
async fn workbench_multi_root_primitives_resolve_and_publish_by_explicit_workspace_id() {
    use durio_protocol::app::AddWorkspace;
    use std::sync::mpsc;
    use std::time::Duration;

    let fx = fx();
    let dir_a = fx.project("root-a");
    let dir_b = fx.project("root-b");
    let (va, _) = opened(fx.open(&dir_a).await);
    let project_id = va.workspace.project_id.clone();
    let AddWorkspace::Added { view: vb, .. } = fx
        .workbench
        .add_workspace(&project_id, async { Ok(Some(dir_b.clone())) })
        .await
    else {
        panic!("expected second workspace added");
    };
    // 当前活动 Workspace 仍是 A，但多根原语可以显式解析 B。
    assert_eq!(fx.current().unwrap().workspace.id, va.workspace.id);
    assert_eq!(
        fx.workbench.root_of(&va.workspace.id).unwrap(),
        Ok(dir_a.clone())
    );
    assert_eq!(
        fx.workbench.root_of(&vb.workspace.id).unwrap(),
        Ok(dir_b.clone())
    );
    assert_eq!(
        fx.workbench.root_of("missing-ws").unwrap(),
        Err(FileRefusal::NoWorkspace)
    );

    // 验证 begin_publication_for 绑定显式 workspace 的 WriteScope：
    // 对 A 持有的基线捕获不阻塞对 B 的发布；对 B 持有的基线捕获会先让 B 发布等待。
    let writes = WriteCoordinator::new();
    let root_a = check(&dir_a, fx.workbench.protected()).unwrap();
    let root_b = check(&dir_b, fx.workbench.protected()).unwrap();
    let capture_a = writes
        .protect_baseline(&WriteScope::new(root_a.path(), Some(root_a.identity())))
        .await;
    let (published_b, lease_b) = fx
        .workbench
        .begin_publication_for(&vb.workspace.id, &writes)
        .unwrap()
        .expect("capture on A does not block publication on non-overlapping B");
    assert_eq!(published_b.id, vb.workspace.id);
    drop(lease_b);
    drop(capture_a);

    let capture_b = writes
        .protect_baseline(&WriteScope::new(root_b.path(), Some(root_b.identity())))
        .await;
    let workbench_b = Workbench::new(
        fx.store.clone(),
        ProtectedDirs::new(&fx.home, fx.area.root()),
    );
    let writes_b = writes.clone();
    let wb_id = vb.workspace.id.clone();
    let (done_tx, done_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let res = workbench_b
            .begin_publication_for(&wb_id, &writes_b)
            .unwrap()
            .unwrap();
        done_tx.send(res.0.id).unwrap();
    });
    assert!(
        done_rx.recv_timeout(Duration::from_millis(80)).is_err(),
        "overlapping capture on B must hold begin_publication_for(B)"
    );
    drop(capture_b);
    assert_eq!(
        done_rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        vb.workspace.id
    );
    handle.join().unwrap();

    // 软移除的 Workspace 不再被 root_of 或 begin_publication_for 接受；目录消失返回 WorkspaceUnavailable。
    std::fs::remove_dir(&dir_b).unwrap();
    assert!(matches!(
        fx.workbench.root_of(&vb.workspace.id).unwrap(),
        Err(FileRefusal::WorkspaceUnavailable {
            problem: DirectoryProblem::Missing { .. }
        })
    ));
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE workspace SET removed_at = 123 WHERE id = '{}'",
        vb.workspace.id
    ));
    assert_eq!(
        fx.workbench.root_of(&vb.workspace.id).unwrap(),
        Err(FileRefusal::NoWorkspace)
    );
    assert!(matches!(
        fx.workbench
            .begin_publication_for(&vb.workspace.id, &writes)
            .unwrap(),
        Err(FileRefusal::NoWorkspace)
    ));
}

#[tokio::test]
async fn relocating_an_unverified_legacy_workspace_treats_object_identity_as_broken() {
    use durio_protocol::app::{RelocateWorkspace, RelocationBatchContinuity};

    let fx = fx();
    let dir = fx.project("legacy-dir");
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "INSERT INTO project (id, created_at, name, last_opened_at) VALUES ('p-legacy', 1, 'legacy', 1);
         INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
             VALUES ('w-legacy', 'p-legacy', '{}', 1, NULL, NULL);
         UPDATE project SET active_workspace_id = 'w-legacy' WHERE id = 'p-legacy';",
        dir.to_str().unwrap()
    ));
    seed_run_and_batch(&fx.store, "w-legacy", "run-legacy", "batch-legacy");

    let RelocateWorkspace::NeedsConfirmation { preview } = fx
        .workbench
        .preview_relocate_workspace("w-legacy", async { Ok(Some(dir.clone())) })
        .await
    else {
        panic!("expected preview for unverified legacy workspace");
    };
    assert_eq!(preview.problem, DirectoryProblem::Unverified);
    assert!(!preview.original_identity_known);
    assert!(!preview.same_directory_object);
    assert_eq!(preview.historical_batch_count, 1);

    let RelocateWorkspace::Relocated {
        same_directory_object,
        relocation,
        ..
    } = fx
        .workbench
        .confirm_relocate_workspace("w-legacy", &preview.confirmation)
        .await
    else {
        panic!("expected confirm to succeed");
    };
    assert!(!same_directory_object);
    assert_eq!(
        relocation.batch_restore_continuity,
        RelocationBatchContinuity::ReadOnlyBeforeBreak
    );
    assert_eq!(relocation.read_only_batch_count, 1);
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .batch_relocation_identity_broken("batch-legacy")
            .unwrap(),
        Some(true)
    );
}

#[tokio::test]
async fn select_workspace_updates_active_workspace_and_rejects_unknown_or_removed() {
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};

    let fx = fx();
    let dir_a = fx.project("ws-a");
    let dir_b = fx.project("ws-b");

    let OpenWorkspace::Opened {
        view: va, project, ..
    } = fx.workbench.open(async { Ok(Some(dir_a.clone())) }).await
    else {
        panic!("expected opened dir_a");
    };
    let AddWorkspace::Added { view: vb, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(dir_b.clone())) })
        .await
    else {
        panic!("expected added dir_b");
    };
    assert_eq!(
        fx.workbench.current().unwrap().unwrap().workspace.id,
        va.workspace.id
    );

    let updated = fx.workbench.select_workspace(&vb.workspace.id).unwrap();
    assert_eq!(
        updated.project.active_workspace_id.as_deref(),
        Some(vb.workspace.id.as_str())
    );
    assert_eq!(
        updated
            .active_workspace
            .as_ref()
            .map(|w| w.workspace.id.as_str()),
        Some(vb.workspace.id.as_str())
    );
    assert_eq!(
        fx.workbench.current().unwrap().unwrap().workspace.id,
        vb.workspace.id
    );

    let missing_err = fx.workbench.select_workspace("missing-ws").unwrap_err();
    assert!(missing_err.contains("missing-ws"), "{missing_err}");

    fx.store
        .lock()
        .unwrap()
        .remove_workspace(&va.workspace.id, |_| None)
        .unwrap();
    let removed_err = fx.workbench.select_workspace(&va.workspace.id).unwrap_err();
    assert!(removed_err.contains("移除"), "{removed_err}");
}
