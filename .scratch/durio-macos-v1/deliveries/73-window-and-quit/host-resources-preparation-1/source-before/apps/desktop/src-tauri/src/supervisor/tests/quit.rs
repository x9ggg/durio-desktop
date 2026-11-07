//! 73：握手前的子进程也必须由 hub 保持实际回收结果。
use super::*;
use crate::run_manager::GatedSupervisor;

fn isolated_hub(dirs: &Dirs, program: PathBuf) -> Arc<SupervisorHub> {
    let home = dirs.exec_area.path().join("account-home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let area = Arc::new(AppDataArea::acquire(dirs.data.path()).unwrap());
    Arc::new(
        SupervisorHub::start_with_home(
            area,
            SupervisorLaunch {
                program,
                exec_area: dirs.exec_area.path().to_path_buf(),
            },
            home,
        )
        .unwrap(),
    )
}

#[tokio::test]
async fn a_failed_handshake_retains_the_actual_child_collection() {
    let dirs = Dirs::new();
    let gate = GatedSupervisor::exiting();
    let hub = isolated_hub(&dirs, gate.program());
    assert_eq!(hub.self_check().await, IsolationCheck::Passed);
    let launching = tokio::spawn({
        let hub = hub.clone();
        async move { hub.spawn("failed-handshake").await }
    });
    let pid = gate.started().await;
    gate.open();
    let result = launching.await.unwrap();
    hub.close();
    let report = hub.wait_completion().await;

    assert!(
        result
            .as_ref()
            .is_err_and(|error| error.contains("握手前退出"))
    );
    assert!(unpoisoned(&hub.pending).is_empty());
    assert!(
        report.pending.is_empty(),
        "the finite child and its log finish: {report:?}"
    );
    assert!(
        report.exits.iter().any(|exit| exit.pid == pid
            && matches!(
                exit.collection,
                Collected::OnTerminate | Collected::AfterKill
            )),
        "the failed handshake must retain its own actual child collection, not only the self-check: pid={pid}, {report:?}"
    );
    assert!(
        report.problems().is_empty(),
        "a naturally exited collected child is not a second failed termination: {report:?}"
    );
}

#[tokio::test]
async fn canceling_a_handshake_wait_keeps_child_ownership_until_its_real_collection() {
    let dirs = Dirs::new();
    let gate = GatedSupervisor::new();
    let hub = isolated_hub(&dirs, gate.program());
    assert_eq!(hub.self_check().await, IsolationCheck::Passed);
    let launching = tokio::spawn({
        let hub = hub.clone();
        async move { hub.spawn("canceled-handshake").await }
    });
    let pid = gate.started().await;
    launching.abort();
    assert!(matches!(launching.await, Err(error) if error.is_cancelled()));
    // 即使回归使包装器未及时退出，打开闸门后它也会真实连接或结束，不遗留无限等待。
    gate.open();
    hub.close();
    let report = hub.wait_completion().await;
    let pending_empty = unpoisoned(&hub.pending).is_empty();
    let still_running = durio_platform::current()
        .running_process(pid)
        .unwrap()
        .is_some();

    assert!(
        !still_running,
        "the abandoned caller does not abandon its actual child {pid}"
    );
    assert!(
        report.exits.iter().any(|exit| exit.pid == pid
            && matches!(
                exit.collection,
                Collected::OnTerminate | Collected::AfterKill
            )),
        "canceling the caller must retain actual collection of the pre-handshake child: pid={pid}, {report:?}"
    );
    assert!(
        pending_empty,
        "canceling the wait must remove its pending handshake token"
    );
    assert!(
        report.pending.is_empty(),
        "the hub retains handles until completion: {report:?}"
    );
}
