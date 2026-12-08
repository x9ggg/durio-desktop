import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type {
  ApprovalView,
  ChangeBatchView,
  QueuedRunView,
  RunDetail,
  RunFollowUpView,
  RunReadiness,
  RunSummary,
  VerificationView,
} from '@durio/protocol';
import { CLEARED } from '../contentCleanupView.ts';
import {
  composerPlaceholderState,
  computeStreamBottomClearance,
  findAutoConfirmQueueIds,
  formatRunBarCounts,
  groupChatToolSteps,
  nextAttemptedKeyOnCleanup,
  projectChatTurns,
  projectComposerModelChip,
  projectFloatingRunBar,
  projectTurnTools,
  projectVerificationStrip,
  resolveComposerPrimaryButton,
  shouldFetchToolRecord,
  shouldFoldTurnTools,
  shouldRestoreRunBarFocus,
  toolRecordFetchKey,
} from './chatStreamModel.ts';

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    projectId: 'proj-1',
    workspaceId: 'ws-1',
    workspaceRoot: '/work/app',
    workspaceLabel: 'app',
    workspaceRemoved: false,
    input: '请检查测试失败原因',
    status: { state: 'completed' },
    output: '已定位到路由守卫问题\n**raw markdown must stay literal**',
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

function makeDetail(run: RunSummary, over: Partial<RunDetail> = {}): RunDetail {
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
    ...over,
  };
}

test('projectChatTurns orders session turns chronologically ascending, deduplicates sources, and erases cleaned content even with stale live cache', () => {
  const turn2 = makeRun({
    id: 'run-2',
    turnSeq: 2,
    acceptedAt: 2000,
    input: '第二轮输入',
    output: '第二轮回复',
    contentClearedAt: 9999,
  });
  const turn1 = makeRun({
    id: 'run-1',
    turnSeq: 1,
    acceptedAt: 1000,
    input: '第一轮输入',
    output: '第一轮回复',
  });
  const offPageTurn3 = makeRun({
    id: 'run-3',
    turnSeq: 3,
    acceptedAt: 3000,
    input: '第三轮输入',
    status: { state: 'running' },
    output: null,
  });
  const otherSession = makeRun({ id: 'run-other', sessionId: 'sess-2', acceptedAt: 1500 });

  const turns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [turn2, otherSession, turn1],
    taskRuns: [turn1, turn2],
    activeDetail: makeDetail(turn2),
    pinnedRun: offPageTurn3,
    live: { 'run-2': 'STALE SECRET LIVE OUTPUT', 'run-3': '实时纯文本输出' },
    showWorkspaceBadge: false,
  });

  assert.deepEqual(
    turns.map((t) => t.run.id),
    ['run-1', 'run-2', 'run-3'],
    'turns must be ordered chronologically ascending and deduplicated',
  );
  assert.equal(turns[0]!.userText, '第一轮输入');
  assert.equal(turns[0]!.assistantText, '第一轮回复');

  assert.equal(turns[1]!.userCleared, true);
  assert.equal(turns[1]!.userText, CLEARED, 'cleaned turn user input must show 内容已清理');
  assert.equal(turns[1]!.assistantCleared, true);
  assert.equal(turns[1]!.assistantText, CLEARED, 'cleaned turn assistant output must never leak stale live cache');
  assert.equal(turns[1]!.isSelectedRun, true);

  assert.equal(turns[2]!.assistantText, '实时纯文本输出', 'live running turn shows plain-text streaming output');
});

test('projectChatTurns returns empty list in newSession mode and surfaces pause, stop-pending, and crash-rebuild notices', () => {
  const crashedRun = makeRun({
    id: 'run-crashed',
    status: { state: 'aborted', detail: '宿主重开前未结束' },
    reconciledAt: 5000,
    unsettledProcesses: 1,
    pause: {
      state: 'paused',
      pauseId: 'p1',
      requestedAt: 4000,
      pausedAt: 4100,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
  });

  assert.deepEqual(
    projectChatTurns({
      projectId: 'proj-1',
      selectedSessionId: 'sess-1',
      isNewSession: true,
      projectRuns: [crashedRun],
      taskRuns: [],
      activeDetail: makeDetail(crashedRun),
      live: {},
      showWorkspaceBadge: false,
    }),
    [],
    'new session blank mode must not render prior session turns',
  );

  const turns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [crashedRun],
    taskRuns: [],
    activeDetail: makeDetail(crashedRun, {
      changeBatches: [
        {
          id: 'b1',
          seq: 1,
          state: 'open',
          pinned: true,
          checkpointClearedAt: null,
          baseline: null,
        } as unknown as ChangeBatchView,
      ],
    }),
    live: {},
    showWorkspaceBadge: false,
  });

  assert.equal(turns.length, 1);
  const notices = turns[0]!.notices;
  assert.ok(
    notices.some((n) => n.title.includes('已暂停')),
    'must surface pause notice',
  );
  assert.ok(
    notices.some((n) => n.title.includes('停止未决')),
    'must surface stop-pending notice',
  );
  assert.ok(
    notices.some((n) => n.canRebuildContinue),
    'reconciled selected run must offer 继续（新 Run） rebuild cue',
  );
  assert.equal(turns[0]!.changeBatches?.count, 1);
  assert.equal(turns[0]!.changeBatches?.pinnedCount, 1);
});

