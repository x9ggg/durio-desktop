// Pi SDK adapter 直接对假上游运行真实 Pi SDK：这里核对 adapter 的帧与 Pi 的请求形状。
// 经宿主中继的完整链路在宿主的端到端测试中验证。
import { strict as assert } from 'node:assert';
import { mkdtempSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { createAgentSession } from '@earendil-works/pi-coding-agent';
import type { GatewayFrame, ToolExecResult } from '@durio/protocol';
import { startFakeModel } from '../../../scripts/fake-upstream/fake-model.mjs';
import { askHost, waiterKey, type ToolWaiters } from '../src/hostCall.ts';
import {
  PI_SDK_PACKAGE,
  composeFollowUpPrompt,
  createPiRuns,
  hostShell,
  outcomeOf,
  piSdkProvider,
  relayModel,
  type ToolOutputs,
} from '../src/piRuns.ts';
import { runStream } from '../src/runEvents.ts';
import { OUTPUT_TOKEN, refOf, startOutputHost } from './fakeOutputHost.ts';
import { KEY, LIMITS, NO_CONTEXT, dirs, eventsOf, runOnce, type RunStart } from './piHarness.ts';

test('declares the Pi SDK version it actually loaded', () => {
  const provider = piSdkProvider();
  assert.equal(provider.id, 'pi-sdk');
  assert.equal(provider.sdkPackage, PI_SDK_PACKAGE);
  assert.equal(provider.sdkVersion, '1.4.0');
  assert.match(provider.adapterVersion, /^\d+\.\d+\.\d+$/);
});

// 票 70：Pi 描述模型用的上下文、输出上限与推理开关只来自宿主（宿主把它们连同来源记入 Binding），Gateway 不另行假定。
test('Pi describes the relayed model with the limits the host chose', () => {
  const model = relayModel({
    id: 'fake-model',
    api: 'openai-responses',
    baseUrl: 'http://127.0.0.1:1/v1',
    relayToken: KEY,
    limits: { contextWindow: 1000, maxOutputTokens: 77, reasoning: true },
  });
  assert.deepEqual(
    { id: model.id, contextWindow: model.contextWindow, maxTokens: model.maxTokens, reasoning: model.reasoning },
    { id: 'fake-model', contextWindow: 1000, maxTokens: 77, reasoning: true },
  );
});

test('a text run streams Pi output and finishes with the reply', async () => {
  const { events, requests, home } = await runOnce('hello pi');

  assert.deepEqual(events[0], { type: 'started' });
  const output = events.map((e) => (e.type === 'output' ? e.delta : ''));
  assert.equal(output.join(''), 'SYNTHETIC_MODEL_REPLY');
  assert.deepEqual(events.at(-1), {
    type: 'finished',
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
    ['bash', 'read', 'write', 'edit', 'ls', 'grep', 'find', 'dev_server'],
    'only the host-delegated tools are declared (票 61、票 65), nothing else of Pi’s defaults',
  );
  assert.match(request!.body, /hello pi/);
  assert.deepEqual(readdirSync(home), [], 'nothing written under the provider home');
});

test('the host-prepared context reaches Pi: instruction files, project facts and the earlier turns of the task', async () => {
  const context: RunStart['context'] = {
    instructions: [{ path: 'AGENTS.md', content: 'SYNTHETIC_AGENTS_RULE: answer briefly' }],
    projectFacts: 'SYNTHETIC_FACTS: package manager pnpm (pnpm-lock.yaml)',
    history: [
      { prompt: 'SYNTHETIC_TURN_1_PROMPT', reply: 'SYNTHETIC_TURN_1_REPLY' },
      { prompt: 'SYNTHETIC_TURN_2_PROMPT', reply: null },
    ],
  };
  const { events, requests, home } = await runOnce('SYNTHETIC_TURN_3_PROMPT', undefined, { acks: true }, context);

  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_MODEL_REPLY' },
  });
  assert.equal(requests.length, 1, 'one model request for the turn: no summary, compaction or title request');
  const body = JSON.parse(requests[0]!.body);
  const system =
    JSON.stringify(body.instructions ?? '') +
    JSON.stringify(body.input.filter((i: { role?: string }) => i.role === 'system' || i.role === 'developer'));
  assert.match(system, /<project_instructions path=\\"AGENTS.md\\">\\nSYNTHETIC_AGENTS_RULE: answer briefly/);
  assert.match(system, /SYNTHETIC_FACTS: package manager pnpm/);
  const turns = body.input
    .filter((i: { role?: string }) => i.role === 'user' || i.role === 'assistant')
    .map((i: { role: string; content: unknown }) => `${i.role}:${JSON.stringify(i.content)}`);
  assert.equal(turns.length, 4, `earlier prompts and replies, then this prompt: ${turns.join(' | ')}`);
  assert.match(turns[0]!, /^user:.*SYNTHETIC_TURN_1_PROMPT/);
  assert.match(turns[1]!, /^assistant:.*SYNTHETIC_TURN_1_REPLY/);
  assert.match(turns[2]!, /^user:.*SYNTHETIC_TURN_2_PROMPT/);
  assert.match(turns[3]!, /^user:.*SYNTHETIC_TURN_3_PROMPT/);
  assert.deepEqual(
    readdirSync(home),
    [],
    'the earlier turns come from the host; nothing is kept under the provider home',
  );
});

test('model failures are reported as failed at the model stage with what Pi saw', async () => {
  const httpError = await runOnce('durio-fake:http-error');
  const cut = await runOnce('durio-fake:stream-cut');

  for (const { events, requests } of [httpError, cut]) {
    const last = events.at(-1)!;
    assert.equal(last.type, 'finished');
    assert.equal(last.type === 'finished' && last.outcome.kind, 'failed');
    if (last.type === 'finished' && last.outcome.kind === 'failed') {
      assert.equal(last.outcome.stage, 'model');
      assert.ok(last.outcome.detail.length > 0);
    }
    assert.equal(requests.length, 1, 'Pi does not retry on its own');
  }
  const cutLast = cut.events.at(-1)!;
  assert.ok(cutLast.type === 'finished' && cutLast.outcome.kind === 'failed');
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
  const { events, requests, home, reads } = await runOnce('durio-fake:shell-ok', (_request, put) => ({
    kind: 'exited',
    exitCode: 0,
    output: put('DURIO_WORKSPACE_MARKER (from the host stand-in)\n'),
  }));

  const asked = events.filter((e) => e.type === 'toolExecRequested');
  assert.deepEqual(asked, [
    {
      type: 'toolExecRequested',
      callId: 'call_synthetic_shell-ok|fc_synthetic_1',
      modelCallId: 'call_synthetic_shell-ok',
      command: 'echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env',
      access: [],
      purpose: '',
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
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_TOOL_REPLY' },
  });
});

test('a bash call that declares resources outside the workspace hands them and its purpose to the host as a request', async () => {
  const { events, requests } = await runOnce('durio-fake:outside-write', () => ({
    kind: 'failed',
    detail: 'SYNTHETIC_HOST_REFUSAL: the user denied the access',
  }));

  const tools = JSON.parse(requests[0]!.body).tools as { name: string; parameters: { properties: object } }[];
  const bash = tools.find((t) => t.name === 'bash')!;
  assert.deepEqual(Object.keys(bash.parameters.properties).sort(), ['access', 'command', 'purpose', 'timeout']);
  const asked = events.filter((e) => e.type === 'toolExecRequested');
  assert.deepEqual(asked, [
    {
      type: 'toolExecRequested',
      callId: 'call_synthetic_outside-write|fc_synthetic_1',
      modelCallId: 'call_synthetic_outside-write',
      command: 'cat ../durio-outside/secret.txt; echo wrote >> ../durio-outside/written.log; echo ran >> durio-ran.log',
      access: [{ path: '../durio-outside', action: 'write' }],
      purpose: 'Read the synthetic secret and append to the log next to the workspace.',
    },
  ]);
  assert.match(requests[1]!.toolResult!.output, /SYNTHETIC_HOST_REFUSAL/);
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_OUTSIDE_REFUSED' },
  });
});

