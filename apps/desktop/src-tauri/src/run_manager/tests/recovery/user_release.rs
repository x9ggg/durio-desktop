//! 72-A：只用合成历史，经真实 Host 重开、确认、审阅和写入协调入口验证。

use durio_protocol::recovery::{ConfirmProcessRelease, RecoveryTarget};

use super::*;

#[tokio::test]
#[ignore = "仅供新native72a双guard方案预置合成历史；固定新路径与marker，绝不启动命令或模型"]
async fn seed_a_synthetic_user_release_record_for_native_inspection() {
    use durio_platform::Platform;
    let base = PathBuf::from("/private/tmp/durio-t72-user-release-20261106-1");
    let data =
        PathBuf::from(std::env::var("DURIO_NATIVE72A_DATA").expect("explicit new native72a data"));
    let workspace = PathBuf::from(
        std::env::var("DURIO_NATIVE72A_WORKSPACE").expect("explicit new native72a workspace"),
    );
    assert_eq!(
        data,
        base.join("home/Library/Application Support/app.durio.desktop.dev.native72a20261106")
    );
    assert_eq!(workspace, base.join("workspace"));
    assert!(!base.is_symlink());
    for path in [&data, &workspace] {
        let mut parent = path.as_path();
        while parent != base {
            assert!(
                !parent.is_symlink(),
                "seed refuses a symlink before opening data"
            );
            parent = parent.parent().unwrap();
        }
    }
    let marker_path = base.join("native72a-marker.json");
    assert!(!marker_path.is_symlink());
    let marker: serde_json::Value =
        serde_json::from_slice(&std::fs::read(marker_path).unwrap()).unwrap();
    assert_eq!(marker["testMarker"], "durio-t72a-native-20261106-1-v1");
    assert_eq!(marker["enabled"], true);
    assert_eq!(marker["appData"], data.to_str().unwrap());
    assert_eq!(
        marker["appCache"],
        base.join("home/Library/Caches/app.durio.desktop.dev.native72a20261106")
            .to_str()
            .unwrap()
    );
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&workspace).unwrap();
    {
        let area = StdArc::new(AppDataArea::acquire(&data).unwrap());
        let store = StdArc::new(std::sync::Mutex::new(
            CoreStore::open(area.clone()).unwrap().0,
        ));
        let home = durio_platform::current().user_home().unwrap();
        let workbench = crate::workspace::Workbench::new(
            store,
            crate::workspace::ProtectedDirs::new(&home, area.root()),
        );
        let folder = workspace.clone();
        assert!(matches!(
            workbench.open(async move { Ok(Some(folder)) }).await,
            durio_protocol::app::OpenWorkspace::Opened { .. }
        ));
        area.exit_cleanly().unwrap();
    }
    left_running(&data, &workspace, None);
    let area = StdArc::new(AppDataArea::reacquire(&data).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    store.inject_failure_for_test("UPDATE tool_call SET command = 'synthetic command; never executed'; UPDATE turn SET input = '72-A 合成历史：命令从未实际执行';");
    std::fs::write(
        workspace.join("example.txt"),
        "Synthetic 72-A change; no process was started.\n",
    )
    .unwrap();
    area.exit_cleanly().unwrap();
    println!("SEEDED native72a synthetic Run r; no process/model was started");
}

