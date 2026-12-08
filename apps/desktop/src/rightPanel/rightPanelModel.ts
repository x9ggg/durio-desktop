// 右侧可折叠 4 Tab 面板纯投影与宽度状态机（票 168；零 DOM 依赖）。
// 所有状态、工具调用、Git 效果、停止未决与用量/参考费用结论均取自既有单源 *View.ts，绝不重算业务结论。
import type { PriceBook, RunDetail, RunSummary, ToolCallView } from '@durio/protocol';
import { restartNote } from '../approvalView.ts';
import { CLEARED } from '../contentCleanupView.ts';
import { attemptCost, attemptCostLines, type AttemptCost } from '../costView.ts';
import { gitEffectFacts } from '../gitEffectView.ts';
import { pauseLine } from '../pauseView.ts';
import {
  bindingFacts,
  classifyToolCategory,
  describeRun,
  describeToolCall,
  formatDurationMs,
  requestSources,
  stopView,
  summarizeToolTarget,
  type ChatToolCategory,
  type Tone,
} from '../runView.ts';
import { turnContextView, type ContextBreakdown } from '../turnContextView.ts';
import type { StepKind } from '../ui/index.ts';
import { requestUsage, type UsageSummary } from '../usageView.ts';

export const RIGHT_PANEL_WIDTH_STANDARD = 320;
export const RIGHT_PANEL_WIDTH_WIDE = 440;

export type RightPanelWidthMode = 'auto' | 'standard' | 'wide';

export type RightPanelWidthState = {
  readonly mode: RightPanelWidthMode;
  readonly autoWide: boolean;
};

export const INITIAL_RIGHT_PANEL_WIDTH: RightPanelWidthState = {
  mode: 'auto',
  autoWide: false,
};

export type ResolvedRightPanelWidth = {
  readonly wide: boolean;
  readonly widthPx: 320 | 440;
  readonly autoWidened: boolean;
  readonly toggleLabel: string;
};

export type ProcessToolStep = {
  readonly id: string;
  readonly seq: number;
  readonly tool: string;
  readonly label: string;
  readonly tone: Tone;
  readonly detail: string;
  readonly restart: string;
  readonly commandSummary: string;
  readonly gitEffectBadges: readonly string[];
  readonly facts: readonly [string, string][];
  readonly focused: boolean;
  readonly stepKind: StepKind;
  readonly verb: string;
  readonly target: string;
  readonly stepState: 'done' | 'running' | 'failed';
  readonly durationText: string | null;
};

export type ProcessTabView = {
  readonly status: 'empty' | 'loading' | 'ready';
  readonly runId?: string;
  readonly run?: RunSummary;
  readonly statusLabel: string;
  readonly statusTone: Tone;
  readonly metrics: readonly { readonly label: string; readonly value: string }[];
  readonly bindingFacts: readonly [string, string][];
  readonly toolSteps: readonly ProcessToolStep[];
  readonly unsettledNotice: string | null;
  readonly pendingApprovalCount: number;
  readonly rulesWorkspaceId?: string;
  readonly traceTargetRun: RunSummary | null;
  readonly error?: string;
};

export type UsageRequestItem = {
  readonly id: string;
  readonly seq: number;
  readonly sources: string;
  readonly summary: UsageSummary;
  readonly costVersionLines: readonly string[];
};

export type UsageTabView = {
  readonly status: 'empty' | 'loading' | 'ready';
  readonly run: RunSummary | null;
  readonly taskScopeNote: string;
  readonly requestScopeNote: string;
  readonly priceBookNote: string;
  readonly contextBreakdown: ContextBreakdown | null;
  readonly requests: readonly UsageRequestItem[];
  readonly traceTargetRun: RunSummary | null;
  readonly error?: string;
};

export type TraceJumpPlan = {
  readonly nextRoute: 'trace';
  readonly pinRun: RunSummary | null;
  readonly clearWorkspaceFilter: boolean;
};

export function isRightPanelWide(state: RightPanelWidthState): boolean {
  if (state.mode === 'wide') return true;
  if (state.mode === 'standard') return false;
  return state.autoWide;
}

export function resolveRightPanelWidth(state: RightPanelWidthState): ResolvedRightPanelWidth {
  const wide = isRightPanelWide(state);
  return {
    wide,
    widthPx: wide ? RIGHT_PANEL_WIDTH_WIDE : RIGHT_PANEL_WIDTH_STANDARD,
    autoWidened: state.mode === 'auto' && state.autoWide,
    toggleLabel: wide ? '收窄右侧面板（320px）' : '加宽右侧面板（440px）',
  };
}

