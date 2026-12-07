// Pi SDK adapter（票 07、票 25）：Pi 的 Agent Loop 在 Gateway 进程内运行。
// 模型只经宿主为本 Run 开的中继端点访问：Pi 的 Model.baseUrl 指向中继，凭证是本 Run 的中继 token。
// 不加载用户既有的 Pi 扩展、技能、上下文文件或默认工具；关闭会额外发送模型请求的重试、压缩与缓存预热。
// 说明文件、项目事实与同一 Task 此前的 Turn 只来自宿主在 StartRun 中交来的上下文（票 60）。
// `bash` 经 BashOperations 委派给宿主执行（票 45，Host Tool Execution）：Gateway 不自行运行命令，
// 也不把 Pi 给的工作目录与 Gateway 环境交出去；宿主在本 Run 的 Workspace 内以自己构造的环境执行。
// 票 61：read／write／edit／ls 的文件动作经 Operations、grep／find 整体换成宿主工具，同样交给宿主（[`hostFileTools`]）；
// 票 65：宿主内置工具 `dev_server`（[`devServerTool`]）启动、停止或查看本 Run 的长期开发服务器，同样交给宿主。
// 只启用这八个工具，Gateway 不执行项目程序、不下载工具。
// 宿主只交回完整输出的 Blob 引用；Gateway 经读取短连接取回并核对后才交给 Pi，取不回时报告宿主并中止本 Run。
// 票 57：bash 多两个参数——命令需要的 Workspace 之外资源（`access`）与用途（`purpose`）。它们只是请求，原样交给宿主；
// 是否执行由宿主按有效授权与用户的批准决定，Gateway 不做判断。
import { readFileSync } from 'node:fs';
import { isAbsolute } from 'node:path';
import { InMemoryCredentialStore } from '@earendil-works/pi-ai';
import {
  createAgentSession,
  createBashToolDefinition,
  createExtensionRuntime,
  defineTool,
  ModelRuntime,
  SessionManager,
  SettingsManager,
  VERSION,
  type AgentSession,
  type BashOperations,
  type ResourceLoader,
} from '@earendil-works/pi-coding-agent';
import {
  PI_SDK_PROVIDER,
  type AgentProvider,
  type RequestedAccess,
  type HostFrame,
  type PriorTurn,
  type RunContext,
  type RunEvent,
  type RunEventWater,
  type RunOutcome,
  type ToolExecResult,
} from '@durio/protocol';
import type { RunCommand, SendEvent } from './control.ts';
import { devServerTool } from './devServer.ts';
import { hostFileTools } from './fileTools.ts';
import {
  askHost,
  clearRunWaiters,
  fetched,
  modelCallId,
  waiterKey,
  type HostLink,
  type ToolOutputs,
  type ToolWaiters,
} from './hostCall.ts';
import { ACK_LIMITS, createSleepAwareClock, runStream, type RunStream, type SleepAwareClock } from './runEvents.ts';
import { readToolOutput } from './toolOutput.ts';

export const PI_SDK_PACKAGE = '@earendil-works/pi-coding-agent';
/** Pi 内部的 provider 名；只指向宿主中继，没有其他可回落的服务。 */
const RELAY_PROVIDER = 'durio-relay';
const SUPPORTED_API = 'openai-responses';

type StartRun = Extract<HostFrame, { type: 'startRun' }>;
type FollowUp = Extract<HostFrame, { type: 'followUp' }>;
export type { ToolOutputs } from './hostCall.ts';
export { modelCallId } from './hostCall.ts';

/** Gateway 实际加载的 Pi SDK 版本（Pi 运行时读自其 package.json）与 adapter 版本。 */
export function piSdkProvider(): AgentProvider {
  const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')) as { version: string };
  return { id: PI_SDK_PROVIDER, sdkPackage: PI_SDK_PACKAGE, sdkVersion: VERSION, adapterVersion: pkg.version };
}

/** 会额外发送模型请求或访问网络的功能一律关闭：每次 HTTP 请求都对应 Pi 的一次模型调用。 */
const SETTINGS = {
  transport: 'sse',
  compaction: { enabled: false },
  retry: { enabled: false, maxRetries: 0, provider: { maxRetries: 0 } },
  cacheWarming: 'off',
  enableInstallTelemetry: false,
  enableAnalytics: false,
} as const;

/** 本 Run 启用的工具：都经宿主执行。 */
const HOST_TOOLS = ['bash', 'read', 'write', 'edit', 'ls', 'grep', 'find', 'dev_server'] as const;

function isHostTool(name: string): boolean {
  return (HOST_TOOLS as readonly string[]).includes(name);
}

const SYSTEM_PROMPT =
  "You are the durio coding agent working in this run's workspace. Your tools run through the durio host: " +
  '`read`, `write`, `edit` and `ls` work on files, `grep` and `find` search them, and `bash` runs a shell command ' +
  'and returns its combined output and exit code. A non-zero exit code means the command failed. Use the file ' +
  'tools to create and change files, `bash` to install, test, build or run, and `dev_server` to start a development ' +
  'server that keeps running in the background until the run ends. Everything can only reach the ' +
  'workspace and the registered toolchain; a file tool given a path outside the workspace asks the user first, ' +
  'and a command that needs another path must list it in `access` and say why in `purpose`. The user decides; ' +
  'if access is refused the tool fails with the reason. Answer in plain text when no tool is needed. ' +
  'Unless the user explicitly requests it in this Task, do not commit, switch or create branches, rewrite history, or push.';