#[test]
#[ignore = "需本票 signal-audit.py 装入只观测 kill/killpg 的 shim；正常检查不冒充信号观测"]
fn a_user_release_emits_no_signals_even_when_an_unrelated_pid_is_recorded_without_identity() {
    let marker = PathBuf::from(
        std::env::var("DURIO_TEST_SIGNAL_MARKER").expect("explicit signal audit marker"),
    );
    let log =
        PathBuf::from(std::env::var("DURIO_TEST_SIGNAL_LOG").expect("explicit signal audit log"));
    assert_eq!(marker.parent(), log.parent());
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    let own_pid = std::process::id();
    left_running(data.path(), &root, Some((own_pid, None)));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        std::fs::write(&log, b"").unwrap();
        let positive_started = crate::shared::now_millis();
        std::fs::write(&marker, b"positive-control").unwrap();
        assert_eq!(unsafe { libc::kill(own_pid as libc::pid_t, 0) }, 0);
        std::fs::remove_file(&marker).unwrap();
        let positive_ended = crate::shared::now_millis();
        let positive = std::fs::read_to_string(&log).unwrap();
        assert!(
            positive.contains(&format!("kill {own_pid} 0")),
            "the actual harness must first prove the signal observer is active"
        );
        std::fs::write(log.with_extension("positive.log"), &positive).unwrap();
        std::fs::write(&log, b"").unwrap();
        let item = ready_recovery(&host, "r").await;
        assert_eq!(item.process_leader, Some(own_pid));
        assert!(still_held(&host, &root));
        let confirmation_started = crate::shared::now_millis();
        std::fs::write(&marker, b"confirmation-action-only").unwrap();
        host.runs
            .confirm_process_release(&confirmation(&item))
            .unwrap();
        assert!(writable(&host, &root).await);
        std::fs::remove_file(&marker).unwrap();
        let confirmation_ended = crate::shared::now_millis();
        std::fs::write(log.with_extension("window.json"), serde_json::to_vec(&serde_json::json!({"pid":own_pid,"recoveryId":item.id,"runId":item.run_id,"target":item.target,"positiveProbeStartedAt":positive_started,"positiveProbeEndedAt":positive_ended,"confirmationStartedAt":confirmation_started,"confirmationEndedAt":confirmation_ended,"shutdown":"after confirmation marker removed"})).unwrap()).unwrap();
        assert_eq!(
            std::fs::read(&log).unwrap(),
            b"",
            "user confirmation sends zero signals, including identity probes"
        );
        assert!(matches!(
            host.runs.run_detail("r").unwrap().unwrap().tool_calls[0].collection,
            Some(ProcessCollection::Pending { .. })
        ));
        host.shutdown().await;
    });
}

fn confirmation(item: &durio_protocol::recovery::ProcessRecovery) -> ConfirmProcessRelease {
    ConfirmProcessRelease {
        recovery_id: item.id.clone(),
        run_id: item.run_id.clone(),
        target: item.target.clone(),
        processes_stopped: true,
        note: "合成验收：此命令从未启动；确认相关进程已停止".into(),
    }
}

async fn ready_recovery(host: &Host, run: &str) -> durio_protocol::recovery::ProcessRecovery {
    for _ in 0..400 {
        if let Some(item) = host
            .runs
            .process_recoveries(run)
            .unwrap()
            .into_iter()
            .find(|item| item.can_confirm)
        {
            return item;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the public confirmation state never became available for {run}");
}

#[tokio::test]
async fn confirmation_is_unavailable_until_its_real_lease_is_acquired_and_an_event_announces_readiness()
 {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let (mut store, _) = CoreStore::open(area).unwrap();
        let workspace = store.run_detail("r").unwrap().unwrap().run.workspace_id;
        store
            .accept_run(crate::store::NewRun {
                run_id: "r2",
                workspace_id: &workspace,
                input: "synthetic queued writer",
                binding: &binding(),
            })
            .unwrap();
        store.inject_failure_for_test("INSERT INTO model_request VALUES ('q2', 'r2', 1, 'agent', 1); INSERT INTO tool_call_proposal VALUES ('r2', 'c2', 'q2');");
        let tool = store
            .register_tool_call(&crate::store::NewToolCall {
                run_id: "r2",
                provider_call_id: "c2|fc",
                model_call_id: "c2",
                tool: "bash",
                command: "synthetic queued command; never executed",
                workspace_root: root.to_str().unwrap(),
                executor: "executionSupervisor",
                proposed_by: "q2",
            })
            .unwrap();
        store.mark_tool_handed_over(&tool, true).unwrap();
        let batch = store.begin_change_batch("r2").unwrap();
        store
            .record_baseline(
                &batch,
                root.to_str().unwrap(),
                &crate::baseline::Capture::default(),
            )
            .unwrap();
    }
    let (notify, mut events) = tokio::sync::mpsc::unbounded_channel();
    let Launched::Ready(host) = Host::start(
        StdArc::new(AppDataArea::reacquire(data.path()).unwrap()),
        GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec.path().to_path_buf(),
        },
        ModelSources::unconfigured(),
        Box::new(move |event| {
            let _ = notify.send(event);
        }),
    )
    .await
    .unwrap() else {
        panic!("ready synthetic store");
    };
    let queued = host.runs.process_recoveries("r2").unwrap().remove(0);
    assert!(
        !queued.can_confirm,
        "a queued recovery without the actual lease must not advertise canConfirm"
    );
    assert!(
        host.runs
            .confirm_process_release(&confirmation(&queued))
            .is_err()
    );
    assert!(
        host.runs.process_recoveries("r2").unwrap()[0]
            .release
            .is_none()
    );
    let first = ready_recovery(&host, "r").await;
    while events.try_recv().is_ok() {}
    let first_answer = host
        .runs
        .confirm_process_release(&confirmation(&first))
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(UiEvent::RunChanged(changed)) = events.recv().await
                && changed.run_id == "r2"
            {
                break;
            }
        }
    })
    .await
    .expect("actual lease acquisition must publish RunChanged for the queued Run");
    let ready = host.runs.process_recoveries("r2").unwrap().remove(0);
    assert!(ready.can_confirm);
    assert!(still_held(&host, &root));
    assert_eq!(
        host.runs
            .confirm_process_release(&confirmation(&first))
            .unwrap(),
        first_answer,
        "a late click on the first object must not release the second writer"
    );
    assert!(still_held(&host, &root));
    host.runs
        .confirm_process_release(&confirmation(&ready))
        .unwrap();
    assert!(writable(&host, &root).await);
    host.shutdown().await;
}

