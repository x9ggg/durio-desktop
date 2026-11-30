// Pi 运行的测试夹具：真实 Pi SDK 对假上游运行一个 Run，宿主替身按给定方式回复工具请求（不执行任何命令）。
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach } from 'node:test';
import type { GatewayFrame, HostFrame, RunEvent, ToolExecResult, ToolOutputRef } from '@durio/protocol';
import { startFakeModel } from '../../../scripts/fake-upstream/fake-model.mjs';
import { createPiRuns } from '../src/piRuns.ts';
import { OUTPUT_TOKEN, startOutputHost } from './fakeOutputHost.ts';

export const KEY = 'relay-token-standing-in-for-the-host';
/** 宿主交给 Provider 的模型限制（票 70）。 */
export const LIMITS = { contextWindow: 128000, maxOutputTokens: 16384, reasoning: false };
export const dirs: string[] = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

/** 交给宿主执行的工具请求：shell 命令、文件工具的一步（票 61）或开发服务器请求（票 65）。 */
export type ToolRequest = Extract<RunEvent, { type: 'toolExecRequested' | 'fileOpRequested' | 'serviceRequested' }>;

/**
 * 宿主的替身：收到工具请求时以给定结果回复（不执行任何命令）；`put` 保存一段输出并返回其引用，`root` 是本 Run 的
 * Workspace 根。
 */
export type HostReply = (request: ToolRequest, put: (text: string) => ToolOutputRef, root: string) => ToolExecResult;

/** 帧里的 Run 事件，按到达顺序。 */
export const eventsOf = (frames: GatewayFrame[]) => frames.flatMap((f) => (f.type === 'runEvent' ? [f.event] : []));

/** 宿主替身是否确认已记录的事件（真实宿主落库后确认）；`ackLimits` 缩短确认滞后的上限。 */
type HostAcks = { acks: boolean; ackLimits?: { events: number; ms: number } };

/** 宿主为本 Run 准备的上下文（票 60）；默认没有说明文件、项目事实与历史。 */
export const NO_CONTEXT: RunStart['context'] = { instructions: [], projectFacts: null, history: [] };

export async function runOnce(
  input: string,
  hostReply?: HostReply,
  { acks, ackLimits }: HostAcks = { acks: true },
  context: RunStart['context'] = NO_CONTEXT,
) {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-pi-state-'));
  dirs.push(home, providerStateDir);
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' }, ackLimits });
  const start: HostFrame = {
    type: 'startRun',
    runId: 'run-1',
    provider: 'pi-sdk',
    workspaceRoot: home,
    providerStateDir,
    input,
    context,
    model: {
      id: 'fake-model',
      api: 'openai-responses',
      baseUrl: `http://127.0.0.1:${fake.port}/v1`,
      relayToken: KEY,
      limits: LIMITS,
    },
    toolOutputToken: OUTPUT_TOKEN,
  };
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type !== 'runEvent') return;
    if (acks) runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
    const event = frame.event;
    const asked = ['toolExecRequested', 'fileOpRequested', 'serviceRequested'].includes(event.type);
    if (asked && hostReply) {
      const request = event as ToolRequest;
      const result = hostReply(request, host.put, home);
      setImmediate(() =>
        runs.handle({ type: 'toolExecFinished', runId: frame.runId, callId: request.callId, result }, send),
      );
    }
  };
  runs.handle(start as RunStart, send);
  await runs.idle();
  await fake.close();
  await host.close();
  return { frames, events: eventsOf(frames), requests: fake.state.requests, home, reads: host.requests };
}

export type RunStart = Extract<HostFrame, { type: 'startRun' }>;
