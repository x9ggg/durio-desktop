//! ToolCall 期间观察到的 Git 效果，不认定变化的造成者。
use crate::git::GitHead;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolGitEffects {
    NotCollected {
        detail: String,
    },
    Unchanged {
        #[ts(type = "number")]
        started_at: i64,
        #[ts(type = "number")]
        ended_at: i64,
    },
    Changed {
        effects: Vec<GitEffect>,
        attribution_uncertain: bool,
        #[ts(type = "number")]
        started_at: i64,
        #[ts(type = "number")]
        ended_at: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitEffect {
    NewCommit {
        sha: String,
    },
    BranchSwitched {
        from: GitHead,
        to: GitHead,
    },
    BranchCreated {
        name: String,
        sha: String,
    },
    BranchDeleted {
        name: String,
        sha: String,
    },
    HistoryRewritten {
        branch: String,
        before: String,
        after: String,
    },
    BranchAdvanced {
        branch: String,
        before: String,
        after: String,
    },
    OperationStarted {
        operation: GitOperation,
    },
    OperationEnded {
        operation: GitOperation,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GitOperation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

/// Git 面板的「操作记录」：面板操作的两段式记录与 Run 期间观察到的 Git 效果按时间合并，不另建存储。
/// Run 之外由终端或外部程序造成的变化没有记录，因而不在其中。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitOperationLog {
    pub entries: Vec<GitLogEntry>,
    /// 提交历史的 durio 标记：由提交 SHA 对照已记录的 Git 效果得出；面板提交的 SHA 不带标记。
    pub marks: Vec<GitCommitMark>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitLogEntry {
    /// 用户在面板发起的操作；结果尚未记下时 `record.result` 为 None。
    Panel {
        record: Box<crate::git_panel::GitPanelRecord>,
    },
    /// 某次 ToolCall 期间观察到的 Git 效果（有效果或未采集）；`at` 是该 ToolCall 的登记时刻。
    Effect {
        #[ts(type = "number")]
        at: i64,
        run_id: String,
        tool_call_id: String,
        tool: String,
        observation: ToolGitEffects,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitMark {
    pub sha: String,
    pub run_id: String,
    pub tool_call_id: String,
    pub attribution_uncertain: bool,
}
