import { PROTOCOL_VERSION, type HostFrame, type RejectReason, type ToolExecResult } from '@durio/protocol';

export type ParsedHostFrame = { ok: true; frame: HostFrame } | { ok: false; error: string };

type Fields = Record<string, unknown>;

/**
 * 每种 RejectReason 的字段校验。`satisfies` 让键集合跟随 crates/protocol 生成的类型：
 * Rust 侧增删变体后 `pnpm protocol:gen` 会使这里的类型检查失败，规则不会悄悄漂移。
 */
const rejectReasonValid = {
  authFailed: () => true,
  protocolIncompatible: (r: Fields) =>
    typeof r.hostProtocolVersion === 'number' &&
    (r.gatewayProtocolVersion === null || typeof r.gatewayProtocolVersion === 'number'),
  malformedHello: (r: Fields) => typeof r.detail === 'string',
} satisfies Record<RejectReason['kind'], (reason: Fields) => boolean>;

const allStrings = (f: Fields, keys: string[]) => keys.every((k) => typeof f[k] === 'string');
const isNonNegativeSafeInt = (value: unknown): value is number => Number.isSafeInteger(value) && (value as number) >= 0;

/** 宿主随成功文件操作下发的独立规则注入批次（票 156）。 */
function ruleInjectionValid(value: unknown): boolean {
  return (
    value === undefined ||
    (isFields(value) && listOf(value.rules, (rule) => allStrings(rule, ['path', 'triggerPath', 'content'])))
  );
}

const optionalString = (value: unknown) => value === undefined || typeof value === 'string';
const optionalPositiveInt = (value: unknown) =>
  value === undefined || (Number.isSafeInteger(value) && (value as number) >= 1);

/** 宿主随 followUp 下发的附件快照与规则载荷（票 173）：边界严格校验数组，缺省即拒绝。 */
function followUpAttachmentsValid(value: unknown): boolean {
  return listOf(
    value,
    (item) =>
      allStrings(item, ['path', 'content', 'sha256']) &&
      optionalString(item.workspaceId) &&
      optionalString(item.workspaceLabel) &&
      optionalPositiveInt(item.startLine) &&
      optionalPositiveInt(item.endLine),
  );
}

function preparedRulesValid(value: unknown): boolean {
  return listOf(value, (rule) => allStrings(rule, ['path', 'triggerPath', 'content']));
}

/** 每种 ToolExecResult 的字段校验；键集合跟随生成的类型。 */
const toolResultValid = {
  exited: (r: Fields) =>
    Number.isSafeInteger(r.exitCode) &&
    isFields(r.output) &&
    typeof r.output.blobId === 'string' &&
    isNonNegativeSafeInt(r.output.byteLen) &&
    ruleInjectionValid(r.ruleInjection),
  failed: (r: Fields) => typeof r.detail === 'string',
} satisfies Record<ToolExecResult['kind'], (result: Fields) => boolean>;

const stringOrNull = (value: unknown) => value === null || typeof value === 'string';
const listOf = (value: unknown, valid: (item: Fields) => boolean) =>
  Array.isArray(value) && value.every((item) => isFields(item) && valid(item));

/** 宿主为 Run 准备的上下文（票 60）：说明文件、项目事实与此前的 Turn。 */
function contextValid(context: unknown): boolean {
  return (
    isFields(context) &&
    listOf(context.instructions, (i) => allStrings(i, ['path', 'content'])) &&
    stringOrNull(context.projectFacts) &&
    listOf(context.history, (t) => typeof t.prompt === 'string' && stringOrNull(t.reply))
  );
}

/** 宿主交给 Provider 的模型限制（票 70）：非负整数的上下文与输出上限、布尔的推理开关。 */
function limitsValid(limits: unknown): boolean {
  return (
    isFields(limits) &&
    isNonNegativeSafeInt(limits.contextWindow) &&
    isNonNegativeSafeInt(limits.maxOutputTokens) &&
    typeof limits.reasoning === 'boolean'
  );
}

