//! Measurement-only candidates. Every stimulus is a real Manager -> Gateway -> Pi request.
//! The receive barrier observes consumption, never inserts proposals or returns Provider results.

use durio_protocol::app::{BufferGateEvent, GateChoice};

use super::*;
use super::measurement_file_resources::run;
use crate::run_manager::MeasurementReceive;

const GATE_RUN: &str = "61 F2 buffer gate belongs to its originating Run before overwrite";
const GATE_FAILURE: &str = "61 F2 gate recording failure stops the originating Run without dispatch";
const FIRST: &str = "61 wire first real file step is accepted as new work";
const SECOND: &str = "61 wire real second edit step is accepted after its first result";
const OUTPUT: &str = "61 wire Pi receives the recorded output of its actual read";
const GATE_TERMINAL: &str = "61 regression unrecordable buffer gate terminates its undispatched ToolCall";

struct GateFailure {
    detail: durio_protocol::app::RunDetail,
    disk: std::io::Result<String>,
    executions: usize,
    requests: usize,
}

async fn unrecordable_gate(fx: &Fx, case: &str) -> GateFailure {
    let target = fx.leave_draft("durio-marker.txt", "MY_UNSAVED_TEXT\n");
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_gate BEFORE INSERT ON buffer_decision
         BEGIN SELECT RAISE(ABORT, 'injected gate failure'); END",
    );
    let accepted = fx.start("durio-fake:gated-write");
    let detail = fx.finished(&accepted.id).await;
    let disk = std::fs::read_to_string(&target);
    let executions = unpoisoned(&fx.manager.measurement_file_executions).len();
    let requests = fx.upstream.captured().await.len();
    snapshot(fx, case, &accepted.id, serde_json::json!({
        "disk": format!("{disk:?}"), "execution_event_count": executions, "upstream_requests": requests,
        "actual_tool_records": format!("{:?}", detail.tool_calls.iter().map(|tool| fx.manager.tool_call_records(&tool.id)).collect::<Vec<_>>()),
    }));
    GateFailure { detail, disk, executions, requests }
}