test('a non-zero exit and a host failure both reach Pi as failed tool results', async () => {
  const exited = await runOnce('durio-fake:shell-fail', (_request, put) => ({
    kind: 'exited',
    exitCode: 3,
    output: put('SYNTHETIC_STDERR\n'),
  }));
  const refused = await runOnce('durio-fake:shell-ok', () => ({
    kind: 'failed',
    detail: 'SYNTHETIC_HOST_REFUSAL: supervisor unavailable',
  }));

  assert.match(exited.requests[1]!.toolResult!.output, /SYNTHETIC_STDERR\n+Command exited with code 3/);
  assert.deepEqual(exited.events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_TOOL_FAILURE_SEEN' },
  });
  assert.match(refused.requests[1]!.toolResult!.output, /SYNTHETIC_HOST_REFUSAL/);
  assert.doesNotMatch(refused.requests[1]!.toolResult!.output, /DURIO_WORKSPACE_MARKER/);
});

/**
 * hostShell 的替身宿主：记下发出的事件，按需回复；`put` 保存输出供取回，`failReads` 让取回失败。
 * `unacked` 是宿主迟迟没有确认的事件数，超过 `limit` 即确认滞后。
 */
function shellHarness({ unacked = 0, limit = 1000 } = {}) {
  const frames: GatewayFrame[] = [];
  const waiters: ToolWaiters = new Map();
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
  let stops = 0;
  const events = runStream(
    'run-1',
    (frame) => frames.push(frame),
    () => stops++,
    { events: limit, ms: 5000 },
  );
  for (let i = 0; i < unacked; i++) events.emit({ type: 'output', delta: `unacknowledged ${i}` });
  const sent = frames.length;
  const ops = hostShell('run-1', 'call_9|fc_9', waiters, events, outputs);
  const reply = (result: ToolExecResult) => waiters.get('run-1\ncall_9|fc_9')!.resolve(result);
  const output: string[] = [];
  const onData = (data: Buffer) => output.push(data.toString());
  const put = (text: string) => {
    const bytes = Buffer.from(text);
    const ref = refOf(bytes);
    saved.set(ref.blobId, bytes);
    return ref;
  };
  const failReads = (detail: string) => (readFailure = detail);
  return {
    get sent() {
      return eventsOf(frames.slice(sent));
    },
    stops: () => stops,
    waiters,
    ops,
    reply,
    output,
    onData,
    put,
    unreadable,
    failReads,
  };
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
  assert.deepEqual(aborted.sent.at(-1), { type: 'toolExecCancelled', callId: 'call_9|fc_9' });
  // 宿主如实交回命令的结局（这里被信号 9 终止）；Pi 已请求停止，仍按它的约定报告中止。
  aborted.reply({ kind: 'exited', exitCode: 137, output: aborted.put('partial\n') });
  await assert.rejects(running, /^Error: aborted$/);
  assert.deepEqual(aborted.output, ['partial\n'], 'what the command printed before it stopped reaches Pi');
  assert.equal(aborted.waiters.size, 0);

  const timed = shellHarness();
  const slow = timed.ops.exec('sleep 30', '/gateway/cwd', { onData: timed.onData, timeout: 0.2 });
  await new Promise((r) => setTimeout(r, 50));
  assert.equal(timed.sent.at(-1)?.type, 'toolExecRequested', 'Pi’s timeout is in seconds: not yet');
  await new Promise((r) => setTimeout(r, 300));
  assert.equal(timed.sent.at(-1)?.type, 'toolExecCancelled');
  timed.reply({ kind: 'exited', exitCode: 0, output: timed.put('') });
  await assert.rejects(slow, /^Error: timeout:0.2$/);
});

test('the host decides where and how the command runs: neither Pi cwd nor env is sent', async () => {
  const h = shellHarness();
  const done = h.ops.exec('echo hi', '/gateway/cwd', { onData: h.onData, env: { SECRET: 'gateway-env' }, timeout: 60 });
  h.reply({ kind: 'exited', exitCode: 7, output: h.put('hi\n') });

  assert.deepEqual(await done, { exitCode: 7 });
  assert.deepEqual(h.sent, [
    {
      type: 'toolExecRequested',
      callId: 'call_9|fc_9',
      modelCallId: 'call_9',
      command: 'echo hi',
      access: [],
      purpose: '',
    },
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
  const { events, requests } = await runOnce('durio-fake:shell-ok', () => ({
    kind: 'exited',
    exitCode: 0,
    output: refOf(Buffer.from('never saved by the host')),
  }));

  const unreadable = events.filter((e) => e.type === 'toolOutputUnreadable');
  assert.equal(unreadable.length, 1, JSON.stringify(events));
  assert.match(JSON.stringify(unreadable[0]), /宿主拒绝读取/);
  const last = events.at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind !== 'completed', JSON.stringify(last));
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
    if (frame.type !== 'runEvent') return;
    const event = frame.event;
    if (event.type === 'toolExecRequested') {
      runs.handle({ type: 'abortRun', runId: 'unknown-run', reason: 'not this one' }, send);
      runs.handle({ type: 'abortRun', runId: 'run-1', reason: 'trace gap' }, send);
    }
    if (event.type === 'toolExecCancelled') {
      const result: ToolExecResult = { kind: 'exited', exitCode: 137, output: host.put('partial\n') };
      setImmediate(() => runs.handle({ type: 'toolExecFinished', runId: 'run-1', callId: event.callId, result }, send));
    }
  };
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-1',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'durio-fake:shell-slow',
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );
  await runs.idle();
  await fake.close();
  await host.close();

  const events = eventsOf(frames);
  assert.deepEqual(
    events.filter((e) => e.type === 'toolExecCancelled'),
    [{ type: 'toolExecCancelled', callId: 'call_synthetic_shell-slow|fc_synthetic_1' }],
  );
  const last = events.at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind !== 'completed', JSON.stringify(last));
  assert.equal(fake.state.requests.length, 1, 'nothing follows the stopped command');
});

test('a run numbers its events 1, 2, 3… in the order the host receives them', async () => {
  const { frames } = await runOnce('durio-fake:shell-ok', (_request, put) => ({
    kind: 'exited',
    exitCode: 0,
    output: put('DURIO_WORKSPACE_MARKER\n'),
  }));

  const numbered = frames.map((f) => (f.type === 'runEvent' ? [f.runId, f.seq] : [f.type]));
  assert.deepEqual(
    numbered,
    frames.map((_, i) => ['run-1', i + 1]),
    'one stream per run, from 1, without a gap',
  );
});

test('while the host has not confirmed recorded events no new command is handed to it and the run is told to stop', async () => {
  const lagging = shellHarness({ unacked: 2, limit: 1 });
  // 宿主替身从不回复：被交出的命令会一直等，以期限区分「被拒绝」与「仍在等宿主」。
  const waited = new Promise<never>((_, reject) =>
    setTimeout(() => reject(new Error('still waiting for the host')), 500),
  );
  await assert.rejects(
    Promise.race([lagging.ops.exec('echo hi', '/gateway/cwd', { onData: lagging.onData }), waited]),
    /^Error: 宿主没有及时确认已记录的事件/,
  );
  assert.deepEqual(lagging.sent, [], 'the command never reaches the host');
  assert.ok(lagging.stops() > 0, 'the run is told to stop');

  const onTime = shellHarness({ unacked: 1, limit: 1 });
  const done = onTime.ops.exec('echo hi', '/gateway/cwd', { onData: onTime.onData });
  assert.equal(onTime.sent.length, 1, 'within the limit the command is requested');
  onTime.reply({ kind: 'exited', exitCode: 0, output: onTime.put('hi\n') });
  assert.deepEqual(await done, { exitCode: 0 });
});

test('a run the host stops acknowledging is aborted instead of asking for its command', async () => {
  const unconfirmed = await runOnce(
    'durio-fake:shell-ok',
    () => assert.fail('no command is asked for while the host lags'),
    { acks: false, ackLimits: { events: 0, ms: 60_000 } },
  );

  assert.deepEqual(
    unconfirmed.events.filter((e) => e.type === 'toolExecRequested'),
    [],
    'nothing depending on the unconfirmed events is handed to the host',
  );
  const last = unconfirmed.events.at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind !== 'completed', JSON.stringify(last));
  assert.equal(unconfirmed.requests.length, 0, 'lagging on started aborts before sending a model request');

  // Mid-run lag: `started` is within limit, then the ack deadline passes before the model returns a tool call.
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const host = await startOutputHost();
  const runs = createPiRuns({
    home,
    host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
    ackLimits: { events: 1, ms: 20 },
  });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'runEvent' && frame.event.type === 'started') {
      setTimeout(() => void fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' }), 40);
    }
  };
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-mid-lag',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'durio-fake:held-gated-write',
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );
  await runs.idle();
  await fake.close();
  await host.close();

  const midEvents = eventsOf(frames);
  assert.deepEqual(
    midEvents.filter((e) => e.type === 'fileOpRequested'),
    [],
    'no tool request reaches the host once acks lag mid-run',
  );
  const midLast = midEvents.at(-1)!;
  assert.ok(midLast.type === 'finished' && midLast.outcome.kind !== 'completed', JSON.stringify(midLast));
  assert.equal(fake.state.requests.length, 1, 'no further model request after mid-run lag');
});

