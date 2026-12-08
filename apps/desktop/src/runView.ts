// Run 与 Trace 的展示规则（纯函数）。数据全部来自宿主查询；这里不补造任何宿主没有记录的事实。
import { CLEARED } from './contentCleanupView.ts';
import { userReleaseLine } from './recoveryReleaseView.ts';
import type {
  ApprovalView,
  AttachmentRequest,
  AttemptRecords,
  AttemptState,
  AttemptUsage,
  AttemptView,
  BaselineView,
  ChangeBatchState,
  ChangeBatchView,
  ExclusionRule,
  FollowUpState,
  GapReason,
  ModelParameters,
  ModelRequestView,
  ModelSource,
  ProviderBinding,
  QueuedRunView,
  ReportedUsage,
  RunDetail,
  RunFailureStage,
  RunAcceptance,
  RunReadiness,
  RunStatus,
  RunSummary,
  StopAnswer,
  StreamEvent,
  TurnSubmission,
  ToolCallRecords,
  ToolCallState,
  ToolCallView,
  WorkspaceView,
} from '@durio/protocol';
import { accessFact, restartNote } from './approvalView.ts';
import { pauseLine } from './pauseView.ts';
import { gitEffectFacts } from './gitEffectView.ts';
import type { IconName } from './ui/icons.ts';

export type Tone = 'ok' | 'err' | 'active';

const STAGE: Record<RunFailureStage, string> = {
  dispatch: '派发',
  gateway: 'Gateway 断开',
  adapter: 'Provider adapter',
  model: '模型调用',
};

/** 中继连不上上游时，Provider 转述的是中继自造的错误正文；按宿主记录的结构化结果换成用户能照做的说明。 */
const UNREACHABLE =
  '无法连接模型服务：网络不可用，或服务地址无法访问。请检查网络后重新发送；连接错误原文见 Trace 中各次 Attempt 的记录';

export function describeRun(
  status: RunStatus,
  lastAttemptUnreachable = false,
): { tone: Tone; label: string; detail: string } {
  switch (status.state) {
    case 'accepted':
      return { tone: 'active', label: '已接受', detail: '宿主已登记，等待 Pi 开始' };
    case 'running':
      return { tone: 'active', label: '运行中', detail: '' };
    case 'completed':
      return { tone: 'ok', label: '已完成', detail: '' };
    case 'failed':
      return {
        tone: 'err',
        label: `失败 · ${STAGE[status.stage]}`,
        detail: status.stage === 'model' && lastAttemptUnreachable ? UNREACHABLE : status.detail,
      };
    case 'aborted':
      return { tone: 'err', label: '已中止', detail: status.detail };
  }
}

const NOT_RETURNED = '未返回';

export type Count = Exclude<keyof ReportedUsage, 'raw' | 'source'>;

