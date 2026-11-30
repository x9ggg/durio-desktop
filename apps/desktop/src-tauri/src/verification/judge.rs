//! 完成判断与证据适用性（票 68；票 12「证据复用与失效」「完成判定、人工条件与带缺口交付」；纯函数）。
//!
//! - 每个条目只看它最近的一份证据（检查证据或用户确认），并按当前对象重新核对它是否仍适用：命令检查比较被测输入
//!   清单中除文档以外的文件（含依赖与配置）、检查方法（计划命令）、登记的工具链，以及证据之后有没有恢复写入相关
//!   路径（恢复生成的新版本即使内容相同也要重新判断）；需求确认比较全部文件、需求来源与恢复。
//! - 仍适用的证据按它当时的结论复用；不再适用时历史保留，当前条目为未验证并说明原因。
//! - 整体结论只看当前计划的必需条目：全部通过才通过，任一失败为失败，其余未验证。

use durio_protocol::verification::{
    CheckEvidence, CheckKind, CheckOutcome, Conclusion, ItemJudgment, Necessity, PlanItem,
    PlanSource, VerificationPlan, VerifyReport,
};

use super::inputs::{Manifest, drift};
use super::plan::{command_identity, is_document};
use crate::turn_context::{LOCKFILES, PACKAGE_JSON};

/// 原因中至多列出的路径数。
const LISTED: usize = 5;

/// 此刻的对象：目标 Workspace（可选）、磁盘清单、重新核对的工具链（或不可用原因）、恢复写入过的路径及时刻。
pub struct Current<'a> {
    pub workspace_id: Option<&'a str>,
    pub workspace_label: Option<&'a str>,
    pub manifest: &'a Manifest,
    pub tools: Result<&'a [String], &'a str>,
    pub restored: &'a [(String, i64)],
}

/// 一次用户确认（人工验收）：当时的条目（含需求来源）、说明、磁盘清单与时刻。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmation {
    pub id: String,
    pub item: PlanItem,
    pub note: String,
    /// 确认时的磁盘清单；读不到时为 None（无法核实）。
    pub tested: Option<Manifest>,
    pub confirmed_at: i64,
}

/// 检查证据对当前条目不再适用的原因；仍适用时为空。`tested` 是证据开始时的被测输入清单（读不到时为 None）。
/// 文档的改动与恢复不影响命令检查。
pub fn stale(
    item: &PlanItem,
    evidence: &CheckEvidence,
    tested: Option<&Manifest>,
    now: &Current,
) -> Vec<String> {
    let relevant = |path: &str| !is_document(path);
    let mut reasons = Vec::new();
    if let (Some(current_ws), Some(evidence_ws)) =
        (now.workspace_id, evidence.workspace_id.as_deref())
        && current_ws != evidence_ws
    {
        let ev_label = evidence.workspace_label.as_deref().unwrap_or(evidence_ws);
        let cur_label = now.workspace_label.unwrap_or(current_ws);
        reasons.push(format!(
            "目标工作目录已切换：证据运行在 {ev_label}，当前目标工作目录为 {cur_label}"
        ));
        return reasons;
    }
    if item.command.as_deref().map(command_identity) != Some(command_identity(&evidence.command)) {
        reasons.push(match &item.command {
            Some(command) => format!(
                "检查方法已变：证据运行的是 `{}`，当前计划是 `{command}`",
                evidence.command
            ),
            None => format!(
                "检查方法已变：证据运行的是 `{}`，当前计划没有命令",
                evidence.command
            ),
        });
    }
    reasons.extend(changes(tested, now, &relevant));
    match now.tools {
        Ok(tools) if tools != evidence.environment.tools.as_slice() => {
            reasons.push("工具链已变或证据缺少工具身份，无法核实与检查时一致".into());
        }
        Err(reason) => reasons.push(format!("无法核实工具链：{reason}")),
        Ok(_) => {}
    }
    if item.necessity == Necessity::Required
        && let CheckOutcome::Passed {
            counts: Some(counts),
        } = &evidence.result.outcome
        && counts.skipped > 0
    {
        reasons.push(format!(
            "当前是必需项，历史检查跳过了 {} 个用例",
            counts.skipped
        ));
    }
    reasons.extend(restored(now, evidence.started_at, &relevant));
    reasons
}

