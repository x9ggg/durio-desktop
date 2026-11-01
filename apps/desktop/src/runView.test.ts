import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { AttemptView, RunSummary, Usage } from '@durio/protocol';
import { attemptLabel, describeRun, latestOnly, prettyBody, runOutput, traceState, usageRows } from './runView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  input: 'hi',
  status: { state: 'completed' },
  output: 'reply',
  traceGap: null,
  acceptedAt: 1,
  endedAt: 2,
  modelRequestCount: 1,
  ...over,
});

const noUsage: Usage = {
  raw: null,
  source: null,
  inputTokens: null,
  cachedInputTokens: null,
  outputTokens: null,
  reasoningTokens: null,
  totalTokens: null,
};

const attempt = (over: Partial<AttemptView> = {}): AttemptView => ({
  id: 'a1',
  attemptNo: 1,
  method: 'POST',
  path: '/responses',
  state: 'completed',
  recordedAt: 1,
  sentAt: 1,
  httpStatus: 200,
  endedAt: 2,
  usage: noUsage,
  error: null,
  hasResponseRecord: true,
  ...over,
});

test('run status names the stage and detail that the host recorded', () => {
  assert.equal(describeRun({ state: 'accepted' }).label, '已接受');
  assert.equal(describeRun({ state: 'running' }).tone, 'active');
  assert.deepEqual(describeRun({ state: 'completed' }), { tone: 'ok', label: '已完成', detail: '' });
  assert.deepEqual(describeRun({ state: 'failed', stage: 'model', detail: 'HTTP 500' }), {
    tone: 'err',
    label: '失败 · 模型调用',
    detail: 'HTTP 500',
  });
  assert.equal(describeRun({ state: 'failed', stage: 'gateway', detail: 'x' }).label, '失败 · Gateway 断开');
  assert.equal(describeRun({ state: 'aborted', detail: 'stop' }).label, '已中止');
});

test('usage shows missing fields as not returned, never as zero', () => {
  const missing = usageRows(noUsage);
  assert.equal(missing.source, '服务商未返回 usage');
  assert.ok(missing.rows.every(([, value]) => value === '未返回'));

  const reported = usageRows({ ...noUsage, source: 'response.completed', inputTokens: 5, outputTokens: 0 });
  assert.equal(reported.source, '来源：response.completed（最终事件）');
  assert.deepEqual(reported.rows.slice(0, 3), [
    ['输入', '5'],
    ['其中缓存', '未返回'],
    ['输出', '0'],
  ]);
});

test('trace state reports gaps and unfinished records instead of claiming completeness', () => {
  assert.match(traceState(run({ traceGap: '请求记录保存失败' }), []), /^记录缺口：请求记录保存失败/);
  assert.equal(traceState(run({ status: { state: 'running' } }), [attempt({ state: 'inFlight' })]), '记录中');
  assert.equal(traceState(run(), [attempt()]), '已记录 1 次模型调用');
  assert.equal(traceState(run({ modelRequestCount: 0 }), []), '没有模型调用记录');
});

test('attempt labels carry the HTTP status and failure', () => {
  assert.equal(attemptLabel(attempt()), '完成 · HTTP 200');
  assert.equal(attemptLabel(attempt({ state: 'httpError', httpStatus: 500 })), 'HTTP 错误 · HTTP 500');
  assert.equal(attemptLabel(attempt({ state: 'streamInterrupted' })), '响应流中断 · HTTP 200');
  assert.equal(attemptLabel(attempt({ state: 'upstreamUnreachable', httpStatus: null })), '无法连接上游');
});

test('output: live text while running, the stored output once the run has ended', () => {
  assert.equal(runOutput(run({ status: { state: 'running' }, output: null }), 'partial'), 'partial');
  assert.equal(runOutput(run({ output: 'stored' }), 'stale live text'), 'stored');
  assert.equal(runOutput(run({ status: { state: 'failed', stage: 'model', detail: 'x' }, output: null }), 'x'), '');
});

test('request bodies are shown as formatted JSON when they are JSON', () => {
  assert.equal(prettyBody('{"a":1}'), '{\n  "a": 1\n}');
  assert.equal(prettyBody('not json'), 'not json');
});

test('only the latest of overlapping reads is applied', async () => {
  const applied: string[] = [];
  const read = latestOnly<string>();
  let releaseFirst!: (v: string) => void;
  const first = read(
    () => new Promise((r) => (releaseFirst = r)),
    (v) => applied.push(v),
  );
  const second = read(
    () => Promise.resolve('new'),
    (v) => applied.push(v),
  );
  await second;
  releaseFirst('old');
  await first;
  assert.deepEqual(applied, ['new']);
});
