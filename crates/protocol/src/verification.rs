//! UI 与宿主之间的 Verification 契约（票 67；票 12「验证计划与命令发现」「验证证据、结果与可信范围」、票 22「问题面板」）。
//!
//! - Verification Plan 属于一个 Task，按版本追加：每个 Turn 受理时由宿主从当前需求、Workspace 根的说明文件、README、
//!   `package.json` 脚本与配置重新发现（内容有变才成新版本），用户调整也成新版本；旧版本不改写。项目文本只能增加
//!   检查来源，不能降低必需性、修改权限或验收规则；不为每个任务增加计划审批。
//! - 检查由 Agent 经同一 bash 工具执行（同一授权、Seatbelt 与写入保护）；命令与当时计划中某项的命令相同时，宿主把这次
//!   ToolCall 记为该项的检查证据：被测输入清单（磁盘版本）、命令、cwd、环境描述、输出与退出事实，以及按输出得出的分类。
//! - 条件结论只有通过／失败／未验证；执行事实与分类另行表达。exit 0 不证明需求已覆盖：需求条目没有命令，只有
//!   用户确认（人工验收）能支持它。
//! - 票 68：VerifyReport 每次按当前计划的必需条件重新核对；证据只在被测输入、方法、工具链与需求仍匹配、其后也没有
//!   恢复时复用。修复按 Task 累计限额与无进展停点，用户可以延长预算或带缺口结束（不是通过）。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::app::FileVersion;

/// 检查方法的种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckKind {
    /// 原始需求符合度：需要需求审阅或用户验收，没有命令。
    Requirement,
    Test,
    TypeCheck,
    Build,
    Lint,
    /// 说明文件或 README 提到的其他检查脚本。
    Script,
}

/// 计划条目的必需性。排除的条目记下理由，不执行，也不计为通过。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Necessity {
    Required,
    Supplementary,
    Excluded,
}

/// 计划条目的一项来源：从哪里发现、在哪一行、读取时的磁盘版本与原文摘录（已脱敏、截断）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanSource {
    /// 如 `package.json scripts.test`、`AGENTS.md`、`Turn 2 输入`。
    pub label: String,
    /// 相对 Workspace 根目录；需求输入为 None。
    pub path: Option<String>,
    pub line: Option<u32>,
    pub version: Option<FileVersion>,
    pub excerpt: String,
}

/// 用户对一个条目的调整：在哪个计划版本做出、调整后的必需性、改用的命令（None 为沿用发现的命令）与理由。
/// 之后重新发现时沿用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanAdjustment {
    pub version: u32,
    pub necessity: Necessity,
    pub command: Option<String>,
    pub reason: String,
}

/// 计划中的一项检查。`command` 为 None 时这一项没有可执行的入口（需求条目，或未发现脚本），保持未验证。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    /// 同一 Task 的各版本中稳定的标识，如 `script:test`、`requirement`。
    pub key: String,
    pub kind: CheckKind,
    pub command: Option<String>,
    pub necessity: Necessity,
    /// 为何是这个必需性、为何没有命令或为何排除。
    pub reason: String,
    pub sources: Vec<PlanSource>,
    pub adjustment: Option<PlanAdjustment>,
}

/// 计划版本从何而来。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlanOrigin {
    /// 受理该 Turn 时由宿主发现；来源 Turn 已彻底清除时为 None（票 130）。
    Discovered { turn_id: Option<String> },
    /// 用户调整了一个条目。
    Adjusted { item_key: String, reason: String },
}

/// Verification Plan 的一个版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VerificationPlan {
    pub plan_id: String,
    pub task_id: String,
    pub version: u32,
    pub origin: PlanOrigin,
    #[ts(type = "number")]
    pub created_at: i64,
    pub items: Vec<PlanItem>,
}

/// 用户调整计划中的一项。`based_on` 是用户看到的版本：计划其后已有新版本时不调整。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AdjustPlan {
    pub task_id: String,
    pub based_on: u32,
    pub item_key: String,
    pub necessity: Necessity,
    /// 改用的命令；None 为沿用当前命令。
    pub command: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AdjustOutcome {
    Adjusted { plan: VerificationPlan },
    Refused { reason: String },
}