export const COUNTS: [string, Count][] = [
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
export function usageRows(
  usage: AttemptUsage,
  state?: AttemptState,
): { source: string; rows: [string, string][]; late: string | null } {
  // 宿主退出时仍在进行的调用（票 71）：usage 没有记录下来，不是服务商未返回。
  if (state === 'unrecorded') {
    const source = 'usage 未记录：宿主退出时这次调用仍在进行，不知道服务商是否返回';
    return { source, rows: COUNTS.map(([label]) => [label, '未知']), late: null };
  }
  const { finalReport, snapshot } = usage;
  const value = (field: Count) => {
    const final = finalReport?.[field];
    if (final !== null && final !== undefined) return String(final);
    const partial = snapshot?.[field];
    return partial === null || partial === undefined ? NOT_RETURNED : `${partial}（部分）`;
  };
  return {
    source: usageSource(usage),
    rows: COUNTS.map(([label, field]) => [label, value(field)]),
    late: lateLine(usage.late),
  };
}

function usageSource({ finalReport, snapshot }: AttemptUsage): string {
  if (finalReport) return `最终 usage · 来源：${finalReport.source}`;
  if (snapshot) return `最终用量未知 · 已知部分值来自累计快照 ${snapshot.source}`;
  return '服务商未返回 usage';
}

/** 首个终止事件之后才到的 usage（票 71）：单列为未采用，原值与来源照录，不进入上面的各字段。 */
function lateLine(late: ReportedUsage | null): string | null {
  if (!late) return null;
  return `迟到报告（未采用：不改写上面的值，不计入汇总）· 最后一次来自 ${late.source} · 原值 ${late.raw}`;
}

/** Trace 的记录状态：有缺口时先说缺口，不宣称完整。 */
export function traceState(run: RunSummary, attempts: AttemptView[]): string {
  if (run.contentClearedAt !== null) return `${CLEARED}：只保留 ${run.modelRequestCount} 次模型调用的骨架、用量与费用`;
  if (run.traceGap !== null) return `记录缺口：${run.traceGap}`;
  if (attempts.some((a) => a.state === 'unrecorded')) return '记录缺口：有模型调用在宿主退出时仍在进行，结束事实未记录';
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
  unrecorded: '未记录：宿主退出时仍在进行，结束事实、响应与 usage 均未知',
};

export function attemptLabel(attempt: AttemptView): string {
  const status = attempt.httpStatus === null ? '' : ` · HTTP ${attempt.httpStatus}`;
  return `${ATTEMPT[attempt.state]}${status}`;
}

export function credentialVersionLine(version: AttemptView['credentialVersion']): string {
  return `凭证观察版本 · ${version ?? '未记录'}`;
}

/**
 * 运行中显示实时输出；界面重新打开后还没收到新的实时输出时，显示宿主已记录的流式输出。
 * 结束后以宿主核心库里的输出为准。
 */
export function runOutput(run: RunSummary, live: string | undefined): string {
  const running = run.status.state === 'accepted' || run.status.state === 'running';
  return (running ? live : undefined) ?? run.output ?? '';
}

/** 一次提交的内容：目标工作目录（可选）、输入、继续的任务与附件（票 60、票 148）。 */
export type TurnContent = {
  workspaceId?: string;
  input: string;
  taskId: string | null;
  attachments: AttachmentRequest[];
};
/** 一次提交：内容与其幂等键。 */
export type Submission = { content: TurnContent; key: string };

/**
 * 本次提交使用的幂等键（票 07、票 148）：没有收到宿主答复的同一内容沿用原键重试，宿主据此返回原 Run 而不再创建；
 * 目标工作目录、输入、继续的任务或附件改变即是另一次提交，铸造新键。
 */
export function submission(pending: Submission | undefined, content: TurnContent, mint: () => string): Submission {
  return pending && JSON.stringify(pending.content) === JSON.stringify(content) ? pending : { content, key: mint() };
}

/** 交给宿主的一次提交：内容、幂等键与放行它的未保存门控决定（没有门控时为 null）。 */
export function turnSubmission(
  workspaceId: string | undefined,
  { content, key }: Submission,
  gateDecision: string | undefined,
): TurnSubmission {
  return {
    workspaceId: workspaceId ?? content.workspaceId ?? '',
    input: content.input,
    taskId: content.taskId,
    attachments: content.attachments,
    gateDecision: gateDecision ?? null,
    idempotencyKey: key,
  };
}

/** 宿主对提交的答复 → 受理的 Run（或排队项）与它推进的 Task（重复提交返回原项），或同键异内容的冲突原因。 */
export function acceptanceOutcome(reply: RunAcceptance): {
  runId?: string;
  taskId?: string;
  queueItem?: QueuedRunView;
  error?: string;
} {
  if (reply.kind === 'accepted') return { runId: reply.run.id, taskId: reply.run.taskId };
  if (reply.kind === 'queued') {
    return { queueItem: reply.queueItem, taskId: reply.queueItem.taskId ?? undefined };
  }
  if (reply.kind === 'erased') return { error: `这次提交的幂等键对应的原 Run ${reply.runId} 已彻底清除，未再执行` };
  return { error: `这次提交的幂等键已用于另一内容（Run ${reply.runId}），未受理` };
}

/** 票 173 / 票 20：运行中追问的 3 态主语义 + 终态说明（单源定义，供对话流与 RunBar 共用）。 */
export function followUpStateMeta(state: FollowUpState): {
  label: string;
  tone: Tone;
  canResend: boolean;
} {
  switch (state) {
    case 'queued':
      return { label: '排队中', tone: 'active', canResend: false };
    case 'acceptedWaitingBoundary':
      return { label: '已接受 · 等安全边界再生效', tone: 'active', canResend: false };
    case 'adopted':
      return { label: '已加入执行', tone: 'ok', canResend: false };
    case 'unconsumed':
      return { label: '未消费（可重发为新 Run）', tone: 'err', canResend: true };
    case 'unsupported':
      return { label: '当前 Provider 不支持运行中追问', tone: 'err', canResend: true };
    case 'cancelled':
      return { label: '已取消', tone: 'err', canResend: false };
  }
}

/** 票 173：排队 Run 的可读等待原因与重启待核对状态。 */
export function queueItemStatusLine(item: QueuedRunView): string {
  if (item.state === 'reconcileNeeded') {
    return item.waitReason || '上次退出前处于启动交接态，需核对后再决定是否取消';
  }
  if (item.needsUserConfirm) {
    return item.waitReason || '上次重启前尚未提交执行，请确认启动或取消';
  }
  if (item.state === 'claiming' || item.state === 'starting') {
    return '正在认领并启动…';
  }
  return item.waitReason || '排队等待执行';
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

/** 当前 Workspace 可用、宿主可派发且有输入时才可发送；宿主受理前仍会再次核对目录。 */
export function canSend(
  input: string,
  readiness: RunReadiness | undefined,
  workspace: WorkspaceView | null | undefined,
): boolean {
  return input.trim() !== '' && readiness?.blocked === null && workspace?.directory.state === 'available';
}

/** 发送的目标：当前 Workspace 的身份与显示的路径。 */
export function composerTarget(workspace: WorkspaceView | null | undefined): { id: string | undefined; line: string } {
  return { id: workspace?.workspace.id, line: workspace?.workspace.rootPath ?? '尚未打开文件夹' };
}

/** Run 受理时固定的 Provider Binding 与模型路径，逐项显示。 */
export function bindingFacts(b: ProviderBinding): Array<[string, string]> {
  return [
    ['Provider', `${b.agentProvider} · ${b.sdkPackage} ${b.sdkVersion} · adapter ${b.adapterVersion}`],
    ['模型服务', `${b.modelService} · ${b.modelId} · ${b.protocol}`],
    ['选用来源', b.modelSource ? sourceText(b.modelSource) : UNRECORDED],
    ['上游', b.upstreamBaseUrl],
    ['凭证来源', b.credentialSource ?? UNRECORDED],
    ['参数', b.parameters ? parametersText(b.parameters) : UNRECORDED],
    ['中继端点', b.relayEndpoint],
    ['服务身份', b.serviceId === null ? '未知（不按名称匹配价格）' : `服务 #${b.serviceId}`],
  ];
}

const UNRECORDED = '缺失（此 Run 受理时未记录）';

function sourceText(source: ModelSource): string {
  return source.kind === 'environment'
    ? '开发接缝（DURIO_MODEL_* 环境变量）'
    : `设置修订 ${source.revision ?? '（读取失败）'}（受理时冻结，之后的修订不影响本 Run）`;
}

/** 交给 Provider 的参数：值、来源与调整规则版本（票 70）。 */
function parametersText({ limits, rulesVersion }: ModelParameters): string {
  const values = `上下文 ${limits.contextWindow} · 输出上限 ${limits.maxOutputTokens} · 推理${limits.reasoning ? '开启' : '关闭'}`;
  const rules = rulesVersion === null ? '没有参数调整规则' : `参数调整规则版本 ${rulesVersion}`;
  return `${values}（adapter 默认值，未经该模型验证；${rules}）`;
}

export function readinessLine(readiness: RunReadiness | undefined): string {
  if (!readiness) return '正在读取宿主状态…';
  if (readiness.blocked !== null) return `不可派发 Run：${readiness.blocked}`;
  const s = readiness.modelService;
  return `可派发 · Pi SDK 经宿主中继 · ${s?.label} · ${s?.modelId} · ${s?.protocol}（凭证：${s?.credentialSource}）`;
}

/** 本次启动的隔离自检：未通过时说明原因，以及哪些功能照常。 */
export function isolationLine(readiness: RunReadiness | undefined): { tone: Tone; text: string } | null {
  const isolation = readiness?.isolation;
  switch (isolation?.state) {
    case undefined:
      return null;
    case 'pending':
      return { tone: 'active', text: '隔离自检进行中' };
    case 'passed':
      return {
        tone: 'ok',
        text: '隔离自检通过 · 命令只在 Seatbelt 边界内运行：Workspace 可读写，应用数据区、主目录与 loopback 被拒',
      };
    case 'failed':
      return { tone: 'err', text: `隔离自检未通过：${isolation.detail} · 不开始新 Run；浏览、编辑与诊断照常` };
  }
}

/** ToolCall 实际所在的执行边界：宿主为它下发的授权。 */
function boundaryFact(grant: ToolCallView['grant']): string {
  if (grant === null) return '未交给执行监督器';
  const list = (paths: string[]) => (paths.length === 0 ? '无' : paths.join('、'));
  return `Seatbelt · 可写 ${list(grant.readWrite)} · 只读执行 ${list(grant.readOnly)} · 禁区 ${list(grant.denied)}`;
}

export const DOT: Record<Tone, string> = { ok: 'bg-ok', err: 'bg-err', active: 'bg-active' };

/** Run 在界面上的称呼：它是所属 Task 的第几轮。 */
export function turnText(turnSeq: number): string {
  return `第 ${turnSeq} 轮`;
}

/** Run 列表的一行：有未结束的暂停时显示暂停两态（票 58），否则显示执行状态；多根项目展示目标 Workspace 名称与「已移除」标识（票 148）。 */
export function runRow(run: RunSummary, live: string | undefined, selected: boolean, showWorkspace = false) {
  const shown = pauseLine(run) ?? describeRun(run.status, run.lastAttemptUnreachable);
  const gap = run.traceGap === null ? '' : `Trace 记录缺口：${run.traceGap}`;
  const stop = stopView(run);
  const cleared = run.contentClearedAt !== null;
  const workspaceLabel = run.workspaceLabel || run.workspaceRoot.split('/').filter(Boolean).at(-1) || run.workspaceRoot;
  const workspaceBadge =
    showWorkspace || run.workspaceRemoved ? { label: workspaceLabel, removed: run.workspaceRemoved } : undefined;
  return {
    label: shown.label,
    dot: DOT[shown.tone],
    input: cleared ? CLEARED : run.input,
    output: cleared ? CLEARED : runOutput(run, live),
    note: [shown.detail, gap, stop.note].filter(Boolean).join(' · '),
    selected,
    canStop: stop.canStop,
    workspaceBadge,
  };
}

/** 只展示与当前选中 Run 对应的详情；切换 Run 后旧详情不再显示。 */
export function traceFor(detail: RunDetail | null | undefined, runId: string | undefined): RunDetail | undefined {
  return detail && detail.run.id === runId ? detail : undefined;
}

/** 登记过、但 Blob 库中已读不到的记录（票 71）：与尚未结束、从未保存分开说明。 */
const GONE = '的内容缺失：Blob 库中已没有这份记录';

/**
 * 已保存的请求与响应记录的文本；有发送时间时事件时间相对发送时间，否则显示接收时刻。没有响应记录时按 Attempt
 * 区分：已登记而内容缺失、响应尚未结束、结束了却没有保存（采集缺口）。请求记录总在登记 Attempt 之前保存。
 */
export function recordsText(
  records: AttemptRecords,
  attempt: Pick<AttemptView, 'sentAt' | 'state' | 'hasResponseRecord'>,
): { request: string; response: string } {
  const { request, response } = records;
  return {
    request: request ? prettyBody(request.body) : `请求记录${GONE}`,
    response: response ? responseText(response, attempt.sentAt) : noResponse(attempt),
  };
}

function noResponse({ state, hasResponseRecord }: Pick<AttemptView, 'state' | 'hasResponseRecord'>): string {
  if (hasResponseRecord) return `响应记录${GONE}`;
  return state === 'inFlight' ? '响应尚未结束：结束后才保存响应记录' : '采集缺口：这次响应的记录没有保存';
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

/** ToolCall 状态的展示：非 0 退出、结果未知与未执行都不显示为成功。停止请求另行标注，不替代实际结局。 */
function toolStatus(state: ToolCallState): { tone: Tone; label: string; detail: string } {
  switch (state.state) {
    case 'running':
      return { tone: 'active', label: '执行中', detail: '' };
    case 'exited':
      return exitStatus(state.exitCode, state.signal);
    case 'notStarted':
      return { tone: 'err', label: '未执行', detail: state.detail };
    case 'unknown':
      return { tone: 'err', label: '结果未知', detail: state.detail };
  }
}

/** 命令退出：0 为成功；被信号终止时说明信号，否则给出退出码。 */
function exitStatus(exitCode: number, signal: number | null): { tone: Tone; label: string; detail: string } {
  if (signal !== null)
    return { tone: 'err', label: `命令失败 · 被信号 ${signal} 终止（退出码 ${exitCode}）`, detail: '' };
  if (exitCode === 0) return { tone: 'ok', label: '退出码 0', detail: '' };
  return { tone: 'err', label: `命令失败 · 退出码 ${exitCode}`, detail: '' };
}

const requestName = (requests: ModelRequestView[], id: string) =>
  `模型调用 #${requests.find((r) => r.id === id)?.seq ?? '?'}`;

/** 一次 ToolCall：状态、实际参数与执行者，以及提出它和接收其结果的模型调用。 */
export function describeToolCall(tool: ToolCallView, requests: ModelRequestView[], cleared = false) {
  const status = toolStatus(tool.state);
  const pid = tool.supervisorPid === null ? '未启动' : `pid ${tool.supervisorPid}`;
  const facts: [string, string][] = [
    ['命令', cleared ? CLEARED : tool.command],
    ['Workspace', tool.workspaceRoot],
    ['实际执行者', `${tool.executor}（${pid}）`],
    ['执行边界', boundaryFact(tool.grant)],
    ['补充授权', accessFact(tool)],
    ['调用标识', `${tool.providerCallId} · 模型协议 ${tool.modelCallId}`],
    ['来源', `${requestName(requests, tool.proposedBy)} 的响应`],
    ['结果交给模型', tool.resultRequestId === null ? '尚未交给模型' : requestName(requests, tool.resultRequestId)],
    ['完整输出', cleared ? CLEARED : tool.outputBytes === null ? '未保存' : `${tool.outputBytes} 字节`],
    ['宿主停止', tool.hostStop ?? '无'],
    ['进程收束', collectionFact(tool)],
    ...gitEffectFacts(tool.gitEffects),
  ];
  const stops = `${tool.stopRequested ? ' · 已请求停止' : ''}${tool.hostStop === null ? '' : ' · 宿主已要求停止'}`;
  return {
    tone: tool.collection?.state === 'pending' ? 'err' : status.tone,
    label: `ToolCall #${tool.seq} · ${tool.tool} · ${status.label}${stops}`,
    detail: status.detail,
    facts,
  };
}

/** 模型调用首次携带了哪些 ToolCall 的结果。 */
export function requestSources(request: ModelRequestView, tools: ToolCallView[]): string {
  const seqs = tools.filter((t) => request.sourceToolCallIds.includes(t.id)).map((t) => `#${t.seq}`);
  return seqs.length === 0 ? '' : `来源 ToolCall ${seqs.join('、')}`;
}

/**
 * 完整输出与模型实际收到的结果视图，分别显示；缺失如实说明：登记过的输出或已交出的结果读不到时是记录缺失，
 * 不说成未保存或尚未交给模型（票 71）。
 */
export function toolRecordsText(
  records: ToolCallRecords,
  tool: Pick<ToolCallView, 'outputBytes' | 'resultRequestId'>,
  requests: ModelRequestView[],
) {
  const view = records.modelView;
  const saved = tool.outputBytes === null ? '完整输出未保存' : `完整输出${GONE}（登记时 ${tool.outputBytes} 字节）`;
  const given = tool.resultRequestId;
  const unread =
    given === null
      ? '尚未交给模型'
      : `已交给${requestName(requests, given)}，但该请求的记录缺失，取不出模型实际收到的结果`;
  return {
    output: records.output ?? saved,
    modelView: view?.output ?? unread,
    modelViewTitle: view
      ? `模型实际收到的结果 · ${requestName(requests, view.modelRequestId)}（Attempt ${view.attemptId}）请求原文中的工具结果`
      : '模型实际收到的结果',
  };
}

const BATCH: Record<ChangeBatchState, { tone: Tone; label: string }> = {
  capturing: { tone: 'active', label: '正在建立写入前基线' },
  open: { tone: 'ok', label: '基线完整，持有写入归属' },
  blocked: { tone: 'err', label: '基线不完整，已阻止写入' },
  released: { tone: 'ok', label: '批次已结束' },
};

const EXCLUSION: Record<ExclusionRule, string> = {
  gitMetadata: 'Git 元数据：不进检查点，代码回退不改动它',
  dependencies: '依赖安装目录：不保护，恢复时不会还原，需由包管理器重新生成',
};

export function gapText(reason: GapReason): string {
  switch (reason.kind) {
    case 'unreadable':
      return `读取失败：${reason.detail}`;
    case 'changedDuringCapture':
      return '捕获期间被改动，无法确认版本';
    case 'tooLarge':
      return `超过单文件上限（${reason.bytes} / ${reason.limit} 字节），未保存`;
    case 'specialFile':
      return `不支持的特殊文件（${reason.fileType}）`;
    case 'nonUtf8Name':
      return '名称不是 UTF-8，无法准确记录';
    case 'secretContent':
      return '含宿主已知的秘密：原样保存会泄露，脱敏后又不是原版本，未保存';
  }
}

/** 批次结束不证明进程已收束或占用已解除；是否建立基线另行表达。 */
function batchStatus(batch: ChangeBatchView): { tone: Tone; label: string } {
  if (batch.state === 'released' && batch.baseline === null) return { tone: 'err', label: '基线未建立，批次已结束' };
  return BATCH[batch.state];
}

function protectionState(base: BaselineView | null): string {
  if (base === null) return '尚无基线，未开始写入';
  return base.gaps.length === 0 ? '完整' : `不完整：${base.gaps.length} 项未能保护，未开始写入`;
}

/**
 * Change Batch 的展示（票 53）：批次身份、基线版本与保护状态；保护范围列出按规则排除的路径及其不可恢复后果、
 * 没能保护的路径及原因。没有基线时不显示任何保护范围。
 */
export function describeChangeBatch(batch: ChangeBatchView) {
  const status = batchStatus(batch);
  const base = batch.baseline;
  const cleared = batch.checkpointClearedAt !== null;
  const scope = !base
    ? '—'
    : cleared
      ? '基线内容已清理'
      : `${base.rootPath} 下 ${base.files} 个文件、${base.directories} 个目录、${base.symlinks} 个链接，共 ${base.bytes} 字节；不按 ignore 规则排除`;
  const captured = base && (cleared ? '基线内容已清理' : `捕获于 ${new Date(base.capturedAt).toISOString()}`);
  const facts: [string, string][] = [
    ['批次', batch.id],
    ['基线版本', base ? `${base.checkpointId} · ${captured}` : '尚未建立'],
    ['保护范围', scope],
    ['保护状态', protectionState(base)],
  ];
  return {
    tone: status.tone,
    label: `Change Batch #${batch.seq} · ${status.label}`,
    facts,
    excluded: base ? base.exclusions.map((e) => `${e.path} — ${EXCLUSION[e.rule]}`) : [],
    gaps: base ? base.gaps.map((g) => `${g.path} — ${gapText(g.reason)}`) : [],
    /** 票 127：检查点按保留规则清理后的说明；完好时为空。 */
    retention: cleared ? '检查点已按保留规则清理：这个批次不能再恢复' : '',
    /** 票 127：「固定」开关。没有完整基线或检查点已清理时，没有可以固定的恢复点。 */
    pin: {
      pinned: batch.pinned,
      label: batch.pinned ? '取消固定' : '固定',
      available: base !== null && base.gaps.length === 0 && !cleared,
    },
  };
}

/** 票 127：批次区顶部的「最早可恢复到」。 */
export function earliestRestorableLine(at: number | null): string {
  return at === null ? '当前 Workspace 没有可以恢复的检查点' : `最早可恢复到 ${new Date(at).toISOString()}`;
}

/**
 * 票 59：Run 的停止控制。请求、生效与资源结果分开说：执行中且没有请求过停止才可停止；已请求而仍在执行为正在停止；
 * 进程收束仍未确认时为停止未决（Workspace 写入占用保持），不因 Run 已结束就说已停止。
 */
export function stopView(run: RunSummary): { canStop: boolean; note: string } {
  const live = run.status.state === 'accepted' || run.status.state === 'running';
  const stop = run.stopRequest;
  if (run.unsettledProcesses > 0) {
    return {
      canStop: false,
      note: `停止未决：${run.unsettledProcesses} 个命令的进程收束未确认，Workspace 写入占用保持`,
    };
  }
  if (stop === null) return { canStop: live, note: '' };
  const note = live ? `正在停止（${stop.reason}）：不再派发新动作，正在收束在途工作` : `已按请求停止（${stop.reason}）`;
  return { canStop: false, note };
}

const STOP_REPLY: Record<StopAnswer['kind'], string> = {
  stopping: '已停止派发，正在收束在途工作',
  repeated: '此前已请求停止',
  ended: 'Run 已结束，没有可停止的执行',
};

/** 票 59：宿主对停止请求的处理结果。 */
export function stopAnswerLine(answer: StopAnswer): { tone: Tone; text: string } {
  return { tone: 'ok', text: STOP_REPLY[answer.kind] };
}

/** 原 OS 收束记录与用户裁定分开：只有适用于原对象的裁定才能解除本对象写入占用。 */
function collectionFact(tool: ToolCallView): string {
  const released = userReleaseLine(tool.userRelease);
  if (released) return released;
  const collection = tool.collection;
  if (collection === null) return '—（命令没有启动）';
  if (collection.state === 'pending') {
    const running = collection.running.length === 0 ? '' : ` · 仍在运行 ${collection.running.join('、')}`;
    return `未确认：${collection.detail}${running} · Workspace 写入占用保持`;
  }
  const forced = collection.forced ? ' · 宽限期满后强制终止过' : '';
  return `已收束${forced} · 组长 pid ${tool.processLeader ?? '未知'} 的进程组里已没有运行中的成员`;
}

// ---------------------------------------------------------------------------
// 票 181：对话流结构化工具步投影（纯函数，仅使用 src/ui/icons.ts 已登记图标）
// ---------------------------------------------------------------------------

export type ChatToolCategory = 'read' | 'write' | 'edit' | 'bash' | 'dev_server' | 'other';

export type ChatToolCategoryMeta = {
  category: ChatToolCategory;
  icon: IconName;
  verb: string;
  deduplicateTarget: boolean;
  formatGroupCount: (count: number) => string;
};

const TOOL_CATEGORIES: Record<ChatToolCategory, ChatToolCategoryMeta> = {
  read: {
    category: 'read',
    icon: 'file',
    verb: '读取',
    deduplicateTarget: true,
    formatGroupCount: (n) => `读取了 ${n} 个文件`,
  },
  write: {
    category: 'write',
    icon: 'file',
    verb: '写入',
    deduplicateTarget: true,
    formatGroupCount: (n) => `写入了 ${n} 个文件`,
  },
  edit: {
    category: 'edit',
    icon: 'pencil',
    verb: '编辑',
    deduplicateTarget: true,
    formatGroupCount: (n) => `编辑了 ${n} 个文件`,
  },
  bash: {
    category: 'bash',
    icon: 'terminal',
    verb: '运行',
    deduplicateTarget: false,
    formatGroupCount: (n) => `运行了 ${n} 条命令`,
  },
  dev_server: {
    category: 'dev_server',
    icon: 'activity',
    verb: '后台服务',
    deduplicateTarget: false,
    formatGroupCount: (n) => `启动了 ${n} 项后台服务`,
  },
  other: {
    category: 'other',
    icon: 'terminal',
    verb: '调用',
    deduplicateTarget: false,
    formatGroupCount: (n) => `调用了 ${n} 次工具`,
  },
};

export function classifyToolCategory(toolName: string): ChatToolCategoryMeta {
  if (Object.hasOwn(TOOL_CATEGORIES, toolName)) {
    return TOOL_CATEGORIES[toolName as ChatToolCategory];
  }
  return TOOL_CATEGORIES.other;
}

export function summarizeToolTarget(command: string, maxLen = 120): string {
  const firstLine =
    command
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find((line) => line.length > 0) ?? '';
  const collapsed = firstLine.replace(/\s+/g, ' ');
  if (collapsed.length <= maxLen) return collapsed;
  return `${collapsed.slice(0, Math.max(1, maxLen - 1))}…`;
}

export function formatDurationMs(ms: number | null | undefined): string | null {
  if (ms === null || ms === undefined || !Number.isFinite(ms) || ms < 0) return null;
  if (ms < 1000) return '<1s';
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)}s`;
  const totalSeconds = Math.floor(ms / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return seconds === 0 ? `${minutes}m` : `${minutes}m ${seconds}s`;
}

export type ChatToolStep = {
  id: string;
  seq: number;
  category: ChatToolCategory;
  icon: IconName;
  verb: string;
  target: string;
  state: 'running' | 'ok' | 'failed';
  statusMeta: string | null;
  durationText: string | null;
  hasGitEffect: boolean;
  warningText: string | null;
  cleared: boolean;
  focused: boolean;
  exemptFromFold: boolean;
  tool: ToolCallView;
};

type ResolvedChatToolState = {
  state: 'running' | 'ok' | 'failed';
  statusMeta: string | null;
  stateDetail: string | null;
};

function resolveExitedToolState(
  state: Extract<ToolCallState, { state: 'exited' }>,
  collection: ToolCallView['collection'],
): ResolvedChatToolState {
  if (collection?.state === 'pending') {
    return { state: 'failed', statusMeta: '进程未收束', stateDetail: collection.detail || null };
  }
  if (state.signal !== null) {
    return { state: 'failed', statusMeta: `信号 ${state.signal}`, stateDetail: null };
  }
  if (state.exitCode === 0) {
    return { state: 'ok', statusMeta: null, stateDetail: null };
  }
  return { state: 'failed', statusMeta: `exit ${state.exitCode}`, stateDetail: null };
}

function resolveChatToolState(tool: ToolCallView): ResolvedChatToolState {
  if (tool.state.state === 'running') {
    return { state: 'running', statusMeta: null, stateDetail: null };
  }
  if (tool.state.state === 'exited') {
    return resolveExitedToolState(tool.state, tool.collection);
  }
  const statusMeta = tool.state.state === 'notStarted' ? '未执行' : '结果未知';
  return { state: 'failed', statusMeta, stateDetail: tool.state.detail || null };
}

export function projectChatToolStep(
  tool: ToolCallView,
  options: { approvals: readonly ApprovalView[]; cleared: boolean; focused: boolean },
): ChatToolStep {
  const meta = classifyToolCategory(tool.tool);
  const resolved = resolveChatToolState(tool);
  const restart = restartNote(tool, [...options.approvals]);
  const warningText = [resolved.stateDetail, restart].filter(Boolean).join(' · ') || null;
  const durationText = tool.endedAt !== null ? formatDurationMs(tool.endedAt - tool.requestedAt) : null;
  const exemptFromFold =
    resolved.state === 'running' || resolved.state === 'failed' || options.focused || warningText !== null;

  return {
    id: tool.id,
    seq: tool.seq,
    category: meta.category,
    icon: meta.icon,
    verb: meta.verb,
    target: options.cleared ? CLEARED : summarizeToolTarget(tool.command),
    state: resolved.state,
    statusMeta: resolved.statusMeta,
    durationText,
    hasGitEffect: tool.gitEffects != null,
    warningText,
    cleared: options.cleared,
    focused: options.focused,
    exemptFromFold,
    tool,
  };
}

export type ToolOutputLine = {
  lineNo: number;
  kind: 'add' | 'del' | 'context' | 'plain';
  prefix: string;
  text: string;
};

function classifyDiffLine(line: string, lineNo: number): ToolOutputLine {
  if (line.startsWith('+') && !line.startsWith('+++')) {
    return { lineNo, kind: 'add', prefix: '+', text: line.slice(1) };
  }
  if (line.startsWith('-') && !line.startsWith('---')) {
    return { lineNo, kind: 'del', prefix: '-', text: line.slice(1) };
  }
  if (line.startsWith(' ')) {
    return { lineNo, kind: 'context', prefix: ' ', text: line.slice(1) };
  }
  return { lineNo, kind: 'plain', prefix: '', text: line };
}

export function parseToolOutputLines(output: string): { isDiff: boolean; lines: ToolOutputLine[] } {
  const rawLines = output.split(/\r?\n/);
  const hasHunk = rawLines.some((l) => l.startsWith('@@ '));
  const hasHeaders = rawLines.some((l) => l.startsWith('--- ')) && rawLines.some((l) => l.startsWith('+++ '));
  if (!hasHunk && !hasHeaders) {
    return { isDiff: false, lines: [] };
  }
  return { isDiff: true, lines: rawLines.map((line, i) => classifyDiffLine(line, i + 1)) };
}