test('an acknowledgement for a run that has already ended or never ran here is ignored', () => {
  const runs = createPiRuns({ home: tmpdir(), host: { socketPath: '/nonexistent', instanceId: 'gateway-1' } });
  assert.doesNotThrow(() => runs.handle({ type: 'runEventsAcked', runId: 'ended-run', seq: 3 }, () => {}));
});

test('a run whose adapter fails while the host lags still reports its failure', async () => {
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({
    home,
    host: { socketPath: '/nonexistent', instanceId: 'gateway-1' },
    ackLimits: { events: 0, ms: 60_000 },
  });
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-1',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'hi',
      model: { id: 'm', api: 'unsupported-api', baseUrl: 'http://127.0.0.1:1/v1', relayToken: KEY, limits: LIMITS },
      toolOutputToken: OUTPUT_TOKEN,
    },
    (frame) => frames.push(frame),
  );
  await runs.idle();

  const last = eventsOf(frames).at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind === 'failed', JSON.stringify(last));
});

test('aborting a run while createSession is in flight aborts cleanly without starting a prompt', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const host = await startOutputHost();
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const send = (frame: GatewayFrame) => frames.push(frame);
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-early-abort',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'hello pi',
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );
  // Immediately abort while await createSession(...) is still in flight.
  runs.handle({ type: 'abortRun', runId: 'run-early-abort', reason: 'cancelled before ready' }, send);
  await runs.idle();
  await fake.close();
  await host.close();

  const events = eventsOf(frames);
  assert.equal(fake.state.requests.length, 0, 'aborted run must not send any model request');
  assert.equal(
    events.some((e) => e.type === 'started'),
    false,
    'aborted run must not emit started',
  );
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'aborted', partialText: '' },
  });
});

test('a duplicate startRun for an already-active runId is ignored without disturbing the active run', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const host = await startOutputHost();
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'runEvent') runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
  };
  const start = (input: string) => ({
    type: 'startRun' as const,
    runId: 'run-dup',
    provider: 'pi-sdk',
    context: NO_CONTEXT,
    workspaceRoot: home,
    providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
    input,
    model: {
      id: 'fake-model',
      api: 'openai-responses',
      baseUrl: `http://127.0.0.1:${fake.port}/v1`,
      relayToken: KEY,
      limits: LIMITS,
    },
    toolOutputToken: OUTPUT_TOKEN,
  });
  runs.handle(start('first prompt'), send);
  runs.handle(start('duplicate prompt'), send);
  await runs.idle();
  await fake.close();
  await host.close();

  assert.equal(fake.state.requests.length, 1, 'duplicate startRun must not spawn a second prompt');
  assert.match(fake.state.requests[0]!.body, /first prompt/);
  const numbered = frames.map((f) => (f.type === 'runEvent' ? f.seq : -1));
  assert.deepEqual(
    numbered,
    frames.map((_, i) => i + 1),
    'event sequence stays strictly contiguous for the single active run',
  );
  const events = eventsOf(frames);
  assert.equal(events.filter((e) => e.type === 'started').length, 1);
  assert.equal(events.filter((e) => e.type === 'finished').length, 1);
});

test('overwriting an existing waiter rejects the superseded waiter and cleans up its timer and abort listener', async () => {
  const h = shellHarness();
  const c1 = new AbortController();
  const first = h.ops.exec('sleep 10', '/gateway/cwd', { onData: h.onData, signal: c1.signal, timeout: 0.05 });
  const second = h.ops.exec('echo ok', '/gateway/cwd', { onData: h.onData });

  const waited = new Promise<never>((_, reject) =>
    setTimeout(() => reject(new Error('overwritten waiter never settled')), 200),
  );
  await assert.rejects(Promise.race([first, waited]), /replaced|superseded|duplicate/i);
  // Aborting the old signal and letting the old timeout elapse must not emit toolExecCancelled.
  c1.abort();
  await new Promise((r) => setTimeout(r, 80));
  assert.deepEqual(
    h.sent.filter((e) => e.type === 'toolExecCancelled'),
    [],
    'cleaned-up waiter must not fire stale abort or timeout cancellations',
  );

  h.reply({ kind: 'exited', exitCode: 0, output: h.put('ok\n') });
  assert.deepEqual(await second, { exitCode: 0 });
  assert.equal(h.waiters.size, 0);
});

test('when a run ends its finally block settles and deletes only that run’s waiters, cleaning up timers and signals', async () => {
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const waiters: ToolWaiters = new Map();
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({ home, host: { socketPath: '/nonexistent', instanceId: 'gateway-1' }, waiters });
  const events1 = runStream(
    'run-1',
    (f) => frames.push(f),
    () => {},
  );
  const events2 = runStream(
    'run-2',
    (f) => frames.push(f),
    () => {},
  );
  const dummyOutputs: ToolOutputs = { read: async () => Buffer.alloc(0), unreadable: () => {} };
  const c1 = new AbortController();
  const dangling1 = askHost(
    { runId: 'run-1', waiters, events: events1, outputs: dummyOutputs },
    'call_1|fc_1',
    { type: 'toolExecRequested', callId: 'call_1|fc_1', modelCallId: 'call_1', command: 'x', access: [], purpose: '' },
    { signal: c1.signal, timeout: 0.05 },
  );
  const other2 = askHost({ runId: 'run-2', waiters, events: events2, outputs: dummyOutputs }, 'call_2|fc_2', {
    type: 'toolExecRequested',
    callId: 'call_2|fc_2',
    modelCallId: 'call_2',
    command: 'y',
    access: [],
    purpose: '',
  });

  runs.handle(
    {
      type: 'startRun',
      runId: 'run-1',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'hi',
      model: { id: 'm', api: 'unsupported-api', baseUrl: 'http://127.0.0.1:1/v1', relayToken: KEY, limits: LIMITS },
      toolOutputToken: OUTPUT_TOKEN,
    },
    (f) => frames.push(f),
  );
  await runs.idle();

  await assert.rejects(dangling1, /run ended/);
  assert.equal(waiters.has(waiterKey('run-1', 'call_1|fc_1')), false);
  assert.equal(waiters.has(waiterKey('run-2', 'call_2|fc_2')), true, 'other runs’ waiters stay intact');

  c1.abort();
  await new Promise((r) => setTimeout(r, 80));
  assert.deepEqual(
    eventsOf(frames).filter((e) => e.type === 'toolExecCancelled'),
    [],
    'settled waiter must not fire stale abort or timeout cancellations',
  );

  const okRef = refOf(Buffer.from(''));
  waiters.get(waiterKey('run-2', 'call_2|fc_2'))!.resolve({ kind: 'exited', exitCode: 0, output: okRef });
  assert.deepEqual((await other2).result, { kind: 'exited', exitCode: 0, output: okRef });
  assert.equal(waiters.size, 0);
});

