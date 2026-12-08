// Verification 面板（票 67）的纯视图：计划条目的来源、必需性、选择与最近的证据，问题面板中来自验证输出的条目，
// 以及调整请求。展示的一切都来自宿主读回的 VerificationView；这里只决定怎样显示。
import type {
  AdjustOutcome,
  AdjustPlan,
  CheckEvidence,
  CheckExecution,
  CheckKind,
  CheckOutcome,
  Conclusion,
  ConfirmRequirement,
  DecisionOutcome,
  EndWithGaps,
  ExtendRepair,
  ItemJudgment,
  Necessity,
  PlanItem,
  PlanSource,
  ProblemState,
  RepairBudget,
  TaskOutcome,
  TaskResults,
  VerificationProblem,
  VerificationView,
} from '@durio/protocol';
import type { Position } from './editorView.ts';

export const VERIFICATION_NOTE =
  '计划由宿主从当前需求、说明文件、README、package.json 与配置生成，不需要审批；项目文本、脚本输出与报告不能改变权限或验收规则。' +
  '检查由 Agent 经同一 bash 工具、授权与隔离路径执行，命令与计划一致时记为证据。exit 0 不证明需求已覆盖。';

export type Tone = 'ok' | 'err' | 'active' | 'muted';

export type EvidenceCell = { conclusion: string; tone: Tone; outcome: string; facts: string; notes: string[] };

export type ItemRow = {
  key: string;
  kind: string;
  command: string;
  necessity: string;
  reason: string;
  selection: string;
  sources: string[];
  adjustment: string;
  evidence: EvidenceCell;
};

const KIND: Record<CheckKind, string> = {
  requirement: '需求符合度',
  test: '测试',
  typeCheck: '类型检查',
  build: '构建',
  lint: 'Lint',
  script: '脚本',
};

export const NECESSITY: Record<Necessity, string> = { required: '必需', supplementary: '补充', excluded: '排除' };

const CONCLUSION: Record<Conclusion, [string, Tone]> = {
  passed: ['通过', 'ok'],
  failed: ['失败', 'err'],
  unverified: ['未验证', 'active'],
};

const PROBLEM_STATE: Record<ProblemState, string> = {
  current: '当前',
  changed: '文件其后已变（过期）',
  removed: '文件已删除（过期）',
  unsaved: '有未保存缓冲（与被测版本可能不同）',
};

const FORMAT = { tap: 'TAP', nodeTest: 'node --test', vitest: 'vitest', jest: 'jest' } as const;

const head = (id: string) => id.slice(0, 8);

export function planHeading(view: VerificationView | null): string {
  if (!view) return '还没有 Run：发出任务后显示 Verification Plan。';
  const workspace = view.workspaceLabel
    ? ` · 工作目录 ${view.workspaceLabel}${view.workspaceRemoved ? '（已移除）' : ''}`
    : '';
  const task = `Task ${head(view.taskId)}${workspace}`;
  const plan = view.plan;
  if (!plan) return `${task}：没有 Verification Plan（早于票 67 的任务，或计划没能保存）。`;
  const origin =
    plan.origin.kind === 'discovered'
      ? plan.origin.turnId === null
        ? '自动发现（来源 Turn 已彻底清除）'
        : '受理 Turn 时由宿主发现'
      : `用户调整 ${plan.origin.itemKey}：${plan.origin.reason}`;
  return `${task} · 计划 v${plan.version}（${origin}）`;
}

export function itemRows(view: VerificationView | null): ItemRow[] {
  if (!view?.plan) return [];
  return view.plan.items.map((item) => {
    const selected = view.selection.find((s) => s.itemKey === item.key);
    const judgment = view.report?.items.find((j) => j.itemKey === item.key);
    const matchedEvidence =
      (view.workspaceId
        ? view.latest.find((e) => e.itemKey === item.key && e.workspaceId === view.workspaceId)
        : undefined) ?? view.latest.find((e) => e.itemKey === item.key);
    return {
      key: item.key,
      kind: KIND[item.kind],
      command: commandText(item),
      necessity: NECESSITY[item.necessity],
      reason: item.reason,
      selection: selected ? `${selected.selected ? '选入' : '未选'}：${selected.reason}` : '',
      sources: item.sources.map(sourceText),
      adjustment: adjustmentText(item),
      evidence: item.kind === 'requirement' ? requirementCell(judgment) : checkCell(judgment, matchedEvidence),
    };
  });
}