test('projectFloatingRunBar appears only for active/blocking runs (session or target workspace) with zero fake queue', () => {
  const completed = makeRun({ id: 'run-done', status: { state: 'completed' } });
  const completedTurns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [completed],
    taskRuns: [],
    activeDetail: makeDetail(completed),
    live: {},
    showWorkspaceBadge: false,
  });
  assert.deepEqual(
    projectFloatingRunBar({
      sessionTurns: completedTurns,
      projectRuns: [completed],
      targetWorkspaceId: 'ws-1',
      activeDetail: makeDetail(completed),
    }),
    { visible: false },
    'completed run without unsettled processes or pending approval must hide RunBar',
  );

  // Pending approval on current session shows waiting RunBar even when right panel is closed.
  const waitingRun = makeRun({ id: 'run-wait', status: { state: 'running' } });
  const waitingDetail = makeDetail(waitingRun, {
    approvals: [{ id: 'a1', state: { state: 'pending' } } as unknown as ApprovalView],
  });
  const waitingTurns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [waitingRun],
    taskRuns: [],
    activeDetail: waitingDetail,
    live: {},
    showWorkspaceBadge: false,
  });
  const barWaiting = projectFloatingRunBar({
    sessionTurns: waitingTurns,
    projectRuns: [waitingRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: waitingDetail,
  });
  assert.equal(barWaiting.visible, true);
  if (barWaiting.visible) {
    assert.equal(barWaiting.state, 'waiting');
    assert.equal(barWaiting.dotState, 'waiting');
    assert.equal(barWaiting.hasPendingApproval, true);
    assert.equal(barWaiting.run?.id, 'run-wait');
  }

  // Target workspace running Run still surfaces in RunBar even when current chat view is blank (+ 新会话).
  const bgRunning = makeRun({
    id: 'run-bg',
    sessionId: 'sess-other',
    workspaceId: 'ws-1',
    status: { state: 'running' },
  });
  const barFromNewSession = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [bgRunning],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(barFromNewSession.visible, true);
  if (barFromNewSession.visible) {
    assert.equal(barFromNewSession.state, 'running');
    assert.equal(barFromNewSession.run?.id, 'run-bg');
  }
});

test('projectVerificationStrip, projectComposerModelChip, and computeStreamBottomClearance preserve domain contracts', () => {
  assert.equal(projectVerificationStrip(null, null).shown, false);

  const view = {
    taskId: 't1',
    runId: 'r1',
    plan: {
      planId: 'p1',
      taskId: 't1',
      version: 2,
      origin: { kind: 'discovered', turnId: 'u1' },
      createdAt: 1,
      items: [],
    },
    selection: [],
    latest: [],
    problems: [],
    report: {
      planVersion: 2,
      conclusion: 'failed',
      gaps: ['test'],
      unsaved: [],
      items: [],
    },
    repair: { stalled: 0, stop: null, grants: [] },
    acceptances: [],
  } as unknown as VerificationView;
  const strip = projectVerificationStrip(view, 't1');
  assert.equal(strip.shown, true);
  assert.equal(strip.tone, 'err');
  assert.match(strip.heading, /失败/);
  assert.match(strip.separationNote, /Run 已结束不等于通过/);

  const mismatchedStrip = projectVerificationStrip(view, 't-other');
  assert.equal(
    mismatchedStrip.shown,
    false,
    'verification strip must not render another task verification view when taskId differs',
  );

  const unconfigured = projectComposerModelChip(undefined);
  assert.equal(unconfigured.configured, false);
  const blocked = projectComposerModelChip({
    blocked: '请先配置模型服务 API Key',
    isolation: { state: 'passed' },
    modelService: null,
  } as unknown as RunReadiness);
  assert.equal(blocked.configured, false);
  assert.equal(blocked.label, '未配置模型服务');
  assert.match(blocked.title, /API Key/);

  const ready = projectComposerModelChip({
    blocked: null,
    isolation: { state: 'passed' },
    modelService: {
      label: 'OpenAI',
      modelId: 'gpt-5',
      protocol: 'openaiResponses',
      credentialSource: 'keychain',
    },
  } as unknown as RunReadiness);
  assert.equal(ready.configured, true);
  assert.equal(ready.label, 'OpenAI · gpt-5');

  assert.equal(computeStreamBottomClearance(0, false), 216);
  assert.equal(computeStreamBottomClearance(0, true), 272);
  assert.equal(computeStreamBottomClearance(Number.NaN, false), 216);
  assert.equal(computeStreamBottomClearance(320, true), 352, 'must add 32px clearance above measured dock height');
});