#[test]
fn failed_startup_recovery_registration_never_exposes_a_writable_host_and_retains_unresolved_records()
 {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let (store, _) = CoreStore::open(area).unwrap();
        store.inject_failure_for_test("CREATE TRIGGER failed_recovery_registration BEFORE INSERT ON process_recovery BEGIN SELECT RAISE(FAIL, 'synthetic recovery registration failure'); END;");
    }
    for restart in 1..=2 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
            let result = Host::start(area, GatewayLaunch::development, SupervisorLaunch { program: supervisor_program(), exec_area: exec.path().to_path_buf() }, ModelSources::unconfigured(), Box::new(|_| {})).await;
            match result {
                Err(error) => assert!(error.contains("上次退出核对未完成") && error.contains("synthetic recovery registration failure"), "{error}"),
                Ok(Launched::Ready(host)) => {
                    let writable = !still_held(&host, &root);
                    host.shutdown().await;
                    panic!("failed startup recovery must not expose a writable Host: writable={writable}, restart={restart}");
                }
                Ok(Launched::Blocked(_)) => panic!("a readable core store failed during lifecycle recovery, not opening the database"),
            }
        });
        drop(runtime);
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let (store, _) = CoreStore::open(area).unwrap();
        let detail = store.run_detail("r").unwrap().unwrap();
        assert_eq!(
            detail.tool_calls[0].state,
            ToolCallState::Running,
            "the failed startup transaction rolls its outcome changes back"
        );
        assert!(store.process_recoveries("r").unwrap().is_empty());
        assert_eq!(store.row_count_for_test("change_batch_result"), 0);
    }
}

#[test]
fn a_user_confirmation_releases_an_unidentified_leftover_without_rewriting_its_unknown_outcome() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let before = host.runs.run_detail("r").unwrap().unwrap();
        assert!(still_held(&host, &root));
        let _ready = ready_recovery(&host, "r").await;
        let candidates = host.runs.process_recoveries("r").unwrap();
        assert_eq!(
            candidates.len(),
            1,
            "the host must expose the specific unidentified leftover for explicit confirmation"
        );
        let item = &candidates[0];
        assert_eq!(item.command, "sleep 30");
        assert_eq!(item.workspace_root, root.to_str().unwrap());
        assert_eq!(
            item.target,
            RecoveryTarget::ToolCall {
                tool_call_id: before.tool_calls[0].id.clone()
            }
        );
        assert!(item.can_confirm);
        let request = confirmation(item);
        let confirmed = host.runs.confirm_process_release(&request).unwrap();
        assert!(
            confirmed
                .release
                .as_ref()
                .is_some_and(|r| r.applies && r.note == request.note)
        );
        assert!(
            writable(&host, &root).await,
            "only a durable user confirmation releases this writer"
        );
        let after = host.runs.run_detail("r").unwrap().unwrap();
        assert_eq!(after.tool_calls[0].state, before.tool_calls[0].state);
        assert_eq!(
            after.tool_calls[0].collection, before.tool_calls[0].collection,
            "user confirmation is not OS collection proof"
        );
        assert_eq!(after.run.status, before.run.status);
        assert!(
            host.review.batches(&after.run.workspace_id).unwrap()[0]
                .result
                .is_some(),
            "record the batch result before releasing writes"
        );
        host.shutdown().await;
    });
}

