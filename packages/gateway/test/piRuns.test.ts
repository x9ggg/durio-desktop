// Pi SDK adapter 直接对假上游运行真实 Pi SDK：这里核对 adapter 的帧与 Pi 的请求形状。
// 经宿主中继的完整链路在宿主的端到端测试中验证。
import { strict as assert } from 'node:assert';
import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, test } from 'node:test';
import type { GatewayFrame, HostFrame } from '@durio/protocol';
import { startFakeModel } from '../../../scripts/fake-upstream/fake-model.mjs';
import { PI_SDK_PACKAGE, createPiRuns, outcomeOf, piSdkProvider } from '../src/piRuns.ts';

const KEY = 'relay-token-standing-in-for-the-host';
const dirs: string[] = [];
afterEach(() => dirs.splice(0).forEach((d) => rmSync(d, { recursive: true, force: true })));

async function runOnce(input: string) {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const runs = createPiRuns({ home });
  const start: HostFrame = {
    type: 'startRun',
    runId: 'run-1',
    provider: 'pi-sdk',
    workspaceRoot: home,
    input,
    model: { id: 'fake-model', api: 'openai-responses', baseUrl: `http://127.0.0.1:${fake.port}/v1`, relayToken: KEY },
  };
  runs.handle(start, (frame) => frames.push(frame));
  await runs.idle();
  await fake.close();
  return { frames, requests: fake.state.requests, home };
}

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
  assert.equal((body.tools ?? []).length, 0, 'no tools are declared to the model');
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