/** 命令声明的资源与用途；没有声明时为空。 */
export type Declared = { access: RequestedAccess[]; purpose: string };
const NOTHING_DECLARED: Declared = { access: [], purpose: '' };

/** bash 参数里多出的两项（JSON Schema；Pi 按普通 JSON Schema 校验）。 */
const DECLARED_PARAMETERS = {
  access: {
    type: 'array',
    description:
      'Paths outside the workspace and registered toolchain that the command needs, each with the action it needs. ' +
      'Relative paths are resolved from the workspace. Only a request: the user approves or refuses it.',
    items: {
      type: 'object',
      properties: {
        path: { type: 'string' },
        action: { type: 'string', enum: ['read', 'write'], description: 'read also allows executing' },
      },
      required: ['path', 'action'],
    },
  },
  purpose: { type: 'string', description: 'Why the command needs the paths in `access`; shown to the user.' },
};

/**
 * 把一次 Pi bash 调用交给宿主执行：以 toolCallId 关联请求与回复；中止或超时请宿主停止命令。宿主确认事件滞后时
 * 不交出。
 * 不使用 Pi 传入的 cwd 与 env（那是 Gateway 自身的环境）。
 */
export function hostShell(
  runId: string,
  toolCallId: string,
  waiters: ToolWaiters,
  events: RunStream,
  outputs: ToolOutputs,
  declared: Declared = NOTHING_DECLARED,
): BashOperations {
  const link = { runId, waiters, events, outputs };
  return {
    exec: async (command, _cwd, { onData, signal, timeout }) => {
      const request: RunEvent = {
        type: 'toolExecRequested',
        callId: toolCallId,
        modelCallId: modelCallId(toolCallId),
        command,
        ...declared,
      };
      const { result, stopped } = await askHost(link, toolCallId, request, { signal, timeout });
      return delivered(result, toolCallId, outputs, onData, stopped);
    },
  };
}

/**
 * 宿主的结果交给 Pi 的 bash 工具：取回的完整输出经 `onData`，退出码作为返回值；宿主失败抛出宿主给出的原因。
 * Pi 已请求停止时，不论命令实际如何结束（宿主另行记录），都按 Pi 自己的约定抛出 `aborted`／`timeout:<秒>`，
 * 与 Pi 本地执行在中止后的行为一致。
 */
async function delivered(
  result: ToolExecResult,
  callId: string,
  outputs: ToolOutputs,
  onData: (data: Buffer) => void,
  stopped: string | undefined,
) {
  if (result.kind === 'failed') throw new Error(result.detail);
  onData(await fetched(callId, result.output, outputs));
  if (stopped) throw new Error(stopped);
  return { exitCode: result.exitCode };
}

/**
 * Pi 的 bash 工具定义，每次调用以该调用的 toolCallId 与它声明的资源、用途交给宿主；不向命令暴露 Pi 会话环境变量。
 * 参数在 Pi 的 bash 之上加 `access` 与 `purpose`。
 */
function hostBashTool(cwd: string, operationsFor: (toolCallId: string, declared: Declared) => BashOperations) {
  const shape = createBashToolDefinition(cwd, { exposeSessionEnvironment: false });
  const parameters = {
    ...shape.parameters,
    properties: { ...shape.parameters.properties, ...DECLARED_PARAMETERS },
  } as unknown as typeof shape.parameters;
  return defineTool({
    ...shape,
    parameters,
    execute: (toolCallId, params, signal, onUpdate, ctx) => {
      const { access = [], purpose = '' } = params as Partial<Declared>;
      return createBashToolDefinition(cwd, {
        operations: operationsFor(toolCallId, { access, purpose }),
        exposeSessionEnvironment: false,
      }).execute(toolCallId, params, signal, onUpdate, ctx);
    },
  });
}

/**
 * Pi 不自行加载任何用户或项目资源：没有扩展、技能、提示模板。说明文件与项目事实只用宿主读好并记录的内容（票 60）。
 */
function hostResources({ instructions, projectFacts }: RunContext): ResourceLoader {
  const agentsFiles = instructions.map(({ path, content }) => ({ path, content }));
  return {
    getExtensions: () => ({ extensions: [], errors: [], runtime: createExtensionRuntime() }),
    getSkills: () => ({ skills: [], diagnostics: [] }),
    getPrompts: () => ({ prompts: [], diagnostics: [] }),
    getThemes: () => ({ themes: [], diagnostics: [] }),
    getAgentsFiles: () => ({ agentsFiles }),
    getSystemPrompt: () => SYSTEM_PROMPT,
    getSystemPromptSource: () => undefined,
    getAppendSystemPrompt: () => (projectFacts === null ? [] : [projectFacts]),
    getAppendSystemPromptSources: () => [],
    extendResources: () => {},
    reload: async () => {},
  };
}

/**
 * 向 Pi 描述中继后面的模型（票 70）：上下文、输出上限与推理开关只用宿主交来的限制（宿主连同来源记入 Binding）。
 * 价格填 0 只因 Pi 要求有值：durio 的用量与费用只来自中继记录，不用 Pi 的估算。
 */
