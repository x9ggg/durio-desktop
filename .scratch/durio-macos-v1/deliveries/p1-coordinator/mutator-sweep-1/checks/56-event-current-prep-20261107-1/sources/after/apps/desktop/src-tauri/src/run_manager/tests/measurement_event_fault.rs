//! 56 measurement-only：真实控制 socket → RunManager ingest；scripted Gateway 不是 Pi SDK。
//! 只冻结业务事实、正常 Fx shutdown，随后只读核对本次 owned Child 和资源，再返回供业务断言。

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::{Platform, RunningProcess};
use durio_protocol::app::{AttemptState, RunDetail, RunStatus};
use durio_protocol::control::{GatewayFrame, HostFrame};
use futures_util::FutureExt;

use super::Fx;
use crate::data_area::AppDataArea;
use crate::gateway::GatewayLaunch;
use crate::shared::unpoisoned;
use crate::store::{CoreStore, RunEvents};

pub(super) struct Snapshot {
    pub detail: RunDetail,
    pub live_output: Option<String>,
    pub recorded: RunEvents,
    pub acks: Vec<u64>,
    pub upstream_requests: usize,
}

/// seq4 是核心库的真实新记录；同一个 drive/on_frame/ingest 同步调用无 await，
/// 它证明前面的 seq2 冲突已被消费，不依赖被测 trace_gap，也不假称已结束流获得 ACK。
pub(super) async fn freeze(
    fx: &Fx, run_id: &str, log: &Path, consumed_seq: u64, expected_ack: u64,
) -> Snapshot {
    let mut consumed = false;
    for _ in 0..400 {
        let recorded = fx.recorded_events(run_id);
        let acks = host_acks(log);
        if recorded.events.iter().any(|(seq, _)| *seq == consumed_seq) && acks.contains(&expected_ack) {
            consumed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    if !consumed {
        panic!("measurement56_fixture_invalid: no positive committed seq{consumed_seq}/prior ACK{expected_ack} consumption boundary");
    }
    let detail = fx.finished(run_id).await;
    let live_output = fx.last_live_output(run_id);
    let recorded = fx.recorded_events(run_id);
    let acks = host_acks(log);
    let upstream_requests = fx.upstream.captured().await.len();
    let frames: Vec<_> = fx.run_frames(run_id).iter().filter_map(|frame| match frame {
        GatewayFrame::RunEvent { seq, event, .. } => Some(serde_json::json!({"seq": seq, "event": event})),
        _ => None,
    }).collect();
    let snapshot = serde_json::json!({
        "run": detail.run, "live_output": live_output,
        "events": recorded.events, "event_gaps": recorded.gaps,
        "host_acks": acks, "actual_gateway_run_frames": frames,
        "committed_consumption_seq": consumed_seq, "observed_prior_ack": expected_ack,
        "upstream_requests": upstream_requests,
        "tool_calls": detail.tool_calls.len(), "model_requests": detail.model_requests.len(),
        "source_kind": "scripted protocol Gateway, not Pi SDK",
    });
    println!("measurement56_business_snapshot: {snapshot}");
    Snapshot { detail, live_output, recorded, acks, upstream_requests }
}

fn host_acks(log: &Path) -> Vec<u64> {
    std::fs::read_to_string(log).unwrap_or_default().lines()
        .filter_map(|line| serde_json::from_str::<HostFrame>(line).ok())
        .filter_map(|frame| match frame {
            HostFrame::RunEventsAcked { seq, .. } => Some(seq),
            _ => None,
        }).collect()
}

fn observe_owned(pid: u32) -> Result<RunningProcess, String> {
    if pid == 0 {
        return Err("owned Child has nonpositive PID".into());
    }
    let process = durio_platform::current().running_process(pid)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("owned Child {pid} has no initial identity"))?;
    if process.identity.pid != pid || process.identity.started_micros == 0 || process.group == 0 {
        return Err(format!("owned Child {pid} has incomplete identity: {process:?}"));
    }
    Ok(process)
}

fn process_snapshot(process: &RunningProcess) -> serde_json::Value {
    serde_json::json!({"pid": process.identity.pid,
        "started_micros": process.identity.started_micros, "group": process.group})
}

fn ended_owned(
    role: &str, pid: u32, initial: &Result<RunningProcess, String>, owner: &str,
) -> Result<serde_json::Value, String> {
    let initial = initial.as_ref().map_err(Clone::clone)?;
    if pid == 0 || initial.identity.pid != pid || initial.identity.started_micros == 0 || initial.group == 0 {
        return Err(format!("{role} owned identity is incomplete: {pid}, {initial:?}"));
    }
    // 不向这里的 PID 发任何信号；复用/仍运行/不可读均保守拒绝，不输出 ended=true。
    match durio_platform::current().running_process(pid) {
        Ok(None) => Ok(serde_json::json!({"role": role, "owner": owner,
            "initial": process_snapshot(initial), "ended": true})),
        Ok(Some(current)) => Err(format!("{role} PID remains live or reused: {current:?}")),
        Err(error) => Err(format!("cannot observe {role} PID {pid}: {error}")),
    }
}

/// 只核对这个临时应用数据区的 fake guard 登记；它不是所有权来源，也不会驱动清理。
fn registered_gateway(area: &Path, expected_pid: u32, must_be_live: bool) -> Result<serde_json::Value, String> {
    let entries = std::fs::read_dir(area.join("test-fakes")).map_err(|error| error.to_string())?;
    let mut pids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let pid = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok())
            .filter(|pid| *pid > 0).ok_or("invalid registry PID")?;
        pids.push(pid);
    }
    if pids != [expected_pid] {
        return Err(format!("fake registry differs from the one owned Gateway Child: {pids:?}"));
    }
    let current = durio_platform::current().running_process(expected_pid).map_err(|error| error.to_string())?;
    if current.is_some() != must_be_live {
        return Err(format!("fake registry liveness differs: expected live={must_be_live}, observed={current:?}"));
    }
    Ok(serde_json::json!({"pids": pids, "running": current.map(|process| process_snapshot(&process))}))
}

