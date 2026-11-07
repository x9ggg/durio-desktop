//! 61 remaining measurement-only：冻结真实 edit 事实，完整 Fx shutdown／资源 proof 后才断言。
//! 只观察本次 owned Child／真实 outcome 身份；不发信号、不重写业务状态、不延长 Child 所有权。

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::{Platform, RunningProcess};
use durio_protocol::app::{AttemptState, RunStatus};
use durio_protocol::supervisor::{ExecExit, ProcessCollection};
use futures_util::FutureExt;

use super::Fx;
use crate::run_manager::MeasurementFileExecution;
use crate::shared::unpoisoned;
use crate::store::CoreStore;
use crate::supervisor::ExecOutcome;

fn observe_owned(pid: u32) -> Result<RunningProcess, String> {
    if pid == 0 {
        return Err("owned Child has nonpositive PID".into());
    }
    durio_platform::current()
        .running_process(pid)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("owned Child PID {pid} has no initial running identity"))
}

fn process_snapshot(process: &RunningProcess) -> serde_json::Value {
    serde_json::json!({
        "pid": process.identity.pid,
        "started_micros": process.identity.started_micros,
        "group": process.group,
    })
}

fn ended_process(pid: u32, started_micros: u64) -> Result<(), String> {
    if pid == 0 || started_micros == 0 {
        return Err("owned process lacks a positive PID/start identity".into());
    }
    match durio_platform::current().running_process(pid) {
        Ok(None) => Ok(()),
        Ok(Some(process)) => Err(format!(
            "owned PID still running or conservatively reused: expected {pid}/{started_micros}, observed {process:?}"
        )),
        Err(error) => Err(format!("cannot observe owned PID {pid}: {error}")),
    }
}

fn ended_owned(
    role: &str,
    pid: u32,
    observed: &Result<RunningProcess, String>,
) -> Result<serde_json::Value, String> {
    let process = observed.as_ref().map_err(Clone::clone)?;
    if process.identity.pid != pid || process.group == 0 {
        return Err(format!("{role} owned Child identity differs: {pid}, {process:?}"));
    }
    ended_process(pid, process.identity.started_micros)?;
    Ok(serde_json::json!({"role": role, "initial": process_snapshot(process), "ended": true}))
}

fn registered_fakes(area: &Path) -> Result<Vec<(u32, Option<RunningProcess>)>, String> {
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
            .ok_or("registry contains a nonpositive or invalid PID")?;
        let process = durio_platform::current()
            .running_process(pid)
            .map_err(|error| error.to_string())?;
        // 只读本次合成 data 的登记；这些 PID 永不传给信号或清理入口。
        observed.push((pid, process));
    }
    observed.sort_by_key(|(pid, _)| *pid);
    Ok(observed)
}

fn ended_registered_fakes(
    before: &[(u32, Option<RunningProcess>)],
    after: &[(u32, Option<RunningProcess>)],
) -> Result<serde_json::Value, String> {
    let mut identities = Vec::new();
    for (pid, process) in before {
        let process = process.as_ref().ok_or_else(|| format!("registered fake PID {pid} lacks initial identity"))?;
        if process.identity.pid != *pid {
            return Err(format!("registered fake PID identity differs: {pid}, {process:?}"));
        }
        ended_process(*pid, process.identity.started_micros)?;
        identities.push(process_snapshot(process));
    }
    for (pid, process) in after {
        if !before.iter().any(|(known, _)| known == pid) || process.is_some() {
            return Err(format!("unknown, live or reused registered fake after Fx shutdown: {pid}, {process:?}"));
        }
    }
    Ok(serde_json::json!({"initial_identities": identities, "after_positive_pids": after.iter().map(|(pid, _)| pid).collect::<Vec<_>>(), "none_running": true}))
}