export function relayModel({ id, limits }: StartRun['model']) {
  return {
    type: 'chat' as const,
    id,
    name: id,
    reasoning: limits.reasoning,
    input: ['text' as const],
    cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
    contextWindow: limits.contextWindow,
    maxTokens: limits.maxOutputTokens,
  };
}

async function createSession(
  command: StartRun,
  link: HostLink,
  createSessionImpl: typeof createAgentSession,
): Promise<AgentSession> {
  const { model: route, workspaceRoot: cwd, providerStateDir } = command;
  if (!isAbsolute(providerStateDir)) throw new Error(`非法的 Provider 私有状态目录：${providerStateDir}`);
  if (route.api !== SUPPORTED_API) throw new Error(`不支持的模型协议：${route.api}`);
  const modelRuntime = await ModelRuntime.create({
    credentials: new InMemoryCredentialStore(),
    modelsPath: null,
    refreshOnCreate: false,
  });
  modelRuntime.registerProvider(RELAY_PROVIDER, {
    name: 'durio relay',
    baseUrl: route.baseUrl,
    apiKey: route.relayToken,
    api: SUPPORTED_API,
    models: [relayModel(route)],
  });
  const model = modelRuntime.getModel(RELAY_PROVIDER, route.id);
  if (!model) throw new Error(`中继模型未注册：${route.id}`);
  const { session } = await createSessionImpl({
    cwd,
    agentDir: providerStateDir,
    model,
    thinkingLevel: 'off',
    modelRuntime,
    resourceLoader: hostResources(command.context),
    noTools: 'all',
    tools: [...HOST_TOOLS],
    customTools: [
      hostBashTool(cwd, (callId, declared) =>
        hostShell(link.runId, callId, link.waiters, link.events, link.outputs, declared),
      ),
      ...hostFileTools(cwd, link),
      devServerTool(link),
    ],
    sessionManager: priorTurns(cwd, command.context.history, route.id),
    settingsManager: SettingsManager.inMemory(SETTINGS),
  });
  return session;
}

/**
 * 同一 Task 此前的 Turn（宿主记录的用户消息与回复）作为本 Run 的 Pi 会话起点：只在内存里，不写 Provider 数据目录。
 * 回复没有用量与响应身份，Pi 只把其文本交给模型。
 */
function priorTurns(cwd: string, history: PriorTurn[], modelId: string): SessionManager {
  const session = SessionManager.inMemory(cwd);
  const timestamp = Date.now();
  for (const { prompt, reply } of history) {
    session.appendMessage({ role: 'user', content: prompt, timestamp });
    if (reply === null) continue;
    session.appendMessage({
      role: 'assistant',
      content: [{ type: 'text', text: reply }],
      api: SUPPORTED_API,
      provider: RELAY_PROVIDER,
      model: modelId,
      usage: NO_USAGE,
      stopReason: 'stop',
      timestamp,
    });
  }
  return session;
}

const NO_USAGE = {
  input: 0,
  output: 0,
  cacheRead: 0,
  cacheWrite: 0,
  totalTokens: 0,
  cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 },
};

/** Pi 结束后的实际结果：依据最后一条 assistant 消息的 stopReason。 */
export function outcomeOf(
  session: Pick<AgentSession, 'messages' | 'getLastAssistantText'>,
  streamed: string,
): RunOutcome {
  const last = session.messages.at(-1);
  if (last?.role !== 'assistant') {
    return { kind: 'failed', stage: 'adapter', detail: 'Pi 未产生 assistant 消息', partialText: streamed };
  }
  if (last.stopReason === 'error') {
    return { kind: 'failed', stage: 'model', detail: last.errorMessage ?? '模型调用失败', partialText: streamed };
  }
  if (last.stopReason === 'aborted') return { kind: 'aborted', partialText: streamed };
  return { kind: 'completed', text: session.getLastAssistantText() ?? streamed };
}

/** 宿主控制 socket 的地址与本 Gateway 实例身份：读取工具输出的短连接也连到这里。 */
type HostAddress = { socketPath: string; instanceId: string };

type PauseBarrier = {
  pauseId: string;
  epoch: number;
  emitted: boolean;
};

type PauseDecision = { kind: 'resumed'; replanNote?: string } | { kind: 'aborted' };

type RunPauseController = {
  pause: (pauseId: string, epoch: number) => boolean;
  resume: (pauseId: string, nextEpoch: number, replanNote?: string) => void;
  abort: () => void;
  isPauseRequested: () => boolean;
  waitAtBoundary: (signal?: AbortSignal) => Promise<PauseDecision>;
  replanNoteForToolCall: () => string | undefined;
  markReplanBlockedTool: () => void;
  clearToolBatchReplanNote: () => void;
  takeReplanNoteForRequest: () => string | undefined;
};

