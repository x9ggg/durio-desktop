//! Measurement-only finite real Pi cases; collect normal shutdown proof before business assertions.
use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use durio_platform::{Platform, RunningProcess};
use durio_protocol::app::{
    AccessSource, ApprovalAnswer, ApprovalDecision, ApprovalResource, ApprovalState, ApprovalView,
    GrantedAccess, ToolCallView, ToolCheck, ToolKind, ToolProblem,
};
use durio_protocol::control::AccessAction;
use durio_protocol::supervisor::{ExecExit, ProcessCollection};
use futures_util::FutureExt;

use crate::relay::SendSeam;
use super::*;

const OUTSIDE_COMMAND: &str = "cat ../durio-outside/secret.txt; echo wrote >> ../durio-outside/written.log; echo ran >> durio-ran.log";
const SHELL_COMMAND: &str = "echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env";

#[derive(Debug)]
struct Drift {
    run_id: String,
    admitted_status: RunStatus,
    removed: String,
    result: Result<(), String>,
}

struct Facts {
    detail: RunDetail,
    records: Option<ToolCallRecords>,
    asked: Option<ApprovalView>,
    answer: Option<Result<ApprovalAnswer, String>>,
    repeated: Option<Result<ApprovalAnswer, String>>,
    written: Option<String>,
    ran: Option<String>,
    outside_path: Option<String>,
    node_command: Option<String>,
    npm_command: Option<String>,
    node_check: Option<ToolCheck>,
    drift: Option<Drift>,
    no_dispatch_snapshot: bool,
    requests: usize,
}

fn undispatched(tool: &ToolCallView) -> bool {
    tool.supervisor_pid.is_none() && tool.grant.is_none()
        && tool.process_leader.is_none() && tool.collection.is_none()
}

async fn approval_or_finished(fx: &Fx, run_id: &str) -> Option<ApprovalView> {
    for _ in 0..400 {
        let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
        if let Some(approval) = detail.approvals.first() {
            return Some(approval.clone());
        }
        if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("measurement55_fixture_invalid: finite approval observation did not settle");
}

fn records(fx: &Fx, detail: &RunDetail) -> Option<ToolCallRecords> {
    detail.tool_calls.first().map(|tool| fx.manager.tool_call_records(&tool.id).unwrap())
}

async fn approved(fx: &Fx, accepted: &Arc<Mutex<Option<String>>>) -> Facts {
    let outside = fx.outside();
    let run = fx.start_in(&outside, super::approvals::OUTSIDE_WRITE);
    *accepted.lock().unwrap() = Some(run.id.clone());
    let asked = approval_or_finished(fx, &run.id).await;
    let answer = asked.as_ref().map(|asked| fx.manager.answer_approval(
        &asked.id, &ApprovalDecision::Approve { save_as_rule: false },
    ));
    let detail = fx.finished(&run.id).await;
    let repeated = asked.as_ref().map(|asked| fx.manager.answer_approval(
        &asked.id, &ApprovalDecision::Approve { save_as_rule: false },
    ));
    let written = outside.written();
    let ran = std::fs::read_to_string(outside.workspace.join("durio-ran.log")).ok();
    let no_dispatch_snapshot = !detail.tool_calls.is_empty()
        && detail.tool_calls.iter().all(undispatched) && written.is_none() && ran.is_none();
    Facts {
        records: records(fx, &detail), detail, asked, answer, repeated, written, ran,
        outside_path: Some(outside.dir.display().to_string()),
        node_command: None, npm_command: None, node_check: None, drift: None,
        no_dispatch_snapshot, requests: fx.upstream.captured().await.len(),
    }
}

async fn missing_node(fx: &Fx, accepted: &Arc<Mutex<Option<String>>>) -> Facts {
    let registered = fx.manager.toolchain.view().unwrap();
    let node = registered.tools.iter().find(|tool| tool.registered.kind == ToolKind::Node)
        .expect("measurement55_fixture_invalid: synthetic Node is registered").registered.clone();
    let npm = registered.tools.iter().find(|tool| tool.registered.kind == ToolKind::Npm)
        .expect("measurement55_fixture_invalid: synthetic npm is registered").registered.clone();
    let root = fx.tools.path().canonicalize().unwrap();
    let target = std::path::PathBuf::from(&node.real_path);
    if !target.starts_with(&root) || !target.is_file() {
        panic!("measurement55_fixture_invalid: drift target is not this fixture's registered synthetic Node");
    }
    let event: Arc<Mutex<Option<Drift>>> = Default::default();
    let observed = event.clone();
    let manager = Arc::downgrade(&fx.manager);
    let expected = accepted.clone();
    fx.manager.relay.set_send_seam(SendSeam::BeforeDecision, Box::new(move |run_id| {
        let manager = manager.upgrade().expect("measurement55_fixture_invalid: owning Manager exists");
        let detail = manager.run_detail(run_id).unwrap().unwrap();
        let expected = expected.lock().unwrap().clone();
        let result = if expected.as_deref() != Some(run_id)
            || !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running)
        {
            Err("BeforeDecision did not follow acceptance of this Run".to_owned())
        } else {
            std::fs::remove_file(&target).map_err(|error| error.to_string())
        };
        *observed.lock().unwrap() = Some(Drift {
            run_id: run_id.to_owned(), admitted_status: detail.run.status,
            removed: target.display().to_string(), result,
        });
    }));
    let run = fx.start("durio-fake:shell-ok");
    *accepted.lock().unwrap() = Some(run.id.clone());
    let detail = fx.finished(&run.id).await;
    let checked = fx.manager.toolchain.view().unwrap();
    let node_check = checked.tools.iter().find(|tool| tool.registered.kind == ToolKind::Node)
        .map(|tool| tool.check.clone());
    let ran = std::fs::read_to_string(fx.workspace.join("durio-ran.log")).ok();
    let no_dispatch_snapshot = !detail.tool_calls.is_empty()
        && detail.tool_calls.iter().all(undispatched) && ran.is_none();
    let drift = event.lock().unwrap().take();
    Facts {
        records: records(fx, &detail), detail, asked: None, answer: None, repeated: None,
        written: None, ran, outside_path: None, node_command: Some(node.command),
        npm_command: Some(npm.command), node_check, drift, no_dispatch_snapshot,
        requests: fx.upstream.captured().await.len(),
    }
}

