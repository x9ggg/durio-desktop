//! 73：共享受理边界经过真实 Gateway／中继／监督器，账户目录全部合成。
use super::*;
use durio_platform::Platform;

struct Owned {
    gateway: durio_platform::ProcessIdentity,
    processes: Vec<durio_platform::ProcessIdentity>,
}

impl Owned {
    fn capture(&mut self, pid: u32) {
        self.processes.push(identity(pid));
    }
}

fn identity(pid: u32) -> durio_platform::ProcessIdentity {
    durio_platform::current()
        .running_process(pid)
        .unwrap()
        .expect("the fixture captured its live owned process")
        .identity
}

fn quoted(path: &std::path::Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

async fn isolated(program: PathBuf) -> (Fx, tempfile::TempDir, Owned) {
    let account = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(account.path().join("Library/Keychains")).unwrap();
    let wrapper = account.path().join("gateway-owned");
    let pid_file = account.path().join("gateway.pid");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$$\" > {}\nexec {} \"$@\"\n",
            quoted(&pid_file),
            quoted(&crate::test_support::pinned_node())
        ),
    )
    .unwrap();
    std::fs::set_permissions(
        &wrapper,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let mut fx = fx_supervised_in_home(
        Model::Fake,
        move |area| GatewayLaunch {
            program: wrapper,
            ..GatewayLaunch::development(area)
        },
        program,
        Some(account.path().to_path_buf()),
    )
    .await;
    fx.extra_cleanup = false;
    assert!(
        fx.manager.readiness().blocked.is_none(),
        "the real isolated Gateway/model/toolchain is ready before the quit boundary"
    );
    let gateway = identity(
        std::fs::read_to_string(pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap(),
    );
    let owned = Owned {
        gateway,
        processes: vec![gateway, identity(fx.upstream.pid())],
    };
    (fx, account, owned)
}

async fn shutdown_owned(mut fx: Fx, owned: Owned) {
    assert!(!fx.extra_cleanup);
    fx.terminals.close().await;
    fx.manager.close_supervisors();
    let gateway = fx.gateway.take().unwrap().shutdown().await;
    let supervisors = fx.manager.supervisor_completion().await;
    let upstream = fx.upstream.shutdown().await;
    let remaining: Vec<_> = owned
        .processes
        .into_iter()
        .filter(|before| {
            durio_platform::current()
                .running_process(before.pid)
                .unwrap()
                .is_some_and(|now| now.identity == *before)
        })
        .collect();
    // 从此只读，不按 pid／组枚举补发任何信号；所有断言都在正常收束之后。
    assert!(upstream.is_ok(), "owned fake upstream wait: {upstream:?}");
    assert!(
        gateway
            .outcomes
            .iter()
            .any(|exit| exit.pid == owned.gateway.pid),
        "the actual owned gateway result belongs to the captured identity: {gateway:?}"
    );
    assert!(gateway.problems().is_empty(), "{gateway:?}");
    assert!(supervisors.problems().is_empty(), "{supervisors:?}");
    assert!(
        remaining.is_empty(),
        "the same captured owned identities remain live: {remaining:?}"
    );
}

fn confirm(manager: &RunManager) -> String {
    let view = manager.supervisors.lifecycle.request(Vec::new());
    let id = view.id.unwrap();
    if view.phase == durio_protocol::lifecycle::QuitPhase::Review {
        manager.supervisors.lifecycle.begin_stop(&id).unwrap();
    }
    id
}

#[tokio::test]
async fn confirmed_quit_refuses_a_new_run_before_it_is_recorded_or_sent_and_cancel_allows_only_a_new_request()
 {
    let (fx, _account, owned) = isolated(supervisor_program()).await;
    let id = confirm(&fx.manager);
    let result = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hello", &key()));
    if let Ok(RunAcceptance::Accepted { run, .. }) = &result {
        fx.finished(&run.id).await;
    }
    let sent_before_cancel = fx.upstream.captured().await.len();
    let recorded_before_cancel = fx.manager.runs().unwrap();
    fx.manager.supervisors.lifecycle.cancel(&id).unwrap();
    let fresh = fx.start("hello after cancel");
    fx.finished(&fresh.id).await;
    shutdown_owned(fx, owned).await;

    assert!(
        result.is_err(),
        "confirmed quit must refuse a new Run before acceptance: {result:?}"
    );
    assert!(
        recorded_before_cancel.is_empty(),
        "a refused Run leaves no accepted record"
    );
    assert_eq!(
        sent_before_cancel, 0,
        "a refused Run never reaches the synthetic upstream"
    );
}

#[tokio::test]
async fn confirmed_quit_blocks_a_tool_at_the_real_final_dispatch_after_handshake() {
    let gate = GatedSupervisor::new();
    let (fx, _account, mut owned) = isolated(gate.program()).await;
    let run = fx.start("durio-fake:shell-gated");
    let call = fx.tool_registered(&run.id).await;
    owned.capture(gate.started().await);
    confirm(&fx.manager);
    // 原缺陷命令是有限的；先预置自然结束的闸门，RED 也不会留下活动命令。
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    gate.open();
    let ended = fx.tool_ended(&run.id, &call.id).await;
    let escaped = fx.workspace.join("durio-shell.pid").exists();
    fx.finished(&run.id).await;
    shutdown_owned(fx, owned).await;

    assert!(
        matches!(ended.state, ToolCallState::NotStarted { .. }),
        "confirmed quit must refuse the already-prepared command at dispatch: {ended:?}"
    );
    assert!(
        !escaped,
        "a post-confirmation command must not reach the Workspace"
    );
}

#[tokio::test]
async fn a_command_dispatched_before_quit_keeps_its_actual_exit_and_output() {
    let (fx, _account, mut owned) = isolated(supervisor_program()).await;
    let run = fx.start("durio-fake:shell-gated");
    let (call, supervisor, command) = fx.slow_command_running(&run.id).await;
    owned.capture(supervisor);
    owned.capture(command);
    confirm(&fx.manager);
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let ended = fx.tool_ended(&run.id, &call).await;
    let output = fx.manager.tool_call_records(&call).unwrap().output.unwrap();
    fx.finished(&run.id).await;
    shutdown_owned(fx, owned).await;

    assert_eq!(
        ended.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        }
    );
    assert!(
        output.contains("SYNTHETIC_EXITED"),
        "quit must retain the real pre-confirmation command result"
    );
    assert!(matches!(
        ended.collection,
        Some(ProcessCollection::Collected { .. })
    ));
}

