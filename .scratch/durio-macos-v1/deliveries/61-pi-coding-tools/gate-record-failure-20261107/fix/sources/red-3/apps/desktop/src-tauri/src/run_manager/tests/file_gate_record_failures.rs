//! 票 61：真实 Pi write 的门控记录失败；正常收束与资源 proof 先于业务断言。

use futures_util::FutureExt;

use super::*;
use crate::run_manager::tests::approval_record_failures::{
    OwnedProcess, owned_not_live, owned_processes, registered_fakes,
};

const ORIGINAL: &str = "injected gate failure";
const RESULT_FAILURE: &str = "SYNTHETIC_UNSTARTED_FILE_RESULT_RECORD_FAILURE";

struct Observed {
    detail: RunDetail,
    disk: String,
    requests: usize,
    dispatches: usize,
}

struct Facts {
    visible: RunDetail,
    persisted: RunDetail,
    disk: String,
    requests: usize,
}

fn inject(fx: &Fx, end_and_gap_fail: bool) {
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_gate BEFORE INSERT ON buffer_decision
         BEGIN SELECT RAISE(ABORT, 'injected gate failure'); END",
    );
    if end_and_gap_fail {
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER fail_file_result BEFORE UPDATE OF state ON tool_call
             BEGIN SELECT RAISE(ABORT, 'SYNTHETIC_UNSTARTED_FILE_RESULT_RECORD_FAILURE'); END;
             CREATE TRIGGER fail_gap BEFORE UPDATE OF trace_gap ON run
             BEGIN SELECT RAISE(ABORT, 'SYNTHETIC_FILE_GAP_RECORD_FAILURE'); END",
        );
    }
}

async fn capture(fx: &Fx, end_and_gap_fail: bool) -> Observed {
    use std::sync::atomic::{AtomicUsize, Ordering};
    println!(
        "file_gate_compiled_manifest_dir: {}",
        env!("CARGO_MANIFEST_DIR")
    );
    let dispatches = Arc::new(AtomicUsize::new(0));
    let seen = dispatches.clone();
    assert!(
        fx.manager
            .dispatch_checked
            .set(Box::new(move |_| {
                seen.fetch_add(1, Ordering::SeqCst);
            }))
            .is_ok()
    );
    let target = fx.leave_draft("durio-marker.txt", "MY_UNSAVED_TEXT\n");
    inject(fx, end_and_gap_fail);
    let accepted = fx.start("durio-fake:gated-write");
    let detail = fx.finished(&accepted.id).await;
    Observed {
        detail,
        disk: std::fs::read_to_string(target).unwrap(),
        requests: fx.upstream.captured().await.len(),
        dispatches: dispatches.load(Ordering::SeqCst),
    }
}

fn inspect_store(store: &CoreStore) -> Result<(), String> {
    for run in store.runs().map_err(|error| error.to_string())? {
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or("Run disappeared")?;
        inspect_run(&detail)?;
        if !store
            .terminals(&run.workspace_id)
            .map_err(|error| error.to_string())?
            .is_empty()
        {
            return Err("finite file write unexpectedly created a Terminal".into());
        }
    }
    if !store.unended_terminal_leaders_for_test().is_empty() {
        return Err("unended Terminal leader".into());
    }
    Ok(())
}

fn inspect_run(detail: &RunDetail) -> Result<(), String> {
    let in_flight = detail
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .any(|attempt| attempt.state == AttemptState::InFlight);
    if matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) || in_flight {
        Err("Run or Attempt remains active after shutdown".into())
    } else {
        Ok(())
    }
}

fn supervisors(
    observed: &crate::supervisor::TestProcesses,
    mut owned: Vec<OwnedProcess>,
) -> Result<Vec<OwnedProcess>, String> {
    let observed = unpoisoned(observed);
    if observed.is_empty() {
        return Err("no actual Supervisor identity was observed".into());
    }
    for process in observed.iter() {
        let process = process.as_ref().map_err(Clone::clone)?;
        if process.identity.pid == 0 || process.identity.started_micros == 0 {
            return Err("Supervisor lacks a positive PID/start identity".into());
        }
        println!(
            "file_gate_supervisor_registration: pid={} started_micros={} group={}",
            process.identity.pid, process.identity.started_micros, process.group
        );
        owned.push(OwnedProcess {
            role: "Supervisor",
            identity: process.identity,
        });
    }
    Ok(owned)
}

fn undispatched(observed: &Observed) -> Result<(), String> {
    if observed.dispatches != 0 || observed.disk != "DURIO_WORKSPACE_MARKER\n" {
        return Err("finite failed gate has a dispatch or Workspace side effect".into());
    }
    for tool in &observed.detail.tool_calls {
        if tool.supervisor_pid.is_some()
            || tool.grant.is_some()
            || tool.process_leader.is_some()
            || tool.collection.is_some()
        {
            return Err("failed gate has a dispatched tool record".into());
        }
    }
    Ok(())
}

type Captured = Result<Observed, Box<dyn std::any::Any + Send>>;

struct Audit {
    data: tempfile::TempDir,
    exec_area: tempfile::TempDir,
    store: Arc<Mutex<CoreStore>>,
    owned: Result<Vec<OwnedProcess>, String>,
    supervisors: crate::supervisor::TestProcesses,
    registered_before: Result<Vec<(u32, bool)>, String>,
}

impl Audit {
    fn new(fx: &mut Fx) -> Self {
        let data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
        let exec_area = std::mem::replace(&mut fx.exec_area, tempfile::tempdir().unwrap());
        let registered_before = registered_fakes(data.path());
        Self {
            data,
            exec_area,
            store: fx.store.clone(),
            owned: owned_processes(fx),
            supervisors: fx.manager.supervisors.test_processes(),
            registered_before,
        }
    }

