//! Actual quit stop/cancel paths with finite owned probe and held upstream response.
use super::*;
use durio_protocol::lifecycle::QuitPhase;

struct Probe {
    run: RunSummary,
    tool: durio_protocol::app::ToolCallView,
    root: PathBuf,
    owned: Vec<durio_platform::ProcessIdentity>,
}

async fn probe(fx: &ResourcesFx, workspace_id: &str, root: &std::path::Path) -> Probe {
    std::fs::write(root.join("durio-marker.txt"), "DURIO_WORKSPACE_MARKER\n").unwrap();
    // Explicit-exec quit scope: leader is the script after its TERM trap has been installed.
    std::fs::write(
        root.join("durio-probe.sh"),
        r#"trap 'printf "DURIO_STOP_SEEN\n"; exit 5' TERM
echo $$ > durio-shell.pid
end=$((SECONDS+12))
while [ ! -e durio-go ] && [ "$SECONDS" -lt "$end" ]; do sleep 0.02; done
[ -e durio-go ] || exit 91
echo DURIO_PROBE_DONE
"#,
    )
    .unwrap();
    let run = match fx
        .host
        .runs
        .start_run(&new_turn(
            workspace_id,
            "durio-fake:quit-exec-probe",
            &key(),
        ))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("actual probe accepted: {other:?}"),
    };
    let running = fx
        .detail_when(&run.id, |detail| {
            detail.tool_calls.iter().any(|tool| {
                matches!(tool.state, ToolCallState::Running)
                    && tool.process_leader.is_some()
                    && tool.supervisor_pid.is_some()
            }) && std::fs::read_to_string(root.join("durio-shell.pid"))
                .ok()
                .and_then(|value| value.trim().parse::<u32>().ok())
                .is_some()
        })
        .await;
    let tool = running
        .tool_calls
        .iter()
        .find(|tool| tool.process_leader.is_some())
        .unwrap()
        .clone();
    let script_pid = std::fs::read_to_string(root.join("durio-shell.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        tool.process_leader,
        Some(script_pid),
        "fixture explicit exec must bind the script trap exit to the actual Tool leader"
    );
    let owned = vec![
        identity(tool.supervisor_pid.unwrap()),
        identity(tool.process_leader.unwrap()),
        identity(script_pid),
    ];
    Probe {
        run,
        tool,
        root: root.to_path_buf(),
        owned,
    }
}

fn terminal_run(detail: &RunDetail) -> bool {
    !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running)
}

fn captured_ended(view: &durio_protocol::lifecycle::QuitView, ids: &[&str]) -> bool {
    view.phase == QuitPhase::Ready
        && ids.iter().all(|id| {
            view.resources
                .iter()
                .any(|resource| resource.id == *id && resource.state == QuitResourceState::Ended)
        })
}

#[tokio::test]
async fn confirming_quit_stops_the_captured_run_and_tool_and_refreshes_work_before_ready() {
    let mut fx = ResourcesFx::new().await;
    let old = probe(&fx, &fx.workspace_id, &fx.workspace).await;
    fx.owned.extend(old.owned.clone());
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let confirmed = fx.host.confirm_quit(&id).await;
    let at_reply = fx.host.runs.run_detail(&old.run.id).unwrap().unwrap();
    let actual = at_reply
        .tool_calls
        .iter()
        .find(|tool| tool.id == old.tool.id)
        .unwrap()
        .clone();
    let output_at_reply = fx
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
    // Only cleanup after the at-reply oracle: do not credit these actions as quit's stop.
    let _ = fx.host.runs.stop_run(&old.run.id);
    std::fs::write(old.root.join("durio-go"), "normal fallback").unwrap();
    let ended = fx.finished(&old.run.id).await;
    fx.shutdown().await;

    assert!(
        !ended
            .tool_calls
            .iter()
            .any(|tool| matches!(tool.state, ToolCallState::Exited { exit_code: 91, .. })),
        "finite probe expiry91 is fixture INVALID, not a requested stop result"
    );
    assert!(
        at_reply.run.stop_request.is_some() && actual.host_stop.is_some(),
        "first confirmation must synchronously request stop for its captured Run/tool: {at_reply:?}"
    );
    assert!(
        terminal_run(&at_reply)
            && actual.ended_at.is_some()
            && matches!(
                actual.state,
                ToolCallState::Exited {
                    exit_code: 5,
                    signal: None
                }
            )
            && matches!(
                actual.collection,
                Some(ProcessCollection::Collected { forced: false })
            )
            && output_at_reply.contains("DURIO_STOP_SEEN"),
        "Ready needs the actual cooperative tool exit/output/collection and logical Run terminal state: {at_reply:?}"
    );
    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|view| captured_ended(view, &[&old.run.id, &old.tool.id])),
        "Targets.work must refresh the captured Run/tool identities to recorded Ended, not keep the first Active snapshot: {confirmed:?}"
    );
    assert!(
        control_alive && marker_kept,
        "first stop keeps same control plane/marker until final commit"
    );
}

