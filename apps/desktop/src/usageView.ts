import type { AttemptView, HistoryGap, ModelRequestView, PriceBook, RunDetail, RunSummary } from '@durio/protocol';
import { attemptCost, costSummaryLines, type CostScope } from './costView.ts';
import { COUNTS, type Count } from './runView.ts';
import type { StatListItem } from './ui/index.ts';

/** 一个范围（请求或 Task）的 usage 汇总（票 75；票 11「已知消耗的汇总同时显示覆盖与缺失范围」）。 */
export interface UsageSummary {
  scope: string;
  coverage: string;
  rows: [string, string][];
  late: string | null;
  /** 参考费用与换算（costView）。 */
  cost: string[];
  /** 范围里有 Run 已彻底清除时，合计不完整（票 130）；否则为 null。 */
  history: string | null;
}

/** 一个 Run 的模型请求，及计价用的作用范围（该 Run 的 Binding）。 */
export interface RunRequests {
  scope: CostScope;
  requests: ModelRequestView[];
}

/** 同一逻辑请求的全部 Attempt：重试计入同一请求（票 70）。 */
export function requestUsage(request: ModelRequestView, scope: CostScope, book: PriceBook): UsageSummary {
  const n = request.attempts.length;
  const cost = costSummaryLines(request.attempts.map((a) => attemptCost(a, scope, book)));
  return summarize(`请求 #${request.seq} · ${n} 次 Attempt（重试计入同一请求）`, request.attempts, cost);
}

function incomplete(gaps: HistoryGap[]): string | null {
  return gaps.length === 0 ? null : `历史不完整：这个 Task 有 Run 已彻底清除（${gaps.length} 次），合计不含它们`;
}

/** Task 的全部 Run：每个 Attempt 只计一次，按所属 Run 的 Binding 计价。 */
export function taskUsage(runs: RunRequests[], book: PriceBook, gaps: HistoryGap[] = []): UsageSummary {
  const requests = runs.flatMap((r) => r.requests);
  const attempts = requests.flatMap((r) => r.attempts);
  const scope = `Task 范围 · ${runs.length} 个 Run · ${requests.length} 次请求 · ${attempts.length} 次 Attempt`;
  const costs = runs.flatMap((r) => r.requests.flatMap((q) => q.attempts.map((a) => attemptCost(a, r.scope, book))));
  return { ...summarize(scope, attempts, costSummaryLines(costs)), history: incomplete(gaps) };
}

/**
 * 逐字段只累加最终报告；部分值、迟到报告不进入。某字段并非每个 Attempt 都报告时是已知小计，并说明缺几次；一次都
 * 没有报告时为未知。
 */
function summarize(scope: string, attempts: AttemptView[], cost: string[]): UsageSummary {
  if (attempts.length === 0) {
    return {
      scope,
      coverage: '没有模型调用记录',
      rows: COUNTS.map(([label]) => [label, '无记录']),
      late: null,
      cost,
      history: null,
    };
  }
  const finals = attempts.flatMap((a) => (a.usage.finalReport ? [a.usage.finalReport] : []));
  const value = (field: Count) => {
    const known = finals.flatMap((f) => (f[field] === null ? [] : [f[field]]));
    if (known.length === 0) return '未知';
    const sum = String(known.reduce((a, b) => a + b, 0));
    const missing = attempts.length - known.length;
    return missing === 0 ? sum : `已知小计 ${sum} · 另有 ${missing} 次 Attempt 未知`;
  };
  const lateCount = attempts.filter((a) => a.usage.late).length;
  return {
    scope,
    coverage: coverage(attempts, finals.length),
    rows: COUNTS.map(([label, field]) => [label, value(field)]),
    late: lateCount === 0 ? null : `${lateCount} 次 Attempt 有迟到报告（未采用，不计入上面的值）`,
    cost,
    history: null,
  };
}

function coverage(attempts: AttemptView[], reported: number): string {
  const n = attempts.length;
  if (reported === n) return `${n} 次 Attempt 都有最终 usage 报告`;
  const unknown = attempts.filter((a) => !a.usage.finalReport);
  const kinds: [string, (a: AttemptView) => boolean][] = [
    ['只有部分值，未计入', (a) => a.usage.snapshot !== null],
    ['进行中', (a) => a.state === 'inFlight'],
    ['宿主退出时未记录', (a) => a.state === 'unrecorded'],
    ['服务商未返回', (a) => a.usage.snapshot === null && a.state !== 'inFlight' && a.state !== 'unrecorded'],
  ];
  const parts = kinds.flatMap(([label, is]) => {
    const k = unknown.filter(is).length;
    return k === 0 ? [] : [`${k} 次${label}`];
  });
  return `${n} 次 Attempt 中 ${reported} 次有最终 usage 报告；${unknown.length} 次用量未知（${parts.join('；')}）`;
}

/** 宿主命令的调用方式（界面里是 Tauri 的 invoke）。 */
export type Call = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

/** 按 Task 向宿主读取它的全部 Run（票 132）及各自的 Trace 后汇总；读不到 Trace 的 Run 仍计入 Run 数，但没有可汇总的请求。 */
export async function readTaskUsage(taskId: string, call: Call, book: PriceBook): Promise<UsageSummary> {
  const ids = (await call<RunSummary[]>('task_runs', { taskId })).map((r) => r.id);
  const gaps = await call<HistoryGap[]>('task_history_gaps', { taskId });
  const details = await Promise.all(ids.map((runId) => call<RunDetail | null>('run_detail', { runId })));
  // 读不到 Trace 的 Run 没有 Binding：作用范围为空，不会匹配任何价格规则。
  const none: CostScope = { serviceId: null, modelService: '', modelId: '', protocol: '' };
  return taskUsage(
    details.map((d) => (d ? { scope: d.binding, requests: d.modelRequests } : { scope: none, requests: [] })),
    book,
    gaps,
  );
}

const STAT_LABEL: Readonly<Record<string, string>> = {
  输入: '已知输入 tokens',
  输出: '已知输出 tokens',
  合计: '已知合计',
};

/** 将 UsageSummary 投影为设计系统 StatListItem[]，严格透传「未知」「无记录」「已知小计」「历史不完整」，绝不把缺失转为 0。 */
export function usageSummaryToStatItems(
  summary: UsageSummary,
  extraCostVersionLines?: readonly string[],
): StatListItem[] {
  const items: StatListItem[] = summary.rows.map(([label, value], idx) => ({
    id: `count-${idx}`,
    label: STAT_LABEL[label] || label,
    value,
  }));
  items.push({ kind: 'sep', id: 'usage-sep' });
  items.push({ id: 'coverage', label: '用量覆盖与缺失', value: summary.coverage });
  if (summary.late) {
    items.push({ id: 'late', label: '迟到报告', value: summary.late });
  }
  const extraHint = extraCostVersionLines?.length ? extraCostVersionLines.join(' · ') : undefined;
  summary.cost.forEach((line, idx) => {
    items.push({
      id: `cost-${idx}`,
      label: idx === 0 ? '参考费用' : `参考费用 (${idx + 1})`,
      value: line,
      ...(idx === 0 && extraHint ? { hint: extraHint } : {}),
    });
  });
  if (summary.history) {
    items.push({ id: 'history', label: '历史缺口', value: summary.history });
  }
  return items;
}
