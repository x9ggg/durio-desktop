//! 有限修复：按 Task 累计的复验轮数、期限与 ModelRequest 限额，无进展停点，以及何时不重跑一项检查（票 68；
//! 票 12「自动修复与停止条件」与默认值；纯函数）。
//!
//! - 修复从 Task 第一份未通过的证据结束时开始；一轮是对最近证据未通过的条目的一次复验。限额是默认值加上用户的
//!   延长，跨 Run 与 Turn 累计，重试或新的请求都不重置。
//! - 一轮的失败计数（未通过时为可定位问题数，至少 1）比上一次没有减少即没有进展；最近一次延长之后连续两轮没有
//!   进展时停止。
//! - 停止只拦下复验（相关步骤）；没有检查过的其他条目仍可运行。相同被测输入、方法与工具链上已得出确定结果的
//!   检查不重跑；结局未知的检查在用户明确继续（延长）之前不重跑。

use std::collections::HashMap;

use durio_protocol::verification::{
    CheckEvidence, CheckExecution, CheckOutcome, Conclusion, RepairBudget, RepairGrant,
    RepairState, RepairStop, RepairStopKind,
};

use super::judge::{outcome_word, short};

/// 票 12 默认值：每 Task ≤ 3 轮、≤ 30 分钟、≤ 20 次 ModelRequest。
pub const DEFAULT: RepairBudget = RepairBudget {
    rounds: 3,
    minutes: 30,
    model_requests: 20,
};
/// 每次延长：+3 轮／+30 分钟（票 12 默认值）；ModelRequest 同按默认额度 +20（否则这一停点无法继续）。
pub const GRANT: RepairBudget = DEFAULT;
/// 连续这么多轮没有进展即停止。
pub const STALL_LIMIT: u32 = 2;

const MINUTE_MS: i64 = 60_000;
const DECLINED: &str = "durio 没有运行这一检查：";
const NEXT_BUDGET: &str = "停止复验与修复，说明已知失败与已做的修改。用户可以在 Verification 面板延长修复预算\
（+3 轮／+30 分钟／+20 次 ModelRequest）、调整需求或计划，或带缺口结束任务";
const NEXT_NO_PROGRESS: &str = "停止重复同样的修复，说明失败原因与依据。用户可以调整需求或计划、延长修复预算后\
继续，或带缺口结束任务";

fn unpassed(evidence: &CheckEvidence) -> bool {
    evidence.result.conclusion != Conclusion::Passed
}

/// 一份证据的失败计数：通过为 0，否则为可定位问题数（至少 1）。
fn failures(evidence: &CheckEvidence) -> usize {
    match unpassed(evidence) {
        true => evidence.result.problems.len().max(1),
        false => 0,
    }
}

/// 修复开始的时刻：第一份未通过的证据结束时；还没有时为 None。
pub fn started(checks: &[CheckEvidence]) -> Option<i64> {
    checks.iter().find(|c| unpassed(c)).map(|c| c.ended_at)
}

/// 复验轮（对最近证据未通过的条目的再一次检查）：结束时刻与失败计数是否减少。
fn rounds(checks: &[CheckEvidence]) -> Vec<(i64, bool)> {
    let mut last: HashMap<&str, &CheckEvidence> = HashMap::new();
    let mut rounds = Vec::new();
    for evidence in checks {
        if let Some(previous) = last.get(evidence.item_key.as_str()).filter(|p| unpassed(p)) {
            rounds.push((evidence.ended_at, failures(evidence) < failures(previous)));
        }
        last.insert(&evidence.item_key, evidence);
    }
    rounds
}

fn plus(a: RepairBudget, b: RepairBudget) -> RepairBudget {
    RepairBudget {
        rounds: a.rounds.saturating_add(b.rounds),
        minutes: a.minutes.saturating_add(b.minutes),
        model_requests: a.model_requests.saturating_add(b.model_requests),
    }
}