#[tokio::test]
async fn a_stopped_run_cannot_finish_quit_while_its_sent_attempt_is_held_and_the_actual_response_refreshes_work()
 {
    let fx = ResourcesFx::new().await;
    let run = fx.start("durio-fake:model-held");
    let inflight = fx
        .detail_when(&run.id, |detail| {
            detail
                .model_requests
                .iter()
                .flat_map(|request| &request.attempts)
                .any(|attempt| attempt.state == AttemptState::InFlight && attempt.sent_at.is_some())
        })
        .await;
    let attempt = inflight
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|attempt| attempt.state == AttemptState::InFlight)
        .unwrap()
        .clone();
    for _ in 0..400 {
        if fx.upstream.captured().await.len() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let (stopped, continue_stop) = fx.host.hold_quit_after_stop_for_test();
    // Proposed minimal cfg(test) one-shot after the first actual work refresh, before Ready decision.
    let (refreshed, continue_refresh) = fx.host.hold_quit_after_refresh_for_test();
    let observe = async {
        stopped.await.unwrap();
        let at_stop = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        let logically_ended = if at_stop.run.stop_request.is_some() {
            Some(fx.detail_when(&run.id, terminal_run).await)
        } else {
            None // do not turn today's missing stop into an awaiting-timeout RED
        };
        let during_held = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
        if at_stop.run.stop_request.is_none() {
            let _ = fx.host.runs.stop_run(&run.id);
        }
        let _ = continue_stop.send(());
        let snapshot = refreshed.await.unwrap();
        let phase_while_held = fx.host.lifecycle.view().phase;
        let released = fx.upstream.release().await;
        let _ = continue_refresh.send(());
        (
            at_stop,
            logically_ended,
            during_held,
            snapshot,
            phase_while_held,
            released,
        )
    };
    let (confirmed, (at_stop, logically_ended, during_held, snapshot, phase_while_held, released)) =
        tokio::join!(fx.host.confirm_quit(&id), observe);
    let at_reply = fx.host.runs.run_detail(&run.id).unwrap().unwrap();
    let ended = fx.finished(&run.id).await;
    let sent = fx.upstream.captured().await.len();
    fx.shutdown().await;

    assert!(
        released == 1 && sent == 1,
        "actual sent/held response explicitly released; stopped endpoint sends no follow-up"
    );
    assert!(
        at_stop.run.stop_request.is_some() && logically_ended.as_ref().is_some_and(terminal_run),
        "capture/stop requests existing Run stop and uses its existing Provider cancel/ack/grace semantics: {at_stop:?}"
    );
    assert!(
        during_held
            .model_requests
            .iter()
            .flat_map(|request| &request.attempts)
            .any(|entry| entry.id == attempt.id
                && entry.state == AttemptState::InFlight
                && entry.ended_at.is_none()),
        "logical Run stop must not fabricate an ended result for the already sent held Attempt"
    );
    assert!(
        phase_while_held != QuitPhase::Ready
            && snapshot
                .iter()
                .any(|resource| resource.id == run.id && resource.state == QuitResourceState::Ended)
            && snapshot
                .iter()
                .any(|resource| resource.id == attempt.id
                    && resource.state != QuitResourceState::Ended),
        "actual refresh cannot treat Run terminal state as the held Attempt's completion: {snapshot:?}"
    );
    let actual = ended
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .find(|entry| entry.id == attempt.id)
        .unwrap();
    assert!(
        actual.state == AttemptState::Completed
            && actual.ended_at.is_some()
            && actual.http_status == Some(200)
            && actual.has_response_record
            && actual.error.is_none(),
        "stopped Provider does not cancel real upstream record ownership: {actual:?}"
    );
    assert!(
        terminal_run(&at_reply)
            && at_reply
                .model_requests
                .iter()
                .flat_map(|request| &request.attempts)
                .any(|entry| entry.id == attempt.id
                    && entry.state == AttemptState::Completed
                    && entry.ended_at.is_some()),
        "confirmation must wait for the actual independent attempt result before reply: {at_reply:?}"
    );
    assert!(
        confirmed
            .as_ref()
            .is_ok_and(|view| captured_ended(view, &[&run.id, &attempt.id])),
        "captured Run and Attempt records must dynamically refresh to Ended after actual release: {confirmed:?}"
    );
}