test('projectChatTurns and projectFloatingRunBar cover workspace badges, failed/gap/stop notices, paused/pausing/unsettled RunBar states', () => {
  // Missing projectId or selectedSessionId returns empty.
  assert.deepEqual(
    projectChatTurns({
      projectId: undefined,
      selectedSessionId: 'sess-1',
      isNewSession: false,
      projectRuns: [makeRun()],
      taskRuns: [],
      activeDetail: undefined,
      live: {},
      showWorkspaceBadge: false,
    }),
    [],
  );

  // Failed run with traceGap, removed workspace badge, retention-cleared batch, and live stopping note.
  const failedRun = makeRun({
    id: 'run-fail',
    status: { state: 'failed', stage: 'model', detail: '上游超时' },
    traceGap: 'SSE 断连',
    workspaceRemoved: true,
    workspaceLabel: '',
    workspaceRoot: '/work/deleted-repo',
  });
  const turns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [failedRun],
    taskRuns: [],
    activeDetail: makeDetail(failedRun, {
      changeBatches: [
        {
          id: 'b2',
          seq: 2,
          state: 'released',
          pinned: false,
          checkpointClearedAt: 8000,
          baseline: null,
        } as unknown as ChangeBatchView,
      ],
    }),
    live: {},
    showWorkspaceBadge: false,
  });
  assert.equal(turns[0]!.workspaceBadge?.label, 'deleted-repo');
  assert.equal(turns[0]!.workspaceBadge?.removed, true);
  assert.equal(turns[0]!.changeBatches?.hasRetentionCleared, true);
  assert.ok(turns[0]!.notices.some((n) => n.key === 'terminal-err' && n.title.includes('失败')));
  assert.ok(turns[0]!.notices.some((n) => n.key === 'trace-gap' && n.detail === 'SSE 断连'));

  // RunBar: paused, pausing, unsettledProcesses-only, and stopping live run.
  const pausedRun = makeRun({
    id: 'run-paused',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p1',
      requestedAt: 1,
      pausedAt: 2,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
  });
  const pausedBar = projectFloatingRunBar({
    sessionTurns: projectChatTurns({
      projectId: 'proj-1',
      selectedSessionId: 'sess-1',
      isNewSession: false,
      projectRuns: [pausedRun],
      taskRuns: [],
      activeDetail: undefined,
      live: {},
      showWorkspaceBadge: false,
    }),
    projectRuns: [pausedRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(pausedBar.visible, true);
  if (pausedBar.visible) assert.equal(pausedBar.state, 'paused');

  const pausingRun = makeRun({
    id: 'run-pausing',
    status: { state: 'completed' },
    pause: { state: 'pausing', pauseId: 'p2', requestedAt: 1, pausedAt: null } as unknown as RunSummary['pause'],
  });
  const pausingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [pausingRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(pausingBar.visible, true);
  if (pausingBar.visible) assert.equal(pausingBar.state, 'pausing');

  const unsettledOnly = makeRun({
    id: 'run-unsettled',
    status: { state: 'aborted', detail: 'stop' },
    unsettledProcesses: 1,
  });
  const unsettledBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [unsettledOnly],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(unsettledBar.visible, true);
  if (unsettledBar.visible) {
    assert.equal(unsettledBar.state, 'stopPending');
    assert.equal(unsettledBar.hasUnsettledProcesses, true);
  }

  const stoppingLive = makeRun({
    id: 'run-stopping',
    status: { state: 'running' },
    stopRequest: { reason: '用户停止', requestedAt: 10 } as unknown as RunSummary['stopRequest'],
  });
  const stoppingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [stoppingLive],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(stoppingBar.visible, true);
  if (stoppingBar.visible) {
    assert.equal(stoppingBar.state, 'stopPending');
    assert.equal(stoppingBar.label, '正在停止');
  }

  // Paused or pausing live Run with a stopRequest must follow unified priority (stoppingLive > paused/pausing).
  const pausedStoppingRun = makeRun({
    id: 'run-paused-stopping',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p-stop',
      requestedAt: 5,
      pausedAt: 6,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
    stopRequest: { reason: '用户停止', requestedAt: 10 } as unknown as RunSummary['stopRequest'],
  });
  const pausedStoppingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [pausedStoppingRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(pausedStoppingBar.visible, true);
  if (pausedStoppingBar.visible) {
    assert.equal(pausedStoppingBar.state, 'stopPending');
    assert.equal(pausedStoppingBar.dotState, 'running');
    assert.equal(pausedStoppingBar.label, '正在停止');
  }

  const pausingStoppingRun = makeRun({
    id: 'run-pausing-stopping',
    status: { state: 'accepted' },
    pause: { state: 'pausing', pauseId: 'p-stop2', requestedAt: 5, pausedAt: null } as unknown as RunSummary['pause'],
    stopRequest: { reason: '用户停止', requestedAt: 10 } as unknown as RunSummary['stopRequest'],
  });
  const pausingStoppingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [pausingStoppingRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
  });
  assert.equal(pausingStoppingBar.visible, true);
  if (pausingStoppingBar.visible) {
    assert.equal(pausingStoppingBar.state, 'stopPending');
    assert.equal(pausingStoppingBar.dotState, 'running');
    assert.equal(pausingStoppingBar.label, '正在停止');
  }
});

test('票 173: projectChatTurns projects 3-state follow-ups & masks cleared content; projectFloatingRunBar surfaces queued Runs and occupancy', () => {
  const fu = (over: Partial<RunFollowUpView>): RunFollowUpView => ({
    id: 'fu-1',
    runId: 'run-1',
    turnId: 'turn-fu-1',
    seqInRun: 1,
    input: '先补单测再提交',
    state: 'queued',
    adoptedAtEventSeq: null,
    reason: null,
    createdAt: 10,
    updatedAt: 10,
    turn: { id: 'turn-fu-1', gateChoice: null, context: null },
    ...over,
  });

  const liveRun = makeRun({ id: 'run-1', status: { state: 'running' }, followupCount: 3, pendingFollowupCount: 2 });
  const detail = makeDetail(liveRun, {
    followups: [
      fu({ id: 'fu-1', seqInRun: 1, state: 'adopted', adoptedAtEventSeq: 4 }),
      fu({ id: 'fu-2', seqInRun: 2, state: 'acceptedWaitingBoundary', input: '顺便检查日志' }),
      fu({ id: 'fu-3', seqInRun: 3, state: 'unconsumed', input: '未能消费的追问', reason: 'Run 已结束' }),
    ],
  });
  const turns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [liveRun],
    taskRuns: [liveRun],
    activeDetail: detail,
    live: {},
    showWorkspaceBadge: false,
  });
  assert.deepEqual(
    turns[0]!.followups.map((f) => [f.label, f.canResend, f.requiresTwoChoice]),
    [
      ['已加入执行', false, false],
      ['已接受 · 等安全边界再生效', false, false],
      ['未消费（可重发为新 Run）', false, true],
    ],
  );

  // 内容清理后追问输入同样被遮蔽。
  const clearedRun = makeRun({ id: 'run-1', contentClearedAt: 9999 });
  const clearedTurns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [clearedRun],
    taskRuns: [clearedRun],
    activeDetail: makeDetail(clearedRun, { followups: [fu({ input: 'SECRET_FOLLOWUP' })] }),
    live: {},
    showWorkspaceBadge: false,
  });
  assert.equal(clearedTurns[0]!.followups[0]!.text, CLEARED);

  // 仅有持久化排队项（无活跃 Run，如崩溃重启后待确认）时 RunBar 也必须浮现。
  const queuedItem: QueuedRunView = {
    id: 'q-crash',
    projectId: 'proj-1',
    workspaceId: 'ws-1',
    workspaceRoot: '/work/app',
    workspaceLabel: 'app',
    sessionId: null,
    taskId: null,
    turnId: null,
    input: '崩溃前排队任务',
    position: 1,
    state: 'queued',
    waitReason: null,
    runId: null,
    needsUserConfirm: true,
    createdAt: 1,
    updatedAt: 1,
    cancelledAt: null,
  };
  const queuedBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
    queuedRuns: [queuedItem],
    occupancy: { active: 2, max: 2 },
  });
  assert.equal(queuedBar.visible, true);
  if (queuedBar.visible) {
    assert.equal(queuedBar.state, 'queued');
    assert.equal(queuedBar.run, null);
    assert.equal(queuedBar.queuedRuns.length, 1);
    // 跨项目并发占用单源取自宿主 execution_occupancy，绝不因当前项目无活跃 Run 而误显 0/2。
    assert.deepEqual(queuedBar.occupancy, { active: 2, max: 2 });
    assert.match(queuedBar.detail, /确认启动/);
  }

  // 进行中 Run 收到 FollowUpUnsupported 时明确呈现二选一（requiresTwoChoice），绝不走重发循环回 submit_followup；
  // Run 结束后同一 unsupported 追问退化为普通「作为新 Run 重发」。
  const unsupportedLiveRun = makeRun({ id: 'run-live', status: { state: 'running' } });
  const liveUnsupportedTurns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [unsupportedLiveRun],
    taskRuns: [unsupportedLiveRun],
    activeDetail: makeDetail(unsupportedLiveRun, {
      followups: [fu({ id: 'fu-u', state: 'unsupported', reason: '当前 Provider 不支持运行中追问' })],
    }),
    live: {},
    showWorkspaceBadge: false,
  });
  assert.equal(liveUnsupportedTurns[0]!.followups[0]!.requiresTwoChoice, true);
  assert.equal(liveUnsupportedTurns[0]!.followups[0]!.canResend, false);

  const endedRun = makeRun({ id: 'run-ended', status: { state: 'completed' } });
  const endedUnsupportedTurns = projectChatTurns({
    projectId: 'proj-1',
    selectedSessionId: 'sess-1',
    isNewSession: false,
    projectRuns: [endedRun],
    taskRuns: [endedRun],
    activeDetail: makeDetail(endedRun, {
      followups: [fu({ id: 'fu-u2', state: 'unsupported', reason: '当前 Provider 不支持运行中追问' })],
    }),
    live: {},
    showWorkspaceBadge: false,
  });
  assert.equal(endedUnsupportedTurns[0]!.followups[0]!.requiresTwoChoice, false);
  assert.equal(endedUnsupportedTurns[0]!.followups[0]!.canResend, true);
});