fn finished_executions(
    events: &[MeasurementFileExecution],
    supervisor_pids: &[u32],
) -> Result<Vec<serde_json::Value>, String> {
    if events.len() % 2 != 0 {
        return Err(format!("missing dispatched/finished file outcome pair: {events:?}"));
    }
    let mut leaders = Vec::new();
    let mut pending: Vec<&MeasurementFileExecution> = Vec::new();
    for finished in events {
        if finished.outcome.is_none() {
            pending.push(finished);
            continue;
        }
        let matching: Vec<_> = pending.iter().enumerate().filter(|(_, sent)|
            sent.key == finished.key && sent.tool_call_id == finished.tool_call_id
                && sent.step == finished.step && sent.command == finished.command
                && sent.supervisor_pid == finished.supervisor_pid).map(|(index, _)| index).collect();
        if matching.len() != 1 {
            return Err(format!("missing or ambiguous dispatch/outcome identity: {finished:?}"));
        }
        let sent = pending.remove(matching[0]);
        if sent.step.is_none() || sent.supervisor_pid == 0 || !supervisor_pids.contains(&sent.supervisor_pid) {
            return Err(format!("file outcome lacks its owned Supervisor: {sent:?}"));
        }
        match &finished.outcome {
            Some(ExecOutcome::Finished {
                exit: Some(ExecExit::Code { .. }),
                collection: ProcessCollection::Collected { forced: false },
                process: Some(process),
                ..
            }) if process.leader > 0 => {
                let started_micros = process.started_micros.ok_or("file command lacks actual process start identity")?;
                ended_process(process.leader, started_micros)?;
                leaders.push(serde_json::json!({"pid": process.leader, "started_micros": started_micros, "ended": true}));
            }
            other => return Err(format!("file command did not finish naturally and collect: {other:?}")),
        }
    }
    if !pending.is_empty() {
        return Err(format!("uncollected real dispatch identities: {pending:?}"));
    }
    Ok(leaders)
}

fn settled_store(
    store: &Arc<Mutex<CoreStore>>,
    workspace_id: &str,
    expected_runs: usize,
) -> Result<serde_json::Value, String> {
    let store = store.lock().map_err(|_| "store lock poisoned")?;
    let mut runs = Vec::new();
    let mut tools = Vec::new();
    let mut attempts = 0;
    for run in store.runs().map_err(|error| error.to_string())? {
        if matches!(&run.status, RunStatus::Accepted | RunStatus::Running) {
            return Err(format!("accepted Run still active after Fx shutdown: {}", run.id));
        }
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("run disappeared: {}", run.id))?;
        for attempt in detail.model_requests.iter().flat_map(|request| &request.attempts) {
            if attempt.state == AttemptState::InFlight {
                return Err(format!("actual Attempt still in flight: {}", run.id));
            }
            attempts += 1;
        }
        // ToolCall 的终态是独立业务事实；r32/r33/r34 留下 Running 不跳过后置业务断言。
        tools.extend(detail.tool_calls.iter().map(|tool| {
            serde_json::json!({"id": tool.id, "state": tool.state, "supervisor_pid": tool.supervisor_pid})
        }));
        runs.push(serde_json::json!({"id": run.id, "status": run.status}));
    }
    if runs.len() != expected_runs {
        return Err(format!("61 remaining expected {expected_runs} accepted Runs; observed {}", runs.len()));
    }
    if !store.terminals(workspace_id).map_err(|error| error.to_string())?.is_empty()
        || !store.unended_terminal_leaders_for_test().is_empty()
    {
        return Err("61 remaining unexpectedly created a Terminal".into());
    }
    Ok(serde_json::json!({"runs": runs, "tools_business_snapshot": tools, "attempts": attempts}))
}

