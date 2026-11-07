//! 票 57：复用冻结审批测量的真实触发与正常 shutdown，业务断言在独立资源 proof 之后执行。
use futures_util::FutureExt;

use super::*;

const FINITE_COMMAND: &str = "cat ../durio-outside/secret.txt; echo wrote >> ../durio-outside/written.log; echo ran >> durio-ran.log";

#[derive(Clone, Copy, Debug)]
pub(super) enum Failure {
    Stale,
    Expiry,
    Request,
    Read,
    ToolResult,
    Gap,
    ToolAndGap,
}

pub(super) struct Facts {
    pub detail: RunDetail,
    pub persisted: RunDetail,
    pub no_dispatch: bool,
    pub changed: Vec<String>,
    pub requests: usize,
}

struct Observed {
    detail: RunDetail,
    no_dispatch: bool,
    frames: String,
    provider_cancel_seen: bool,
    requests: usize,
}

impl Failure {
    pub(super) fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Stale => (
                "stale",
                "SYNTHETIC_APPROVAL_STALE_RECORD_FAILURE",
                "stale approval recording failure",
            ),
            Self::Expiry | Self::ToolResult | Self::Gap | Self::ToolAndGap => (
                "expired",
                "SYNTHETIC_APPROVAL_EXPIRY_RECORD_FAILURE",
                "approval expiry recording failure",
            ),
            Self::Request => (
                "",
                "SYNTHETIC_APPROVAL_REQUEST_FAILURE",
                "approval request recording failure",
            ),
            Self::Read => (
                "",
                "workspace_rule",
                "effective approval access reading failure",
            ),
        }
    }
}

fn undispatched(tool: &durio_protocol::app::ToolCallView) -> bool {
    matches!(
        (
            &tool.supervisor_pid,
            &tool.grant,
            &tool.process_leader,
            &tool.collection
        ),
        (None, None, None, None)
    )
}

fn inject_primary(fx: &Fx, failure: Failure) {
    let (state, marker, _) = failure.info();
    let sql = match failure {
        Failure::Request => format!(
            "CREATE TRIGGER approval_request_failure BEFORE INSERT ON approval BEGIN SELECT RAISE(ABORT, '{marker}'); END"
        ),
        Failure::Read => {
            "ALTER TABLE workspace_rule RENAME TO synthetic_hidden_workspace_rule".to_owned()
        }
        _ => format!(
            "CREATE TRIGGER approval_end_failure BEFORE UPDATE OF state ON approval WHEN NEW.state = '{state}' BEGIN SELECT RAISE(ABORT, '{marker}'); END"
        ),
    };
    // 仅临时库；真实审批登记/授权读取/Provider 取消/期限到达才触发。
    fx.store.lock().unwrap().inject_failure_for_test(&sql);
}

fn inject_followups(fx: &Fx, failure: Failure) {
    if matches!(failure, Failure::ToolResult | Failure::ToolAndGap) {
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER tool_end_failure BEFORE UPDATE OF state ON tool_call \
             BEGIN SELECT RAISE(ABORT, 'SYNTHETIC_UNSTARTED_RESULT_RECORD_FAILURE'); END",
        );
    }
    if matches!(failure, Failure::Gap | Failure::ToolAndGap) {
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER gap_failure BEFORE UPDATE OF trace_gap ON run \
             BEGIN SELECT RAISE(ABORT, 'SYNTHETIC_GAP_RECORD_FAILURE'); END",
        );
    }
}

async fn capture(fx: &Fx, failure: Failure) -> Observed {
    *fx.manager.approval_ttl.lock().unwrap() = if matches!(failure, Failure::Stale) {
        Duration::from_secs(3)
    } else {
        Duration::from_millis(400)
    };
    inject_primary(fx, failure);
    inject_followups(fx, failure);
    let outside = fx.outside();
    let input = match failure {
        Failure::Stale => "durio-fake:outside-timeout",
        _ => super::approvals::OUTSIDE_WRITE,
    };
    let run = fx.start_in(&outside, input);
    let detail = fx.finished(&run.id).await;
    let no_dispatch = !detail.tool_calls.is_empty()
        && detail.tool_calls.iter().all(undispatched)
        && (outside.written(), outside.ran()) == (None, false);
    let provider_cancel_seen = fx.frames.lock().unwrap().iter().any(|frame| {
        matches!(frame, GatewayFrame::RunEvent { run_id, event: RunEvent::ToolExecCancelled { call_id }, .. }
            if run_id == &run.id && detail.tool_calls.iter().any(|tool| &tool.provider_call_id == call_id))
    });
    let captured = fx.upstream.captured().await;
    println!("measurement_approval_request_count: {}", captured.len());
    Observed {
        detail,
        no_dispatch,
        frames: fx.frames_text(),
        provider_cancel_seen,
        requests: captured.len(),
    }
}