test('票 175: projectFloatingRunBar surfaces 失联观测态 / 唤醒核对中 separately without overriding Run 已暂停 or 正在停止 labels', () => {
  const pausedRun = makeRun({
    id: 'run-paused-175',
    status: { state: 'running' },
    pause: {
      state: 'paused',
      pauseId: 'p-175',
      requestedAt: 1,
      pausedAt: 2,
      leaseReleasedAt: null,
      leaseHoldReason: null,
      resuming: false,
    },
  });
  const observingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [pausedRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
    gatewayStatus: {
      state: 'observingDisconnected',
      gatewayInstanceId: 'gw-1',
      pid: 99,
      protocolVersion: 19,
      nodeVersion: 'v24.0.0',
      capabilities: { agentProviders: [] },
      connectionEpoch: 2,
      missedHeartbeats: 3,
      detail: '连续 3 次心跳未应答',
    },
  });
  assert.equal(observingBar.visible, true);
  if (observingBar.visible) {
    assert.equal(observingBar.state, 'paused');
    assert.equal(observingBar.label, '已暂停');
    assert.equal(observingBar.canStop, true);
    assert.equal(observingBar.observation?.badge, '失联观测态');
  }

  const stoppingRun = makeRun({
    id: 'run-stopping-175',
    status: { state: 'running' },
    stopRequest: { requestedAt: 123, reason: '用户请求停止' },
  });
  const recheckingBar = projectFloatingRunBar({
    sessionTurns: [],
    projectRuns: [stoppingRun],
    targetWorkspaceId: 'ws-1',
    activeDetail: undefined,
    gatewayStatus: {
      state: 'rechecking',
      gatewayInstanceId: 'gw-1',
      pid: 99,
      protocolVersion: 19,
      nodeVersion: 'v24.0.0',
      capabilities: { agentProviders: [] },
      powerEpoch: 3,
      connectionEpoch: 3,
      detail: '唤醒核对中',
    },
  });
  assert.equal(recheckingBar.visible, true);
  if (recheckingBar.visible) {
    assert.equal(recheckingBar.state, 'stopPending');
    assert.equal(recheckingBar.observation?.badge, '唤醒核对中');
  }
});

function makeToolCall(over: Partial<RunDetail['toolCalls'][number]> = {}): RunDetail['toolCalls'][number] {
  return {
    id: 'tc-1',
    seq: 1,
    tool: 'read',
    command: 'src/a.ts',
    workspaceRoot: '/work/app',
    executor: 'seatbelt',
    supervisorPid: 100,
    processLeader: 100,
    grant: { readWrite: ['/work/app'], readOnly: [], denied: [], home: '/home', machServices: [], listen: [] },
    access: [],
    providerCallId: 'p1',
    modelCallId: 'm1',
    proposedBy: 'mr-1',
    resultRequestId: 'mr-2',
    requestedAt: 1000,
    endedAt: 1500,
    outputBytes: 64,
    state: { state: 'exited', exitCode: 0, signal: null },
    stopRequested: false,
    hostStop: null,
    collection: { state: 'collected', forced: false },
    userRelease: undefined,
    gitEffects: undefined,
    ...over,
  };
}