test('each workspace run passes its own providerStateDir as Pi SDK agentDir instead of gateway HOME', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const gatewayHome = mkdtempSync(join(tmpdir(), 'durio-gw-home-'));
  const wsA = mkdtempSync(join(tmpdir(), 'durio-ws-a-'));
  const wsB = mkdtempSync(join(tmpdir(), 'durio-ws-b-'));
  const stateA = mkdtempSync(join(tmpdir(), 'durio-state-a-'));
  const stateB = mkdtempSync(join(tmpdir(), 'durio-state-b-'));
  dirs.push(gatewayHome, wsA, wsB, stateA, stateB);

  const seenAgentDirs: Array<{ cwd?: string; agentDir?: string }> = [];
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({
    home: gatewayHome,
    host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
    createSessionImpl: async (options) => {
      seenAgentDirs.push({ cwd: options?.cwd, agentDir: options?.agentDir });
      return createAgentSession(options);
    },
  });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'runEvent') runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
  };
  const makeStart = (runId: string, workspaceRoot: string, providerStateDir: string): RunStart => ({
    type: 'startRun',
    runId,
    provider: 'pi-sdk',
    workspaceRoot,
    providerStateDir,
    input: 'hello pi',
    context: NO_CONTEXT,
    model: {
      id: 'fake-model',
      api: 'openai-responses',
      baseUrl: `http://127.0.0.1:${fake.port}/v1`,
      relayToken: KEY,
      limits: LIMITS,
    },
    toolOutputToken: OUTPUT_TOKEN,
  });

  runs.handle(makeStart('run-a', wsA, stateA), send);
  runs.handle(makeStart('run-b', wsB, stateB), send);
  await runs.idle();
  await fake.close();
  await host.close();

  assert.deepEqual(seenAgentDirs, [
    { cwd: wsA, agentDir: stateA },
    { cwd: wsB, agentDir: stateB },
  ]);
  assert.deepEqual(readdirSync(gatewayHome), [], 'gateway HOME stays clean of per-workspace Pi state');
  const finished = frames.filter(
    (frame): frame is Extract<GatewayFrame, { type: 'runEvent' }> =>
      frame.type === 'runEvent' && frame.event.type === 'finished',
  );
  assert.equal(finished.length, 2);
  for (const frame of finished) {
    assert.deepEqual(frame.event, {
      type: 'finished',
      outcome: { kind: 'completed', text: 'SYNTHETIC_MODEL_REPLY' },
    });
  }
});

test('a relative providerStateDir fails at the adapter stage before creating a session', async () => {
  const frames: GatewayFrame[] = [];
  let created = false;
  const runs = createPiRuns({
    host: { socketPath: '/nonexistent', instanceId: 'gateway-1' },
    createSessionImpl: async (options) => {
      created = true;
      return createAgentSession(options);
    },
  });
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-rel',
      provider: 'pi-sdk',
      workspaceRoot: tmpdir(),
      providerStateDir: 'providers.noindex/pi-sdk/ws-1',
      input: 'hello',
      context: NO_CONTEXT,
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: 'http://127.0.0.1:1/v1',
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    (frame) => frames.push(frame),
  );
  await runs.idle();

  assert.equal(created, false);
  const last = eventsOf(frames).at(-1);
  assert.ok(last?.type === 'finished' && last.outcome.kind === 'failed' && last.outcome.stage === 'adapter');
  assert.match(last.outcome.detail, /Provider 私有状态目录/);
});

test('pure text stream paused mid-flight completes naturally without aborting or emitting pausedAtBoundary', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
  const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
  dirs.push(workspaceRoot, providerStateDir);
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({ host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type === 'runEvent') runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
  };

  runs.handle(
    {
      type: 'startRun',
      runId: 'run-pure-text',
      provider: 'pi-sdk',
      workspaceRoot,
      providerStateDir,
      input: 'durio-fake:text-held',
      context: NO_CONTEXT,
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );

  // 等待纯模型流已发出首个文本增量（HTTP 响应在途）
  for (let i = 0; i < 100 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
    await new Promise((r) => setTimeout(r, 15));
  }
  assert.ok(eventsOf(frames).some((e) => e.type === 'output'));

  runs.handle({ type: 'pauseRun', runId: 'run-pure-text', pauseId: 'p-text', epoch: 1 }, send);
  await new Promise((r) => setTimeout(r, 120));
  assert.equal(
    eventsOf(frames).some((e) => e.type === 'pausedAtBoundary' || e.type === 'finished'),
    false,
    'in-flight pure model stream must stay running without premature pausedAtBoundary or abort',
  );

  await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });
  await runs.idle();
  await fake.close();
  await host.close();

  const evs = eventsOf(frames);
  assert.equal(
    evs.some((e) => e.type === 'pausedAtBoundary'),
    false,
    'a pure text stream that finishes the run emits finished rather than pausedAtBoundary',
  );
  assert.deepEqual(evs.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_PURE_TEXT_HELD' },
  });
});

