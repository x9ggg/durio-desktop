//! 从同一核心库快照读取Run及其尚未结束的工具/模型尝试，不切换当前Workspace。
use durio_protocol::app::{
    AttemptState, AttemptView, RunStatus, RunSummary, ToolCallState, ToolCallView,
};
use durio_protocol::lifecycle::{QuitResource, QuitResourceKind, QuitResourceState};

use crate::store::CoreStore;

pub(super) fn run_resources(store: &CoreStore) -> Result<Vec<QuitResource>, String> {
    let mut resources = Vec::new();
    for run in store
        .runs()
        .map_err(|error| format!("无法读取退出Run：{error}"))?
    {
        if matches!(run.status, RunStatus::Accepted | RunStatus::Running) {
            resources.push(run_resource(&run));
        }
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| format!("无法读取退出Run {} 的实际记录：{error}", run.id))?
            .ok_or_else(|| format!("退出Run {} 的实际记录已不存在", run.id))?;
        resources.extend(
            detail
                .tool_calls
                .into_iter()
                .filter(|tool| matches!(tool.state, ToolCallState::Running))
                .map(|tool| tool_resource(&run, tool)),
        );
        for request in detail.model_requests {
            resources.extend(
                request
                    .attempts
                    .into_iter()
                    .filter(|attempt| attempt.state == AttemptState::InFlight)
                    .map(|attempt| attempt_resource(&run, request.seq, attempt)),
            );
        }
    }
    Ok(resources)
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
    QuitResource {
        kind: QuitResourceKind::ToolCall,
        id: tool.id,
        label: format!("工具：{}", tool.command),
        workspace_root: Some(tool.workspace_root),
        state: if tool.host_stop.is_some() || tool.stop_requested {
            QuitResourceState::Stopping
        } else {
            current_state(run)
        },
        detail: "工具调用已登记，仍在等待实际执行结果".into(),
    }
}

fn attempt_resource(run: &RunSummary, seq: i64, attempt: AttemptView) -> QuitResource {
    QuitResource {
        kind: QuitResourceKind::ModelAttempt,
        id: attempt.id,
        label: format!("模型请求 {seq}，第 {} 次尝试", attempt.attempt_no),
        workspace_root: Some(run.workspace_root.clone()),
        state: current_state(run),
        detail: "仍在等待实际模型结果与响应记录；Run停止不等于请求已完成".into(),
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