export function toggleRightPanelWidth(state: RightPanelWidthState): RightPanelWidthState {
  return { ...state, mode: isRightPanelWide(state) ? 'standard' : 'wide' };
}

export function setRightPanelAutoWide(state: RightPanelWidthState, autoWide: boolean): RightPanelWidthState {
  if (state.autoWide === autoWide) return state;
  const nextMode = !autoWide && state.mode === 'standard' ? 'auto' : state.mode;
  return { mode: nextMode, autoWide };
}

function gitEffectBadgesForTool(observation: ToolCallView['gitEffects']): string[] {
  if (!observation) return [];
  const facts = gitEffectFacts(observation);
  const badges: string[] = [];
  const summaryFact = facts[0];
  if (summaryFact) badges.push(summaryFact[1]);
  if (observation.state === 'changed' && observation.attributionUncertain) {
    const attributionFact = facts[2];
    badges.push(attributionFact ? attributionFact[1] : '归属不确定');
  }
  return badges;
}

const CATEGORY_TO_STEP_KIND: Record<ChatToolCategory, StepKind> = {
  read: 'read',
  write: 'write',
  edit: 'edit',
  bash: 'bash',
  dev_server: 'tool',
  other: 'tool',
};

function toolStepState(tone: Tone): 'done' | 'running' | 'failed' {
  if (tone === 'err') return 'failed';
  if (tone === 'active') return 'running';
  return 'done';
}

function projectToolStep(
  tool: ToolCallView,
  detail: RunDetail,
  cleared: boolean,
  focusedToolCallId?: string,
): ProcessToolStep {
  const shown = describeToolCall(tool, detail.modelRequests, cleared);
  const meta = classifyToolCategory(tool.tool);
  const durationText = tool.endedAt !== null ? formatDurationMs(tool.endedAt - tool.requestedAt) : null;
  return {
    id: tool.id,
    seq: tool.seq,
    tool: tool.tool,
    label: shown.label,
    tone: shown.tone,
    detail: shown.detail,
    restart: restartNote(tool, detail.approvals),
    commandSummary: cleared ? CLEARED : tool.command,
    gitEffectBadges: gitEffectBadgesForTool(tool.gitEffects),
    facts: shown.facts,
    focused: tool.id === focusedToolCallId,
    stepKind: CATEGORY_TO_STEP_KIND[meta.category],
    verb: meta.verb,
    target: cleared ? CLEARED : summarizeToolTarget(tool.command),
    stepState: toolStepState(shown.tone),
    durationText,
  };
}

export function projectProcessTab(input: {
  detail?: RunDetail;
  loading: boolean;
  error?: string;
  rulesWorkspaceId?: string;
  focusedToolCallId?: string;
}): ProcessTabView {
  const { detail, loading, error, rulesWorkspaceId, focusedToolCallId } = input;
  if (!detail) {
    return {
      status: loading ? 'loading' : 'empty',
      statusLabel: loading ? '正在读取过程…' : '尚未选中 Run',
      statusTone: 'ok',
      metrics: [],
      bindingFacts: [],
      toolSteps: [],
      unsettledNotice: null,
      pendingApprovalCount: 0,
      rulesWorkspaceId,
      traceTargetRun: null,
      error,
    };
  }

  const run = detail.run;
  const cleared = run.contentClearedAt !== null;
  const runStatus = pauseLine(run) ?? describeRun(run.status, run.lastAttemptUnreachable);
  const stop = stopView(run);
  const pendingApprovalCount = detail.approvals.filter((a) => a.state.state === 'pending').length;

  return {
    status: 'ready',
    runId: run.id,
    run,
    statusLabel: runStatus.label,
    statusTone: runStatus.tone,
    metrics: [
      { label: '模型请求', value: String(detail.modelRequests.length) },
      { label: '工具调用', value: String(detail.toolCalls.length) },
      { label: '改动批次', value: String(detail.changeBatches.length) },
      { label: '控制记录', value: String(detail.controls.length) },
    ],
    bindingFacts: bindingFacts(detail.binding),
    toolSteps: detail.toolCalls.map((tool) => projectToolStep(tool, detail, cleared, focusedToolCallId)),
    unsettledNotice: stop.note || null,
    pendingApprovalCount,
    rulesWorkspaceId: run.workspaceId,
    traceTargetRun: run,
    error,
  };
}

function describePriceBookNote(book: PriceBook): string {
  if (book.rules.length === 0) {
    return '当前未配置本地参考价格规则；费用项将如实标示未配置，不推算账单金额。';
  }
  const latestRevision = book.rules.reduce<number>(
    (max, rule) => (rule.priceBookRevision !== null && rule.priceBookRevision > max ? rule.priceBookRevision : max),
    0,
  );
  const revNote = latestRevision > 0 ? ` · 最新修订 r${latestRevision}` : '';
  return `本地参考价格表：${book.rules.length} 条价格规则${revNote}（参考费用标示 ≈ 与规则版本，不代表服务商账单）。`;
}

