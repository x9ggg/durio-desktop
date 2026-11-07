//! 从同一核心库快照读取Run及其尚未结束的工具/模型尝试，不切换当前Workspace。
use durio_protocol::app::{
    AttemptState, AttemptView, RunDetail, RunStatus, RunSummary, ToolCallState, ToolCallView,
};
use durio_protocol::lifecycle::{QuitResource, QuitResourceKind, QuitResourceState};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{InstanceOwner, TerminalInstanceView, TerminalState, TerminalView};

use crate::store::CoreStore;

/// 本次捕获的对象与实际实例绑定；展示Job身份不改变停止/核对所用的instance身份。
pub(super) struct Targets {
    work: Vec<WorkTarget>,
    pub(super) terminals: Vec<TerminalTarget>,
    pub(super) problems: Vec<String>,
}

struct WorkTarget {
    run_id: String,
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
            .chain(self.terminals.into_iter().map(|target| target.resource))
            .collect()
    }

    pub(super) fn resources(&self) -> impl Iterator<Item = &QuitResource> {
        self.work
            .iter()
            .map(|target| &target.resource)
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
    } else {
        (
            QuitResourceState::Active,
            "仍在运行，确认退出后会请求停止".into(),
        )
    })
}

fn work_targets(store: &CoreStore) -> Result<Vec<WorkTarget>, String> {
    let mut resources = Vec::new();
    for run in store
        .runs()
        .map_err(|error| format!("无法读取退出Run：{error}"))?
    {
        if matches!(run.status, RunStatus::Accepted | RunStatus::Running) {
            resources.push(capture(&run, run_resource(&run)));
        }
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| format!("无法读取退出Run {} 的实际记录：{error}", run.id))?
            .ok_or_else(|| format!("退出Run {} 的实际记录已不存在", run.id))?;
        resources.extend(
            detail
                .tool_calls
                .into_iter()
                .filter(needed_tool)
                .map(|tool| capture(&run, tool_resource(&run, tool))),
        );
        for request in detail.model_requests {
            resources.extend(
                request
                    .attempts
                    .into_iter()
                    .filter(|attempt| {
                        matches!(
                            attempt.state,
                            AttemptState::InFlight | AttemptState::Unrecorded
                        )
                    })
                    .map(|attempt| capture(&run, attempt_resource(&run, request.seq, attempt))),
            );
        }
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
        (current_state(run), "仍在等待Run实际结束".into())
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
    QuitResource {
        kind: QuitResourceKind::Run,
        id: run.id.clone(),
        label: format!("Run {}", run.id),
        workspace_root: Some(run.workspace_root.clone()),
        state: current_state(run),
        detail: "Run尚未结束；停止请求与实际结局分别保留".into(),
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
    } else {
        QuitResourceState::Active
    }
}
