//! 从同一核心库快照读取Run及其尚未结束的工具/模型尝试，不切换当前Workspace。
use durio_protocol::app::{
    AttemptState, AttemptView, QueueItemState, QueuedRunView, RunDetail, RunPause, RunStatus,
    RunSummary, ToolCallState, ToolCallView,
};
use durio_protocol::lifecycle::{QuitResource, QuitResourceKind, QuitResourceState};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{InstanceOwner, TerminalInstanceView, TerminalState, TerminalView};

use crate::store::CoreStore;

/// 本次捕获的对象与实际实例绑定；展示Job身份不改变停止/核对所用的instance身份。
pub(super) struct Targets {
    work: Vec<WorkTarget>,
    queued: Vec<QueuedTarget>,
    pub(super) terminals: Vec<TerminalTarget>,
    pub(super) problems: Vec<String>,
}

struct WorkTarget {
    run_id: String,
    resource: QuitResource,
}

struct QueuedTarget {
    queue_id: String,
    resource: QuitResource,
}

pub(super) struct TerminalTarget {
    pub(super) instance_id: String,
    pub(super) resource: QuitResource,
}

impl Targets {
    pub(super) fn into_resources(self) -> Vec<QuitResource> {
        self.work
            .into_iter()
            .map(|target| target.resource)
            .chain(self.queued.into_iter().map(|target| target.resource))
            .chain(self.terminals.into_iter().map(|target| target.resource))
            .collect()
    }

    pub(super) fn resources(&self) -> impl Iterator<Item = &QuitResource> {
        self.work
            .iter()
            .map(|target| &target.resource)
            .chain(self.queued.iter().map(|target| &target.resource))
            .chain(self.terminals.iter().map(|target| &target.resource))
    }

    pub(super) fn run_ids(&self) -> impl Iterator<Item = &str> {
        self.work
            .iter()
            .filter(|target| target.resource.kind == QuitResourceKind::Run)
            .map(|target| target.run_id.as_str())
    }

    pub(super) fn all_ended(&self) -> bool {
        self.resources()
            .all(|resource| resource.state == QuitResourceState::Ended)
    }
}

pub(super) fn targets(store: &CoreStore) -> Result<Targets, String> {
    let mut targets = Targets {
        work: work_targets(store)?,
        queued: queued_targets(store)?,
        terminals: Vec::new(),
        problems: Vec::new(),
    };
    for workspace in store
        .workspaces()
        .map_err(|error| format!("无法读取退出Workspace：{error}"))?
    {
        for record in store
            .terminals(&workspace.id)
            .map_err(|error| format!("无法读取退出终端：{error}"))?
        {
            if let Some(target) = terminal_target(&workspace.root_path, record.view) {
                targets.terminals.push(target);
            }
        }
    }
    Ok(targets)
}

fn terminal_target(root: &str, view: TerminalView) -> Option<TerminalTarget> {
    let (state, detail) = terminal_status(&view.instance)?;
    let instance_id = view.instance.instance_id;
    let (kind, id, label) = match view.instance.owner {
        InstanceOwner::Job { job_id, .. } => (
            QuitResourceKind::BackgroundJob,
            job_id,
            format!("后台作业：{}", view.command),
        ),
        _ => (
            QuitResourceKind::Terminal,
            instance_id.clone(),
            format!("终端：{}", view.command),
        ),
    };
    Some(TerminalTarget {
        instance_id,
        resource: QuitResource {
            kind,
            id,
            label,
            workspace_root: Some(root.to_owned()),
            state,
            detail,
        },
    })
}

type Observation = (QuitResourceState, String);

fn pending_detail(collection: &Option<ProcessCollection>) -> Option<&str> {
    match collection {
        Some(ProcessCollection::Pending { detail, .. }) => Some(detail),
        _ => None,
    }
}

