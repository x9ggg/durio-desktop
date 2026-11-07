//! 票 72-A：用户针对身份无法核实的宿主遗留对象解除写入占用。只在 app/UI 边界使用，不发往执行控制通道。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::supervisor::ProcessCollection;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RecoveryTarget {
    ToolCall {
        tool_call_id: String,
    },
    Instance {
        session_id: String,
        instance_id: String,
    },
}

/// 用户的说明与裁定时刻；不是 OS 核对或命令执行结果。`applies` 表示对象仍与确认时相同。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UserProcessRelease {
    #[ts(type = "number")]
    pub confirmed_at: i64,
    pub note: String,
    pub applies: bool,
}

/// 原宿主遗留对象的持久快照。原 collection 保留，用户裁定单列；可用性由当前宿主重新核对。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRecovery {
    pub id: String,
    pub run_id: String,
    pub target: RecoveryTarget,
    pub command: String,
    pub workspace_root: String,
    pub process_leader: Option<u32>,
    #[ts(type = "number | null")]
    pub process_started: Option<i64>,
    pub collection: ProcessCollection,
    #[ts(type = "number")]
    pub recorded_at: i64,
    pub can_confirm: bool,
    pub release: Option<UserProcessRelease>,
}

/// 必须针对展示过的具体恢复身份、Run 与原实例，并明确确认停止和填写说明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmProcessRelease {
    pub recovery_id: String,
    pub run_id: String,
    pub target: RecoveryTarget,
    pub processes_stopped: bool,
    pub note: String,
}
