import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { ApprovalView, RunDetail, RunSummary } from '@durio/protocol';
import { projectChatTurns, projectFloatingRunBar } from '../chat/chatStreamModel.ts';
import { classifyLiveRun, classifyLiveRunFlags, collectLiveRunFlags, isLiveRun } from './runStatus.ts';
import { projectSessionTree } from './sessionTree.ts';

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    projectId: 'proj-1',
    workspaceId: 'ws-1',
    workspaceRoot: '/work/demo',
    workspaceLabel: 'demo',
    workspaceRemoved: false,
    input: 'test input',
    status: { state: 'running' },
    output: null,
    traceGap: null,
    acceptedAt: 1000,
    endedAt: null,
    modelRequestCount: 1,
    pause: null,
    stopRequest: null,
    unsettledProcesses: 0,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
    ...over,
  };
}

function makeDetail(run: RunSummary, approvals: ApprovalView[] = []): RunDetail {
  return {
    run,
    binding: {} as RunDetail['binding'],
    modelRequests: [],
    toolCalls: [],
    changeBatches: [],
    turn: { id: run.turnId, gateChoice: null, context: null },
    approvals,
    controls: [],
    followups: [],
  };
}

test('isLiveRun recognizes only accepted and running states', () => {
  assert.equal(isLiveRun(makeRun({ status: { state: 'accepted' } })), true);
  assert.equal(isLiveRun(makeRun({ status: { state: 'running' } })), true);
  assert.equal(isLiveRun(makeRun({ status: { state: 'completed' } })), false);
  assert.equal(isLiveRun(makeRun({ status: { state: 'failed', stage: 'model', detail: 'err' } })), false);
  assert.equal(isLiveRun(makeRun({ status: { state: 'aborted', detail: 'stop' } })), false);
});

test('classifyLiveRunFlags enforces unified priority pendingApproval > unsettledStop > stoppingLive > paused > pausing > running', () => {
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: true,
      hasUnsettledStop: true,
      isStoppingLive: true,
      pauseState: 'paused',
      hasLiveRun: true,
    })?.kind,
    'pendingApproval',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: true,
      isStoppingLive: true,
      pauseState: 'paused',
      hasLiveRun: true,
    })?.kind,
    'unsettledStop',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: true,
      pauseState: 'paused',
      hasLiveRun: true,
    })?.kind,
    'stoppingLive',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: true,
      pauseState: 'pausing',
      hasLiveRun: true,
    })?.kind,
    'stoppingLive',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: false,
      pauseState: 'paused',
      hasLiveRun: true,
    })?.kind,
    'paused',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: false,
      pauseState: 'pausing',
      hasLiveRun: true,
    })?.kind,
    'pausing',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: false,
      pauseState: null,
      hasLiveRun: true,
    })?.kind,
    'running',
  );
  assert.equal(
    classifyLiveRunFlags({
      hasPendingApproval: false,
      hasUnsettledStop: false,
      isStoppingLive: false,
      pauseState: null,
      hasLiveRun: false,
    }),
    null,
  );
});