test('T181: groupChatToolSteps aggregates consecutive non-exempt ok steps with file target deduplication and breaks on exempt steps', () => {
  const proj = projectTurnTools({
    run: makeRun({ status: { state: 'running' }, endedAt: null }),
    toolCalls: [
      makeToolCall({ id: 't1', seq: 1, tool: 'read', command: 'src/a.ts' }),
      makeToolCall({ id: 't2', seq: 2, tool: 'read', command: 'src/a.ts' }),
      makeToolCall({ id: 't3', seq: 3, tool: 'read', command: 'src/b.ts' }),
      makeToolCall({ id: 't4', seq: 4, tool: 'bash', command: 'pnpm test' }),
      makeToolCall({
        id: 't5',
        seq: 5,
        tool: 'bash',
        command: 'pnpm lint',
        state: { state: 'exited', exitCode: 2, signal: null },
      }),
      makeToolCall({ id: 't6', seq: 6, tool: 'edit', command: 'src/c.ts' }),
    ],
    approvals: [],
    cleared: false,
  });

  assert.equal(proj.folded, false);
  assert.equal(proj.exposedEntries.length, 3);
  const first = proj.exposedEntries[0]!;
  assert.equal(first.kind, 'group');
  if (first.kind === 'group') {
    assert.equal(first.icon, 'activity');
    assert.equal(first.summary, '读取了 2 个文件，运行了 1 条命令');
    assert.equal(first.steps.length, 4);
  }
  const second = proj.exposedEntries[1]!;
  assert.equal(second.kind, 'single');
  if (second.kind === 'single') {
    assert.equal(second.step.id, 't5');
    assert.equal(second.step.exemptFromFold, true);
  }
  const third = proj.exposedEntries[2]!;
  assert.equal(third.kind, 'single');
  if (third.kind === 'single') {
    assert.equal(third.step.id, 't6');
  }
});

test('T181: projectTurnTools folds completed unblocked turn into TurnFold while exposing running, failed, drift-replan, and focused steps outside', () => {
  const completedRun = makeRun({ status: { state: 'completed' }, acceptedAt: 1000, endedAt: 3400 });
  assert.equal(shouldFoldTurnTools(completedRun, []), true);
  assert.equal(shouldFoldTurnTools(makeRun({ status: { state: 'running' } }), []), false);
  assert.equal(shouldFoldTurnTools(makeRun({ unsettledProcesses: 1 }), []), false);
  assert.equal(
    shouldFoldTurnTools(completedRun, [{ id: 'a1', state: { state: 'pending' } } as ApprovalView]),
    false,
    'pending approval must prevent TurnFold',
  );
  assert.equal(
    shouldFoldTurnTools(completedRun, [{ id: 'a2', state: { state: 'denied' } } as ApprovalView]),
    true,
    'non-pending approval allows TurnFold',
  );

  const focusedProj = projectTurnTools({
    run: completedRun,
    toolCalls: [
      makeToolCall({ id: 't1', seq: 1, tool: 'read', command: 'a.ts' }),
      makeToolCall({ id: 't2', seq: 2, tool: 'read', command: 'b.ts' }),
      makeToolCall({ id: 't3', seq: 3, tool: 'edit', command: 'c.ts' }),
      makeToolCall({
        id: 't4',
        seq: 4,
        tool: 'bash',
        command: 'pnpm test',
        state: { state: 'notStarted', detail: '暂停恢复磁盘变化重规划' },
        collection: null,
      }),
    ],
    approvals: [],
    cleared: false,
    focusedToolCallId: 't3',
  });

  assert.equal(focusedProj.folded, true);
  assert.equal(focusedProj.foldTitle, '用时 2.4s');
  assert.equal(focusedProj.foldedEntries.length, 1);
  assert.equal(focusedProj.foldedEntries[0]!.kind, 'group');
  assert.deepEqual(
    focusedProj.exposedSteps.map((s) => s.id),
    ['t3', 't4'],
    'focused step and drift-replan failed step must stay exposed outside TurnFold',
  );

  // Single-category group reuses that category icon
  const singleCatGroup = groupChatToolSteps(
    focusedProj.foldedEntries[0]!.kind === 'group' ? focusedProj.foldedEntries[0]!.steps : [],
  );
  assert.equal(singleCatGroup[0]!.kind, 'group');
  if (singleCatGroup[0]!.kind === 'group') {
    assert.equal(singleCatGroup[0]!.icon, 'file');
    assert.equal(singleCatGroup[0]!.summary, '读取了 2 个文件');
  }
});

test('T181: findAutoConfirmQueueIds triggers once for newly seen needsUserConfirm items', () => {
  const q1 = { id: 'q-1', needsUserConfirm: false } as QueuedRunView;
  const q2 = { id: 'q-2', needsUserConfirm: true } as QueuedRunView;
  const q3 = { id: 'q-3', needsUserConfirm: true } as QueuedRunView;
  assert.deepEqual(findAutoConfirmQueueIds([q1, q2, q3], new Set()), ['q-2', 'q-3']);
  assert.deepEqual(findAutoConfirmQueueIds([q1, q2, q3], new Set(['q-2'])), ['q-3']);
  assert.deepEqual(findAutoConfirmQueueIds([q1, q2], new Set(['q-2'])), []);
});