/** 票 148：同一跨 Workspace Task 在其他工作目录留下的检查证据（不随切根而遗漏）。 */
export type CrossWorkspaceEvidenceRow = {
  key: string;
  workspaceLabel: string;
  workspaceRemoved: boolean;
  itemKey: string;
  command: string;
  conclusion: string;
  tone: Tone;
  facts: string;
  notes: string[];
};

export function crossWorkspaceEvidenceRows(view: VerificationView | null): CrossWorkspaceEvidenceRow[] {
  if (!view?.workspaceId) return [];
  return view.latest
    .filter((e) => e.workspaceId !== undefined && e.workspaceId !== view.workspaceId)
    .map((e) => {
      const [conclusion, tone] = CONCLUSION[e.result.conclusion];
      const workspaceLabel = e.workspaceLabel ?? e.workspaceId ?? '';
      return {
        key: `${e.workspaceId}:${e.itemKey}:${e.toolCallId}`,
        workspaceLabel,
        workspaceRemoved: e.workspaceRemoved ?? false,
        itemKey: e.itemKey,
        command: e.command,
        conclusion,
        tone,
        facts: [
          `历史证据（来自其他工作目录）：${outcomeText(e.result.outcome)}`,
          executionText(e.execution),
          `计划 v${e.planVersion}`,
          `Run ${head(e.runId)}`,
          `ToolCall ${head(e.toolCallId)}`,
          `被测输入 ${e.inputs.files} 个文件`,
        ].join(' · '),
        notes: notes(e),
      };
    });
}

function commandText(item: PlanItem): string {
  if (item.command) return item.command;
  return item.kind === 'requirement' ? '没有命令（需求审阅或用户验收）' : '没有可执行的命令';
}

/** `路径:行 @版本 · 说明 · 摘录`；没有路径的来源（需求输入）只有说明与摘录。 */
function sourceText(source: PlanSource): string {
  const parts = source.path
    ? [
        `${source.path}${source.line ? `:${source.line}` : ''}${source.version ? ` @${head(source.version.sha256)}` : ''}`,
        source.label === source.path ? '' : source.label,
      ]
    : [source.label];
  return [...parts, source.excerpt].filter(Boolean).join(' · ');
}

function adjustmentText(item: PlanItem): string {
  const adjusted = item.adjustment;
  if (!adjusted) return '';
  const command = adjusted.command ? `，命令 ${adjusted.command}` : '';
  return `v${adjusted.version} 用户调整：${NECESSITY[adjusted.necessity]}${command}（${adjusted.reason}）`;
}

const REQUIREMENT: EvidenceCell = {
  conclusion: '未验证',
  tone: 'active',
  outcome: '需要需求审阅或用户验收；exit 0 不证明需求覆盖',
  facts: '',
  notes: [],
};

function requirementCell(judgment: ItemJudgment | undefined): EvidenceCell {
  if (!judgment) return REQUIREMENT;
  return { ...judgedCell(judgment), facts: judgment.evidence ? `用户确认 ${head(judgment.evidence)}` : '' };
}

const UNJUDGED: EvidenceCell = {
  conclusion: '未判断',
  tone: 'muted',
  outcome: '当前完成判断不含这一条目',
  facts: '',
  notes: [],
};

/**
 * 命令条目：结论只取宿主按当前计划重算的判断（票 68，与 VerifyReport 同一份），检查证据自身的结论不进入这一行；
 * 最近的证据只作事实列出，没被当前判断采用时标为历史。
 */
function checkCell(judgment: ItemJudgment | undefined, evidence: CheckEvidence | undefined): EvidenceCell {
  const current = judgment ? judgedCell(judgment) : UNJUDGED;
  if (!evidence) return current;
  const label = judgment?.evidence === evidence.toolCallId ? '采用的证据' : '历史证据（不计入当前结论）';
  const workspace = evidence.workspaceLabel
    ? `工作目录 ${evidence.workspaceLabel}${evidence.workspaceRemoved ? '（已移除）' : ''}`
    : '';
  const facts = [
    `${label}：${outcomeText(evidence.result.outcome)}`,
    workspace,
    executionText(evidence.execution),
    `计划 v${evidence.planVersion}`,
    `Run ${head(evidence.runId)}`,
    `ToolCall ${head(evidence.toolCallId)}`,
    `被测输入 ${evidence.inputs.files} 个文件`,
  ]
    .filter(Boolean)
    .join(' · ');
  return { ...current, facts, notes: [...current.notes, ...notes(evidence)] };
}

