// Pi SDK adapter（票 07、票 25）：Pi 的 Agent Loop 在 Gateway 进程内运行。
// 模型只经宿主为本 Run 开的中继端点访问：Pi 的 Model.baseUrl 指向中继，凭证是本 Run 的中继 token。
// 不加载用户既有的 Pi 扩展、技能、上下文文件或默认工具；关闭会额外发送模型请求的重试、压缩与缓存预热。
// 说明文件、项目事实与同一 Task 此前的 Turn 只来自宿主在 StartRun 中交来的上下文（票 60）。
// 唯一的工具是 `bash`，经 BashOperations 委派给宿主执行（票 45，Host Tool Execution）：Gateway 不自行运行命令，
// 也不把 Pi 给的工作目录与 Gateway 环境交出去；宿主在本 Run 的 Workspace 内以自己构造的环境执行。
// 宿主只交回完整输出的 Blob 引用；Gateway 经读取短连接取回并核对后才交给 Pi，取不回时报告宿主并中止本 Run。
// 票 57：bash 多两个参数——命令需要的 Workspace 之外资源（`access`）与用途（`purpose`）。它们只是请求，原样交给宿主；
// 是否执行由宿主按有效授权与用户的批准决定，Gateway 不做判断。
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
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
  type RunOutcome,
  type ToolExecResult,
  type ToolOutputRef,
} from '@durio/protocol';
import type { RunCommand, SendEvent } from './control.ts';
import { ACK_LIMITS, runStream, type RunStream } from './runEvents.ts';
import { readToolOutput } from './toolOutput.ts';

export const PI_SDK_PACKAGE = '@earendil-works/pi-coding-agent';
/** Pi 内部的 provider 名；只指向宿主中继，没有其他可回落的服务。 */
const RELAY_PROVIDER = 'durio-relay';
const SUPPORTED_API = 'openai-responses';

type StartRun = Extract<HostFrame, { type: 'startRun' }>;
/** 等待宿主回复的 ToolCall，按 `runId` 与 Pi 的 toolCallId。 */
type ToolWaiters = Map<string, (result: ToolExecResult) => void>;
const waiterKey = (runId: string, callId: string) => `${runId}\n${callId}`;
/** 取回宿主保存的完整输出；取不回时的处理（报告宿主并中止本 Run）。 */
export type ToolOutputs = {
  read: (callId: string, ref: ToolOutputRef) => Promise<Buffer>;
  unreadable: (callId: string, detail: string) => void;
};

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

const SYSTEM_PROMPT =
  "You are the durio coding agent. You have one tool, `bash`: it runs a shell command in this run's workspace " +
  'through the durio host and returns its combined output and exit code. Use it when the user asks you to run ' +
  'a command; otherwise answer in plain text. A non-zero exit code means the command failed. Commands can only ' +
  'reach the workspace and the registered toolchain; to use any other path, list it in `access` and say why in ' +
  '`purpose`. The user decides; if access is refused the tool fails with the reason.';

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
 * Responses 协议里的工具调用标识。Pi 1.4.0 的 toolCallId 是 `${call_id}|${item.id}`，把结果发回模型时
 * 取第一段（pi-ai `api/openai-responses-shared.js`）；宿主用它把后续模型请求关联到 ToolCall。
 */
export function modelCallId(toolCallId: string): string {
  return toolCallId.split('|')[0]!;
}

const ACK_LAG = '宿主没有及时确认已记录的事件，不再交出新命令';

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
  return {
    exec: (command, _cwd, { onData, signal, timeout }) =>
      new Promise((resolve, reject) => {
        if (signal?.aborted) return reject(new Error('aborted'));
        // 宿主迟迟没有确认已记录的事件：不再交出依赖它们的新命令（本 Run 同时被告知停止）。
        if (events.lagging()) return reject(new Error(ACK_LAG));
        const key = waiterKey(runId, toolCallId);
        let stopped: string | undefined;
        const unwatch = watchStop(signal, timeout, (reason) => {
          stopped ??= reason;
          events.emit({ type: 'toolExecCancelled', callId: toolCallId });
        });
        waiters.set(key, (result) => {
          waiters.delete(key);
          unwatch();
          delivered(result, toolCallId, outputs, onData, () => stopped).then(resolve, reject);
        });
        events.emit({
          type: 'toolExecRequested',
          callId: toolCallId,
          modelCallId: modelCallId(toolCallId),
          command,
          ...declared,
        });
      }),
  };
}

