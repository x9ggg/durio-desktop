// Pi SDK adapter 直接对假上游运行真实 Pi SDK：这里核对 adapter 的帧与 Pi 的请求形状。
// 经宿主中继的完整链路在宿主的端到端测试中验证。
import { strict as assert } from 'node:assert';
import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, test } from 'node:test';
import type { GatewayFrame, HostFrame, ToolExecResult, ToolOutputRef } from '@durio/protocol';
import { startFakeModel } from '../../../scripts/fake-upstream/fake-model.mjs';
import { PI_SDK_PACKAGE, createPiRuns, hostShell, outcomeOf, piSdkProvider, type ToolOutputs } from '../src/piRuns.ts';
import { OUTPUT_TOKEN, refOf, startOutputHost } from './fakeOutputHost.ts';

const KEY = 'relay-token-standing-in-for-the-host';
const dirs: string[] = [];
afterEach(() => dirs.splice(0).forEach((d) => rmSync(d, { recursive: true, force: true })));

/** 宿主的替身：收到工具请求时以给定结果回复（不执行任何命令）；`put` 保存一段输出并返回其引用。 */
type HostReply = (
  frame: Extract<GatewayFrame, { type: 'toolExecRequested' }>,
  put: (text: string) => ToolOutputRef,
) => ToolExecResult;

async function runOnce(input: string, hostReply?: HostReply) {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const start: HostFrame = {
    type: 'startRun',
    runId: 'run-1',
    provider: 'pi-sdk',
    workspaceRoot: home,
    input,
    model: { id: 'fake-model', api: 'openai-responses', baseUrl: `http://127.0.0.1:${fake.port}/v1`, relayToken: KEY },
    toolOutputToken: OUTPUT_TOKEN,
  };
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'toolExecRequested' && hostReply) {
      const result = hostReply(frame, host.put);
      setImmediate(() =>
        runs.handle({ type: 'toolExecFinished', runId: frame.runId, callId: frame.callId, result }, send),
      );
    }
  };
  runs.handle(start as RunStart, send);
  await runs.idle();
  await fake.close();
  await host.close();
  return { frames, requests: fake.state.requests, home, reads: host.requests };
}

type RunStart = Extract<HostFrame, { type: 'startRun' }>;

test('declares the Pi SDK version it actually loaded', () => {
  const provider = piSdkProvider();
  assert.equal(provider.id, 'pi-sdk');
  assert.equal(provider.sdkPackage, PI_SDK_PACKAGE);
  assert.equal(provider.sdkVersion, '1.4.0');
  assert.match(provider.adapterVersion, /^\d+\.\d+\.\d+$/);
});

test('a text run streams Pi output and finishes with the reply', async () => {
  const { frames, requests, home } = await runOnce('hello pi');

  assert.deepEqual(frames[0], { type: 'runStarted', runId: 'run-1' });
  const output = frames.filter((f) => f.type === 'runOutput').map((f) => (f.type === 'runOutput' ? f.delta : ''));
  assert.equal(output.join(''), 'SYNTHETIC_MODEL_REPLY');
  assert.deepEqual(frames.at(-1), {
    type: 'runFinished',
    runId: 'run-1',
    outcome: { kind: 'completed', text: 'SYNTHETIC_MODEL_REPLY' },
  });

  assert.equal(requests.length, 1, 'no retry, warm-up or side request');
  const [request] = requests;
  assert.equal(request!.url, '/v1/responses');
  assert.equal(request!.headers.authorization, `Bearer ${KEY}`);
  const body = JSON.parse(request!.body);
  assert.equal(body.model, 'fake-model');
  assert.equal(body.stream, true);
  assert.deepEqual(
    body.tools.map((t: { name: string }) => t.name),
    ['bash'],
    'only the host-delegated shell tool is declared; no default file tools',
  );
  assert.match(request!.body, /hello pi/);
  assert.deepEqual(readdirSync(home), [], 'nothing written under the provider home');
});

