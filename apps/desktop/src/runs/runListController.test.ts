import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunPage, RunSummary } from '@durio/protocol';
import { createRunListController, type RunListState } from './runListController.ts';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function makeRun(id: string, projectId: string, sessionId: string, turnSeq: number, acceptedAt: number): RunSummary {
  return {
    id,
    taskId: `task-${sessionId}`,
    sessionId,
    turnId: `turn-${id}`,
    turnSeq,
    projectId,
    workspaceId: `ws-${projectId}`,
    workspaceRoot: `/work/${projectId}`,
    workspaceLabel: projectId,
    workspaceRemoved: false,
    input: `输入 ${id}`,
    status: { state: 'completed' },
    output: 'ok',
    traceGap: null,
    acceptedAt,
    endedAt: acceptedAt + 100,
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
}

test('exposes hasMore strictly from RunPage.next !== null even when 100-Run page adds 0 new sessions', async () => {
  const page1: RunPage = {
    runs: Array.from({ length: 100 }, (_, i) => makeRun(`r-${200 - i}`, 'proj-a', 'sess-long', 200 - i, 2000 - i)),
    next: 100,
  };
  const page2: RunPage = {
    runs: Array.from({ length: 100 }, (_, i) => makeRun(`r-${100 - i}`, 'proj-a', 'sess-long', 100 - i, 1000 - i)),
    next: 200,
  };
  const page3: RunPage = {
    runs: [makeRun('r-older', 'proj-a', 'sess-earlier', 1, 50)],
    next: null,
  };

  const calls: Array<{ scopeKey: string; after: number | null }> = [];
  const states: RunListState[] = [];
  const controller = createRunListController(
    async (scopeKey, after) => {
      calls.push({ scopeKey, after });
      if (after === null) return page1;
      if (after === 100) return page2;
      return page3;
    },
    (s) => states.push(s),
  );

  controller.setScope('p:proj-a');
  await controller.reread();
  assert.equal(states.at(-1)!.list.runs.length, 100);
  assert.equal(states.at(-1)!.hasMore, true);
  assert.equal(states.at(-1)!.loading, false);
  assert.equal(states.at(-1)!.loadingMore, false);

  // Page 2 adds 100 runs to the same single session -> 0 new sessions, yet hasMore stays true!
  await controller.loadMore();
  assert.equal(states.at(-1)!.list.runs.length, 200);
  assert.equal(states.at(-1)!.hasMore, true);
  assert.equal(states.at(-1)!.loading, false);
  assert.equal(states.at(-1)!.loadingMore, false);
  assert.equal(states.at(-1)!.lastPageAddedSessions, 0);

  // Switching to scope B resets loaded page count back to 1 (does not re-fetch 2 pages for B).
  controller.setScope('p:proj-b');
  await controller.reread();
  const bCalls = calls.filter((c) => c.scopeKey === 'p:proj-b');
  assert.equal(bCalls.length, 1, 'switching scope must reset pages to 1');

  // Switch back to A, load 3 pages and exhaust pagination.
  controller.setScope('p:proj-a');
  await controller.reread();
  await controller.loadMore();
  await controller.loadMore();
  assert.equal(states.at(-1)!.list.runs.length, 201);
  assert.equal(states.at(-1)!.hasMore, false);
  assert.equal(states.at(-1)!.lastPageAddedSessions, 1);

  // Calling loadMore when hasMore is false is a no-op.
  const callsBeforeNoop = calls.length;
  await controller.loadMore();
  assert.equal(calls.length, callsBeforeNoop);
});

test('A -> B project switch immediately isolates state and drops late A page responses and late A errors', async () => {
  const slowPageA = deferred<RunPage>();
  const failPageA = deferred<RunPage>();
  const fastPageB = deferred<RunPage>();
  const states: RunListState[] = [];
  let aCalls = 0;

  const controller = createRunListController(
    (scopeKey) => {
      if (scopeKey === 'p:proj-a') {
        aCalls += 1;
        return aCalls === 1 ? slowPageA.promise : failPageA.promise;
      }
      return fastPageB.promise;
    },
    (s) => states.push(s),
  );

  controller.setScope('p:proj-a');
  const readA = controller.reread();

  // Switch immediately from A to B while A is still in flight.
  controller.setScope('p:proj-b');
  assert.equal(states.at(-1)!.scopeKey, 'p:proj-b');
  assert.deepEqual(states.at(-1)!.list.runs, []);
  assert.equal(states.at(-1)!.error, undefined);

  const readB = controller.reread();
  fastPageB.resolve({ runs: [makeRun('rb-1', 'proj-b', 'sess-b', 1, 500)], next: null });
  await readB;
  assert.equal(states.at(-1)!.list.runs[0]?.id, 'rb-1');

  // Late A page resolves after B loaded -> must NOT backfill into B!
  slowPageA.resolve({ runs: [makeRun('ra-late', 'proj-a', 'sess-a', 1, 900)], next: 50 });
  await readA;
  assert.equal(states.at(-1)!.scopeKey, 'p:proj-b');
  assert.deepEqual(
    states.at(-1)!.list.runs.map((r) => r.id),
    ['rb-1'],
  );
  assert.equal(states.at(-1)!.hasMore, false);

  // Now switch back to A, start a failing read, switch to B before it rejects -> late A error must NOT leak into B!
  controller.setScope('p:proj-a');
  const failingA = controller.reread();
  controller.setScope('p:proj-b');
  failPageA.reject(new Error('Project A sqlite read failed'));
  await failingA;
  assert.equal(states.at(-1)!.scopeKey, 'p:proj-b');
  assert.equal(states.at(-1)!.error, undefined, 'late Project A error must never leak into Project B');
});

test('surfaces current-scope reread/loadMore errors, ignores no-op scope calls, and suppresses emissions after cancel', async () => {
  const states: RunListState[] = [];
  let mode: 'ok' | 'failReread' | 'failMore' | 'slow' = 'ok';
  const slow = deferred<RunPage>();

  const controller = createRunListController(
    (_scope, after) => {
      if (mode === 'failReread') return Promise.reject(new Error('reread boom'));
      if (mode === 'failMore' && after !== null) return Promise.reject(new Error('loadMore boom'));
      if (mode === 'slow') return slow.promise;
      return Promise.resolve({ runs: [makeRun('r1', 'proj-a', 's1', 1, 100)], next: 10 });
    },
    (s) => states.push(s),
  );

  // Undefined scope is a safe no-op.
  await controller.reread();
  await controller.loadMore();
  assert.equal(states.length, 0);

  controller.setScope('p:proj-a');
  controller.setScope('p:proj-a'); // duplicate setScope is a no-op
  await controller.reread();
  assert.equal(states.at(-1)!.hasMore, true);

  // Current-scope loadMore failure surfaces error cleanly.
  mode = 'failMore';
  await controller.loadMore();
  assert.match(states.at(-1)!.error ?? '', /loadMore boom/);
  assert.equal(states.at(-1)!.loadingMore, false);

  // Current-scope reread failure surfaces error cleanly.
  mode = 'failReread';
  await controller.reread();
  assert.match(states.at(-1)!.error ?? '', /reread boom/);
  assert.equal(states.at(-1)!.loading, false);

  // Cancel drops in-flight resolution; loading flags accurately reflect in-flight reread and loadMore.
  mode = 'slow';
  let slowCalls = 0;
  const slowMore = deferred<RunPage>();
  const c2States: RunListState[] = [];
  const c2 = createRunListController(
    (_scope, after) => {
      slowCalls += 1;
      if (after === null) return slow.promise;
      return slowMore.promise;
    },
    (s) => c2States.push(s),
  );
  c2.setScope('p:proj-a');
  const pReread = c2.reread();
  assert.equal(c2States.at(-1)!.loading, true);
  assert.equal(c2States.at(-1)!.loadingMore, false);
  slow.resolve({ runs: [makeRun('r1', 'proj-a', 's1', 1, 100)], next: 10 });
  await pReread;
  assert.equal(c2States.at(-1)!.loading, false);

  // While loadMore is in flight, loadingMore is true and duplicate loadMore calls are ignored.
  const pMore = c2.loadMore();
  assert.equal(c2States.at(-1)!.loading, false);
  assert.equal(c2States.at(-1)!.loadingMore, true);
  await c2.loadMore();
  assert.equal(slowCalls, 2, 'concurrent loadMore while loadingMore must be ignored');

  // Cancel drops late loadMore resolution.
  const countBeforeCancel = c2States.length;
  c2.cancel();
  slowMore.resolve({ runs: [], next: null });
  await pMore;
  assert.equal(c2States.length, countBeforeCancel);
});