/**
 * 单个 Run 在 Gateway 侧的步边界暂停控制器（票 172）：
 * - `pause` 仅记录待停屏障，绝不调用 `session.abort()` 打断在途模型流；
 * - 到达自然安全边界（下一轮 `prepareRequest` 或下一步 `beforeToolCall`）时只回发一次 `pausedAtBoundary` 并等待；
 * - `resume` 推进 `activeEpoch`、携带可选 `replanNote` 并唤醒停驻点；旧 `epoch` 帧一律忽略；
 * - 同一助手轮次的多工具调用共享 `replanNote` 标记，直到本轮结束或下一轮 `prepareRequest` 才清空：
 *   宿主工具（`HOST_TOOLS`）交由宿主登记 `ToolCall` 后立即以 `NotStarted(replanNote)` 拒绝（零副作用、零审批、零批次升级），
 *   确保核心库与中继 Trace 完整性校验一致；`prepareRequest` 不再重复注入同名用户消息。
 */
class PauseController implements RunPauseController {
  private readonly emit: (event: RunEvent) => void;
  private activeEpoch = 1;
  private aborted = false;
  private pendingPause: PauseBarrier | null = null;
  private pendingReplanNote: string | undefined;
  private replanBlockedToolBatch = false;
  private waiters: Array<(decision: PauseDecision) => void> = [];

  constructor(emit: (event: RunEvent) => void) {
    this.emit = emit;
  }

  private flush(decision: PauseDecision) {
    const current = this.waiters;
    this.waiters = [];
    for (const wake of current) wake(decision);
  }

  pause(pauseId: string, epoch: number): boolean {
    if (this.aborted || epoch < this.activeEpoch) return false;
    if (this.pendingPause && this.pendingPause.pauseId === pauseId && this.pendingPause.epoch === epoch) return false;
    this.pendingPause = { pauseId, epoch, emitted: false };
    return true;
  }

  resume(pauseId: string, nextEpoch: number, replanNote?: string) {
    if (this.aborted || nextEpoch <= this.activeEpoch) return;
    if (this.pendingPause && this.pendingPause.pauseId !== pauseId) return;
    this.activeEpoch = nextEpoch;
    this.pendingPause = null;
    this.pendingReplanNote = replanNote;
    this.replanBlockedToolBatch = false;
    this.flush({ kind: 'resumed', replanNote });
  }

  abort() {
    if (this.aborted) return;
    this.aborted = true;
    this.pendingPause = null;
    this.pendingReplanNote = undefined;
    this.replanBlockedToolBatch = false;
    this.flush({ kind: 'aborted' });
  }

  isPauseRequested(): boolean {
    return this.pendingPause !== null;
  }

  waitAtBoundary(signal?: AbortSignal): Promise<PauseDecision> {
    if (!this.pendingPause) return Promise.resolve({ kind: 'resumed' });
    if (this.aborted || signal?.aborted) return Promise.resolve({ kind: 'aborted' });
    if (!this.pendingPause.emitted) {
      this.pendingPause.emitted = true;
      this.emit({ type: 'pausedAtBoundary', pauseId: this.pendingPause.pauseId, epoch: this.pendingPause.epoch });
    }
    return new Promise((resolve) => {
      const onAbort = () => {
        this.waiters = this.waiters.filter((w) => w !== wake);
        resolve({ kind: 'aborted' });
      };
      const wake = (decision: PauseDecision) => {
        signal?.removeEventListener('abort', onAbort);
        resolve(decision);
      };
      signal?.addEventListener('abort', onAbort, { once: true });
      this.waiters.push(wake);
    });
  }

  replanNoteForToolCall(): string | undefined {
    return this.pendingReplanNote;
  }

  markReplanBlockedTool() {
    this.replanBlockedToolBatch = true;
  }

  clearToolBatchReplanNote() {
    if (this.replanBlockedToolBatch) {
      this.pendingReplanNote = undefined;
      this.replanBlockedToolBatch = false;
    }
  }

  takeReplanNoteForRequest(): string | undefined {
    const note = this.pendingReplanNote;
    const deliveredViaToolBlock = this.replanBlockedToolBatch;
    this.pendingReplanNote = undefined;
    this.replanBlockedToolBatch = false;
    return deliveredViaToolBlock ? undefined : note;
  }
}

function createPauseController(emit: (event: RunEvent) => void): RunPauseController {
  return new PauseController(emit);
}

function escapeXmlAttr(value: string): string {
  return value.replaceAll('"', '&quot;');
}

/** 把追问消息的编译规则、附件快照（保留 workspaceId/workspaceLabel/行范围）与用户输入拼装为单条文本（与 Rust `turn_context::format_followup_prompt` 一致）。 */
export function composeFollowUpPrompt(cmd: Pick<FollowUp, 'input' | 'attachments' | 'rules'>): string {
  const parts: string[] = [];
  for (const rule of cmd.rules) {
    parts.push(
      `<durio-rule path="${escapeXmlAttr(rule.path)}" trigger="${escapeXmlAttr(rule.triggerPath)}">\n${rule.content}\n</durio-rule>`,
    );
  }
  for (const att of cmd.attachments) {
    const attrs: string[] = [];
    if (att.workspaceLabel !== undefined) attrs.push(`workspace="${escapeXmlAttr(att.workspaceLabel)}"`);
    if (att.workspaceId !== undefined) attrs.push(`workspaceId="${escapeXmlAttr(att.workspaceId)}"`);
    attrs.push(`path="${escapeXmlAttr(att.path)}"`);
    if (att.startLine !== undefined && att.endLine !== undefined) {
      attrs.push(`lines="${att.startLine}-${att.endLine}"`);
    } else {
      if (att.startLine !== undefined) attrs.push(`startLine="${att.startLine}"`);
      if (att.endLine !== undefined) attrs.push(`endLine="${att.endLine}"`);
    }
    attrs.push(`sha256="${escapeXmlAttr(att.sha256)}"`);
    parts.push(`<durio-attachment ${attrs.join(' ')}>\n${att.content}\n</durio-attachment>`);
  }
  parts.push(cmd.input);
  return parts.join('\n\n');
}