test('T181: composerPlaceholderState and resolveComposerPrimaryButton cover all 3 placeholder states and send/stop button matrix', () => {
  assert.deepEqual(composerPlaceholderState(false, false), {
    placeholder: '说说你想做什么',
    ariaLabel: '说说你想做什么',
  });
  assert.deepEqual(composerPlaceholderState(false, true), {
    placeholder: '继续这个任务，或说一个新目标',
    ariaLabel: '继续这个任务，或说一个新目标',
  });
  assert.deepEqual(composerPlaceholderState(true, true), {
    placeholder: '补充说明，或排一个后续请求',
    ariaLabel: '补充说明，或排一个后续请求',
  });

  const liveRun = makeRun({ status: { state: 'running' }, stopRequest: null, unsettledProcesses: 0 });
  const stoppingRun = makeRun({
    status: { state: 'running' },
    stopRequest: { requestedAt: 100, reason: '用户停止' },
    unsettledProcesses: 0,
  });

  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: liveRun, input: '', sendEnabled: false }), {
    mode: 'stop',
    ariaLabel: '停止当前执行',
    disabled: false,
  });
  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: liveRun, input: '   \n ', sendEnabled: false }), {
    mode: 'stop',
    ariaLabel: '停止当前执行',
    disabled: false,
  });
  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: liveRun, input: '请加个单测', sendEnabled: true }), {
    mode: 'send',
    ariaLabel: '追加指示',
    disabled: false,
  });
  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: stoppingRun, input: '', sendEnabled: false }), {
    mode: 'send',
    ariaLabel: '追加指示',
    disabled: true,
  });
  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: undefined, input: '开始', sendEnabled: true }), {
    mode: 'send',
    ariaLabel: '发送',
    disabled: false,
  });
  assert.deepEqual(resolveComposerPrimaryButton({ activeRun: undefined, input: '', sendEnabled: false }), {
    mode: 'send',
    ariaLabel: '发送',
    disabled: true,
  });
});

test('T181: projectVerificationStrip exposes single-source passed/failed/unverified counts from reportView', () => {
  const view = {
    taskId: 'task-1',
    workspaceId: 'ws-1',
    workspaceLabel: 'app',
    workspaceRemoved: false,
    plan: { version: 1, origin: { kind: 'discovered', turnId: 't1' }, items: [] },
    selection: [],
    latest: [],
    problems: [],
    acceptances: [],
    repair: {
      startedAt: null,
      limit: { rounds: 3, minutes: 30, modelRequests: 20 },
      used: { rounds: 0, minutes: 0, modelRequests: 0 },
      stalled: 0,
      stop: null,
      grants: [],
    },
    report: {
      planVersion: 1,
      conclusion: 'failed',
      gaps: ['test'],
      unsaved: [],
      items: [
        {
          itemKey: 'lint',
          kind: 'lint',
          necessity: 'required',
          conclusion: 'passed',
          basis: 'ok',
          stale: [],
          held: null,
        },
        {
          itemKey: 'test',
          kind: 'test',
          necessity: 'required',
          conclusion: 'failed',
          basis: 'err',
          stale: [],
          held: null,
        },
        {
          itemKey: 'req',
          kind: 'requirement',
          necessity: 'required',
          conclusion: 'unverified',
          basis: 'wait',
          stale: [],
          held: null,
        },
      ],
    },
  } as unknown as VerificationView;

  const strip = projectVerificationStrip(view, 'task-1');
  assert.equal(strip.shown, true);
  assert.deepEqual(strip.counts, { passed: 1, failed: 1, unverified: 1 });
  assert.deepEqual(projectVerificationStrip(null, 'task-1').counts, { passed: 0, failed: 0, unverified: 0 });
});

test('T181-R1-001: toolRecordFetchKey & shouldFetchToolRecord prevent failure loops and refetch once when outputBytes arrives', () => {
  const pendingKey = toolRecordFetchKey('tc-1', null);
  const readyKey = toolRecordFetchKey('tc-1', 128);
  assert.equal(pendingKey, 'tc-1:pending');
  assert.equal(readyKey, 'tc-1:128');

  assert.equal(
    shouldFetchToolRecord({
      open: false,
      cleared: false,
      loading: false,
      fetchKey: pendingKey,
      lastAttemptedKey: null,
    }),
    false,
  );
  assert.equal(
    shouldFetchToolRecord({ open: true, cleared: true, loading: false, fetchKey: pendingKey, lastAttemptedKey: null }),
    false,
  );
  assert.equal(
    shouldFetchToolRecord({ open: true, cleared: false, loading: true, fetchKey: pendingKey, lastAttemptedKey: null }),
    false,
  );
  assert.equal(
    shouldFetchToolRecord({ open: true, cleared: false, loading: false, fetchKey: pendingKey, lastAttemptedKey: null }),
    true,
    'first open triggers fetch',
  );
  assert.equal(
    shouldFetchToolRecord({
      open: true,
      cleared: false,
      loading: false,
      fetchKey: pendingKey,
      lastAttemptedKey: pendingKey,
    }),
    false,
    'same key after failure or null-output cache must not auto-loop when loading resets',
  );
  assert.equal(
    shouldFetchToolRecord({
      open: true,
      cleared: false,
      loading: false,
      fetchKey: readyKey,
      lastAttemptedKey: pendingKey,
    }),
    true,
    'when tool finishes and outputBytes becomes non-null, must refetch once',
  );
  assert.equal(
    shouldFetchToolRecord({
      open: true,
      cleared: false,
      loading: false,
      fetchKey: readyKey,
      lastAttemptedKey: readyKey,
    }),
    false,
    'after refetching with readyKey, must stay idle',
  );
});

test('T181-R1-007: summarizeToolGroup counts each cleared read step distinctly instead of deduplicating CLEARED text', () => {
  const proj = projectTurnTools({
    run: makeRun({ status: { state: 'running' }, endedAt: null }),
    toolCalls: [
      makeToolCall({ id: 'tc-c1', seq: 1, tool: 'read', command: 'src/a.ts' }),
      makeToolCall({ id: 'tc-c2', seq: 2, tool: 'read', command: 'src/b.ts' }),
      makeToolCall({ id: 'tc-c3', seq: 3, tool: 'read', command: 'src/c.ts' }),
    ],
    approvals: [],
    cleared: true,
  });

  assert.equal(proj.exposedEntries.length, 1);
  const entry = proj.exposedEntries[0]!;
  assert.equal(entry.kind, 'group');
  if (entry.kind === 'group') {
    assert.equal(entry.summary, '读取了 3 个文件');
  }
});