fn terminal_status(instance: &TerminalInstanceView) -> Option<Observation> {
    let pending = pending_detail(&instance.collection);
    let released = instance
        .user_release
        .as_ref()
        .is_some_and(|release| release.applies);
    if instance.ended_at.is_some() && (pending.is_none() || released) {
        return None;
    }
    Some(if let Some(detail) = pending {
        (QuitResourceState::Unresolved, detail.to_owned())
    } else if instance.stop_requested_at.is_some() {
        (
            QuitResourceState::Stopping,
            "已请求停止，等待实际结局".into(),
        )
    } else if instance.suspended_at.is_some() {
        (
            QuitResourceState::Active,
            "进程组已挂起，确认退出后会请求停止并收束".into(),
        )
    } else {
        (
            QuitResourceState::Active,
            "仍在运行，确认退出后会请求停止".into(),
        )
    })
}

fn queued_targets(store: &CoreStore) -> Result<Vec<QueuedTarget>, String> {
    let items = store
        .list_active_queue(None)
        .map_err(|error| format!("无法读取退出排队项：{error}"))?;
    Ok(items
        .into_iter()
        .map(|item| {
            let queue_id = item.id.clone();
            QueuedTarget {
                queue_id,
                resource: queued_resource(item),
            }
        })
        .collect())
}

fn queued_resource(item: QueuedRunView) -> QuitResource {
    let (state, detail) = match item.state {
        QueueItemState::ReconcileNeeded => (
            QuitResourceState::Unresolved,
            item.wait_reason
                .unwrap_or_else(|| "排队项上次退出前交出状态未知，待核对".into()),
        ),
        _ => (
            QuitResourceState::Queued,
            item.wait_reason
                .unwrap_or_else(|| "排队中，确认退出时会直接取消、不会启动".into()),
        ),
    };
    let label = if item.input.trim().is_empty() {
        "排队中的任务".to_owned()
    } else {
        let trimmed = item.input.trim();
        let preview: String = trimmed.chars().take(48).collect();
        format!("排队：{preview}")
    };
    QuitResource {
        kind: QuitResourceKind::QueuedRun,
        id: item.id,
        label,
        workspace_root: Some(item.workspace_root),
        state,
        detail,
    }
}

fn work_targets(store: &CoreStore) -> Result<Vec<WorkTarget>, String> {
    let mut resources = Vec::new();
    for candidate in store
        .quit_work_runs()
        .map_err(|error| format!("无法读取退出Run：{error}"))?
    {
        let run = candidate.run;
        if matches!(run.status, RunStatus::Accepted | RunStatus::Running) {
            resources.push(capture(&run, run_resource(&run)));
        }
        resources.extend(
            candidate
                .tool_calls
                .into_iter()
                .filter(needed_tool)
                .map(|tool| capture(&run, tool_resource(&run, tool))),
        );
        resources.extend(
            candidate
                .attempts
                .into_iter()
                .filter(|(_, attempt)| {
                    matches!(
                        attempt.state,
                        AttemptState::InFlight | AttemptState::Unrecorded
                    )
                })
                .map(|(seq, attempt)| capture(&run, attempt_resource(&run, seq, attempt))),
        );
    }
    Ok(resources)
}

fn capture(run: &RunSummary, resource: QuitResource) -> WorkTarget {
    WorkTarget {
        run_id: run.id.clone(),
        resource,
    }
}

