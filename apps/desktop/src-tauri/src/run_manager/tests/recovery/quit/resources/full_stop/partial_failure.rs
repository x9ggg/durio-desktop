//! 73: partial stop preserves actual effects and attempts independent captured instances.
use super::*;
use durio_protocol::terminal::{StartTerminal, TerminalMode, TerminalState};

#[tokio::test]
async fn a_failed_run_stop_record_preserves_the_actual_stop_and_still_attempts_the_independent_terminal()
 {
    let mut fx = ResourcesFx::new().await;
    let old = probe(&fx, &fx.workspace_id, &fx.workspace).await;
    fx.owned.extend(old.owned.clone());
    let project = tempfile::tempdir().unwrap();
    let terminal_root = project.path().canonicalize().unwrap();
    fx.host
        .workbench
        .open(async { Ok(Some(terminal_root.clone())) })
        .await;
    let terminal_ws = fx.host.workbench.current().unwrap().unwrap().workspace.id;
    let terminal = fx.host.terminals.start(&StartTerminal {
        workspace_id: terminal_ws,
        command: r#"trap 'printf "DURIO_TERMINAL_STOP_SEEN\n"; exit 7' TERM; echo $$ > terminal-ready.pid; end=$((SECONDS+12)); while [ ! -e terminal-go ] && [ "$SECONDS" -lt "$end" ]; do sleep 0.02; done; [ -e terminal-go ] || exit 91; printf 'DURIO_TERMINAL_GO\n'; exit 0"#.into(),
        mode: TerminalMode::Pipes,
        service_port: None,
        read_only: None,
    }).await.unwrap();
    let instance = terminal.instance.instance_id;
    fx.owned.push(identity(
        fx.host
            .terminals
            .supervisor_pid_for_test(&instance)
            .unwrap(),
    ));
    let leader = terminal_identity(&fx.host, &instance).await;
    fx.owned.push(leader);
    let mut ready_pid = None;
    for _ in 0..400 {
        ready_pid = std::fs::read_to_string(terminal_root.join("terminal-ready.pid"))
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok());
        if ready_pid.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        ready_pid,
        Some(leader.pid),
        "actual Terminal leader installs TERM trap before failure injection"
    );
    // Exact failure source from existing stop.rs regression; only Run stop-intent record fails.
    fx.host.runs.store().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_stop BEFORE UPDATE OF stop_requested_at ON run
         BEGIN SELECT RAISE(ABORT, 'injected stop record failure'); END",
    );
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let answer = fx.host.confirm_quit(&id).await;
    let at_reply = fx.host.lifecycle.view();
    let terminal_at_reply = recorded_instance(&fx.host, &instance);
    let old_at_reply = fx.host.runs.run_detail(&old.run.id).unwrap().unwrap();
    // Do not await an unrequested stop when testing today's short circuit.
    let terminal_actual_before_cleanup = if terminal_at_reply.stop_requested_at.is_some() {
        Some(terminal_ended(&fx.host, &instance).await)
    } else {
        None
    };
    let old_actual_before_cleanup = fx
        .detail_when(&old.run.id, |detail| {
            terminal_run(detail)
                && detail.tool_calls.iter().any(|tool| {
                    tool.id == old.tool.id && tool.ended_at.is_some() && tool.collection.is_some()
                })
        })
        .await;
    let old_output = fx
        .host
        .runs
        .tool_call_records(&old.tool.id)
        .unwrap()
        .output
        .unwrap_or_default();
    let gateway = fx.owned[1];
    let control_alive = fx.host.gateway.lock().unwrap().is_some()
        && durio_platform::current()
            .running_process(gateway.pid)
            .unwrap()
            .is_some_and(|now| now.identity == gateway);
    let marker_kept = !std::fs::read(fx._data.path().join("exit.marker"))
        .unwrap()
        .is_empty();
    let canceled = fx.host.cancel_quit(&id);
    let next = fx.host.request_quit().unwrap();
    fx.host.cancel_quit(next.id.as_deref().unwrap()).unwrap();
    // All at-reply/actual-stop facts precede fallback. File gates finish unrequested objects normally.
    std::fs::write(old.root.join("durio-go"), "normal old fallback").unwrap();
    std::fs::write(
        terminal_root.join("terminal-go"),
        "normal Terminal fallback",
    )
    .unwrap();
    let old_ended = fx.finished(&old.run.id).await;
    let terminal_ended = terminal_ended(&fx.host, &instance).await;
    fx.shutdown().await;

    assert!(
        old_ended
            .tool_calls
            .iter()
            .all(|tool| !matches!(tool.state, ToolCallState::Exited { exit_code: 91, .. }))
            && !matches!(
                terminal_ended.state,
                TerminalState::Exited {
                    exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 91 })
                }
            ),
        "finite guard expiry is fixture INVALID, never the business stop oracle"
    );
    let actual = old_actual_before_cleanup
        .tool_calls
        .iter()
        .find(|tool| tool.id == old.tool.id)
        .unwrap();
    assert!(
        old_at_reply.run.stop_request.is_none()
            && old_ended.run.stop_request.is_none()
            && old_ended
                .run
                .trace_gap
                .as_deref()
                .is_some_and(|gap| gap.contains("injected stop record failure")),
        "failed durable stop intent must not be fabricated; original record failure remains visible"
    );
    assert!(
        actual.host_stop.is_some()
            && actual.state
                == (ToolCallState::Exited {
                    exit_code: 5,
                    signal: None
                })
            && matches!(
                actual.collection,
                Some(ProcessCollection::Collected { forced: false })
            )
            && old_output.contains("DURIO_STOP_SEEN"),
        "a stop already in effect remains real despite record failure/cancel: {old_actual_before_cleanup:?}"
    );
    assert!(
        terminal_at_reply.stop_requested_at.is_some()
            && terminal_actual_before_cleanup
                .as_ref()
                .is_some_and(|actual| matches!(
                    actual.state,
                    TerminalState::Exited {
                        exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 7 })
                    }
                ) && matches!(
                    actual.collection,
                    Some(ProcessCollection::Collected { forced: false })
                )),
        "the first Run record error cannot skip this independent captured Terminal: {terminal_at_reply:?}"
    );
    assert!(
        at_reply.id.as_deref() == Some(id.as_str())
            && at_reply.phase == QuitPhase::Pending
            && at_reply
                .problems
                .iter()
                .any(|problem| problem.contains("injected stop record failure")),
        "UI must see the real partial stop/error and a new decision, not stranded Stopping: answer={answer:?}, {at_reply:?}"
    );
    assert!(
        control_alive
            && marker_kept
            && canceled
                .as_ref()
                .is_ok_and(|view| view.phase == QuitPhase::Idle)
            && next.id.as_deref() != Some(id.as_str()),
        "the same control plane remains usable for return/another decision without reviving old work"
    );
}
