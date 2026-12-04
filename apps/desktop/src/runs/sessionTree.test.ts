import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ApprovalView, RunDetail, RunSummary } from '@durio/protocol';
import { CLEARED } from '../contentCleanupView.ts';
import { projectSessionTree, sessionKey } from './sessionTree.ts';

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    workspaceRoot: '/work/alpha',
    workspaceLabel: 'alpha',
    workspaceRemoved: false,
    input: '初始化项目骨架',
    status: { state: 'completed' },
    output: '已完成骨架创建',
    traceGap: null,
    acceptedAt: 1_700_000_000_000,
    endedAt: 1_700_000_005_000,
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
    binding: {
      agentProvider: 'pi',
      sdkPackage: '@mariozechner/pi-coding-agent',
      sdkVersion: '1.0.0',
      adapterVersion: '1',
      modelService: 'demo',
      modelId: 'demo-model',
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
    approvals,
    controls: [],
    followups: [],
  };
}

function makeApproval(runId: string, state: ApprovalView['state']): ApprovalView {
  return {
    id: `apr-${runId}`,
    runId,
    toolCallId: 'tc-1',
    command: 'npm install',
    resources: [],
    purpose: '安装依赖',
    ruleVersion: 1,
    requestedAt: 1000,
    expiresAt: 9000,
    state,
  };
}

test('groups current-project runs by (projectId, sessionId) ordered by latest run time DESC and isolates other projects', () => {
  const runs: RunSummary[] = [
    makeRun({ id: 'r-other', projectId: 'proj-b', sessionId: 'sess-b', acceptedAt: 9_000, input: 'B 项目输入' }),
    makeRun({
      id: 'r-old-2',
      projectId: 'proj-a',
      sessionId: 'sess-1',
      turnSeq: 2,
      acceptedAt: 2_000,
      input: '继续完善',
    }),
    makeRun({
      id: 'r-old-1',
      projectId: 'proj-a',
      sessionId: 'sess-1',
      turnSeq: 1,
      acceptedAt: 1_000,
      input: '首个需求',
    }),
    makeRun({
      id: 'r-new-1',
      projectId: 'proj-a',
      sessionId: 'sess-2',
      turnSeq: 1,
      acceptedAt: 5_000,
      input: '修复登录',
    }),
  ];

  const tree = projectSessionTree({ projectId: 'proj-a', runs, hasMore: false });
  assert.equal(tree.projectId, 'proj-a');
  assert.equal(tree.loadedRunCount, 3);
  assert.deepEqual(
    tree.sessions.map((s) => s.key),
    [sessionKey('proj-a', 'sess-2'), sessionKey('proj-a', 'sess-1')],
  );
  assert.equal(tree.sessions[0]!.title, '修复登录');
  assert.equal(tree.sessions[0]!.titleCleared, false);
  assert.equal(tree.sessions[0]!.previewCleared, false);
  assert.equal(tree.sessions[0]!.hasStartTurn, true);
  assert.equal(tree.loading, false);
  assert.equal(tree.loadingMore, false);
  assert.equal(tree.canLoadMore, false);
  assert.equal(tree.sessions[1]!.title, '首个需求');
  assert.equal(tree.sessions[1]!.hasStartTurn, true);
  assert.equal(tree.sessions[1]!.loadedRunCount, 2);
  assert.equal(tree.sessions[1]!.latestRun.id, 'r-old-2');
});

test('100-Run single long session across pagination keeps hasMore usable when new page yields 0 new sessions', () => {
  const page1Runs: RunSummary[] = Array.from({ length: 100 }, (_, i) =>
    makeRun({
      id: `r-${200 - i}`,
      sessionId: 'sess-long',
      turnSeq: 200 - i,
      acceptedAt: 1_700_000_200_000 - i * 1000,
      input: `长会话输入 ${200 - i}`,
    }),
  );

  const afterPage1 = projectSessionTree({
    projectId: 'proj-a',
    runs: page1Runs,
    hasMore: true,
    lastPageAddedSessions: 1,
  });
  assert.equal(afterPage1.sessions.length, 1);
  assert.equal(afterPage1.loadedRunCount, 100);
  assert.equal(afterPage1.hasMore, true);
  assert.equal(afterPage1.canLoadMore, true);
  assert.equal(afterPage1.sessions[0]!.hasStartTurn, false, 'turnSeq 101..200 does not contain turnSeq === 1');
  assert.equal(afterPage1.sessions[0]!.title, '长会话输入 101');
  assert.match(afterPage1.sessions[0]!.titleHint ?? '', /未读至起始轮/);

  const page2Runs: RunSummary[] = Array.from({ length: 100 }, (_, i) =>
    makeRun({
      id: `r-${100 - i}`,
      sessionId: 'sess-long',
      turnSeq: 100 - i,
      acceptedAt: 1_700_000_100_000 - i * 1000,
      input: `长会话输入 ${100 - i}`,
    }),
  );

  // Page 2 added 100 runs to the same session (0 new sessions), yet older sessions still exist (hasMore = true).
  const afterPage2 = projectSessionTree({
    projectId: 'proj-a',
    runs: [...page1Runs, ...page2Runs],
    hasMore: true,
    lastPageAddedSessions: 0,
  });
  assert.equal(afterPage2.sessions.length, 1);
  assert.equal(afterPage2.loadedRunCount, 200);
  assert.equal(afterPage2.hasMore, true, 'hasMore must remain true even when 0 new sessions were added');
  assert.equal(afterPage2.canLoadMore, true);
  assert.equal(afterPage2.lastPageYieldedZeroNewSessions, true);
  assert.equal(afterPage2.sessions[0]!.hasStartTurn, true, 'now turnSeq === 1 is loaded');
  assert.equal(afterPage2.sessions[0]!.title, '长会话输入 1');
  assert.equal(afterPage2.sessions[0]!.titleHint, undefined);
});

