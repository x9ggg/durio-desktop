import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type {
  AttemptView,
  ModelRequestView,
  PriceBook,
  ProviderBinding,
  RunDetail,
  RunSummary,
  ToolCallView,
} from '@durio/protocol';
import { RIGHT_PANEL_TABS } from '../shell/shellState.ts';
import {
  INITIAL_RIGHT_PANEL_WIDTH,
  RIGHT_PANEL_WIDTH_STANDARD,
  RIGHT_PANEL_WIDTH_WIDE,
  filterBranchRows,
  isRightPanelWide,
  nextExpandedStepIdsOnFocus,
  prepareTraceJump,
  projectProcessTab,
  projectUsageTab,
  resolveRightPanelWidth,
  setRightPanelAutoWide,
  shouldAutoExpandFocusedStep,
  toggleRightPanelWidth,
} from './rightPanelModel.ts';

const EMPTY_BOOK: PriceBook = { rules: [], rates: [] };

const SAMPLE_BOOK: PriceBook = {
  rules: [
    {
      serviceId: 7,
      modelService: 'OpenAI',
      modelId: 'gpt-5',
      protocol: 'openai-responses',
      version: 1,
      currency: 'USD',
      inputPerMtok: '2.5',
      cachedInputPerMtok: '0.25',
      outputPerMtok: '10',
      effectiveAt: 1,
      note: '官方价目',
      savedAt: 100,
      priceBookRevision: 3,
    },
  ],
  rates: [],
};

const BINDING: ProviderBinding = {
  serviceId: 7,
  agentProvider: 'pi',
  sdkPackage: '@earendil-works/pi',
  sdkVersion: '1.0.0',
  adapterVersion: '1',
  modelService: 'OpenAI',
  modelId: 'gpt-5',
  protocol: 'openai-responses',
  upstreamBaseUrl: 'https://api.example.com/v1',
  relayEndpoint: 'http://127.0.0.1:9999',
  credentialSource: '钥匙串 · openai',
  modelSource: { kind: 'settings', revision: 4 },
  parameters: null,
};

function makeRun(overrides: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    projectId: 'proj-1',
    workspaceId: 'ws-1',
    workspaceRoot: '/work/demo',
    workspaceLabel: 'demo',
    workspaceRemoved: false,
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    input: '检查构建并提交改动',
    output: '已完成检查',
    status: { state: 'completed' },
    pause: null,
    stopRequest: null,
    unsettledProcesses: 0,
    traceGap: null,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
    acceptedAt: 1000,
    endedAt: 2000,
    modelRequestCount: 2,
    ...overrides,
  };
}

function makeAttempt(overrides: Partial<AttemptView> = {}): AttemptView {
  return {
    id: 'att-1',
    attemptNo: 1,
    method: 'POST',
    path: '/responses',
    state: 'completed',
    recordedAt: 1000,
    sentAt: 1010,
    credentialVersion: 'v1',
    priceBookRevision: 3,
    httpStatus: 200,
    endedAt: 1500,
    usage: {
      finalReport: {
        raw: '{}',
        source: 'response.completed',
        inputTokens: 1200,
        cachedInputTokens: 400,
        outputTokens: 300,
        reasoningTokens: null,
        totalTokens: 1500,
      },
      snapshot: null,
      late: null,
    },
    error: null,
    hasResponseRecord: true,
    ...overrides,
  };
}

function makeToolCall(overrides: Partial<ToolCallView> = {}): ToolCallView {
  return {
    id: 'tc-1',
    seq: 1,
    providerCallId: 'p-1',
    modelCallId: 'm-1',
    tool: 'shell',
    command: 'pnpm test && git commit -m "fix"',
    workspaceRoot: '/work/demo',
    executor: 'executionSupervisor',
    supervisorPid: 4321,
    grant: {
      readWrite: ['/work/demo'],
      readOnly: ['/usr'],
      home: '/Users/dev',
      denied: ['~/.ssh'],
      machServices: [],
      listen: [],
    },
    access: [],
    proposedBy: 'req-1',
    resultRequestId: 'req-2',
    state: { state: 'exited', exitCode: 0, signal: null },
    stopRequested: false,
    hostStop: null,
    processLeader: 4321,
    collection: null,
    requestedAt: 1100,
    endedAt: 1400,
    outputBytes: 512,
    gitEffects: {
      state: 'changed',
      attributionUncertain: false,
      effects: [{ kind: 'newCommit', sha: '2222222' }],
      startedAt: 1100,
      endedAt: 1400,
    },
    ...overrides,
  };
}