#[tokio::test]
async fn confirming_a_recovered_writer_never_captures_the_replacement_workspace() {
    use durio_protocol::app::ChangeKind;
    use sha2::{Digest, Sha256};

    let (data, project, exec, outside) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let host = reopen(data.path(), exec.path()).await;
    let item = ready_recovery(&host, "r").await;
    let foreign = b"contents belonging to another Workspace";
    std::fs::write(outside.path().join("foreign.txt"), foreign).unwrap();
    std::fs::rename(&root, outside.path().join("original")).unwrap();
    std::os::unix::fs::symlink(outside.path(), &root).unwrap();

    let confirmed = host
        .runs
        .confirm_process_release(&confirmation(&item))
        .unwrap();

    assert!(
        confirmed
            .release
            .as_ref()
            .is_some_and(|release| release.applies)
    );
    assert!(
        host.runs
            .blobs
            .get(&crate::blob_store::hex(&Sha256::digest(foreign)))
            .is_err(),
        "manual release can settle an unconfirmed result without capturing the replacement"
    );
    let run = host.runs.run_detail("r").unwrap().unwrap();
    let batches = host.review.batches(&run.run.workspace_id).unwrap();
    assert!(
        batches[0].files.iter().any(|file| {
            file.path == "." && matches!(file.change, ChangeKind::Unconfirmed { .. })
        })
    );
    assert!(writable(&host, &root).await);
    host.shutdown().await;
}

#[test]
fn a_confirmed_release_and_its_batch_result_survive_two_more_host_restarts_and_late_duplicate_clicks()
 {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let mut saved = None;
    let mut original = None;
    for restart in 0..3 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let item = host.runs.process_recoveries("r").unwrap().remove(0);
            let item = if item.release.is_none() {
                ready_recovery(&host, "r").await
            } else {
                item
            };
            let before = host.runs.run_detail("r").unwrap().unwrap();
            if let Some(original) = &original {
                assert_eq!(&before.tool_calls[0].state, original);
            } else {
                original = Some(before.tool_calls[0].state.clone());
            }
            let confirmed = host
                .runs
                .confirm_process_release(&confirmation(&item))
                .unwrap();
            if let Some(saved) = &saved {
                assert_eq!(
                    &confirmed, saved,
                    "restart {restart}: duplicate request returns the same durable decision"
                );
            } else {
                saved = Some(confirmed);
            }
            assert!(writable(&host, &root).await);
            let detail = host.runs.run_detail("r").unwrap().unwrap();
            assert_eq!(
                detail.run.unsettled_processes, 0,
                "the original pending record no longer claims a held write slot"
            );
            assert!(matches!(
                detail.tool_calls[0].collection,
                Some(ProcessCollection::Pending { .. })
            ));
            assert!(detail.tool_calls[0].user_release.as_ref().unwrap().applies);
            {
                let store = host.runs.store().unwrap();
                assert_eq!(store.row_count_for_test("process_recovery"), 1);
                assert_eq!(store.row_count_for_test("change_batch_result"), 1);
                assert_eq!(store.row_count_for_test("change_acceptance"), 0);
                assert_eq!(store.row_count_for_test("run"), 1);
                assert_eq!(
                    store.row_count_for_test("attempt"),
                    0,
                    "no model dispatch or replay"
                );
            }
            host.shutdown().await;
        });
        drop(runtime);
    }
}

