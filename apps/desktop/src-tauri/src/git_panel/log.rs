//! 「操作记录」与提交历史的 durio 标记：只由既有的面板操作记录与 ToolCall 上的 Git 效果得出，不另建存储。
use std::collections::HashSet;

use durio_protocol::git_effects::{
    GitCommitMark, GitEffect, GitLogEntry, GitOperationLog, ToolGitEffects,
};
use durio_protocol::git_panel::{
    GitPanelAction, GitPanelExecution, GitPanelPosition, GitPanelRecord,
};
use durio_protocol::supervisor::ExecExit;

use crate::store::RecordedGitEffect;

/// 两类条目按时间合并（面板操作取意图登记时刻，Git 效果取 ToolCall 登记时刻）；无变化的观察不列出。
pub(super) fn operation_log(
    panel: Vec<GitPanelRecord>,
    effects: Vec<RecordedGitEffect>,
) -> GitOperationLog {
    let mut entries: Vec<GitLogEntry> = panel
        .into_iter()
        .map(|record| GitLogEntry::Panel {
            record: Box::new(record),
        })
        .chain(
            effects
                .into_iter()
                .filter(|effect| !matches!(effect.observation, ToolGitEffects::Unchanged { .. }))
                .map(effect_entry),
        )
        .collect();
    entries.sort_by_key(entry_time);
    GitOperationLog {
        marks: marks(&entries),
        entries,
    }
}

fn effect_entry(effect: RecordedGitEffect) -> GitLogEntry {
    GitLogEntry::Effect {
        at: effect.at,
        run_id: effect.run_id,
        tool_call_id: effect.tool_call_id,
        tool: effect.tool,
        observation: effect.observation,
    }
}

fn entry_time(entry: &GitLogEntry) -> i64 {
    match entry {
        GitLogEntry::Panel { record } => record.started_at,
        GitLogEntry::Effect { at, .. } => *at,
    }
}

/// Run 期间出现的新提交带标记，按时间排列（同一 SHA 以最先观察到的 ToolCall 为准）；用户在面板成功提交的 SHA 不带标记。
fn marks(entries: &[GitLogEntry]) -> Vec<GitCommitMark> {
    let panel: HashSet<&str> = entries.iter().filter_map(panel_commit).collect();
    entries
        .iter()
        .flat_map(commit_marks)
        .filter(|mark| !panel.contains(mark.sha.as_str()))
        .collect()
}

fn commit_marks(entry: &GitLogEntry) -> Vec<GitCommitMark> {
    let GitLogEntry::Effect {
        run_id,
        tool_call_id,
        observation:
            ToolGitEffects::Changed {
                effects,
                attribution_uncertain,
                ..
            },
        ..
    } = entry
    else {
        return Vec::new();
    };
    effects
        .iter()
        .filter_map(|effect| match effect {
            GitEffect::NewCommit { sha } => Some(GitCommitMark {
                sha: sha.clone(),
                run_id: run_id.clone(),
                tool_call_id: tool_call_id.clone(),
                attribution_uncertain: *attribution_uncertain,
            }),
            _ => None,
        })
        .collect()
}

/// 成功的面板提交结束时的 HEAD，即用户这次提交的 SHA。
fn panel_commit(entry: &GitLogEntry) -> Option<&str> {
    let GitLogEntry::Panel { record } = entry else {
        return None;
    };
    let result = record.result.as_ref()?;
    let succeeded = matches!(
        result.execution,
        GitPanelExecution::Finished {
            exit: Some(ExecExit::Code { code: 0 }),
            ..
        }
    );
    match (&record.action, &result.after) {
        (
            GitPanelAction::Commit { .. },
            GitPanelPosition::Known {
                position: Some(capture),
            },
        ) if succeeded => capture.head.as_deref(),
        _ => None,
    }
}
