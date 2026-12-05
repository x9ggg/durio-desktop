//! 73：宿主真实退出入口保留未决资源，而不是以方法返回代替收束。
use super::*;
use durio_platform::Platform;

/// 正常平台实现保持原字节；只有测试构造显式传入自建账户目录，隔离实际自检的 ls／canonicalize。
async fn reopen(data: &std::path::Path, exec: &std::path::Path) -> Box<Host> {
    start_host(data, exec, supervisor_program()).await.0
}

async fn start_host(
    data: &std::path::Path,
    exec: &std::path::Path,
    program: std::path::PathBuf,
) -> (Box<Host>, StdArc<AppDataArea>) {
    let home = exec.join("account-home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let area = StdArc::new(AppDataArea::reacquire(data).unwrap());
    let Launched::Ready(host) = Host::start_with_home(
        area.clone(),
        GatewayLaunch::development,
        SupervisorLaunch {
            program,
            exec_area: exec.to_path_buf(),
        },
        ModelSources::unconfigured(),
        Box::new(|_| {}),
        home,
    )
    .await
    .unwrap() else {
        panic!("a ready store starts the isolated host");
    };
    (host, area)
}

async fn register_host_tools(
    host: &Host,
    area: &StdArc<AppDataArea>,
    tools: &std::path::Path,
    exec: &std::path::Path,
) {
    let fixture =
        crate::test_support::registered_toolchain(tools, area, exec, host.workbench.store()).await;
    let known = fixture.discover().await;
    let selection: Vec<_> = known
        .candidates
        .iter()
        .map(|candidate| {
            host.toolchain
                .candidate_for_test(candidate.kind, std::path::Path::new(&candidate.command))
                .unwrap()
        })
        .collect();
    assert!(matches!(
        host.toolchain.register(&selection),
        durio_protocol::app::RegisterToolchain::Registered { .. }
    ));
}

#[tokio::test]
async fn a_quit_review_covers_real_terminals_in_all_workspaces_and_cancel_does_not_stop_them() {
    use durio_protocol::terminal::{StartTerminal, TerminalMode};
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (host, area) = start_host(data.path(), exec.path(), supervisor_program()).await;
    register_host_tools(&host, &area, tools.path(), exec.path()).await;
    let mut status = host.gateway_status.clone();
    let connected = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = connected.status else {
        unreachable!()
    };
    let mut owned = vec![identity(pid)];
    let command = r#"printf 'READY\n'; if read -r -t 10 line && [ "$line" = go ]; then printf 'FROM_INPUT\n'; exit 7; else printf 'EXPIRED\n'; exit 91; fi"#;
    host.workbench
        .open(async { Ok(Some(first.path().to_path_buf())) })
        .await;
    let first_ws = host.workbench.current().unwrap().unwrap().workspace.id;
    let one = host
        .terminals
        .start(&StartTerminal {
            workspace_id: first_ws,
            command: command.into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    host.workbench
        .open(async { Ok(Some(second.path().to_path_buf())) })
        .await;
    let second_ws = host.workbench.current().unwrap().unwrap().workspace.id;
    let two = host
        .terminals
        .start(&StartTerminal {
            workspace_id: second_ws,
            command: command.into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    for instance in [&one.instance.instance_id, &two.instance.instance_id] {
        owned.push(identity(
            host.terminals.supervisor_pid_for_test(instance).unwrap(),
        ));
        owned.push(terminal_identity(&host, instance).await);
    }
    let view = host.request_quit().unwrap();
    let repeated = host.request_quit().unwrap();
    host.cancel_quit(view.id.as_ref().unwrap()).unwrap();
    let before = [
        one.instance.instance_id.clone(),
        two.instance.instance_id.clone(),
    ]
    .map(|id| {
        crate::store::CoreStore::lock(host.workbench.store())
            .unwrap()
            .terminal_instance(&id)
            .unwrap()
            .unwrap()
            .view
            .instance
    });
    let control_alive = host.gateway.lock().unwrap().is_some();
    let marker_kept = !std::fs::read(data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    let answers = [
        one.instance.instance_id.clone(),
        two.instance.instance_id.clone(),
    ]
    .map(|id| host.terminals.input(&id, "go\n", false));
    let ended = [
        terminal_ended(&host, &one.instance.instance_id).await,
        terminal_ended(&host, &two.instance.instance_id).await,
    ];
    let shutdown = host.shutdown().await;
    let remaining: Vec<_> = owned
        .into_iter()
        .filter(|before| {
            durio_platform::current()
                .running_process(before.pid)
                .unwrap()
                .is_some_and(|now| now.identity == *before)
        })
        .collect();

    assert!(
        shutdown.problems.is_empty(),
        "the actual Host shutdown returned problems: {shutdown:?}"
    );
    assert!(
        remaining.is_empty(),
        "the same captured owned identities remain live after Host shutdown: {remaining:?}"
    );
    assert!(
        ended.iter().all(|instance| matches!(
            instance.state,
            durio_protocol::terminal::TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 7 })
            }
        )),
        "the finite fixture commands must end from their real input, not natural expiry or cleanup: {ended:?}"
    );

    let mut actual: Vec<_> = view
        .resources
        .iter()
        .filter(|r| r.kind == durio_protocol::lifecycle::QuitResourceKind::Terminal)
        .map(|r| r.id.clone())
        .collect();
    actual.sort();
    let mut expected = vec![one.instance.instance_id, two.instance.instance_id];
    expected.sort();
    assert_eq!(
        actual, expected,
        "quit review must enumerate both registered Workspaces, not just the current terminal list"
    );
    assert_eq!(
        view.id, repeated.id,
        "duplicate native requests keep the same review identity"
    );
    assert!(
        before
            .iter()
            .all(|instance| instance.stop_requested_at.is_none() && instance.ended_at.is_none()),
        "request/cancel cannot stop or recreate existing terminals: {before:?}"
    );
    assert!(
        control_alive && marker_kept,
        "cancel before confirmation must preserve the live Host control plane and abnormal marker"
    );
    assert!(
        answers
            .iter()
            .all(|a| matches!(a, durio_protocol::terminal::TerminalAnswer::Accepted)),
        "the same real terminal instances remain interactive after cancel: {answers:?}"
    );
}

#[tokio::test]
async fn confirming_quit_stops_only_the_old_workspace_instances_and_cancel_keeps_the_host_usable() {
    use durio_protocol::terminal::{StartTerminal, TerminalMode};
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (host, area) = start_host(data.path(), exec.path(), supervisor_program()).await;
    let host: StdArc<Host> = StdArc::from(host);
    register_host_tools(&host, &area, tools.path(), exec.path()).await;
    let mut status = host.gateway_status.clone();
    let connected = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = connected.status else {
        unreachable!()
    };
    let gateway = identity(pid);
    let mut owned = vec![gateway];
    let command = r#"printf 'READY\n'; if read -r -t 10 line && [ "$line" = go ]; then exit 7; else exit 91; fi"#;
    host.workbench
        .open(async { Ok(Some(first.path().to_path_buf())) })
        .await;
    let first_ws = host.workbench.current().unwrap().unwrap().workspace.id;
    let one = host
        .terminals
        .start(&StartTerminal {
            workspace_id: first_ws,
            command: command.into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    host.workbench
        .open(async { Ok(Some(second.path().to_path_buf())) })
        .await;
    let second_ws = host.workbench.current().unwrap().unwrap().workspace.id;
    let two = host
        .terminals
        .start(&StartTerminal {
            workspace_id: second_ws.clone(),
            command: command.into(),
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap();
    let old = [one.instance.instance_id, two.instance.instance_id];
    for id in &old {
        owned.push(identity(
            host.terminals.supervisor_pid_for_test(id).unwrap(),
        ));
        owned.push(terminal_identity(&host, id).await);
    }
    let id = host.request_quit().unwrap().id.unwrap();
    let (entered, release) = host.hold_quit_after_stop_for_test();
    let confirming = tokio::spawn({
        let host = host.clone();
        let id = id.clone();
        async move { host.confirm_quit(&id).await }
    });
    tokio::time::timeout(Duration::from_secs(20), entered)
        .await
        .unwrap()
        .unwrap();
    let old_at_stop = old.each_ref().map(|id| recorded_instance(&host, id));
    let canceled = host.cancel_quit(&id);
    let fresh = host.terminals.start(&StartTerminal {
        workspace_id: second_ws,
        command: r#"printf 'FRESH_READY\n'; if read -r -t 10 line && [ "$line" = go ]; then exit 0; else exit 91; fi"#.into(),
        mode: TerminalMode::Pipes, service_port: None, read_only: None,
    }).await;
    let fresh_id = fresh
        .as_ref()
        .ok()
        .map(|view| view.instance.instance_id.clone());
    if let Some(id) = &fresh_id {
        owned.push(identity(
            host.terminals.supervisor_pid_for_test(id).unwrap(),
        ));
        owned.push(terminal_identity(&host, id).await);
    }
    let _ = release.send(());
    let confirmed = confirming.await;
    let fresh_before_cleanup = fresh_id.as_ref().map(|id| recorded_instance(&host, id));
    let control_alive = host.gateway.lock().unwrap().is_some()
        && durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
    let marker_kept = !std::fs::read(data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    for id in &old {
        let _ = host.terminals.input(id, "go\n", false);
    }
    if let Some(id) = &fresh_id {
        let _ = host.terminals.input(id, "go\n", false);
    }
    let ended = [
        terminal_ended(&host, &old[0]).await,
        terminal_ended(&host, &old[1]).await,
    ];
    let fresh_ended = match &fresh_id {
        Some(id) => Some(terminal_ended(&host, id).await),
        None => None,
    };
    let shutdown = host.shutdown().await;
    let remaining: Vec<_> = owned
        .into_iter()
        .filter(|before| {
            durio_platform::current()
                .running_process(before.pid)
                .unwrap()
                .is_some_and(|now| now.identity == *before)
        })
        .collect();

    assert!(
        shutdown.problems.is_empty(),
        "normal isolated Host cleanup failed: {shutdown:?}"
    );
    assert!(
        remaining.is_empty(),
        "captured owned identities remain after normal shutdown: {remaining:?}"
    );
    assert!(
        ended
            .iter()
            .all(|view| matches!(view.collection, Some(ProcessCollection::Collected { .. }))),
        "both old finite instances need their actual collection before business assertions: {ended:?}"
    );
    assert!(
        ended
            .iter()
            .zip(&old_at_stop)
            .all(|(ended, stopped)| stopped.stop_requested_at.is_some()
                || matches!(
                    ended.state,
                    durio_protocol::terminal::TerminalState::Exited {
                        exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 7 })
                    }
                )),
        "an un-stopped RED fixture must end from its actual go input, not timeout: {ended:?}"
    );
    assert!(
        fresh_ended.as_ref().is_none_or(|view| matches!(
            view.state,
            durio_protocol::terminal::TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 0 })
            }
        )),
        "a fresh finite instance must end from actual go input: {fresh_ended:?}"
    );

    assert!(
        control_alive && marker_kept,
        "first confirmation/cancel must preserve the real Host control plane and abnormal marker"
    );
    assert!(
        old_at_stop
            .iter()
            .all(|view| view.stop_requested_at.is_some()),
        "first confirmation must stop the accepted instances in both Workspaces before opening admission after cancel: {old_at_stop:?}"
    );
    assert!(
        canceled.as_ref().is_ok_and(|view| view.id.is_none()),
        "cancel should return the real Host to idle: {canceled:?}"
    );
    assert!(
        fresh_before_cleanup
            .as_ref()
            .is_some_and(|view| view.stop_requested_at.is_none() && view.ended_at.is_none()),
        "the old stop continuation must not stop or recreate a separately admitted fresh instance: {fresh_before_cleanup:?}"
    );
    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|reply| reply.as_ref().is_ok_and(|view| view.id.is_none())),
        "cancel wins over the late stop result without reviving old activities: {confirmed:?}"
    );
    assert!(
        ended.iter().all(|view| view.seq == 1),
        "old instances remain the same actual attempts"
    );
}

#[tokio::test]
async fn an_uncanceled_quit_waits_for_actual_terminal_results_before_ready_and_keeps_admission_closed()
 {
    use durio_protocol::terminal::{StartTerminal, TerminalMode};
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let (host, area) = start_host(data.path(), exec.path(), supervisor_program()).await;
    register_host_tools(&host, &area, tools.path(), exec.path()).await;
    let mut status = host.gateway_status.clone();
    let connected = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = connected.status else {
        unreachable!()
    };
    let gateway = identity(pid);
    let mut owned = vec![gateway];
    host.workbench
        .open(async { Ok(Some(project.path().to_path_buf())) })
        .await;
    let project_ws = host.workbench.current().unwrap().unwrap().workspace.id;
    let request = StartTerminal {
        workspace_id: project_ws,
        command: r#"printf 'READY\n'; if read -r -t 10 line && [ "$line" = go ]; then exit 7; else exit 91; fi"#.into(),
        mode: TerminalMode::Pipes, service_port: None, read_only: None,
    };
    let original = host.terminals.start(&request).await.unwrap();
    let old = original.instance.instance_id;
    owned.push(identity(
        host.terminals.supervisor_pid_for_test(&old).unwrap(),
    ));
    owned.push(terminal_identity(&host, &old).await);
    let id = host.request_quit().unwrap().id.unwrap();
    let confirmed = host.confirm_quit(&id).await;
    let at_return = recorded_instance(&host, &old);
    let control_alive = host.gateway.lock().unwrap().is_some()
        && durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
    let marker_kept = !std::fs::read(data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    let fresh = host.terminals.start(&request).await;
    let fresh_id = fresh
        .as_ref()
        .ok()
        .map(|view| view.instance.instance_id.clone());
    if let Some(id) = &fresh_id {
        owned.push(identity(
            host.terminals.supervisor_pid_for_test(id).unwrap(),
        ));
        owned.push(terminal_identity(&host, id).await);
        let _ = host.terminals.input(id, "go\n", false);
    }
    let _ = host.terminals.input(&old, "go\n", false);
    let ended = terminal_ended(&host, &old).await;
    let fresh_ended = match &fresh_id {
        Some(id) => Some(terminal_ended(&host, id).await),
        None => None,
    };
    let shutdown = host.shutdown().await;
    let remaining: Vec<_> = owned
        .into_iter()
        .filter(|before| {
            durio_platform::current()
                .running_process(before.pid)
                .unwrap()
                .is_some_and(|now| now.identity == *before)
        })
        .collect();

    assert!(
        shutdown.problems.is_empty(),
        "normal isolated Host cleanup failed: {shutdown:?}"
    );
    assert!(
        remaining.is_empty(),
        "captured owned identities remain after normal shutdown: {remaining:?}"
    );
    assert!(
        matches!(ended.collection, Some(ProcessCollection::Collected { .. })),
        "old finite instance must have an actual collection: {ended:?}"
    );
    assert!(
        !matches!(
            ended.state,
            durio_protocol::terminal::TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 91 })
            }
        ),
        "the finite old command must not be credited as stopped after natural expiry: {ended:?}"
    );
    assert!(
        fresh_ended.as_ref().is_none_or(|view| matches!(
            view.state,
            durio_protocol::terminal::TerminalState::Exited {
                exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 7 })
            }
        )),
        "an unexpectedly accepted finite instance still ends by go, not expiry: {fresh_ended:?}"
    );

    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|view| view.phase == durio_protocol::lifecycle::QuitPhase::Ready),
        "an uncanceled confirmation must await its actual stop results before reporting Ready: {confirmed:?}, {at_return:?}"
    );
    assert!(
        at_return.ended_at.is_some()
            && matches!(
                at_return.collection,
                Some(ProcessCollection::Collected { .. })
            ),
        "Ready cannot be inferred from a stop intent before the actual terminal result: {at_return:?}"
    );
    assert!(
        fresh.is_err(),
        "Ready still refuses a new instance until cancel or final exit: {fresh:?}"
    );
    assert!(
        control_alive && marker_kept,
        "Ready must keep the same control plane and nonempty marker until final commit"
    );
}