test('contentClearedAt !== null erases both session title and preview without leaking raw input or output', () => {
  const clearedStart = makeRun({
    id: 'r-c1',
    sessionId: 'sess-cleared',
    turnSeq: 1,
    acceptedAt: 1_000,
    input: '绝密密钥 sk-secret-123',
    output: '旧回复内容',
    contentClearedAt: 5_000,
  });
  const clearedLatest = makeRun({
    id: 'r-c2',
    sessionId: 'sess-cleared',
    turnSeq: 2,
    acceptedAt: 2_000,
    input: '第二轮敏感输入',
    output: '第二轮敏感回复',
    contentClearedAt: 5_000,
  });

  const tree = projectSessionTree({
    projectId: 'proj-a',
    runs: [clearedLatest, clearedStart],
    hasMore: false,
  });
  assert.equal(tree.sessions.length, 1);
  const sess = tree.sessions[0]!;
  assert.equal(sess.title, CLEARED);
  assert.equal(sess.titleCleared, true);
  assert.equal(sess.preview, CLEARED);
  assert.equal(sess.previewCleared, true);
  assert.ok(!sess.title.includes('sk-secret-123'));
  assert.ok(!sess.preview.includes('敏感'));
});

test('just-accepted run appears immediately at top of session tree before list_runs reload and deduplicates after reload', () => {
  const existing = makeRun({ id: 'r-old', sessionId: 'sess-old', acceptedAt: 1_000, input: '旧会话' });
  const accepted = makeRun({
    id: 'r-just-accepted',
    sessionId: 'sess-brand-new',
    taskId: 'task-brand-new',
    turnSeq: 1,
    acceptedAt: 9_000,
    input: '刚发送的新会话',
    status: { state: 'accepted' },
    output: null,
    endedAt: null,
  });

  const beforeReload = projectSessionTree({
    projectId: 'proj-a',
    runs: [existing],
    hasMore: false,
    pendingAccepted: accepted,
  });
  assert.deepEqual(
    beforeReload.sessions.map((s) => s.sessionId),
    ['sess-brand-new', 'sess-old'],
  );
  assert.equal(beforeReload.sessions[0]!.pendingListSync, true);
  assert.equal(beforeReload.sessions[1]!.pendingListSync, false, 'existing session must not be marked pendingListSync');
  assert.equal(beforeReload.sessions[0]!.title, '刚发送的新会话');
  assert.equal(beforeReload.sessions[0]!.preview, '刚发送的新会话', 'null output falls back to input for preview');
  assert.equal(beforeReload.sessions[0]!.status.kind, 'running');

  // Once list_runs returns the accepted run, it deduplicates and clears pendingListSync.
  const afterReload = projectSessionTree({
    projectId: 'proj-a',
    runs: [accepted, existing],
    hasMore: false,
    pendingAccepted: accepted,
  });
  assert.equal(afterReload.sessions.length, 2);
  assert.equal(afterReload.sessions[0]!.loadedRunCount, 1);
  assert.equal(afterReload.sessions[0]!.pendingListSync, false);
});

