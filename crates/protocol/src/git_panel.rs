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
    Stage {
        path: String,
    },
    Unstage {
        path: String,
    },
    Discard {
        path: String,
        confirmation: String,
    },
    /// 从当前 HEAD（含游离 HEAD）创建并切换；工作区与 index 原样带过去。
    CreateBranch {
        name: String,
    },
    /// 切换到已有的本地分支；会覆盖未提交内容时由 Git 拒绝，不强制、不 stash。
    SwitchBranch {
        name: String,
    },
    /// 选远端跟踪分支：创建同名本地分支并跟踪它，再切换过去；不联网。
    TrackBranch {
        remote: String,
    },
    /// 原样提交整个 index；信息经 stdin 传给 git。
    Commit {
        message: String,
    },
    /// 标记合并冲突已解决：暂存该文件的当前工作区版本，文件已删除时暂存删除。
    MarkResolved {
        path: String,
    },
    /// 继续进行中的 rebase、cherry-pick 或 revert，非交互地接受 git 准备好的信息。
    Continue,
    /// 中止进行中的 Git 操作：工作区与 index 回到操作开始前。
    Abort,
}

/// 进行中的 Git 操作此刻能否继续或中止；按整个 Repository 判断，不按 Workspace 子路径过滤。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitInProgress {
    pub operation: Option<crate::git_effects::GitOperation>,
    /// merge 进行中时 git 准备好的合并信息（去掉注释行），供 CommitBox 预填。
    pub merge_message: Option<String>,
    pub continue_unavailable: Option<String>,
    pub abort_unavailable: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GitBranchKind {
    Local,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitBranch {
    pub name: String,
    pub kind: GitBranchKind,
    pub current: bool,
    pub occupied_at: Option<String>,
    /// 这一行此刻不能选的原因（已是当前分支、被其他 worktree 占用、同名本地分支已存在）；与派发前预检是同一处判定。
    pub unavailable: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitBranches {
    pub head: crate::git::GitHead,
    pub branches: Vec<GitBranch>,
    pub unavailable: Option<String>,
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
    /// 切换被 Git 拒绝时，目标版本会覆盖的未提交文件（相对仓库根，排序）；其余情况为空。
    #[serde(default)]
    pub switch_blockers: Vec<String>,
    /// 切换被 Git 拒绝、但读不出会被覆盖的文件时，「阻塞文件未读出」及原因；此时 `switch_blockers` 为空不代表没有。
    #[serde(default)]
    pub switch_blockers_unread: Option<String>,
    /// 宿主判定这次操作会换掉工作区文件的版本（切换、继续、中止）；界面据此按磁盘核对打开的缓冲。
    #[serde(default)]
    pub moved_files: bool,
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
