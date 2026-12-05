import { strict as assert } from 'node:assert';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer, type Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { afterEach, test } from 'node:test';
import { PROTOCOL_VERSION, type GatewayFrame, type HostFrame } from '@durio/protocol';
import { readControlConfig, runControlChannel, type ControlConfig } from '../src/control.ts';
import { parseHostFrame } from '../src/hostFrame.ts';

const dirs: string[] = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

/** 假宿主：收到 Gateway 首帧后交给 `respond`。 */
async function fakeHost(respond: (hello: GatewayFrame, socket: Socket) => void): Promise<ControlConfig> {
  const dir = mkdtempSync(join(tmpdir(), 'durio-gw-'));
  dirs.push(dir);
  const socketPath = join(dir, 'control.sock');
  const server = createServer((socket) => {
    createInterface({ input: socket }).once('line', (line) => respond(JSON.parse(line) as GatewayFrame, socket));
  });
  server.unref();
  await new Promise<void>((resolve) => server.listen(socketPath, resolve));
  return { socketPath, token: 'token-from-host', instanceId: 'instance-from-host' };
}

function send(socket: Socket, frame: HostFrame) {
  sendRaw(socket, JSON.stringify(frame));
}

function sendRaw(socket: Socket, line: string) {
  socket.write(`${line}\n`);
}

test('sends the host-issued identity and stays connected until the host goes away', async () => {
  let hello: GatewayFrame | undefined;
  let welcomed = false;
  const config = await fakeHost((frame, socket) => {
    hello = frame;
    send(socket, { type: 'welcome', protocolVersion: PROTOCOL_VERSION, gatewayInstanceId: 'instance-from-host' });
    setTimeout(() => socket.end(), 50);
  });

  const outcome = await runControlChannel(config, { agentProviders: [] }, { onWelcome: () => (welcomed = true) });

  assert.deepEqual(hello, {
    type: 'hello',
    protocolVersion: PROTOCOL_VERSION,
    gatewayInstanceId: 'instance-from-host',
    token: 'token-from-host',
    nodeVersion: process.version,
    capabilities: { agentProviders: [] },
  });
  assert.equal(welcomed, true);
  assert.deepEqual(outcome, { kind: 'hostGone', afterWelcome: true });
});

test('reports the rejection reason and does not treat it as connected', async () => {
  let welcomed = false;
  const config = await fakeHost((_, socket) => send(socket, { type: 'rejected', reason: { kind: 'authFailed' } }));

  const outcome = await runControlChannel(config, { agentProviders: [] }, { onWelcome: () => (welcomed = true) });

  assert.deepEqual(outcome, { kind: 'rejected', reason: { kind: 'authFailed' } });
  assert.equal(welcomed, false);
});

test('control config names every missing variable', () => {
  assert.throws(() => readControlConfig({ DURIO_CONTROL_SOCKET: '/x' }), /DURIO_CONTROL_TOKEN, DURIO_GATEWAY_INSTANCE/);
});

const welcome = { type: 'welcome', protocolVersion: PROTOCOL_VERSION, gatewayInstanceId: 'instance-from-host' };
const startRun: Extract<HostFrame, { type: 'startRun' }> = {
  type: 'startRun',
  runId: 'run-1',
  provider: 'pi-sdk',
  workspaceRoot: '/tmp',
  providerStateDir: '/tmp/providers.noindex/pi-sdk/ws-1',
  input: 'hello',
  context: {
    instructions: [{ path: 'AGENTS.md', content: 'rules' }],
    projectFacts: 'facts',
    history: [{ prompt: 'earlier', reply: null }],
  },
  model: {
    id: 'fake-model',
    api: 'openai-responses',
    baseUrl: 'http://127.0.0.1:1/runs/run-1/v1',
    relayToken: 't',
    limits: { contextWindow: 128000, maxOutputTokens: 16384, reasoning: false },
  },
  toolOutputToken: 'r',
};