test('status indicators separate pendingApproval (.du-ring-dot only from loaded detail), stopPending, paused, and running with text labels', () => {
  const approvalRun = makeRun({
    id: 'r-apr',
    sessionId: 'sess-apr',
    acceptedAt: 5_000,
    status: { state: 'running' },
  });
  const pausedRun = makeRun({
    id: 'r-paused',
    sessionId: 'sess-paused',
    acceptedAt: 4_000,
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p1',
      requestedAt: 4_100,
      pausedAt: 4_200,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
  });
  const stopPendingRun = makeRun({
    id: 'r-stop',
    sessionId: 'sess-stop',
    acceptedAt: 3_000,
    status: { state: 'aborted', detail: '用户停止' },
    stopRequest: { requestedAt: 3_100, reason: '用户请求' },
    unsettledProcesses: 2,
  });
  const failedRun = makeRun({
    id: 'r-fail',
    sessionId: 'sess-fail',
    acceptedAt: 2_000,
    status: { state: 'failed', stage: 'model', detail: '上游超时' },
  });

  // Only approvalRun's RunDetail is loaded; no N+1 detail fetches for other sessions.
  const loadedDetail = makeDetail(approvalRun, [makeApproval(approvalRun.id, { state: 'pending' })]);
  const tree = projectSessionTree({
    projectId: 'proj-a',
    runs: [approvalRun, pausedRun, stopPendingRun, failedRun],
    hasMore: false,
    loadedDetail,
  });

  const byId = new Map(tree.sessions.map((s) => [s.sessionId, s]));

  // Pending approval -> dotState 'waiting' (.du-ring-dot) + readable label
  assert.equal(byId.get('sess-apr')!.status.kind, 'pendingApproval');
  assert.equal(byId.get('sess-apr')!.status.dotState, 'waiting');
  assert.equal(byId.get('sess-apr')!.status.hasPendingApproval, true);
  assert.equal(byId.get('sess-apr')!.status.label, '待审批');

  // Paused -> NEVER masquerades as pendingApproval (.du-ring-dot)
  assert.equal(byId.get('sess-paused')!.status.kind, 'paused');
  assert.notEqual(byId.get('sess-paused')!.status.dotState, 'waiting');
  assert.equal(byId.get('sess-paused')!.status.hasPendingApproval, false);
  assert.equal(byId.get('sess-paused')!.status.pauseState, 'paused');
  assert.equal(byId.get('sess-paused')!.status.label, '已暂停');

  // Stop pending (unsettledProcesses > 0) -> distinct from paused and pendingApproval
  assert.equal(byId.get('sess-stop')!.status.kind, 'stopPending');
  assert.notEqual(byId.get('sess-stop')!.status.dotState, 'waiting');
  assert.equal(byId.get('sess-stop')!.status.hasUnsettledStop, true);
  assert.equal(byId.get('sess-stop')!.status.label, '停止未决');

  // Failed -> dotState 'failed'
  assert.equal(byId.get('sess-fail')!.status.kind, 'failed');
  assert.equal(byId.get('sess-fail')!.status.dotState, 'failed');
  assert.equal(byId.get('sess-fail')!.status.label, '失败');
});

test('soft-removed workspace runs remain visible in session tree with explicit removed workspace metadata', () => {
  const removedRun = makeRun({
    id: 'r-rem',
    sessionId: 'sess-rem',
    workspaceId: 'ws-removed',
    workspaceRoot: '/work/legacy-api',
    workspaceLabel: 'legacy-api',
    workspaceRemoved: true,
    input: '旧仓库迁移记录',
  });
  const tree = projectSessionTree({ projectId: 'proj-a', runs: [removedRun], hasMore: false });
  assert.equal(tree.sessions.length, 1);
  assert.equal(tree.sessions[0]!.hasRemovedWorkspace, true);
  assert.deepEqual(tree.sessions[0]!.workspaces, [{ workspaceId: 'ws-removed', label: 'legacy-api', removed: true }]);
});

