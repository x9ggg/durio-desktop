import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunControlAnswer, RunControlView, RunSummary } from '@durio/protocol';
import { controlAnswerLine, controlButtons, controlHistory, controlRequest, pauseLine } from './pauseView.ts';
import { runRow } from './runView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  projectId: 'p1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  input: 'hi',
  status: { state: 'running' },
  output: null,
  traceGap: null,
  acceptedAt: 1,
  endedAt: null,
  modelRequestCount: 1,
  pause: null,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: null,
  lastAttemptUnreachable: false,
  contentClearedAt: null,
  ...over,
});

const pausing = run({ pause: { state: 'pausing', pauseId: 'p1', requestedAt: 5 } });
const paused = run({ pause: { state: 'paused', pauseId: 'p1', requestedAt: 5, pausedAt: 9 } });

test('pausing and paused are two states, neither of them an end, a suspended process or a stopped resource', () => {
  const asked = pauseLine(pausing)!;
  const reached = pauseLine(paused)!;

  assert.equal(asked.label, '正在暂停');
  assert.match(asked.detail, /不再开启新步骤/);
  assert.match(asked.detail, /可继续边界/);
  assert.equal(reached.label, '已暂停');
  assert.match(reached.detail, /没有被挂起/);
  assert.match(reached.detail, /批准不会让它继续/);
  for (const line of [asked, reached]) {
    assert.equal(line.tone, 'active');
    assert.doesNotMatch(line.label, /完成|停止|挂起/);
  }
  assert.equal(pauseLine(run()), null);
});

test('the run row shows the pause in place of the running label and still says the run has not ended', () => {
  const row = runRow(paused, undefined, false);

  assert.equal(row.label, '已暂停');
  assert.match(row.note, /Run 尚未结束/);
  assert.equal(runRow(pausing, undefined, false).label, '正在暂停');
  assert.equal(runRow(run(), undefined, false).label, '运行中');
});

test('a run that may be paused offers pause; a paused or pausing one offers resume of that very pause', () => {
  const pause = { kind: 'pause', label: '暂停' };
  const resume = { kind: 'resume', label: '继续', pauseId: 'p1' };
  assert.deepEqual(controlButtons(run()), [pause]);
  assert.deepEqual(controlButtons(run({ status: { state: 'accepted' } })), [pause]);
  assert.deepEqual(controlButtons(pausing), [resume]);
  assert.deepEqual(controlButtons(paused), [resume]);
  for (const ended of [{ state: 'completed' }, { state: 'aborted', detail: 'x' }] as const) {
    assert.deepEqual(controlButtons(run({ status: ended })), []);
  }
});

test('pause mints a new idempotency key for each click and resume names the pause it continues', () => {
  let n = 0;
  const mint = () => `k${++n}`;
  const [pause] = controlButtons(run());
  const [resume] = controlButtons(paused);

  assert.deepEqual(controlRequest('r1', pause!, mint), {
    command: 'pause_run',
    args: { runId: 'r1', idempotencyKey: 'k1' },
  });
  assert.equal(controlRequest('r1', pause!, mint).args.idempotencyKey, 'k2');
  assert.deepEqual(controlRequest('r1', resume!, mint), {
    command: 'resume_run',
    args: { runId: 'r1', pauseId: 'p1' },
  });
});

test('the host answer to a control request is shown as it is, including a rebuild that is not started for the user', () => {
  const answer = (outcome: RunControlAnswer['outcome']): RunControlAnswer => ({ outcome, run: run() });

  assert.deepEqual(controlAnswerLine('pause', answer({ kind: 'applied' })), {
    tone: 'ok',
    text: '暂停已受理：不再开启新步骤',
  });
  assert.deepEqual(controlAnswerLine('resume', answer({ kind: 'applied' })), {
    tone: 'ok',
    text: '已继续：核对通过，原 Run 继续推进',
  });
  assert.equal(controlAnswerLine('resume', answer({ kind: 'repeated' })).text, '同一请求此前已生效，本次不再生效');
  assert.deepEqual(controlAnswerLine('resume', answer({ kind: 'refused', detail: '工具链不一致' })), {
    tone: 'err',
    text: '未生效：工具链不一致',
  });
  const rebuild = controlAnswerLine('resume', answer({ kind: 'needsRebuild', detail: 'Run 已结束' }));
  assert.equal(rebuild.tone, 'err');
  assert.match(rebuild.text, /Run 已结束/);
  assert.match(rebuild.text, /不会自动创建/);
});

test('every control request is listed in order with what became of it', () => {
  const control = (over: Partial<RunControlView>): RunControlView => ({
    kind: 'pause',
    pauseId: 'p1',
    requestedAt: 0,
    outcome: { kind: 'applied' },
    ...over,
  });

  assert.deepEqual(
    controlHistory([
      control({}),
      control({ outcome: { kind: 'repeated' } }),
      control({ kind: 'resume', outcome: { kind: 'refused', detail: '目录不可用' } }),
      control({ kind: 'resume', pauseId: null, outcome: { kind: 'needsRebuild', detail: 'Run 已结束' } }),
    ]),
    [
      { tone: 'ok', text: '暂停 · 已生效' },
      { tone: 'ok', text: '暂停 · 重复，不再生效' },
      { tone: 'err', text: '继续 · 未生效：目录不可用' },
      { tone: 'err', text: '继续 · 需要重建：Run 已结束' },
    ],
  );
});