test('model failures are reported as failed at the model stage with what Pi saw', async () => {
  const httpError = await runOnce('durio-fake:http-error');
  const cut = await runOnce('durio-fake:stream-cut');

  for (const { frames, requests } of [httpError, cut]) {
    const last = frames.at(-1)!;
    assert.equal(last.type, 'runFinished');
    assert.equal(last.type === 'runFinished' && last.outcome.kind, 'failed');
    if (last.type === 'runFinished' && last.outcome.kind === 'failed') {
      assert.equal(last.outcome.stage, 'model');
      assert.ok(last.outcome.detail.length > 0);
    }
    assert.equal(requests.length, 1, 'Pi does not retry on its own');
  }
  const cutLast = cut.frames.at(-1)!;
  assert.ok(cutLast.type === 'runFinished' && cutLast.outcome.kind === 'failed');
  assert.equal(cutLast.outcome.partialText, 'SYNTHETIC_MODEL_REPLY', 'output received before the cut is kept');
});

test('the outcome follows the last assistant message, keeping streamed text when Pi stops short', () => {
  const session = (messages: unknown[], last?: string) =>
    ({ messages, getLastAssistantText: () => last }) as unknown as Parameters<typeof outcomeOf>[0];

  assert.deepEqual(outcomeOf(session([{ role: 'user' }]), 'x'), {
    kind: 'failed',
    stage: 'adapter',
    detail: 'Pi 未产生 assistant 消息',
    partialText: 'x',
  });
  assert.deepEqual(outcomeOf(session([{ role: 'assistant', stopReason: 'error' }]), ''), {
    kind: 'failed',
    stage: 'model',
    detail: '模型调用失败',
    partialText: '',
  });
  assert.deepEqual(outcomeOf(session([{ role: 'assistant', stopReason: 'aborted' }]), 'half'), {
    kind: 'aborted',
    partialText: 'half',
  });
  assert.deepEqual(outcomeOf(session([{ role: 'assistant', stopReason: 'stop' }], 'final'), 'streamed'), {
    kind: 'completed',
    text: 'final',
  });
  assert.deepEqual(outcomeOf(session([{ role: 'assistant', stopReason: 'length' }]), 'streamed'), {
    kind: 'completed',
    text: 'streamed',
  });
});

test('a bash call is handed to the host by its tool call id and Pi continues from the host result', async () => {
  const { frames, requests, home, reads } = await runOnce('durio-fake:shell-ok', (_frame, put) => ({
    kind: 'exited',
    exitCode: 0,
    output: put('DURIO_WORKSPACE_MARKER (from the host stand-in)\n'),
  }));

  const asked = frames.filter((f) => f.type === 'toolExecRequested');
  assert.deepEqual(asked, [
    {
      type: 'toolExecRequested',
      runId: 'run-1',
      callId: 'call_synthetic_shell-ok|fc_synthetic_1',
      modelCallId: 'call_synthetic_shell-ok',
      command: 'echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env',
    },
  ]);
  assert.deepEqual(readdirSync(home), [], 'the Gateway ran nothing itself');
  assert.deepEqual(
    reads.map((r) => [r.runId, r.callId, r.readToken]),
    [['run-1', 'call_synthetic_shell-ok|fc_synthetic_1', OUTPUT_TOKEN]],
    'the full output was read back from the host by its reference',
  );
  assert.equal(requests.length, 2);
  assert.equal(requests[1]!.toolResult?.callId, 'call_synthetic_shell-ok');
  assert.match(requests[1]!.toolResult!.output, /from the host stand-in/);
  assert.deepEqual(frames.at(-1), {
    type: 'runFinished',
    runId: 'run-1',
    outcome: { kind: 'completed', text: 'SYNTHETIC_TOOL_REPLY' },
  });
});