test('host frames that break the protocol end the channel with an explicit error, never as connected', async () => {
  const cases: [string, string][] = [
    ['welcome without protocol version', JSON.stringify({ type: 'welcome', gatewayInstanceId: 'instance-from-host' })],
    ['welcome for another instance', JSON.stringify({ ...welcome, gatewayInstanceId: 'someone-else' })],
    ['welcome with incompatible version', JSON.stringify({ ...welcome, protocolVersion: PROTOCOL_VERSION + 1 })],
    [
      'welcome whose version cannot be converted to text',
      '{"type":"welcome","protocolVersion":{"toString":null},"gatewayInstanceId":"instance-from-host"}',
    ],
    ['unknown frame type', JSON.stringify({ type: 'surprise' })],
    ['not JSON', '{oops'],
    ['JSON that is not a frame', '42'],
    ['rejection with unknown reason', JSON.stringify({ type: 'rejected', reason: { kind: 'meteor' } })],
    ['rejection reason missing fields', JSON.stringify({ type: 'rejected', reason: { kind: 'malformedHello' } })],
    ['a run command before the handshake', JSON.stringify(startRun)],
  ];
  for (const [name, line] of cases) {
    let welcomed = false;
    const config = await fakeHost((_, socket) => {
      sendRaw(socket, line);
      setTimeout(() => socket.end(), 200);
    });

    const outcome = await runControlChannel(config, { agentProviders: [] }, { onWelcome: () => (welcomed = true) });

    assert.equal(outcome.kind, 'protocolError', name);
    assert.equal(welcomed, false, name);
  }
});

test('a second welcome after the handshake is a protocol error, not silently ignored', async () => {
  const config = await fakeHost((_, socket) => {
    sendRaw(socket, JSON.stringify(welcome));
    sendRaw(socket, JSON.stringify(welcome));
    setTimeout(() => socket.end(), 200);
  });

  const outcome = await runControlChannel(config, { agentProviders: [] }, {});

  assert.equal(outcome.kind, 'protocolError');
});

test('after the handshake run commands reach the handler and its events reach the host', async () => {
  const received: unknown[] = [];
  const config = await fakeHost((_, socket) => {
    createInterface({ input: socket }).on('line', (line) => received.push(JSON.parse(line)));
    sendRaw(socket, JSON.stringify(welcome));
    sendRaw(socket, JSON.stringify(startRun));
    sendRaw(socket, JSON.stringify({ type: 'pauseRun', runId: 'run-1', pauseId: 'p-1', epoch: 1 }));
    sendRaw(
      socket,
      JSON.stringify({ type: 'resumeRun', runId: 'run-1', pauseId: 'p-1', nextEpoch: 2, replanNote: 'files changed' }),
    );
    sendRaw(
      socket,
      JSON.stringify({
        type: 'followUp',
        runId: 'run-1',
        followupId: 'fu-1',
        turnId: 'turn-2',
        input: 'also check docs',
        attachments: [{ path: 'README.md', content: 'hi', sha256: 'a'.repeat(64) }],
        rules: [{ path: '.durio/rules/docs.md', triggerPath: 'README.md', content: 'Be clear' }],
      }),
    );
    sendRaw(socket, JSON.stringify({ type: 'abortRun', runId: 'run-1', reason: 'trace gap' }));
    sendRaw(socket, JSON.stringify({ type: 'runEventsAcked', runId: 'run-1', seq: 1 }));
    sendRaw(socket, JSON.stringify({ type: 'ping', seq: 7, sentMonotonicMs: 1234, connectionEpoch: 2 }));
    sendRaw(socket, JSON.stringify({ type: 'powerState', state: 'sleeping', powerEpoch: 1 }));
    sendRaw(socket, JSON.stringify({ type: 'powerState', state: 'awake', powerEpoch: 2 }));
    setTimeout(() => socket.end(), 200);
  });
  const commands: HostFrame[] = [];

  const outcome = await runControlChannel(
    config,
    { agentProviders: [] },
    {
      onCommand: (command, send) => {
        commands.push(command);
        if (command.type === 'startRun')
          send({ type: 'runEvent', runId: command.runId, seq: 1, event: { type: 'started' } });
      },
    },
  );

  assert.deepEqual(outcome, { kind: 'hostGone', afterWelcome: true });
  assert.deepEqual(commands, [
    startRun,
    { type: 'pauseRun', runId: 'run-1', pauseId: 'p-1', epoch: 1 },
    { type: 'resumeRun', runId: 'run-1', pauseId: 'p-1', nextEpoch: 2, replanNote: 'files changed' },
    {
      type: 'followUp',
      runId: 'run-1',
      followupId: 'fu-1',
      turnId: 'turn-2',
      input: 'also check docs',
      attachments: [{ path: 'README.md', content: 'hi', sha256: 'a'.repeat(64) }],
      rules: [{ path: '.durio/rules/docs.md', triggerPath: 'README.md', content: 'Be clear' }],
    },
    { type: 'abortRun', runId: 'run-1', reason: 'trace gap' },
    { type: 'runEventsAcked', runId: 'run-1', seq: 1 },
    { type: 'ping', seq: 7, sentMonotonicMs: 1234, connectionEpoch: 2 },
    { type: 'powerState', state: 'sleeping', powerEpoch: 1 },
    { type: 'powerState', state: 'awake', powerEpoch: 2 },
  ]);
  assert.deepEqual(received, [{ type: 'runEvent', runId: 'run-1', seq: 1, event: { type: 'started' } }]);
});