function judgedCell(judgment: ItemJudgment): EvidenceCell {
  const row = judgmentRow(judgment);
  return {
    conclusion: row.conclusion,
    tone: row.tone,
    outcome: row.basis,
    facts: '',
    notes: [...row.stale, row.held].filter(Boolean),
  };
}

function executionText(execution: CheckExecution): string {
  switch (execution.kind) {
    case 'exited':
      return execution.signal === null ? `退出码 ${execution.exitCode}` : `信号 ${execution.signal}`;
    case 'notStarted':
      return `未执行：${execution.detail}`;
    case 'unknown':
      return `结局未知：${execution.detail}`;
  }
}

function outcomeText(outcome: CheckOutcome): string {
  switch (outcome.kind) {
    case 'passed': {
      const c = outcome.counts;
      if (!c) return '通过：只有退出码作依据';
      return `通过：${FORMAT[c.format]} 报告 通过 ${c.passed}／失败 ${c.failed}／跳过 ${c.skipped}（共 ${c.total}）`;
    }
    case 'assertionFailed':
      return `断言失败或规则违反：${outcome.detail}`;
    case 'infrastructureFailed':
      return `基础设施失败：${outcome.detail}`;
    case 'missingOutput':
      return `缺输出：${outcome.detail}`;
    case 'zeroTests':
      return `零测试：${outcome.detail}`;
    case 'requiredSkip':
      return `必需项有 ${outcome.skipped} 个用例跳过`;
  }
}

function notes(evidence: CheckEvidence): string[] {
  const { unsaved, result, inputs } = evidence;
  const list = (paths: string[]) => paths.join('、');
  return [
    unsaved.length ? `检查时有未保存缓冲：${list(unsaved)}；证据只覆盖磁盘版本` : '',
    result.changedDuring.length ? `检查期间被测输入改变：${list(result.changedDuring)}；实际覆盖的版本不确定` : '',
    result.createdDuring.length ? `检查期间新出现：${list(result.createdDuring)}` : '',
    inputs.unreadable.length ? `读不到、未列入被测输入：${list(inputs.unreadable)}` : '',
  ].filter(Boolean);
}

export type ProblemRow = {
  key: string;
  where: string;
  message: string;
  source: string;
  state: string;
  stale: boolean;
  /** 过期条目以弱化颜色显示。 */
  color: 'text-muted' | 'text-body';
  path: string;
  at: Position;
  workspaceId?: string;
  workspaceLabel?: string;
  workspaceRemoved?: boolean;
};

export function verificationProblems(view: VerificationView | null): {
  heading: string;
  badge: number;
  note: string;
  items: ProblemRow[];
} {
  const items = (view ? view.problems : []).map(problemRow);
  return {
    heading: '问题 · 验证输出',
    badge: items.filter((i) => !i.stale).length,
    note: '来自各检查最近一次的输出中能定位到文件:行的条目，不是持续运行的语言服务；文件其后改变或有未保存缓冲的条目标为过期，不计入徽标。',
    items,
  };
}

function problemRow(p: VerificationProblem, index: number): ProblemRow {
  const { path, line, column, message } = p.problem;
  const tested = p.tested ? head(p.tested.sha256) : '未知';
  const wsPrefix = p.workspaceLabel ? `[${p.workspaceLabel}${p.workspaceRemoved ? '（已移除）' : ''}] ` : '';
  return {
    key: `${p.toolCallId}:${index}`,
    where: `${wsPrefix}${path}:${line}${column === null ? '' : `:${column}`}`,
    message,
    source: `${KIND[p.kind]} · ${p.command} · 被测版本 ${tested}`,
    state: PROBLEM_STATE[p.state],
    stale: p.state !== 'current',
    color: p.state === 'current' ? 'text-body' : 'text-muted',
    path,
    at: { line, column: column === null ? 1 : column, ...(p.tested && { version: p.tested }) },
    ...(p.workspaceId !== undefined ? { workspaceId: p.workspaceId } : {}),
    ...(p.workspaceLabel !== undefined ? { workspaceLabel: p.workspaceLabel } : {}),
    ...(p.workspaceRemoved !== undefined ? { workspaceRemoved: p.workspaceRemoved } : {}),
  };
}

export type AdjustForm = { necessity: Necessity; command: string; reason: string };