async fn consumed(fx: &Fx, run_id: &str, step: u32) -> MeasurementReceive {
    for _ in 0..400 {
        let found = unpoisoned(&fx.manager.measurement_receives).iter()
            .find(|seen| seen.key.0 == run_id && seen.step == Some(step)).cloned();
        if let Some(found) = found {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: actual receive_tool consumption barrier was not reached");
}

async fn asked_or_ended(fx: &Fx, run_id: &str) -> Option<durio_protocol::app::BufferGateRequest> {
    for _ in 0..400 {
        let asked = unpoisoned(&fx.events).iter().find_map(|event| match event {
            UiEvent::BufferGate(BufferGateEvent::Asked { request }) => Some(request.clone()),
            _ => None,
        });
        if asked.is_some() {
            return asked;
        }
        let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
        if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement_61_fixture_invalid: neither an actual buffer gate nor a terminal Run arrived");
}

fn snapshot(fx: &Fx, case: &str, run_id: &str, facts: serde_json::Value) {
    let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
    let frames: Vec<_> = unpoisoned(&fx.frames).iter().filter(|frame| matches!(
        frame, GatewayFrame::RunEvent { run_id: id, .. } if id == run_id
    )).cloned().collect();
    println!("measurement_61_business_snapshot: {}", serde_json::json!({
        "case": case, "run": detail.run, "tool_calls": detail.tool_calls,
        "file_request_frames": frames, "facts": facts,
    }));
}

#[tokio::test]
async fn a_real_pi_dirty_buffer_gate_keeps_its_originating_run_identity() {
    let (run_id, asked, target, before, busy, detail, after) = run("F2-choice", |fx| Box::pin(async move {
        let target = fx.leave_draft("durio-marker.txt", "MY_UNSAVED_TEXT\n");
        let accepted = fx.start("durio-fake:gated-write");
        let asked = asked_or_ended(fx, &accepted.id).await;
        let before = std::fs::read_to_string(&target);
        let busy = fx.manager.busy_files(&fx.workspace_id);
        if let Some(request) = &asked {
            // Use the actual id even when the mutated request associates it with the wrong Run.
            fx.buffers.answer(&request.id, GateChoice::WriteFirst)
                .expect("measurement_61_fixture_invalid: actual gate must release through Buffers::answer");
        }
        let detail = fx.finished(&accepted.id).await;
        let after = std::fs::read_to_string(&target);
        snapshot(fx, "F2-choice", &accepted.id, serde_json::json!({
            "asked": asked, "disk_before_choice": format!("{before:?}"), "busy": busy,
            "disk_after": format!("{after:?}"),
        }));
        (accepted.id, asked, target, before, busy, detail, after)
    })).await;

    assert_eq!(asked.as_ref().and_then(|request| request.run_id.as_deref()), Some(run_id.as_str()), "{GATE_RUN}");
    assert_eq!(asked.unwrap().files[0].target, target, "{GATE_RUN}");
    assert_eq!(before.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{GATE_RUN}");
    assert_eq!(busy, ["durio-marker.txt"], "{GATE_RUN}");
    assert_eq!(after.unwrap(), "WRITTEN_BY_DURIO\n", "{GATE_RUN}");
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_GATED_WRITE_DONE"), "{GATE_RUN}");
}

#[tokio::test]
async fn a_real_pi_write_with_an_unrecordable_buffer_gate_stops_only_its_run_without_dispatch() {
    let GateFailure { detail, disk, executions, requests } = run("F2-record-failure", |fx| {
        Box::pin(unrecordable_gate(fx, "F2-record-failure"))
    }).await;

    assert!(detail.run.trace_gap.as_deref().unwrap_or_default().contains("injected gate failure"), "{GATE_FAILURE}: {:?}", detail.run);
    assert!(matches!(detail.tool_calls.first().map(|tool| &tool.state), Some(ToolCallState::NotStarted { .. })), "{GATE_FAILURE}: {:?}", detail.tool_calls);
    assert_eq!(executions, 0, "{GATE_FAILURE}");
    assert_eq!(disk.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{GATE_FAILURE}");
    assert_eq!(detail.change_batches.len(), 0, "{GATE_FAILURE}");
    assert_eq!(detail.tool_calls.len(), 1, "{GATE_FAILURE}");
    assert_eq!(detail.tool_calls[0].supervisor_pid, None, "{GATE_FAILURE}");
    assert_eq!(requests, 1, "{GATE_FAILURE}");
    // A raw Running record remains visible in the snapshot; it violates this business requirement.
}

/// Run before either F2 mutation baseline. A real failure is RED, not resource INVALID or an accepted
/// Running contract: only buffer_decision INSERT is failed, so the undispatched ToolCall can end.
#[tokio::test]
async fn an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call() {
    let observed = run("F2-record-failure-terminal", |fx| {
        Box::pin(unrecordable_gate(fx, "F2-record-failure-terminal"))
    }).await;

    assert!(matches!(observed.detail.tool_calls.first().map(|tool| &tool.state), Some(ToolCallState::NotStarted { .. })), "{GATE_TERMINAL}: {:?}", observed.detail.tool_calls);
    assert!(observed.detail.run.trace_gap.as_deref().unwrap_or_default().contains("injected gate failure"), "{GATE_TERMINAL}");
    assert_eq!(observed.executions, 0, "{GATE_TERMINAL}");
    assert_eq!(observed.disk.unwrap(), "DURIO_WORKSPACE_MARKER\n", "{GATE_TERMINAL}");
    assert_eq!(observed.detail.tool_calls.len(), 1, "{GATE_TERMINAL}");
    assert_eq!(observed.detail.tool_calls[0].supervisor_pid, None, "{GATE_TERMINAL}");
}

#[tokio::test]
async fn the_first_real_pi_file_step_is_consumed_as_new_work_before_stopping() {
    let (seen, registered) = run("wire-first", |fx| Box::pin(async move {
        let marker = fx.workspace.join("durio-marker.txt");
        let accepted = fx.start(&format!("durio-fake:read-path durio-path={}", marker.display()));
        let seen = consumed(fx, &accepted.id, 0).await;
        // A genuine accepted read ends naturally. Rejection is a concrete consumed decision, not an elapsed wait.
        if seen.accepted == Some(true) {
            fx.finished(&accepted.id).await;
        }
        let detail = fx.manager.run_detail(&accepted.id).unwrap().unwrap();
        let registered = detail.tool_calls.iter().any(|tool| tool.provider_call_id == seen.key.1);
        snapshot(fx, "wire-first", &accepted.id, serde_json::json!({"consumed": format!("{seen:?}"), "tool_registered": registered}));
        (seen, registered)
    })).await;

    assert_eq!(seen.accepted, Some(true), "{FIRST}");
    assert!(registered, "{FIRST}");
}

#[tokio::test]
async fn the_real_pi_second_edit_step_is_consumed_before_stopping() {
    let seen = run("wire-second", |fx| Box::pin(async move {
        let accepted = fx.start("durio-fake:edit-unmatched");
        let seen = consumed(fx, &accepted.id, 1).await;
        snapshot(fx, "wire-second", &accepted.id, serde_json::json!({
            "consumed": format!("{seen:?}"),
            "step0_records": format!("{:?}", fx.manager.run_detail(&accepted.id).unwrap().unwrap().tool_calls.iter().map(|tool| fx.manager.tool_call_records(&tool.id)).collect::<Vec<_>>()),
        }));
        // Both baseline and mutant now go through normal stop/shutdown. An ignored second step never
        // has to produce a fake reply or complete a wait; the actual consumer decision above is frozen.
        seen
    })).await;

    assert_eq!(seen.accepted, Some(true), "{SECOND}");
}

#[tokio::test]
async fn a_real_pi_read_fetches_its_recorded_output_over_the_gateway_socket() {
    let (detail, requests) = run("wire-output", |fx| Box::pin(async move {
        let marker = fx.workspace.join("durio-marker.txt");
        let accepted = fx.start(&format!("durio-fake:read-path durio-path={}", marker.display()));
        let detail = fx.finished(&accepted.id).await;
        let requests = fx.upstream.captured().await.len();
        snapshot(fx, "wire-output", &accepted.id, serde_json::json!({"upstream_requests": requests,
            "actual_tool_records": format!("{:?}", detail.tool_calls.iter().map(|tool| fx.manager.tool_call_records(&tool.id)).collect::<Vec<_>>())}));
        (detail, requests)
    })).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{OUTPUT}");
    assert!(detail.run.output.as_deref().unwrap_or_default().contains("DURIO_WORKSPACE_MARKER"), "{OUTPUT}: {:?}", detail.run);
    assert_eq!(requests, 2, "{OUTPUT}");
}