#[test]
fn a_confirmation_or_batch_result_transaction_failure_keeps_the_original_write_hold_and_can_be_retried()
 {
    for (target, failure, expected) in [
        (
            "process_recovery",
            "CREATE TRIGGER reject_release BEFORE UPDATE OF confirmed_at ON process_recovery BEGIN SELECT RAISE(FAIL, 'synthetic durable release failure'); END;",
            "synthetic durable release failure",
        ),
        (
            "change_batch_result",
            "CREATE TRIGGER reject_release BEFORE INSERT ON change_batch_result BEGIN SELECT RAISE(FAIL, 'synthetic durable release failure'); END;",
            "synthetic durable release failure",
        ),
        (
            "commit",
            "CREATE TABLE synthetic_commit_parent (id INTEGER PRIMARY KEY); CREATE TABLE synthetic_commit_child (parent_id INTEGER REFERENCES synthetic_commit_parent(id) DEFERRABLE INITIALLY DEFERRED); CREATE TRIGGER reject_release AFTER UPDATE OF confirmed_at ON process_recovery BEGIN INSERT INTO synthetic_commit_child VALUES (1); END;",
            "FOREIGN KEY constraint failed",
        ),
    ] {
        let (data, project, exec) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let root = project.path().canonicalize().unwrap();
        left_running(data.path(), &root, None);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let item = ready_recovery(&host, "r").await;
            host.runs.store().unwrap().inject_failure_for_test(failure);
            let result = host.runs.confirm_process_release(&confirmation(&item));
            let error = result.unwrap_err();
            assert!(error.contains(expected), "{target}: {error}");
            assert!(
                still_held(&host, &root),
                "{target}: a failed transaction must retain the actual lease"
            );
            assert!(
                host.runs.process_recoveries("r").unwrap()[0]
                    .release
                    .is_none()
            );
            {
                let store = host.runs.store().unwrap();
                assert_eq!(store.row_count_for_test("change_batch_result"), 0);
                assert_eq!(
                    store.row_count_for_test("code_checkpoint"),
                    1,
                    "the attempted result checkpoint rolls back too"
                );
            }
            host.runs
                .store()
                .unwrap()
                .inject_failure_for_test("DROP TRIGGER reject_release;");
            let confirmed = host
                .runs
                .confirm_process_release(&confirmation(&item))
                .unwrap();
            assert!(confirmed.release.unwrap().applies);
            assert!(writable(&host, &root).await);
            host.shutdown().await;
        });
        drop(runtime);
    }
}

#[test]
fn an_unchecked_or_empty_explanation_wrong_run_and_wrong_instance_never_release_the_writer() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let item = ready_recovery(&host, "r").await;
        let valid = confirmation(&item);
        let mut requests = Vec::new();
        let mut unchecked = valid.clone();
        unchecked.processes_stopped = false;
        requests.push(unchecked);
        let mut blank = valid.clone();
        blank.note = "  ".into();
        requests.push(blank);
        let mut long = valid.clone();
        long.note = "字".repeat(1001);
        requests.push(long);
        let mut wrong_run = valid.clone();
        wrong_run.run_id = Some("another-run".into());
        requests.push(wrong_run);
        let mut wrong_target = valid.clone();
        wrong_target.target = RecoveryTarget::Instance {
            session_id: "s".into(),
            instance_id: "i".into(),
        };
        requests.push(wrong_target);
        let mut wrong_id = valid.clone();
        wrong_id.recovery_id = "stale-recovery".into();
        requests.push(wrong_id);
        for request in requests {
            assert!(host.runs.confirm_process_release(&request).is_err());
            assert!(still_held(&host, &root));
            assert!(
                host.runs.process_recoveries("r").unwrap()[0]
                    .release
                    .is_none()
            );
        }
        let confirmed = host.runs.confirm_process_release(&valid).unwrap();
        let mut changed_note = valid.clone();
        changed_note.note = "另一个说明".into();
        assert!(
            host.runs.confirm_process_release(&changed_note).is_err(),
            "same recovery identity with different content is not a new confirmation"
        );
        assert_eq!(
            host.runs.confirm_process_release(&valid).unwrap(),
            confirmed
        );
        host.shutdown().await;
    });
}