#[tokio::test]
async fn quit_before_the_relay_final_decision_sends_nothing() {
    let (detail, sent) = quit_at_relay(crate::relay::SendSeam::BeforeDecision).await;
    assert_eq!(
        sent, 0,
        "quit at the final relay decision prevents the model send"
    );
    assert!(
        detail.model_requests.is_empty(),
        "a refused model send is not recorded as sent"
    );
}

#[tokio::test]
async fn a_model_send_decided_before_quit_retains_its_real_record() {
    let (detail, sent) = quit_at_relay(crate::relay::SendSeam::AfterDecision).await;
    assert_eq!(
        sent, 1,
        "the already-decided model request remains a real send"
    );
    let attempts = Fx::attempts(&detail);
    assert_eq!(attempts.len(), 1);
    assert_ne!(
        attempts[0].state,
        AttemptState::InFlight,
        "the pre-confirmation model send has a real recorded end"
    );
}

#[tokio::test]
async fn canceling_quit_does_not_revive_an_old_model_request_waiting_for_the_final_decision() {
    let (fx, _account, owned) = isolated(supervisor_program()).await;
    let manager = Arc::downgrade(&fx.manager);
    fx.manager.relay.set_send_seam(
        crate::relay::SendSeam::BeforeDecision,
        Box::new(move |_| {
            let manager = manager.upgrade().unwrap();
            let id = confirm(&manager);
            manager.supervisors.lifecycle.cancel(&id).unwrap();
        }),
    );
    let old = fx.start("hello from the old admission");
    let detail = fx.finished(&old.id).await;
    let before_fresh = fx.upstream.captured().await.len();
    let fresh = fx.start("hello from a fresh admission after cancel");
    fx.finished(&fresh.id).await;
    let after_fresh = fx.upstream.captured().await.len();
    shutdown_owned(fx, owned).await;

    assert_eq!(
        before_fresh, 0,
        "cancel may reopen new admission but cannot revive the old waiting model send"
    );
    assert!(
        detail.model_requests.is_empty(),
        "the old rejected request is never recorded as sent"
    );
    assert_eq!(
        after_fresh, 1,
        "only the separately accepted fresh request reaches the synthetic upstream"
    );
}

#[tokio::test]
async fn confirmed_quit_cannot_turn_a_running_service_into_a_new_background_job() {
    use durio_protocol::terminal::{ServiceState, TerminalAnswer};
    let (fx, _account, mut owned) = isolated(supervisor_program()).await;
    std::fs::write(fx.workspace.join("serve.pl"), crate::test_support::SERVE_PL).unwrap();
    let port = crate::test_support::free_port();
    fx.listen_rule(&fx.workspace_id, port);
    let run = fx.start(&format!("durio-fake:kept-dev-server durio-port={port}"));
    let service = fx
        .run_service(&fx.workspace_id, &run.id, |view| {
            matches!(
                view.service.as_ref().map(|service| &service.state),
                Some(ServiceState::Ready { .. })
            )
        })
        .await;
    let instance = &service.instance.instance_id;
    owned.capture(fx.terminals.supervisor_pid_for_test(instance).unwrap());
    owned.capture(service.instance.leader.unwrap());
    confirm(&fx.manager);
    let result = fx.manager.keep_service(instance);
    let jobs = fx.store.lock().unwrap().background_jobs_for_test();
    let stop = fx.terminals.stop(instance);
    let mut collected = false;
    for _ in 0..600 {
        collected = fx
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance)
            .unwrap()
            .is_some_and(|record| {
                matches!(
                    record.view.instance.collection,
                    Some(ProcessCollection::Collected { .. })
                )
            });
        if collected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    for _ in 0..600 {
        if fx.upstream.release().await != 0
            || !matches!(
                fx.manager.run_detail(&run.id).unwrap().unwrap().run.status,
                RunStatus::Accepted | RunStatus::Running
            )
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    fx.finished(&run.id).await;
    shutdown_owned(fx, owned).await;

    assert_eq!(
        stop,
        TerminalAnswer::Accepted,
        "explicitly stopping the same real instance remains available"
    );
    assert!(
        collected,
        "the real synthetic service has a collected result before assertions"
    );
    assert!(
        result.is_err(),
        "confirmed quit must refuse a new Background Job takeover: {result:?}"
    );
    assert!(
        jobs.is_empty(),
        "a refused takeover leaves the running instance with its existing owner"
    );
}

async fn quit_at_relay(seam: crate::relay::SendSeam) -> (RunDetail, usize) {
    let (fx, _account, owned) = isolated(supervisor_program()).await;
    let manager = Arc::downgrade(&fx.manager);
    fx.manager.relay.set_send_seam(
        seam,
        Box::new(move |_| {
            confirm(&manager.upgrade().unwrap());
        }),
    );
    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;
    let sent = fx.upstream.captured().await.len();
    shutdown_owned(fx, owned).await;
    (detail, sent)
}
