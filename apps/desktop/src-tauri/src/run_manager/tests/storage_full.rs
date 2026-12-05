//! 票 171（Wave 1）端到端回归测试：
//! - 多卷 `statfs` 预检（应用数据区卷 / Workspace 卷）与动作点复检、绝不伪造 Accepted、重检绝不自动重放
//! - 绕过预检后的真实 `ENOSPC` / `SQLITE_FULL`（`PRAGMA max_page_count`）分类与隔离（绝不误报损坏）
//! - 已 Accepted / 已派发后满盘时 `Settle::record` 保留批次证据与未决写入归属
//! - 模型服务撤权在写失败时内存立即封禁 + 停止在途 Run + 跨重启隔离重放
//! - `confirm_process_release` 在满盘下拒绝放手、`record_process` 与 `recovery::settle_left` 失败不静默吞错

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use durio_protocol::app::{
    ModelServiceChange, ModelServiceState, StorageFullSource, StorageVolumeRole, TurnSubmission,
};

use super::*;

#[test]
fn sqlite_full_on_core_store_trips_storage_full_gate_without_triggering_corruption_halt() {
    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;
    let gate = store.storage_full();
    assert!(!gate.is_active());
    assert!(!store.is_corrupt_halted());

    // 用真实的 SQLite PRAGMA max_page_count = 1 触发真实 SQLITE_FULL (code 13)。
    store.inject_failure_for_test("PRAGMA max_page_count = 1;");
    let large_payload = "x".repeat(32 * 1024);
    let err = store
        .save_model_settings(&durio_protocol::app::ModelSettings {
            label: large_payload,
            base_url: "http://127.0.0.1:9/v1".into(),
            model_id: "m".into(),
            credential_name: "c".into(),
        })
        .expect_err("PRAGMA max_page_count=1 must return real SQLITE_FULL");
    assert_eq!(
        crate::storage_gate::classify_sqlite_error(&err),
        crate::storage_gate::StorageErrorKind::DiskFull,
        "expected DiskFull, got {err:?}"
    );
    let snap = gate.snapshot();
    let state = snap
        .state
        .expect("StorageFullGate must trip on SQLITE_FULL");
    assert_eq!(state.source, StorageFullSource::SqliteFull);
    assert!(
        !store.is_corrupt_halted(),
        "SQLITE_FULL must NEVER trip StoreCorruptionGate"
    );
}