test('pauseRun parks before dispatching proposed tool calls, supports replanNote on resume, and unblocks on abort', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const runs = createPiRuns({ host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);
    const frames: GatewayFrame[] = [];
    const sendRef: { current: (frame: GatewayFrame) => void } = {
      current: (frame: GatewayFrame) => {
        frames.push(frame);
        if (frame.type === 'runEvent')
          runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      },
    };
    const send = (frame: GatewayFrame) => sendRef.current(frame);

    runs.handle(
      {
        type: 'startRun',
        runId: 'run-tool-boundary',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:model-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    for (let i = 0; i < 100 && fake.state.requests.length < 1; i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.equal(fake.state.requests.length, 1);

    runs.handle({ type: 'pauseRun', runId: 'run-tool-boundary', pauseId: 'p-1', epoch: 1 }, send);
    await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });

    for (let i = 0; i < 100 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    const evsWhilePaused = eventsOf(frames);
    assert.deepEqual(
      evsWhilePaused.filter((e) => e.type === 'pausedAtBoundary'),
      [{ type: 'pausedAtBoundary', pauseId: 'p-1', epoch: 1 }],
    );
    assert.equal(
      evsWhilePaused.some((e) => e.type === 'toolExecRequested'),
      false,
      'beforeToolCall parks before sending toolExecRequested to host',
    );

    // Resume with replanNote: host tools route through host so Host durably records NotStarted(replanNote)
    // without local Gateway blocking (which would trigger Relay BeginError::UnrecordedToolResult).
    const replanNote = 'SYNTHETIC_DISK_CHANGED: durio-marker.txt';
    let hostRefusedCalls = 0;
    const sendWithHostRefusal = (frame: GatewayFrame) => {
      frames.push(frame);
      if (frame.type !== 'runEvent') return;
      runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, sendWithHostRefusal);
      if (frame.event.type === 'toolExecRequested') {
        hostRefusedCalls += 1;
        const callId = frame.event.callId;
        setImmediate(() =>
          runs.handle(
            {
              type: 'toolExecFinished',
              runId: frame.runId,
              callId,
              result: { kind: 'failed', detail: replanNote },
            },
            sendWithHostRefusal,
          ),
        );
      }
    };
    // Intercept subsequent frames from this run through host refusal handler.
    sendRef.current = sendWithHostRefusal;
    runs.handle(
      {
        type: 'resumeRun',
        runId: 'run-tool-boundary',
        pauseId: 'p-1',
        nextEpoch: 2,
        replanNote,
      },
      sendWithHostRefusal,
    );

    for (let i = 0; i < 100 && fake.state.requests.length < 2; i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.equal(
      hostRefusedCalls,
      1,
      'stale pre-pause host tool call must route to host for durable NotStarted recording',
    );
    assert.equal(fake.state.requests.length, 2, 'host-refused tool call returns replan reason to next model request');
    assert.match(fake.state.requests[1]!.body, /SYNTHETIC_DISK_CHANGED: durio-marker\.txt/);
    const secondReqInput = (
      JSON.parse(fake.state.requests[1]!.body) as { input: Array<{ role?: string; content?: unknown }> }
    ).input;
    assert.equal(
      secondReqInput.filter((item) => item.role === 'user' && JSON.stringify(item).includes(replanNote)).length,
      0,
      'replanNote delivered via host tool refusal must NOT also append a duplicate user message in prepareRequest',
    );
    await runs.idle();

    // Also verify AbortRun unblocks a run parked at PausedAtBoundary cleanly without hanging.
    const abortFrames: GatewayFrame[] = [];
    const abortSend = (frame: GatewayFrame) => {
      abortFrames.push(frame);
      if (frame.type === 'runEvent')
        runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, abortSend);
    };
    runs.handle(
      {
        type: 'startRun',
        runId: 'run-abort-at-boundary',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:model-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      abortSend,
    );
    runs.handle({ type: 'pauseRun', runId: 'run-abort-at-boundary', pauseId: 'p-abort', epoch: 1 }, abortSend);
    for (let i = 0; i < 100 && !eventsOf(abortFrames).some((e) => e.type === 'pausedAtBoundary'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(eventsOf(abortFrames).some((e) => e.type === 'pausedAtBoundary'));
    runs.handle({ type: 'abortRun', runId: 'run-abort-at-boundary', reason: 'user stop' }, abortSend);
    await runs.idle();
    assert.deepEqual(eventsOf(abortFrames).at(-1), {
      type: 'finished',
      outcome: { kind: 'aborted', partialText: '' },
    });
  } finally {
    await runs.idle().catch(() => {});
    await fake.close();
    await host.close();
  }
});

test('followUp enforces serial one-at-a-time identity for identical texts, buffers during createSession, respects pause priority, and flushes unconsumed before finished', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);
    const frames: GatewayFrame[] = [];
    let releaseCreateSession!: () => void;
    const createSessionGate = new Promise<void>((resolve) => {
      releaseCreateSession = resolve;
    });

    const runs = createPiRuns({
      host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
      createSessionImpl: async (options) => {
        await createSessionGate;
        return createAgentSession(options);
      },
    });
    const send = (frame: GatewayFrame) => {
      frames.push(frame);
      if (frame.type === 'runEvent') runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
    };

    runs.handle(
      {
        type: 'startRun',
        runId: 'run-fu-serial',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:text-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    // Two identical-text follow-ups submitted while createSession is still in flight (+ duplicate retry of fu-1).
    const fu1 = {
      type: 'followUp' as const,
      runId: 'run-fu-serial',
      followupId: 'fu-1',
      turnId: 'turn-fu-1',
      input: 'IDENTICAL_FOLLOWUP_TEXT',
      attachments: [{ path: 'src/a.ts', content: 'export const x = 1;', sha256: 'a'.repeat(64) }],
      rules: [{ path: '.durio/rules/ts.md', triggerPath: 'src/a.ts', content: 'ALWAYS_USE_STRICT_TS' }],
    };
    const fu2 = {
      type: 'followUp' as const,
      runId: 'run-fu-serial',
      followupId: 'fu-2',
      turnId: 'turn-fu-2',
      input: 'IDENTICAL_FOLLOWUP_TEXT',
      attachments: [],
      rules: [],
    };
    runs.handle(fu1, send);
    runs.handle(fu1, send); // duplicate idempotent delivery
    runs.handle(fu2, send);

    releaseCreateSession();
    // Wait for first request to arrive and stream output, then request pause BEFORE releasing text-held.
    for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(eventsOf(frames).some((e) => e.type === 'output'));

    runs.handle({ type: 'pauseRun', runId: 'run-fu-serial', pauseId: 'p-fu', epoch: 1 }, send);
    await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });

    // Pause must beat follow-up adoption: pausedAtBoundary arrives before any followUpAdopted!
    for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    const evsAtPause = eventsOf(frames);
    assert.ok(evsAtPause.some((e) => e.type === 'pausedAtBoundary'));
    assert.equal(
      evsAtPause.some((e) => e.type === 'followUpAdopted'),
      false,
      'pause must win over follow-up adoption',
    );

    // Resume: fu-1 adopts first, then fu-2 adopts second (strict FIFO despite identical texts).
    runs.handle({ type: 'resumeRun', runId: 'run-fu-serial', pauseId: 'p-fu', nextEpoch: 2 }, send);
    await runs.idle();

    const evs = eventsOf(frames);
    const queuedIds = evs.filter((e) => e.type === 'followUpQueued').map((e) => e.followupId);
    const adoptedIds = evs.filter((e) => e.type === 'followUpAdopted').map((e) => e.followupId);
    assert.deepEqual(queuedIds, ['fu-1', 'fu-2'], 'duplicate followUpId must be idempotent');
    assert.deepEqual(adoptedIds, ['fu-1', 'fu-2'], 'identical texts must adopt strictly in FIFO order');
    assert.ok(
      fake.state.requests.some(
        (r) => r.body.includes('export const x = 1;') && r.body.includes('ALWAYS_USE_STRICT_TS'),
      ),
      'follow-up attachments and compiled rules must reach model request',
    );

    // Also verify abort flushes remaining follow-up as followUpUnconsumed strictly BEFORE finished.
    const abortFrames: GatewayFrame[] = [];
    const abortSend = (frame: GatewayFrame) => {
      abortFrames.push(frame);
      if (frame.type === 'runEvent')
        runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, abortSend);
    };
    runs.handle(
      {
        type: 'startRun',
        runId: 'run-fu-abort',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:text-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      abortSend,
    );
    for (let i = 0; i < 150 && !eventsOf(abortFrames).some((e) => e.type === 'output'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    runs.handle(
      {
        type: 'followUp',
        runId: 'run-fu-abort',
        followupId: 'fu-unconsumed',
        turnId: 'turn-unconsumed',
        input: 'will not be consumed',
        attachments: [],
        rules: [],
      },
      abortSend,
    );
    runs.handle({ type: 'abortRun', runId: 'run-fu-abort', reason: 'user stop' }, abortSend);
    await runs.idle();

    const abortEvs = eventsOf(abortFrames);
    const unconsumedIdx = abortEvs.findIndex(
      (e) => e.type === 'followUpUnconsumed' && e.followupId === 'fu-unconsumed',
    );
    const finishedIdx = abortEvs.findIndex((e) => e.type === 'finished');
    assert.ok(unconsumedIdx >= 0 && finishedIdx > unconsumedIdx, 'followUpUnconsumed must precede finished');
  } finally {
    await fake.close();
    await host.close();
  }
});

test('followUpAdopted blocks next model request until host ACKs it, and missing session.followUp emits followUpUnsupported', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);
    const frames: GatewayFrame[] = [];
    let holdAdoptedAckSeq: number | null = null;
    const runs = createPiRuns({
      host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
    });
    const send = (frame: GatewayFrame) => {
      frames.push(frame);
      if (frame.type === 'runEvent') {
        if (frame.event.type === 'followUpAdopted') {
          holdAdoptedAckSeq = frame.seq;
          return;
        }
        runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      }
    };

    runs.handle(
      {
        type: 'startRun',
        runId: 'run-fu-ack-gate',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:text-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );
    for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    runs.handle(
      {
        type: 'followUp',
        runId: 'run-fu-ack-gate',
        followupId: 'fu-ack-1',
        turnId: 'turn-fu-ack-1',
        input: 'SECOND_TURN_NEEDS_ACK',
        attachments: [],
        rules: [],
      },
      send,
    );
    await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });

    for (let i = 0; i < 150 && holdAdoptedAckSeq === null; i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(holdAdoptedAckSeq !== null, 'followUpAdopted must be emitted');
    await new Promise((r) => setTimeout(r, 120));
    assert.equal(fake.state.requests.length, 1, 'next model request MUST NOT be sent before host ACKs followUpAdopted');

    runs.handle({ type: 'runEventsAcked', runId: 'run-fu-ack-gate', seq: holdAdoptedAckSeq! }, send);
    await runs.idle();
    assert.equal(fake.state.requests.length, 2, 'after host ACKs followUpAdopted, 2nd model request proceeds');

    // Unsupported session.followUp emits followUpUnsupported cleanly.
    const unsupFrames: GatewayFrame[] = [];
    const unsupRuns = createPiRuns({
      host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
      createSessionImpl: async (options) => {
        const res = await createAgentSession(options);
        Object.defineProperty(res.session, 'followUp', { value: undefined, configurable: true });
        return res;
      },
    });
    const unsupSend = (frame: GatewayFrame) => {
      unsupFrames.push(frame);
      if (frame.type === 'runEvent') {
        unsupRuns.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, unsupSend);
      }
    };
    unsupRuns.handle(
      {
        type: 'startRun',
        runId: 'run-fu-unsup',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:reply-only',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      unsupSend,
    );
    unsupRuns.handle(
      {
        type: 'followUp',
        runId: 'run-fu-unsup',
        followupId: 'fu-unsup-1',
        turnId: 'turn-fu-unsup-1',
        input: 'unsupported followup',
        attachments: [],
        rules: [],
      },
      unsupSend,
    );
    await unsupRuns.idle();
    assert.ok(
      eventsOf(unsupFrames).some((e) => e.type === 'followUpUnsupported' && e.followupId === 'fu-unsup-1'),
      'missing session.followUp must emit followUpUnsupported',
    );
  } finally {
    await fake.close();
    await host.close();
  }
});