/// Task 此刻的修复状态。`checks` 按开始时间；`model_requests` 是修复开始以来该 Task 的 ModelRequest 数。
pub fn state(
    checks: &[CheckEvidence],
    grants: &[RepairGrant],
    model_requests: u32,
    now: i64,
) -> RepairState {
    let limit = grants.iter().fold(DEFAULT, |sum, g| plus(sum, g.added));
    let rounds = rounds(checks);
    let granted = grants.iter().map(|g| g.granted_at).max();
    let stalled = rounds
        .iter()
        .filter(|(at, _)| granted.is_none_or(|g| *at > g))
        .rev()
        .take_while(|(_, progress)| !progress)
        .count() as u32;
    let started_at = started(checks);
    // 时钟回拨（此刻早于开始）时用时记为 0 分钟。
    let elapsed = started_at.map(|at| now - at);
    let used = RepairBudget {
        rounds: rounds.len() as u32,
        minutes: elapsed.map_or(0, |ms| u32::try_from(ms / MINUTE_MS).unwrap_or(0)),
        model_requests,
    };
    RepairState {
        started_at,
        limit,
        used,
        stalled,
        stop: elapsed.and_then(|ms| stop(&used, &limit, stalled, ms)),
        grants: grants.to_vec(),
    }
}

fn stop(
    used: &RepairBudget,
    limit: &RepairBudget,
    stalled: u32,
    elapsed: i64,
) -> Option<RepairStop> {
    let budget = |kind, reason: String| RepairStop {
        kind,
        reason,
        next: NEXT_BUDGET.into(),
    };
    if used.rounds >= limit.rounds {
        return Some(budget(
            RepairStopKind::Rounds,
            format!("已用 {}／{} 轮复验", used.rounds, limit.rounds),
        ));
    }
    if elapsed >= i64::from(limit.minutes) * MINUTE_MS {
        return Some(budget(
            RepairStopKind::Deadline,
            format!("自修复开始已过 {}／{} 分钟", used.minutes, limit.minutes),
        ));
    }
    if used.model_requests >= limit.model_requests {
        return Some(budget(
            RepairStopKind::ModelRequests,
            format!(
                "自修复开始已发起 {}／{} 次 ModelRequest",
                used.model_requests, limit.model_requests
            ),
        ));
    }
    (stalled >= STALL_LIMIT).then(|| RepairStop {
        kind: RepairStopKind::NoProgress,
        reason: format!("连续 {stalled} 轮复验的失败没有减少"),
        next: NEXT_NO_PROGRESS.into(),
    })
}

/// 重跑也不会改变结论的结果（与运行环境无关）。
fn deterministic(outcome: &CheckOutcome) -> bool {
    matches!(
        outcome,
        CheckOutcome::AssertionFailed { .. }
            | CheckOutcome::ZeroTests { .. }
            | CheckOutcome::RequiredSkip { .. }
    )
}

/// 此刻重跑一项检查会被拒绝的原因与下一步；`latest` 是该条目最近的证据，`stale` 是它不再适用的原因。
pub fn held(
    latest: Option<&CheckEvidence>,
    stale: &[String],
    state: &RepairState,
) -> Option<String> {
    let latest = latest?;
    let call = short(&latest.tool_call_id);
    let continued = state.grants.iter().any(|g| g.granted_at > latest.ended_at);
    if matches!(latest.execution, CheckExecution::Unknown { .. }) && !continued {
        return Some(format!(
            "{DECLINED}上次这一检查（ToolCall {call}）的结局未知，进程或副作用可能仍在。下一步：先确认它已收束；\
用户在 Verification 面板延长修复预算即为明确继续"
        ));
    }
    if stale.is_empty()
        && latest.result.changed_during.is_empty()
        && deterministic(&latest.result.outcome)
    {
        return Some(format!(
            "{DECLINED}这一检查在相同的被测输入、方法与工具链上已经得出「{}」（ToolCall {call}），重跑不会改变结论。\
下一步：先修改相关输入，再复验",
            outcome_word(&latest.result.outcome)
        ));
    }
    let stop = state.stop.as_ref().filter(|_| unpassed(latest))?;
    Some(format!(
        "{DECLINED}修复已停止：{}。下一步：{}",
        stop.reason, stop.next
    ))
}
