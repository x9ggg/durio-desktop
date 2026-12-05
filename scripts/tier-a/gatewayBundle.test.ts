import { strict as assert } from 'node:assert';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { PROTOCOL_VERSION } from '../../packages/protocol/src/index.ts';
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
    const providerStateDir = join(work, 'providers.noindex/pi-sdk/synthetic-ws');
    mkdirSync(join(work, 'isolated-home'), { recursive: true });
    mkdirSync(providerStateDir, { recursive: true });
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
            send({ type: 'welcome', protocolVersion: PROTOCOL_VERSION, gatewayInstanceId: 'bundled-gateway' });
            send({
              type: 'startRun',
              runId: 'synthetic-bundle-run',
              provider: 'pi-sdk',
              workspaceRoot: join(work, 'isolated-home'),
              providerStateDir,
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
      protocolVersion: PROTOCOL_VERSION,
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
    const notices = JSON.parse(readFileSync(join(out, 'gateway/THIRD-PARTY-NOTICES.json'), 'utf8')) as {
      name: string;
      files: string[];
    }[];
    const piMcp = notices.find((entry) => entry.name === '@earendil-works/pi-mcp');
    assert.ok(piMcp, '@earendil-works/pi-mcp must be listed in THIRD-PARTY-NOTICES.json');
    assert.ok(
      piMcp.files.includes('pi-MIT.txt'),
      '@earendil-works/pi-mcp must retain its supplemental pi-MIT.txt license',
    );
    assert.ok(
      piMcp.files.includes('LICENSES/modelcontextprotocol-typescript-sdk.txt'),
      '@earendil-works/pi-mcp must collect nested LICENSES/modelcontextprotocol-typescript-sdk.txt',
    );
    assert.ok(
      existsSync(join(out, 'gateway/licenses/@earendil-works/pi-mcp/LICENSES/modelcontextprotocol-typescript-sdk.txt')),
    );
    assert.ok(existsSync(join(out, 'gateway/licenses/@earendil-works/pi-mcp/pi-MIT.txt')));
  } finally {
    child?.kill();
    server.close();
    await fake.close();
    rmSync(work, { recursive: true, force: true });
  }
});

test('Gateway bundling collects CopyrightNotice.txt, ThirdPartyNotices.txt and nested LICENSES/*.txt', async () => {
  const work = mkdtempSync('/private/tmp/durio-gateway-legal-');
  try {
    const pkgDir = join(work, 'node_modules/fixture-legal-pkg');
    mkdirSync(join(pkgDir, 'LICENSES'), { recursive: true });
    writeFileSync(
      join(pkgDir, 'package.json'),
      JSON.stringify({ name: 'fixture-legal-pkg', version: '1.2.3', license: '0BSD', main: 'index.js' }),
    );
    writeFileSync(join(pkgDir, 'index.js'), 'export const value = 42;\n');
    writeFileSync(join(pkgDir, 'CopyrightNotice.txt'), 'Copyright fixture\n');
    writeFileSync(join(pkgDir, 'ThirdPartyNotices.txt'), 'Third-party fixture\n');
    writeFileSync(join(pkgDir, 'LICENSES/vendored-sdk.txt'), 'Vendored SDK MIT\n');
    const entry = join(work, 'entry.ts');
    writeFileSync(entry, "import { value } from 'fixture-legal-pkg'; console.log(value);\n");
    const out = join(work, 'out');
    await buildGateway(out, entry);
    const notices = JSON.parse(readFileSync(join(out, 'gateway/THIRD-PARTY-NOTICES.json'), 'utf8')) as {
      name: string;
      files: string[];
    }[];
    const entryNotice = notices.find((item) => item.name === 'fixture-legal-pkg');
    assert.deepEqual(entryNotice?.files, ['CopyrightNotice.txt', 'LICENSES/vendored-sdk.txt', 'ThirdPartyNotices.txt']);
    for (const file of entryNotice!.files) {
      assert.ok(existsSync(join(out, 'gateway/licenses/fixture-legal-pkg', file)));
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test('gatewayBundle.ts --check verifies the production ESM bundle in a temporary directory and cleans up', () => {
  const work = mkdtempSync('/private/tmp/durio-gateway-check-tmp-');
  try {
    const result = spawnSync(process.execPath, [resolve('scripts/tier-a/gatewayBundle.ts'), '--check'], {
      encoding: 'utf8',
      env: { ...process.env, TMPDIR: work },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /Gateway production ESM bundle check passed/);
    assert.deepEqual(readdirSync(work), [], '--check must clean up its temporary build directory');
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});