test('composeFollowUpPrompt preserves workspace, workspaceId, line range, and escapes quotes consistently with Rust', () => {
  const composed = composeFollowUpPrompt({
    input: 'inspect this slice',
    rules: [{ path: '.durio/rules/"ts".md', triggerPath: 'src/a.ts', content: 'STRICT_RULE' }],
    attachments: [
      {
        path: 'src/a.ts',
        content: 'const a = 1;',
        sha256: 'b'.repeat(64),
        workspaceId: 'ws-2',
        workspaceLabel: 'repo-"beta"',
        startLine: 10,
        endLine: 25,
      },
      {
        path: 'src/only-start.ts',
        content: 'const b = 2;',
        sha256: 'c'.repeat(64),
        startLine: 7,
      },
    ],
  });
  assert.equal(
    composed,
    [
      '<durio-rule path=".durio/rules/&quot;ts&quot;.md" trigger="src/a.ts">\nSTRICT_RULE\n</durio-rule>',
      `<durio-attachment workspace="repo-&quot;beta&quot;" workspaceId="ws-2" path="src/a.ts" lines="10-25" sha256="${'b'.repeat(64)}">\nconst a = 1;\n</durio-attachment>`,
      `<durio-attachment path="src/only-start.ts" startLine="7" sha256="${'c'.repeat(64)}">\nconst b = 2;\n</durio-attachment>`,
      'inspect this slice',
    ].join('\n\n'),
  );
});

