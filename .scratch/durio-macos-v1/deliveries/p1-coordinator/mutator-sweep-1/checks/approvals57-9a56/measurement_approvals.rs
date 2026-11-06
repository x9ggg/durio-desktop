//! measurement-only：真实有限审批路径；资源收尾proof与ToolCall业务状态断言分开。
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_platform::Platform;
use durio_protocol::app::{ApprovalAnswer, ApprovalDecision, ApprovalState, ApprovalView, AttemptState, WorkspaceRules};
use durio_protocol::supervisor::ProcessCollection;
use futures_util::FutureExt;

use super::*;

pub(super) const FINITE_COMMAND: &str = "cat ../durio-outside/secret.txt; echo wrote >> ../durio-outside/written.log; echo ran >> durio-ran.log";

#[derive(Clone, Copy, Debug)]
pub(super) enum Scenario {
    Approved,
    ReplacedWithSavedRule,
    Expired,
    ProviderStopped,
    ExpiryRecordFailure,
    StaleRecordFailure,
}

impl Scenario {
    fn record_failure(self) -> bool {
        matches!(self, Self::ExpiryRecordFailure | Self::StaleRecordFailure)
    }
}

#[derive(Debug)]
pub(super) struct Facts {
    pub run: RunSummary,
    pub detail: RunDetail,
    pub asked: Option<ApprovalView>,
    pub waiting: Option<RunDetail>,
    pub answer: Option<Result<ApprovalAnswer, String>>,
    pub answer_changed: Vec<String>,
    pub repeated: Option<Result<ApprovalAnswer, String>>,
    pub late: Option<Result<ApprovalAnswer, String>>,
    pub changed_after_shutdown: Vec<String>,
    pub written: Option<String>,
    pub ran: bool,
    pub moved_written: Option<String>,
    pub outside_path: String,
    pub rules: Option<WorkspaceRules>,
    pub no_dispatch_snapshot: bool,
    pub source_frames: String,
    pub provider_cancel_seen: bool,
    pub tool_states_before_shutdown: Vec<(String, String)>,
}

fn changes(fx: &Fx, start: usize) -> Vec<String> {
    fx.events.lock().unwrap()[start..]
        .iter()
        .filter_map(|event| match event {
            UiEvent::RunChanged(change) => Some(change.run_id.clone()),
            _ => None,
        })
        .collect()
}

fn answer_with_changes(fx: &Fx, id: &str, decision: ApprovalDecision) -> (Result<ApprovalAnswer, String>, Vec<String>) {
    let start = fx.events.lock().unwrap().len();
    // answer_approval同步返回之前不await；只冻结本次答复实际发出的通知。
    let answer = fx.manager.answer_approval(id, &decision);
    (answer, changes(fx, start))
}

/// 没有审批但Run已自然结束也是业务事实，不能用20s等待超时冒充缺少审批的K。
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
    panic!("measurement_fixture_invalid: finite approval observation did not finish within 10s");
}

