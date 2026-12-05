import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { HistorySearchHit, RunDetail, RunSummary } from '@durio/protocol';
import {
  createActiveProjectTracker,
  createHistoryHitResolver,
  reconcileSelectedTask,
  resolveToolCallJumpRoute,
  type HistoryJumpResolution,
} from './historyJump.ts';
import {
  clearTransientRunsInState,
  initialRunSelectionState,
  recordAcceptedRunInState,
  resolveRunSelection,
  selectPinnedRunInState,
} from './runSelection.ts';
import { projectSessionTree } from './sessionTree.ts';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    workspaceRoot: '/work/a',
    workspaceLabel: 'repo-a',
    workspaceRemoved: false,
    input: '修复登录重定向',
    status: { state: 'completed' },
    output: '已修复',
    traceGap: null,
    acceptedAt: 1000,
    endedAt: 2000,
    modelRequestCount: 1,
    stopRequest: null,
    unsettledProcesses: 0,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    pause: null,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
    ...over,
  };
}

function makeDetail(run: RunSummary): RunDetail {
  return {
    run,
    binding: {} as RunDetail['binding'],
    modelRequests: [],
    toolCalls: [],
    changeBatches: [],
    turn: { id: run.turnId, gateChoice: null, context: null } as RunDetail['turn'],
    approvals: [],
    controls: [],
    followups: [],
  };
}

function makeHit(over: Partial<HistorySearchHit> = {}): HistorySearchHit {
  return {
    entityKind: 'turnInput',
    entityId: 'turn-99',
    projectId: 'proj-b',
    projectName: 'Project B',
    projectArchived: false,
    workspaceId: 'ws-b',
    workspaceLabel: 'repo-b',
    workspaceRemoved: false,
    taskId: 'task-99',
    runId: 'run-99',
    turnId: 'turn-99',
    recordedAt: 5000,
    snippet: '命中片段',
    matches: [{ start: 0, end: 2 }],
    ...over,
  };
}

test('HistorySearchPanel hit unarchives archived project, switches project/workspace, and resolves off-page target run', async () => {
  const calls: string[] = [];
  let currentProjectId: string | undefined = 'proj-a';
  const applied: HistoryJumpResolution[] = [];
  const offPageRun = makeRun({
    id: 'run-archived-old',
    projectId: 'proj-b',
    sessionId: 'sess-old',
    taskId: 'task-old',
    workspaceId: 'ws-b',
    input: '旧分页记录',
  });

  const resolver = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async (projectId) => {
        calls.push(`unarchive:${projectId}`);
        return true;
      },
      switchProject: async (projectId) => {
        calls.push(`switch:${projectId}`);
        currentProjectId = projectId;
        return true;
      },
      selectWorkspace: async (workspaceId) => {
        calls.push(`workspace:${workspaceId}`);
        return true;
      },
      readRunDetail: async (runId) => {
        calls.push(`run_detail:${runId}`);
        return makeDetail(offPageRun);
      },
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );

  const hit = makeHit({
    projectId: 'proj-b',
    projectArchived: true,
    workspaceId: 'ws-b',
    workspaceRemoved: false,
    taskId: 'task-old',
    runId: 'run-archived-old',
  });
  const result = await resolver.open(hit);

  assert.deepEqual(calls, ['unarchive:proj-b', 'switch:proj-b', 'workspace:ws-b', 'run_detail:run-archived-old']);
  assert.equal(result.applied, true);
  assert.equal(result.projectId, 'proj-b');
  assert.equal(result.taskId, 'task-old');
  assert.equal(result.targetRun?.id, 'run-archived-old');
  assert.equal(result.targetRun?.sessionId, 'sess-old');
  assert.equal(applied.length, 1);

  // Off-page run pinned into selection state resolves activeDetailRunId & appears in session tree even when page 1 lacks it.
  const selState = selectPinnedRunInState(initialRunSelectionState(), offPageRun);
  const resolved = resolveRunSelection(selState, {
    projectId: 'proj-b',
    workspaceId: 'ws-b',
    projectWorkspaceIds: new Set(['ws-b']),
    traceScopeId: 'p:proj-b',
    loadedRuns: [makeRun({ id: 'run-page1', projectId: 'proj-b', sessionId: 'sess-page1', taskId: 'task-p1' })],
  });
  assert.equal(resolved.activeDetailRunId, 'run-archived-old');
  assert.equal(resolved.selectedSessionId, 'sess-old');
  assert.equal(resolved.selectedTaskId, 'task-old');
  assert.equal(resolved.pinnedRun?.id, 'run-archived-old');

  const tree = projectSessionTree({
    projectId: 'proj-b',
    runs: [makeRun({ id: 'run-page1', projectId: 'proj-b', sessionId: 'sess-page1', taskId: 'task-p1' })],
    hasMore: true,
    pinnedRun: resolved.pinnedRun,
  });
  assert.ok(
    tree.sessions.some((s) => s.sessionId === 'sess-old'),
    'off-page target session must be visible in session tree immediately after history jump',
  );
});