/**
 * 单个 Run 在 Gateway 侧的串行追问控制器（票 173）：
 * - Gateway 独自维护 FIFO 队列并按 `followupId` 严格去重，每次最多仅向 Pi SDK 投递 1 条 `inFlight`；
 * - 在 `createSession` 异步建会话期间到达的追问先缓冲；会话若不支持 `session.followUp` 立刻发 `followUpUnsupported`；
 * - 暂停／停止优先于追问采纳：暂停时清空 SDK 队列并把未采纳的 `inFlight` 退回 Gateway 队首，在 `finishTurn` 停驻；
 * - 仅在首轮用户消息结束后、真正由 Pi 采纳下一条用户消息（`message_start`）时发 `followUpAdopted`，
 *   并记录该事件序号供 `prepareRequest` 等待宿主 `runEventsAcked` 后再允许下一次 Relay POST；
 * - 结束／中止／异常／已过排空阶段到达的追问一律在 `finished` 之前按序发 `followUpUnconsumed`。
 */
class FollowUpController {
  private readonly events: RunStream;
  private readonly seen = new Set<string>();
  private readonly pending: FollowUp[] = [];
  private inFlight: FollowUp | null = null;
  private session: AgentSession | null = null;
  private initialPromptEnded = false;
  private ended = false;
  private requiredAdoptedAckSeq: number | null = null;

  constructor(events: RunStream) {
    this.events = events;
  }

  enqueue(cmd: FollowUp) {
    if (this.seen.has(cmd.followupId)) return;
    this.seen.add(cmd.followupId);
    if (this.ended) {
      this.events.emit({
        type: 'followUpUnconsumed',
        followupId: cmd.followupId,
        turnId: cmd.turnId,
        reason: 'Run 已进入收尾或已结束，未能采纳该追问',
      });
      return;
    }
    if (this.session && typeof this.session.followUp !== 'function') {
      this.events.emit({
        type: 'followUpUnsupported',
        followupId: cmd.followupId,
        turnId: cmd.turnId,
        reason: '当前 Provider 会话不支持运行中追问',
      });
      return;
    }
    this.pending.push(cmd);
    this.events.emit({ type: 'followUpQueued', followupId: cmd.followupId, turnId: cmd.turnId });
  }

  attachSession(session: AgentSession) {
    this.session = session;
    if (typeof session.followUp !== 'function') {
      this.flushUnsupported('当前 Provider 会话不支持运行中追问');
    }
  }

  markInitialPromptEnded() {
    this.initialPromptEnded = true;
  }

  isInitialPromptEnded(): boolean {
    return this.initialPromptEnded;
  }

  hasPending(): boolean {
    return this.inFlight !== null || this.pending.length > 0;
  }

  /**
   * 收到有效 `pauseRun` 时尝试把尚未被 `agent-loop` 取出的 `inFlight` 撤回 Gateway 队首并清空 SDK 队列。
   * 针对 Pi SDK 1.4.0（`agent-loop.js:197` / `agent-session.js:1944`）：
   * 若 `getFollowUpMessages()` 已把条目从 `agent.followUpQueue` 弹出（`hasQueuedMessages() === false`）或
   * `clearQueue()` 未返回任何 followUp，则绝不撤回 `inFlight`，确保紧随其后的 `message_start` 正常发
   * `followUpAdopted` 且 `prepareRequest` 在暂停边界停驻（零丢 ACK、零重发）。
   */
  holdForPause(): boolean {
    if (this.inFlight === null) return false;
    const agent = this.session?.agent as { hasQueuedMessages?: () => boolean } | undefined;
    if (typeof agent?.hasQueuedMessages === 'function' && !agent.hasQueuedMessages()) {
      return false;
    }
    const cleared = this.session?.clearQueue?.();
    if (cleared !== undefined && (!Array.isArray(cleared.followUp) || cleared.followUp.length === 0)) {
      return false;
    }
    this.pending.unshift(this.inFlight);
    this.inFlight = null;
    return true;
  }

  /**
   * 当 `pauseRun` 在 `finishTurn` 返回后、`getFollowUpMessages()` 之前命中并撤回 `inFlight` 时，
   * `agent-loop` 会提前结束当前 `session.prompt()`；恢复后经此入口取出队首继续驱动同一 `AgentSession`，
   * 避免 Run 误以 `followUpUnconsumed` 结束。
   */
  takeNextForPrompt(): string | undefined {
    if (this.ended || !this.session || !this.initialPromptEnded || this.inFlight !== null) return undefined;
    if (this.pending.length === 0) return undefined;
    if (typeof this.session.followUp !== 'function') {
      this.flushUnsupported('当前 Provider 会话不支持运行中追问');
      return undefined;
    }
    const next = this.pending.shift()!;
    this.inFlight = next;
    return composeFollowUpPrompt(next);
  }