test('T181-R1-009: projectTurnTools does not merge non-contiguous regular steps across an exempt step when folding', () => {
  const completedRun = makeRun({ status: { state: 'completed' }, acceptedAt: 1000, endedAt: 4000 });
  const proj = projectTurnTools({
    run: completedRun,
    toolCalls: [
      makeToolCall({ id: 't1', seq: 1, tool: 'read', command: 'a.ts' }),
      makeToolCall({ id: 't2', seq: 2, tool: 'read', command: 'b.ts' }),
      makeToolCall({
        id: 't3',
        seq: 3,
        tool: 'bash',
        command: 'pnpm test',
        state: { state: 'exited', exitCode: 1, signal: null },
      }),
      makeToolCall({ id: 't4', seq: 4, tool: 'read', command: 'c.ts' }),
      makeToolCall({ id: 't5', seq: 5, tool: 'read', command: 'd.ts' }),
    ],
    approvals: [],
    cleared: false,
  });

  assert.equal(proj.folded, true);
  assert.equal(proj.foldedEntries.length, 2, 'regular segments separated by an exempt step must remain distinct');
  assert.equal(proj.foldedEntries[0]!.kind, 'group');
  assert.equal(proj.foldedEntries[1]!.kind, 'group');
  if (proj.foldedEntries[0]!.kind === 'group' && proj.foldedEntries[1]!.kind === 'group') {
    assert.deepEqual(
      proj.foldedEntries[0]!.steps.map((s) => s.id),
      ['t1', 't2'],
    );
    assert.deepEqual(
      proj.foldedEntries[1]!.steps.map((s) => s.id),
      ['t4', 't5'],
    );
  }
  assert.deepEqual(
    proj.exposedSteps.map((s) => s.id),
    ['t3'],
  );

  // When all steps in a completed turn are exempt, folded must stay false.
  const allExemptProj = projectTurnTools({
    run: completedRun,
    toolCalls: [
      makeToolCall({
        id: 't-only-fail',
        seq: 1,
        tool: 'bash',
        command: 'pnpm test',
        state: { state: 'exited', exitCode: 1, signal: null },
      }),
    ],
    approvals: [],
    cleared: false,
  });
  assert.equal(allExemptProj.folded, false);
  assert.equal(allExemptProj.exposedEntries.length, 1);
});

test('T181-R1-003 & R1-009: shouldRestoreRunBarFocus and formatRunBarCounts enforce focus-return and counter formatting contracts', () => {
  const insideNode = { id: 'inside' };
  const triggerNode = { id: 'trigger' };
  const outsideNode = { id: 'outside' };
  const pop = { contains: (n: { id: string }) => n === insideNode };
  const trigger = { contains: (n: { id: string }) => n === triggerNode };

  assert.equal(shouldRestoreRunBarFocus(insideNode, pop, trigger), true);
  assert.equal(shouldRestoreRunBarFocus(triggerNode, pop, trigger), true);
  assert.equal(shouldRestoreRunBarFocus(outsideNode, pop, trigger), false);
  assert.equal(shouldRestoreRunBarFocus(null, pop, trigger), false);
  assert.equal(shouldRestoreRunBarFocus(triggerNode, null, trigger), true);
  assert.equal(shouldRestoreRunBarFocus(insideNode, pop, null), true);
  assert.equal(shouldRestoreRunBarFocus(outsideNode, null, null), false);

  assert.equal(formatRunBarCounts({ occupancy: undefined, queuedCount: 0, pendingFollowupCount: 0 }), '');
  assert.equal(formatRunBarCounts({ occupancy: undefined, queuedCount: 1, pendingFollowupCount: 0 }), '排队 1');
  assert.equal(
    formatRunBarCounts({ occupancy: { active: 1, max: 2 }, queuedCount: 3, pendingFollowupCount: 1 }),
    '并发 1/2 · 排队 3 · 追问待生效 1',
  );
});