fn settled_store(store: &Arc<Mutex<CoreStore>>, workspace_id: &str) -> Result<serde_json::Value, String> {
    let store = store.lock().map_err(|_| "Core Store lock poisoned")?;
    let all = store.runs().map_err(|error| error.to_string())?;
    if all.len() != 1 {
        return Err(format!("expected one accepted Run, observed {}", all.len()));
    }
    let mut runs = Vec::new();
    let mut tools = 0;
    let mut requests = 0;
    let mut attempts = 0;
    let mut in_flight = 0;
    for run in all {
        if !matches!(&run.status, RunStatus::Completed | RunStatus::Failed { .. } | RunStatus::Aborted { .. }) {
            return Err(format!("accepted Run is not terminal: {run:?}"));
        }
        let detail = store.run_detail(&run.id).map_err(|error| error.to_string())?.ok_or("accepted Run disappeared")?;
        tools += detail.tool_calls.len();
        requests += detail.model_requests.len();
        for attempt in detail.model_requests.iter().flat_map(|request| &request.attempts) {
            attempts += 1;
            in_flight += usize::from(attempt.state == AttemptState::InFlight);
        }
        runs.push(serde_json::json!({"id": run.id, "status": run.status}));
    }
    let terminals = store.terminals(workspace_id).map_err(|error| error.to_string())?.len();
    let unended_terminals = store.unended_terminal_leaders_for_test().len();
    if tools != 0 || requests != 0 || attempts != 0 || in_flight != 0 || terminals != 0 || unended_terminals != 0 {
        return Err(format!("unexpected resource activity: tools={tools}, requests={requests}, attempts={attempts}, in_flight={in_flight}, terminals={terminals}, unended_terminals={unended_terminals}"));
    }
    Ok(serde_json::json!({"runs": runs, "tool_calls": tools, "model_requests": requests,
        "attempts": attempts, "in_flight_attempts": in_flight,
        "terminals": terminals, "unended_terminal_leaders": unended_terminals}))
}