  /** 在 `finishTurn` 边界（无未完工具调用、未暂停、未中止时）串行向 Pi SDK 投递最多一条追问。 */
  async submitNextToSession(): Promise<boolean> {
    if (this.ended || !this.session || !this.initialPromptEnded || this.inFlight !== null) return false;
    if (this.pending.length === 0) return false;
    if (typeof this.session.followUp !== 'function') {
      this.flushUnsupported('当前 Provider 会话不支持运行中追问');
      return false;
    }
    const next = this.pending.shift()!;
    this.inFlight = next;
    try {
      await this.session.followUp(composeFollowUpPrompt(next));
      return this.inFlight === next;
    } catch (error) {
      if (this.inFlight === next) {
        this.inFlight = null;
        const detail = error instanceof Error ? error.message : String(error);
        this.events.emit({
          type: 'followUpUnconsumed',
          followupId: next.followupId,
          turnId: next.turnId,
          reason: `投递追问失败：${detail}`,
        });
      }
      return false;
    }
  }

  /** Pi 真正开始消费这条追问用户消息（`message_start` 且 `role === 'user'`）时触发。 */
  onUserMessageStarted() {
    if (!this.initialPromptEnded || this.inFlight === null) return;
    const adopted = this.inFlight;
    this.inFlight = null;
    const seq = this.events.emit({
      type: 'followUpAdopted',
      followupId: adopted.followupId,
      turnId: adopted.turnId,
    });
    this.requiredAdoptedAckSeq = seq;
  }

  /** 在下一轮 `prepareRequest` 发出 Relay POST 前，等待宿主持久化并确认 `followUpAdopted`。 */
  async waitAdoptedAck(signal?: AbortSignal): Promise<boolean> {
    if (this.requiredAdoptedAckSeq === null) return true;
    const target = this.requiredAdoptedAckSeq;
    const ok = await this.events.waitForAck(target, signal);
    if (ok && this.requiredAdoptedAckSeq === target) {
      this.requiredAdoptedAckSeq = null;
    }
    return ok;
  }

  /** Run 结束／中止／出错前，按 FIFO 把所有未采纳追问清出并上报告知，严格早于 `finished`。 */
  flushUnconsumed(reason: string) {
    if (this.ended) return;
    this.ended = true;
    this.session?.clearQueue?.();
    const leftover: FollowUp[] = [];
    if (this.inFlight !== null) {
      leftover.push(this.inFlight);
      this.inFlight = null;
    }
    while (this.pending.length > 0) leftover.push(this.pending.shift()!);
    for (const item of leftover) {
      this.events.emit({
        type: 'followUpUnconsumed',
        followupId: item.followupId,
        turnId: item.turnId,
        reason,
      });
    }
  }

  private flushUnsupported(reason: string) {
    const leftover: FollowUp[] = [];
    if (this.inFlight !== null) {
      leftover.push(this.inFlight);
      this.inFlight = null;
    }
    while (this.pending.length > 0) leftover.push(this.pending.shift()!);
    for (const item of leftover) {
      this.events.emit({
        type: 'followUpUnsupported',
        followupId: item.followupId,
        turnId: item.turnId,
        reason,
      });
    }
  }
}

function installPrepareRequestHook(
  session: AgentSession,
  pauseCtrl: RunPauseController,
  followUps: FollowUpController,
) {
  const previousPrepareRequest = session.agent.prepareRequest;
  session.agent.prepareRequest = async (request, signal) => {
    const decision = await pauseCtrl.waitAtBoundary(signal);
    if (decision.kind === 'aborted') throw new Error('aborted');
    const acked = await followUps.waitAdoptedAck(signal);
    if (!acked) throw new Error('aborted');
    const note = pauseCtrl.takeReplanNoteForRequest();
    if (note) {
      session.sessionManager.appendMessage({
        role: 'user',
        content: note,
        timestamp: Date.now(),
      });
    }
    if (!previousPrepareRequest) return undefined;
    const updated = await previousPrepareRequest(request, signal);
    return updated ?? undefined;
  };
}

function installBeforeToolCallHook(session: AgentSession, pauseCtrl: RunPauseController) {
  const previousBeforeToolCall = session.agent.beforeToolCall;
  session.agent.beforeToolCall = async (context, signal) => {
    const decision = await pauseCtrl.waitAtBoundary(signal);
    if (decision.kind === 'aborted') {
      return { block: true, reason: 'Operation aborted', terminate: true };
    }
    const replan = decision.replanNote ?? pauseCtrl.replanNoteForToolCall();
    if (replan) {
      pauseCtrl.markReplanBlockedTool();
      if (!isHostTool(context.toolCall.name)) {
        return { block: true, reason: replan };
      }
      // 宿主工具调用不在此本地拦截：经正常宿主工具通道交由宿主登记 ToolCall 并立即以 NotStarted(replanNote) 拒绝，
      // 避免 Pi 合成未落库的 function_call_output 触发中继 BeginError::UnrecordedToolResult（票 172）。
    }
    return previousBeforeToolCall ? previousBeforeToolCall(context, signal) : undefined;
  };
}