test('run commands missing fields are protocol errors', async () => {
  for (const bad of [
    { ...startRun, model: { ...startRun.model, relayToken: undefined } },
    { ...startRun, model: { ...startRun.model, limits: undefined } },
    { ...startRun, model: { ...startRun.model, limits: { ...startRun.model.limits, contextWindow: '128000' } } },
    { ...startRun, model: { ...startRun.model, limits: { ...startRun.model.limits, maxOutputTokens: -1 } } },
    { ...startRun, model: { ...startRun.model, limits: { ...startRun.model.limits, reasoning: 'off' } } },
    { ...startRun, input: 7 },
    { ...startRun, providerStateDir: undefined },
    { ...startRun, providerStateDir: '' },
    { ...startRun, providerStateDir: '   ' },
    { ...startRun, toolOutputToken: undefined },
    { ...startRun, context: undefined },
    { ...startRun, context: { instructions: [{ path: 'AGENTS.md' }], projectFacts: null, history: [] } },
    { ...startRun, context: { instructions: [], projectFacts: 7, history: [] } },
    { ...startRun, context: { instructions: [], projectFacts: null, history: [{ prompt: 'p', reply: 7 }] } },
    { ...startRun, context: { instructions: [], projectFacts: null, history: [{ prompt: 7, reply: null }] } },
    { ...startRun, context: { instructions: [], projectFacts: null, history: {} } },
    { type: 'abortRun', runId: 'run-1' },
    { type: 'pauseRun', runId: 'run-1', pauseId: 'p-1' },
    { type: 'pauseRun', runId: 'run-1', pauseId: 'p-1', epoch: -1 },
    { type: 'pauseRun', runId: 'run-1', pauseId: 'p-1', epoch: 1.5 },
    { type: 'pauseRun', runId: 'run-1', epoch: 1 },
    { type: 'resumeRun', runId: 'run-1', pauseId: 'p-1' },
    { type: 'resumeRun', runId: 'run-1', pauseId: 'p-1', nextEpoch: -1 },
    { type: 'resumeRun', runId: 'run-1', pauseId: 'p-1', nextEpoch: 2, replanNote: 42 },
    { type: 'followUp', runId: 'run-1', followupId: 'fu-1', turnId: 't-2', input: '   ', attachments: [], rules: [] },
    { type: 'followUp', runId: 'run-1', followupId: 'fu-1', input: 'hi', attachments: [], rules: [] },
    { type: 'followUp', runId: 'run-1', followupId: 'fu-1', turnId: 't-2', input: 'hi', rules: [] },
    { type: 'followUp', runId: 'run-1', followupId: 'fu-1', turnId: 't-2', input: 'hi', attachments: [] },
    {
      type: 'followUp',
      runId: 'run-1',
      followupId: 'fu-1',
      turnId: 't-2',
      input: 'hi',
      attachments: [{ path: 'a.txt', content: 'x' }],
      rules: [],
    },
    {
      type: 'followUp',
      runId: 'run-1',
      followupId: 'fu-1',
      turnId: 't-2',
      input: 'hi',
      attachments: [],
      rules: [{ path: '.durio/rules/a.md', content: 'missing triggerPath' }],
    },
    { type: 'runEventsAcked', runId: 'run-1' },
    { type: 'runEventsAcked', runId: 'run-1', seq: -1 },
    { type: 'runEventsAcked', runId: 'run-1', seq: 1.5 },
    { type: 'runEventsAcked', seq: 1 },
    { type: 'ping', seq: -1, sentMonotonicMs: 10, connectionEpoch: 1 },
    { type: 'ping', seq: 1, sentMonotonicMs: 1.5, connectionEpoch: 1 },
    { type: 'ping', seq: 1, sentMonotonicMs: 10 },
    { type: 'powerState', state: 'hibernating', powerEpoch: 1 },
    { type: 'powerState', state: 'sleeping', powerEpoch: -1 },
    { type: 'powerState', state: 'awake', powerEpoch: 1.2 },
  ]) {
    const config = await fakeHost((_, socket) => {
      sendRaw(socket, JSON.stringify(welcome));
      sendRaw(socket, JSON.stringify(bad));
      setTimeout(() => socket.end(), 200);
    });
    let handled = false;

    const outcome = await runControlChannel(config, { agentProviders: [] }, { onCommand: () => (handled = true) });

    assert.equal(outcome.kind, 'protocolError', JSON.stringify(bad));
    assert.equal(handled, false);
  }
});