#[tokio::test]
async fn multi_volume_preflight_blocks_start_run_on_workspace_volume_and_recheck_never_auto_replays()
 {
    let fx = fx().await;
    let gate = fx.store.lock().unwrap().storage_full();
    let ws_free = Arc::new(AtomicU64::new(16 * 1024 * 1024));
    let ws_free_probe = ws_free.clone();
    let ws_root = fx.workspace.clone();
    gate.set_probe_for_test(Arc::new(move |p: &Path| {
        if p.starts_with(&ws_root) {
            Ok(durio_platform::VolumeSpace {
                volume_id: "fs:workspace-vol".into(),
                mount_point: "/Volumes/Workspace".into(),
                available_bytes: ws_free_probe.load(Ordering::SeqCst),
                total_bytes: 100 * 1024 * 1024 * 1024,
            })
        } else {
            Ok(durio_platform::VolumeSpace {
                volume_id: "fs:app-vol".into(),
                mount_point: "/".into(),
                available_bytes: 10 * 1024 * 1024 * 1024,
                total_bytes: 100 * 1024 * 1024 * 1024,
            })
        }
    }));

    let err = fx
        .manager
        .start_run(&TurnSubmission {
            workspace_id: fx.workspace_id.clone(),
            task_id: None,
            input: "hello".into(),
            idempotency_key: "key-low-ws".into(),
            attachments: Vec::new(),
            gate_decision: None,
        })
        .expect_err("low workspace volume must block start_run and never fake Accepted");
    assert!(err.contains("磁盘空间不足"), "{err}");
    assert_eq!(
        fx.store.lock().unwrap().row_count_for_test("run"),
        0,
        "refused submission must create zero Run rows"
    );
    let snap = gate.snapshot();
    let state = snap.state.expect("gate must be active");
    assert_eq!(state.source, StorageFullSource::Preflight);
    assert!(
        state
            .volumes
            .iter()
            .any(|v| v.role == StorageVolumeRole::Workspace),
        "{:?}",
        state.volumes
    );
    assert!(
        fx.manager
            .readiness()
            .blocked
            .as_deref()
            .unwrap_or("")
            .contains("磁盘空间不足"),
        "{:?}",
        fx.manager.readiness()
    );
    assert!(
        fx.events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, UiEvent::StorageFull(s) if s.state.is_some())),
        "UiEvent::StorageFull must be pushed to frontend"
    );

    // 恢复 Workspace 卷空间并重新检测：门禁解封，但绝不自动重放被拒 Run。
    ws_free.store(4 * 1024 * 1024 * 1024, Ordering::SeqCst);
    let cleared = gate.recheck();
    assert!(cleared.state.is_none());
    assert!(cleared.generation > snap.generation);
    assert_eq!(
        fx.store.lock().unwrap().row_count_for_test("run"),
        0,
        "recheck must never auto-replay previously rejected Run"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn bypassed_preflight_enospc_blocks_start_run_and_preserves_batch_lease_on_settle_enospc() {
    let fx = fx().await;
    let gate = fx.store.lock().unwrap().storage_full();
    let blobs = fx.panel_parts.2.clone();

    // 1. 绕过预检直接命中 Blob ENOSPC：start_run 拒绝且绝不伪造 Accepted。
    blobs.fail_puts_with_enospc_for_test(None);
    let err = fx
        .manager
        .start_run(&TurnSubmission {
            workspace_id: fx.workspace_id.clone(),
            task_id: None,
            input: "hello".into(),
            idempotency_key: "key-enospc-start".into(),
            attachments: Vec::new(),
            gate_decision: None,
        })
        .expect_err("ENOSPC during prompt blob write must reject start_run");
    assert!(err.contains("空间") || err.contains("No space"), "{err}");
    assert_eq!(fx.store.lock().unwrap().row_count_for_test("run"), 0);
    assert_eq!(
        gate.snapshot().state.as_ref().map(|s| s.source),
        Some(StorageFullSource::Enospc)
    );

    // 恢复并解封，执行一次写入 Run：基线捕获完成后，在批次结算前注入真实 ENOSPC。
    blobs.clear_enospc_for_test();
    assert!(gate.recheck().state.is_none());

    let run = fx.start("durio-fake:shell-slow");
    let (_tool_id, _sup, _shell) = fx.slow_command_running(&run.id).await;
    // 命令已经开始（ChangeBatch 基线已捕获并打开）；在工作区写入新内容并让 Settle::record 捕获结果时命中真实 ENOSPC。
    std::fs::write(
        fx.workspace.join("settle-enospc.txt"),
        "SETTLE_ENOSPC_PAYLOAD\n",
    )
    .unwrap();
    blobs.fail_puts_with_enospc_for_test(Some("SETTLE_ENOSPC_PAYLOAD"));
    let _ = fx.manager.stop_run(&run.id);
    let detail = fx.finished(&run.id).await;

    // 等待 Settle::record 后台任务落入 completion 问题列表并触发 StorageFullGate。
    for _ in 0..200 {
        if !fx.manager.unsettled_leases.lock().unwrap().is_empty() && gate.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        gate.is_active(),
        "ENOSPC during Settle::record must trip StorageFullGate"
    );
    assert!(
        !fx.manager.unsettled_leases.lock().unwrap().is_empty(),
        "Settle::record ENOSPC must retain WriteLease in unsettled_leases instead of silently releasing it"
    );
    assert!(
        !detail.run.id.is_empty(),
        "run record and batch baseline remain preserved"
    );
    let batches = fx
        .store
        .lock()
        .unwrap()
        .review_batches(&fx.workspace_id)
        .unwrap();
    assert_eq!(
        batches.len(),
        1,
        "ChangeBatch baseline evidence must be preserved intact on settle ENOSPC"
    );
    assert!(
        batches[0].result.is_none(),
        "failed settle must not fabricate a batch result"
    );

    blobs.clear_enospc_for_test();
    fx.shutdown().await;
}

#[tokio::test]
async fn model_service_revocation_under_write_failure_seals_stops_run_and_reconciles_across_restart()
 {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let service_id = fx
        .store
        .lock()
        .unwrap()
        .model_settings()
        .unwrap()
        .unwrap()
        .service_id;

    let run = fx.start("durio-fake:shell-slow");
    let (_tool_id, _, shell) = fx.slow_command_running(&run.id).await;

    // 注入 model_service_change 写失败，模拟满盘无法耐久写撤权。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_model_service_revoke BEFORE INSERT ON model_service_change
         BEGIN SELECT RAISE(ABORT, 'injected model service revoke write failure'); END",
    );

    let err = fx
        .manager
        .change_model_service(ModelServiceChange::Revoke)
        .expect_err("unpersisted model service revocation must report write failure honestly");
    assert!(
        err.contains("injected model service revoke write failure"),
        "{err}"
    );
    // 内存授权与模型服务读取边界必须立即封禁，不绕过。
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .model_service_state(service_id)
            .unwrap(),
        ModelServiceState::Revoked
    );
    assert!(
        fx.manager
            .readiness()
            .blocked
            .as_deref()
            .unwrap_or("")
            .contains("撤销"),
        "{:?}",
        fx.manager.readiness()
    );
    // 依赖该服务的在途 Run 与命令进程必须仍然被停止。
    assert!(gone(shell).await);
    fx.finished(&run.id).await;

    // 满盘 / 写失败下对已被隔离撤销的模型服务调用 Enable 绝不可绕过门禁或清掉 RevocationQuarantine（#36 #6）。
    let gate = fx.store.lock().unwrap().storage_full();
    gate.record_disk_full(
        StorageFullSource::SqliteFull,
        fx.area.root(),
        StorageVolumeRole::AppData,
        "simulated full before enable",
    );
    let enable_full_err = fx
        .manager
        .change_model_service(ModelServiceChange::Enable)
        .expect_err("Enable must be refused while StorageFullGate is active");
    assert!(
        enable_full_err.contains("磁盘空间不足"),
        "{enable_full_err}"
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .model_service_state(service_id)
            .unwrap(),
        ModelServiceState::Revoked,
        "failed Enable under StorageFullGate must keep RevocationQuarantine active"
    );

    // 即使门禁已清除，只要 SQLite 写入 model_service_change 仍失败，Enable 也绝不能靠“DB 仍为 Enabled”走空事务绕过并清掉隔离。
    assert!(gate.recheck().state.is_none());
    let enable_write_err = fx
        .manager
        .change_model_service(ModelServiceChange::Enable)
        .expect_err("Enable on quarantined revoked service must force a real durable write");
    assert!(
        enable_write_err.contains("injected model service revoke write failure"),
        "{enable_write_err}"
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .model_service_state(service_id)
            .unwrap(),
        ModelServiceState::Revoked,
        "failed durable write during Enable must keep RevocationQuarantine active"
    );

    // 模拟重启：先保留触发器（磁盘仍不可写）时重放失败但隔离仍生效；解除触发器后重放落盘并清除隔离文件。
    let reloaded_still_full = crate::storage_gate::RevocationQuarantine::load(fx.area.clone());
    assert_eq!(
        reloaded_still_full.model_service_state(service_id),
        Some(ModelServiceState::Revoked)
    );
    {
        let mut store = fx.store.lock().unwrap();
        assert_eq!(reloaded_still_full.reconcile_into(&mut store), 0);
        assert_eq!(
            reloaded_still_full.model_service_state(service_id),
            Some(ModelServiceState::Revoked),
            "failed replay on restart must keep quarantine active"
        );
        store.inject_failure_for_test("DROP TRIGGER fail_model_service_revoke;");
        assert_eq!(reloaded_still_full.reconcile_into(&mut store), 1);
        assert_eq!(reloaded_still_full.model_service_state(service_id), None);
        assert_eq!(
            store.model_service_state(service_id).unwrap(),
            ModelServiceState::Revoked
        );
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn confirm_process_release_refuses_on_disk_full_and_record_process_reports_gap() {
    let fx = fx().await;
    let gate = fx.store.lock().unwrap().storage_full();

    // 1. record_process 写库失败不吞错：记入 completion 问题并写 Run trace_gap。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_tool_process BEFORE UPDATE OF process_leader ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected process_leader write failure'); END",
    );
    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    for _ in 0..100 {
        let updated = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if updated
            .run
            .trace_gap
            .as_deref()
            .is_some_and(|g| g.contains("injected process_leader write failure"))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let after = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert!(
        after
            .run
            .trace_gap
            .as_deref()
            .unwrap_or("")
            .contains("injected process_leader write failure"),
        "record_process failure must not be swallowed: {:?}",
        after.run.trace_gap
    );
    assert_eq!(detail.run.id, after.run.id);

    // 2. confirm_process_release 在满盘门禁激活时直接拒绝，绝不放手 recovered_holds。
    gate.record_disk_full(
        StorageFullSource::SqliteFull,
        fx.area.root(),
        StorageVolumeRole::AppData,
        "simulated full before confirm_process_release",
    );
    let err = fx
        .manager
        .confirm_process_release(&durio_protocol::recovery::ConfirmProcessRelease {
            run_id: Some(run.id.clone()),
            recovery_id: "rec-any".into(),
            target: durio_protocol::recovery::RecoveryTarget::ToolCall {
                tool_call_id: "tc-any".into(),
            },
            processes_stopped: true,
            note: "user checked".into(),
        })
        .expect_err("confirm_process_release must refuse when StorageFullGate is active");
    assert!(err.contains("磁盘空间不足"), "{err}");

    fx.shutdown().await;
}

/// 票 171（B15）：经真实 `RunManager::start` 崩溃恢复入口触发 `settle_left` 写库失败，
/// 核实 `recovered_holds` 保留写入占槽（同目录新写入无法抢占）且 `finish_background` 记录收束问题。
#[tokio::test]
async fn settle_left_write_failure_retains_recovered_holds_and_records_completion_problem() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-ok");
    let detail = fx.finished(&run.id).await;
    let tool_id = detail.tool_calls[0].id.clone();

    // 在核心库中留下一个未收束的崩溃残留 ToolCall（不存在的 PID + started_micros 使 collect_orphan 立即收束并回写 collection），
    // 并注入仅阻止终态回写 collection 的触发器，再拉起真实的第二个 `RunManager::start` 驱动崩溃恢复链路。
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE tool_call
         SET state = 'running', exit_code = NULL, output_blob = NULL, ended_at = NULL, process_leader = 999999, process_started = 1,
             collection = '{{\"state\":\"pending\",\"running\":[],\"detail\":\"pending\"}}'
         WHERE id = '{tool_id}';
         CREATE TRIGGER fail_settle_left BEFORE UPDATE OF collection ON tool_call
         WHEN NEW.id = '{tool_id}' AND json_extract(NEW.collection, '$.state') != 'pending'
         BEGIN SELECT RAISE(ABORT, 'injected settle_left write failure'); END"
    ));

    let exec_area2 = tempfile::tempdir().unwrap();
    let tools2 = tempfile::tempdir().unwrap();
    let home = fx.data.join("synthetic-account-home");
    let supervisors2 = Arc::new(crate::supervisor::SupervisorHub::start(
        fx.area.clone(),
        crate::supervisor::SupervisorLaunch {
            program: crate::test_support::supervisor_program(),
            exec_area: exec_area2.path().to_path_buf(),
        },
        home.clone(),
    ));
    let toolchain2 = crate::test_support::registered_toolchain_with_clt(
        tools2.path(),
        &fx.area,
        exec_area2.path(),
        &fx.store,
        tools2.path().join("CommandLineTools"),
    )
    .await;
    let buffers2 = crate::buffers::Buffers::new(fx.store.clone(), Arc::new(|_| {}));
    let workbench2 = Arc::new(crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    ));
    let writes2 = crate::write_lease::WriteCoordinator::new();
    let terminals2 = crate::terminal::Terminals::new(crate::terminal::TerminalDeps {
        store: fx.store.clone(),
        supervisors: supervisors2.clone(),
        toolchain: toolchain2.clone(),
        workbench: workbench2,
        writes: writes2.clone(),
        notify: Arc::new(|_| {}),
        open_url: Arc::new(|_| Ok(())),
    });
    let blobs2 = Arc::new(BlobStore::new(fx.area.clone()));
    let gateway2 = crate::gateway::Gateway::start(crate::gateway::GatewayLaunch {
        program: std::path::PathBuf::from("/usr/bin/false"),
        ..crate::gateway::GatewayLaunch::development(fx.area.clone())
    });
    let recovered = RunManager::start(crate::run_manager::RunDeps {
        store: fx.store.clone(),
        blobs: blobs2,
        supervisors: supervisors2,
        toolchain: toolchain2,
        writes: writes2,
        buffers: buffers2,
        terminals: terminals2,
        model: Arc::new(crate::model_service::ModelSources::unconfigured()),
        retry: TEST_RETRY,
        gateway: gateway2.link(),
        frames: gateway2.take_frames().unwrap(),
        tool_reads: gateway2.take_tool_reads().unwrap(),
        notify: Box::new(|_| {}),
    })
    .await
    .unwrap();

    let holder = crate::store::Holder::ToolCall(tool_id.clone());
    for _ in 0..150 {
        if recovered
            .recovered_holds
            .lock()
            .unwrap()
            .contains_key(&holder)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        recovered
            .recovered_holds
            .lock()
            .unwrap()
            .contains_key(&holder),
        "failed settle_left via real RunManager::start must retain holds in recovered_holds"
    );
    let problems = recovered.finish_background(false).await;
    assert!(
        problems
            .iter()
            .any(|p| p.contains("injected settle_left write failure")),
        "settle_left failure via real RunManager::start must be recorded in completion problems: {problems:?}"
    );
    gateway2.shutdown().await;
    drop(recovered);
    fx.shutdown().await;
}