#[test]
fn a_late_confirmation_cannot_release_a_changed_known_collected_or_newly_live_object() {
    let mutations = [
        "UPDATE tool_call SET command = 'changed command'",
        "UPDATE tool_call SET workspace_root = '/synthetic/changed-directory'",
        "UPDATE tool_call SET process_leader = 4242, process_started = 123456",
        "UPDATE tool_call SET collection = '{\"state\":\"collected\",\"forced\":false}'",
        "UPDATE tool_call SET state = 'running', detail = NULL, ended_at = NULL",
    ];
    for mutation in mutations {
        let (data, project, exec) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let root = project.path().canonicalize().unwrap();
        left_running(data.path(), &root, None);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let item = ready_recovery(&host, "r").await;
            host.runs.store().unwrap().inject_failure_for_test(mutation);
            assert!(
                !host.runs.process_recoveries("r").unwrap()[0].can_confirm,
                "{mutation}"
            );
            assert!(
                host.runs
                    .confirm_process_release(&confirmation(&item))
                    .is_err(),
                "{mutation}"
            );
            assert!(still_held(&host, &root));
            assert!(
                host.runs.process_recoveries("r").unwrap()[0]
                    .release
                    .is_none()
            );
            host.shutdown().await;
        });
        drop(runtime);
    }
}

#[test]
fn double_clicks_are_idempotent_and_releasing_one_of_two_objects_keeps_the_other_write_hold() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    {
        let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
        let (mut store, _) = CoreStore::open(area).unwrap();
        store
            .inject_failure_for_test("INSERT INTO tool_call_proposal VALUES ('r', 'second', 'q');");
        let second = store
            .register_tool_call(&crate::store::NewToolCall {
                run_id: "r",
                provider_call_id: "second|fc",
                model_call_id: "second",
                tool: "bash",
                command: "synthetic second; never executed",
                workspace_root: root.to_str().unwrap(),
                executor: "executionSupervisor",
                proposed_by: "q",
            })
            .unwrap();
        store.mark_tool_handed_over(&second, true).unwrap();
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let _ready = ready_recovery(&host, "r").await;
        let items = host.runs.process_recoveries("r").unwrap();
        assert_eq!(items.len(), 2);
        let request = confirmation(&items[0]);
        let barrier = std::sync::Barrier::new(2);
        let answers = std::thread::scope(|scope| {
            let run = || {
                barrier.wait();
                host.runs.confirm_process_release(&request).unwrap()
            };
            let first = scope.spawn(run);
            let second = scope.spawn(run);
            (first.join().unwrap(), second.join().unwrap())
        });
        assert_eq!(
            answers.0, answers.1,
            "two concurrent user clicks create one durable fact"
        );
        assert!(
            still_held(&host, &root),
            "the second object still owns the same lease"
        );
        assert_eq!(
            host.runs
                .store()
                .unwrap()
                .row_count_for_test("change_batch_result"),
            0
        );
        assert!(
            host.runs.process_recoveries("r").unwrap()[1]
                .release
                .is_none()
        );
        host.runs
            .confirm_process_release(&confirmation(&items[1]))
            .unwrap();
        assert!(writable(&host, &root).await);
        assert_eq!(
            host.runs
                .store()
                .unwrap()
                .row_count_for_test("change_batch_result"),
            1
        );
        host.shutdown().await;
    });
}

#[test]
fn a_failed_result_commit_remains_pending_through_two_host_restarts() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let mut identity = None;
    for restart in 0..3 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let item = ready_recovery(&host, "r").await;
            if let Some(id) = &identity { assert_eq!(&item.id, id); } else { identity = Some(item.id.clone()); }
            if restart == 0 {
                host.runs.store().unwrap().inject_failure_for_test("CREATE TRIGGER failed_result BEFORE INSERT ON change_batch_result BEGIN SELECT RAISE(FAIL, 'synthetic failed result'); END;");
                assert!(host.runs.confirm_process_release(&confirmation(&item)).unwrap_err().contains("synthetic failed result"));
            }
            assert!(still_held(&host, &root), "restart {restart}: a failed durable result cannot release the recovered writer");
            assert!(host.runs.process_recoveries("r").unwrap()[0].release.is_none());
            assert_eq!(host.runs.store().unwrap().row_count_for_test("change_batch_result"), 0);
            host.shutdown().await;
        });
        drop(runtime);
    }
}