test('a tool result from the host is accepted only with its run, call and a complete result of a known kind', () => {
  const finished = (result: unknown, extra: Record<string, unknown> = {}) =>
    JSON.stringify({ type: 'toolExecFinished', runId: 'run-1', callId: 'call_1|fc_1', result, ...extra });
  const parse = (line: string) => parseHostFrame(line, 'gateway-1', 'connected');

  for (const result of [
    { kind: 'exited', exitCode: 3, output: { blobId: 'b'.repeat(64), byteLen: 4 } },
    {
      kind: 'exited',
      exitCode: 0,
      output: { blobId: 'b'.repeat(64), byteLen: 4 },
      ruleInjection: {
        rules: [{ path: '.durio/rules/api.md', triggerPath: 'src/api/users.ts', content: 'Always validate' }],
      },
    },
    {
      kind: 'exited',
      exitCode: 0,
      output: { blobId: 'b'.repeat(64), byteLen: 0 },
      ruleInjection: { rules: [] },
    },
    { kind: 'failed', detail: 'supervisor unavailable' },
  ]) {
    assert.deepEqual(parse(finished(result)), { ok: true, frame: JSON.parse(finished(result)) });
  }
  const refused: [string, string][] = [
    [
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0 } }, { callId: 7 }),
      'toolExecFinished 缺少字段',
    ],
    [
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0 } }, { runId: undefined }),
      'toolExecFinished 缺少字段',
    ],
    [finished('exited'), '工具结果的类型未知'],
    [finished({ kind: 'succeeded', output: '' }), '工具结果的类型未知'],
    [finished({ kind: 'exited', exitCode: 1.5, output: { blobId: 'b', byteLen: 0 } }), '工具结果缺少字段'],
    [finished({ kind: 'exited', exitCode: 0 }), '工具结果缺少字段'],
    [finished({ kind: 'exited', exitCode: 0, output: 'inline output' }), '工具结果缺少字段'],
    [finished({ kind: 'exited', exitCode: 0, output: { blobId: 7, byteLen: 0 } }), '工具结果缺少字段'],
    [finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0.5 } }), '工具结果缺少字段'],
    [finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: -1 } }), '工具结果缺少字段'],
    [
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: Number.MAX_SAFE_INTEGER + 1 } }),
      '工具结果缺少字段',
    ],
    [
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0 }, ruleInjection: 'bad' }),
      '工具结果缺少字段',
    ],
    [
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0 }, ruleInjection: { rules: 'nope' } }),
      '工具结果缺少字段',
    ],
    [
      finished({
        kind: 'exited',
        exitCode: 0,
        output: { blobId: 'b', byteLen: 0 },
        ruleInjection: { rules: [{ path: '.durio/rules/a.md', triggerPath: 'src/a.ts' }] },
      }),
      '工具结果缺少字段',
    ],
    [finished({ kind: 'cancelled', output: '' }), '工具结果的类型未知'],
    [finished({ kind: 'failed', detail: 1 }), '工具结果缺少字段'],
  ];
  for (const [line, error] of refused) {
    assert.deepEqual(parse(line), { ok: false, error }, line);
  }
  assert.deepEqual(
    parseHostFrame(
      JSON.stringify({ type: 'pauseRun', runId: 'run-1', pauseId: 'p-1', epoch: 1 }),
      'gateway-1',
      'handshake',
    ),
    {
      ok: false,
      error: 'handshake 阶段不应收到 pauseRun',
    },
  );
  assert.deepEqual(
    parseHostFrame(
      JSON.stringify({ type: 'resumeRun', runId: 'run-1', pauseId: 'p-1', nextEpoch: 2 }),
      'gateway-1',
      'handshake',
    ),
    {
      ok: false,
      error: 'handshake 阶段不应收到 resumeRun',
    },
  );
  assert.deepEqual(
    parseHostFrame(
      JSON.stringify({ type: 'ping', seq: 1, sentMonotonicMs: 0, connectionEpoch: 1 }),
      'gateway-1',
      'handshake',
    ),
    {
      ok: false,
      error: 'handshake 阶段不应收到 ping',
    },
  );
  assert.deepEqual(
    parseHostFrame(JSON.stringify({ type: 'powerState', state: 'sleeping', powerEpoch: 1 }), 'gateway-1', 'handshake'),
    {
      ok: false,
      error: 'handshake 阶段不应收到 powerState',
    },
  );
  assert.deepEqual(
    parseHostFrame(
      finished({ kind: 'exited', exitCode: 0, output: { blobId: 'b', byteLen: 0 } }),
      'gateway-1',
      'handshake',
    ),
    {
      ok: false,
      error: 'handshake 阶段不应收到 toolExecFinished',
    },
  );
});