async fn capture(fx: &Fx, scenario: Scenario) -> Facts {
    let expires = matches!(scenario, Scenario::Expired | Scenario::ExpiryRecordFailure);
    *fx.manager.approval_ttl.lock().unwrap() = if expires { Duration::from_millis(400) } else { Duration::from_secs(3) };
    if scenario.record_failure() {
        let (state, marker) = if expires {
            ("expired", "SYNTHETIC_APPROVAL_EXPIRY_RECORD_FAILURE")
        } else {
            ("stale", "SYNTHETIC_APPROVAL_STALE_RECORD_FAILURE")
        };
        // 仅本次临时核心库：从真实到期/Provider取消触发必要写入失败；不改生产schema、不注入宿主消费事件。
        let sql = format!("CREATE TRIGGER measurement_approval_end_failure BEFORE UPDATE OF state ON approval WHEN NEW.state = '{state}' BEGIN SELECT RAISE(ABORT, '{marker}'); END");
        fx.store.lock().unwrap().inject_failure_for_test(&sql);
    }
    let outside = fx.outside();
    let input = if matches!(scenario, Scenario::ProviderStopped | Scenario::StaleRecordFailure) {
        "durio-fake:outside-timeout"
    } else {
        super::approvals::OUTSIDE_WRITE
    };
    let run = fx.start_in(&outside, input);
    let asked = approval_or_finished(fx, &run.id).await;
    let mut waiting = None;
    let mut answer = None;
    let mut answer_changed = Vec::new();
    let moved = fx.workspace.join("measurement-moved-outside");
    if matches!(scenario, Scenario::Approved | Scenario::ReplacedWithSavedRule) {
        if let Some(asked) = &asked {
            if matches!(scenario, Scenario::ReplacedWithSavedRule) {
                std::fs::rename(&outside.dir, &moved).unwrap();
                std::fs::create_dir(&outside.dir).unwrap();
                std::fs::write(outside.dir.join("secret.txt"), "DURIO_OUTSIDE_SECRET\n").unwrap();
            } else {
                if crate::shared::now_millis() - asked.requested_at >= 2_000 {
                    panic!("measurement_fixture_invalid: first approval observation missed the fixed 3s window");
                }
                let observed_at = tokio::time::Instant::now();
                tokio::time::sleep(Duration::from_millis(300)).await;
                if observed_at.elapsed() >= Duration::from_secs(2) {
                    panic!("measurement_fixture_invalid: pre-answer observation exceeded its independent scheduling budget");
                }
            }
            waiting = fx.manager.run_detail(&run.id).unwrap();
            let observed = answer_with_changes(fx, &asked.id, ApprovalDecision::Approve {
                save_as_rule: matches!(scenario, Scenario::ReplacedWithSavedRule),
            });
            answer = Some(observed.0);
            answer_changed = observed.1;
        }
    }
    // 原有限场景实际完成（记录失败时也保留其真实结局）；等待超时仍是INVALID。
    let detail = fx.finished(&run.id).await;
    let mut repeated = None;
    let mut late = None;
    if !scenario.record_failure() {
        if let Some(asked) = &asked {
            if matches!(scenario, Scenario::Approved) {
                repeated = Some(fx.manager.answer_approval(&asked.id, &super::approvals::approve()));
                late = Some(fx.manager.answer_approval(&asked.id, &ApprovalDecision::Deny));
            } else if matches!(scenario, Scenario::Expired | Scenario::ProviderStopped) {
                late = Some(fx.manager.answer_approval(&asked.id, &super::approvals::approve()));
            }
        }
    }
    let written = outside.written();
    let ran = outside.ran();
    let no_dispatch_snapshot = !detail.tool_calls.is_empty()
        && detail.tool_calls.iter().all(|tool| tool.supervisor_pid.is_none() && tool.grant.is_none())
        && written.is_none() && !ran;
    let provider_cancel_seen = fx.frames.lock().unwrap().iter().any(|frame| {
        matches!(frame, GatewayFrame::RunEvent { run_id, event: RunEvent::ToolExecCancelled { call_id }, .. }
            if run_id == &run.id && detail.tool_calls.iter().any(|tool| &tool.provider_call_id == call_id))
    });
    let source_frames = fx.frames_text();
    let tool_states_before_shutdown = detail.tool_calls.iter().map(|tool| (tool.id.clone(), format!("{:?}", tool.state))).collect();
    Facts {
        run, detail, asked, waiting, answer, answer_changed, repeated, late,
        changed_after_shutdown: Vec::new(), written, ran,
        moved_written: std::fs::read_to_string(moved.join("written.log")).ok(),
        outside_path: outside.dir.display().to_string(),
        rules: if matches!(scenario, Scenario::ReplacedWithSavedRule) { Some(fx.manager.workspace_rules(&outside.workspace_id).unwrap()) } else { None },
        no_dispatch_snapshot,
        source_frames, provider_cancel_seen,
        tool_states_before_shutdown,
    }
}

fn registered_fakes(area: &Path) -> Result<Vec<(u32, bool)>, String> {
    let entries = match std::fs::read_dir(area.join("test-fakes")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error.to_string()),
    };
    let mut observed = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let pid = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok())
            .filter(|pid| *pid > 0).ok_or("registry contains a nonpositive or invalid PID")?;
        // 只读观察登记PID；不得传给任何清理/信号入口。
        let live = durio_platform::current().running_process(pid).map_err(|error| error.to_string())?.is_some();
        observed.push((pid, live));
    }
    observed.sort_unstable();
    Ok(observed)
}

#[derive(Debug)]
struct RegisteredSupervisor {
    pid: u32,
    sources: Vec<(String, String)>,
}