#[test]
#[ignore = "由 a_host_crash_after_the_confirmation_commit_reopens_with_the_same_fact_and_writable_workspace 以子进程运行"]
fn a_host_killed_after_committing_a_user_release_before_releasing_its_memory_lease() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let paths = [data.path().to_owned(), exec.path().to_owned(), root];
        host.runs
            .release_committed
            .set(Box::new(move || {
                crate::test_support::report_and_die(&[], &[&paths[0], &paths[1], &paths[2]]);
            }))
            .ok()
            .unwrap();
        let item = ready_recovery(&host, "r").await;
        host.runs
            .confirm_process_release(&confirmation(&item))
            .unwrap();
        panic!("the test seam must kill this host after commit and before releasing memory");
    });
}

#[test]
fn a_host_crash_after_the_confirmation_commit_reopens_with_the_same_fact_and_writable_workspace() {
    let child = crate::test_support::KilledChild::run(
        "run_manager::tests::recovery::user_release::a_host_killed_after_committing_a_user_release_before_releasing_its_memory_lease",
    );
    let (data, exec, root) = (
        &child.leftovers[0],
        &child.leftovers[1],
        &child.leftovers[2],
    );
    let mut saved = None;
    for restart in 1..=2 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data, exec).await;
            let item = host.runs.process_recoveries("r").unwrap().remove(0);
            assert!(item.release.as_ref().unwrap().applies);
            if let Some(saved) = &saved {
                assert_eq!(&item, saved);
            } else {
                saved = Some(item.clone());
            }
            assert!(
                writable(&host, root).await,
                "restart {restart}: committed release does not regain a write hold"
            );
            assert_eq!(
                host.runs
                    .confirm_process_release(&confirmation(&item))
                    .unwrap(),
                item
            );
            let detail = host.runs.run_detail("r").unwrap().unwrap();
            assert!(matches!(
                detail.tool_calls[0].state,
                ToolCallState::Unknown { .. }
            ));
            assert!(matches!(
                detail.tool_calls[0].collection,
                Some(ProcessCollection::Pending { .. })
            ));
            assert_eq!(
                host.runs
                    .store()
                    .unwrap()
                    .row_count_for_test("change_batch_result"),
                1
            );
            host.shutdown().await;
        });
        drop(runtime);
    }
}

#[test]
fn the_confirmation_commit_records_the_result_before_an_overlapping_writer_can_acquire_the_lease() {
    use futures_util::FutureExt;
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    std::fs::write(root.join("ordered.txt"), "before next writer").unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(data.path(), exec.path()).await;
        let item = ready_recovery(&host, "r").await;
        let (committed, observed) = std::sync::mpsc::channel();
        let (release, proceed) = std::sync::mpsc::channel();
        let proceed = std::sync::Mutex::new(proceed);
        host.runs
            .release_committed
            .set(Box::new(move || {
                committed.send(()).unwrap();
                proceed.lock().unwrap().recv().unwrap();
            }))
            .ok()
            .unwrap();
        let next = host
            .runs
            .writes()
            .acquire(crate::write_lease::WriteScope::new(&root, None));
        tokio::pin!(next);
        let runs = host.runs.clone();
        let request = confirmation(&item);
        let action = std::thread::spawn(move || runs.confirm_process_release(&request));
        observed
            .recv_timeout(Duration::from_secs(10))
            .expect("confirmation reached the committed-before-release boundary");
        assert!(
            host.runs.store().unwrap().process_recoveries("r").unwrap()[0]
                .release
                .as_ref()
                .unwrap()
                .applies
        );
        assert_eq!(
            host.runs
                .store()
                .unwrap()
                .row_count_for_test("change_batch_result"),
            1
        );
        assert!(
            next.as_mut().now_or_never().is_none(),
            "a durable decision does not release memory before the commit boundary finishes"
        );
        release.send(()).unwrap();
        action.join().unwrap().unwrap();
        let lease = tokio::time::timeout(Duration::from_secs(10), next)
            .await
            .unwrap();
        std::fs::write(root.join("ordered.txt"), "after next writer").unwrap();
        let batch = host.runs.run_detail("r").unwrap().unwrap().change_batches[0]
            .id
            .clone();
        let result = host
            .runs
            .store()
            .unwrap()
            .review_batch(&batch)
            .unwrap()
            .unwrap()
            .result
            .unwrap()
            .0;
        let objects = host
            .runs
            .store()
            .unwrap()
            .checkpoint_objects(&result)
            .unwrap();
        let crate::store::BaselineObject::File { blob_id, .. } = &objects
            .iter()
            .find(|(path, _)| path == "ordered.txt")
            .unwrap()
            .1
            .object
        else {
            panic!("a captured result file");
        };
        assert_eq!(
            host.runs.blobs.get_verified(blob_id).unwrap(),
            b"before next writer",
            "the result precedes the next writer, rather than racing its content"
        );
        drop(lease);
        host.shutdown().await;
    });
}