/// 用户确认对当前需求条目不再适用的原因；仍适用时为空。用户判断的是整个交付，文档的改动也算。
pub fn confirmation_stale(
    item: &PlanItem,
    confirmation: &Confirmation,
    now: &Current,
) -> Vec<String> {
    let relevant = |_: &str| true;
    let mut reasons = Vec::new();
    if requirement(&confirmation.item.sources) != requirement(&item.sources) {
        reasons.push("需求已变：当前需求来源与确认时不同".into());
    } else if (confirmation.item.sources.iter()).any(|s| s.excerpt == crate::store::ERASED_INPUT) {
        // 两边都是占位时也不能核实（票 130）。
        reasons.push("需求来源的输入已彻底清除，无法核实确认时的需求".into());
    } else if (confirmation.item.sources.iter()).any(|s| s.excerpt == crate::store::CLEARED_INPUT) {
        // 内容清理同理（评审修复 P-1）。
        reasons.push("需求来源的输入内容已清理，无法核实确认时的需求".into());
    }
    reasons.extend(changes(confirmation.tested.as_ref(), now, &relevant));
    reasons.extend(restored(now, confirmation.confirmed_at, &relevant));
    reasons
}

/// 需求来源的说明与原文（版本与位置不影响需求本身）。
fn requirement(sources: &[PlanSource]) -> Vec<(&str, &str)> {
    sources
        .iter()
        .map(|s| (s.label.as_str(), s.excerpt.as_str()))
        .collect()
}

/// 被测清单与此刻之间相关路径的变化（改变、消失或新出现），以及此刻读不到的相关路径。
fn changes(
    tested: Option<&Manifest>,
    now: &Current,
    relevant: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let Some(tested) = tested else {
        return vec!["被测输入清单读不到，无法核实证据覆盖的版本".into()];
    };
    let mut reasons = Vec::new();
    let unreadable = &now.manifest.unreadable;
    for (when, paths) in [("取证时", &tested.unreadable), ("此刻", unreadable)] {
        if !paths.is_empty() {
            reasons.push(format!("无法核实：{when}读不到 {}", listed(paths)));
        }
    }
    let (changed, created) = drift(tested, now.manifest);
    let changed: Vec<String> = changed
        .into_iter()
        .chain(created)
        .filter(|p| relevant(p) && !unreadable.contains(p))
        .collect();
    if !changed.is_empty() {
        reasons.push(format!("相关输入已变：{}", described(&changed)));
    }
    reasons
}

/// `since` 之后恢复写入过的相关路径。
fn restored(now: &Current, since: i64, relevant: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut paths: Vec<String> = now
        .restored
        .iter()
        .filter(|(path, at)| *at > since && relevant(path))
        .map(|(path, _)| path.clone())
        .collect();
    paths.dedup();
    (!paths.is_empty()).then(|| {
        format!(
            "恢复改写了 {}：恢复生成的新版本须重新判断，不继承旧结果",
            listed(&paths)
        )
    })
}