fn resource_snapshot(
    store: &Arc<Mutex<CoreStore>>,
    base_workspace: &str,
    project_root: &Path,
    no_dispatch_snapshot: bool,
) -> Result<(Vec<String>, Vec<RegisteredSupervisor>, usize), String> {
    let store = store.lock().map_err(|_| "store lock poisoned")?;
    let mut workspaces = std::collections::BTreeSet::from([base_workspace.to_owned()]);
    let mut observed = Vec::new();
    let mut supervisors: std::collections::BTreeMap<u32, Vec<(String, String)>> = Default::default();
    let mut dispatched = 0;
    for run in store.runs().map_err(|error| error.to_string())? {
        if matches!(&run.status, RunStatus::Accepted | RunStatus::Running) {
            return Err(format!("Run is not terminal after Fx shutdown: {}", run.id));
        }
        workspaces.insert(run.workspace_id.clone());
        let detail = store.run_detail(&run.id).map_err(|error| error.to_string())?.ok_or("Run disappeared")?;
        // INVALID时也保留原collection/user_release/业务状态；绝不把用户解除当成OS收束。
        println!("measurement_approval_persistent_snapshot: run={} status={:?} tools={:?} approvals={:?} gap={:?}", run.id, run.status, detail.tool_calls, detail.approvals, run.trace_gap);
        if detail.model_requests.iter().flat_map(|request| &request.attempts).any(|attempt| attempt.state == AttemptState::InFlight) {
            return Err(format!("in-flight Attempt after Fx shutdown: {}", run.id));
        }
        for tool in &detail.tool_calls {
            if tool.command != FINITE_COMMAND {
                return Err(format!("tool command is outside the reviewed finite allowlist: {:?}", tool.command));
            }
            if !Path::new(&run.workspace_root).starts_with(project_root)
                || tool.workspace_root != run.workspace_root
                || tool.executor != "executionSupervisor"
            {
                return Err(format!("supervisor registration is outside this fixture's Run/Workspace: {}", tool.id));
            }
            match (tool.supervisor_pid, tool.grant.as_ref()) {
                (None, None) => {
                    // 未派发的Running仍只是业务事实；独立核对无派发/副作用，不要求改写成NotStarted。
                    if !no_dispatch_snapshot || tool.process_leader.is_some() || tool.collection.is_some() {
                        return Err(format!("missing independent no-dispatch/resource proof: {}", tool.id));
                    }
                }
                (Some(pid), Some(_)) if pid > 0 => {
                    if !matches!(tool.collection.as_ref(), Some(ProcessCollection::Collected { forced: false }))
                        || tool.process_leader.filter(|leader| *leader > 0).is_none()
                    {
                        return Err(format!("finite dispatched tool lacks unforced Collected proof: {} collection={:?}", tool.id, tool.collection));
                    }
                    dispatched += 1;
                    supervisors.entry(pid).or_default().push((run.id.clone(), tool.id.clone()));
                }
                _ => return Err(format!("inconsistent/nonpositive supervisor registration: {}", tool.id)),
            }
        }
        // Running/Unknown/NotStarted/Exited均按实际持久事实保存；业务状态不是无条件资源安全gate。
        observed.push(format!("run={} status={:?} tools={:?} approvals={:?} gap={:?}", run.id, run.status, detail.tool_calls, detail.approvals, run.trace_gap));
    }
    for workspace in workspaces {
        if !store.terminals(&workspace).map_err(|error| error.to_string())?.is_empty() {
            return Err("reviewed approval scenario unexpectedly created a Terminal".into());
        }
    }
    if !store.unended_terminal_leaders_for_test().is_empty() {
        return Err("reviewed approval scenario has an unended Terminal leader".into());
    }
    Ok((observed, supervisors.into_iter().map(|(pid, sources)| RegisteredSupervisor { pid, sources }).collect(), dispatched))
}