test('HistorySearchPanel hit on soft-removed workspace skips selectWorkspace and falls back to task_runs when runId is null', async () => {
  const calls: string[] = [];
  let currentProjectId: string | undefined = 'proj-a';
  const applied: HistoryJumpResolution[] = [];
  const removedRun1 = makeRun({
    id: 'run-rm-1',
    projectId: 'proj-a',
    sessionId: 'sess-rm',
    taskId: 'task-rm',
    workspaceId: 'ws-removed',
    workspaceRemoved: true,
    acceptedAt: 1000,
    turnSeq: 1,
  });
  const removedRun2 = makeRun({
    id: 'run-rm-2',
    projectId: 'proj-a',
    sessionId: 'sess-rm',
    taskId: 'task-rm',
    workspaceId: 'ws-removed',
    workspaceRemoved: true,
    acceptedAt: 2000,
    turnSeq: 2,
  });

  const resolver = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async () => true,
      switchProject: async (projectId) => {
        calls.push(`switch:${projectId}`);
        currentProjectId = projectId;
        return true;
      },
      selectWorkspace: async (workspaceId) => {
        calls.push(`workspace:${workspaceId}`);
      },
      readRunDetail: async () => null,
      readTaskRuns: async (taskId) => {
        calls.push(`task_runs:${taskId}`);
        return [removedRun1, removedRun2];
      },
    },
    (res) => applied.push(res),
  );

  const hit = makeHit({
    entityKind: 'verificationGap',
    projectId: 'proj-a',
    workspaceId: 'ws-removed',
    workspaceRemoved: true,
    taskId: 'task-rm',
    runId: null,
  });
  const result = await resolver.open(hit);

  assert.deepEqual(
    calls,
    ['task_runs:task-rm'],
    'must not call switchProject for same project or selectWorkspace for removed workspace',
  );
  assert.equal(result.applied, true);
  assert.equal(result.targetRun?.id, 'run-rm-2', 'must pick latest run of the task');
  assert.equal(result.targetRun?.workspaceRemoved, true);
  assert.equal(applied.length, 1);
});

test('HistorySearchPanel cross-project stale response isolation discards slow hit A when hit B completes first', async () => {
  const slowDetailA = deferred<RunDetail | null>();
  const fastDetailB = deferred<RunDetail | null>();
  let currentProjectId: string | undefined = 'proj-init';
  const applied: HistoryJumpResolution[] = [];

  const runA = makeRun({ id: 'run-a', projectId: 'proj-a', sessionId: 'sess-a', taskId: 'task-a' });
  const runB = makeRun({ id: 'run-b', projectId: 'proj-b', sessionId: 'sess-b', taskId: 'task-b' });

  const resolver = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async () => true,
      switchProject: async (projectId) => {
        currentProjectId = projectId;
        return true;
      },
      selectWorkspace: async () => {},
      readRunDetail: (runId) => (runId === 'run-a' ? slowDetailA.promise : fastDetailB.promise),
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );

  const pA = resolver.open(makeHit({ projectId: 'proj-a', runId: 'run-a', taskId: 'task-a' }));
  const pB = resolver.open(makeHit({ projectId: 'proj-b', runId: 'run-b', taskId: 'task-b' }));

  fastDetailB.resolve(makeDetail(runB));
  const resB = await pB;
  assert.equal(resB.applied, true);
  assert.equal(resB.targetRun?.id, 'run-b');

  slowDetailA.resolve(makeDetail(runA));
  const resA = await pA;
  assert.equal(resA.applied, false, 'stale cross-project hit A must be discarded');
  assert.deepEqual(
    applied.map((r) => r.projectId),
    ['proj-b'],
    'onApply must only fire for the latest jump (proj-b)',
  );
});