/// 一项条目这次是否选入，及理由（依据最近一个 Run 的改动影响）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ItemSelection {
    pub item_key: String,
    pub selected: bool,
    pub reason: String,
}

/// 检查运行时的环境描述（安全处理后）：宿主为命令构造的环境变量（已脱敏）与登记的工具链。执行授权记在 ToolCall 上。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CheckEnvironment {
    pub variables: Vec<(String, String)>,
    /// 每个登记工具：种类、命令路径与实际文件。
    pub tools: Vec<String>,
}

/// 检查开始时的被测输入清单：Blob（JSON，路径→磁盘版本）、文件数与读不到的路径。范围与快速打开相同（Workspace
/// 内的忽略规则与 `node_modules` 不在其中）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InputManifest {
    pub blob_id: String,
    pub files: u32,
    pub unreadable: Vec<String>,
}

/// 能解析出的测试报告：格式与用例数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TestCounts {
    pub format: ReportFormat,
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReportFormat {
    Tap,
    NodeTest,
    Vitest,
    Jest,
}

/// 按执行事实与输出得出的分类。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CheckOutcome {
    /// 正常退出且没有失败；`counts` 为 None 时只有退出码作依据。
    Passed { counts: Option<TestCounts> },
    /// 断言失败或构建／类型／lint 规则违反。
    AssertionFailed { detail: String },
    /// 命令没能执行、找不到、被信号终止、结局未知或环境阻塞：不归因于代码。
    InfrastructureFailed { detail: String },
    /// 需要输出才能判断却没有输出，或报告不完整（截断、认得出框架却没有可解析的汇总）。
    MissingOutput { detail: String },
    /// 实际执行的用例为零。
    ZeroTests { detail: String },
    /// 必需条目的用例有跳过。
    RequiredSkip { skipped: u32 },
}

/// 条件结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Conclusion {
    Passed,
    Failed,
    Unverified,
}

/// 检查结果：分类、结论、报告中的用例数，以及检查期间变化了的输入（新出现的文件另列，不影响结论）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub outcome: CheckOutcome,
    pub conclusion: Conclusion,
    /// 检查期间内容改变或消失的被测输入：有它们时实际覆盖的版本不确定，结论不为通过。
    pub changed_during: Vec<String>,
    /// 检查期间新出现的文件（构建产物、生成文件等）。
    pub created_during: Vec<String>,
    pub problems: Vec<LocatedProblem>,
}

/// 输出中能定位到 Workspace 内文件:行的一条问题。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LocatedProblem {
    pub path: String,
    pub line: u32,
    pub column: Option<u32>,
    pub message: String,
}

/// ToolCall 的执行事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CheckExecution {
    Exited { exit_code: i32, signal: Option<i32> },
    NotStarted { detail: String },
    Unknown { detail: String },
}

/// 一份检查证据：对应计划版本与条目、关联的 ToolCall、实际命令、cwd、环境、被测输入、未保存缓冲与执行事实及结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CheckEvidence {
    pub tool_call_id: String,
    pub run_id: String,
    /// 本份证据所在 Run 的目标 Workspace ID（票 148 跨 Workspace Task 对齐）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    /// 本份证据所在目标 Workspace 的展示名称（末级目录名，票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_label: Option<String>,
    /// 本份证据所在目标 Workspace 是否已软移除（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_removed: Option<bool>,
    pub plan_version: u32,
    pub item_key: String,
    /// 检查时条目的必需性。
    pub necessity: Necessity,
    pub command: String,
    pub cwd: String,
    pub environment: CheckEnvironment,
    pub inputs: InputManifest,
    /// 检查时有未保存缓冲的文件（相对 Workspace 根目录）：证据只覆盖磁盘版本。
    pub unsaved: Vec<String>,
    pub execution: CheckExecution,
    /// ToolCall 的完整输出（Blob）；没有输出时为 None。
    pub output_blob: Option<String>,
    #[ts(type = "number")]
    pub started_at: i64,
    #[ts(type = "number")]
    pub ended_at: i64,
    pub result: CheckResult,
}

