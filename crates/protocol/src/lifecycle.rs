//! 73：应用退出协调的 UI 投影。控制意图、逻辑执行与实际资源结果分别展示。
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const EVENT_QUIT_CHANGED: &str = "quit-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QuitPhase {
    Idle,
    Review,
    Stopping,
    Pending,
    Ready,
    Committing,
    Exiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QuitResourceKind {
    Run,
    QueuedRun,
    ToolCall,
    ModelAttempt,
    Terminal,
    BackgroundJob,
    Gateway,
    Supervisor,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QuitResourceState {
    Active,
    Queued,
    Paused,
    Stopping,
    Ended,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QuitResource {
    pub kind: QuitResourceKind,
    pub id: String,
    pub label: String,
    pub workspace_root: Option<String>,
    pub state: QuitResourceState,
    pub detail: String,
}

/// 用户只在本轮退出确定结束时放弃的缓冲，由其 Workspace 与真实目标共同标识。
/// `revision` 为编辑器最后确认已持久的修订；None 表示它没有这份草稿。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QuitDiscard {
    pub workspace_id: String,
    pub target: String,
    #[ts(type = "number | null")]
    pub revision: Option<i64>,
}

/// id 只属于本次退出；所有确认与取消都必须匹配，旧请求不能作用于下一次退出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QuitView {
    #[ts(type = "number")]
    pub revision: u64,
    pub id: Option<String>,
    pub phase: QuitPhase,
    pub resources: Vec<QuitResource>,
    pub problems: Vec<String>,
}