    async fn processes_ended(&self) -> Result<Vec<String>, String> {
        let owned = self.owned.as_ref().map_err(Clone::clone)?;
        let observed = supervisors(&self.supervisors, vec![])?;
        let gateway = owned_not_live(owned).await?;
        let supervisors = owned_not_live(&observed).await?;
        Ok([gateway, supervisors].concat())
    }

    fn registered_ended(&self) -> Result<Vec<(u32, bool)>, String> {
        self.registered_before.as_ref().map_err(Clone::clone)?;
        let after = registered_fakes(self.data.path())?;
        if after.iter().any(|(_, live)| *live) {
            Err(format!("registered fake remains live: {after:?}"))
        } else {
            Ok(after)
        }
    }

    fn tmp_empty(&self) -> Result<(), String> {
        let entries = match std::fs::read_dir(self.exec_area.path().join("tmp")) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.to_string()),
        };
        if entries.count() == 0 {
            Ok(())
        } else {
            Err("Supervisor tmp remains after owned Child shutdown".into())
        }
    }

    async fn prove(&self, observed: &Captured, settled: bool) -> Result<(), String> {
        if !settled {
            return Err("finite file write did not settle before shutdown".to_owned());
        }
        {
            let store = self.store.lock().map_err(|_| "store lock poisoned")?;
            inspect_store(&store)?;
        }
        let exited = self.processes_ended().await?;
        let after = self.registered_ended()?;
        self.tmp_empty()?;
        let facts = observed.as_ref().map_err(|_| "capture panicked")?;
        undispatched(facts)?;
        println!(
            "file_gate_fixture_complete: after_fx_shutdown=true all_runs_terminal=true no_inflight_attempts=true no_terminals=true dispatches={} extra_pid_cleanup=false owned_exits={exited:?} registered_before={:?} registered_after={after:?}",
            facts.dispatches, self.registered_before
        );
        Ok(())
    }
}

fn finish(observed: Captured, proof: Result<(), String>, audit: &Audit) -> Facts {
    if let Err(error) = &proof {
        println!("file_gate_fixture_invalid: {error}");
    }
    let observed = match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(observed) => observed,
    };
    proof.expect("file_gate_fixture_invalid: resource proof");
    let persisted = audit
        .store
        .lock()
        .unwrap()
        .run_detail(&observed.detail.run.id)
        .unwrap()
        .unwrap();
    println!(
        "file_gate_business_snapshot: {}",
        serde_json::json!({"visible": observed.detail, "persisted": persisted,
            "disk": observed.disk, "requests": observed.requests, "dispatches": observed.dispatches})
    );
    Facts {
        visible: observed.detail,
        persisted,
        disk: observed.disk,
        requests: observed.requests,
    }
}

async fn run(end_and_gap_fail: bool) -> Facts {
    let mut fx = super::super::fx().await;
    fx.extra_cleanup = false;
    let audit = Audit::new(&mut fx);
    let observed = std::panic::AssertUnwindSafe(capture(&fx, end_and_gap_fail))
        .catch_unwind()
        .await;
    let active_exec = unpoisoned(&fx.manager.gate.tools)
        .values()
        .any(|tool| tool.exec.is_some());
    let unsettled = unpoisoned(&fx.manager.unsettled).len();
    fx.shutdown().await;
    let proof = audit.prove(&observed, !active_exec && unsettled == 0).await;
    finish(observed, proof, &audit)
}

fn assert_no_followup(facts: &Facts) {
    assert!(matches!(facts.visible.run.status, RunStatus::Failed { .. }));
    assert_eq!(
        facts.requests, 1,
        "no model request follows the failed gate"
    );
    assert_eq!(facts.disk, "DURIO_WORKSPACE_MARKER\n");
    assert!(facts.persisted.change_batches.is_empty());
    assert_eq!(facts.persisted.tool_calls.len(), 1);
}

/// 复用原门控记录失败回归的目标；触发改由真实 Pi，经永久生产入口到达门控。
#[tokio::test]
async fn when_the_unsaved_buffer_gate_cannot_be_recorded_the_run_stops_and_nothing_is_written() {
    let facts = run(false).await;
    assert_no_followup(&facts);
    let tool = &facts.persisted.tool_calls[0];
    assert!(
        matches!(tool.state, ToolCallState::NotStarted { .. }),
        "the unrecordable real Pi gate must finish its undispatched ToolCall: {tool:?}"
    );
    assert!(
        tool.ended_at.is_some(),
        "known non-execution has an end time"
    );
    assert!(
        facts
            .persisted
            .run
            .trace_gap
            .as_deref()
            .unwrap()
            .contains(ORIGINAL)
    );
}

/// 文件 caller 的结果/gap 双写失败：原失败仍可见，未知持久记录不虚构结束或交给 Pi。
#[tokio::test]
async fn a_failed_file_gate_with_unwritable_result_and_gap_preserves_the_original_failure() {
    let facts = run(true).await;
    assert_no_followup(&facts);
    let gap = facts.visible.run.trace_gap.as_deref().unwrap();
    assert!(gap.contains(ORIGINAL), "original gate failure: {gap}");
    assert!(
        gap.contains(RESULT_FAILURE),
        "file result write failure remains visible: {gap}"
    );
    assert_eq!(facts.persisted.run.trace_gap, None);
    let tool = &facts.persisted.tool_calls[0];
    assert_eq!(
        tool.state,
        ToolCallState::Running,
        "no made-up persisted result"
    );
    assert_eq!(tool.ended_at, None, "no made-up end time");
    assert_eq!(
        tool.result_request_id, None,
        "unreliable results do not reach Pi"
    );
    assert_eq!(tool.output_bytes, None);
}