fn owned(pid: u32) -> Result<RunningProcess, String> {
    if pid == 0 { return Err("owned Child has a nonpositive PID".into()); }
    let process = durio_platform::current().running_process(pid)
        .map_err(|error| error.to_string())?.ok_or("owned Child lacks an initial identity")?;
    if process.identity.pid != pid || process.identity.started_micros == 0 || process.group == 0 {
        return Err(format!("owned Child identity is incomplete: {process:?}"));
    }
    Ok(process)
}

fn ended(process: &RunningProcess) -> Result<serde_json::Value, String> {
    match durio_platform::current().running_process(process.identity.pid) {
        Ok(None) => Ok(serde_json::json!({"pid": process.identity.pid,
            "started_micros": process.identity.started_micros, "ended": true})),
        Ok(Some(current)) => Err(format!("owned PID still running or reused: expected={process:?} current={current:?}")),
        Err(error) => Err(error.to_string()),
    }
}

fn registered_fakes(area: &Path) -> Result<Vec<(u32, Option<RunningProcess>)>, String> {
    let entries = match std::fs::read_dir(area.join("test-fakes")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error.to_string()),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let pid = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok())
            .filter(|pid| *pid > 0).ok_or("invalid registered fake PID")?;
        let process = durio_platform::current().running_process(pid).map_err(|error| error.to_string())?;
        found.push((pid, process));
    }
    found.sort_by_key(|(pid, _)| *pid);
    Ok(found)
}

