import type { AttemptView, ModelRequestView, RunDetail, RunSummary } from '@durio/protocol';
import { COUNTS, type Count } from './runView.ts';

/** 一个范围（请求或 Task）的 usage 汇总（票 75；票 11「已知消耗的汇总同时显示覆盖与缺失范围」）。 */
export interface UsageSummary {
  scope: string;
  coverage: string;
  rows: [string, string][];
  late: string | null;
  cost: string;
}

/** 价格来源待裁定（交付目录 design-question.md Q1）：没有价格规则时参考费用一律未知。 */
const NO_PRICE = '参考费用：未知 · 没有适用的价格规则（不计为 0，不按订阅月费分摊）';

/** 同一逻辑请求的全部 Attempt：重试计入同一请求（票 70）。 */
export function requestUsage(request: ModelRequestView): UsageSummary {
  const n = request.attempts.length;
  return summarize(`请求 #${request.seq} · ${n} 次 Attempt（重试计入同一请求）`, request.attempts);
}

/** Task 的全部 Run（每个 Run 的模型请求）：每个 Attempt 只计一次。 */
export function taskUsage(runs: ModelRequestView[][]): UsageSummary {
  const requests = runs.flat();
  const attempts = requests.flatMap((r) => r.attempts);
  const scope = `Task 范围 · ${runs.length} 个 Run · ${requests.length} 次请求 · ${attempts.length} 次 Attempt`;
  return summarize(scope, attempts);
}

/**
 * 逐字段只累加最终报告；部分值、迟到报告不进入。某字段并非每个 Attempt 都报告时是已知小计，并说明缺几次；一次都
 * 没有报告时为未知。
 */
function summarize(scope: string, attempts: AttemptView[]): UsageSummary {
  if (attempts.length === 0) {
    return {
      scope,
      coverage: '没有模型调用记录',
      rows: COUNTS.map(([label]) => [label, '无记录']),
      late: null,
      cost: NO_PRICE,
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
    cost: NO_PRICE,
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

/** 从宿主读取 Task 的全部 Run 及各自的 Trace 后汇总；读不到 Trace 的 Run 仍计入 Run 数，但没有可汇总的请求。 */
export async function readTaskUsage(taskId: string, call: Call): Promise<UsageSummary> {
  const runs = await call<RunSummary[]>('list_runs');
  const ids = runs.filter((r) => r.taskId === taskId).map((r) => r.id);
  const details = await Promise.all(ids.map((runId) => call<RunDetail | null>('run_detail', { runId })));
  return taskUsage(details.map((d) => d?.modelRequests ?? []));
}
