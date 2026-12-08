// 独立追踪视图的纯视图模型（票 165／票 185，纯 TS，无 DOM 依赖）：
// 如实反映已加载页统计、表格行投影、尝试时间线瀑布、采集缺口与跨页工具调用聚焦决策；
// 绝不把缺失用量或缺失时间戳伪造为 0，也不把单页统计宣称为全量。
import type { AttemptState, AttemptView, ModelRequestView, PriceBook, RunDetail, RunSummary } from '@durio/protocol';
import { attemptCost, attemptCostLines, type CostScope } from '../costView.ts';
import { reconciledNote } from '../recoveryView.ts';
import { isPicked, type RunPick, type RunScope } from '../runListView.ts';
import { DOT, runRow, traceState, turnText, usageRows } from '../runView.ts';
import type { RunFilterOption } from '../turnContextView.ts';
import { TONE_TO_DOT, type StatusDotState } from '../ui/statusDotModel.ts';

export { reconcileTraceDetail } from '../runs/runSelection.ts';

export type TraceDetailTab = 'requests' | 'context' | 'binding';

export type TraceOverviewStats = {
  loadedRuns: number;
  loadedRunsSub: string;
  modelRequests: number;
  modelRequestsSub: string;
  cleanedRuns: number;
  gapsAndUnsettled: number;
  gapsSub: string;
};

export type TraceTableRow = {
  id: string;
  run: RunSummary;
  picked: boolean;
  selected: boolean;
  timeLabel: string;
  turnLabel: string;
  input: string;
  followupBadge?: string;
  workspaceBadge?: { label: string; removed: boolean };
  modelRequestCount: number;
  dotState: StatusDotState;
  statusLabel: string;
  canStop: boolean;
  snippetLines: string[];
};

export type AttemptWaterfallRow = {
  id: string;
  label: string;
  leftPct: number;
  widthPct: number;
  durationLabel: string;
  failed: boolean;
  inFlight: boolean;
};

export type AttemptWaterfallView = {
  rows: AttemptWaterfallRow[];
  totalDurationLabel: string;
};

export type RunDetailMeta = {
  title: string;
  subtitle: string;
  dotState: StatusDotState;
  statusLabel: string;
  workspaceLabel: string;
  startedLabel: string;
  durationLabel: string;
  requestCount: number;
  toolCallCount: number;
};

const DOT_TO_STATE: Readonly<Record<string, StatusDotState>> = {
  [DOT.ok]: TONE_TO_DOT.ok,
  [DOT.err]: TONE_TO_DOT.err,
  [DOT.active]: TONE_TO_DOT.active,
};

const FAILED_ATTEMPT_STATES = new Set<AttemptState>([
  'upstreamFailed',
  'httpError',
  'streamInterrupted',
  'upstreamUnreachable',
  'unrecorded',
]);

/** Attempt 是否属于失败、中断或未记录缺口态（单源判定，供瀑布条与 AttemptCard 共用）。 */
export function isAttemptFailed(state: AttemptState): boolean {
  return FAILED_ATTEMPT_STATES.has(state);
}

const pad2 = (n: number) => String(n).padStart(2, '0');

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

function dotStateOf(dotClass: string): StatusDotState {
  return DOT_TO_STATE[dotClass] ?? 'idle';
}

/** 清晰呈现当前追踪与清理／导出绑定的 `projectId + workspaceFilter` 作用域。 */
export function describeTraceCleanupScope(
  runScope: RunScope | undefined,
  filterOptions: readonly RunFilterOption[],
): string {
  if (!runScope) return '未选择项目或工作目录';
  if (runScope.workspaceId === null) {
    return '当前作用域：当前项目 · 全部工作目录';
  }
  const matched = filterOptions.find((opt) => opt.value === runScope.workspaceId);
  return `当前作用域：工作目录 ${matched?.label ?? runScope.workspaceId}`;
}

/** 仅按当前已加载页 RunSummary 汇总追踪概览；有下一页时显式注明「仅已加载页」。 */
export function projectTraceOverview(runs: readonly RunSummary[], traceHasMore: boolean): TraceOverviewStats {
  let modelRequests = 0;
  let cleanedRuns = 0;
  let gapCount = 0;
  let unsettledCount = 0;
  let gapsAndUnsettled = 0;

  for (const run of runs) {
    modelRequests += run.modelRequestCount;
    if (run.contentClearedAt !== null) cleanedRuns += 1;
    const hasGap = run.traceGap !== null;
    const hasUnsettled = run.unsettledProcesses > 0;
    if (hasGap) gapCount += 1;
    if (hasUnsettled) unsettledCount += 1;
    if (hasGap || hasUnsettled) gapsAndUnsettled += 1;
  }

  return {
    loadedRuns: runs.length,
    loadedRunsSub: traceHasMore ? '仅已加载页 · 还有更早记录' : '当前筛选已全部加载',
    modelRequests,
    modelRequestsSub: traceHasMore ? '仅已加载页 · 详细用量见右侧 440px 详情栏' : '各次调用详情见右侧 440px 详情栏',
    cleanedRuns,
    gapsAndUnsettled,
    gapsSub: `缺口 ${gapCount} · 未决进程 ${unsettledCount}`,
  };
}