/** 调整请求：基于正在显示的计划版本；空命令为沿用当前命令。理由由宿主再核对。 */
export function adjustRequest(
  view: VerificationView,
  itemKey: string,
  form: AdjustForm,
): AdjustPlan | { error: string } {
  if (!view.plan) return { error: '还没有 Verification Plan' };
  const reason = form.reason.trim();
  if (!reason) return { error: '调整需要理由' };
  return {
    taskId: view.taskId,
    basedOn: view.plan.version,
    itemKey,
    necessity: form.necessity,
    command: form.command.trim() ? form.command : null,
    reason,
  };
}

/**
 * 提交一项调整：形成请求（显示中的计划版本）并交给宿主。返回要显示的问题（请求不成立或宿主拒绝的原因）；调整成功为
 * undefined。
 */
export async function submitAdjust(
  adjust: (request: AdjustPlan) => Promise<AdjustOutcome>,
  view: VerificationView | null,
  itemKey: string,
  form: AdjustForm,
): Promise<string | undefined> {
  if (!view) return '还没有 Verification Plan';
  const request = adjustRequest(view, itemKey, form);
  if ('error' in request) return request.error;
  const outcome = await adjust(request);
  return outcome.kind === 'refused' ? outcome.reason : undefined;
}

// —— 票 68：VerifyReport、修复预算与用户决定 ——

export const REPORT_NOTE =
  'VerifyReport 与 Run 结束、改动接受分开表达：Run 已结束不等于通过，接受改动也不改变这里的结论。' +
  '每次读取都按当前计划的必需条件重新核对；最近的证据只在被测输入、方法、工具链与需求仍匹配且其后没有恢复时复用。';

export type ReportRow = {
  key: string;
  label: string;
  conclusion: string;
  tone: Tone;
  basis: string;
  stale: string[];
  held: string;
};

export type ReportCell = {
  heading: string;
  tone: Tone;
  gaps: string;
  unsaved: string;
  rows: ReportRow[];
  acceptances: string[];
  canEnd: boolean;
  canConfirm: boolean;
};

const VERDICT: Record<Conclusion, [string, Tone]> = {
  passed: ['全部必需条件通过', 'ok'],
  failed: ['有必需条件失败，未完成', 'err'],
  unverified: ['有必需条件未验证，未完成', 'active'],
};

const EMPTY_REPORT: Omit<ReportCell, 'heading'> = {
  tone: 'muted',
  gaps: '',
  unsaved: '',
  rows: [],
  acceptances: [],
  canEnd: false,
  canConfirm: false,
};

/** 完成判断：整体结论、各条目的依据与失效原因、缺口、未保存缓冲与带缺口结束的记录。 */
export function reportView(view: VerificationView | null): ReportCell {
  if (!view) return { heading: 'VerifyReport：还没有 Run', ...EMPTY_REPORT };
  const report = view.report;
  if (!report) return { heading: 'VerifyReport：没有计划，无法判断完成', ...EMPTY_REPORT };
  const [verdict, tone] = VERDICT[report.conclusion];
  const requirement = report.items.find((i) => i.kind === 'requirement');
  return {
    heading: `VerifyReport（计划 v${report.planVersion}）：${verdict}`,
    tone,
    gaps: report.gaps.length ? `未通过的必需条件：${report.gaps.join('、')}` : '',
    unsaved: report.unsaved.length ? `有未保存缓冲：${report.unsaved.join('、')}；结论只覆盖磁盘版本` : '',
    rows: report.items.map(judgmentRow),
    acceptances: view.acceptances.map((a) => {
      // 票 130、票 135：由宿主给出的结构化字段判断证据是否已彻底清除，不匹配自由文案。
      const gone = a.gaps.filter((g) => g.evidenceErased).map((g) => g.itemKey);
      return (
        `用户带缺口结束（计划 v${a.planVersion}，当时结论：${CONCLUSION[a.conclusion][0]}；理由：${a.reason}）。` +
        `缺口：${a.gaps.map((g) => g.itemKey).join('、')}。` +
        (gone.length > 0 ? `证据已彻底清除：${gone.join('、')}。` : '') +
        '这不是 Verification 通过，也不豁免 durio 的阶段门槛。'
      );
    }),
    canEnd: report.conclusion !== 'passed',
    canConfirm: requirement !== undefined && requirement.conclusion !== 'passed',
  };
}

