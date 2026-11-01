import { strict as assert } from 'node:assert';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer, type Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { afterEach, test } from 'node:test';
import { PROTOCOL_VERSION, type GatewayFrame, type HostFrame } from '@durio/protocol';
import { readControlConfig, runControlChannel, type ControlConfig } from '../src/control.ts';

const dirs: string[] = [];
afterEach(() => dirs.splice(0).forEach((d) => rmSync(d, { recursive: true, force: true })));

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

  const outcome = await runControlChannel(config, { agentProviders: [] }, () => (welcomed = true));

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

  const outcome = await runControlChannel(config, { agentProviders: [] }, () => (welcomed = true));

  assert.deepEqual(outcome, { kind: 'rejected', reason: { kind: 'authFailed' } });
  assert.equal(welcomed, false);
});

test('control config names every missing variable', () => {
  assert.throws(() => readControlConfig({ DURIO_CONTROL_SOCKET: '/x' }), /DURIO_CONTROL_TOKEN, DURIO_GATEWAY_INSTANCE/);
});

const welcome = { type: 'welcome', protocolVersion: PROTOCOL_VERSION, gatewayInstanceId: 'instance-from-host' };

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
  ];
  for (const [name, line] of cases) {
    let welcomed = false;
    const config = await fakeHost((_, socket) => {
      sendRaw(socket, line);
      setTimeout(() => socket.end(), 200);
    });

    const outcome = await runControlChannel(config, { agentProviders: [] }, () => (welcomed = true));

    assert.equal(outcome.kind, 'protocolError', name);
    assert.equal(welcomed, false, name);
  }
});

test('a frame after the handshake is a protocol error, not silently ignored', async () => {
  const config = await fakeHost((_, socket) => {
    sendRaw(socket, JSON.stringify(welcome));
    sendRaw(socket, JSON.stringify(welcome));
    setTimeout(() => socket.end(), 200);
  });

  const outcome = await runControlChannel(config, { agentProviders: [] }, () => {});

  assert.equal(outcome.kind, 'protocolError');
});