/** 将时间戳格式化为紧凑等宽 `MM-DD HH:MM:SS`；无效或缺失时返回 `—`。 */
export function formatRunClock(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms)) return '—';
  const d = new Date(ms);
  return `${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

/** 将起止毫秒差格式化为紧凑耗时；在途返回「进行中」，缺失或倒挂返回「未知」，绝不伪造 0ms。 */
export function formatDurationMs(startMs: number | null, endMs: number | null, inFlight = false): string {
  if (inFlight) return '进行中';
  if (startMs === null || endMs === null || !Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs < startMs) {
    return '未知';
  }
  const diff = Math.round(endMs - startMs);
  if (diff < 1000) return `${diff} ms`;
  if (diff < 60_000) return `${(diff / 1000).toFixed(1)} s`;
  const mins = Math.floor(diff / 60_000);
  const secs = Math.floor((diff % 60_000) / 1000);
  return `${mins}m ${secs}s`;
}

function followupBadgeOf(run: Pick<RunSummary, 'followupCount' | 'pendingFollowupCount'>): string | undefined {
  if (run.pendingFollowupCount > 0) return `追问待处理 ${run.pendingFollowupCount}`;
  if (run.followupCount > 0) return `追问 +${run.followupCount}`;
  return undefined;
}

/** 投影 Run 级 DataTable 行模型；单一事实来源复用 `runRow`、`reconciledNote` 与 `isPicked`。 */
export function projectTraceTableRows(
  runs: readonly RunSummary[],
  params: {
    live: Record<string, string | undefined>;
    pick: RunPick;
    activeDetailRunId: string | undefined;
    showWorkspaceBadge: boolean;
  },
): TraceTableRow[] {
  return runs.map((run) => {
    const selected = run.id === params.activeDetailRunId;
    const row = runRow(run, params.live[run.id], selected, params.showWorkspaceBadge);
    const rebuild = reconciledNote(run, selected);
    return {
      id: run.id,
      run,
      picked: isPicked(params.pick, run),
      selected,
      timeLabel: formatRunClock(run.acceptedAt),
      turnLabel: turnText(run.turnSeq),
      input: row.input,
      followupBadge: followupBadgeOf(run),
      workspaceBadge: row.workspaceBadge,
      modelRequestCount: run.modelRequestCount,
      dotState: dotStateOf(row.dot),
      statusLabel: row.label,
      canStop: row.canStop,
      snippetLines: [row.output, row.note, rebuild].filter((line): line is string => Boolean(line)),
    };
  });
}

function waterfallBarGeometry(
  start: number,
  sentAt: number | null,
  end: number | null,
  minStart: number,
  span: number,
  inFlight: boolean,
): { leftPct: number; widthPct: number } {
  const maxLeft = inFlight ? 92 : 96;
  const leftPct = span > 0 ? clamp(((start - minStart) / span) * 100, 0, maxLeft) : 0;
  if (inFlight) {
    return { leftPct, widthPct: 100 - leftPct };
  }
  if (sentAt !== null && end !== null && Number.isFinite(end) && end > sentAt) {
    return { leftPct, widthPct: clamp(((end - sentAt) / span) * 100, 4, 100 - leftPct) };
  }
  return { leftPct, widthPct: 4 };
}

/** 投影 `.du-wf` 尝试时间线瀑布；按真实 `sentAt`/`endedAt` 计算偏移，不伪造缺失耗时。 */
export function projectAttemptWaterfall(requests: readonly ModelRequestView[]): AttemptWaterfallView {
  const items = requests.flatMap((req) =>
    req.attempts.map((attempt) => ({
      requestSeq: req.seq,
      attempt,
      start: attempt.sentAt ?? attempt.recordedAt,
    })),
  );
  if (items.length === 0) return { rows: [], totalDurationLabel: '—' };

  const minStart = Math.min(...items.map((item) => item.start));
  const endedValues = items
    .map((item) => item.attempt.endedAt)
    .filter((ms): ms is number => ms !== null && Number.isFinite(ms));
  const maxEnd = endedValues.length > 0 ? Math.max(minStart, ...endedValues) : null;
  const maxTime = Math.max(minStart, ...items.map((item) => item.start), ...endedValues);
  const span = maxTime - minStart;

  const rows: AttemptWaterfallRow[] = items.map(({ requestSeq, attempt, start }) => {
    const inFlight = attempt.state === 'inFlight';
    const { leftPct, widthPct } = waterfallBarGeometry(
      start,
      attempt.sentAt,
      attempt.endedAt,
      minStart,
      span,
      inFlight,
    );
    return {
      id: attempt.id,
      label: `#${requestSeq} · Attempt ${attempt.attemptNo}`,
      leftPct,
      widthPct,
      durationLabel: formatDurationMs(attempt.sentAt, attempt.endedAt, inFlight),
      failed: isAttemptFailed(attempt.state),
      inFlight,
    };
  });

  const anyInFlight = items.some((item) => item.attempt.state === 'inFlight');
  const totalDurationLabel = maxEnd !== null ? formatDurationMs(minStart, maxEnd) : anyInFlight ? '进行中' : '未知';
  return { rows, totalDurationLabel };
}