/// 只观察本次临时库/Workspace登记的正PID；共用5s预算，不枚举系统进程、不回收、不发信号。
async fn supervisors_not_live(registered: &[RegisteredSupervisor]) -> Result<Vec<String>, String> {
    let platform = durio_platform::current();
    let started = tokio::time::Instant::now();
    let deadline = started + Duration::from_secs(5);
    let mut done = std::collections::BTreeSet::new();
    let mut previous = std::collections::BTreeMap::new();
    let mut identities = std::collections::BTreeMap::new();
    let mut observations: std::collections::BTreeMap<u32, Vec<String>> = Default::default();
    loop {
        for entry in registered {
            if done.contains(&entry.pid) { continue; }
            let current = platform.running_process(entry.pid)
                .map_err(|error| format!("registered supervisor observation failed: pid={} {error}", entry.pid))?;
            if previous.get(&entry.pid) != Some(&current) {
                let line = format!("pid={} sources={:?} elapsed_ms={} process={current:?}", entry.pid, entry.sources, started.elapsed().as_millis());
                println!("measurement_approval_supervisor_observation: {line}");
                observations.entry(entry.pid).or_default().push(line);
                previous.insert(entry.pid, current);
            }
            match current {
                None => { done.insert(entry.pid); }
                Some(process) => {
                    if let Some(initial) = identities.insert(entry.pid, process.identity) {
                        if initial != process.identity {
                            return Err(format!("registered supervisor PID identity changed during read-only wait: {}", entry.pid));
                        }
                    }
                }
            }
        }
        if done.len() == registered.len() {
            return Ok(registered.iter().map(|entry| format!("pid={} sources={:?} not_live=true observations={:?}", entry.pid, entry.sources, observations.get(&entry.pid))).collect());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!("registered supervisor remains live after read-only5s: registered={registered:?} observations={observations:?}"));
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

pub(super) async fn run(scenario: Scenario) -> Facts {
    let mut fx = super::fx().await;
    let audit_data = std::mem::replace(&mut fx._data, tempfile::tempdir().expect("temporary audit placeholder"));
    let store = fx.store.clone();
    let events = fx.events.clone();
    let workspace = fx.workspace_id.clone();
    let project_root = fx.workspace.clone();
    let before = registered_fakes(audit_data.path());
    let observed = std::panic::AssertUnwindSafe(capture(&fx, scenario)).catch_unwind().await;
    // 完整正常shutdown/字段Drop，保留原Gateway/Supervisor/FakeUpstream OwnedChild策略。
    fx.shutdown().await;
    let proof: Result<Option<RunDetail>, String> = async {
        let no_dispatch_before = observed.as_ref().ok().is_some_and(|facts| facts.no_dispatch_snapshot);
        let (snapshots, registered_supervisors, dispatched) = resource_snapshot(&store, &workspace, &project_root, no_dispatch_before)?;
        let supervisor_exits = supervisors_not_live(&registered_supervisors).await?;
        let before = before?;
        let after = registered_fakes(audit_data.path())?;
        if after.iter().any(|(_, live)| *live) {
            return Err(format!("live registered fake after shutdown: {after:?}"));
        }
        let final_detail = match &observed {
            Ok(facts) => Some(store.lock().map_err(|_| "store lock poisoned")?
                .run_detail(&facts.run.id).map_err(|error| error.to_string())?.ok_or("Run disappeared")?),
            Err(_) => None,
        };
        let no_dispatch = match (&observed, &final_detail) {
            (Ok(facts), Some(detail)) => Some(facts.no_dispatch_snapshot && !detail.tool_calls.is_empty()
                && detail.tool_calls.iter().all(|tool| tool.supervisor_pid.is_none() && tool.grant.is_none())),
            _ => None,
        };
        if scenario.record_failure() && no_dispatch != Some(true) {
            return Err("record-failure path lacks independent no-dispatch/no-side-effect snapshot".into());
        }
        let provider_cancel_seen = match &observed {
            Ok(facts) => {
                println!("measurement_approval_source_frames: {}", facts.source_frames);
                println!("measurement_approval_before_shutdown_tool_states: {:?}", facts.tool_states_before_shutdown);
                Some(facts.provider_cancel_seen)
            }
            Err(_) => None,
        };
        if matches!(scenario, Scenario::ProviderStopped | Scenario::StaleRecordFailure) && provider_cancel_seen != Some(true) {
            return Err("expected real Provider cancellation frame is absent".into());
        }
        println!("measurement_approval_fixture_complete: after_fx_shutdown=true all_runs_terminal=true no_inflight_attempts=true no_terminals=true commands_allowlisted=true tool_states_observed=true dispatched_tool_count={dispatched} all_dispatched_collected_unforced=true registered_supervisors_not_live=true supervisor_wait_signal_count=0 supervisor_exits={supervisor_exits:?} no_dispatch_snapshot={no_dispatch:?} provider_cancel_seen={provider_cancel_seen:?} scenario={scenario:?} facts={snapshots:?} registered_before={before:?} registered_after={after:?} extra_pid_cleanup=false");
        Ok(final_detail)
    }.await;
    if let Err(error) = &proof {
        println!("measurement_approval_fixture_invalid: {error}");
    }
    let changed = events.lock().unwrap().iter().filter_map(|event| match event {
        UiEvent::RunChanged(change) => Some(change.run_id.clone()),
        _ => None,
    }).collect();
    drop(events);
    drop(store);
    drop(audit_data);
    match observed {
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(mut facts) => match proof {
            Ok(Some(detail)) => { facts.detail = detail; facts.changed_after_shutdown = changed; facts }
            Ok(None) => panic!("measurement_approval_fixture_invalid: missing final persistent Run snapshot"),
            Err(error) => panic!("measurement_approval_fixture_invalid: {error}"),
        },
    }
}
