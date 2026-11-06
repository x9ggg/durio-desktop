//! Remaining #61 candidates. These are finite real-entry scenarios, not executed evidence.
//! The three wire robustness cases deliberately exceed Pi 1.4's serial Operations behavior.

use durio_protocol::app::{BufferGateEvent, GateChoice, RunPause, ToolCallView};

use super::*;
use super::measurement_file_resources::{run, run_configured};
use crate::run_manager::MeasurementReceive;

const REPEAT: &str = "61 repeated first wire request does not create another step or stop the Run";
const OVERLAP: &str = "61 overlapping next wire step is not accepted while the original read is in flight";
const NONREAD: &str = "61 an edit without a successful read cannot write using another operation output";
const PAUSE: &str = "61 a recorded real FIFO read stays at its pause boundary before resume";
const ISOLATION: &str = "61 only the ending Run closes its real waiting file call";
const NOTIFY: &str = "61 a halted edit result announces the originating Run identity";

async fn received(fx: &Fx, run_id: &str, step: u32, occurrence: usize) -> MeasurementReceive {
    for _ in 0..400 {
        let item = unpoisoned(&fx.manager.measurement_receives).iter()
            .filter(|seen| seen.key.0 == run_id && seen.step == Some(step)).nth(occurrence).cloned();
        if let Some(item) = item { return item; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: precise wire consumption did not arrive");
}

async fn command_ended(fx: &Fx, run_id: &str) {
    for _ in 0..400 {
        if unpoisoned(&fx.manager.measurement_file_executions).iter()
            .any(|event| event.key.0 == run_id && event.outcome.is_some()) { return; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: real command did not end after natural FIFO release");
}

async fn finished(fx: &Fx, run_id: &str) -> RunDetail {
    for _ in 0..600 {
        let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
        if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running)
            && Fx::attempts(&detail).iter().all(|attempt| attempt.state != AttemptState::InFlight) { return detail; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: normal Run ending did not settle");
}

fn only_tool(detail: &RunDetail) -> &ToolCallView {
    let [tool] = &detail.tool_calls[..] else {
        panic!("measurement_61_fixture_invalid: expected one real ToolCall: {:?}", detail.tool_calls);
    };
    tool
}

async fn asked(fx: &Fx, run_id: &str) -> durio_protocol::app::BufferGateRequest {
    for _ in 0..400 {
        let request = unpoisoned(&fx.events).iter().find_map(|event| match event {
            UiEvent::BufferGate(BufferGateEvent::Asked { request }) if request.run_id.as_deref() == Some(run_id) => Some(request.clone()),
            _ => None,
        });
        if let Some(request) = request { return request; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: no actual originating buffer gate arrived");
}

fn snapshot(fx: &Fx, case: &str, run_ids: &[&str], facts: serde_json::Value) {
    let details: Vec<_> = run_ids.iter().map(|id| fx.manager.run_detail(id).unwrap().unwrap()).collect();
    let frames: Vec<_> = unpoisoned(&fx.frames).iter().filter(|frame| matches!(frame,
        GatewayFrame::RunEvent { run_id, .. } if run_ids.contains(&run_id.as_str()))).cloned().collect();
    let journals: Vec<_> = run_ids.iter().map(|id| fx.measurement_controls.journal(id)).collect();
    println!("measurement_61_business_snapshot: {}", serde_json::json!({
        "case": case, "run": details[0].run, "runs": details.iter().map(|detail| &detail.run).collect::<Vec<_>>(),
        "details": details, "file_request_frames": frames, "wire_actor_journals": journals, "facts": facts,
    }));
}

#[tokio::test]
async fn a_duplicate_first_request_over_the_real_control_socket_does_not_restart_the_call() {
    let (seen, detail, before, after) = run_configured("wire-repeat-first", 1, true, |fx| Box::pin(async move {
        let target = fx.leave_draft("durio-marker.txt", "MY_UNSAVED_TEXT\n");
        let accepted = fx.start("durio-fake:gated-write durio-measurement-mode=repeat-first");
        let asked = asked(fx, &accepted.id).await;
        let before = std::fs::read_to_string(&target);
        fx.measurement_controls.signal(&format!("inject-{}", accepted.id)).unwrap();
        let seen = received(fx, &accepted.id, 0, 1).await;
        fx.measurement_controls.until_journal(&accepted.id, |journal| journal["injected"] == true).await;
        // Baseline releases the actual unsaved-buffer gate and completes one real write. A mutant's
        // synchronous duplicate-record failure may have already withdrawn it; keep that refusal.
        let answer = fx.buffers.answer(&asked.id, GateChoice::WriteFirst);
        let detail = finished(fx, &accepted.id).await;
        let after = std::fs::read_to_string(&target);
        snapshot(fx, "wire-repeat-first", &[&accepted.id], serde_json::json!({
            "wire_scope": "explicit synthetic replay on actual control socket; not Pi-natural", "seen": format!("{seen:?}"),
            "actual_gate": asked, "normal_gate_answer": format!("{answer:?}"), "disk_before": format!("{before:?}"), "disk_after": format!("{after:?}"),
        }));
        (seen, detail, before, after)
    })).await;
    assert_eq!(seen.accepted, Some(false), "{REPEAT}");
    assert_eq!(detail.tool_calls.len(), 1, "{REPEAT}");
    assert_eq!(detail.run.trace_gap, None, "{REPEAT}");
    assert_eq!(before.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{REPEAT}");
    assert_eq!(after.unwrap(), "WRITTEN_BY_DURIO\n", "{REPEAT}");
}

#[tokio::test]
async fn an_overlapping_next_step_over_the_real_control_socket_is_not_taken_mid_read() {
    let (seen, detail) = run_configured("wire-overlap", 1, true, |fx| Box::pin(async move {
        let marker = fx.workspace.join("durio-marker.txt");
        std::fs::remove_file(&marker).unwrap();
        fx.measurement_controls.fifo("overlap", &marker, "DURIO_WORKSPACE_MARKER\n");
        let accepted = fx.start("durio-fake:edit-unmatched durio-measurement-mode=overlap");
        fx.measurement_controls.reader("overlap").await;
        let pause = super::pause::pausing(fx.pause(&accepted.id));
        fx.measurement_controls.signal(&format!("inject-{}", accepted.id)).unwrap();
        let seen = received(fx, &accepted.id, 1, 0).await;
        // A real pause, requested before injection, keeps either accepted request from replying to
        // Pi early. Release the sole real read naturally before resuming or normal stopping.
        fx.measurement_controls.release_fifo("overlap").unwrap();
        command_ended(fx, &accepted.id).await;
        let resume = fx.resume(&accepted.id, &pause);
        let detail = finished(fx, &accepted.id).await;
        snapshot(fx, "wire-overlap", &[&accepted.id], serde_json::json!({
            "wire_scope": "explicit synthetic step1 before Pi's step0 reply; not Pi-natural", "seen": format!("{seen:?}"), "normal_resume": resume,
        }));
        (seen, detail)
    })).await;
    assert_eq!(seen.accepted, Some(false), "{OVERLAP}");
    assert!(matches!(only_tool(&detail).state, ToolCallState::NotStarted { .. }), "{OVERLAP}: {:?}", detail.tool_calls);
    assert!(detail.run.trace_gap.is_none(), "{OVERLAP}");
}

#[tokio::test]
async fn an_edit_cannot_use_a_successful_nonread_control_step_as_its_read_identity() {
    let (before, after, detail, dispatched) = run_configured("wire-nonread-edit", 1, true, |fx| Box::pin(async move {
        let listing = fx.workspace.join("measurement-list");
        std::fs::create_dir(&listing).unwrap();
        std::fs::write(listing.join("DURIO_WORKSPACE_MARKER"), []).unwrap();
        let marker = fx.workspace.join("durio-marker.txt");
        let before = std::fs::read_to_string(&marker);
        let accepted = fx.start(&format!("durio-fake:edit-conflict durio-measurement-mode=nonread-edit durio-measurement-list={}", listing.display()));
        let detail = finished(fx, &accepted.id).await;
        let after = std::fs::read_to_string(&marker);
        let dispatched: Vec<_> = unpoisoned(&fx.manager.measurement_file_executions).iter()
            .filter(|event| event.key.0 == accepted.id && event.outcome.is_none()).map(|event| event.step).collect();
        snapshot(fx, "wire-nonread-edit", &[&accepted.id], serde_json::json!({
            "wire_scope": "synthetic successful non-Read nonlast step on actual control socket; not Pi-natural",
            "disk_before": format!("{before:?}"), "disk_after": format!("{after:?}"), "actual_dispatch_steps": dispatched,
            "records": format!("{:?}", fx.manager.tool_call_records(&only_tool(&detail).id)),
        }));
        (before, after, detail, dispatched)
    })).await;
    assert_eq!(before.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{NONREAD}");
    assert_eq!(after.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{NONREAD}");
    assert!(matches!(only_tool(&detail).state, ToolCallState::NotStarted { .. }), "{NONREAD}: {:?}", detail.tool_calls);
    assert_eq!(dispatched, [Some((0, false))], "{NONREAD}");
}

#[tokio::test]
async fn a_real_fifo_read_result_waits_at_the_requested_pause_before_any_next_model_request() {
    let (pause, requests, ended) = run("F3-pause-result", |fx| Box::pin(async move {
        let fifo = fx.workspace.join("durio-fifo");
        fx.measurement_controls.fifo("last-read", &fifo, "DURIO_FIFO_CONTENT\n");
        let accepted = fx.start("durio-fake:fifo-read");
        fx.measurement_controls.reader("last-read").await;
        let pause_id = super::pause::pausing(fx.pause(&accepted.id));
        fx.measurement_controls.release_fifo("last-read").unwrap();
        command_ended(fx, &accepted.id).await;
        let mut boundary = None;
        for _ in 0..400 {
            let pause = fx.pause_now(&accepted.id);
            let requests = fx.upstream.captured().await.len();
            let detail = fx.manager.run_detail(&accepted.id).unwrap().unwrap();
            if matches!(pause, Some(RunPause::Paused { .. })) || requests > 1
                || !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
                boundary = Some((pause, requests, detail));
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let (pause, requests, ended) = boundary.expect("measurement_61_fixture_invalid: neither actual Paused nor actual next request arrived");
        snapshot(fx, "F3-pause-result", &[&accepted.id], serde_json::json!({"pause_at_boundary": pause, "requests_before_resume": requests}));
        let _ = fx.resume(&accepted.id, &pause_id);
        finished(fx, &accepted.id).await;
        (pause, requests, ended)
    })).await;
    assert!(matches!(pause, Some(RunPause::Paused { .. })), "{PAUSE}");
    assert_eq!(requests, 1, "{PAUSE}");
    assert!(matches!(only_tool(&ended).state, ToolCallState::Exited { exit_code: 0, .. }), "{PAUSE}");
}

#[tokio::test]
async fn ending_one_real_edit_run_while_both_wait_for_their_next_step_preserves_the_other() {
    let (ended, other) = run_configured("F4-two-edit-runs", 2, true, |fx| Box::pin(async move {
        let first = fx.start("durio-fake:edit-unmatched durio-measurement-mode=hold-next");
        let second = fx.start("durio-fake:edit-unmatched durio-measurement-mode=hold-next");
        for id in [&first.id, &second.id] {
            fx.measurement_controls.until_journal(id, |journal| journal["held"].as_array().is_some_and(|frames| frames.iter()
                .any(|frame| frame["event"]["type"] == "fileOpRequested" && frame["event"]["step"] == 1))).await;
        }
        // Each held raw step1 proves Pi received its own real step0 output. No seq/frame is changed.
        fx.manager.stop_run(&first.id).unwrap();
        let ended = finished(fx, &first.id).await;
        let other = fx.manager.run_detail(&second.id).unwrap().unwrap();
        snapshot(fx, "F4-two-edit-runs", &[&first.id, &second.id], serde_json::json!({
            "first_after_product_stop": ended, "second_still_live": other,
            "real_first_read_records": format!("{:?}", fx.manager.tool_call_records(&only_tool(&ended).id)),
            "real_second_read_records": format!("{:?}", fx.manager.tool_call_records(&only_tool(&other).id)),
        }));
        fx.measurement_controls.signal("release-all").unwrap();
        for id in [&first.id, &second.id] {
            fx.measurement_controls.until_journal(id, |journal| journal["released"] == true && journal["held"].as_array().is_some_and(Vec::is_empty)).await;
        }
        finished(fx, &second.id).await;
        (ended, other)
    })).await;
    assert!(matches!(ended.run.status, RunStatus::Aborted { .. }), "{ISOLATION}");
    assert!(matches!(only_tool(&ended).state, ToolCallState::NotStarted { .. }), "{ISOLATION}: {:?}", ended.tool_calls);
    assert!(matches!(other.run.status, RunStatus::Running), "{ISOLATION}");
    assert!(matches!(only_tool(&other).state, ToolCallState::Running), "{ISOLATION}: {:?}", other.tool_calls);
}

#[tokio::test]
async fn a_real_paused_nonlast_edit_read_ending_after_stop_notifies_its_originating_run() {
    let (run_id, notices, detail) = run("F5-halted-edit-result", |fx| Box::pin(async move {
        let marker = fx.workspace.join("durio-marker.txt");
        std::fs::remove_file(&marker).unwrap();
        fx.measurement_controls.fifo("nonlast-read", &marker, "DURIO_WORKSPACE_MARKER\n");
        let accepted = fx.start("durio-fake:edit-unmatched");
        fx.measurement_controls.reader("nonlast-read").await;
        let _pause = super::pause::pausing(fx.pause(&accepted.id));
        fx.measurement_controls.release_fifo("nonlast-read").unwrap();
        command_ended(fx, &accepted.id).await;
        fx.until_paused(&accepted.id).await;
        let cursor = unpoisoned(&fx.events).len();
        fx.manager.stop_run(&accepted.id).unwrap();
        let mut observed = false;
        for _ in 0..400 {
            if unpoisoned(&fx.manager.measurement_result_ends).iter().any(|key| key.0 == accepted.id) { observed = true; break; }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if !observed { panic!("measurement_61_fixture_invalid: real stopped nonlast result never completed its ending callback"); }
        let detail = finished(fx, &accepted.id).await;
        let notices: Vec<_> = unpoisoned(&fx.events)[cursor..].iter().filter_map(|event| match event {
            UiEvent::RunChanged(changed) => Some(changed.run_id.clone()), _ => None,
        }).collect();
        snapshot(fx, "F5-halted-edit-result", &[&accepted.id], serde_json::json!({
            "run_changed_after_stop": notices, "real_nonlast_ending_callback_seen": observed,
            "records": format!("{:?}", fx.manager.tool_call_records(&only_tool(&detail).id)),
        }));
        (accepted.id, notices, detail)
    })).await;
    assert!(!notices.is_empty() && notices.iter().all(|id| id == &run_id), "{NOTIFY}: {notices:?}");
    assert!(matches!(only_tool(&detail).state, ToolCallState::NotStarted { .. }), "{NOTIFY}");
}

/// rm56/rm57 only: actual compilation is expected to reject the non-exhaustive match.
/// A compiler failure is INVALID, never a killed mutant. This baseline is merely a total entry.
#[tokio::test]
async fn the_first_real_file_request_has_a_total_control_dispatch_decision() {
    let detail = run("wire-total-decision", |fx| Box::pin(async move {
        let accepted = fx.start("durio-fake:read-path durio-path=durio-marker.txt");
        let detail = finished(fx, &accepted.id).await;
        snapshot(fx, "wire-total-decision", &[&accepted.id], serde_json::json!({"compiler_controls_only": true}));
        detail
    })).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "61 first file control decision is total");
}