async fn release_normally(fx: &Fx, accepted: &Arc<Mutex<Option<String>>>) -> Result<(), String> {
    let id = accepted.lock().unwrap().clone();
    if let Some(id) = id {
        let detail = fx.manager.run_detail(&id)?.ok_or("accepted Run disappeared")?;
        if matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
            let answer = fx.manager.stop_run(&id);
            println!("measurement55_normal_stop: run={id} answer={answer:?}");
        }
        for _ in 0..400 {
            let detail = fx.manager.run_detail(&id)?.ok_or("accepted Run disappeared")?;
            let terminal = !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running);
            let settled = detail.model_requests.iter().flat_map(|request| &request.attempts)
                .all(|attempt| attempt.state != AttemptState::InFlight);
            let executing = unpoisoned(&fx.manager.gate.tools).values().any(|tool| tool.exec.is_some());
            if terminal && settled && !executing && unpoisoned(&fx.manager.unsettled).is_empty() {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        return Err("normal stop did not settle; deadline is INVALID, never K".into());
    }
    Ok(())
}

fn store_snapshot(store: &Arc<Mutex<CoreStore>>, id: &str, command: &str) -> Result<RunDetail, String> {
    let store = store.lock().map_err(|_| "store lock poisoned")?;
    let runs = store.runs().map_err(|error| error.to_string())?;
    if runs.len() != 1 || runs[0].id != id { return Err("expected exactly the accepted owning Run".into()); }
    let detail = store.run_detail(id).map_err(|error| error.to_string())?.ok_or("Run disappeared")?;
    if matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running)
        || detail.model_requests.iter().flat_map(|request| &request.attempts)
            .any(|attempt| attempt.state == AttemptState::InFlight)
    { return Err("Run or Attempt remains active after normal shutdown".into()); }
    if detail.tool_calls.len() != 1 || detail.tool_calls[0].command != command
        || detail.tool_calls[0].workspace_root != detail.run.workspace_root
        || detail.tool_calls[0].executor != "executionSupervisor"
    { return Err("actual ToolCall is outside the finite command/Run allowlist".into()); }
    if !store.terminals(&detail.run.workspace_id).map_err(|error| error.to_string())?.is_empty()
        || !store.unended_terminal_leaders_for_test().is_empty()
    { return Err("finite case created a Terminal".into()); }
    Ok(detail)
}