#[test]
fn user_releases_of_tools_run_instances_and_jobs_preserve_real_outcomes_and_version_safe_review_and_restore()
 {
    use durio_protocol::app::{
        AcceptChanges, AcceptOutcome, AcceptScope, ConflictChoice, RestoreChanges, RestoreOutcome,
        RestoreState,
    };
    for owner in ["tool", "run", "job"] {
        let (data, project, exec) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let root = project.path().canonicalize().unwrap();
        let content = "synthetic actual exit5 result\n";
        std::fs::write(root.join("edit.txt"), content).unwrap();
        let batch = prior_result_writer(data.path(), &root, owner, None);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let item = ready_recovery(&host, "r").await;
            let historical = host.runs.store().unwrap().review_batch(&batch).unwrap().unwrap().result.unwrap();
            host.runs.confirm_process_release(&confirmation(&item)).unwrap();
            assert!(writable(&host, &root).await);
            let detail = host.runs.run_detail("r").unwrap().unwrap();
            if owner == "tool" {
                let tool = &detail.tool_calls[0];
                assert_eq!(tool.state, ToolCallState::Exited { exit_code: 5, signal: None });
                assert!(matches!(tool.collection, Some(ProcessCollection::Pending { .. })));
                assert!(tool.user_release.as_ref().unwrap().applies);
                assert!(host.runs.tool_call_records(&tool.id).unwrap().output.is_some(), "the saved real output remains readable");
            } else {
                let instance = host.runs.store().unwrap().terminal_instance("i").unwrap().unwrap().view.instance;
                assert_eq!(instance.state, durio_protocol::terminal::TerminalState::Exited { exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 5 }) });
                assert!(matches!(instance.collection, Some(ProcessCollection::Pending { .. })));
                assert!(instance.user_release.unwrap().applies);
            }
            assert_eq!(host.runs.store().unwrap().review_batch(&batch).unwrap().unwrap().result, Some(historical), "an existing result remains history");
            let reviews = host.review.batches(&detail.run.workspace_id).unwrap();
            let files = &reviews[0].files;
            assert_eq!(files.len(), 1);
            assert!(host.review.diff(&batch, "edit.txt").is_ok());
            let request = AcceptChanges {
                batch_id: batch.clone(),
                scope: AcceptScope::Batch,
                files: files.iter().map(crate::review::tests::shown_file).collect(),
            };
            assert!(matches!(host.review.accept(&request).unwrap(), AcceptOutcome::Accepted { .. }));
            std::fs::write(root.join("edit.txt"), "later external content").unwrap();
            assert!(matches!(host.review.accept(&request).unwrap(), AcceptOutcome::Stale { .. }), "a user release never accepts a changed file version");
            let restore = RestoreChanges { batch_id: batch.clone(), scope: AcceptScope::Batch, paths: vec![], on_conflict: ConflictChoice::HoldBatch };
            assert!(matches!(host.restore.restore(&restore).await.unwrap(), RestoreOutcome::Done { restore } if restore.state == RestoreState::Held));
            assert_eq!(std::fs::read_to_string(root.join("edit.txt")).unwrap(), "later external content");
            std::fs::write(root.join("edit.txt"), content).unwrap();
            assert!(matches!(host.restore.restore(&restore).await.unwrap(), RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored));
            assert!(!root.join("edit.txt").exists());
            host.shutdown().await;
        });
        drop(runtime);
    }
}