/// 只读本次临时目录登记的正 PID，不枚举系统进程、不发信号或额外清理。
pub(super) fn registered_fakes(area: &std::path::Path) -> Result<Vec<(u32, bool)>, String> {
    use durio_platform::Platform;
    let entries = match std::fs::read_dir(area.join("test-fakes")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error.to_string()),
    };
    let mut observed = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let pid = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
            .filter(|pid| *pid > 0)
            .ok_or("invalid registered PID")?;
        let live = durio_platform::current()
            .running_process(pid)
            .map_err(|error| error.to_string())?
            .is_some();
        observed.push((pid, live));
    }
    observed.sort_unstable();
    Ok(observed)
}

fn inspect_tool(
    tool: &durio_protocol::app::ToolCallView,
    run: &RunSummary,
    project_root: &std::path::Path,
    no_dispatch: bool,
) -> Result<(), String> {
    // Running/NotStarted 是业务事实；资源 gate 只核对独立零派发与零副作用。
    if !no_dispatch
        || tool.command != FINITE_COMMAND
        || !std::path::Path::new(&run.workspace_root).starts_with(project_root)
        || tool.workspace_root != run.workspace_root
        || tool.executor != "executionSupervisor"
        || !undispatched(tool)
    {
        return Err(format!(
            "missing independent no-dispatch proof: {}",
            tool.id
        ));
    }
    Ok(())
}

fn inspect_run(
    detail: &RunDetail,
    project_root: &std::path::Path,
    no_dispatch: bool,
) -> Result<(), String> {
    if matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
        return Err("Run is not terminal after normal shutdown".into());
    }
    if detail
        .model_requests
        .iter()
        .flat_map(|request| &request.attempts)
        .any(|attempt| attempt.state == AttemptState::InFlight)
    {
        return Err("in-flight Attempt after normal shutdown".into());
    }
    for tool in &detail.tool_calls {
        inspect_tool(tool, &detail.run, project_root, no_dispatch)?;
    }
    Ok(())
}

fn terminals_absent(store: &CoreStore, workspace_id: &str) -> Result<(), String> {
    if store
        .terminals(workspace_id)
        .map_err(|error| error.to_string())?
        .is_empty()
    {
        Ok(())
    } else {
        Err("finite approval unexpectedly created a Terminal".into())
    }
}

fn resource_snapshot(
    store: &Arc<Mutex<CoreStore>>,
    project_root: &std::path::Path,
    no_dispatch: bool,
) -> Result<(), String> {
    let store = store.lock().map_err(|_| "store lock poisoned")?;
    for run in store.runs().map_err(|error| error.to_string())? {
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or("Run disappeared")?;
        println!(
            "measurement_approval_persistent_snapshot: run={} status={:?} tools={:?} approvals={:?} gap={:?}",
            run.id, run.status, detail.tool_calls, detail.approvals, run.trace_gap
        );
        println!(
            "measurement_approval_persistent_json: {}",
            serde_json::to_string(&detail).expect("RunDetail serializes")
        );
        inspect_run(&detail, project_root, no_dispatch)?;
        terminals_absent(&store, &run.workspace_id)?;
    }
    if !store.unended_terminal_leaders_for_test().is_empty() {
        return Err("unended Terminal leader".into());
    }
    Ok(())
}

type Captured = Result<Observed, Box<dyn std::any::Any + Send>>;

fn final_detail(
    observed: &Captured,
    failure: Failure,
    store: &Arc<Mutex<CoreStore>>,
) -> Result<Option<RunDetail>, String> {
    let Ok(facts) = observed else {
        return Ok(None);
    };
    println!(
        "measurement_approval_visible_json: {}",
        serde_json::to_string(&facts.detail).expect("RunDetail serializes")
    );
    println!("measurement_approval_source_frames: {}", facts.frames);
    if matches!(failure, Failure::Stale) && !facts.provider_cancel_seen {
        return Err("real Provider cancellation frame is absent".into());
    }
    println!(
        "measurement_approval_before_shutdown_tool_states: {:?}",
        facts.detail.tool_calls
    );
    store
        .lock()
        .map_err(|_| "store lock poisoned")?
        .run_detail(&facts.detail.run.id)
        .map_err(|error| error.to_string())
}

#[derive(Debug)]
pub(super) struct OwnedProcess {
    pub(super) role: &'static str,
    pub(super) identity: durio_platform::ProcessIdentity,
}

fn owned_process(role: &'static str, pid: u32) -> Result<OwnedProcess, String> {
    use durio_platform::Platform;
    if pid == 0 {
        return Err(format!("nonpositive owned {role} PID"));
    }
    let process = durio_platform::current()
        .running_process(pid)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("owned {role} was not observable"))?;
    println!(
        "measurement_approval_owned_registration: role={role} pid={} started_micros={} group={}",
        process.identity.pid, process.identity.started_micros, process.group
    );
    Ok(OwnedProcess {
        role,
        identity: process.identity,
    })
}