/// 仅刷新同一批捕获身份，不重新枚举或停止取消后新受理的对象。
pub(super) fn refresh_work(store: &CoreStore, targets: &mut Targets) -> Result<(), String> {
    for captured in &mut targets.work {
        let resource = &mut captured.resource;
        resource.state = QuitResourceState::Unresolved;
        resource.detail = "正在核对捕获对象的实际记录；结局尚未确认".into();
        let detail = store
            .run_detail(&captured.run_id)
            .map_err(|error| format!("无法刷新退出Run {}：{error}", captured.run_id))?
            .ok_or_else(|| format!("退出Run {} 的实际记录已不存在", captured.run_id))?;
        let (state, actual) = observe_work(&detail, resource)?;
        resource.state = state;
        resource.detail = actual;
    }
    for queued in &mut targets.queued {
        let resource = &mut queued.resource;
        let item = store
            .queue_item(&queued.queue_id)
            .map_err(|error| format!("无法刷新退出排队项 {}：{error}", queued.queue_id))?;
        let (state, detail) = match item {
            None => (QuitResourceState::Ended, "排队项已清理".into()),
            Some(view) => match view.state {
                QueueItemState::Cancelled => {
                    (QuitResourceState::Ended, "排队项已取消，不会启动".into())
                }
                QueueItemState::Dispatched => match view.run_id.as_deref() {
                    Some(run_id) => match store.run_detail(run_id) {
                        Ok(Some(detail)) => observe_run(&detail.run),
                        _ => (QuitResourceState::Ended, "关联 Run 已结束".into()),
                    },
                    None => (QuitResourceState::Ended, "排队项已结束".into()),
                },
                QueueItemState::ReconcileNeeded => (
                    QuitResourceState::Unresolved,
                    view.wait_reason
                        .unwrap_or_else(|| "排队项上次交出状态未知，待核对".into()),
                ),
                QueueItemState::Queued | QueueItemState::Claiming | QueueItemState::Starting => (
                    QuitResourceState::Queued,
                    view.wait_reason.unwrap_or_else(|| "等待退出取消".into()),
                ),
            },
        };
        resource.state = state;
        resource.detail = detail;
    }
    Ok(())
}

fn observe_work(detail: &RunDetail, resource: &QuitResource) -> Result<Observation, String> {
    let missing = |kind| format!("退出{kind} {} 的实际记录已不存在", resource.id);
    match resource.kind {
        QuitResourceKind::Run => Ok(observe_run(&detail.run)),
        QuitResourceKind::ToolCall => detail
            .tool_calls
            .iter()
            .find(|tool| tool.id == resource.id)
            .map(|tool| observe_tool(&detail.run, tool))
            .ok_or_else(|| missing("工具")),
        QuitResourceKind::ModelAttempt => detail
            .model_requests
            .iter()
            .flat_map(|request| &request.attempts)
            .find(|attempt| attempt.id == resource.id)
            .map(|attempt| observe_attempt(&detail.run, attempt))
            .ok_or_else(|| missing("模型尝试")),
        _ => Err(format!("退出对象 {} 的捕获类型与工作记录不符", resource.id)),
    }
}

fn observe_run(run: &RunSummary) -> Observation {
    if !matches!(run.status, RunStatus::Accepted | RunStatus::Running) && run.ended_at.is_some() {
        (QuitResourceState::Ended, "Run实际终态已登记".into())
    } else {
        let state = current_state(run);
        let detail = match state {
            QuitResourceState::Paused => "Run 已暂停，等待协调停止",
            _ => "仍在等待Run实际结束",
        };
        (state, detail.into())
    }
}

fn observe_tool(run: &RunSummary, tool: &ToolCallView) -> Observation {
    let pending = pending_detail(&tool.collection);
    let finished = matches!(
        (&tool.state, &tool.collection),
        (ToolCallState::NotStarted { .. }, _)
            | (
                ToolCallState::Exited { .. },
                Some(ProcessCollection::Collected { .. })
            )
    );
    if tool.ended_at.is_some() && pending.is_none() && finished {
        (
            QuitResourceState::Ended,
            "工具实际结局与收束结果已登记".into(),
        )
    } else {
        (
            tool_state(run, tool),
            pending
                .unwrap_or("仍在等待工具实际结局与收束记录")
                .to_owned(),
        )
    }
}

const WAITING_FOR_MODEL: &str = "仍在等待实际模型结果与响应记录；Run停止不等于请求已完成";

