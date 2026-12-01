//! 全局替换、两段式手动代码检查点与撤销替换协议（票 157）。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::app::{FileRefusal, FileVersion, ReadOnly, SearchQuery, SearchStats};

/// 预览替换时由前端随请求传入的已打开未保存脏缓冲快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DirtyBufferInput {
    pub workspace_id: String,
    /// 相对所属 Workspace 根目录的路径。
    pub path: String,
    /// 真实绝对路径（与编辑器标签键一致）。
    pub target: String,
    /// 编辑器当前内存全文。
    pub text: String,
    /// Monaco 模型修订号（用于应用内存替换前核对缓冲未变化）。
    #[ts(type = "number")]
    pub revision: i64,
    /// 编辑器标签模型生命周期代次。
    #[ts(type = "number")]
    pub generation: i64,
    /// 缓冲依据的磁盘版本。
    pub base: FileVersion,
}

/// 预览全局替换请求：磁盘文件与已打开脏缓冲共用同一宿主匹配器。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplacePreviewRequest {
    pub query: SearchQuery,
    pub replacement: String,
    #[serde(default)]
    pub dirty_buffers: Vec<DirtyBufferInput>,
}

/// 预览文件条目的内容来源：磁盘文件或编辑器未保存缓冲。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReplacePreviewSource {
    Disk,
    DirtyBuffer,
}

/// 单处匹配的替换预览：行、列从 1 开始，列与长度按 UTF-16 单元计（与 Monaco 一致）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceMatchPreview {
    pub match_index: u32,
    pub line: u32,
    pub column: u32,
    pub length: u32,
    pub before: String,
    pub text: String,
    pub after: String,
    /// 供界面展示的替换结果片段（过长时截短）。
    pub replacement_preview: String,
    /// 仅脏缓冲携带完整未截断替换文本，供单次 Monaco 编辑事务直接使用；磁盘文件为 None（执行时按原文件全文重算）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub replacement_text: Option<String>,
}

/// 单个文件的替换预览。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceFilePreview {
    pub workspace_id: String,
    pub workspace_label: String,
    pub path: String,
    pub target: String,
    pub source: ReplacePreviewSource,
    pub version: FileVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub generation: Option<i64>,
    /// 该文件此刻正被活跃 Run 写入。
    pub busy: bool,
    /// 按编辑器规则判定为只读的原因（如超行数／超长行）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read_only: Option<ReadOnly>,
    /// 文件在文件系统上缺少写权限。
    pub read_only_permission: bool,
    pub matches: Vec<ReplaceMatchPreview>,
}

/// 全局替换预览结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReplacePreviewOutcome {
    Previewed {
        files: Vec<ReplaceFilePreview>,
        stats: SearchStats,
        /// 命中搜索上限或跳过不可用工作目录时为真，界面必须限定并标注「仅替换当前已预览范围」。
        scope_limited: bool,
        scope_limit_reasons: Vec<String>,
    },
    InvalidPattern {
        detail: String,
    },
    InvalidGlob {
        glob: String,
        detail: String,
    },
    Refused {
        reason: FileRefusal,
    },
}

/// 单个磁盘替换目标：绑定预览时读到的 `expected_version` 与可选的逐处索引集合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceFileTarget {
    pub workspace_id: String,
    pub path: String,
    pub expected_version: FileVersion,
    /// None 表示替换该文件全部匹配；Some 表示仅替换选中的匹配序号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub match_indices: Option<Vec<u32>>,
}

/// 用户二次确认强制替换的具体 busy 目标。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceBusyTarget {
    pub workspace_id: String,
    pub path: String,
}

/// 本次替换中在前端编辑器内存里完成的脏缓冲项（不写盘、不建磁盘检查点，供撤销替换提示 `⌘Z`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DirtyBufferReplacedItem {
    pub workspace_id: String,
    pub path: String,
    pub target: String,
    pub replaced_count: u32,
}

/// 执行磁盘全局替换请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReplaceRequest {
    pub project_id: String,
    pub query: SearchQuery,
    pub replacement: String,
    pub scope_limited: bool,
    pub targets: Vec<ReplaceFileTarget>,
    #[serde(default)]
    pub force_busy_targets: Vec<ReplaceBusyTarget>,
    #[serde(default)]
    pub dirty_buffers: Vec<DirtyBufferReplacedItem>,
}

/// 替换操作整体状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceOperationStatus {
    Pending,
    Applied,
    PartiallyApplied,
    Undone,
    PartiallyUndone,
    Cleared,
    NotStarted,
    Unknown,
}

/// 替换检查点逐项状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceEntryStatus {
    Pending,
    Applied,
    Skipped,
    Failed,
    Unknown,
    Restored,
    Held,
    Cleared,
    NotStarted,
}

