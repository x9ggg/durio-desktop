// Run 与 Trace 的展示规则（纯函数）。数据全部来自宿主查询；这里不补造任何宿主没有记录的事实。
import type {
  AttemptRecords,
  AttemptState,
  AttemptUsage,
  AttemptView,
  ReportedUsage,
  RunDetail,
  RunFailureStage,
  RunReadiness,
  RunStatus,
  RunSummary,
  StreamEvent,
  Workspace,
} from '@durio/protocol';

export type Tone = 'ok' | 'err' | 'active';

const STAGE: Record<RunFailureStage, string> = {
  dispatch: '派发',
  gateway: 'Gateway 断开',
  adapter: 'Provider adapter',
  model: '模型调用',
};

export function describeRun(status: RunStatus): { tone: Tone; label: string; detail: string } {
  switch (status.state) {
    case 'accepted':
      return { tone: 'active', label: '已接受', detail: '宿主已登记，等待 Pi 开始' };
    case 'running':
      return { tone: 'active', label: '运行中', detail: '' };
    case 'completed':
      return { tone: 'ok', label: '已完成', detail: '' };
    case 'failed':
      return { tone: 'err', label: `失败 · ${STAGE[status.stage]}`, detail: status.detail };
    case 'aborted':
      return { tone: 'err', label: '已中止', detail: status.detail };
  }
}

const NOT_RETURNED = '未返回';

type Count = Exclude<keyof ReportedUsage, 'raw' | 'source'>;

const COUNTS: [string, Count][] = [
  ['输入', 'inputTokens'],
  ['其中缓存', 'cachedInputTokens'],
  ['输出', 'outputTokens'],
  ['其中推理', 'reasoningTokens'],
  ['合计', 'totalTokens'],
];

/**
 * usage 各字段：以最终报告为准；最终报告没有的字段显示累计快照里的已知值并标为部分；都没有则「未返回」，不显示为 0。
 * 没有最终报告时说明最终用量未知，不把已知的部分值说成服务商未返回。
 */
export function usageRows(usage: AttemptUsage): { source: string; rows: [string, string][] } {
  const { finalReport, snapshot } = usage;
  const value = (field: Count) => {
    const final = finalReport?.[field];
    if (final !== null && final !== undefined) return String(final);
    const partial = snapshot?.[field];
    return partial === null || partial === undefined ? NOT_RETURNED : `${partial}（部分）`;
  };
  let source = '服务商未返回 usage';
  if (finalReport) source = `最终 usage · 来源：${finalReport.source}`;
  else if (snapshot) source = `最终用量未知 · 已知部分值来自累计快照 ${snapshot.source}`;
  return { source, rows: COUNTS.map(([label, field]) => [label, value(field)]) };
}

/** Trace 的记录状态：有缺口时先说缺口，不宣称完整。 */
export function traceState(run: RunSummary, attempts: AttemptView[]): string {
  if (run.traceGap !== null) return `记录缺口：${run.traceGap}`;
  if (attempts.some((a) => a.state === 'inFlight')) return '记录中';
  if (run.modelRequestCount === 0) return '没有模型调用记录';
  return `已记录 ${run.modelRequestCount} 次模型调用`;
}

const ATTEMPT: Record<AttemptState, string> = {
  inFlight: '进行中',
  completed: '完成',
  upstreamFailed: '上游以失败或未完成结束',
  httpError: 'HTTP 错误',
  streamInterrupted: '响应流中断',
  upstreamUnreachable: '无法连接上游',
};

export function attemptLabel(attempt: AttemptView): string {
  const status = attempt.httpStatus === null ? '' : ` · HTTP ${attempt.httpStatus}`;
  return `${ATTEMPT[attempt.state]}${status}`;
}

/** 运行中显示实时输出；结束后以宿主核心库里的输出为准。 */
export function runOutput(run: RunSummary, live: string | undefined): string {
  const running = run.status.state === 'accepted' || run.status.state === 'running';
  return running ? (live ?? '') : (run.output ?? '');
}

export function prettyBody(text: string): string {
  try {
    return JSON.stringify(JSON.parse(text), null, 2);
  } catch {
    return text;
  }
}

/** 重叠的读取只采用最后发起的那一次，迟到的旧结果不覆盖新结果。 */
export function latestOnly<T>() {
  let latest = 0;
  return async (read: () => Promise<T>, apply: (value: T) => void) => {
    const mine = ++latest;
    const value = await read();
    if (mine === latest) apply(value);
  };
}

export function canSend(input: string, readiness: RunReadiness | undefined, workspaces: Workspace[]): boolean {
  return input.trim() !== '' && readiness?.blocked === null && workspaces.length > 0;
}

/** 未明确选择时用列表第一个 Workspace。 */
export function targetWorkspace(selected: string, workspaces: Workspace[]): string | undefined {
  return selected || workspaces[0]?.id;
}

export function readinessLine(readiness: RunReadiness | undefined): string {
  if (!readiness) return '正在读取宿主状态…';
  if (readiness.blocked !== null) return `不可派发 Run：${readiness.blocked}`;
  const s = readiness.modelService;
  return `可派发 · Pi SDK 经宿主中继 · ${s?.label} · ${s?.modelId} · ${s?.protocol}（凭证：${s?.credentialSource}）`;
}

const DOT: Record<Tone, string> = { ok: 'bg-ok', err: 'bg-err', active: 'bg-active' };

export function runRow(run: RunSummary, live: string | undefined, selected: boolean) {
  const status = describeRun(run.status);
  const gap = run.traceGap === null ? '' : `Trace 记录缺口：${run.traceGap}`;
  return {
    label: status.label,
    dot: DOT[status.tone],
    output: runOutput(run, live),
    note: [status.detail, gap].filter(Boolean).join(' · '),
    selected,
  };
}

/** 只展示与当前选中 Run 对应的详情；切换 Run 后旧详情不再显示。 */
export function traceFor(detail: RunDetail | null | undefined, runId: string | undefined): RunDetail | undefined {
  return detail && detail.run.id === runId ? detail : undefined;
}

/** 已保存的请求与响应记录的文本；有发送时间时事件时间相对发送时间，否则显示接收时刻。 */
export function recordsText(records: AttemptRecords, sentAt: number | null): { request: string; response: string } {
  const { request, response } = records;
  return {
    request: request ? prettyBody(request.body) : '请求记录缺失',
    response: response ? responseText(response, sentAt) : '响应记录缺失',
  };
}

function responseText(response: NonNullable<AttemptRecords['response']>, sentAt: number | null): string {
  const events = response.events.map((e) => eventLine(e, sentAt));
  return [responseHead(response, sentAt), ...events, response.body ?? ''].join('\n');
}

function responseHead(response: NonNullable<AttemptRecords['response']>, sentAt: number | null): string {
  const transport = response.transportError ? ` · 传输错误：${response.transportError}` : '';
  const clock = sentAt === null ? ' · 发送时间未记录，以下为接收时刻（UTC 毫秒）' : '';
  return `HTTP ${response.status ?? '—'}${transport}${clock}`;
}

/** 一个响应事件：序号、时间（相对发送时间，或缺发送时间时的接收时刻）、事件名与数据。 */
function eventLine(e: StreamEvent, sentAt: number | null): string {
  const time = sentAt === null ? `@${e.receivedAt}` : `+${e.receivedAt - sentAt}ms`;
  return `#${e.seq} ${time} ${e.event ?? ''} ${e.data}`;
}