function costVersionLinesForAttempt(cost: AttemptCost): string[] {
  if (cost.kind !== 'priced') return [];
  const lines = attemptCostLines(cost);
  const out: string[] = [];
  if (lines[1]) out.push(lines[1]);
  if (cost.revisedTo !== null && lines[2]) out.push(lines[2]);
  return out;
}

export function projectUsageTab(input: {
  detail?: RunDetail;
  loading: boolean;
  error?: string;
  book: PriceBook;
  bookError?: string;
}): UsageTabView {
  const { detail, loading, error, book, bookError } = input;
  const combinedError = error ?? bookError;
  const priceBookNote = describePriceBookNote(book);

  if (!detail) {
    return {
      status: loading ? 'loading' : 'empty',
      run: null,
      taskScopeNote: 'Task 范围汇总覆盖当前任务全部 Run；未返回、部分值与已清除历史均如实标示，绝不计为 0。',
      requestScopeNote: '单次请求汇总按每次逻辑模型调用统计（重试计入同一请求）。',
      priceBookNote,
      contextBreakdown: null,
      requests: [],
      traceTargetRun: null,
      error: combinedError,
    };
  }

  const cleared = detail.run.contentClearedAt !== null;
  const contextView = turnContextView(detail.turn, cleared, detail.run.workspaceId);
  const requests: UsageRequestItem[] = detail.modelRequests.map((req) => ({
    id: req.id,
    seq: req.seq,
    sources: requestSources(req, detail.toolCalls),
    summary: requestUsage(req, detail.binding, book),
    costVersionLines: [
      ...new Set(
        req.attempts.flatMap((attempt) => costVersionLinesForAttempt(attemptCost(attempt, detail.binding, book))),
      ),
    ],
  }));

  return {
    status: 'ready',
    run: detail.run,
    taskScopeNote: 'Task 范围：聚合本任务全部 Run 的最终 usage 报告与已清除历史缺口（缺失 ≠ 0）。',
    requestScopeNote: `本 Run 共 ${requests.length} 次逻辑模型请求：逐次列明覆盖、未返回／部分估算与参考费用版本口径。`,
    priceBookNote,
    contextBreakdown: contextView.breakdown.shown ? contextView.breakdown : null,
    requests,
    traceTargetRun: detail.run,
    error: combinedError,
  };
}

/** 从右侧栏直达独立追踪页并锁定同一 Run；若 Trace 当前工作目录筛选排除了该 Run，则清除筛选确保可见。 */
export function prepareTraceJump(
  targetRun: RunSummary | null,
  currentTraceWorkspaceFilter: string | null,
): TraceJumpPlan {
  const clearWorkspaceFilter =
    targetRun !== null && currentTraceWorkspaceFilter !== null && currentTraceWorkspaceFilter !== targetRun.workspaceId;
  return {
    nextRoute: 'trace',
    pinRun: targetRun,
    clearWorkspaceFilter,
  };
}

/** 分支选择器大小写不敏感子串过滤（归属 rightPanelModel，避免触碰非授权文件 gitBranchView.ts）。 */
export function filterBranchRows<T extends { readonly branch: { readonly name: string } }>(
  rows: readonly T[],
  query: string,
): T[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [...rows];
  return rows.filter((row) => row.branch.name.toLowerCase().includes(needle));
}

/** 仅在新跳转序列（focusToolCallSeq 递增）且目标步骤存在时返回应自动展开的 ToolCall ID，避免阻断用户手动折叠。 */
export function shouldAutoExpandFocusedStep(input: {
  readonly focusedToolCallId?: string;
  readonly focusToolCallSeq: number;
  readonly handledFocusSeq: number;
  readonly stepIds: readonly string[];
}): string | null {
  const { focusedToolCallId, focusToolCallSeq, handledFocusSeq, stepIds } = input;
  if (!focusedToolCallId || focusToolCallSeq <= 0 || focusToolCallSeq === handledFocusSeq) return null;
  return stepIds.includes(focusedToolCallId) ? focusedToolCallId : null;
}

/** 按新聚焦步骤更新展开集合；无需展开或已展开时保持原引用。 */
export function nextExpandedStepIdsOnFocus(
  expanded: ReadonlySet<string>,
  focusedId: string | null,
): ReadonlySet<string> {
  if (!focusedId || expanded.has(focusedId)) return expanded;
  const next = new Set(expanded);
  next.add(focusedId);
  return next;
}
