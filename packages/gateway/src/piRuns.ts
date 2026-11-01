// Pi SDK adapter（票 07、票 25）：Pi 的 Agent Loop 在 Gateway 进程内运行。
// 模型只经宿主为本 Run 开的中继端点访问：Pi 的 Model.baseUrl 指向中继，凭证是本 Run 的中继 token。
// 不加载用户既有的 Pi 扩展、技能、上下文文件或默认工具；关闭会额外发送模型请求的重试、压缩与缓存预热。
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { InMemoryCredentialStore } from '@earendil-works/pi-ai';
import {
  createAgentSession,
  createExtensionRuntime,
  ModelRuntime,
  SessionManager,
  SettingsManager,
  VERSION,
  type AgentSession,
  type ResourceLoader,
} from '@earendil-works/pi-coding-agent';
import { PI_SDK_PROVIDER, type AgentProvider, type HostFrame, type RunOutcome } from '@durio/protocol';
import type { RunCommand, SendEvent } from './control.ts';

export const PI_SDK_PACKAGE = '@earendil-works/pi-coding-agent';
/** Pi 内部的 provider 名；只指向宿主中继，没有其他可回落的服务。 */
const RELAY_PROVIDER = 'durio-relay';
const SUPPORTED_API = 'openai-responses';

type StartRun = Extract<HostFrame, { type: 'startRun' }>;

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

const SYSTEM_PROMPT = 'You are the durio coding agent. This run has no tools; answer in plain text.';

/** 不加载任何用户或项目资源：没有扩展、技能、提示模板、AGENTS.md。 */
function noResources(): ResourceLoader {
  return {
    getExtensions: () => ({ extensions: [], errors: [], runtime: createExtensionRuntime() }),
    getSkills: () => ({ skills: [], diagnostics: [] }),
    getPrompts: () => ({ prompts: [], diagnostics: [] }),
    getThemes: () => ({ themes: [], diagnostics: [] }),
    getAgentsFiles: () => ({ agentsFiles: [] }),
    getSystemPrompt: () => SYSTEM_PROMPT,
    getSystemPromptSource: () => undefined,
    getAppendSystemPrompt: () => [],
    getAppendSystemPromptSources: () => [],
    extendResources: () => {},
    reload: async () => {},
  };
}

async function createSession(command: StartRun, home: string): Promise<AgentSession> {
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
    resourceLoader: noResources(),
    noTools: 'all',
    tools: [],
    sessionManager: SessionManager.inMemory(cwd),
    settingsManager: SettingsManager.inMemory(SETTINGS),
  });
  return session;
}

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

/** 每个 Run 一个 Pi AgentSession；`abortRun` 停止对应的 AgentSession。 */
export function createPiRuns(options: { home: string }) {
  const sessions = new Map<string, AgentSession>();
  const pending = new Set<Promise<void>>();

  async function run(command: StartRun, send: SendEvent) {
    const { runId } = command;
    let streamed = '';
    let session: AgentSession | undefined;
    try {
      session = await createSession(command, options.home);
      sessions.set(runId, session);
      session.subscribe((event) => {
        if (event.type !== 'message_update' || event.assistantMessageEvent.type !== 'text_delta') return;
        streamed += event.assistantMessageEvent.delta;
        send({ type: 'runOutput', runId, delta: event.assistantMessageEvent.delta });
      });
      send({ type: 'runStarted', runId });
      await session.prompt(command.input);
      send({ type: 'runFinished', runId, outcome: outcomeOf(session, streamed) });
    } catch (error) {
      const detail = error instanceof Error ? error.message : String(error);
      send({
        type: 'runFinished',
        runId,
        outcome: { kind: 'failed', stage: 'adapter', detail, partialText: streamed },
      });
    } finally {
      sessions.delete(runId);
      session?.dispose();
    }
  }

  return {
    handle(command: RunCommand, send: SendEvent) {
      if (command.type === 'abortRun') {
        void sessions.get(command.runId)?.abort();
        return;
      }
      const job = run(command, send).finally(() => pending.delete(job));
      pending.add(job);
    },
    /** 等待所有进行中的 Run 结束（测试与退出用）。 */
    idle: async () => {
      await Promise.all([...pending]);
    },
  };
}