function judgmentRow(j: ItemJudgment): ReportRow {
  const [conclusion, tone] = CONCLUSION[j.conclusion];
  return {
    key: j.itemKey,
    label: `${KIND[j.kind]} · ${NECESSITY[j.necessity]}`,
    conclusion,
    tone,
    basis: j.basis,
    stale: j.stale.map((r) => `证据已失效：${r}`),
    held: j.held ? `不会重跑：${j.held}` : '',
  };
}

export type RepairCell = { summary: string; stop: string; grants: string[]; canExtend: boolean };

const budgetText = (b: RepairBudget, sign = '') =>
  `${sign}${b.rounds} 轮／${sign}${b.minutes} 分钟／${sign}${b.modelRequests} 次 ModelRequest`;

/** 修复预算：用量对限额、无进展轮数、停止原因与下一步、用户的延长。 */
export function repairView(view: VerificationView | null): RepairCell {
  if (!view) return { summary: '', stop: '', grants: [], canExtend: false };
  const { startedAt, limit, used, stalled, stop, grants } = view.repair;
  const summary =
    startedAt === null
      ? `修复尚未开始（限额 ${budgetText(limit)}，按 Task 累计，不因重试或新请求重置）`
      : `修复：已用 ${used.rounds}／${limit.rounds} 轮 · ${used.minutes}／${limit.minutes} 分钟 · ` +
        `${used.modelRequests}／${limit.modelRequests} 次 ModelRequest · 连续 ${stalled} 轮没有进展`;
  return {
    summary,
    stop: stop ? `已停止：${stop.reason}。下一步：${stop.next}` : '',
    grants: grants.map((g) => `用户延长 ${budgetText(g.added, '+')}：${g.reason}`),
    canExtend: startedAt !== null,
  };
}

export type Decision = 'end' | 'confirm' | 'extend';

const COMMAND: Record<Decision, string> = {
  end: 'end_with_gaps',
  confirm: 'confirm_requirement',
  extend: 'extend_repair',
};

export type DecisionForm = { kind: Decision; label: string; hint: string };

/** 此刻可以做出的用户决定：需求未通过时确认需求，修复已开始时延长预算，有缺口时带缺口结束。 */
export function decisionForms(view: VerificationView | null): DecisionForm[] {
  const report = reportView(view);
  const forms: [boolean, DecisionForm][] = [
    [report.canConfirm, { kind: 'confirm', label: '确认需求已满足', hint: '确认了什么' }],
    [repairView(view).canExtend, { kind: 'extend', label: '延长修复预算（+3 轮／+30 分钟／+20 次）', hint: '理由' }],
    [report.canEnd, { kind: 'end', label: '带缺口结束任务', hint: '理由' }],
  ];
  return forms.filter(([available]) => available).map(([, form]) => form);
}

/** 用户决定的请求：带缺口结束与确认需求基于正在显示的计划版本；文本由宿主再核对。 */
export function decisionRequest(
  view: VerificationView,
  kind: Decision,
  text: string,
): EndWithGaps | ConfirmRequirement | ExtendRepair | { error: string } {
  if (!view.plan) return { error: '还没有 Verification Plan' };
  const said = text.trim();
  if (!said) return { error: '需要填写理由或说明' };
  const { taskId } = view;
  const basedOn = view.plan.version;
  switch (kind) {
    case 'end':
      return { taskId, basedOn, reason: said };
    case 'confirm':
      return { taskId, basedOn, itemKey: 'requirement', note: said };
    case 'extend':
      return { taskId, reason: said };
  }
}

/** 提交一项决定；返回要显示的问题（请求不成立或宿主拒绝的原因），记下时为 undefined。 */
export async function submitDecision(
  send: (command: string, request: unknown) => Promise<DecisionOutcome>,
  view: VerificationView | null,
  kind: Decision,
  text: string,
): Promise<string | undefined> {
  if (!view) return '还没有 Verification Plan';
  const request = decisionRequest(view, kind, text);
  if ('error' in request) return request.error;
  const outcome = await send(COMMAND[kind], request);
  return outcome.kind === 'refused' ? outcome.reason : undefined;
}

/** 票 75：Task 结果率。分子、分母与缺口都来自宿主按 Verification 重算的归类（票 15「用量、响应时间与成功率」）。 */
export interface ResultRateCell {
  heading: string;
  scope: string;
  basis: string;
  gaps: string[];
}