test('clearTransientRunsInState wipes pendingAccepted and pinnedRun on cleanup while preserving trace routing', () => {
  const accepted = makeRun({ id: 'run-acc', projectId: 'proj-a', input: '敏感草稿' });
  const pinned = makeRun({ id: 'run-pin', projectId: 'proj-a', input: '敏感旧记录' });
  let state = recordAcceptedRunInState(initialRunSelectionState(), accepted);
  state = selectPinnedRunInState(state, pinned);
  assert.equal(state.pendingAccepted?.id, 'run-acc');
  assert.equal(state.pinnedRun?.id, 'run-pin');

  const wiped = clearTransientRunsInState(state);
  assert.equal(wiped.pendingAccepted, null);
  assert.equal(wiped.pinnedRun, null);

  assert.equal(resolveToolCallJumpRoute('trace'), 'trace', 'stay on trace when already inspecting trace');
  assert.equal(resolveToolCallJumpRoute('workbench'), 'workbench');
  assert.equal(resolveToolCallJumpRoute('settings'), 'workbench');
  assert.equal(resolveToolCallJumpRoute('project'), 'workbench');
  assert.equal(resolveToolCallJumpRoute('history'), 'workbench');
});

test('HistorySearchPanel handles unarchive/switch refusals, erased run detail, project-only hits, and explicit cancel', async () => {
  let currentProjectId: string | undefined = 'proj-a';
  const applied: HistoryJumpResolution[] = [];

  // 1. Unarchive refused -> abort before switchProject.
  let switched = false;
  const r1 = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async () => false,
      switchProject: async () => {
        switched = true;
        return true;
      },
      selectWorkspace: async () => {},
      readRunDetail: async () => null,
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );
  assert.equal((await r1.open(makeHit({ projectId: 'proj-b', projectArchived: true }))).applied, false);
  assert.equal(switched, false);

  // 2. Switch project refused -> abort before reading run.
  let readCalled = false;
  const r2 = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async () => true,
      switchProject: async () => false,
      selectWorkspace: async () => {},
      readRunDetail: async () => {
        readCalled = true;
        return null;
      },
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );
  assert.equal((await r2.open(makeHit({ projectId: 'proj-b', projectArchived: false }))).applied, false);
  assert.equal(readCalled, false);

  // 3. Erased run (run_detail -> null) & project-only hit (runId: null, taskId: null) still apply project switch cleanly.
  const r3 = createHistoryHitResolver(
    {
      getCurrentProjectId: () => currentProjectId,
      unarchiveProject: async () => true,
      switchProject: async (pid) => {
        currentProjectId = pid;
        return true;
      },
      selectWorkspace: async () => {},
      readRunDetail: async () => null,
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );
  const erasedRes = await r3.open(makeHit({ projectId: 'proj-a', runId: 'run-erased', taskId: 'task-erased' }));
  assert.equal(erasedRes.applied, true);
  assert.equal(erasedRes.targetRun, null);
  assert.equal(erasedRes.taskId, 'task-erased');

  const projOnlyRes = await r3.open(makeHit({ projectId: 'proj-a', runId: null, taskId: null, workspaceId: null }));
  assert.equal(projOnlyRes.applied, true);
  assert.equal(projOnlyRes.targetRun, null);
  assert.equal(projOnlyRes.taskId, null);

  // 4. Explicit cancel() mid-flight suppresses applying late resolution.
  const gate = deferred<RunDetail | null>();
  const cancelledApplied: HistoryJumpResolution[] = [];
  const r4 = createHistoryHitResolver(
    {
      getCurrentProjectId: () => 'proj-a',
      unarchiveProject: async () => true,
      switchProject: async () => true,
      selectWorkspace: async () => {},
      readRunDetail: () => gate.promise,
      readTaskRuns: async () => [],
    },
    (res) => cancelledApplied.push(res),
  );
  const inflight = r4.open(makeHit({ projectId: 'proj-a', runId: 'run-slow' }));
  r4.cancel();
  gate.resolve(makeDetail(makeRun({ id: 'run-slow', projectId: 'proj-a' })));
  assert.equal((await inflight).applied, false);
  assert.equal(cancelledApplied.length, 0);

  // 5. External project switch while readRunDetail is in flight discards stale response.
  const gate2 = deferred<RunDetail | null>();
  let liveProject = 'proj-a';
  const r5 = createHistoryHitResolver(
    {
      getCurrentProjectId: () => liveProject,
      unarchiveProject: async () => true,
      switchProject: async () => true,
      selectWorkspace: async () => {},
      readRunDetail: () => gate2.promise,
      readTaskRuns: async () => [],
    },
    (res) => cancelledApplied.push(res),
  );
  const p5 = r5.open(makeHit({ projectId: 'proj-a', runId: 'run-late' }));
  liveProject = 'proj-c';
  gate2.resolve(makeDetail(makeRun({ id: 'run-late', projectId: 'proj-a' })));
  assert.equal((await p5).applied, false);
  assert.equal(cancelledApplied.length, 0);
});