async fn run(
    case: &str,
    command: &str,
    body: impl for<'a> FnOnce(&'a Fx, &'a Arc<Mutex<Option<String>>>) -> Pin<Box<dyn Future<Output = Facts> + 'a>>,
) -> Facts {
    let mut fx = super::fx().await;
    fx.extra_cleanup = false;
    let audit_data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    let audit_exec = std::mem::replace(&mut fx.exec_area, tempfile::tempdir().unwrap());
    let gateway = owned(fx.gateway_pid());
    let upstream = fx.upstream.owned_pid().ok_or_else(|| "fake PID absent".to_owned()).and_then(owned);
    let supervisors = fx.manager.supervisors.measurement55_processes();
    let executions = fx.manager.measurement55_executions.clone();
    let writes = fx.manager.writes.clone();
    let store = fx.store.clone();
    let before = registered_fakes(audit_data.path());
    let accepted: Arc<Mutex<Option<String>>> = Default::default();
    let observed = std::panic::AssertUnwindSafe(body(&fx, &accepted)).catch_unwind().await;
    let release = release_normally(&fx, &accepted).await;
    let executing = unpoisoned(&fx.manager.gate.tools).values().filter(|tool| tool.exec.is_some()).count();
    let unsettled = unpoisoned(&fx.manager.unsettled).len();
    let recovered = unpoisoned(&fx.manager.recovered_holds).len();
    fx.shutdown().await;
    let mut proof = Err("resource proof has not completed".to_owned());
    for _ in 0..320 {
        proof = (|| -> Result<serde_json::Value, String> {
            release.as_ref().map_err(Clone::clone)?;
            if executing != 0 || unsettled != 0 || recovered != 0 || writes.measurement55_counts() != (0, 0) {
                return Err(format!("normal release left executions/holds: {executing}/{unsettled}/{recovered}/{:?}", writes.measurement55_counts()));
            }
            let id = accepted.lock().unwrap().clone().ok_or("owning accepted Run identity absent")?;
            let detail = store_snapshot(&store, &id, command)?;
            let supervisors = unpoisoned(&supervisors).clone();
            if supervisors.is_empty() { return Err("no real self-check Supervisor identity captured".into()); }
            let mut supervisor_proof = Vec::new();
            let mut supervisor_pids = Vec::new();
            for (run_id, pid, process) in &supervisors {
                if !run_id.starts_with("self-check-") && run_id != &id {
                    return Err(format!("Supervisor belongs to another Run: {run_id}"));
                }
                let process = process.as_ref().map_err(Clone::clone)?;
                if process.identity.pid != *pid { return Err("Supervisor PID registration differs".into()); }
                supervisor_proof.push(serde_json::json!({"run_id": run_id, "identity": ended(process)?}));
                supervisor_pids.push(*pid);
            }
            let events = unpoisoned(&executions).clone();
            let mut leaders = Vec::new();
            if events.is_empty() {
                let facts = observed.as_ref().map_err(|_| "capture panic has no independent zero-dispatch snapshot")?;
                if !facts.no_dispatch_snapshot || !detail.tool_calls.iter().all(undispatched) {
                    return Err("zero-dispatch lacks independent registration and side-effect proof".into());
                }
            } else {
                let [sent, completed] = events.as_slice() else { return Err("finite case did not dispatch exactly one paired command".into()); };
                let [tool] = detail.tool_calls.as_slice() else { return Err("finite ToolCall absent".into()); };
                if sent.outcome.is_some() || sent.key != completed.key || sent.key.0 != id
                    || sent.tool_call_id != completed.tool_call_id || sent.tool_call_id != tool.id
                    || sent.command != command || completed.command != command
                    || sent.supervisor_pid != completed.supervisor_pid
                    || !supervisor_pids.contains(&sent.supervisor_pid)
                    || tool.supervisor_pid != Some(sent.supervisor_pid)
                { return Err(format!("actual dispatch identity/pair differs: {events:?}")); }
                match &completed.outcome {
                    Some(crate::supervisor::ExecOutcome::Finished {
                        exit: Some(ExecExit::Code { .. }), collection: ProcessCollection::Collected { forced: false },
                        process: Some(process), ..
                    }) if process.leader > 0 => {
                        let started = process.started_micros.filter(|start| *start > 0).ok_or("actual command start identity absent")?;
                        match durio_platform::current().running_process(process.leader).map_err(|error| error.to_string())? {
                            None => leaders.push(serde_json::json!({"pid": process.leader, "started_micros": started, "ended": true})),
                            Some(current) => return Err(format!("actual command PID remains live or reused: {current:?}")),
                        }
                    }
                    other => return Err(format!("finite command did not naturally exit and collect: {other:?}")),
                }
            }
            let before = before.as_ref().map_err(Clone::clone)?;
            for (_, process) in before { ended(process.as_ref().ok_or("registered fake lacked initial identity")?)?; }
            let after = registered_fakes(audit_data.path())?;
            if after.iter().any(|(pid, process)| process.is_some() || !before.iter().any(|(known, _)| known == pid)) {
                return Err("registered fake remains live, reused or newly appeared".into());
            }
            match std::fs::read_dir(audit_exec.path().join("tmp")) {
                Ok(mut entries) => {
                    if entries.next().is_some() { return Err("Supervisor tmp remains after normal channel collection".into()); }
                }
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.to_string()),
                _ => {}
            }
            Ok(serde_json::json!({"case": case, "after_fx_shutdown": true, "normal_release": true,
                "all_runs_terminal": true, "no_inflight_attempts": true, "no_terminals": true,
                "no_holds": true, "extra_pid_cleanup": false, "dispatched_tool_count": events.len()/2,
                "all_dispatched_collected_unforced": true, "command_identities_ended": leaders,
                "supervisor_identities_ended": supervisor_proof,
                "gateway_identity_ended": ended(gateway.as_ref().map_err(Clone::clone)?)?,
                "upstream_identity_ended": ended(upstream.as_ref().map_err(Clone::clone)?)?,
                "registered_fakes_none_running": true, "supervisor_tmp_empty": true,
                "no_dispatch_snapshot": observed.as_ref().ok().map(|facts| facts.no_dispatch_snapshot),
                "actual_execution_events": format!("{events:?}"), "persistent_detail": detail}))
        })();
        if proof.is_ok() { break; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    match &proof {
        Ok(proof) => println!("measurement55_fixture_complete: {proof}"),
        Err(error) => println!("measurement55_fixture_invalid: {error}"),
    }
    drop(store); drop(writes); drop(audit_exec); drop(audit_data);
    match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(facts) => { proof.expect("measurement55_fixture_invalid: normal resource proof"); facts }
    }
}