test('a non-zero exit and a host failure both reach Pi as failed tool results', async () => {
  const exited = await runOnce('durio-fake:shell-fail', (_frame, put) => ({
    kind: 'exited',
    exitCode: 3,
    output: put('SYNTHETIC_STDERR\n'),
  }));
  const refused = await runOnce('durio-fake:shell-ok', () => ({
    kind: 'failed',
    detail: 'SYNTHETIC_HOST_REFUSAL: supervisor unavailable',
  }));

  assert.match(exited.requests[1]!.toolResult!.output, /SYNTHETIC_STDERR\n+Command exited with code 3/);
  assert.deepEqual(exited.frames.at(-1), {
    type: 'runFinished',
    runId: 'run-1',
    outcome: { kind: 'completed', text: 'SYNTHETIC_TOOL_FAILURE_SEEN' },
  });
  assert.match(refused.requests[1]!.toolResult!.output, /SYNTHETIC_HOST_REFUSAL/);
  assert.doesNotMatch(refused.requests[1]!.toolResult!.output, /DURIO_WORKSPACE_MARKER/);
});

/** hostShell 的替身宿主：记下发出的帧，按需回复；`put` 保存输出供取回，`failReads` 让取回失败。 */
function shellHarness() {
  const sent: GatewayFrame[] = [];
  const waiters = new Map<string, (result: ToolExecResult) => void>();
  const saved = new Map<string, Buffer>();
  const unreadable: [string, string][] = [];
  let readFailure: string | undefined;
  const outputs: ToolOutputs = {
    read: async (_callId, ref) => {
      if (readFailure) throw new Error(readFailure);
      return saved.get(ref.blobId)!;
    },
    unreadable: (callId, detail) => unreadable.push([callId, detail]),
  };
  const ops = hostShell('run-1', 'call_9|fc_9', waiters, (frame) => sent.push(frame), outputs);
  const reply = (result: ToolExecResult) => waiters.get('run-1\ncall_9|fc_9')!(result);
  const output: string[] = [];
  const onData = (data: Buffer) => output.push(data.toString());
  const put = (text: string) => {
    const bytes = Buffer.from(text);
    const ref = refOf(bytes);
    saved.set(ref.blobId, bytes);
    return ref;
  };
  const failReads = (detail: string) => (readFailure = detail);
  return { sent, waiters, ops, reply, output, onData, put, unreadable, failReads };
}

test('a bash call that is already aborted is never sent to the host', async () => {
  const h = shellHarness();
  const controller = new AbortController();
  controller.abort();

  await assert.rejects(
    h.ops.exec('true', '/gateway/cwd', { onData: h.onData, signal: controller.signal }),
    /^Error: aborted$/,
  );
  assert.deepEqual(h.sent, []);
});

test('aborting or timing out asks the host to stop the command and reports it the way Pi expects, whatever its exit', async () => {
  const aborted = shellHarness();
  const controller = new AbortController();
  const running = aborted.ops.exec('sleep 30', '/gateway/cwd', { onData: aborted.onData, signal: controller.signal });
  controller.abort();
  assert.deepEqual(aborted.sent.at(-1), { type: 'toolExecCancelled', runId: 'run-1', callId: 'call_9|fc_9' });
  // 宿主如实交回命令的结局（这里被信号 9 终止）；Pi 已请求停止，仍按它的约定报告中止。
  aborted.reply({ kind: 'exited', exitCode: 137, output: aborted.put('partial\n') });
  await assert.rejects(running, /^Error: aborted$/);
  assert.deepEqual(aborted.output, ['partial\n'], 'what the command printed before it stopped reaches Pi');
  assert.equal(aborted.waiters.size, 0);

  const timed = shellHarness();
  const slow = timed.ops.exec('sleep 30', '/gateway/cwd', { onData: timed.onData, timeout: 0.01 });
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(timed.sent.at(-1)?.type, 'toolExecCancelled');
  timed.reply({ kind: 'exited', exitCode: 0, output: timed.put('') });
  await assert.rejects(slow, /^Error: timeout:0.01$/);
});