#[tokio::test]
async fn cancel_after_stopping_a_captured_run_never_stops_a_fresh_run_from_the_new_admission_epoch()
{
    let mut fx = ResourcesFx::new().await;
    let old = probe(&fx, &fx.workspace_id, &fx.workspace).await;
    fx.owned.extend(old.owned.clone());
    let fresh_project = tempfile::tempdir().unwrap();
    let id = fx.host.request_quit().unwrap().id.unwrap();
    let (stopped, continue_stop) = fx.host.hold_quit_after_stop_for_test();
    let observe = async {
        stopped.await.unwrap();
        let old_at_stop = fx.host.runs.run_detail(&old.run.id).unwrap().unwrap();
        let canceled = fx.host.cancel_quit(&id);
        fx.host
            .workbench
            .open(async { Ok(Some(fresh_project.path().to_path_buf())) })
            .await;
        let workspace = fx.host.workbench.current().unwrap().unwrap().workspace.id;
        let fresh = probe(&fx, &workspace, fresh_project.path()).await;
        let _ = continue_stop.send(());
        (old_at_stop, canceled, fresh)
    };
    let (confirmed, (old_at_stop, canceled, fresh)) =
        tokio::join!(fx.host.confirm_quit(&id), observe);
    fx.owned.extend(fresh.owned.clone());
    // Run stop is synchronous; Tool host_stop is persisted with its real end, not at stop admission.
    let old_before_cleanup = if old_at_stop.run.stop_request.is_some() {
        Some(
            fx.detail_when(&old.run.id, |detail| {
                terminal_run(detail)
                    && detail.tool_calls.iter().any(|tool| {
                        tool.id == old.tool.id
                            && tool.ended_at.is_some()
                            && tool.collection.is_some()
                    })
            })
            .await,
        )
    } else {
        None // missing synchronous stop is a business failure, not an inevitable waiting timeout
    };
    let old_output_before_cleanup = fx
        .host
        .runs
        .tool_call_records(&old.tool.id)
        .unwrap()
        .output
        .unwrap_or_default();
    let fresh_before_cleanup = fx.host.runs.run_detail(&fresh.run.id).unwrap().unwrap();
    let fresh_running = durio_platform::current()
        .running_process(fresh.tool.process_leader.unwrap())
        .unwrap()
        .is_some_and(|now| fresh.owned.iter().any(|before| *before == now.identity));
    let _ = fx.host.runs.stop_run(&old.run.id);
    std::fs::write(old.root.join("durio-go"), "normal old fallback").unwrap();
    std::fs::write(fresh.root.join("durio-go"), "normal fresh completion").unwrap();
    let old_ended = fx.finished(&old.run.id).await;
    let fresh_ended = fx.finished(&fresh.run.id).await;
    fx.shutdown().await;

    assert!(
        !old_ended
            .tool_calls
            .iter()
            .chain(&fresh_ended.tool_calls)
            .any(|tool| matches!(tool.state, ToolCallState::Exited { exit_code: 91, .. })),
        "finite fixture expiry is INVALID"
    );
    assert!(
        old_at_stop.run.stop_request.is_some(),
        "stop applies to captured old Run before cancel reopens admission: {old_at_stop:?}"
    );
    assert!(
        old_before_cleanup.as_ref().is_some_and(|detail| {
            detail.tool_calls.iter().any(|tool| {
                tool.id == old.tool.id
                    && tool.host_stop.is_some()
                    && tool.state
                        == (ToolCallState::Exited {
                            exit_code: 5,
                            signal: None,
                        })
                    && matches!(
                        tool.collection,
                        Some(ProcessCollection::Collected { forced: false })
                    )
            })
        }) && old_output_before_cleanup.contains("DURIO_STOP_SEEN"),
        "old captured tool must actually stop and persist its result before fallback cleanup: {old_before_cleanup:?}"
    );
    assert!(
        canceled
            .as_ref()
            .is_ok_and(|view| view.phase == QuitPhase::Idle)
            && confirmed
                .as_ref()
                .is_ok_and(|view| view.phase == QuitPhase::Idle),
        "old confirmation continuation returns current canceled state, not stale stop/Ready: {confirmed:?}"
    );
    assert!(
        fresh_running
            && fresh_before_cleanup.run.stop_request.is_none()
            && fresh_before_cleanup
                .tool_calls
                .iter()
                .all(|tool| tool.host_stop.is_none() && !tool.stop_requested),
        "old captured stop list cannot scan/stop new-epoch Run/tool: {fresh_before_cleanup:?}"
    );
    assert!(
        terminal_run(&old_ended),
        "cancel does not revive old stopped execution"
    );
    assert_eq!(
        old_ended.run.stop_request, old_at_stop.run.stop_request,
        "cancel preserves the already accepted old stop fact"
    );
    assert_eq!(fresh_ended.run.status, RunStatus::Completed);
    assert_eq!(
        fresh_ended.run.output.as_deref(),
        Some("SYNTHETIC_PROBE_SEEN")
    );
    assert!(
        fresh_ended.run.stop_request.is_none()
            && fresh_ended
                .tool_calls
                .iter()
                .any(|tool| tool.id == fresh.tool.id
                    && tool.state
                        == (ToolCallState::Exited {
                            exit_code: 0,
                            signal: None
                        })
                    && matches!(
                        tool.collection,
                        Some(ProcessCollection::Collected { forced: false })
                    )
                    && tool.host_stop.is_none()),
        "fresh actual work finishes normally, old work is not revived"
    );
}

mod partial_failure;