pub(super) fn owned_processes(fx: &Fx) -> Result<Vec<OwnedProcess>, String> {
    let status = fx.gateway.as_ref().ok_or("Gateway missing")?.status();
    let GatewayStatus::Connected { pid, .. } = status.borrow().status.clone() else {
        return Err("Gateway did not register its connected PID".into());
    };
    Ok(vec![
        owned_process("Gateway", pid)?,
        owned_process(
            "FakeUpstream",
            fx.upstream.owned_pid().ok_or("fake PID missing")?,
        )?,
    ])
}

/// 只读构造时已登记且身份核对的正 PID；共用 5s 预算，不枚举、不清理、不加信号。
pub(super) async fn owned_not_live(owned: &[OwnedProcess]) -> Result<Vec<String>, String> {
    use durio_platform::Platform;
    let platform = durio_platform::current();
    let started = tokio::time::Instant::now();
    loop {
        let mut exited = Vec::new();
        for process in owned {
            let current = platform
                .running_process(process.identity.pid)
                .map_err(|error| error.to_string())?;
            println!(
                "measurement_approval_owned_observation: role={} identity={:?} elapsed_ms={} process={current:?}",
                process.role,
                process.identity,
                started.elapsed().as_millis()
            );
            match current {
                None => exited.push(format!(
                    "role={} identity={:?} not_live=true",
                    process.role, process.identity
                )),
                Some(current) if current.identity != process.identity => {
                    return Err("owned PID identity changed".into());
                }
                Some(_) => {}
            }
        }
        if exited.len() == owned.len() {
            return Ok(exited);
        }
        if started.elapsed() >= Duration::from_secs(5) {
            return Err("owned process remains live after read-only 5s".into());
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

struct Processes {
    owned: Result<Vec<OwnedProcess>, String>,
    registered_before: Result<Vec<(u32, bool)>, String>,
}

async fn resource_proof(
    observed: &Captured,
    failure: Failure,
    store: &Arc<Mutex<CoreStore>>,
    project_root: &std::path::Path,
    area: &std::path::Path,
    processes: Processes,
) -> Result<Option<RunDetail>, String> {
    let no_dispatch = observed
        .as_ref()
        .ok()
        .is_some_and(|facts| facts.no_dispatch);
    resource_snapshot(store, project_root, no_dispatch)?;
    let owned_exits = owned_not_live(&processes.owned?).await?;
    let before = processes.registered_before?;
    let after = registered_fakes(area)?;
    if after.iter().any(|(_, live)| *live) {
        return Err(format!("live registered fake after shutdown: {after:?}"));
    }
    let detail = final_detail(observed, failure, store)?;
    println!(
        "measurement_approval_fixture_complete: after_fx_shutdown=true all_runs_terminal=true no_inflight_attempts=true no_terminals=true commands_allowlisted=true tool_states_observed=true dispatched_tool_count=0 no_command_supervisor_dispatched={no_dispatch} no_dispatch_snapshot=Some({no_dispatch}) owned_process_exits={owned_exits:?} scenario={failure:?} registered_before={before:?} registered_after={after:?} extra_pid_cleanup=false"
    );
    Ok(detail)
}

pub(super) async fn run(failure: Failure) -> Facts {
    let mut fx = super::fx().await;
    fx.extra_cleanup = false;
    let audit_data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    let store = fx.store.clone();
    let events = fx.events.clone();
    let project_root = fx.workspace.clone();
    let processes = Processes {
        owned: owned_processes(&fx),
        registered_before: registered_fakes(audit_data.path()),
    };
    let observed = std::panic::AssertUnwindSafe(capture(&fx, failure))
        .catch_unwind()
        .await;
    // 正常 Gateway/Supervisor/FakeUpstream OwnedChild 策略保持不变。
    fx.shutdown().await;
    let proof = resource_proof(
        &observed,
        failure,
        &store,
        &project_root,
        audit_data.path(),
        processes,
    )
    .await;
    if let Err(error) = &proof {
        println!("measurement_approval_fixture_invalid: {error}");
    }
    let changed = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            UiEvent::RunChanged(change) => Some(change.run_id.clone()),
            _ => None,
        })
        .collect();
    match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(observed) => Facts {
            detail: observed.detail,
            persisted: proof
                .expect("measurement_approval_fixture_invalid: resource proof")
                .expect("measurement_approval_fixture_invalid: missing persistent snapshot"),
            no_dispatch: observed.no_dispatch,
            changed,
            requests: observed.requests,
        },
    }
}