/// 单个磁盘文件被跳过替换的原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReplaceSkipReason {
    Busy,
    BecameDirty,
    VersionChanged { current: FileVersion },
    Deleted,
    ReadOnly { detail: String },
    Restricted,
    WorkspaceUnavailable { detail: String },
    NoMatches,
    InvalidPath,
    Unreadable { detail: String },
}

/// 替换成功写盘的一项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceAppliedItem {
    pub workspace_id: String,
    pub path: String,
    pub absolute: String,
    pub before_version: FileVersion,
    pub after_version: FileVersion,
    pub replaced_count: u32,
}

/// 替换跳过的一项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceSkippedItem {
    pub workspace_id: String,
    pub path: String,
    pub expected_version: FileVersion,
    pub reason: ReplaceSkipReason,
    pub detail: String,
}

/// 替换写入失败的一项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceFailedItem {
    pub workspace_id: String,
    pub path: String,
    pub detail: String,
}

/// 执行磁盘全局替换的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ApplyReplaceOutcome {
    Completed {
        operation_id: String,
        status: ReplaceOperationStatus,
        applied: Vec<ReplaceAppliedItem>,
        skipped: Vec<ReplaceSkippedItem>,
        failed: Vec<ReplaceFailedItem>,
        dirty_buffers: Vec<DirtyBufferReplacedItem>,
        can_undo: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        persistence_error: Option<String>,
    },
    InvalidPattern {
        detail: String,
    },
    InvalidGlob {
        glob: String,
        detail: String,
    },
    Refused {
        detail: String,
    },
}

/// 撤销替换冲突处理策略：默认整批暂缓，用户显式确认后可仅恢复干净项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceUndoMode {
    HoldAll,
    CleanOnly,
}

/// 撤销替换请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UndoReplaceRequest {
    pub operation_id: String,
    pub mode: ReplaceUndoMode,
}

/// 撤销替换预检或临发布复核发现的冲突原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReplaceUndoConflictReason {
    DiskModified {
        expected: FileVersion,
        current: FileVersion,
    },
    Deleted,
    DirtyBuffer,
    WorkspaceRelocatedDifferentObject,
    WorkspaceUnavailable {
        detail: String,
    },
    CheckpointCorrupted {
        detail: String,
    },
    OutcomeUnknown {
        detail: String,
    },
    Unreadable {
        detail: String,
    },
}

/// 撤销替换的一项冲突／暂缓明细。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceUndoConflict {
    pub workspace_id: String,
    pub path: String,
    pub reason: ReplaceUndoConflictReason,
    pub detail: String,
}

/// 撤销替换成功恢复的一项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceRestoredItem {
    pub workspace_id: String,
    pub path: String,
    pub absolute: String,
    pub restored_version: FileVersion,
}

/// 撤销替换的整体结局状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReplaceUndoStatus {
    Undone,
    PartiallyUndone,
    Held,
    AlreadyUndone,
    NothingToUndo,
    Unknown,
}

/// 撤销替换在预检前即被拒绝的原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReplaceUndoRefusal {
    NotFound,
    CheckpointCleared,
    OperationInFlight,
    UndoInFlight,
    StoreFailed { detail: String },
}

/// 撤销替换的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "outcome",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UndoReplaceOutcome {
    Completed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attempt_id: Option<String>,
        operation_id: String,
        status: ReplaceUndoStatus,
        restored: Vec<ReplaceRestoredItem>,
        already_restored: Vec<ReplaceRestoredItem>,
        conflicts: Vec<ReplaceUndoConflict>,
        /// 当前可安全走「仅恢复干净项」的文件数量。
        clean_remaining: u32,
        /// 原替换中包含的未保存脏缓冲项，界面须明确提示在编辑器标签使用 `⌘Z` 撤销。
        dirty_buffer_reminders: Vec<DirtyBufferReplacedItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        persistence_error: Option<String>,
    },
    Refused {
        reason: ReplaceUndoRefusal,
        detail: String,
    },
}

/// 一次替换操作的简要摘要（用于界面展示最近的「撤销替换」入口与状态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceOperationSummary {
    pub id: String,
    pub project_id: String,
    pub query_text: String,
    pub replacement: String,
    pub status: ReplaceOperationStatus,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    #[ts(type = "number | null")]
    pub cleared_at: Option<i64>,
    pub applied_files: u32,
    pub restored_files: u32,
    pub held_files: u32,
    pub skipped_files: u32,
    pub failed_files: u32,
    pub unknown_files: u32,
    pub dirty_buffers: Vec<DirtyBufferReplacedItem>,
    pub can_undo: bool,
}