fn observe_attempt(run: &RunSummary, attempt: &AttemptView) -> Observation {
    if !matches!(
        attempt.state,
        AttemptState::InFlight | AttemptState::Unrecorded
    ) && attempt.ended_at.is_some()
        && attempt.has_response_record
    {
        (
            QuitResourceState::Ended,
            "模型尝试的实际结局与响应记录已保存".into(),
        )
    } else {
        (attempt_state(run, attempt), WAITING_FOR_MODEL.into())
    }
}

pub(super) fn refresh_terminals(store: &CoreStore, targets: &mut Targets) -> Result<(), String> {
    for captured in &mut targets.terminals {
        let id = &captured.instance_id;
        let instance = store
            .terminal_instance(id)
            .map_err(|error| format!("无法读取退出实例 {id}：{error}"))?
            .ok_or_else(|| format!("退出实例 {id} 的记录已不存在，结局未确认"))?
            .view
            .instance;
        (captured.resource.state, captured.resource.detail) = observe_terminal(&instance);
    }
    Ok(())
}

fn observe_terminal(instance: &TerminalInstanceView) -> Observation {
    let settled = instance.ended_at.is_some()
        && (matches!(
            instance.collection,
            Some(ProcessCollection::Collected { .. })
        ) || matches!(instance.state, TerminalState::StartFailed { .. }));
    if settled {
        (
            QuitResourceState::Ended,
            "实例实际结局与收束结果已登记".into(),
        )
    } else {
        (
            QuitResourceState::Unresolved,
            pending_detail(&instance.collection)
                .unwrap_or("已请求停止，仍在等待实际结局与收束记录")
                .to_owned(),
        )
    }
}

fn run_resource(run: &RunSummary) -> QuitResource {
    let state = current_state(run);
    let detail = if run.stop_request.is_some() {
        "已请求停止，等待 Run 实际终态与记录落盘".into()
    } else {
        match run.pause.as_deref() {
            Some(RunPause::Paused {
                lease_hold_reason: Some(reason),
                ..
            }) => format!("Run 已暂停（写入归属保留：{reason}）；确认退出后会协调停止"),
            Some(RunPause::Paused {
                lease_released_at: Some(_),
                ..
            }) => "Run 已暂停（已释放写入归属）；确认退出后会协调停止".into(),
            Some(RunPause::Paused { .. }) => "Run 已暂停；确认退出后会协调停止".into(),
            Some(RunPause::Pausing { .. }) => "Run 正在暂停；确认退出后会协调停止".into(),
            None => "Run 尚未结束；停止请求与实际结局分别保留".into(),
        }
    };
    QuitResource {
        kind: QuitResourceKind::Run,
        id: run.id.clone(),
        label: format!("Run {}", run.id),
        workspace_root: Some(run.workspace_root.clone()),
        state,
        detail,
    }
}

fn tool_resource(run: &RunSummary, tool: ToolCallView) -> QuitResource {
    let state = tool_state(run, &tool);
    let detail = pending_detail(&tool.collection)
        .unwrap_or("工具调用已登记，仍在等待实际执行结果")
        .to_owned();
    QuitResource {
        kind: QuitResourceKind::ToolCall,
        id: tool.id,
        label: format!("工具：{}", tool.command),
        workspace_root: Some(tool.workspace_root),
        state,
        detail,
    }
}

fn needed_tool(tool: &ToolCallView) -> bool {
    !tool
        .user_release
        .as_ref()
        .is_some_and(|release| release.applies)
        && (matches!(tool.state, ToolCallState::Running)
            || matches!(tool.collection, Some(ProcessCollection::Pending { .. })))
}

fn tool_state(run: &RunSummary, tool: &ToolCallView) -> QuitResourceState {
    if matches!(tool.collection, Some(ProcessCollection::Pending { .. })) {
        QuitResourceState::Unresolved
    } else if tool.host_stop.is_some() || tool.stop_requested {
        QuitResourceState::Stopping
    } else {
        current_state(run)
    }
}