/// 问题条目此刻的状态：被测版本仍是磁盘现在的版本、文件其后已变或已删除、编辑器里有未保存缓冲。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProblemState {
    Current,
    Changed,
    Removed,
    Unsaved,
}

/// 问题面板中来自验证输出的一条：来源命令、证据、被测版本与此刻状态。只有 `Current` 计入徽标。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VerificationProblem {
    pub problem: LocatedProblem,
    /// 问题所在文件所属的 Workspace ID（票 148 跨 Workspace 导航定位）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    /// 问题所在 Workspace 的展示名称（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_label: Option<String>,
    /// 问题所在 Workspace 是否已软移除（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_removed: Option<bool>,
    pub item_key: String,
    pub kind: CheckKind,
    pub command: String,
    pub tool_call_id: String,
    pub tested: Option<FileVersion>,
    pub state: ProblemState,
}

// —— 票 68：完成判断、证据复用与有限修复 ——

/// 完成判断中的一项：当前计划条目此刻的条件结论、依据，以及最近的证据为何不再适用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ItemJudgment {
    pub item_key: String,
    pub kind: CheckKind,
    /// 当前计划中的必需性。
    pub necessity: Necessity,
    pub conclusion: Conclusion,
    /// 结论的依据：复用的证据及理由、尚未检查、证据已失效、待用户验收等。
    pub basis: String,
    /// 采用的证据（检查证据为 ToolCall，用户确认为确认记录）；没有适用的证据时为 None。
    pub evidence: Option<String>,
    /// 该缺口原先采用的证据（ToolCall）是否已随追踪彻底清除被删去（票 130、票 135）；
    /// 由宿主以结构化字段给出，界面不再匹配 `stale` 里的文案。
    #[serde(default)]
    pub evidence_erased: bool,
    /// 最近的证据不再适用于当前对象的原因（相关文件、方法、依赖、配置、环境、需求变化或恢复）；仍适用时为空。
    pub stale: Vec<String>,
    /// 此刻重跑这一检查会被拒绝的原因与下一步（相同输入上的已知结果、结局未知、修复已停止）；可以运行时为 None。
    pub held: Option<String>,
}

/// VerifyReport：按当前计划的必需条件逐项重新核对的整体结论，每次读取时重算，不沿用旧的整体结论。与 Run 结束、
/// 改动接受分别表达。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub plan_version: u32,
    /// 所有必需条件都有适用证据支持通过时为通过；任一失败为失败；其余未验证。
    pub conclusion: Conclusion,
    pub items: Vec<ItemJudgment>,
    /// 未通过的必需条件（条目 key）。
    pub gaps: Vec<String>,
    /// 此刻有未保存缓冲的文件（相对 Workspace 根目录）：结论只覆盖磁盘版本。
    pub unsaved: Vec<String>,
    #[ts(type = "number")]
    pub judged_at: i64,
}

/// 用户带缺口结束 Task：所针对的计划版本、理由、当时的整体结论与未通过的条件。它不是 Verification 通过，
/// 不改写结论，也不豁免 durio 自身的阶段门槛。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GapAcceptance {
    pub task_id: String,
    pub plan_version: u32,
    pub reason: String,
    pub conclusion: Conclusion,
    pub gaps: Vec<ItemJudgment>,
    #[ts(type = "number")]
    pub accepted_at: i64,
}

/// 用户明确带缺口结束 Task。`based_on` 是用户看到的计划版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndWithGaps {
    pub task_id: String,
    pub based_on: u32,
    pub reason: String,
}

/// 用户确认需求条目已满足（人工验收），针对用户看到的计划版本与此刻的磁盘内容。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmRequirement {
    pub task_id: String,
    pub based_on: u32,
    pub item_key: String,
    pub note: String,
}

/// 用户延长 Task 的修复预算（每次按固定增量）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExtendRepair {
    pub task_id: String,
    pub reason: String,
}

