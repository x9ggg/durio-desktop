//! 主 Repository 的只读文件树投影（票 88）。
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum GitTreeStatus {
    NotRepository {
        nested: Vec<String>,
    },
    Ready {
        repository: GitRepository,
        entries: Vec<GitTreeEntry>,
        nested: Vec<String>,
    },
    Failed {
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitRepository {
    pub root: String,
    pub root_above_workspace: bool,
    pub linked_worktree: bool,
    pub head: GitHead,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GitHead {
    Branch { name: String },
    Detached { sha: String },
}

/// 检查点捕获时的 Git 位置。未出生分支的 head 为空；游离 HEAD 的 branch 为空。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitCapture {
    pub branch: Option<String>,
    pub head: Option<String>,
}

/// 恢复前的 Git 比较只是提示；是否可以恢复仍按文件版本判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RestoreGitCheck {
    Unrecorded,
    Unchanged,
    Changed {
        captured: GitCapture,
        current: Option<GitCapture>,
        /// false 表示只有分支不同，不能对用户声称 HEAD 提交改变。
        head_changed: bool,
    },
    Unavailable {
        detail: String,
    },
}

/// 文件状态的 path 相对所选 Workspace，不是相对 Repository。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitTreeEntry {
    pub path: String,
    pub status: GitFileStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GitFileStatus {
    Modified,
    Added,
    Untracked,
    Deleted,
    Renamed,
    Copied,
    Conflict,
}