function makeDetail(overrides: Partial<RunDetail> = {}): RunDetail {
  const requests: ModelRequestView[] = [
    { id: 'req-1', seq: 1, attempts: [makeAttempt()], sourceToolCallIds: [] },
    {
      id: 'req-2',
      seq: 2,
      attempts: [
        makeAttempt({
          id: 'att-2',
          usage: { finalReport: null, snapshot: null, late: null },
        }),
      ],
      sourceToolCallIds: ['tc-1'],
    },
  ];
  return {
    run: makeRun(),
    binding: BINDING,
    modelRequests: requests,
    toolCalls: [makeToolCall()],
    changeBatches: [],
    turn: {
      id: 'turn-1',
      gateChoice: null,
      context: [
        {
          ordinal: 1,
          role: 'globalInstructions',
          path: null,
          lines: null,
          version: null,
          state: { state: 'sent', snapshot: 'snap-1', bytes: 240, truncated: false },
        },
        {
          ordinal: 2,
          role: 'attachment',
          workspaceId: 'ws-1',
          workspaceLabel: 'demo',
          path: 'src/index.ts',
          lines: null,
          version: null,
          state: { state: 'sent', snapshot: 'snap-2', bytes: 800, truncated: false },
        },
      ],
    },
    approvals: [],
    controls: [],
    followups: [],
    ...overrides,
  };
}

test('right panel exposes strictly 4 real tabs (改动/验证/过程/用量) with zero placeholder tabs', () => {
  assert.deepEqual(
    RIGHT_PANEL_TABS.map((t) => [t.id, t.label]),
    [
      ['changes', '改动'],
      ['verification', '验证'],
      ['process', '过程'],
      ['usage', '用量'],
    ],
  );
  for (const tab of RIGHT_PANEL_TABS) {
    assert.ok(!tab.label.includes('子智能体'), 'must not include placeholder subagent tab');
  }
});

test('right panel width state toggles 320px/440px manually and auto-widens on inline diff or detail expansion', () => {
  // Default is standard 320px.
  assert.equal(isRightPanelWide(INITIAL_RIGHT_PANEL_WIDTH), false);
  const initial = resolveRightPanelWidth(INITIAL_RIGHT_PANEL_WIDTH);
  assert.equal(initial.wide, false);
  assert.equal(initial.widthPx, RIGHT_PANEL_WIDTH_STANDARD);
  assert.equal(initial.autoWidened, false);
  assert.match(initial.toggleLabel, /440px/);

  // Auto-wide (e.g. opening inline Diff) widens to 440px.
  const autoOpen = setRightPanelAutoWide(INITIAL_RIGHT_PANEL_WIDTH, true);
  const resolvedAuto = resolveRightPanelWidth(autoOpen);
  assert.equal(resolvedAuto.wide, true);
  assert.equal(resolvedAuto.widthPx, RIGHT_PANEL_WIDTH_WIDE);
  assert.equal(resolvedAuto.autoWidened, true);
  assert.match(resolvedAuto.toggleLabel, /320px/);

  // User manually shrinking while auto-wide collapses to 320px without losing track of autoWide.
  const shrunk = toggleRightPanelWidth(autoOpen);
  assert.equal(isRightPanelWide(shrunk), false);
  assert.equal(resolveRightPanelWidth(shrunk).widthPx, 320);

  // Manual standard override while autoWide is false must remain standard when autoWide turns true.
  const manualStandard = { mode: 'standard' as const, autoWide: false };
  assert.equal(isRightPanelWide(setRightPanelAutoWide(manualStandard, true)), false);

  // Closing Diff resets manual standard override back to auto so the next Diff opens wide again.
  const afterClose = setRightPanelAutoWide(shrunk, false);
  assert.equal(isRightPanelWide(afterClose), false);
  assert.equal(isRightPanelWide(setRightPanelAutoWide(afterClose, true)), true);

  // Manual pin to 440px stays 440px even when auto-wide source closes.
  const pinned = toggleRightPanelWidth(INITIAL_RIGHT_PANEL_WIDTH);
  assert.equal(isRightPanelWide(pinned), true);
  assert.equal(resolveRightPanelWidth(pinned).autoWidened, false);
  assert.equal(setRightPanelAutoWide(pinned, false), pinned, 'idempotent autoWide keeps reference');
  const pinnedAfterDiffClose = setRightPanelAutoWide(setRightPanelAutoWide(pinned, true), false);
  assert.equal(isRightPanelWide(pinnedAfterDiffClose), true);
  assert.equal(isRightPanelWide(toggleRightPanelWidth(pinnedAfterDiffClose)), false);
});