test('T181-R1-006: FloatingRunBar, ChatComposer, ChatStreamView, ChatTurnControls, and chat.css uphold UI & token contracts', () => {
  const runBarSrc = readFileSync(new URL('./FloatingRunBar.tsx', import.meta.url), 'utf8');
  const composerSrc = readFileSync(new URL('./ChatComposer.tsx', import.meta.url), 'utf8');
  const streamSrc = readFileSync(new URL('./ChatStreamView.tsx', import.meta.url), 'utf8');
  const controlsSrc = readFileSync(new URL('./ChatTurnControls.tsx', import.meta.url), 'utf8');
  const chatCss = readFileSync(new URL('./chat.css', import.meta.url), 'utf8');
  const tokensCss = readFileSync(new URL('../tokens.css', import.meta.url), 'utf8');

  // FloatingRunBar contracts: single row, popover, popoverNav reuse, aria-controls, queue actions, note modifier
  assert.match(runBarSrc, /du-runbar-row/);
  assert.match(runBarSrc, /du-runbar-pop/);
  assert.match(runBarSrc, /findAutoConfirmQueueIds/);
  assert.match(runBarSrc, /isOutsidePopover/);
  assert.match(runBarSrc, /handlePopoverKeyDown/);
  assert.match(runBarSrc, /aria-controls=/);
  assert.match(runBarSrc, /onConfirm\(item\.id\)/);
  assert.match(runBarSrc, /onReorder\(item\.id,\s*'up'\)/);
  assert.match(runBarSrc, /onReorder\(item\.id,\s*'down'\)/);
  assert.match(runBarSrc, /onCancel\(item\.id\)/);
  assert.match(runBarSrc, /du-runbar-qi-note/);

  // ChatComposer contracts: no legacy bar/native controls, ActionMenu width/focus/aria-haspopup, instructions aria-pressed, 3-state placeholder & send/stop
  assert.doesNotMatch(composerSrc, /ComposerWorkspaceBar/);
  assert.doesNotMatch(composerSrc, /<select\b/);
  assert.doesNotMatch(composerSrc, /type="checkbox"/);
  assert.match(composerSrc, /du-composer-ws-menu/);
  assert.match(composerSrc, /du-chip-readonly/);
  assert.match(composerSrc, /du-chip-active/);
  assert.match(composerSrc, /aria-haspopup="menu"/);
  assert.match(composerSrc, /e\.currentTarget/);
  assert.match(composerSrc, /useCallback/);
  assert.match(composerSrc, /aria-pressed=\{instructionsToggle\.enabled\}/);
  assert.match(composerSrc, /composerPlaceholderState/);
  assert.match(composerSrc, /resolveComposerPrimaryButton/);
  assert.match(composerSrc, /du-send du-send-stop/);

  // ChatStreamView contracts: warningText outside collapsible body, no overridden du-out text-err/text-muted, trace .du-link, followup .du-meta-wrap, tool loader guard
  assert.match(streamSrc, /du-tool-warn/);
  assert.doesNotMatch(streamSrc, /du-out\s+text-(err|muted)/);
  assert.match(streamSrc, /className="du-link"/);
  assert.match(streamSrc, /du-meta\s+du-meta-wrap/);
  assert.match(streamSrc, /shouldFetchToolRecord/);
  assert.match(streamSrc, /let cancelled = false/);
  const warnIdx = streamSrc.indexOf('du-tool-warn');
  const bodyIdx = streamSrc.indexOf('du-tool-body');
  assert.ok(
    warnIdx > 0 && bodyIdx > 0 && warnIdx < bodyIdx,
    'warningText must render above/outside collapsible .du-tool-body',
  );

  // ChatTurnControls contracts: ApprovalCard footer wraps on narrow screens
  assert.match(controlsSrc, /du-perm-f\s+du-perm-f-wrap/);

  // chat.css contracts: every var(--...) used in chat.css must be defined in tokens.css
  const definedTokens = new Set([...tokensCss.matchAll(/(--[a-z0-9-]+)\s*:/gi)].map((m) => m[1]!));
  const usedTokens = [...chatCss.matchAll(/var\((--[a-z0-9-]+)\)/gi)].map((m) => m[1]!);
  assert.ok(usedTokens.length > 0, 'chat.css should reference design tokens from tokens.css');
  for (const token of usedTokens) {
    assert.ok(definedTokens.has(token), `chat.css references undefined token ${token}`);
  }
});

test('T181-R2-001 & R2-002: unsettled cleanup resets attempted key/loading without looping settled fetches, and readonly chip hover beats base .du-chip', () => {
  const keyA = toolRecordFetchKey('tc-1', null);
  const keyB = toolRecordFetchKey('tc-1', 256);

  // StrictMode Pass 1 cleanup / mid-flight collapse: unsettled request with matching key resets to null so Pass 2 / re-expand refetches.
  const afterUnsettled = nextAttemptedKeyOnCleanup(keyA, keyA, false);
  assert.equal(afterUnsettled, null);
  assert.equal(
    shouldFetchToolRecord({
      open: true,
      cleared: false,
      loading: false,
      fetchKey: keyA,
      lastAttemptedKey: afterUnsettled,
    }),
    true,
    'StrictMode Pass 2 or re-expand after mid-flight cancel must refetch',
  );

  // Unsettled cleanup for an older fetchKey must not clobber a newer key.
  assert.equal(nextAttemptedKeyOnCleanup(keyB, keyA, false), keyB);
  assert.equal(nextAttemptedKeyOnCleanup(null, keyA, false), null);

  // Settled request (success or IPC error): cleanup preserves lastAttemptedKey so re-expanding does not auto-loop.
  const afterSettled = nextAttemptedKeyOnCleanup(keyA, keyA, true);
  assert.equal(afterSettled, keyA);
  assert.equal(
    shouldFetchToolRecord({
      open: true,
      cleared: false,
      loading: false,
      fetchKey: keyA,
      lastAttemptedKey: afterSettled,
    }),
    false,
    'settled request must remain recorded across cleanup to avoid retry loops',
  );
  assert.equal(nextAttemptedKeyOnCleanup(keyB, keyA, true), keyB);

  // Source contracts for ChatStreamView loader cleanup & chat.css readonly hover specificity.
  const streamSrc = readFileSync(new URL('./ChatStreamView.tsx', import.meta.url), 'utf8');
  const chatCss = readFileSync(new URL('./chat.css', import.meta.url), 'utf8');

  assert.match(streamSrc, /let settled = false/);
  assert.match(streamSrc, /settled = true/);
  assert.match(streamSrc, /nextAttemptedKeyOnCleanup\(lastAttemptedKeyRef\.current,\s*fetchKey,\s*settled\)/);
  assert.match(
    streamSrc,
    /return \(\) => \{\s*cancelled = true;\s*loadingRef\.current = false;\s*setLoading\(false\);\s*lastAttemptedKeyRef\.current = nextAttemptedKeyOnCleanup\(/,
  );
  assert.match(
    streamSrc,
    /if \(step\.cleared\) \{\s*lastAttemptedKeyRef\.current = null;\s*loadingRef\.current = false;\s*setLoading\(false\);\s*return;\s*\}/,
  );

  assert.match(chatCss, /\.du-chip\.du-chip-readonly:hover:not\(:disabled\)\s*\{/);
});