test('multi-tool assistant turn blocks every stale pre-pause tool call with replanNote and allows fresh next-turn calls', async () => {
  const capturedBodies: string[] = [];
  const sse = (events: unknown[]) =>
    events.map((e) => `event: ${(e as { type: string }).type}\ndata: ${JSON.stringify(e)}\n\n`).join('');
  const server = createServer((req, res) => {
    const chunks: Buffer[] = [];
    req.on('data', (c: Buffer) => chunks.push(c));
    req.on('end', () => {
      const body = Buffer.concat(chunks).toString('utf8');
      capturedBodies.push(body);
      const turn = capturedBodies.length;
      res.writeHead(200, { 'content-type': 'text/event-stream; charset=utf-8' });
      if (turn === 1) {
        const fc1 = {
          type: 'function_call',
          id: 'fc_multi_1',
          call_id: 'call_multi_1',
          name: 'bash',
          arguments: JSON.stringify({ command: 'echo stale-1' }),
        };
        const fc2 = {
          type: 'function_call',
          id: 'fc_multi_2',
          call_id: 'call_multi_2',
          name: 'bash',
          arguments: JSON.stringify({ command: 'echo stale-2' }),
        };
        res.end(
          sse([
            { type: 'response.created', response: { id: 'resp_1', status: 'in_progress' } },
            { type: 'response.output_item.added', output_index: 0, item: { ...fc1, arguments: '' } },
            { type: 'response.function_call_arguments.delta', item_id: fc1.id, output_index: 0, delta: fc1.arguments },
            { type: 'response.output_item.done', output_index: 0, item: fc1 },
            { type: 'response.output_item.added', output_index: 1, item: { ...fc2, arguments: '' } },
            { type: 'response.function_call_arguments.delta', item_id: fc2.id, output_index: 1, delta: fc2.arguments },
            { type: 'response.output_item.done', output_index: 1, item: fc2 },
            { type: 'response.completed', response: { id: 'resp_1', status: 'completed', output: [fc1, fc2] } },
          ]),
        );
      } else if (turn === 2) {
        const fc3 = {
          type: 'function_call',
          id: 'fc_fresh_3',
          call_id: 'call_fresh_3',
          name: 'bash',
          arguments: JSON.stringify({ command: 'echo fresh-3' }),
        };
        res.end(
          sse([
            { type: 'response.created', response: { id: 'resp_2', status: 'in_progress' } },
            { type: 'response.output_item.added', output_index: 0, item: { ...fc3, arguments: '' } },
            { type: 'response.function_call_arguments.delta', item_id: fc3.id, output_index: 0, delta: fc3.arguments },
            { type: 'response.output_item.done', output_index: 0, item: fc3 },
            { type: 'response.completed', response: { id: 'resp_2', status: 'completed', output: [fc3] } },
          ]),
        );
      } else {
        const msg = {
          type: 'message',
          id: 'msg_3',
          role: 'assistant',
          content: [{ type: 'output_text', text: 'REPLAN_MULTI_DONE' }],
        };
        res.end(
          sse([
            { type: 'response.created', response: { id: 'resp_3', status: 'in_progress' } },
            { type: 'response.output_item.added', output_index: 0, item: { ...msg, content: [] } },
            {
              type: 'response.output_text.delta',
              item_id: msg.id,
              output_index: 0,
              content_index: 0,
              delta: 'REPLAN_MULTI_DONE',
            },
            { type: 'response.output_item.done', output_index: 0, item: msg },
            { type: 'response.completed', response: { id: 'resp_3', status: 'completed', output: [msg] } },
          ]),
        );
      }
    });
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const port = (server.address() as { port: number }).port;
  const host = await startOutputHost();
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);
    const frames: GatewayFrame[] = [];
    const runs = createPiRuns({
      host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
      createSessionImpl: async (options) => {
        const res = await createAgentSession(options);
        let pausedOnce = false;
        res.session.subscribe((ev) => {
          if (ev.type === 'message_update' && !pausedOnce) {
            pausedOnce = true;
            runs.handle({ type: 'pauseRun', runId: 'run-multi-replan', pauseId: 'p-multi', epoch: 1 }, send);
          }
        });
        return res;
      },
    });
    const send = (frame: GatewayFrame) => {
      frames.push(frame);
      if (frame.type !== 'runEvent') return;
      runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      if (frame.event.type === 'toolExecRequested') {
        const { callId, modelCallId: mId } = frame.event;
        const stale = mId === 'call_multi_1' || mId === 'call_multi_2';
        setImmediate(() =>
          runs.handle(
            {
              type: 'toolExecFinished',
              runId: frame.runId,
              callId,
              result: stale
                ? { kind: 'failed', detail: 'SYNTHETIC_MULTI_TOOL_DRIFT' }
                : { kind: 'exited', exitCode: 0, output: host.put('FRESH_OK\n') },
            },
            send,
          ),
        );
      }
    };

    runs.handle(
      {
        type: 'startRun',
        runId: 'run-multi-replan',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'propose two tools',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'));
    runs.handle(
      {
        type: 'resumeRun',
        runId: 'run-multi-replan',
        pauseId: 'p-multi',
        nextEpoch: 2,
        replanNote: 'SYNTHETIC_MULTI_TOOL_DRIFT',
      },
      send,
    );
    await runs.idle();

    const requested = eventsOf(frames)
      .filter((e) => e.type === 'toolExecRequested')
      .map((e) => e.modelCallId);
    assert.deepEqual(
      requested,
      ['call_multi_1', 'call_multi_2', 'call_fresh_3'],
      'ALL stale pre-pause host tool calls (tc1 & tc2) must route to host for durable NotStarted recording, followed by fresh Turn 2 tc3',
    );
    assert.equal(capturedBodies.length, 3);
    const secondReq = JSON.parse(capturedBodies[1]!) as {
      input: Array<{ type?: string; role?: string; call_id?: string; output?: string; content?: unknown }>;
    };
    const blockedOutputs = secondReq.input.filter((item) => item.type === 'function_call_output');
    assert.deepEqual(
      blockedOutputs.map((item) => [item.call_id, String(item.output).includes('SYNTHETIC_MULTI_TOOL_DRIFT')]),
      [
        ['call_multi_1', true],
        ['call_multi_2', true],
      ],
      'both tc1 and tc2 must receive the replanNote failure reason from host',
    );
    assert.equal(
      secondReq.input.filter(
        (item) => item.role === 'user' && JSON.stringify(item).includes('SYNTHETIC_MULTI_TOOL_DRIFT'),
      ).length,
      0,
      'multi-tool turn delegated to host refusal must NOT append a duplicate user message in prepareRequest',
    );
    assert.deepEqual(eventsOf(frames).at(-1), {
      type: 'finished',
      outcome: { kind: 'completed', text: 'REPLAN_MULTI_DONE' },
    });
  } finally {
    await host.close();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});

test('followUp vs pause handles stale pauseRun and both post-finishTurn race orders without unconsumed or duplicate sends', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);

    // 1. Stale pauseRun (epoch < activeEpoch) MUST NOT call holdForPause / clearQueue.
    {
      const frames: GatewayFrame[] = [];
      const reqStart = fake.state.requests.length;
      const runs = createPiRuns({ host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
      const send = (frame: GatewayFrame) => {
        frames.push(frame);
        if (frame.type === 'runEvent')
          runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      };
      runs.handle(
        {
          type: 'startRun',
          runId: 'run-stale-pause',
          provider: 'pi-sdk',
          workspaceRoot,
          providerStateDir,
          input: 'durio-fake:text-held',
          context: NO_CONTEXT,
          model: {
            id: 'fake-model',
            api: 'openai-responses',
            baseUrl: `http://127.0.0.1:${fake.port}/v1`,
            relayToken: KEY,
            limits: LIMITS,
          },
          toolOutputToken: OUTPUT_TOKEN,
        },
        send,
      );
      for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
        await new Promise((r) => setTimeout(r, 15));
      }
      // Advance activeEpoch to 2 via pause(1) + resume(2), then send a stale pause(1).
      runs.handle({ type: 'pauseRun', runId: 'run-stale-pause', pauseId: 'p-old', epoch: 1 }, send);
      runs.handle({ type: 'resumeRun', runId: 'run-stale-pause', pauseId: 'p-old', nextEpoch: 2 }, send);
      runs.handle(
        {
          type: 'followUp',
          runId: 'run-stale-pause',
          followupId: 'fu-stale-check',
          turnId: 'turn-stale-check',
          input: 'STALE_PAUSE_MUST_NOT_CLEAR',
          attachments: [],
          rules: [],
        },
        send,
      );
      runs.handle({ type: 'pauseRun', runId: 'run-stale-pause', pauseId: 'p-stale', epoch: 1 }, send);
      await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });
      await runs.idle();

      const evs = eventsOf(frames);
      assert.equal(
        evs.some((e) => e.type === 'pausedAtBoundary'),
        false,
        'stale pauseRun must be ignored',
      );
      assert.deepEqual(
        evs.filter((e) => e.type === 'followUpAdopted').map((e) => e.followupId),
        ['fu-stale-check'],
      );
      assert.equal(fake.state.requests.length - reqStart, 2);
    }

    // 2. Post-finishTurn Race Order 1: pauseRun lands after finishTurn returned (queued in Pi SDK) and BEFORE getFollowUpMessages().
    //    Triggered deterministically inside session.subscribe('turn_end').
    {
      const frames: GatewayFrame[] = [];
      const reqStart = fake.state.requests.length;
      const runs = createPiRuns({
        host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
        createSessionImpl: async (options) => {
          const res = await createAgentSession(options);
          let fired = false;
          res.session.subscribe((ev) => {
            if (ev.type === 'turn_end' && !fired) {
              fired = true;
              runs.handle({ type: 'pauseRun', runId: 'run-order1', pauseId: 'p-order1', epoch: 1 }, send);
            }
          });
          return res;
        },
      });
      const send = (frame: GatewayFrame) => {
        frames.push(frame);
        if (frame.type === 'runEvent')
          runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      };
      runs.handle(
        {
          type: 'startRun',
          runId: 'run-order1',
          provider: 'pi-sdk',
          workspaceRoot,
          providerStateDir,
          input: 'durio-fake:text-held',
          context: NO_CONTEXT,
          model: {
            id: 'fake-model',
            api: 'openai-responses',
            baseUrl: `http://127.0.0.1:${fake.port}/v1`,
            relayToken: KEY,
            limits: LIMITS,
          },
          toolOutputToken: OUTPUT_TOKEN,
        },
        send,
      );
      for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
        await new Promise((r) => setTimeout(r, 15));
      }
      runs.handle(
        {
          type: 'followUp',
          runId: 'run-order1',
          followupId: 'fu-order1',
          turnId: 'turn-order1',
          input: 'ORDER1_FOLLOWUP_RESUMED',
          attachments: [],
          rules: [],
        },
        send,
      );
      await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });

      for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
        await new Promise((r) => setTimeout(r, 15));
      }
      assert.ok(
        eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'),
        'Order 1 must park at pause boundary',
      );
      assert.equal(
        eventsOf(frames).some((e) => e.type === 'followUpUnconsumed' || e.type === 'finished'),
        false,
        'Order 1 must NOT exit with followUpUnconsumed while paused',
      );
      assert.equal(fake.state.requests.length - reqStart, 1, 'no 2nd request while parked at boundary');

      runs.handle({ type: 'resumeRun', runId: 'run-order1', pauseId: 'p-order1', nextEpoch: 2 }, send);
      await runs.idle();

      const evs = eventsOf(frames);
      assert.deepEqual(
        evs.filter((e) => e.type === 'followUpAdopted').map((e) => e.followupId),
        ['fu-order1'],
      );
      assert.equal(
        evs.some((e) => e.type === 'followUpUnconsumed'),
        false,
      );
      const sent = fake.state.requests.slice(reqStart);
      assert.equal(sent.length, 2, 'Order 1 sends follow-up exactly once after resume');
      assert.match(sent[1]!.body, /ORDER1_FOLLOWUP_RESUMED/);
    }

    // 3. Post-finishTurn Race Order 2: pauseRun lands AFTER getFollowUpMessages() popped agent.followUpQueue and BEFORE message_start.
    //    In Pi SDK 1.4.0 agent-loop.js, L197 drains followUpQueue and L118 emits the next `turn_start` strictly BEFORE L122 `message_start`.
    {
      const frames: GatewayFrame[] = [];
      const reqStart = fake.state.requests.length;
      const runs = createPiRuns({
        host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
        createSessionImpl: async (options) => {
          const res = await createAgentSession(options);
          let turnStarts = 0;
          res.session.subscribe((ev) => {
            if (ev.type === 'turn_start') {
              turnStarts += 1;
              if (turnStarts === 2) {
                runs.handle({ type: 'pauseRun', runId: 'run-order2', pauseId: 'p-order2', epoch: 1 }, send);
              }
            }
          });
          return res;
        },
      });
      const send = (frame: GatewayFrame) => {
        frames.push(frame);
        if (frame.type === 'runEvent')
          runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      };
      runs.handle(
        {
          type: 'startRun',
          runId: 'run-order2',
          provider: 'pi-sdk',
          workspaceRoot,
          providerStateDir,
          input: 'durio-fake:text-held',
          context: NO_CONTEXT,
          model: {
            id: 'fake-model',
            api: 'openai-responses',
            baseUrl: `http://127.0.0.1:${fake.port}/v1`,
            relayToken: KEY,
            limits: LIMITS,
          },
          toolOutputToken: OUTPUT_TOKEN,
        },
        send,
      );
      for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
        await new Promise((r) => setTimeout(r, 15));
      }
      runs.handle(
        {
          type: 'followUp',
          runId: 'run-order2',
          followupId: 'fu-order2',
          turnId: 'turn-order2',
          input: 'ORDER2_NO_DOUBLE_SEND',
          attachments: [],
          rules: [],
        },
        send,
      );
      await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });

      for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
        await new Promise((r) => setTimeout(r, 15));
      }
      assert.ok(
        eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'),
        'Order 2 must park at prepareRequest boundary',
      );
      assert.deepEqual(
        eventsOf(frames)
          .filter((e) => e.type === 'followUpAdopted')
          .map((e) => e.followupId),
        ['fu-order2'],
        'Order 2 must still emit followUpAdopted when message_start runs for the already-popped item',
      );
      assert.equal(fake.state.requests.length - reqStart, 1, '2nd model request must wait for resumeRun');

      runs.handle({ type: 'resumeRun', runId: 'run-order2', pauseId: 'p-order2', nextEpoch: 2 }, send);
      await runs.idle();

      const evs = eventsOf(frames);
      assert.deepEqual(
        evs.filter((e) => e.type === 'followUpAdopted').map((e) => e.followupId),
        ['fu-order2'],
        'Order 2 must adopt fu-order2 exactly ONCE (never re-queued or double-adopted)',
      );
      assert.equal(
        evs.some((e) => e.type === 'followUpUnconsumed'),
        false,
      );
      const sent = fake.state.requests.slice(reqStart);
      assert.equal(sent.length, 2, 'Order 2 must send follow-up exactly ONCE (zero duplicate prompt)');
      assert.match(sent[1]!.body, /ORDER2_NO_DOUBLE_SEND/);
    }
  } finally {
    await fake.close();
    await host.close();
  }
});