fn recorded_instance(host: &Host, id: &str) -> durio_protocol::terminal::TerminalInstanceView {
    CoreStore::lock(host.workbench.store())
        .unwrap()
        .terminal_instance(id)
        .unwrap()
        .unwrap()
        .view
        .instance
}

fn identity(pid: u32) -> durio_platform::ProcessIdentity {
    durio_platform::current()
        .running_process(pid)
        .unwrap()
        .unwrap()
        .identity
}

async fn terminal_identity(host: &Host, instance_id: &str) -> durio_platform::ProcessIdentity {
    for _ in 0..400 {
        let instance = crate::store::CoreStore::lock(host.workbench.store())
            .unwrap()
            .terminal_instance(instance_id)
            .unwrap()
            .unwrap()
            .view
            .instance;
        if let Some(pid) = instance.leader {
            return identity(pid);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the finite fixture instance {instance_id} did not report its real process identity");
}

async fn terminal_ended(
    host: &Host,
    instance_id: &str,
) -> durio_protocol::terminal::TerminalInstanceView {
    for _ in 0..600 {
        let instance = crate::store::CoreStore::lock(host.workbench.store())
            .unwrap()
            .terminal_instance(instance_id)
            .unwrap()
            .unwrap()
            .view
            .instance;
        if instance.ended_at.is_some() {
            return instance;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the finite terminal {instance_id} did not end");
}

#[tokio::test]
async fn a_gateway_log_failure_keeps_exit_unconfirmed() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join("logs/gateway.log")).unwrap();
    let host = reopen(data.path(), exec.path()).await;

    let report = host.shutdown().await;

    assert!(
        !std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty(),
        "a real child log write failure must not be hidden behind a clean exit"
    );
    assert!(
        report
            .problems
            .iter()
            .any(|error| error.contains("gateway.log"))
    );
    assert!(report.gateway.outcomes.iter().any(|exit| exit.log.is_err()));
    let repeated = host.shutdown().await;
    assert_eq!(
        repeated.problems, report.problems,
        "a repeated shutdown retains the actual failure"
    );
    assert!(
        !std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_supervisor_log_failure_is_returned_from_the_actual_child_completion_chain() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join("logs/supervisor.log")).unwrap();
    let host = reopen(data.path(), exec.path()).await;

    let report = host.shutdown().await;

    assert!(
        report
            .problems
            .iter()
            .any(|problem| problem.contains("supervisor.log")),
        "the real supervisor log open failure must reach the host exit result: {report:?}"
    );
    assert!(
        !report.supervisors.exits.is_empty(),
        "the actual self-check child has a completion result"
    );
    assert!(
        report.supervisors.pending.is_empty(),
        "all child/log JoinHandles have completed: {report:?}"
    );
    assert!(report.supervisors.exits.iter().all(|exit| matches!(
        exit.collection,
        crate::gateway::Collected::OnTerminate | crate::gateway::Collected::AfterKill
    )));
    assert!(
        report.supervisors.logs.iter().any(|log| log.result.is_err()
            && report
                .supervisors
                .exits
                .iter()
                .any(|exit| exit.pid == log.pid)),
        "the failed log belongs to a real completed child"
    );
    assert!(
        !std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty(),
        "a child log failure must remain distinguishable from a normal exit"
    );
}

#[tokio::test]
async fn a_clean_host_shutdown_joins_supervisor_results_and_logs_before_clearing_the_marker() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let host = reopen(data.path(), exec.path()).await;

    let report = host.shutdown().await;

    assert!(report.problems.is_empty(), "{report:?}");
    assert!(report.supervisors.pending.is_empty());
    assert!(!report.supervisors.exits.is_empty());
    assert!(report.supervisors.logs.iter().any(|log| {
        log.result.is_ok()
            && report
                .supervisors
                .exits
                .iter()
                .any(|exit| exit.pid == log.pid)
    }));
    assert!(
        std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_failed_exit_marker_write_is_returned_instead_of_claiming_a_normal_exit() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let host = reopen(data.path(), exec.path()).await;
    let original = std::fs::read(data.path().join("exit.marker")).unwrap();
    std::fs::create_dir(data.path().join("exit.marker.partial")).unwrap();

    let report = host.shutdown().await;

    assert!(
        report
            .problems
            .iter()
            .any(|problem| problem.contains("退出标记") || problem.contains("exit.marker")),
        "the actual marker replacement failure must be returned to the quit coordinator: {report:?}"
    );
    assert_eq!(
        std::fs::read(data.path().join("exit.marker")).unwrap(),
        original
    );
    assert_eq!(
        host.shutdown().await.problems,
        report.problems,
        "a repeated shutdown keeps the real marker failure"
    );
}

#[tokio::test]
async fn an_unresolved_recovered_resource_keeps_the_abnormal_exit_marker() {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let host = reopen(data.path(), exec.path()).await;
    assert!(still_held(&host, &root));

    host.shutdown().await;

    assert!(
        !std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty(),
        "an unresolved resource must not be recorded as a clean exit"
    );
    assert!(matches!(
        host.runs.run_detail("r").unwrap().unwrap().tool_calls[0].collection,
        Some(ProcessCollection::Pending { .. })
    ));
}

#[tokio::test]
async fn an_applicable_user_release_keeps_pending_history_and_allows_a_clean_exit() {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);
    let host = reopen(data.path(), exec.path()).await;
    let item = loop {
        if let Some(item) = host
            .runs
            .process_recoveries("r")
            .unwrap()
            .into_iter()
            .find(|item| item.can_confirm)
        {
            break item;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    host.runs
        .confirm_process_release(&durio_protocol::recovery::ConfirmProcessRelease {
            recovery_id: item.id,
            run_id: item.run_id,
            target: item.target,
            processes_stopped: true,
            note: "Synthetic history only; no process was started".into(),
        })
        .unwrap();

    host.shutdown().await;

    assert!(
        std::fs::read(data.path().join("exit.marker"))
            .unwrap()
            .is_empty()
    );
    let detail = host.runs.run_detail("r").unwrap().unwrap();
    assert!(matches!(
        detail.tool_calls[0].collection,
        Some(ProcessCollection::Pending { .. })
    ));
    assert!(detail.tool_calls[0].user_release.as_ref().unwrap().applies);
}

mod resources;

#[tokio::test]
async fn a_canceled_shutdown_wait_keeps_the_owned_gateway_result_and_its_actual_log_failure() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join("logs/gateway.log")).unwrap();
    let host: StdArc<Host> = StdArc::from(reopen(data.path(), exec.path()).await);
    let mut status = host.gateway_status.clone();
    let update = tokio::time::timeout(
        Duration::from_secs(20),
        status.wait_for(|update| matches!(update.status, GatewayStatus::Connected { .. })),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    let GatewayStatus::Connected { pid, .. } = update.status else {
        unreachable!()
    };
    let gateway = identity(pid);
    let (entered, release) = host.hold_shutdown_after_take_for_test();
    let waiting = {
        let host = host.clone();
        tokio::spawn(async move { host.shutdown().await })
    };
    tokio::time::timeout(Duration::from_secs(2), entered)
        .await
        .unwrap()
        .unwrap();
    let taken_while_waiting = host.gateway.lock().unwrap().is_none();
    waiting.abort();
    let caller_canceled = waiting.await.is_err_and(|error| error.is_cancelled());
    let receiver_still_owned = release.send(()).is_ok();
    // Only observe this captured identity; the actual Gateway task/OwnedChild performs all shutdown.
    let mut gateway_gone = false;
    for _ in 0..600 {
        gateway_gone = !durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
        if gateway_gone {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let repeated = host.shutdown().await;
    let again = host.shutdown().await;
    let marker_kept = !std::fs::read(data.path().join("exit.marker"))
        .unwrap()
        .is_empty();

    assert!(
        taken_while_waiting && caller_canceled,
        "fixture canceled the actual caller after Gateway extraction"
    );
    assert!(
        gateway_gone,
        "captured actual Gateway identity remains after normal owned shutdown"
    );
    assert!(
        repeated.supervisors.problems().is_empty(),
        "current actual self-check/supervisor cleanup: {repeated:?}"
    );
    assert_eq!(
        again.problems, repeated.problems,
        "a repeated shutdown retains the same actual result"
    );
    let outcomes = |report: &crate::host::ShutdownReport| {
        report
            .gateway
            .outcomes
            .iter()
            .map(|outcome| (outcome.pid, outcome.collection, outcome.log.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        outcomes(&again),
        outcomes(&repeated),
        "repeated shutdown preserves the same actual Gateway outcomes and log failures"
    );
    eprintln!("shutdown_wait_seam: release_receiver_available={receiver_still_owned}");
    assert!(
        repeated
            .gateway
            .outcomes
            .iter()
            .any(|outcome| outcome.pid == gateway.pid && outcome.log.is_err())
            && repeated
                .problems
                .iter()
                .any(|problem| problem.contains("gateway.log"))
            && marker_kept,
        "canceling a shutdown waiter must retain the owned actual Gateway/log failure instead of reporting empty clean shutdown: receiver_owned={receiver_still_owned}, marker_kept={marker_kept}, {repeated:?}"
    );
}

mod history;