async function drainNextFollowUpOrPause(
  pauseCtrl: RunPauseController,
  followUps: FollowUpController,
  signal: AbortSignal | undefined,
): Promise<boolean> {
  // 没有待执行工具调用：agent-loop 紧接着就会轮询 `getFollowUpMessages()`。
  // 若存在待采纳追问且同时有暂停请求，暂停必须胜出；恢复后再串行投递 1 条追问。
  while (followUps.hasPending()) {
    if (pauseCtrl.isPauseRequested()) {
      followUps.holdForPause();
      const decision = await pauseCtrl.waitAtBoundary(signal);
      if (decision.kind === 'aborted') return true;
      continue;
    }
    await followUps.submitNextToSession();
    if (pauseCtrl.isPauseRequested()) {
      followUps.holdForPause();
      continue;
    }
    break;
  }
  return false;
}

function installFinishTurnHook(session: AgentSession, pauseCtrl: RunPauseController, followUps: FollowUpController) {
  const previousFinishTurn = session.agent.finishTurn;
  session.agent.finishTurn = async (turn, signal) => {
    pauseCtrl.clearToolBatchReplanNote();
    const rawPrev = previousFinishTurn ? await previousFinishTurn(turn, signal) : undefined;
    const prevDecision = rawPrev ?? undefined;
    if (prevDecision?.action === 'end') return prevDecision;
    const stopReason = turn.message.stopReason;
    if (stopReason === 'error' || stopReason === 'aborted' || signal?.aborted) {
      return prevDecision;
    }
    if (turn.message.content.some((c) => c.type === 'toolCall')) return prevDecision;
    const ended = await drainNextFollowUpOrPause(pauseCtrl, followUps, signal);
    return ended ? { action: 'end' } : prevDecision;
  };
}

/** 在 Pi AgentSession 的 `prepareRequest`、`beforeToolCall` 与 `finishTurn` 安装步边界暂停与串行追问拦截（票 172、票 173）。 */
function installPauseAndFollowUpHooks(
  session: AgentSession,
  pauseCtrl: RunPauseController,
  followUps: FollowUpController,
) {
  installPrepareRequestHook(session, pauseCtrl, followUps);
  installBeforeToolCallHook(session, pauseCtrl);
  installFinishTurnHook(session, pauseCtrl, followUps);
}

/** 进行中的单个 Run 句柄：在 `createSession` 之前即登记，确保在途 `abortRun`/`pauseRun`/`followUp` 不丢失、重复 `startRun` 不覆盖。 */
type ActiveRun = {
  stream: RunStream;
  abort: () => void;
  pause: (pauseId: string, epoch: number) => void;
  resume: (pauseId: string, nextEpoch: number, replanNote?: string) => void;
  followUp: (command: FollowUp) => void;
};

/** 进行中的 Run 共享的状态：每个 Run 的活动句柄、休眠感知时钟与等待宿主回复的 ToolCall。 */
type PiRunsState = {
  host: HostAddress;
  ackLimits: typeof ACK_LIMITS;
  powerClock: SleepAwareClock;
  lastPowerEpoch: number;
  runs: Map<string, ActiveRun>;
  waiters: ToolWaiters;
  createSessionImpl: typeof createAgentSession;
};

