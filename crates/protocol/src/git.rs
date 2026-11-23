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
        repository: Box<GitRepository>,
        entries: Vec<GitTreeEntry>,
        changes: Box<GitChanges>,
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
    /// 面板写操作此刻不能从这个 Workspace 执行的原因（仓库根在上级时引导打开仓库根）；与派发前预检同一处判定。
    pub writes_unavailable: Option<String>,
    /// CommitBox 此刻不能提交的、由仓库状态决定的原因（index 范围、未解决冲突、没有已暂存改动且不在合并中、
    /// 仓库根在上级，按此先后；面板读取的状态最后再加缺作者身份，票 105）；与派发前预检同一处判定。
    /// 提交信息是请求自身的输入，不在这里。
    pub commit_unavailable: Option<String>,
    pub linked_worktree: bool,
    pub head: GitHead,
    /// HEAD 在分支上时该分支指向的提交；未出生分支与游离 HEAD 为空（游离 HEAD 的提交只在 `head` 里）。
    /// 不放进 `GitHead`：同一分支上的提交不是一次切换（`GitEffect::BranchSwitched` 按 `GitHead` 比较）。
    pub branch_commit: Option<String>,
    pub upstream: Option<GitUpstream>,
    pub operation: Option<crate::git_effects::GitOperation>,
    /// 读取此刻 `index.lock` 是否存在（别的 Git 进程正持有 index）；只是一项状态事实，界面不据此禁用控件或提示。
    pub index_locked: bool,
}

/// 仅比较本机已有的远端跟踪引用，不执行获取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitUpstream {
    pub name: String,
    pub ahead: usize,
    pub behind: usize,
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

/// 三种版本关系与未合并条目独立保留，不能从文件树字母反推暂存状态。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitChanges {
    pub staged: Vec<GitChange>,
    pub unstaged: Vec<GitChange>,
    pub untracked: Vec<GitChange>,
    pub conflicts: Vec<GitConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitConflict {
    pub path: String,
    pub kind: GitConflictKind,
    // 任一冲突阶段的 blob 是二进制；不执行工作区 filters。
    pub binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GitConflictKind {
    BothModified,
    BothAdded,
    DeletedByUs,
    DeletedByThem,
    BothDeleted,
    AddedByUs,
    AddedByThem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitChange {
    pub path: String,
    pub status: GitFileStatus,
    pub partially_staged: bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GitComparison {
    WorktreeToIndex,
    IndexToHead,
    WorktreeToHead,
}

/// baseline/current 始终是比较的旧/新一侧，内容版本不包含编辑器未保存缓冲。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitDiff {
    pub path: String,
    pub comparison: GitComparison,
    pub baseline: crate::app::DiffSide,
    pub current: crate::app::DiffSide,
}