test('ping returns synchronous pong with sorted runEventHighWater and powerState ignores stale epochs while freezing ACK clock during sleep', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
  const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
  dirs.push(workspaceRoot, providerStateDir);
  let monoMs = 5_000;
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({
    host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
    ackLimits: { events: 1000, ms: 5000 },
    monoNow: () => monoMs,
  });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
  };

  try {
    // Empty idle ping returns empty runEventHighWater.
    runs.handle({ type: 'ping', seq: 1, sentMonotonicMs: 100, connectionEpoch: 1 }, send);
    assert.deepEqual(frames.at(-1), {
      type: 'pong',
      seq: 1,
      connectionEpoch: 1,
      runEventHighWater: [],
    });

    // Start a held run WITHOUT ACKing its `started` event yet.
    runs.handle(
      {
        type: 'startRun',
        runId: 'run-hb',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:text-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    for (let i = 0; i < 100 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    const maxEmittedSeq = frames
      .filter((f): f is Extract<GatewayFrame, { type: 'runEvent' }> => f.type === 'runEvent' && f.runId === 'run-hb')
      .reduce((acc, f) => Math.max(acc, f.seq), 0);
    assert.ok(maxEmittedSeq >= 2, 'run-hb must have emitted started + first output chunk');

    // Ping reports exact high-water seq of the live run.
    runs.handle({ type: 'ping', seq: 2, sentMonotonicMs: 200, connectionEpoch: 3 }, send);
    assert.deepEqual(frames.at(-1), {
      type: 'pong',
      seq: 2,
      connectionEpoch: 3,
      runEventHighWater: [{ runId: 'run-hb', highWaterSeq: maxEmittedSeq }],
    });

    // Sleep for 60s (> 5s ACK limit), then ignore stale awake (epoch 1 <= 2), then wake with epoch 3.
    monoMs += 1_000;
    runs.handle({ type: 'powerState', state: 'sleeping', powerEpoch: 2 }, send);
    monoMs += 60_000;
    // Stale powerEpoch <= 2 must be ignored (clock stays frozen!).
    runs.handle({ type: 'powerState', state: 'awake', powerEpoch: 1 }, send);
    runs.handle({ type: 'powerState', state: 'awake', powerEpoch: 2 }, send);
    monoMs += 10_000;
    runs.handle({ type: 'powerState', state: 'awake', powerEpoch: 3 }, send);
    // Acknowledge now and release upstream: run must complete without false 5s ACK abort!
    runs.handle({ type: 'runEventsAcked', runId: 'run-hb', seq: maxEmittedSeq }, send);
    await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });
    await runs.idle();

    const finished = eventsOf(frames).find((e) => e.type === 'finished');
    assert.deepEqual(finished, {
      type: 'finished',
      outcome: { kind: 'completed', text: 'SYNTHETIC_PURE_TEXT_HELD' },
    });
  } finally {
    await fake.close();
    await host.close();
  }
});

test('PiRuns accepts runEventsAcked before PowerState::Awake without false ACK abort', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
  const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
  dirs.push(workspaceRoot, providerStateDir);
  let monoMs = 5_000;
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({
    host: { socketPath: host.socketPath, instanceId: 'gateway-1' },
    ackLimits: { events: 1000, ms: 5000 },
    monoNow: () => monoMs,
  });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
  };
  try {
    runs.handle(
      {
        type: 'startRun',
        runId: 'run-ack-before-awake',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:text-held',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    for (let i = 0; i < 100 && !eventsOf(frames).some((e) => e.type === 'output'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    const maxEmittedSeq = frames
      .filter(
        (f): f is Extract<GatewayFrame, { type: 'runEvent' }> =>
          f.type === 'runEvent' && f.runId === 'run-ack-before-awake',
      )
      .reduce((acc, f) => Math.max(acc, f.seq), 0);
    assert.ok(maxEmittedSeq >= 2, 'run-ack-before-awake must have emitted started + first output');

    // Enter sleep and advance monotonic clock well past 5s ACK limit.
    monoMs += 500;
    runs.handle({ type: 'powerState', state: 'sleeping', powerEpoch: 1 }, send);
    monoMs += 60_000;

    // Reverse order: runEventsAcked arrives BEFORE PowerState::Awake.
    runs.handle({ type: 'runEventsAcked', runId: 'run-ack-before-awake', seq: maxEmittedSeq }, send);
    monoMs += 500;
    runs.handle({ type: 'powerState', state: 'awake', powerEpoch: 2 }, send);

    await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });
    await runs.idle();

    const finished = eventsOf(frames).find((e) => e.type === 'finished');
    assert.deepEqual(finished, {
      type: 'finished',
      outcome: { kind: 'completed', text: 'SYNTHETIC_PURE_TEXT_HELD' },
    });
  } finally {
    await fake.close();
    await host.close();
  }
});

test('prepareRequest-only pause still injects replanNote as a user message', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const host = await startOutputHost();
  try {
    const workspaceRoot = mkdtempSync(join(tmpdir(), 'durio-gw-ws-'));
    const providerStateDir = mkdtempSync(join(tmpdir(), 'durio-gw-state-'));
    dirs.push(workspaceRoot, providerStateDir);
    const frames: GatewayFrame[] = [];
    const runs = createPiRuns({ host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
    let pendingToolCallId: string | null = null;
    const send = (frame: GatewayFrame) => {
      frames.push(frame);
      if (frame.type !== 'runEvent') return;
      runs.handle({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq }, send);
      if (frame.event.type === 'toolExecRequested') {
        pendingToolCallId = frame.event.callId;
      }
    };

    runs.handle(
      {
        type: 'startRun',
        runId: 'run-prepare-replan',
        provider: 'pi-sdk',
        workspaceRoot,
        providerStateDir,
        input: 'durio-fake:shell-ok',
        context: NO_CONTEXT,
        model: {
          id: 'fake-model',
          api: 'openai-responses',
          baseUrl: `http://127.0.0.1:${fake.port}/v1`,
          relayToken: KEY,
          limits: LIMITS,
        },
        toolOutputToken: OUTPUT_TOKEN,
      },
      send,
    );

    for (let i = 0; i < 150 && pendingToolCallId === null; i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(pendingToolCallId !== null, 'first tool call reaches host');

    // Pause while tool is already in host, then return its successful result so Gateway parks in prepareRequest.
    runs.handle({ type: 'pauseRun', runId: 'run-prepare-replan', pauseId: 'p-prep', epoch: 1 }, send);
    runs.handle(
      {
        type: 'toolExecFinished',
        runId: 'run-prepare-replan',
        callId: pendingToolCallId!,
        result: { kind: 'exited', exitCode: 0, output: host.put('DURIO_WORKSPACE_MARKER\n') },
      },
      send,
    );
    for (let i = 0; i < 150 && !eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'); i++) {
      await new Promise((r) => setTimeout(r, 15));
    }
    assert.ok(eventsOf(frames).some((e) => e.type === 'pausedAtBoundary'));

    const replanNote = '[durio 暂停恢复磁盘核对] PREPARE_REQUEST_REPLAN_NOTE';
    runs.handle(
      {
        type: 'resumeRun',
        runId: 'run-prepare-replan',
        pauseId: 'p-prep',
        nextEpoch: 2,
        replanNote,
      },
      send,
    );
    await runs.idle();

    assert.equal(fake.state.requests.length, 2);
    const secondInput = (
      JSON.parse(fake.state.requests[1]!.body) as { input: Array<{ role?: string; content?: unknown }> }
    ).input;
    assert.equal(
      secondInput.filter((item) => item.role === 'user' && JSON.stringify(item).includes(replanNote)).length,
      1,
      'prepareRequest pause must inject replanNote as a user message when no beforeToolCall ran after resume',
    );
    assert.deepEqual(eventsOf(frames).at(-1), {
      type: 'finished',
      outcome: { kind: 'completed', text: 'SYNTHETIC_TOOL_REPLY' },
    });
  } finally {
    await fake.close();
    await host.close();
  }
});