const RESULT_BASIS = '分子：此刻 VerifyReport 通过的 Task；分母：通过或失败的 Task（Run 完成、HTTP 200 不计为通过）';

const EXCLUDED: [TaskOutcome, string][] = [
  ['unverified', '待验证'],
  ['noPlan', '缺 Verification'],
  ['inProgress', '未完成'],
];

/** 分母为 0 时说无可用结果，不显示 0% 或 100%；未计入分母的 Task 与带缺口结束的 Task 分别说明。 */
export function resultRate(results: TaskResults | null): ResultRateCell {
  if (!results) return { heading: 'Task 结果率：尚未读取', scope: '', basis: RESULT_BASIS, gaps: [] };
  const { tasks } = results;
  const count = (outcome: TaskOutcome) => tasks.filter((t) => t.outcome === outcome).length;
  const passed = count('passed');
  const denominator = passed + count('failed');
  const heading =
    denominator === 0
      ? 'Task 结果率：无可用结果（分母为 0）'
      : `Task 结果率：${passed} / ${denominator}（${Math.round((passed / denominator) * 100)}%）`;
  const excluded = EXCLUDED.flatMap(([outcome, label]) =>
    count(outcome) === 0 ? [] : [`${count(outcome)} 个${label}`],
  );
  const ended = tasks.filter((t) => t.endedWithGaps).length;
  const gaps = [
    ...(excluded.length === 0 ? [] : [`未计入分母：${excluded.join('、')}`]),
    ...(ended === 0 ? [] : [`${ended} 个 Task 带缺口结束：仍按其结论归类，不计为通过`]),
  ];
  return { heading, scope: resultScope(results), basis: RESULT_BASIS, gaps };
}

function resultScope({ tasks, judgedAt, projectId }: TaskResults): string {
  const unit = projectId ? '当前项目（跨工作目录）' : '当前 Workspace ';
  if (tasks.length === 0) return `对象：${unit}还没有 Task`;
  const at = (ms: number) => new Date(ms).toISOString();
  const times = tasks.map((t) => t.createdAt);
  return (
    `对象：${unit}的 ${tasks.length} 个 Task，每个 Task 计一次，不按 Run 数计 · ` +
    `时间：受理于 ${at(Math.min(...times))} 至 ${at(Math.max(...times))} · 判断于 ${at(judgedAt)}`
  );
}

// —— 票 184：VerifyReport (.du-vr) 汇总与分节纯投影 ——

export type VerifyReportSummary = {
  readonly passed: number;
  readonly failed: number;
  readonly unverified: number;
  readonly hasPlan: boolean;
  readonly planVersion: number | null;
  readonly verdictLabel: string;
  readonly verdictTone: Tone;
};

function countJudgments(items: readonly ItemJudgment[]): { passed: number; failed: number; unverified: number } {
  let passed = 0;
  let failed = 0;
  let unverified = 0;
  for (const item of items) {
    if (item.conclusion === 'passed') passed += 1;
    else if (item.conclusion === 'failed') failed += 1;
    else unverified += 1;
  }
  return { passed, failed, unverified };
}

/** 基于单源 `report.items`（ItemJudgment）统计通过／失败／未验证计数，不重算业务结论。 */
export function verifyReportSummary(view: VerificationView | null): VerifyReportSummary {
  if (!view?.report) {
    const plan = view ? view.plan : null;
    return {
      passed: 0,
      failed: 0,
      unverified: 0,
      hasPlan: plan !== null,
      planVersion: plan ? plan.version : null,
      verdictLabel: view ? '没有计划，无法判断完成' : '还没有 Run',
      verdictTone: 'muted',
    };
  }
  const counts = countJudgments(view.report.items);
  const [verdictLabel, verdictTone] = VERDICT[view.report.conclusion];
  return {
    ...counts,
    hasPlan: true,
    planVersion: view.report.planVersion,
    verdictLabel,
    verdictTone,
  };
}

/** 将验证条目拆分为「自动检查项」与「需求关联项」两节，供 `.du-vr-sec` 渲染。 */
export function splitVerificationItems(rows: readonly ItemRow[]): {
  readonly checks: readonly ItemRow[];
  readonly requirements: readonly ItemRow[];
} {
  const checks: ItemRow[] = [];
  const requirements: ItemRow[] = [];
  for (const row of rows) {
    if (row.kind === KIND.requirement) requirements.push(row);
    else checks.push(row);
  }
  return { checks, requirements };
}