/** 中止或到达 Pi 给的超时（秒）时调用 `stop`；返回取消监听的函数。 */
function watchStop(signal: AbortSignal | undefined, timeout: number | undefined, stop: (reason: string) => void) {
  const onAbort = () => stop('aborted');
  const timer = timeout === undefined ? undefined : setTimeout(() => stop(`timeout:${timeout}`), timeout * 1000);
  signal?.addEventListener('abort', onAbort, { once: true });
  return () => {
    clearTimeout(timer);
    signal?.removeEventListener('abort', onAbort);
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
  stopped: () => string | undefined,
) {
  if (result.kind === 'failed') throw new Error(result.detail);
  onData(await fetched(callId, result.output, outputs));
  const reason = stopped();
  if (reason) throw new Error(reason);
  return { exitCode: result.exitCode };
}

/** 取回完整输出；取不回时报告宿主并中止本 Run，不把任何内容交给 Pi。 */
async function fetched(callId: string, ref: ToolOutputRef, outputs: ToolOutputs) {
  try {
    return await outputs.read(callId, ref);
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    outputs.unreadable(callId, detail);
    throw new Error(`工具输出没能完整取回：${detail}`);
  }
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

async function createSession(
  command: StartRun,
  home: string,
  operationsFor: (toolCallId: string, declared: Declared) => BashOperations,
): Promise<AgentSession> {
  const { model: route, workspaceRoot: cwd } = command;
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
    models: [
      {
        type: 'chat',
        id: route.id,
        name: route.id,
        reasoning: false,
        input: ['text'],
        cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 },
        contextWindow: 128000,
        maxTokens: 16384,
      },
    ],
  });
  const model = modelRuntime.getModel(RELAY_PROVIDER, route.id);
  if (!model) throw new Error(`中继模型未注册：${route.id}`);
  const { session } = await createAgentSession({
    cwd,
    agentDir: join(home, 'pi-agent'),
    model,
    thinkingLevel: 'off',
    modelRuntime,
    resourceLoader: hostResources(command.context),
    noTools: 'all',
    tools: ['bash'],
    customTools: [hostBashTool(cwd, operationsFor)],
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

/** 进行中的 Run 共享的状态：每个 Run 的 Pi 会话、事件流与等待宿主回复的 ToolCall。 */
type PiRunsState = {
  home: string;
  host: HostAddress;
  ackLimits: typeof ACK_LIMITS;
  sessions: Map<string, AgentSession>;
  streams: Map<string, RunStream>;
  waiters: ToolWaiters;
};

/** 驱动一个 Run 直到 Pi 结束，并报告结果。 */
async function runPi(state: PiRunsState, command: StartRun, send: SendEvent) {
  const { runId } = command;
  let streamed = '';
  let session: AgentSession | undefined;
  const source = { ...state.host, runId, readToken: command.toolOutputToken };
  const stop = () => void state.sessions.get(runId)?.abort();
  const events = runStream(runId, send, stop, state.ackLimits);
  state.streams.set(runId, events);
  const outputs: ToolOutputs = {
    read: (callId, ref) => readToolOutput(source, callId, ref),
    unreadable: (callId, detail) => {
      events.emit({ type: 'toolOutputUnreadable', callId, detail });
      stop();
    },
  };
  try {
    session = await createSession(command, state.home, (callId, declared) =>
      hostShell(runId, callId, state.waiters, events, outputs, declared),
    );
    state.sessions.set(runId, session);
    session.subscribe((event) => {
      if (event.type !== 'message_update' || event.assistantMessageEvent.type !== 'text_delta') return;
      streamed += event.assistantMessageEvent.delta;
      events.emit({ type: 'output', delta: event.assistantMessageEvent.delta });
    });
    events.emit({ type: 'started' });
    await session.prompt(command.input);
    events.emit({ type: 'finished', outcome: outcomeOf(session, streamed) });
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    events.emit({ type: 'finished', outcome: { kind: 'failed', stage: 'adapter', detail, partialText: streamed } });
  } finally {
    state.sessions.delete(runId);
    state.streams.delete(runId);
    session?.dispose();
  }
}

/**
 * 每个 Run 一个 Pi AgentSession；`abortRun` 停止对应的 AgentSession，`toolExecFinished` 交给等待中的 bash 调用，
 * `runEventsAcked` 交给该 Run 的事件流。`ackLimits` 只供测试缩短确认滞后的上限。
 */
export function createPiRuns({
  home,
  host,
  ackLimits = ACK_LIMITS,
}: {
  home: string;
  host: HostAddress;
  ackLimits?: typeof ACK_LIMITS;
}) {
  const state: PiRunsState = {
    home,
    host,
    ackLimits,
    sessions: new Map(),
    streams: new Map(),
    waiters: new Map(),
  };
  const pending = new Set<Promise<void>>();

  return {
    handle(command: RunCommand, send: SendEvent) {
      switch (command.type) {
        case 'abortRun':
          return void state.sessions.get(command.runId)?.abort();
        case 'toolExecFinished':
          return state.waiters.get(waiterKey(command.runId, command.callId))?.(command.result);
        case 'runEventsAcked':
          return state.streams.get(command.runId)?.acked(command.seq);
        case 'startRun': {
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