test('pre-connect socket failure rejects, while post-connect EPIPE resolves cleanly as hostGone', async () => {
  await assert.rejects(
    runControlChannel(
      { socketPath: '/nonexistent/durio-control.sock', token: 't', instanceId: 'i' },
      { agentProviders: [] },
      {},
    ),
    /ENOENT/,
  );

  // Trigger a real post-connect EPIPE: host welcomes, then abruptly destroys its socket while Gateway writes a burst.
  let hostSocket: Socket | undefined;
  const config = await fakeHost((_, socket) => {
    hostSocket = socket;
    sendRaw(socket, JSON.stringify(welcome));
    sendRaw(socket, JSON.stringify(startRun));
  });

  const outcome = await runControlChannel(
    config,
    { agentProviders: [] },
    {
      onCommand: (command, sendEvent) => {
        if (command.type !== 'startRun') return;
        hostSocket!.destroy();
        const payload = 'x'.repeat(64 * 1024);
        for (let seq = 1; seq <= 8; seq++) {
          sendEvent({
            type: 'runEvent',
            runId: command.runId,
            seq,
            event: { type: 'output', delta: payload },
          });
        }
      },
    },
  );

  assert.deepEqual(outcome, { kind: 'hostGone', afterWelcome: true });
});

test('control frames exceeding maxFrameBytes are rejected immediately, even without a trailing newline', async () => {
  const openSockets: Socket[] = [];
  const config = await fakeHost((_, socket) => {
    openSockets.push(socket);
    sendRaw(socket, JSON.stringify(welcome));
    // Stream an unterminated line exceeding maxFrameBytes and keep socket open.
    socket.write(`{"type":"abortRun","runId":"r","reason":"${'a'.repeat(400)}`);
  });

  try {
    const deadline = new Promise<never>((_, reject) =>
      setTimeout(() => reject(new Error('oversized control frame hung waiting for newline')), 300),
    );
    const outcome = await Promise.race([
      runControlChannel(config, { agentProviders: [] }, {}, { maxFrameBytes: 256 }),
      deadline,
    ]);
    assert.equal(outcome.kind, 'protocolError');
    if (outcome.kind === 'protocolError') assert.match(outcome.detail, /长度上限/);
  } finally {
    for (const s of openSockets) s.destroy();
  }

  // A valid frame within the limit still passes cleanly.
  const validConfig = await fakeHost((_, socket) => {
    sendRaw(socket, JSON.stringify(welcome));
    sendRaw(socket, JSON.stringify({ type: 'abortRun', runId: 'r', reason: 'ok' }));
    setTimeout(() => socket.end(), 20);
  });
  const commands: HostFrame[] = [];
  const okOutcome = await runControlChannel(
    validConfig,
    { agentProviders: [] },
    { onCommand: (c) => commands.push(c) },
    { maxFrameBytes: 256 },
  );
  assert.deepEqual(okOutcome, { kind: 'hostGone', afterWelcome: true });
  assert.deepEqual(commands, [{ type: 'abortRun', runId: 'r', reason: 'ok' }]);
});
