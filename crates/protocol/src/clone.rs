//! 票 159：系统 `git clone` 克隆仓库的协议类型（宿主 Tauri 命令与流式进度事件）。
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::app::{AddWorkspace, NotOpenedReason, OpenWorkspace};

/// 克隆仓库流式脱敏进度与状态变化事件（宿主 -> UI）。
pub const EVENT_CLONE_PROGRESS: &str = "clone-progress";

/// 克隆完成后的落位模式：打开为新项目（默认）或加入当前未归档项目作为工作目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClonePlacement {
    NewProject,
    AddToProject { project_id: String },
}

/// 克隆操作在核心库 `clone_operation` 表中的持久化状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CloneStatus {
    Pending,
    Cloning,
    Published,
    Registered,
    Cancelled,
    Failed,
    Unknown,
}

/// 发起系统 `git clone` 的请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CloneRequest {
    pub url: String,
    pub parent_dir: String,
    pub folder_name: String,
    pub placement: ClonePlacement,
}

/// 克隆前被宿主边界拒绝的原因（零磁盘副作用、未写意图或未派生子进程）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CloneRefusal {
    GitUnavailable {
        detail: String,
    },
    InvalidUrl {
        detail: String,
    },
    EmbeddedCredentials {
        detail: String,
    },
    DisallowedProtocol {
        detail: String,
    },
    ProtectedSourcePath {
        detail: String,
    },
    InvalidFolderName {
        detail: String,
    },
    InvalidParentDir {
        reason: NotOpenedReason,
    },
    ProtectedTargetPath {
        reason: NotOpenedReason,
    },
    TargetNotEmpty {
        path: String,
    },
    TargetNotDirectory {
        path: String,
    },
    TargetAlreadyInFlight {
        path: String,
    },
    ProjectNotFound {
        project_id: String,
    },
    ProjectArchived {
        project_id: String,
        project_name: String,
    },
    Store {
        detail: String,
    },
    ShuttingDown {
        detail: String,
    },
}

/// 一次持久化的克隆操作视图（来自核心库 `clone_operation`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CloneOperationView {
    pub id: String,
    pub source_url: String,
    pub parent_dir: String,
    pub folder_name: String,
    pub staging_dir: String,
    pub target_path: String,
    pub placement: ClonePlacement,
    pub status: CloneStatus,
    #[ts(type = "number")]
    pub started_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    pub detail: Option<String>,
    /// 失败、取消或崩溃恢复后独占暂存目录仍留在磁盘（未盲删）时为 true。
    pub staging_retained: bool,
    /// 登记完成后归属的 Project ID（或 `addToProject` 指定的目标项目 ID）。
    pub project_id: Option<String>,
    /// 登记完成后归属的 Workspace ID。
    pub workspace_id: Option<String>,
}

/// `start_clone` 命令结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StartCloneOutcome {
    Started { operation: Box<CloneOperationView> },
    Refused { reason: CloneRefusal },
}

/// 克隆成功发布至最终目录后的登记结果（打开为新项目或加入已有项目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CloneRegistration {
    OpenedProject { outcome: Box<OpenWorkspace> },
    AddedWorkspace { outcome: Box<AddWorkspace> },
    Failed { detail: String },
}

/// 克隆流式进度与状态推进事件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CloneProgressEvent {
    pub operation_id: String,
    pub status: CloneStatus,
    /// 新增的已跨块脱敏 stderr 进度文本片段。
    pub chunk: Option<String>,
    /// 阶段变化或终态时携带最新持久记录视图。
    pub operation: Option<CloneOperationView>,
    /// 发布后登记结果（成功登记或登记失败但磁盘仓库已保留）。
    pub registration: Option<CloneRegistration>,
}

/// `cancel_clone` 命令结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CancelCloneOutcome {
    Cancelled { operation: Box<CloneOperationView> },
    AlreadyFinished { operation: Box<CloneOperationView> },
    NotFound,
}

/// `retry_clone_registration` 命令结果（仅重试登记，绝不重新克隆或删除已克隆目录）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RetryCloneRegistrationOutcome {
    Registered {
        operation: Box<CloneOperationView>,
        registration: CloneRegistration,
    },
    Failed {
        operation: Box<CloneOperationView>,
        registration: CloneRegistration,
        detail: String,
    },
    NotEligible {
        detail: String,
    },
    NotFound,
}

/// 克隆前系统 Git 可用性检查结果（仅检查 Command Line Tools `usr/bin/git`，不依赖 Node 工具链）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CloneGitReadiness {
    Ready { git_path: String },
    Missing { detail: String },
}