test('createActiveProjectTracker preserves switched project across stale intermediate renders while still catching external switches', async () => {
  const tracker = createActiveProjectTracker('proj-a');
  const detailGate = deferred<RunDetail | null>();
  const runB = makeRun({ id: 'run-b-jump', projectId: 'proj-b', sessionId: 'sess-b', taskId: 'task-b' });
  const applied: HistoryJumpResolution[] = [];

  const resolver = createHistoryHitResolver(
    {
      getCurrentProjectId: () => tracker.current(),
      unarchiveProject: async () => true,
      switchProject: async (pid) => {
        tracker.markSwitched(pid);
        return true;
      },
      selectWorkspace: async () => {},
      readRunDetail: () => detailGate.promise,
      readTaskRuns: async () => [],
    },
    (res) => applied.push(res),
  );

  const pending = resolver.open(makeHit({ projectId: 'proj-b', runId: 'run-b-jump', taskId: 'task-b' }));
  // Wait microtasks so switchProject resolves and readRunDetail is in flight.
  await Promise.resolve();
  await Promise.resolve();
  // Intermediate re-render with unchanged prop 'proj-a' must NOT clobber tracker back to 'proj-a'.
  tracker.syncProp('proj-a');
  assert.equal(tracker.current(), 'proj-b');

  detailGate.resolve(makeDetail(runB));
  const res = await pending;
  assert.equal(res.applied, true);
  assert.equal(res.targetRun?.id, 'run-b-jump');
  assert.equal(applied.length, 1);

  // Prop catching up to 'proj-b' keeps 'proj-b'; external switch to 'proj-c' updates active project immediately.
  tracker.syncProp('proj-b');
  assert.equal(tracker.current(), 'proj-b');
  tracker.syncProp('proj-c');
  assert.equal(tracker.current(), 'proj-c');
});

test('reconcileSelectedTask preserves cross-project erased-run task override and clears on project switch or new host task', () => {
  const erasedOverride = { projectId: 'proj-b', taskId: 'task-erased' };
  // Cross-project transition arrives at proj-b with hostTaskId === null -> preserve erased override & identity.
  assert.equal(reconcileSelectedTask(erasedOverride, 'proj-b', null), erasedOverride);

  // When host later selects a concrete task in proj-b, adopt hostTaskId (and keep identity on no-op).
  const adopted = reconcileSelectedTask(erasedOverride, 'proj-b', 'task-live');
  assert.deepEqual(adopted, { projectId: 'proj-b', taskId: 'task-live' });
  assert.equal(reconcileSelectedTask(adopted, 'proj-b', 'task-live'), adopted);

  // Switching to another project with hostTaskId === null drops proj-b's task cleanly.
  const switched = reconcileSelectedTask(erasedOverride, 'proj-c', null);
  assert.deepEqual(switched, { projectId: 'proj-c', taskId: null });
  assert.equal(reconcileSelectedTask(switched, 'proj-c', null), switched);
});