/// 按依赖、配置与其他文件分组列出路径。
fn described(paths: &[String]) -> String {
    let group = |word: &str, wanted: &dyn Fn(&str) -> bool| {
        let picked: Vec<String> = paths.iter().filter(|p| wanted(p)).cloned().collect();
        (!picked.is_empty()).then(|| format!("{word} {}", listed(&picked)))
    };
    let dependency = |p: &str| LOCKFILES.iter().any(|(name, _)| *name == p);
    let config = |p: &str| p == PACKAGE_JSON || p.starts_with("tsconfig") || p.contains(".config.");
    [
        group("依赖", &dependency),
        group("配置", &config),
        group("文件", &|p| !dependency(p) && !config(p)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("；")
}

fn listed(paths: &[String]) -> String {
    let shown = paths
        .iter()
        .take(LISTED)
        .cloned()
        .collect::<Vec<_>>()
        .join("、");
    match paths.len() {
        n if n > LISTED => format!("{shown} 等 {n} 项"),
        _ => shown,
    }
}

/// 分类的简短说法。
pub(super) fn outcome_word(outcome: &CheckOutcome) -> String {
    match outcome {
        CheckOutcome::Passed { .. } => "通过".into(),
        CheckOutcome::AssertionFailed { detail } => format!("断言失败：{detail}"),
        CheckOutcome::InfrastructureFailed { detail } => format!("基础设施失败：{detail}"),
        CheckOutcome::MissingOutput { detail } => format!("缺输出：{detail}"),
        CheckOutcome::ZeroTests { detail } => format!("零测试：{detail}"),
        CheckOutcome::RequiredSkip { skipped } => format!("必需项跳过 {skipped} 个用例"),
    }
}

pub(super) fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// 按当前计划重新核对：`checks` 是该 Task 的全部检查证据（按开始时间）及各自的被测输入清单，`confirmations` 按
/// 时间。排除的条目不判断；`held` 由调用者另填。
pub fn report(
    plan: &VerificationPlan,
    checks: &[(CheckEvidence, Option<Manifest>)],
    confirmations: &[Confirmation],
    now: &Current,
    unsaved: Vec<String>,
    judged_at: i64,
) -> VerifyReport {
    let items: Vec<ItemJudgment> = plan
        .items
        .iter()
        .filter(|item| item.necessity != Necessity::Excluded)
        .map(|item| match item.kind {
            CheckKind::Requirement => confirmed(item, confirmations, now),
            _ => checked(item, checks, now),
        })
        .collect();
    let required: Vec<&ItemJudgment> = items
        .iter()
        .filter(|i| i.necessity == Necessity::Required)
        .collect();
    let gaps: Vec<String> = required
        .iter()
        .filter(|i| i.conclusion != Conclusion::Passed)
        .map(|i| i.item_key.clone())
        .collect();
    let conclusion = if required.iter().any(|i| i.conclusion == Conclusion::Failed) {
        Conclusion::Failed
    } else if required.is_empty() || !gaps.is_empty() {
        Conclusion::Unverified
    } else {
        Conclusion::Passed
    };
    VerifyReport {
        plan_version: plan.version,
        conclusion,
        items,
        gaps,
        unsaved,
        judged_at,
    }
}

fn judgment(item: &PlanItem, conclusion: Conclusion, basis: String) -> ItemJudgment {
    ItemJudgment {
        item_key: item.key.clone(),
        kind: item.kind,
        necessity: item.necessity,
        conclusion,
        basis,
        evidence: None,
        evidence_erased: false,
        stale: Vec::new(),
        held: None,
    }
}

/// 需求条目：最近一次用户确认，仍适用时通过。
fn confirmed(item: &PlanItem, confirmations: &[Confirmation], now: &Current) -> ItemJudgment {
    let Some(confirmation) = confirmations.iter().rev().find(|c| c.item.key == item.key) else {
        return judgment(
            item,
            Conclusion::Unverified,
            "待需求审阅或用户验收：命令 exit 0 与测试通过都不证明需求已覆盖".into(),
        );
    };
    let stale = confirmation_stale(item, confirmation, now);
    if !stale.is_empty() {
        return ItemJudgment {
            stale,
            ..judgment(
                item,
                Conclusion::Unverified,
                "用户确认已不适用于当前对象，需要重新验收".into(),
            )
        };
    }
    ItemJudgment {
        evidence: Some(confirmation.id.clone()),
        ..judgment(
            item,
            Conclusion::Passed,
            format!("用户确认：{}", confirmation.note),
        )
    }
}

/// 在 `checks` 中寻找条目 `item_key` 对应的最近一份证据：优先匹配当前目标 Workspace（票 148 跨根 Task），
/// 目标 Workspace 尚无该条目证据时回退到最近一份历史证据以便诚实展示切换失效原因。
pub(super) fn pick_evidence<'a, T>(
    checks: &'a [T],
    item_key: &str,
    workspace_id: Option<&str>,
    as_evidence: impl Fn(&T) -> &CheckEvidence,
) -> Option<&'a T> {
    if let Some(ws) = workspace_id
        && let Some(matched) = checks.iter().rev().find(|entry| {
            let e = as_evidence(entry);
            e.item_key == item_key && e.workspace_id.as_deref() == Some(ws)
        })
    {
        return Some(matched);
    }
    checks
        .iter()
        .rev()
        .find(|entry| as_evidence(entry).item_key == item_key)
}

/// 命令条目：最近一份检查证据，仍适用时按它的结论。
fn checked(
    item: &PlanItem,
    checks: &[(CheckEvidence, Option<Manifest>)],
    now: &Current,
) -> ItemJudgment {
    let Some((evidence, tested)) = pick_evidence(checks, &item.key, now.workspace_id, |(e, _)| e)
    else {
        let basis = match item.command {
            Some(_) => "尚未检查".to_owned(),
            None => item.reason.clone(),
        };
        return judgment(item, Conclusion::Unverified, basis);
    };
    let stale = stale(item, evidence, tested.as_ref(), now);
    let call = short(&evidence.tool_call_id);
    if !stale.is_empty() {
        return ItemJudgment {
            stale,
            ..judgment(
                item,
                Conclusion::Unverified,
                format!("最近的证据（ToolCall {call}）已不适用于当前对象，需要重新检查"),
            )
        };
    }
    let uncertain = if !evidence.result.changed_during.is_empty() {
        "；检查期间被测输入有变化，覆盖的版本不确定"
    } else if evidence.result.conclusion == Conclusion::Unverified
        && matches!(
            &evidence.result.outcome,
            CheckOutcome::Passed { .. } | CheckOutcome::AssertionFailed { .. }
        )
    {
        "；检查前后有无法核实的被测输入"
    } else {
        ""
    };
    ItemJudgment {
        evidence: Some(evidence.tool_call_id.clone()),
        ..judgment(
            item,
            evidence.result.conclusion,
            format!(
                "ToolCall {call} 的结果「{}」：被测输入、方法与工具链未变，仍适用{uncertain}",
                outcome_word(&evidence.result.outcome)
            ),
        )
    }
}
