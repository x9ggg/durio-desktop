//! 用户在 Git 面板明确发起的写操作；与 ToolCall 期间观察到的 Git 效果分开。
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::git::GitCapture;
use crate::supervisor::{ExecExit, OutputStream, ProcessCollection};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitPanelAction {
    Init,
    Stage { path: String },
    Unstage { path: String },
    Discard { path: String, confirmation: String },
    Commit { message: String },
}

/// 只读预览：确认只适用于这次读到的磁盘与 index 版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitDiscardPreview {
    pub path: String,
    pub effect: GitDiscardEffect,
    pub confirmation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitDiscardEffect {
    RestoreIndex,
    DeleteFile { renamed_from: Option<String> },
}

/// 意图先持久化；结果尚未记下时保持 None，不能冒充成功或无变化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitPanelRecord {
    pub id: String,
    pub workspace_id: String,
    pub action: GitPanelAction,
    #[ts(type = "number")]
    pub started_at: i64,
    pub before: Option<GitCapture>,
    pub result: Option<GitPanelResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitPanelResult {
    #[ts(type = "number")]
    pub ended_at: i64,
    pub execution: GitPanelExecution,
    pub output: Vec<GitPanelOutput>,
    pub after: GitPanelPosition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitPanelExecution {
    Finished {
        exit: Option<ExecExit>,
        collection: ProcessCollection,
    },
    NotStarted {
        detail: String,
    },
    Uncertain {
        detail: String,
        collection: ProcessCollection,
    },
}

/// 监督器原始输出字节，按宿主收到的顺序；UTF-8 解码只在呈现时进行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitPanelOutput {
    pub stream: OutputStream,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitPanelPosition {
    Known { position: Option<GitCapture> },
    Unavailable { detail: String },
}