/// 票 171（B8）：验证 `SQLITE_IOERR_WRITE + ENOSPC` 经 `CoreStore::observe_sqlite_error` 保留真实 `os_errno`、
/// 正确归类为 `StorageErrorKind::DiskFull` 并激活 `StorageFullGate`（不误触发损坏只读停写）。
#[test]
fn sqlite_ioerr_write_with_enospc_classifies_as_disk_full_via_core_store_errno_capture() {
    let dir = tempfile::tempdir().unwrap();
    let area = Arc::new(crate::data_area::AppDataArea::acquire(dir.path()).unwrap());
    let (store, _) = CoreStore::open(area).unwrap();
    let gate = store.storage_full();
    let corruption = store.corruption();

    let ioerr_write = rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error {
            code: rusqlite::ErrorCode::SystemIoFailure,
            extended_code: rusqlite::ffi::SQLITE_IOERR_WRITE,
        },
        Some("disk I/O error".into()),
    );
    store.set_last_sqlite_errno_for_test(rusqlite::ffi::SQLITE_IOERR_WRITE, libc::ENOSPC);
    assert_eq!(
        store.observe_sqlite_error(&ioerr_write, "测试 IOERR_WRITE + ENOSPC"),
        crate::storage_gate::StorageErrorKind::DiskFull,
        "CoreStore must classify SQLITE_IOERR_WRITE + ENOSPC as DiskFull using captured os_errno"
    );
    assert!(gate.is_active(), "DiskFull must activate StorageFullGate");
    assert!(
        corruption.status().is_none(),
        "DiskFull must NOT trigger StoreCorruptionGate"
    );

    // 不带 ENOSPC（如 EIO）的 SQLITE_IOERR_WRITE 绝不可误归类为 DiskFull。
    assert!(gate.recheck().state.is_none());
    store.set_last_sqlite_errno_for_test(rusqlite::ffi::SQLITE_IOERR_WRITE, libc::EIO);
    assert_eq!(
        store.observe_sqlite_error(&ioerr_write, "测试 IOERR_WRITE + EIO"),
        crate::storage_gate::StorageErrorKind::IoOther
    );
    assert!(!gate.is_active());
}