test('sidebar sessionTree and FloatingRunBar agree on paused live Run with stopRequest and all overlapping priority combinations', () => {
  const pausedWithStop = makeRun({
    id: 'run-paused-stop',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p1',
      requestedAt: 100,
      pausedAt: 200,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
    stopRequest: { requestedAt: 300, reason: '用户停止' },
  });
  const pausingWithStop = makeRun({
    id: 'run-pausing-stop',
    status: { state: 'running' },
    pause: { state: 'pausing', pauseId: 'p2', requestedAt: 100 },
    stopRequest: { requestedAt: 300, reason: '用户停止' },
  });
  const pausedWithUnsettled = makeRun({
    id: 'run-paused-unsettled',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p3',
      requestedAt: 100,
      pausedAt: 200,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
    stopRequest: { requestedAt: 300, reason: '用户停止' },
    unsettledProcesses: 2,
  });
  const pausedWithApproval = makeRun({
    id: 'run-paused-approval',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p4',
      requestedAt: 100,
      pausedAt: 200,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
    stopRequest: { requestedAt: 300, reason: '用户停止' },
    unsettledProcesses: 1,
  });

  const cases: Array<{
    name: string;
    run: RunSummary;
    detail?: RunDetail;
    expectedDot: string;
    expectedLabel: string;
    expectedSessionKind: string;
    expectedBarState: string;
  }> = [
    {
      name: 'paused + stoppingLive',
      run: pausedWithStop,
      expectedDot: 'running',
      expectedLabel: '正在停止',
      expectedSessionKind: 'stopPending',
      expectedBarState: 'stopPending',
    },
    {
      name: 'pausing + stoppingLive',
      run: pausingWithStop,
      expectedDot: 'running',
      expectedLabel: '正在停止',
      expectedSessionKind: 'stopPending',
      expectedBarState: 'stopPending',
    },
    {
      name: 'paused + stoppingLive + unsettledStop',
      run: pausedWithUnsettled,
      expectedDot: 'failed',
      expectedLabel: '停止未决',
      expectedSessionKind: 'stopPending',
      expectedBarState: 'stopPending',
    },
    {
      name: 'paused + stoppingLive + unsettledStop + pendingApproval',
      run: pausedWithApproval,
      detail: makeDetail(pausedWithApproval, [{ id: 'a1', state: { state: 'pending' } } as unknown as ApprovalView]),
      expectedDot: 'waiting',
      expectedLabel: '待审批',
      expectedSessionKind: 'pendingApproval',
      expectedBarState: 'waiting',
    },
  ];

  for (const c of cases) {
    const flags = collectLiveRunFlags([c.run], Boolean(c.detail));
    const single = classifyLiveRun(c.run, Boolean(c.detail));
    assert.ok(single, `${c.name}: expected active status`);
    assert.deepEqual(classifyLiveRunFlags(flags), single);

    const tree = projectSessionTree({
      projectId: 'proj-1',
      runs: [c.run],
      hasMore: false,
      loadedDetail: c.detail,
    });
    const sessStatus = tree.sessions[0]!.status;
    assert.equal(sessStatus.kind, c.expectedSessionKind, `${c.name}: session kind`);
    assert.equal(sessStatus.dotState, c.expectedDot, `${c.name}: session dotState`);
    assert.equal(sessStatus.label, c.expectedLabel, `${c.name}: session label`);

    const turns = projectChatTurns({
      projectId: 'proj-1',
      selectedSessionId: c.run.sessionId,
      isNewSession: false,
      projectRuns: [c.run],
      taskRuns: [],
      activeDetail: c.detail,
      live: {},
      showWorkspaceBadge: false,
    });
    const bar = projectFloatingRunBar({
      sessionTurns: turns,
      projectRuns: [c.run],
      targetWorkspaceId: c.run.workspaceId,
      activeDetail: c.detail,
    });
    assert.equal(bar.visible, true, `${c.name}: FloatingRunBar must be visible`);
    if (bar.visible) {
      assert.equal(bar.state, c.expectedBarState, `${c.name}: FloatingRunBar state`);
      assert.equal(bar.dotState, sessStatus.dotState, `${c.name}: FloatingRunBar dotState must match sidebar`);
      assert.equal(bar.label, sessStatus.label, `${c.name}: FloatingRunBar label must match sidebar`);
    }
  }
});

test('isLiveRun is defined only in runStatus.ts and never duplicated in sessionTree.ts or chatStreamModel.ts', () => {
  const sessionTreeSrc = readFileSync(new URL('./sessionTree.ts', import.meta.url), 'utf8');
  const chatStreamModelSrc = readFileSync(new URL('../chat/chatStreamModel.ts', import.meta.url), 'utf8');

  assert.doesNotMatch(sessionTreeSrc, /\bfunction isLiveRun\b/);
  assert.doesNotMatch(chatStreamModelSrc, /\bfunction isLiveRun\b/);
  assert.match(sessionTreeSrc, /from '\.\/runStatus\.ts'/);
  assert.match(chatStreamModelSrc, /from '\.\.\/runs\/runStatus\.ts'/);
});