fn empty_exec_tmp(exec_area: &Path) -> Result<(), String> {
    match std::fs::read_dir(exec_area.join("tmp")) {
        Ok(mut entries) => match entries.next() {
            None => Ok(()),
            Some(Ok(entry)) => Err(format!("supervisor run tmp remains after normal channel collection: {}", entry.path().display())),
            Some(Err(error)) => Err(error.to_string()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// All requests come from this Fx's actual event sink. Already answered/withdrawn requests may refuse
/// a second answer; the independent pending count below determines whether release completed.
async fn release_normal_controls(fx: &Fx) -> serde_json::Value {
    let asked: Vec<_> = unpoisoned(&fx.events)
        .iter()
        .filter_map(|event| match event {
            super::UiEvent::BufferGate(durio_protocol::app::BufferGateEvent::Asked { request }) => {
                Some(request.id.clone())
            }
            _ => None,
        })
        .collect();
    let answers: Vec<_> = asked.iter().map(|id| {
        let answer = fx.buffers.answer(id, durio_protocol::app::GateChoice::WriteFirst);
        serde_json::json!({"id": id, "answer": format!("{answer:?}")})
    }).collect();
    let active: Vec<_> = fx.store.lock().unwrap().runs().unwrap().into_iter()
        .filter(|run| matches!(run.status, RunStatus::Accepted | RunStatus::Running))
        .map(|run| run.id).collect();
    let stops: Vec<_> = active.iter().map(|id| {
        let answer = fx.manager.stop_run(id);
        serde_json::json!({"run_id": id, "answer": format!("{answer:?}")})
    }).collect();
    for _ in 0..400 {
        let active = fx.store.lock().unwrap().runs().unwrap().into_iter()
            .any(|run| matches!(run.status, RunStatus::Accepted | RunStatus::Running));
        let executing = unpoisoned(&fx.manager.gate.tools).values().any(|tool| tool.exec.is_some());
        if !active && !executing && unpoisoned(&fx.manager.unsettled).is_empty()
            && fx.buffers.measurement_pending() == 0
        {
            return serde_json::json!({"complete": true, "buffer_answers": answers, "normal_stop_requests": stops});
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    serde_json::json!({"complete": false, "buffer_answers": answers, "normal_stop_requests": stops,
        "reason": "normal release did not settle; deadline is INVALID, never K"})
}

fn fx_release_invalid(release: &serde_json::Value) -> bool {
    release.get("complete").and_then(serde_json::Value::as_bool) != Some(true)
}

async fn natural_commands_ended(fx: &Fx) -> bool {
    for _ in 0..400 {
        let settled = {
            let events = unpoisoned(&fx.manager.measurement_file_executions);
            events.iter().filter(|event| event.outcome.is_none()).count()
                == events.iter().filter(|event| event.outcome.is_some()).count()
        };
        if settled { return true; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

pub(super) async fn run<T>(
    case: &str,
    body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>,
) -> T {
    run_configured(case, 1, false, body).await
}

pub(super) async fn run_configured<T>(
    case: &str,
    expected_runs: usize,
    wire: bool,
    body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>,
) -> T {
    let mut fx = if wire {
        super::fx_with(super::Model::Fake, |area| {
            let root = area.root().join("measurement-wire");
            let mut launch = super::GatewayLaunch::development(area);
            let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/gateway/src/measurementMain.ts");
            launch.args[0] = entry.into_os_string();
            launch.args.push(root.into_os_string());
            launch
        }).await
    } else { super::fx().await };
    fx.extra_cleanup = false;
    let gateway_pid = fx.gateway_pid();
    let gateway_identity = observe_owned(gateway_pid);
    let upstream_pid = fx.upstream.owned_pid();
    let upstream_identity = upstream_pid.ok_or_else(|| "owned fake upstream lost its PID".to_owned()).and_then(observe_owned);
    // 只延长合成目录、只读 store 与观察 Vec，不延长任何 Child／Manager／Hub。
    let audit_data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    let audit_exec = std::mem::replace(&mut fx.exec_area, tempfile::tempdir().unwrap());
    let store = fx.store.clone();
    let workspace_id = fx.workspace_id.clone();
    let supervisor_processes = fx.manager.supervisors.test_processes();
    let executions = fx.manager.measurement_file_executions.clone();
    let registered_before = registered_fakes(audit_data.path());
    let observed = std::panic::AssertUnwindSafe(body(&fx)).catch_unwind().await;
    // The same release runs after body success and panic. Natural FIFO EOF and each independent
    // original-sequence lane flush precede normal product stop/shutdown and all business assertions.
    let fixture_controls = fx.measurement_controls.release(wire).await;
    let natural_commands_ended_before_stop = natural_commands_ended(&fx).await;
    let release = release_normal_controls(&fx).await;
    let active_exec_before_drop = unpoisoned(&fx.manager.gate.tools)
        .values()
        .filter(|tool| tool.exec.is_some())
        .count();
    let unsettled_before_drop = unpoisoned(&fx.manager.unsettled).len();
    fx.shutdown().await;
    // 正常 owned Child shutdown 已发起；只读等待异步收束，不请求 stop、不发送信号。
    let mut proof = Err("resource audit did not run".to_owned());
    for _ in 0..320 {
        proof = (|| -> Result<serde_json::Value, String> {
            if fixture_controls["complete"] != true || !natural_commands_ended_before_stop || fx_release_invalid(&release) || active_exec_before_drop != 0 || unsettled_before_drop != 0 {
                return Err(format!("61 normal release incomplete ({release}), active execs={active_exec_before_drop} unsettled={unsettled_before_drop}"));
            }
            let store_snapshot = settled_store(&store, &workspace_id, expected_runs)?;
            let supervisors = unpoisoned(&supervisor_processes).clone();
            if supervisors.is_empty() {
                return Err("no actual owned Supervisor identity was observed".into());
            }
            let mut supervisor_identities = Vec::new();
            for identity in &supervisors {
                let process = identity.as_ref().map_err(Clone::clone)?;
                supervisor_identities.push(ended_owned("Supervisor", process.identity.pid, identity)?);
            }
            let pids = supervisors.iter().map(|identity|
                identity.as_ref().map(|process| process.identity.pid).map_err(Clone::clone)
            ).collect::<Result<Vec<_>, String>>()?;
            let events = unpoisoned(&executions).clone();
            let leaders = finished_executions(&events, &pids)?;
            let gateway = ended_owned("Gateway", gateway_pid, &gateway_identity)?;
            let upstream = ended_owned("FakeUpstream", upstream_pid.ok_or("owned fake upstream lost its PID")?, &upstream_identity)?;
            empty_exec_tmp(audit_exec.path())?;
            let before = registered_before.as_ref().map_err(Clone::clone)?;
            let after = registered_fakes(audit_data.path())?;
            let registered = ended_registered_fakes(before, &after)?;
            Ok(serde_json::json!({
                "case": case,
                "expected_runs": expected_runs,
                "natural_fixture_controls": fixture_controls,
                "natural_commands_ended_before_stop": natural_commands_ended_before_stop,
                "normal_release": release,
                "buffer_gates_released": true,
                "after_fx_shutdown": true,
                "all_runs_terminal": true,
                "no_inflight_attempts": true,
                "all_dispatched_file_commands_naturally_collected": true,
                "owned_supervisor_identities_ended": supervisor_identities,
                "file_process_identities_ended": leaders,
                "gateway_identity_ended": gateway,
                "upstream_identity_ended": upstream,
                "supervisor_tmp_empty": true,
                "no_terminals": true,
                "registered_fakes": registered,
                "extra_pid_cleanup": false,
                "resource_snapshot": store_snapshot,
                "actual_execution_events": format!("{events:?}"),
            }))
        })();
        if proof.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    match &proof {
        Ok(snapshot) => println!("measurement_61_fixture_complete: {snapshot}"),
        Err(error) => println!("measurement_61_fixture_invalid: {error}"),
    }
    drop(store);
    drop(audit_exec);
    drop(audit_data);
    match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(value) => match proof {
            Ok(_) => value,
            Err(error) => panic!("measurement_61_fixture_invalid: {error}"),
        },
    }
}