test('the host decides where and how the command runs: neither Pi cwd nor env is sent', async () => {
  const h = shellHarness();
  const done = h.ops.exec('echo hi', '/gateway/cwd', { onData: h.onData, env: { SECRET: 'gateway-env' }, timeout: 60 });
  h.reply({ kind: 'exited', exitCode: 7, output: h.put('hi\n') });

  assert.deepEqual(await done, { exitCode: 7 });
  assert.deepEqual(h.sent, [
    { type: 'toolExecRequested', runId: 'run-1', callId: 'call_9|fc_9', modelCallId: 'call_9', command: 'echo hi' },
  ]);
  assert.deepEqual(h.output, ['hi\n']);

  const refused = shellHarness();
  const failing = refused.ops.exec('echo hi', '/gateway/cwd', { onData: refused.onData });
  refused.reply({ kind: 'failed', detail: 'supervisor unavailable' });
  await assert.rejects(failing, /^Error: supervisor unavailable$/);
  assert.deepEqual(refused.output, [], 'a failure carries no made-up output');
});

test('an output that cannot be read back in full never reaches Pi and is reported to the host', async () => {
  const h = shellHarness();
  h.failReads('内容哈希与 Blob 标识不符');
  const done = h.ops.exec('echo hi', '/gateway/cwd', { onData: h.onData });
  h.reply({ kind: 'exited', exitCode: 0, output: h.put('hi\n') });

  await assert.rejects(done, /^Error: 工具输出没能完整取回：内容哈希与 Blob 标识不符$/);
  assert.deepEqual(h.output, [], 'no content, not even part of it');
  assert.deepEqual(h.unreadable, [['call_9|fc_9', '内容哈希与 Blob 标识不符']]);
});

test('when the host refuses the output read the run stops without another model request', async () => {
  const { frames, requests } = await runOnce('durio-fake:shell-ok', () => ({
    kind: 'exited',
    exitCode: 0,
    output: refOf(Buffer.from('never saved by the host')),
  }));

  const unreadable = frames.filter((f) => f.type === 'toolOutputUnreadable');
  assert.equal(unreadable.length, 1, JSON.stringify(frames));
  assert.match(JSON.stringify(unreadable[0]), /宿主拒绝读取/);
  const last = frames.at(-1)!;
  assert.ok(last.type === 'runFinished' && last.outcome.kind !== 'completed', JSON.stringify(last));
  assert.equal(requests.length, 1, 'nothing follows an undelivered result');
});

test('aborting a run mid-command asks the host to stop it and the run does not complete', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const host = await startOutputHost();
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'toolExecRequested') {
      runs.handle({ type: 'abortRun', runId: 'unknown-run', reason: 'not this one' }, send);
      runs.handle({ type: 'abortRun', runId: 'run-1', reason: 'trace gap' }, send);
    }
    if (frame.type === 'toolExecCancelled') {
      const result: ToolExecResult = { kind: 'exited', exitCode: 137, output: host.put('partial\n') };
      setImmediate(() => runs.handle({ type: 'toolExecFinished', runId: 'run-1', callId: frame.callId, result }, send));
    }
  };
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-1',
      provider: 'pi-sdk',
      workspaceRoot: home,
      input: 'durio-fake:shell-slow',
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );
  await runs.idle();
  await fake.close();
  await host.close();

  assert.deepEqual(
    frames.filter((f) => f.type === 'toolExecCancelled'),
    [{ type: 'toolExecCancelled', runId: 'run-1', callId: 'call_synthetic_shell-slow|fc_synthetic_1' }],
  );
  const last = frames.at(-1)!;
  assert.ok(last.type === 'runFinished' && last.outcome.kind !== 'completed', JSON.stringify(last));
  assert.equal(fake.state.requests.length, 1, 'nothing follows the stopped command');
});