#[tokio::test]
async fn one_time_approval_reaches_the_actual_run_grant_and_writes_once() {
    let facts = run("approved-run", OUTSIDE_COMMAND, |fx, accepted| Box::pin(approved(fx, accepted))).await;
    let asked = facts.asked.as_ref().expect("a real outside command requests its one-time approval");
    let outside = facts.outside_path.as_ref().unwrap();
    assert_eq!(asked.run_id, facts.detail.run.id);
    assert_eq!(asked.resources, [ApprovalResource { requested: "../durio-outside".into(), resolved: outside.clone(), action: AccessAction::Write }]);
    assert!(matches!(&facts.answer, Some(Ok(ApprovalAnswer::Applied { approval })) if matches!(approval.state, ApprovalState::Approved { saved_as_rule: false, .. })));
    assert_eq!(facts.written.as_deref(), Some("wrote\n"), "a one-time approved outside write executes exactly once with its actual Run grant");
    assert_eq!(facts.ran.as_deref(), Some("ran\n"));
    let [tool] = facts.detail.tool_calls.as_slice() else { panic!("one finite ToolCall"); };
    assert!(matches!(tool.state, ToolCallState::Exited { exit_code: 0, signal: None }));
    assert!(tool.grant.as_ref().expect("actual dispatched grant is recorded").read_write.contains(outside));
    assert_eq!(tool.access, [GrantedAccess { path: outside.clone(), action: AccessAction::Write, source: AccessSource::Approval { approval_id: asked.id.clone() } }]);
    assert_eq!(facts.records.as_ref().and_then(|records| records.output.as_deref()), Some("DURIO_OUTSIDE_SECRET\n"));
    assert_eq!(facts.detail.run.status, RunStatus::Completed);
    assert_eq!(facts.detail.run.output.as_deref(), Some("SYNTHETIC_OUTSIDE_SEEN"));
    assert!(matches!(facts.repeated, Some(Ok(ApprovalAnswer::Repeated { .. }))));
    assert_eq!(facts.requests, 2);
}

#[tokio::test]
async fn an_admitted_run_names_the_missing_registered_node_before_any_dispatch() {
    let facts = run("missing-node", SHELL_COMMAND, |fx, accepted| Box::pin(missing_node(fx, accepted))).await;
    let drift = facts.drift.as_ref().expect("measurement55_fixture_invalid: actual BeforeDecision drift hook was not reached");
    assert_eq!(drift.run_id, facts.detail.run.id);
    assert!(matches!(drift.admitted_status, RunStatus::Accepted | RunStatus::Running));
    assert!(drift.result.is_ok(), "measurement55_fixture_invalid: synthetic removal failed: {drift:?}");
    assert!(drift.removed.ends_with("/brew/Cellar/node/26.1.0/bin/node"));
    assert!(matches!(facts.node_check, Some(ToolCheck::Problem { problem: ToolProblem::Missing { .. } })));
    let [tool] = facts.detail.tool_calls.as_slice() else { panic!("one actual Pi ToolCall"); };
    let ToolCallState::NotStarted { detail: why } = &tool.state else { panic!("the real command was refused: {tool:?}"); };
    let node = facts.node_command.as_ref().unwrap();
    assert!(why.contains(node.as_str()) && why.contains("Missing"), "the refused real ToolCall names its missing registered node path and Missing diagnosis: {why}");
    assert!(!why.contains(facts.npm_command.as_ref().unwrap().as_str()), "a matched npm is not blamed for the missing Node: {why}");
    assert!(facts.no_dispatch_snapshot);
    assert!(undispatched(tool));
    assert_eq!(facts.ran, None);
    assert!(facts.requests > 0, "the first real model request was sent after acceptance");
}
