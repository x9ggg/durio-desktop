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