test('projectProcessTab projects Run steps, tool calls, Git effects, unsettled processes, pending approvals, and RulesList scope', () => {
  const empty = projectProcessTab({ detail: undefined, loading: false, rulesWorkspaceId: 'ws-fallback' });
  assert.equal(empty.status, 'empty');
  assert.equal(empty.pendingApprovalCount, 0);
  assert.equal(empty.rulesWorkspaceId, 'ws-fallback');
  assert.equal(empty.traceTargetRun, null);

  const loading = projectProcessTab({ detail: undefined, loading: true, rulesWorkspaceId: 'ws-fallback' });
  assert.equal(loading.status, 'loading');

  const detail = makeDetail({
    run: makeRun({
      unsettledProcesses: 2,
      stopRequest: { requestedAt: 1900, reason: '用户停止' },
    }),
    toolCalls: [
      makeToolCall({
        gitEffects: {
          state: 'changed',
          attributionUncertain: true,
          effects: [{ kind: 'newCommit', sha: '2222222' }],
          startedAt: 1100,
          endedAt: 1400,
        },
      }),
    ],
    approvals: [
      {
        id: 'ap-1',
        runId: 'run-1',
        toolCallId: 'tc-1',
        command: 'cat /etc/hosts',
        resources: [{ requested: '/etc/hosts', resolved: '/etc/hosts', action: 'read' }],
        purpose: '检查配置',
        ruleVersion: 1,
        requestedAt: 1100,
        expiresAt: 2000,
        state: { state: 'pending' },
      },
      {
        id: 'ap-1b',
        runId: 'run-1',
        toolCallId: 'tc-1',
        command: 'cat /etc/resolv.conf',
        resources: [{ requested: '/etc/resolv.conf', resolved: '/etc/resolv.conf', action: 'read' }],
        purpose: '检查 DNS',
        ruleVersion: 1,
        requestedAt: 1102,
        expiresAt: 2000,
        state: { state: 'pending' },
      },
      {
        id: 'ap-2',
        runId: 'run-1',
        toolCallId: 'tc-1',
        command: 'cat /tmp/ok',
        resources: [{ requested: '/tmp/ok', resolved: '/tmp/ok', action: 'read' }],
        purpose: '读取日志',
        ruleVersion: 1,
        requestedAt: 1105,
        expiresAt: 2000,
        state: { state: 'approved', decidedAt: 1110, savedAsRule: false },
      },
    ],
  });
  const ready = projectProcessTab({
    detail,
    loading: false,
    rulesWorkspaceId: 'ws-fallback',
    focusedToolCallId: 'tc-1',
  });

  assert.equal(ready.status, 'ready');
  assert.equal(ready.runId, 'run-1');
  assert.equal(ready.pendingApprovalCount, 2);
  assert.equal(ready.rulesWorkspaceId, 'ws-1');
  assert.equal(ready.traceTargetRun?.id, 'run-1');
  assert.ok(ready.bindingFacts.length > 0);
  assert.deepEqual(
    ready.metrics.map((m) => [m.label, m.value]),
    [
      ['模型请求', '2'],
      ['工具调用', '1'],
      ['改动批次', '0'],
      ['控制记录', '0'],
    ],
  );
  assert.equal(ready.toolSteps.length, 1);
  assert.equal(ready.toolSteps[0]?.id, 'tc-1');
  assert.equal(ready.toolSteps[0]?.focused, true);
  assert.match(ready.toolSteps[0]?.label ?? '', /ToolCall #1/);
  assert.deepEqual(ready.toolSteps[0]?.gitEffectBadges, ['发生在该 ToolCall 期间：新提交 2222222', '归属不确定']);
  assert.ok(ready.unsettledNotice?.includes('2'), 'must surface unsettled process count');

  // Content-cleared run must never leak raw command text.
  const clearedDetail = makeDetail({
    run: makeRun({ contentClearedAt: 3000 }),
  });
  const clearedView = projectProcessTab({ detail: clearedDetail, loading: false });
  assert.ok(!clearedView.toolSteps[0]?.commandSummary.includes('pnpm test'), 'cleared run must mask tool command');
});

test('projectUsageTab honors missing != 0, surfaces ContextBreakdown, and carries reference price book口径', () => {
  const empty = projectUsageTab({ detail: undefined, loading: false, book: EMPTY_BOOK });
  assert.equal(empty.status, 'empty');
  assert.equal(empty.traceTargetRun, null);
  assert.match(empty.priceBookNote, /未配置/);

  const loading = projectUsageTab({
    detail: undefined,
    loading: true,
    book: { rules: [{ ...SAMPLE_BOOK.rules[0]!, priceBookRevision: null }], rates: [] },
    bookError: 'price book unavailable',
  });
  assert.equal(loading.status, 'loading');
  assert.equal(loading.error, 'price book unavailable');
  assert.match(loading.priceBookNote, /1 条价格规则/);
  assert.ok(!loading.priceBookNote.includes('最新修订'));

  const revOne = projectUsageTab({
    detail: undefined,
    loading: false,
    book: { rules: [{ ...SAMPLE_BOOK.rules[0]!, priceBookRevision: 1 }], rates: [] },
  });
  assert.match(revOne.priceBookNote, /最新修订 r1/);

  const detail = makeDetail();
  const ready = projectUsageTab({
    detail,
    loading: false,
    book: {
      rules: [
        { ...SAMPLE_BOOK.rules[0]!, version: 2, priceBookRevision: 3 },
        { ...SAMPLE_BOOK.rules[0]!, priceBookRevision: 1 },
        { ...SAMPLE_BOOK.rules[0]!, version: 3, priceBookRevision: null },
      ],
      rates: [],
    },
  });
  assert.equal(ready.status, 'ready');
  assert.equal(ready.run?.id, 'run-1');
  assert.equal(ready.traceTargetRun?.id, 'run-1');
  assert.match(ready.taskScopeNote, /Task/);
  assert.match(ready.requestScopeNote, /请求/);
  assert.match(ready.priceBookNote, /3 条价格规则 · 最新修订 r3/);

  // ContextBreakdown is projected directly from turnContextView.
  assert.ok(ready.contextBreakdown?.shown, 'context breakdown must be projected');
  assert.equal(ready.contextBreakdown?.buckets.length, 2);

  // Request #1 has finalReport; Request #2 has missing usage -> must say 未知 / 服务商未返回, never 0!
  assert.equal(ready.requests.length, 2);
  const req1 = ready.requests[0]!;
  const req2 = ready.requests[1]!;
  assert.equal(req1.seq, 1);
  assert.match(req1.summary.coverage, /1 次 Attempt 都有最终 usage 报告/);
  assert.ok(req1.summary.cost.some((line) => line.includes('参考费用（估算，非实际扣款）：USD')));
  assert.ok(req1.costVersionLines.some((line) => line.includes('价格规则 v3')));

  assert.equal(req2.seq, 2);
  assert.match(req2.sources, /#1/);
  assert.match(req2.summary.coverage, /服务商未返回/);
  for (const [, val] of req2.summary.rows) {
    assert.equal(val, '未知', 'missing usage must report 未知, never 0');
  }
});

test('prepareTraceJump locks onto the current Run and clears conflicting trace workspace filter', () => {
  const run = makeRun({ id: 'run-42', workspaceId: 'ws-2' });

  const withConflict = prepareTraceJump(run, 'ws-1');
  assert.deepEqual(withConflict, {
    nextRoute: 'trace',
    pinRun: run,
    clearWorkspaceFilter: true,
  });

  const matchingFilter = prepareTraceJump(run, 'ws-2');
  assert.deepEqual(matchingFilter, {
    nextRoute: 'trace',
    pinRun: run,
    clearWorkspaceFilter: false,
  });

  const noRun = prepareTraceJump(null, 'ws-1');
  assert.deepEqual(noRun, {
    nextRoute: 'trace',
    pinRun: null,
    clearWorkspaceFilter: false,
  });
});

test('rightPanelModel inspects tool.gitEffects and attemptCost structurally without Chinese string-scraping', () => {
  const modelSrc = readFileSync(new URL('./rightPanelModel.ts', import.meta.url), 'utf8');
  assert.doesNotMatch(modelSrc, /key === ['"]Git 效果['"]/, 'must not scrape Git 效果 fact keys by Chinese string');
  assert.doesNotMatch(
    modelSrc,
    /line\.startsWith\(['"]价格规则['"]\)/,
    'must not scrape cost version lines by Chinese prefix',
  );

  // All ToolGitEffects states: null, unchanged, notCollected, changed (certain vs uncertain).
  const detail = makeDetail({
    toolCalls: [
      makeToolCall({ id: 'tc-none', seq: 1, gitEffects: undefined }),
      makeToolCall({
        id: 'tc-unchanged',
        seq: 2,
        gitEffects: { state: 'unchanged', startedAt: 1, endedAt: 2 },
      }),
      makeToolCall({
        id: 'tc-not-collected',
        seq: 3,
        gitEffects: { state: 'notCollected', detail: '不是 Git 仓库' },
      }),
      makeToolCall({
        id: 'tc-certain',
        seq: 4,
        gitEffects: {
          state: 'changed',
          attributionUncertain: false,
          effects: [{ kind: 'newCommit', sha: 'aaaaaaa' }],
          startedAt: 1,
          endedAt: 2,
        },
      }),
      makeToolCall({
        id: 'tc-uncertain',
        seq: 5,
        gitEffects: {
          state: 'changed',
          attributionUncertain: true,
          effects: [{ kind: 'newCommit', sha: 'bbbbbbb' }],
          startedAt: 1,
          endedAt: 2,
        },
      }),
    ],
  });
  const proc = projectProcessTab({ detail, loading: false });
  assert.deepEqual(proc.toolSteps[0]?.gitEffectBadges, []);
  assert.deepEqual(proc.toolSteps[1]?.gitEffectBadges, ['该 ToolCall 期间未观察到 Git 变化']);
  assert.deepEqual(proc.toolSteps[2]?.gitEffectBadges, ['Git 效果未采集：不是 Git 仓库']);
  assert.deepEqual(proc.toolSteps[3]?.gitEffectBadges, ['发生在该 ToolCall 期间：新提交 aaaaaaa']);
  assert.deepEqual(proc.toolSteps[4]?.gitEffectBadges, ['发生在该 ToolCall 期间：新提交 bbbbbbb', '归属不确定']);

  // Revised price rule: attempt priced under v1 while v2 exists later -> surfaces both rule version and revision notice.
  const revisedBook: PriceBook = {
    rules: [
      { ...SAMPLE_BOOK.rules[0]!, version: 1, effectiveAt: 1, savedAt: 100, priceBookRevision: 1 },
      { ...SAMPLE_BOOK.rules[0]!, version: 2, effectiveAt: 5000, savedAt: 5000, priceBookRevision: 5 },
    ],
    rates: [],
  };
  const revisedDetail = makeDetail({
    modelRequests: [
      {
        id: 'req-rev',
        seq: 1,
        attempts: [makeAttempt({ id: 'att-rev', sentAt: 1010, priceBookRevision: 1 })],
        sourceToolCallIds: [],
      },
      {
        id: 'req-unknown',
        seq: 2,
        attempts: [makeAttempt({ id: 'att-unk', usage: { finalReport: null, snapshot: null, late: null } })],
        sourceToolCallIds: [],
      },
    ],
  });
  const usage = projectUsageTab({ detail: revisedDetail, loading: false, book: revisedBook });
  assert.equal(usage.requests[0]?.costVersionLines.length, 2);
  assert.match(usage.requests[0]?.costVersionLines[0] ?? '', /^价格规则 v1（/);
  assert.equal(usage.requests[0]?.costVersionLines[1], '此后价格已修订为 v2，未重估');
  assert.deepEqual(usage.requests[1]?.costVersionLines, []);
});

test('T184: projectProcessTab projects StepList metadata (stepKind, verb, target, stepState, durationText) and filterBranchRows filters case-insensitively', () => {
  const detail = makeDetail({
    toolCalls: [
      makeToolCall({ id: 'tc-read', seq: 1, tool: 'read', command: 'src/index.ts', requestedAt: 1000, endedAt: 1200 }),
      makeToolCall({ id: 'tc-write', seq: 2, tool: 'write', command: 'src/out.ts', requestedAt: 1000, endedAt: 2500 }),
      makeToolCall({
        id: 'tc-edit',
        seq: 3,
        tool: 'edit',
        command: 'src/app.ts',
        requestedAt: 1000,
        endedAt: null,
        state: { state: 'running' },
      }),
      makeToolCall({
        id: 'tc-bash',
        seq: 4,
        tool: 'bash',
        command: 'pnpm test',
        requestedAt: 1000,
        endedAt: 3000,
        state: { state: 'exited', exitCode: 1, signal: null },
      }),
      makeToolCall({ id: 'tc-srv', seq: 5, tool: 'dev_server', command: 'pnpm dev', requestedAt: 1000, endedAt: 1500 }),
      makeToolCall({
        id: 'tc-other',
        seq: 6,
        tool: 'custom_mcp',
        command: 'fetch docs',
        requestedAt: 1000,
        endedAt: 1500,
      }),
    ],
  });
  const proc = projectProcessTab({ detail, loading: false });
  assert.deepEqual(
    proc.toolSteps.map((s) => [s.stepKind, s.verb, s.stepState, s.durationText]),
    [
      ['read', '读取', 'done', '<1s'],
      ['write', '写入', 'done', '1.5s'],
      ['edit', '编辑', 'running', null],
      ['bash', '运行', 'failed', '2.0s'],
      ['tool', '后台服务', 'done', '<1s'],
      ['tool', '调用', 'done', '<1s'],
    ],
  );
  assert.equal(proc.toolSteps[0]?.target, 'src/index.ts');

  const rows = [
    { branch: { name: 'main' } },
    { branch: { name: 'feat/Right-Panel' } },
    { branch: { name: 'origin/main' } },
  ];
  assert.equal(filterBranchRows(rows, '').length, 3);
  assert.equal(filterBranchRows(rows, '   ').length, 3);
  assert.deepEqual(
    filterBranchRows(rows, 'MAIN').map((r) => r.branch.name),
    ['main', 'origin/main'],
  );
  assert.deepEqual(
    filterBranchRows(rows, 'right-panel').map((r) => r.branch.name),
    ['feat/Right-Panel'],
  );
  assert.deepEqual(filterBranchRows(rows, 'nonexistent'), []);
});

test('T184-R1-001: shouldAutoExpandFocusedStep and nextExpandedStepIdsOnFocus allow manual collapse and re-focus on seq increment', () => {
  const stepIds = ['tc-1', 'tc-2'];

  // seq=0 (even when handledFocusSeq differs) or missing focusedToolCallId or step not yet loaded -> null
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: 'tc-1',
      focusToolCallSeq: 0,
      handledFocusSeq: 1,
      stepIds,
    }),
    null,
  );
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: undefined,
      focusToolCallSeq: 1,
      handledFocusSeq: 0,
      stepIds,
    }),
    null,
  );
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: 'tc-missing',
      focusToolCallSeq: 1,
      handledFocusSeq: 0,
      stepIds,
    }),
    null,
  );

  // First jump to tc-1 (seq=1, handled=0) -> returns 'tc-1'
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: 'tc-1',
      focusToolCallSeq: 1,
      handledFocusSeq: 0,
      stepIds,
    }),
    'tc-1',
  );

  // Already handled (seq=1, handled=1) -> returns null so user manual collapse sticks
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: 'tc-1',
      focusToolCallSeq: 1,
      handledFocusSeq: 1,
      stepIds,
    }),
    null,
  );

  // Same ID jumped again (seq=2, handled=1) -> returns 'tc-1' again
  assert.equal(
    shouldAutoExpandFocusedStep({
      focusedToolCallId: 'tc-1',
      focusToolCallSeq: 2,
      handledFocusSeq: 1,
      stepIds,
    }),
    'tc-1',
  );

  // nextExpandedStepIdsOnFocus preserves reference when null or already expanded
  const initial = new Set<string>(['tc-2']);
  assert.equal(nextExpandedStepIdsOnFocus(initial, null), initial);
  assert.equal(nextExpandedStepIdsOnFocus(initial, 'tc-2'), initial);

  const expanded = nextExpandedStepIdsOnFocus(initial, 'tc-1');
  assert.notEqual(expanded, initial);
  assert.deepEqual([...expanded].sort(), ['tc-1', 'tc-2']);
});
