#[tokio::test]
async fn an_uncanceled_quit_waits_for_actual_terminal_results_before_ready_and_keeps_admission_closed() {
    use durio_protocol::terminal::{StartTerminal, TerminalMode};
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let (host, area) = start_host(data.path(), exec.path(), supervisor_program()).await;
    register_host_tools(&host, &area, tools.path(), exec.path()).await;
    let mut status = host.gateway_status.clone();
    let connected = tokio::time::timeout(Duration::from_secs(20), status.wait_for(|update|
        matches!(update.status, GatewayStatus::Connected { .. })
    )).await.unwrap().unwrap().clone();
    let GatewayStatus::Connected { pid, .. } = connected.status else { unreachable!() };
    let gateway = identity(pid);
    let mut owned = vec![gateway];
    host.workbench.open(async { Ok(Some(project.path().to_path_buf())) }).await;
    let request = StartTerminal {
        command: r#"printf 'READY\n'; if read -r -t 10 line && [ "$line" = go ]; then exit 7; else exit 91; fi"#.into(),
        mode: TerminalMode::Pipes, service_port: None,
    };
    let original = host.terminals.start(&request).await.unwrap();
    let old = original.instance.instance_id;
    owned.push(identity(host.terminals.supervisor_pid_for_test(&old).unwrap()));
    owned.push(terminal_identity(&host, &old).await);
    let id = host.request_quit().unwrap().id.unwrap();
    let confirmed = host.confirm_quit(&id).await;
    let at_return = recorded_instance(&host, &old);
    let control_alive = host.gateway.lock().unwrap().is_some()
        && durio_platform::current().running_process(gateway.pid).unwrap().is_some_and(|now| now.identity == gateway);
    let marker_kept = !std::fs::read(data.path().join("exit.marker")).unwrap().is_empty();
    let fresh = host.terminals.start(&request).await;
    let fresh_id = fresh.as_ref().ok().map(|view| view.instance.instance_id.clone());
    if let Some(id) = &fresh_id {
        owned.push(identity(host.terminals.supervisor_pid_for_test(id).unwrap()));
        owned.push(terminal_identity(&host, id).await);
        let _ = host.terminals.input(id, "go\n", false);
    }
    let _ = host.terminals.input(&old, "go\n", false);
    let ended = terminal_ended(&host, &old).await;
    let fresh_ended = match &fresh_id { Some(id) => Some(terminal_ended(&host, id).await), None => None };
    let shutdown = host.shutdown().await;
    let remaining: Vec<_> = owned.into_iter().filter(|before|
        durio_platform::current().running_process(before.pid).unwrap().is_some_and(|now| now.identity == *before)
    ).collect();

    assert!(shutdown.problems.is_empty(), "normal isolated Host cleanup failed: {shutdown:?}");
    assert!(remaining.is_empty(), "captured owned identities remain after normal shutdown: {remaining:?}");
    assert!(matches!(ended.collection, Some(ProcessCollection::Collected { .. })), "old finite instance must have an actual collection: {ended:?}");
    assert!(!matches!(ended.state, durio_protocol::terminal::TerminalState::Exited {
        exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 91 })
    }), "the finite old command must not be credited as stopped after natural expiry: {ended:?}");
    assert!(fresh_ended.as_ref().is_none_or(|view| matches!(view.state,
        durio_protocol::terminal::TerminalState::Exited { exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 7 }) })),
        "an unexpectedly accepted finite instance still ends by go, not expiry: {fresh_ended:?}");

    assert!(confirmed.as_ref().is_ok_and(|view| view.phase == durio_protocol::lifecycle::QuitPhase::Ready),
        "an uncanceled confirmation must await its actual stop results before reporting Ready: {confirmed:?}, {at_return:?}");
    assert!(at_return.ended_at.is_some() && matches!(at_return.collection, Some(ProcessCollection::Collected { .. })),
        "Ready cannot be inferred from a stop intent before the actual terminal result: {at_return:?}");
    assert!(fresh.is_err(), "Ready still refuses a new instance until cancel or final exit: {fresh:?}");
    assert!(control_alive && marker_kept, "Ready must keep the same control plane and nonempty marker until final commit");
}

