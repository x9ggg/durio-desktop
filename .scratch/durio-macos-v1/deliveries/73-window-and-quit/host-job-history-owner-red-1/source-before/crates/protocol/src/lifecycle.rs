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
