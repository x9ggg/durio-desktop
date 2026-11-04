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
  Necessity,
  PlanItem,
  PlanSource,
  ProblemState,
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
  const task = `Task ${head(view.taskId)}`;
  const plan = view.plan;
  if (!plan) return `${task}：没有 Verification Plan（早于票 67 的任务，或计划没能保存）。`;
  const origin =
    plan.origin.kind === 'discovered'
      ? '受理 Turn 时由宿主发现'
      : `用户调整 ${plan.origin.itemKey}：${plan.origin.reason}`;
  return `${task} · 计划 v${plan.version}（${origin}）`;
}

export function itemRows(view: VerificationView | null): ItemRow[] {
  if (!view?.plan) return [];
  return view.plan.items.map((item) => {
    const selected = view.selection.find((s) => s.itemKey === item.key);
    const evidence = view.latest.find((e) => e.itemKey === item.key);
    return {
      key: item.key,
      kind: KIND[item.kind],
      command: commandText(item),
      necessity: NECESSITY[item.necessity],
      reason: item.reason,
      selection: selected ? `${selected.selected ? '选入' : '未选'}：${selected.reason}` : '',
      sources: item.sources.map(sourceText),
      adjustment: adjustmentText(item),
      evidence: item.kind === 'requirement' ? REQUIREMENT : evidenceCell(evidence),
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

function evidenceCell(evidence: CheckEvidence | undefined): EvidenceCell {
  if (!evidence) return { conclusion: '未验证', tone: 'muted', outcome: '还没有检查证据', facts: '', notes: [] };
  const [conclusion, tone] = CONCLUSION[evidence.result.conclusion];
  const facts = [
    executionText(evidence.execution),
    `计划 v${evidence.planVersion}`,
    `Run ${head(evidence.runId)}`,
    `ToolCall ${head(evidence.toolCallId)}`,
    `被测输入 ${evidence.inputs.files} 个文件`,
  ].join(' · ');
  return { conclusion, tone, outcome: outcomeText(evidence.result.outcome), facts, notes: notes(evidence) };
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
  return {
    key: `${p.toolCallId}:${index}`,
    where: `${path}:${line}${column === null ? '' : `:${column}`}`,
    message,
    source: `${KIND[p.kind]} · ${p.command} · 被测版本 ${tested}`,
    state: PROBLEM_STATE[p.state],
    stale: p.state !== 'current',
    color: p.state === 'current' ? 'text-body' : 'text-muted',
    path,
    at: { line, column: column === null ? 1 : column, ...(p.tested && { version: p.tested }) },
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
  const command = form.command.trim();
  return {
    taskId: view.taskId,
    basedOn: view.plan.version,
    itemKey,
    necessity: form.necessity,
    command: command || null,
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