/** 每种 HostFrame 的校验；返回 undefined 表示通过，否则返回原因。 */
const frameProblem = {
  welcome: (f: Fields, instanceId: string) => {
    // 只把已确认是数字的值写进描述：转换未知对象可能抛异常。
    if (typeof f.protocolVersion !== 'number') return 'welcome 缺少数字形式的协议版本';
    if (f.protocolVersion !== PROTOCOL_VERSION) return `协议版本不兼容：${f.protocolVersion}`;
    if (f.gatewayInstanceId !== instanceId) return 'welcome 的实例身份与本 Gateway 不符';
    return undefined;
  },
  rejected: (f: Fields) => {
    const reason = f.reason;
    if (!isFields(reason) || !isKey(rejectReasonValid, reason.kind)) return '拒绝原因的类型未知';
    return rejectReasonValid[reason.kind](reason) ? undefined : '拒绝原因缺少字段';
  },
  startRun: (f: Fields) => {
    if (!allStrings(f, ['runId', 'provider', 'workspaceRoot', 'providerStateDir', 'input', 'toolOutputToken']))
      return 'startRun 缺少字段';
    if ((f.providerStateDir as string).trim() === '') return 'startRun 的 providerStateDir 不能为空';
    if (!contextValid(f.context)) return 'startRun 的上下文缺少字段';
    const model = f.model;
    return isFields(model) && allStrings(model, ['id', 'api', 'baseUrl', 'relayToken']) && limitsValid(model.limits)
      ? undefined
      : 'startRun 的模型路径缺少字段';
  },
  abortRun: (f: Fields) => (allStrings(f, ['runId', 'reason']) ? undefined : 'abortRun 缺少字段'),
  pauseRun: (f: Fields) =>
    allStrings(f, ['runId', 'pauseId']) && isNonNegativeSafeInt(f.epoch) ? undefined : 'pauseRun 缺少字段',
  resumeRun: (f: Fields) =>
    allStrings(f, ['runId', 'pauseId']) &&
    isNonNegativeSafeInt(f.nextEpoch) &&
    (f.replanNote === undefined || typeof f.replanNote === 'string')
      ? undefined
      : 'resumeRun 缺少字段',
  followUp: (f: Fields) => {
    if (!allStrings(f, ['runId', 'followupId', 'turnId', 'input'])) return 'followUp 缺少字段';
    if ((f.input as string).trim() === '') return 'followUp 的 input 不能为空';
    if (!followUpAttachmentsValid(f.attachments)) return 'followUp 的附件字段无效';
    if (!preparedRulesValid(f.rules)) return 'followUp 的规则字段无效';
    return undefined;
  },
  toolExecFinished: (f: Fields) => {
    if (!allStrings(f, ['runId', 'callId'])) return 'toolExecFinished 缺少字段';
    const result = f.result;
    if (!isFields(result) || !isKey(toolResultValid, result.kind)) return '工具结果的类型未知';
    return toolResultValid[result.kind](result) ? undefined : '工具结果缺少字段';
  },
  runEventsAcked: (f: Fields) =>
    typeof f.runId === 'string' && isNonNegativeSafeInt(f.seq) ? undefined : 'runEventsAcked 缺少字段',
  ping: (f: Fields) =>
    isNonNegativeSafeInt(f.seq) && isNonNegativeSafeInt(f.sentMonotonicMs) && isNonNegativeSafeInt(f.connectionEpoch)
      ? undefined
      : 'ping 缺少字段',
  powerState: (f: Fields) =>
    (f.state === 'awake' || f.state === 'sleeping') && isNonNegativeSafeInt(f.powerEpoch)
      ? undefined
      : 'powerState 缺少字段',
} satisfies Record<HostFrame['type'], (frame: Fields, instanceId: string) => string | undefined>;

/** 控制通道所处阶段允许的帧：握手只回 welcome／rejected，之后只有 Run 与控制／心跳命令。 */
const allowedIn = {
  handshake: ['welcome', 'rejected'],
  connected: [
    'startRun',
    'abortRun',
    'pauseRun',
    'resumeRun',
    'followUp',
    'toolExecFinished',
    'runEventsAcked',
    'ping',
    'powerState',
  ],
} satisfies Record<string, HostFrame['type'][]>;

export type ChannelPhase = keyof typeof allowedIn;

/** 解析宿主发来的一行控制帧，核对它在当前阶段是否允许，以及协议版本与实例关联。 */
export function parseHostFrame(line: string, instanceId: string, phase: ChannelPhase): ParsedHostFrame {
  let value: unknown;
  try {
    value = JSON.parse(line);
  } catch {
    return { ok: false, error: '控制帧不是合法 JSON' };
  }
  if (!isFields(value) || !isKey(frameProblem, value.type)) return { ok: false, error: '控制帧类型未知' };
  if (!(allowedIn[phase] as string[]).includes(value.type))
    return { ok: false, error: `${phase} 阶段不应收到 ${value.type}` };
  const problem = frameProblem[value.type](value, instanceId);
  // 通过上面的逐字段校验后，形状与生成的 HostFrame 一致。
  return problem ? { ok: false, error: problem } : { ok: true, frame: value as HostFrame };
}

function isFields(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isKey<T extends object>(table: T, key: unknown): key is keyof T {
  return typeof key === 'string' && Object.hasOwn(table, key);
}
