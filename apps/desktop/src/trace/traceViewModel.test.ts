import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunDetail, RunSummary } from '@durio/protocol';
import { describeTraceCleanupScope, projectTraceOverview, reconcileTraceDetail } from './traceViewModel.ts';

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'r1',
    taskId: 't1',
    sessionId: 's1',
    turnId: 'u1',
    turnSeq: 1,
    projectId: 'p1',
    workspaceId: 'w1',
    workspaceRoot: '/work/a',
    workspaceLabel: 'repo-a',
    workspaceRemoved: false,
    input: 'hello',
    status: { state: 'completed' },
    output: 'world',
    traceGap: null,
    acceptedAt: 1000,
    endedAt: 2000,
    modelRequestCount: 2,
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

test('describeTraceCleanupScope distinguishes all-workspace project scope from single-workspace filter scope', () => {
  const options = [
    { value: '', label: '全部工作目录', removed: false },
    { value: 'w1', label: 'repo-a', removed: false },
    { value: 'w2', label: 'repo-b（已移除）', removed: true },
  ];

  assert.equal(describeTraceCleanupScope(undefined, options), '未选择项目或工作目录');
  assert.equal(
    describeTraceCleanupScope({ projectId: 'p1', workspaceId: null }, options),
    '当前作用域：当前项目 · 全部工作目录',
  );
  assert.equal(
    describeTraceCleanupScope({ projectId: 'p1', workspaceId: 'w1' }, options),
    '当前作用域：工作目录 repo-a',
  );
  assert.equal(
    describeTraceCleanupScope({ projectId: 'p1', workspaceId: 'w2' }, options),
    '当前作用域：工作目录 repo-b（已移除）',
  );
  assert.equal(describeTraceCleanupScope({ projectId: null, workspaceId: 'w9' }, []), '当前作用域：工作目录 w9');
});

test('projectTraceOverview reports honest loaded-page counts and flags hasMore, cleaned runs, trace gaps, and unsettled stops', () => {
  const runs = [
    makeRun({ id: 'r1', modelRequestCount: 3 }),
    makeRun({ id: 'r2', modelRequestCount: 2, contentClearedAt: 5000 }),
    makeRun({ id: 'r3', modelRequestCount: 1, traceGap: '流中断', unsettledProcesses: 0 }),
    makeRun({ id: 'r4', modelRequestCount: 0, traceGap: null, unsettledProcesses: 2 }),
  ];

  const partial = projectTraceOverview(runs, true);
  assert.equal(partial.loadedRuns, 4);
  assert.match(partial.loadedRunsSub, /还有更早记录/);
  assert.equal(partial.modelRequests, 6);
  assert.match(partial.modelRequestsSub, /仅已加载页/);
  assert.equal(partial.cleanedRuns, 1);
  assert.equal(partial.gapsAndUnsettled, 2, 'must count gap-only and unsettled-only runs separately via OR');
  assert.match(partial.gapsSub, /缺口 1/);
  assert.match(partial.gapsSub, /未决进程 1/);

  const complete = projectTraceOverview([makeRun({ id: 'r1', modelRequestCount: 4 })], false);
  assert.equal(complete.loadedRuns, 1);
  assert.equal(complete.loadedRunsSub, '当前筛选已全部加载');
  assert.equal(complete.modelRequests, 4);
  assert.equal(complete.modelRequestsSub, '各次调用详情见右侧 440px 详情栏');
  assert.equal(complete.gapsAndUnsettled, 0);
});

test('reconcileTraceDetail rejects details from excluded workspaces or mismatched Run IDs', () => {
  const detailW1 = {
    run: makeRun({ id: 'r-w1', workspaceId: 'w1' }),
    binding: {} as RunDetail['binding'],
    modelRequests: [],
    toolCalls: [],
    changeBatches: [],
    turn: { id: 'u1', gateChoice: null, context: null },
    approvals: [],
    controls: [],
    followups: [],
  } as RunDetail;

  assert.equal(reconcileTraceDetail(detailW1, 'r-w1', null), detailW1);
  assert.equal(reconcileTraceDetail(detailW1, 'r-w1', 'w1'), detailW1);
  assert.equal(
    reconcileTraceDetail(detailW1, 'r-w1', 'w2'),
    undefined,
    'detail from excluded workspace w1 must never render under w2 filter',
  );
  assert.equal(reconcileTraceDetail(detailW1, 'r-w2', 'w2'), undefined, 'mismatched Run ID must be cleared');
  assert.equal(reconcileTraceDetail(detailW1, undefined, 'w1'), undefined);
  assert.equal(reconcileTraceDetail(undefined, 'r-w1', 'w1'), undefined);
});