fn empty_exec_tmp(exec_area: &Path) -> Result<(), String> {
    match std::fs::read_dir(exec_area.join("tmp")) {
        Ok(mut entries) => match entries.next() {
            None => Ok(()),
            Some(Ok(entry)) => Err(format!("Supervisor tmp remains: {}", entry.path().display())),
            Some(Err(error)) => Err(error.to_string()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) async fn run<T>(
    launch: impl FnOnce(Arc<AppDataArea>) -> GatewayLaunch,
    body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>,
) -> T {
    let mut fx = super::fx_event_measurement(launch).await;
    let gateway_pid = fx.gateway_pid();
    // GatewayStatus::Connected.pid is the actual Child.id() observed by the host launcher.
    let gateway = observe_owned(gateway_pid);
    let upstream_pid = fx.upstream.measurement56_pid();
    let upstream = upstream_pid.ok_or_else(|| "owned FakeUpstream lost its PID".to_owned()).and_then(observe_owned);
    let supervisors = fx.manager.supervisors.measurement56_processes();
    let store = fx.store.clone();
    let workspace_id = fx.workspace_id.clone();
    let audit_data = std::mem::replace(&mut fx._data, tempfile::tempdir().unwrap());
    let audit_exec = std::mem::replace(&mut fx.exec_area, tempfile::tempdir().unwrap());
    let registry_before = registered_gateway(audit_data.path(), gateway_pid, true);
    let observed = std::panic::AssertUnwindSafe(body(&fx)).catch_unwind().await;
    let active_execs = unpoisoned(&fx.manager.gate.tools).values().filter(|tool| tool.exec.is_some()).count();
    let tool_gate_entries = unpoisoned(&fx.manager.gate.tools).len();
    let live_runs = unpoisoned(&fx.manager.live).len();
    let unsettled = unpoisoned(&fx.manager.unsettled).len();
    let recovered_holds = unpoisoned(&fx.manager.recovered_holds).len();
    let open_relay_endpoints = fx.manager.runs().map(|runs| runs.iter()
        .filter(|run| fx.manager.relay.token_for_test(&run.id).is_some()).count());
    fx.shutdown().await;

    let mut proof = Err("resource proof was not evaluated".to_owned());
    for _ in 0..320 {
        proof = (|| -> Result<serde_json::Value, String> {
            let open_relay_endpoints = *open_relay_endpoints.as_ref().map_err(Clone::clone)?;
            if active_execs != 0 || tool_gate_entries != 0 || live_runs != 0 || unsettled != 0 || recovered_holds != 0 || open_relay_endpoints != 0 {
                return Err(format!("pre-shutdown resource activity: execs={active_execs}, tools={tool_gate_entries}, live={live_runs}, unsettled={unsettled}, recovered={recovered_holds}, relay={open_relay_endpoints}"));
            }
            let resources = settled_store(&store, &workspace_id)?;
            let supervised = unpoisoned(&supervisors).clone();
            if supervised.len() != 1 || !supervised[0].run_id.starts_with("self-check-") {
                return Err(format!("expected exactly the actual Hub self-check Supervisor, observed {supervised:?}"));
            }
            let owned_supervisor = ended_owned("ExecutionSupervisor", supervised[0].pid, &supervised[0].initial, "SupervisorHub::launch_supervisor Child.id()")?;
            let owned_gateway = ended_owned("Gateway", gateway_pid, &gateway, "Gateway host launch Child.id()")?;
            let owned_upstream = ended_owned("FakeUpstream", upstream_pid.ok_or("owned FakeUpstream lost its PID")?, &upstream, "FakeUpstream._child.id()")?;
            empty_exec_tmp(audit_exec.path())?;
            let before = registry_before.as_ref().map_err(Clone::clone)?;
            let after = registered_gateway(audit_data.path(), gateway_pid, false)?;
            Ok(serde_json::json!({
                "after_normal_fx_shutdown": true, "extra_pid_cleanup": false,
                "resource_snapshot": resources,
                "before_shutdown": {"active_execs": active_execs, "tool_gate_entries": tool_gate_entries,
                    "live_runs": live_runs, "unsettled": unsettled, "recovered_holds": recovered_holds,
                    "open_relay_endpoints": open_relay_endpoints},
                "owned_gateway": owned_gateway, "owned_fake_upstream": owned_upstream,
                "owned_self_check_supervisor": owned_supervisor, "self_check_run_id": supervised[0].run_id,
                "registered_gateway_before": before, "registered_gateway_after": after,
                "supervisor_tmp_empty": true,
            }))
        })();
        if proof.is_ok() { break; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    match &proof {
        Ok(snapshot) => println!("measurement56_fixture_complete: {snapshot}"),
        Err(error) => println!("measurement56_fixture_invalid: {error}"),
    }
    drop(store);
    drop(audit_exec);
    drop(audit_data);
    match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(value) => match proof {
            Ok(_) => value,
            Err(error) => panic!("measurement56_fixture_invalid: {error}"),
        },
    }
}
