import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunDetail, RunSummary } from '@durio/protocol';
import { createRunDetailController, type RunDetailState } from './runDetailController.ts';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function makeDetail(id: string): RunDetail {
  const run: RunSummary = {
    id,
    taskId: `t-${id}`,
    sessionId: `s-${id}`,
    turnId: `u-${id}`,
    turnSeq: 1,
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    workspaceRoot: '/work/a',
    workspaceLabel: 'a',
    workspaceRemoved: false,
    input: 'hi',
    status: { state: 'completed' },
    output: 'ok',
    traceGap: null,
    acceptedAt: 1000,
    endedAt: 2000,
    modelRequestCount: 1,
    pause: null,
    stopRequest: null,
    unsettledProcesses: 0,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
  };
  return {
    run,
    binding: {
      agentProvider: 'pi',
      sdkPackage: 'pi',
      sdkVersion: '1',
      adapterVersion: '1',
      modelService: 's',
      modelId: 'm',
      protocol: 'openaiResponses',
      modelSource: null,
      upstreamBaseUrl: 'https://example.invalid',
      credentialSource: null,
      parameters: null,
      relayEndpoint: 'http://127.0.0.1:1',
      serviceId: 1,
    },
    modelRequests: [],
    toolCalls: [],
    changeBatches: [],
    turn: { id: run.turnId, gateChoice: null, context: null },
    approvals: [],
    controls: [],
    followups: [],
  };
}

test('fetches run_detail only for active runId, clears immediately on undefined (+ 新会话/project switch), and drops stale results & errors', async () => {
  const calls: string[] = [];
  const slowR1 = deferred<RunDetail | null>();
  const failR2 = deferred<RunDetail | null>();
  const fastR3 = deferred<RunDetail | null>();
  const states: RunDetailState[] = [];

  const controller = createRunDetailController(
    (runId) => {
      calls.push(runId);
      if (runId === 'r1') return slowR1.promise;
      if (runId === 'r2') return failR2.promise;
      return fastR3.promise;
    },
    (s) => states.push(s),
  );

  // Undefined runId issues zero IPC calls.
  await controller.sync(undefined);
  assert.deepEqual(calls, []);

  // Start loading r1, verify loading=true while pending, then enter + 新会话 (undefined) -> clears and drops late r1.
  const p1 = controller.sync('r1');
  assert.equal(states.at(-1)!.loading, true);
  assert.equal(states.at(-1)!.runId, 'r1');
  await controller.sync(undefined);
  assert.equal(states.at(-1)!.runId, undefined);
  assert.equal(states.at(-1)!.detail, undefined);
  assert.equal(states.at(-1)!.loading, false);

  slowR1.resolve(makeDetail('r1'));
  await p1;
  assert.equal(states.at(-1)!.detail, undefined, 'late r1 detail must not leak into blank composer');

  // Start r2 (will fail), switch to r3 (succeeds) -> late r2 error must not overwrite r3.
  const p2 = controller.sync('r2');
  const p3 = controller.sync('r3');
  fastR3.resolve(makeDetail('r3'));
  await p3;
  assert.equal(states.at(-1)!.detail?.run.id, 'r3');
  assert.equal(states.at(-1)!.loading, false);
  assert.equal(states.at(-1)!.error, undefined);

  // Refreshing the same active runId preserves existing detail while in flight (no flicker).
  const refreshR3 = controller.sync('r3');
  assert.equal(states.at(-1)!.detail?.run.id, 'r3');
  await refreshR3;

  failR2.reject(new Error('r2 db error'));
  await p2;
  assert.equal(states.at(-1)!.detail?.run.id, 'r3');
  assert.equal(states.at(-1)!.error, undefined, 'late r2 error must not overwrite r3');
  assert.deepEqual(calls, ['r1', 'r2', 'r3', 'r3']);
});

test('surfaces current run detail error and suppresses emissions after cancel', async () => {
  const states: RunDetailState[] = [];
  const slow = deferred<RunDetail | null>();
  let call = 0;

  const controller = createRunDetailController(
    () => {
      call += 1;
      if (call === 1) return Promise.reject(new Error('detail read failed'));
      return slow.promise;
    },
    (s) => states.push(s),
  );

  await controller.sync('r-err');
  assert.equal(states.at(-1)!.detail, undefined);
  assert.equal(states.at(-1)!.loading, false);
  assert.match(states.at(-1)!.error ?? '', /detail read failed/);

  const pending = controller.sync('r-cancel');
  const countBeforeCancel = states.length;
  controller.cancel();
  slow.resolve(makeDetail('r-cancel'));
  await pending;
  assert.equal(states.length, countBeforeCancel);
});