function attemptGapNote(attempt: Pick<AttemptView, 'state' | 'usage' | 'hasResponseRecord'>): string | null {
  if (attempt.state === 'inFlight') return null;
  const gaps: string[] = [];
  if (!attempt.usage.finalReport) gaps.push('无 final 事件（采集缺口）');
  if (!attempt.hasResponseRecord) gaps.push('响应记录未保存');
  return gaps.length > 0 ? gaps.join('；') : null;
}

/** 生成单次 Attempt 的 `.du-kv2` 键值事实：严守「缺失 ≠ 0」并明确标注采集缺口。 */
export function projectAttemptFacts(attempt: AttemptView, scope: CostScope, book: PriceBook): Array<[string, string]> {
  const usage = usageRows(attempt.usage, attempt.state);
  const costLines = attemptCostLines(attemptCost(attempt, scope, book));
  const entries: Array<[string, string]> = [
    ['凭证观察版本', attempt.credentialVersion ?? '未记录'],
    ['用量来源', usage.source],
    ...usage.rows,
  ];
  if (usage.late) entries.push(['迟到报告', usage.late]);
  if (costLines.length > 0) entries.push(['参考费用', costLines.join('；')]);
  const gap = attemptGapNote(attempt);
  if (gap) entries.push(['采集缺口', gap]);
  return entries;
}

/** 投影 `.du-rd-h` 与 `.du-rd-meta` 详情头部元信息。 */
export function projectRunDetailMeta(detail: RunDetail): RunDetailMeta {
  const attempts = detail.modelRequests.flatMap((req) => req.attempts);
  const row = runRow(detail.run, undefined, true, true);
  const inFlight = detail.run.status.state === 'accepted' || detail.run.status.state === 'running';
  const badge = row.workspaceBadge;
  const workspaceLabel = badge ? `${badge.label}${badge.removed ? ' · 已移除' : ''}` : detail.run.workspaceId;
  return {
    title: `${turnText(detail.run.turnSeq)} · ${detail.run.workspaceLabel || 'Run'}`,
    subtitle: traceState(detail.run, attempts),
    dotState: dotStateOf(row.dot),
    statusLabel: row.label,
    workspaceLabel,
    startedLabel: formatRunClock(detail.run.acceptedAt),
    durationLabel: formatDurationMs(detail.run.acceptedAt, detail.run.endedAt, inFlight),
    requestCount: detail.modelRequests.length,
    toolCallCount: detail.toolCalls.length,
  };
}

/** 仅当存在活跃 Run、暂停态或历史控制记录时渲染 RunControls，避免已结束 Run 出现空框。 */
export function shouldShowRunControls(detail: Pick<RunDetail, 'run' | 'controls'>): boolean {
  const state = detail.run.status.state;
  return state === 'accepted' || state === 'running' || detail.run.pause !== null || detail.controls.length > 0;
}

/** 仅当新的聚焦序号在当前已加载 RunDetail 中真实命中目标 ToolCall 时，才自动切到「上下文与工具」分段。 */
export function shouldSwitchToContextForToolFocus(
  detail: RunDetail | undefined,
  focusedToolCallId: string | undefined,
  focusToolCallSeq: number,
  handledFocusSeq: number,
): boolean {
  if (focusToolCallSeq <= 0 || focusToolCallSeq === handledFocusSeq || !focusedToolCallId || !detail) {
    return false;
  }
  return detail.toolCalls.some((tool) => tool.id === focusedToolCallId);
}