/// 用户在 Verification 面板上的决定（带缺口结束、确认需求、延长预算）：已记下，或拒绝及原因。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DecisionOutcome {
    Recorded,
    Refused { reason: String },
}

/// 修复的限额或用量：复验轮数、自修复开始起的分钟数、ModelRequest 次数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RepairBudget {
    pub rounds: u32,
    pub minutes: u32,
    pub model_requests: u32,
}

/// 用户的一次预算延长。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RepairGrant {
    pub reason: String,
    pub added: RepairBudget,
    #[ts(type = "number")]
    pub granted_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RepairStopKind {
    Rounds,
    Deadline,
    ModelRequests,
    NoProgress,
}

/// 修复为何停止与下一步。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RepairStop {
    pub kind: RepairStopKind,
    pub reason: String,
    pub next: String,
}

/// Task 的修复状态：从第一份未通过的证据开始计，跨 Run 与 Turn 累计，只有用户延长才增加限额。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RepairState {
    /// 第一份未通过的证据结束的时刻；还没有时为 None（修复尚未开始）。
    #[ts(type = "number | null")]
    pub started_at: Option<i64>,
    /// 默认限额加上用户的延长。
    pub limit: RepairBudget,
    pub used: RepairBudget,
    /// 最近一次延长之后连续没有进展（失败没有减少）的复验轮数。
    pub stalled: u32,
    pub stop: Option<RepairStop>,
    pub grants: Vec<RepairGrant>,
}

/// 一个 Task 的 Verification：当前计划、按改动影响的选择、各条目最近的证据与问题面板条目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VerificationView {
    pub task_id: String,
    /// 最近一个 Run（选择依据它的改动）。
    pub run_id: String,
    /// 本 Task 所属 Project ID（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    /// 最近一个 Run 的目标 Workspace ID（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_id: Option<String>,
    /// 最近一个 Run 的目标 Workspace 展示名称（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_label: Option<String>,
    /// 最近一个 Run 的目标 Workspace 是否已软移除（票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_removed: Option<bool>,
    /// None：该 Task 还没有计划（早于票 67 的 Task，或计划没能保存）。
    pub plan: Option<VerificationPlan>,
    pub selection: Vec<ItemSelection>,
    /// 每个条目最近的一份证据（可能来自较早的计划版本或 Run）。
    pub latest: Vec<CheckEvidence>,
    pub problems: Vec<VerificationProblem>,
    /// 票 68：按当前计划重新核对的完成判断；没有计划时为 None。
    pub report: Option<VerifyReport>,
    pub repair: RepairState,
    /// 用户带缺口结束的记录（按时间）；保留缺口，不改写结论。
    pub acceptances: Vec<GapAcceptance>,
}

// —— 票 75：Task 结果率 ——

/// 一个 Task 在结果率里的归类：有 Run 仍在受理或执行中为未完成；没有计划为缺 Verification；其余按此刻重算的
/// VerifyReport 结论。Run 完成、HTTP 成功或 Run 的次数都不参与归类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TaskOutcome {
    InProgress,
    NoPlan,
    Passed,
    Failed,
    Unverified,
}

/// 结果率中的一个 Task：受理时刻、Run 数、归类及其依据的计划版本，以及用户是否带缺口结束过（不改变归类）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskResult {
    pub task_id: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub run_count: u32,
    pub outcome: TaskOutcome,
    /// 归类依据的计划版本；没有计划时为 None。
    pub plan_version: Option<u32>,
    pub ended_with_gaps: bool,
    /// 该 Task 涉及的各目标 Workspace 展示名称（去重、按 Run 顺序，票 148）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub workspace_labels: Option<Vec<String>>,
}

/// 一个 Workspace 或 Project 全部 Task 的结果（按受理时间），在 `judged_at` 重算。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TaskResults {
    pub workspace_id: String,
    /// 按项目查询时的 Project ID（票 148）；按单 Workspace 查询时为 None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    pub tasks: Vec<TaskResult>,
    #[ts(type = "number")]
    pub judged_at: i64,
}