/** 驱动一个 Run 直到 Pi 结束，并报告结果。 */
async function runPi(state: PiRunsState, command: StartRun, send: SendEvent) {
  const { runId } = command;
  let streamed = '';
  let session: AgentSession | undefined;
  let aborted = false;
  const source = { ...state.host, runId, readToken: command.toolOutputToken };
  let pauseCtrl: RunPauseController | undefined;
  let followUps: FollowUpController | undefined;
  let events: RunStream | undefined;
  const abort = () => {
    aborted = true;
    pauseCtrl?.abort();
    events?.close();
    void session?.abort().catch(() => {});
  };
  events = runStream(runId, send, abort, state.ackLimits, state.powerClock.now);
  pauseCtrl = createPauseController((event) => {
    events.emit(event);
  });
  followUps = new FollowUpController(events);
  const active: ActiveRun = {
    stream: events,
    abort,
    pause: (pauseId, epoch) => {
      if (pauseCtrl.pause(pauseId, epoch)) {
        followUps.holdForPause();
      }
    },
    resume: (pauseId, nextEpoch, replanNote) => pauseCtrl.resume(pauseId, nextEpoch, replanNote),
    followUp: (fu) => followUps.enqueue(fu),
  };
  state.runs.set(runId, active);
  const outputs: ToolOutputs = {
    read: (callId, ref) => readToolOutput(source, callId, ref),
    unreadable: (callId, detail) => {
      events.emit({ type: 'toolOutputUnreadable', callId, detail });
      abort();
    },
  };
  try {
    session = await createSession(command, { runId, waiters: state.waiters, events, outputs }, state.createSessionImpl);
    followUps.attachSession(session);
    if (aborted) {
      await session.abort().catch(() => {});
      followUps.flushUnconsumed('Run 已中止，未采纳排队中的追问');
      events.emit({ type: 'finished', outcome: { kind: 'aborted', partialText: streamed } });
      return;
    }
    installPauseAndFollowUpHooks(session, pauseCtrl, followUps);
    session.subscribe((event) => {
      if (event.type === 'message_start' && event.message.role === 'user') {
        followUps.onUserMessageStarted();
        return;
      }
      if (event.type === 'message_end' && event.message.role === 'user' && !followUps.isInitialPromptEnded()) {
        followUps.markInitialPromptEnded();
        return;
      }
      if (event.type !== 'message_update' || event.assistantMessageEvent.type !== 'text_delta') return;
      streamed += event.assistantMessageEvent.delta;
      events.emit({ type: 'output', delta: event.assistantMessageEvent.delta });
    });
    events.emit({ type: 'started' });
    if (aborted) {
      await session.abort().catch(() => {});
      followUps.flushUnconsumed('Run 已中止，未采纳排队中的追问');
      events.emit({ type: 'finished', outcome: { kind: 'aborted', partialText: streamed } });
      return;
    }
    await session.prompt(command.input);
    let abortedAtBoundary = false;
    while (!aborted && followUps.hasPending() && outcomeOf(session, streamed).kind === 'completed') {
      if (pauseCtrl.isPauseRequested()) {
        const decision = await pauseCtrl.waitAtBoundary();
        if (decision.kind === 'aborted' || aborted) {
          abortedAtBoundary = true;
          break;
        }
        continue;
      }
      const nextPrompt = followUps.takeNextForPrompt();
      if (!nextPrompt) break;
      await session.prompt(nextPrompt);
    }
    const outcome = abortedAtBoundary
      ? { kind: 'aborted' as const, partialText: streamed }
      : outcomeOf(session, streamed);
    const unconsumedReason =
      outcome.kind === 'aborted'
        ? 'Run 已中止，未采纳剩余追问'
        : outcome.kind === 'failed'
          ? 'Run 执行失败，未采纳剩余追问'
          : 'Run 已结束，未采纳剩余追问';
    followUps.flushUnconsumed(unconsumedReason);
    events.emit({ type: 'finished', outcome });
  } catch (error) {
    if (aborted) {
      followUps.flushUnconsumed('Run 已中止，未采纳剩余追问');
      events.emit({ type: 'finished', outcome: { kind: 'aborted', partialText: streamed } });
    } else {
      const detail = error instanceof Error ? error.message : String(error);
      followUps.flushUnconsumed(`Run 异常结束，未采纳剩余追问：${detail}`);
      events.emit({ type: 'finished', outcome: { kind: 'failed', stage: 'adapter', detail, partialText: streamed } });
    }
  } finally {
    events.close();
    if (state.runs.get(runId) === active) state.runs.delete(runId);
    clearRunWaiters(state.waiters, runId, 'run ended before host replied');
    session?.dispose();
  }
}

/**
 * 每个 Run 一个 Pi AgentSession；`abortRun` 停止对应的 AgentSession，`toolExecFinished` 交给等待中的 bash 调用，
 * `runEventsAcked` 交给该 Run 的事件流。`ackLimits` 与 `waiters` 供测试控制确认滞后与观察等待者回收。
 */
export function createPiRuns({
  host,
  ackLimits = ACK_LIMITS,
  waiters = new Map(),
  createSessionImpl = createAgentSession,
  monoNow = () => performance.now(),
}: {
  home?: string;
  host: HostAddress;
  ackLimits?: typeof ACK_LIMITS;
  waiters?: ToolWaiters;
  createSessionImpl?: typeof createAgentSession;
  monoNow?: () => number;
}) {
  const state: PiRunsState = {
    host,
    ackLimits,
    powerClock: createSleepAwareClock(monoNow),
    lastPowerEpoch: 0,
    runs: new Map(),
    waiters,
    createSessionImpl,
  };
  const pending = new Set<Promise<void>>();

  const highWaterSnapshot = (): RunEventWater[] =>
    [...state.runs.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([runId, active]) => ({ runId, highWaterSeq: active.stream.highWater() }));

  return {
    handle(command: RunCommand, send: SendEvent) {
      switch (command.type) {
        case 'ping':
          send({
            type: 'pong',
            seq: command.seq,
            connectionEpoch: command.connectionEpoch,
            runEventHighWater: highWaterSnapshot(),
          });
          return;
        case 'powerState':
          if (command.powerEpoch <= state.lastPowerEpoch) return;
          state.lastPowerEpoch = command.powerEpoch;
          if (command.state === 'sleeping') state.powerClock.onSleep();
          else state.powerClock.onWake();
          return;
        case 'abortRun':
          return state.runs.get(command.runId)?.abort();
        case 'pauseRun':
          return state.runs.get(command.runId)?.pause(command.pauseId, command.epoch);
        case 'resumeRun':
          return state.runs.get(command.runId)?.resume(command.pauseId, command.nextEpoch, command.replanNote);
        case 'followUp':
          return state.runs.get(command.runId)?.followUp(command);
        case 'toolExecFinished':
          return state.waiters.get(waiterKey(command.runId, command.callId))?.resolve(command.result);
        case 'runEventsAcked':
          return state.runs.get(command.runId)?.stream.acked(command.seq);
        case 'startRun': {
          if (state.runs.has(command.runId)) return;
          const job = runPi(state, command, send).finally(() => pending.delete(job));
          pending.add(job);
        }
      }
    },
    /** 等待所有进行中的 Run 结束（测试与退出用）。 */
    idle: async () => {
      await Promise.all([...pending]);
    },
  };
}