test('covers pausing, live stopRequest, aborted, combined pendingApproval + paused/stopPending secondary labels, and fallback edge cases', () => {
  // Undefined projectId yields empty projection cleanly.
  const empty = projectSessionTree({
    projectId: undefined,
    runs: [makeRun()],
    hasMore: true,
    lastPageAddedSessions: 0,
  });
  assert.equal(empty.sessions.length, 0);
  assert.equal(empty.loadedRunCount, 0);
  assert.equal(empty.hasMore, false);
  assert.equal(empty.canLoadMore, false);
  assert.equal(empty.lastPageYieldedZeroNewSessions, false);

  // Loading more disables canLoadMore even when hasMore is true; hasMore=false disables lastPageYieldedZeroNewSessions.
  const loadingMoreTree = projectSessionTree({
    projectId: 'proj-a',
    runs: [makeRun({ output: '' })],
    hasMore: true,
    loadingMore: true,
  });
  assert.equal(loadingMoreTree.canLoadMore, false);
  assert.equal(
    loadingMoreTree.sessions[0]!.preview,
    '',
    'explicit empty string output stays empty rather than falling back to input',
  );

  const exhaustedZeroTree = projectSessionTree({
    projectId: 'proj-a',
    runs: [makeRun()],
    hasMore: false,
    lastPageAddedSessions: 0,
  });
  assert.equal(exhaustedZeroTree.lastPageYieldedZeroNewSessions, false);

  // Combined pendingApproval + paused + unsettledProcesses surfaces secondary labels without masking.
  const comboRun = makeRun({
    id: 'r-combo',
    sessionId: 'sess-combo',
    acceptedAt: 8_000,
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p2',
      requestedAt: 8_100,
      pausedAt: 8_200,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
    unsettledProcesses: 1,
    workspaceLabel: '',
    workspaceRoot: '/work/fallback-dir',
  });
  const pausingRun = makeRun({
    id: 'r-pausing',
    sessionId: 'sess-pausing',
    acceptedAt: 7_000,
    status: { state: 'running' },
    pause: { state: 'pausing', pauseId: 'p3', requestedAt: 7_100 },
    input: '   ',
  });
  const stoppingLiveRun = makeRun({
    id: 'r-stopping',
    sessionId: 'sess-stopping',
    acceptedAt: 6_000,
    status: { state: 'running' },
    stopRequest: { requestedAt: 6_100, reason: '手动停止' },
    unsettledProcesses: 0,
  });
  const abortedRun = makeRun({
    id: 'r-aborted',
    sessionId: 'sess-aborted',
    acceptedAt: 5_000,
    turnSeq: 2,
    status: { state: 'aborted', detail: '已取消' },
    contentClearedAt: 9_000,
    input: '不应泄露',
  });
  // Tie-break runs with same acceptedAt & turnSeq on id DESC, and same acceptedAt differing turnSeq on turnSeq DESC.
  const tieA = makeRun({ id: 'r-tie-a', sessionId: 'sess-tie', acceptedAt: 4_000, turnSeq: 1, input: 'A' });
  const tieB = makeRun({ id: 'r-tie-b', sessionId: 'sess-tie', acceptedAt: 4_000, turnSeq: 2, input: 'B' });
  const tieSameSeq1 = makeRun({ id: 'r-same-1', sessionId: 'sess-same', acceptedAt: 3_500, turnSeq: 1, input: 'S1' });
  const tieSameSeq2 = makeRun({ id: 'r-same-2', sessionId: 'sess-same', acceptedAt: 3_500, turnSeq: 1, input: 'S2' });

  const detail = makeDetail(comboRun, [makeApproval(comboRun.id, { state: 'pending' })]);
  const tree = projectSessionTree({
    projectId: 'proj-a',
    runs: [comboRun, pausingRun, stoppingLiveRun, abortedRun, tieA, tieB, tieSameSeq1, tieSameSeq2],
    hasMore: false,
    loadedDetail: detail,
  });

  const byId = new Map(tree.sessions.map((s) => [s.sessionId, s]));
  assert.equal(byId.get('sess-same')!.latestRun.id, 'r-same-2');
  assert.equal(byId.get('sess-combo')!.status.kind, 'pendingApproval');
  assert.deepEqual(byId.get('sess-combo')!.status.secondaryLabels, ['停止未决', '已暂停']);
  assert.equal(byId.get('sess-combo')!.workspaces[0]!.label, 'fallback-dir');

  assert.equal(byId.get('sess-pausing')!.status.kind, 'pausing');
  assert.equal(byId.get('sess-pausing')!.status.label, '正在暂停');
  assert.equal(byId.get('sess-pausing')!.title, '（无输入内容）');

  assert.equal(byId.get('sess-stopping')!.status.kind, 'stopPending');
  assert.equal(byId.get('sess-stopping')!.status.label, '正在停止');
  assert.equal(byId.get('sess-stopping')!.status.dotState, 'running');

  assert.equal(byId.get('sess-aborted')!.status.kind, 'aborted');
  assert.equal(byId.get('sess-aborted')!.status.label, '已中止');
  assert.equal(byId.get('sess-aborted')!.title, CLEARED);
  assert.match(byId.get('sess-aborted')!.titleHint ?? '', /未读至起始轮/);

  assert.equal(byId.get('sess-tie')!.latestRun.id, 'r-tie-b');

  // Pending approval + live stopRequest + pausing secondary labels.
  const combo2 = makeRun({
    id: 'r-c2',
    sessionId: 'sess-c2',
    status: { state: 'running' },
    stopRequest: { requestedAt: 100, reason: 'stop' },
    pause: { state: 'pausing', pauseId: 'p4', requestedAt: 100 },
  });
  const t2 = projectSessionTree({
    projectId: 'proj-a',
    runs: [combo2],
    hasMore: false,
    loadedDetail: makeDetail(combo2, [makeApproval(combo2.id, { state: 'pending' })]),
  });
  assert.deepEqual(t2.sessions[0]!.status.secondaryLabels, ['正在停止', '正在暂停']);
});
