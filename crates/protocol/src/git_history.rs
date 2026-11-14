//! 当前 HEAD 可达的只读提交历史；游标绑定 HEAD，避免翻页混合不同历史。
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitHistoryCursor {
    pub head: String,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitSummary {
    pub sha: String,
    pub title: String,
    pub author: String,
    // UTC 秒；沿用宿主 JSON 时间字段的 number 映射。
    #[ts(type = "number")]
    pub time: i64,
    pub merge: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitHistoryPage {
    pub commits: Vec<GitCommitSummary>,
    pub next: Option<GitHistoryCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitDetails {
    pub commit: GitCommitSummary,
    pub first_parent: Option<String>,
    pub files: Vec<crate::git::GitTreeEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitDiff {
    pub sha: String,
    pub first_parent: Option<String>,
    pub path: String,
    pub baseline: crate::app::DiffSide,
    pub current: crate::app::DiffSide,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GitHistoryRequest {
    Page { cursor: Option<GitHistoryCursor> },
    Commit { sha: String },
    Diff { sha: String, path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GitHistoryRead {
    Page { page: GitHistoryPage },
    Commit { details: GitCommitDetails },
    Diff { diff: GitCommitDiff },
}
