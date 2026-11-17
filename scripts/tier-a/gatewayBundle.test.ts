import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { buildGateway } from './gatewayBundle.ts';
import { startFakeModel } from '../fake-upstream/fake-model.mjs';

test('a failed Gateway compilation reports the compiler error and discards the partial resource directory', async () => {
  const work = mkdtempSync('/private/tmp/durio-failed-bundle-');
  try {
    const entry = join(work, 'broken.ts');
    const output = join(work, 'partial bundle');
    writeFileSync(entry, 'export const broken = ;');
    await assert.rejects(() => buildGateway(output, entry), /Build failed/);
    assert.equal(existsSync(output), false, 'a failed compilation must not leave a candidate directory');
    assert.equal(readFileSync(entry, 'utf8'), 'export const broken = ;');
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test('a relocated production Gateway reports the actual adapter and Pi SDK versions', { timeout: 30000 }, async () => {
  const work = mkdtempSync('/private/tmp/durio-bundle-');
  const server = createServer();
  const fake = await startFakeModel({ upstreamKey: 'synthetic-relay-token' });
  let child: ReturnType<typeof spawn> | undefined;
  try {
    const out = join(work, 'relocated app/Resources/durio');
    mkdirSync(join(work, 'isolated-home'), { recursive: true });
    await buildGateway(out);
    const socketPath = join(work, 'control.sock');
    let completed: unknown;
    const hello = new Promise<unknown>((accept) =>
      server.once('connection', (socket) => {
        const send = (frame: unknown) => socket.write(`${JSON.stringify(frame)}\n`);
        createInterface({ input: socket }).on('line', (line) => {
          const frame = JSON.parse(line);
          if (frame.type === 'hello') {
            accept(frame);
            send({ type: 'welcome', protocolVersion: 12, gatewayInstanceId: 'bundled-gateway' });
            send({
              type: 'startRun',
              runId: 'synthetic-bundle-run',
              provider: 'pi-sdk',
              workspaceRoot: join(work, 'isolated-home'),
              input: 'hello bundled pi',
              context: { instructions: [], projectFacts: null, history: [] },
              model: {
                id: 'fake-model',
                api: 'openai-responses',
                baseUrl: `http://127.0.0.1:${fake.port}/v1`,
                relayToken: 'synthetic-relay-token',
                limits: { contextWindow: 128000, maxOutputTokens: 16384, reasoning: false },
              },
              toolOutputToken: 'synthetic-unused-output-token',
            });
          } else if (frame.type === 'runEvent') {
            send({ type: 'runEventsAcked', runId: frame.runId, seq: frame.seq });
            if (frame.event.type === 'finished') {
              completed = frame.event.outcome;
              socket.end();
            }
          }
        });
      }),
    );
    server.listen(socketPath);
    await once(server, 'listening');
    child = spawn(process.execPath, [join(out, 'gateway/dist/main.mjs')], {
      cwd: work,
      env: {
        PATH: '/usr/bin:/bin',
        HOME: join(work, 'isolated-home'),
        DURIO_CONTROL_SOCKET: socketPath,
        DURIO_CONTROL_TOKEN: 'synthetic-token',
        DURIO_GATEWAY_INSTANCE: 'bundled-gateway',
      },
      stdio: ['ignore', 'ignore', 'pipe'],
    });
    let stderr = '';
    child.stderr!.on('data', (chunk) => (stderr += chunk));
    const ended = once(child, 'exit');
    const frame = await Promise.race([
      hello,
      ended.then(([code]) => {
        throw new Error(`bundle exited ${code} before handshake: ${stderr}`);
      }),
    ]);
    assert.deepEqual(frame, {
      type: 'hello',
      protocolVersion: 12,
      gatewayInstanceId: 'bundled-gateway',
      token: 'synthetic-token',
      nodeVersion: process.version,
      capabilities: {
        agentProviders: [
          { id: 'pi-sdk', sdkPackage: '@earendil-works/pi-coding-agent', sdkVersion: '1.4.0', adapterVersion: '0.1.0' },
        ],
      },
    });
    assert.equal((await ended)[0], 0, stderr);
    assert.deepEqual(completed, { kind: 'completed', text: 'SYNTHETIC_MODEL_REPLY' });
    assert.equal(fake.state.requests.length, 1, 'no telemetry, retry, warm-up or side request');
    const request = JSON.parse(fake.state.requests[0]!.body);
    assert.deepEqual(
      request.tools.map((tool: { name: string }) => tool.name),
      ['bash', 'read', 'write', 'edit', 'ls', 'grep', 'find', 'dev_server'],
    );
    assert.deepEqual(
      readdirSync(join(work, 'isolated-home')),
      [],
      'the bundled SDK must not load or create user configuration',
    );
    const manifest = JSON.parse(readFileSync(join(out, 'gateway-build.json'), 'utf8'));
    assert.equal(manifest.format, 'esm');
    assert.ok(
      manifest.files.some((file: { path: string }) => file.path === 'frameworks/durio/pi-tui/darwin-platform.node'),
    );
  } finally {
    child?.kill();
    server.close();
    await fake.close();
    rmSync(work, { recursive: true, force: true });
  }
});