fn attempt_resource(run: &RunSummary, seq: i64, attempt: AttemptView) -> QuitResource {
    let state = attempt_state(run, &attempt);
    let detail = if attempt.state == AttemptState::Unrecorded {
        attempt
            .error
            .unwrap_or_else(|| "模型尝试的实际结果未记录，仍需核对".into())
    } else {
        WAITING_FOR_MODEL.into()
    };
    QuitResource {
        kind: QuitResourceKind::ModelAttempt,
        id: attempt.id,
        label: format!("模型请求 {seq}，第 {} 次尝试", attempt.attempt_no),
        workspace_root: Some(run.workspace_root.clone()),
        state,
        detail,
    }
}

fn attempt_state(run: &RunSummary, attempt: &AttemptView) -> QuitResourceState {
    if attempt.state == AttemptState::Unrecorded {
        QuitResourceState::Unresolved
    } else {
        current_state(run)
    }
}

fn current_state(run: &RunSummary) -> QuitResourceState {
    if !matches!(run.status, RunStatus::Accepted | RunStatus::Running) {
        QuitResourceState::Unresolved
    } else if run.stop_request.is_some() {
        QuitResourceState::Stopping
    } else if matches!(run.pause.as_deref(), Some(RunPause::Paused { .. })) {
        QuitResourceState::Paused
    } else {
        QuitResourceState::Active
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use durio_protocol::app::{AttemptState, AttemptUsage, RunStatus};
    use durio_protocol::lifecycle::{QuitResourceKind, QuitResourceState};
    use durio_protocol::supervisor::{ExecutionGrant, ProcessCollection};

    use super::*;
    use crate::blob_store::BlobStore;
    use crate::data_area::AppDataArea;
    use crate::store::{
        AttemptEnd, CoreStore, NewInstance, NewJob, NewRun, NewSession, NewToolCall, TerminalEnd,
        ToolCallEnd, ToolEnd,
    };

    struct Fx {
        _data: tempfile::TempDir,
        _project: tempfile::TempDir,
        store: CoreStore,
        blobs: BlobStore,
        workspace_id: String,
        workspace_root: String,
    }

    fn fx() -> Fx {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let mut store = CoreStore::open(area.clone()).unwrap().0;
        let ws = store
            .register_workspace(project.path().to_str().unwrap())
            .unwrap();
        Fx {
            _data: data,
            _project: project,
            store,
            blobs: BlobStore::new(area),
            workspace_id: ws.id,
            workspace_root: ws.root_path,
        }
    }

    fn binding(run_id: &str) -> durio_protocol::app::ProviderBinding {
        durio_protocol::app::ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            service_id: None,
            model_service: "fake-upstream (test)".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
            credential_source: None,
            model_source: None,
            parameters: None,
        }
    }

    fn accept(fx: &mut Fx, run_id: &str) {
        let workspace_id = fx.workspace_id.clone();
        fx.store
            .accept_run(NewRun {
                run_id,
                workspace_id: &workspace_id,
                input: "hello",
                binding: &binding(run_id),
            })
            .unwrap();
    }

    fn register_call(fx: &mut Fx, run_id: &str, call_suffix: &str) -> String {
        let req = fx.blobs.put(b"req", "application/json").unwrap();
        let resp = fx.blobs.put(b"resp", "application/json").unwrap();
        let ids = fx
            .store
            .begin_attempt(run_id, "POST", "/responses", &req, &[])
            .unwrap();
        let model_call_id = format!("call-{call_suffix}");
        fx.store
            .finish_attempt(
                &ids.attempt_id,
                &AttemptEnd {
                    state: AttemptState::Completed,
                    http_status: Some(200),
                    usage: &AttemptUsage::default(),
                    error: None,
                    response: Some(&resp),
                    proposed_calls: std::slice::from_ref(&model_call_id),
                },
            )
            .unwrap();
        fx.store
            .register_tool_call(&NewToolCall {
                run_id,
                provider_call_id: &format!("prov-{call_suffix}"),
                model_call_id: &model_call_id,
                tool: "bash",
                command: &format!("cmd-{call_suffix}"),
                workspace_root: &fx.workspace_root,
                executor: "executionSupervisor",
                proposed_by: &ids.model_request_id,
            })
            .unwrap()
    }

    fn empty_grant(root: &str) -> ExecutionGrant {
        ExecutionGrant {
            read_write: vec![root.to_owned()],
            read_only: vec![],
            home: "/Users/synthetic".into(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        }
    }

    /// 票 138：已完全结束的 Run（含已完成工具与尝试）在退出扫描时不得逐个读取 `run_detail`；
    /// 即使大量已结束 Run 的详情列（如 `model_parameters`）损坏，只要它们没有未了结工作，退出目标
    /// 只会精准捕获真正活动或未了结的 Run、命令、模型尝试、开发服务器与后台作业。
    #[test]
    fn quit_targets_skips_ended_runs_without_scanning_their_details_and_keeps_all_active_work() {
        let mut fx = fx();

        // 1. 一批已完全结束的 Run（含已结束且已收束的 ToolCall 与已完成 Attempt），并破坏只有
        //    `run_detail` 才会解析的 `model_parameters` JSON：逐个读详情会立刻报错。
        for i in 0..200 {
            let run_id = format!("ended-{i:03}");
            accept(&mut fx, &run_id);
            if i < 3 {
                let call = register_call(&mut fx, &run_id, &format!("done-{i}"));
                let out = fx.blobs.put(b"ok", "text/plain").unwrap();
                fx.store
                    .finish_tool_call(
                        &call,
                        &ToolCallEnd {
                            git_effects: None,
                            state: &ToolEnd::Exited {
                                exit_code: 0,
                                signal: None,
                            },
                            output: Some(&out),
                            stop_requested: false,
                            host_stop: None,
                            process: Some((None, &ProcessCollection::Collected { forced: false })),
                        },
                    )
                    .unwrap();
            }
            fx.store
                .finish_run(&run_id, &RunStatus::Completed, Some("done"))
                .unwrap();
        }
        fx.store.inject_failure_for_test(
            "UPDATE run SET model_parameters = '{not-json' WHERE id LIKE 'ended-%';",
        );

        // 2. 已结束 Run + 已由用户确认解除占用的 pending ToolCall：不应进入退出目标，也不得扫详情。
        accept(&mut fx, "ended-released");
        let released_call = register_call(&mut fx, "ended-released", "released");
        fx.store
            .mark_tool_handed_over(&released_call, true)
            .unwrap();
        fx.store.reconcile_last_run("synthetic lost").unwrap();
        let recovery = fx
            .store
            .process_recoveries("ended-released")
            .unwrap()
            .into_iter()
            .find(|p| {
                matches!(
                    &p.target,
                    durio_protocol::recovery::RecoveryTarget::ToolCall { tool_call_id }
                        if tool_call_id == &released_call
                )
            })
            .unwrap();
        fx.store
            .confirm_process_release(
                &durio_protocol::recovery::ConfirmProcessRelease {
                    recovery_id: recovery.id,
                    run_id: recovery.run_id,
                    target: recovery.target,
                    processes_stopped: true,
                    note: "verified stopped".into(),
                },
                |_| unreachable!("no open batch on ended-released"),
            )
            .unwrap();
        fx.store.inject_failure_for_test(
            "UPDATE run SET model_parameters = '{not-json' WHERE id = 'ended-released';",
        );

        // 3. 仍活动或未了结的各类工作对象（票 73 全部语义）：
        // 3a. Accepted / Running（含已请求停止）
        accept(&mut fx, "active-accepted");
        accept(&mut fx, "active-stopping");
        fx.store.mark_run_running("active-stopping").unwrap();
        fx.store
            .request_run_stop("active-stopping", "user stop")
            .unwrap();

        // 3b. 已结束 Run 上仍在执行的 ToolCall
        accept(&mut fx, "ended-running-tool");
        let running_tool = register_call(&mut fx, "ended-running-tool", "still-running");
        fx.store
            .finish_run(
                "ended-running-tool",
                &RunStatus::Aborted {
                    detail: "stopped".into(),
                },
                None,
            )
            .unwrap();

        // 3c. 已结束 Run 上收束未确认且未解除的 ToolCall
        accept(&mut fx, "ended-pending-tool");
        let pending_tool = register_call(&mut fx, "ended-pending-tool", "pending");
        let out = fx.blobs.put(b"out", "text/plain").unwrap();
        fx.store
            .finish_tool_call(
                &pending_tool,
                &ToolCallEnd {
                    git_effects: None,
                    state: &ToolEnd::Exited {
                        exit_code: 0,
                        signal: None,
                    },
                    output: Some(&out),
                    stop_requested: false,
                    host_stop: None,
                    process: Some((
                        Some(42),
                        &ProcessCollection::Pending {
                            running: vec![42],
                            detail: "still alive".into(),
                        },
                    )),
                },
            )
            .unwrap();
        fx.store
            .finish_run("ended-pending-tool", &RunStatus::Completed, None)
            .unwrap();

        // 3d. 已结束 Run 上进行中的 Attempt，以及重启后遗留的 Unrecorded Attempt
        accept(&mut fx, "ended-inflight-attempt");
        let req = fx.blobs.put(b"req2", "application/json").unwrap();
        let inflight = fx
            .store
            .begin_attempt("ended-inflight-attempt", "POST", "/responses", &req, &[])
            .unwrap();
        fx.store
            .finish_run(
                "ended-inflight-attempt",
                &RunStatus::Aborted {
                    detail: "stopped".into(),
                },
                None,
            )
            .unwrap();

        accept(&mut fx, "ended-unrecorded-attempt");
        let unrecorded = fx
            .store
            .begin_attempt("ended-unrecorded-attempt", "POST", "/responses", &req, &[])
            .unwrap();
        fx.store.abandon_attempts_left_by_last_run().unwrap();
        fx.store
            .finish_run("ended-unrecorded-attempt", &RunStatus::Completed, None)
            .unwrap();

        // 3e. 活动终端（dev server）与后台作业（BackgroundJob），以及已结束终端（不应出现）
        let grant = empty_grant(&fx.workspace_root);
        fx.store
            .begin_terminal(
                &NewSession {
                    id: "sess-done",
                    workspace_id: &fx.workspace_id,
                    command: "echo done",
                    pty: false,
                    service_port: None,
                },
                &NewInstance {
                    id: "inst-done",
                    session_id: "sess-done",
                    grant: &grant,
                    access: &[],
                    run_id: None,
                },
            )
            .unwrap();
        fx.store
            .end_terminal_instance(
                "inst-done",
                &TerminalEnd::Exited(None),
                Some(&ProcessCollection::Collected { forced: false }),
            )
            .unwrap();

        fx.store
            .begin_terminal(
                &NewSession {
                    id: "sess-srv",
                    workspace_id: &fx.workspace_id,
                    command: "npm run dev",
                    pty: false,
                    service_port: Some(5173),
                },
                &NewInstance {
                    id: "inst-srv",
                    session_id: "sess-srv",
                    grant: &grant,
                    access: &[],
                    run_id: Some("ended-000"),
                },
            )
            .unwrap();
        fx.store
            .begin_terminal(
                &NewSession {
                    id: "sess-job",
                    workspace_id: &fx.workspace_id,
                    command: "node worker.js",
                    pty: false,
                    service_port: Some(5174),
                },
                &NewInstance {
                    id: "inst-job",
                    session_id: "sess-job",
                    grant: &grant,
                    access: &[],
                    run_id: Some("ended-000"),
                },
            )
            .unwrap();
        let ws_id = fx.workspace_id.clone();
        fx.store
            .hand_over_instance(&NewJob {
                id: "job-1",
                grant_id: "grant-job-1",
                instance_id: "inst-job",
                source_run_id: Some("ended-000"),
                workspace_id: &ws_id,
                command_json: r#"{"kind":"shell","script":"node worker.js"}"#,
                cwd: "/w",
                grant: &grant,
                access: &[],
                write_scope_json: "{}",
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();

        let captured = targets(&fx.store).expect("ended runs must not be scanned via run_detail");
        let work: Vec<(QuitResourceKind, String, QuitResourceState)> = captured
            .work
            .iter()
            .map(|t| (t.resource.kind, t.resource.id.clone(), t.resource.state))
            .collect();
        let mut terminals: Vec<(QuitResourceKind, String, QuitResourceState)> = captured
            .terminals
            .iter()
            .map(|t| (t.resource.kind, t.resource.id.clone(), t.resource.state))
            .collect();
        terminals.sort_by(|a, b| a.1.cmp(&b.1));

        assert_eq!(
            work,
            vec![
                (
                    QuitResourceKind::ModelAttempt,
                    unrecorded.attempt_id,
                    QuitResourceState::Unresolved
                ),
                (
                    QuitResourceKind::ModelAttempt,
                    inflight.attempt_id,
                    QuitResourceState::Unresolved
                ),
                (
                    QuitResourceKind::ToolCall,
                    pending_tool,
                    QuitResourceState::Unresolved
                ),
                (
                    QuitResourceKind::ToolCall,
                    running_tool,
                    QuitResourceState::Unresolved
                ),
                (
                    QuitResourceKind::Run,
                    "active-stopping".into(),
                    QuitResourceState::Stopping
                ),
                (
                    QuitResourceKind::Run,
                    "active-accepted".into(),
                    QuitResourceState::Active
                ),
            ]
        );
        assert_eq!(
            terminals,
            vec![
                (
                    QuitResourceKind::Terminal,
                    "inst-srv".into(),
                    QuitResourceState::Active
                ),
                (
                    QuitResourceKind::BackgroundJob,
                    "job-1".into(),
                    QuitResourceState::Active
                ),
            ]
        );
    }

    #[test]
    fn quit_targets_returns_empty_for_only_ended_runs_without_reading_their_details() {
        let mut fx = fx();
        for i in 0..500 {
            let run_id = format!("done-{i:04}");
            accept(&mut fx, &run_id);
            fx.store
                .finish_run(&run_id, &RunStatus::Completed, Some("ok"))
                .unwrap();
        }
        fx.store.inject_failure_for_test(
            "UPDATE run SET model_parameters = '{corrupt' WHERE id LIKE 'done-%';",
        );

        let captured = targets(&fx.store).expect("all-ended store skips run_detail completely");
        assert!(captured.into_resources().is_empty());
    }

    #[test]
    fn a_paused_run_is_distinguished_from_an_active_run_in_quit_targets() {
        let mut fx = fx();
        accept(&mut fx, "run-running");
        fx.store.mark_run_running("run-running").unwrap();
        accept(&mut fx, "run-paused");
        fx.store.mark_run_running("run-paused").unwrap();
        let pause_id = fx
            .store
            .begin_pause(
                "run-paused",
                &crate::store::CommandReceipt {
                    scope: "pauseRun",
                    key: "k-quit-pause",
                    content_sha256: "run-paused",
                },
            )
            .unwrap();
        fx.store.mark_paused(&pause_id).unwrap();

        let captured = targets(&fx.store).unwrap();
        let resources = captured.into_resources();
        let running = resources
            .iter()
            .find(|r| r.kind == QuitResourceKind::Run && r.id == "run-running")
            .expect("running run is captured as quit target");
        let paused = resources
            .iter()
            .find(|r| r.kind == QuitResourceKind::Run && r.id == "run-paused")
            .expect("paused run is captured as quit target");
        assert_eq!(running.state, QuitResourceState::Active);
        assert_eq!(paused.state, QuitResourceState::Paused);
        assert!(
            paused.detail.contains("已暂停"),
            "QuitPanel must distinguish paused runs from running runs: {paused:?}"
        );
    }
}
