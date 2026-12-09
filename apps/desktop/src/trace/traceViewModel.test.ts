import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { AttemptView, ModelRequestView, PriceBook, RunDetail, RunSummary, ToolCallView } from '@durio/protocol';
import { NO_PICK, pickBefore, togglePick } from '../runListView.ts';
import {
  describeTraceCleanupScope,
  formatDurationMs,
  formatRunClock,
  projectAttemptFacts,
  projectAttemptWaterfall,
  projectRunDetailMeta,
  projectTraceOverview,
  projectTraceTableRows,
  reconcileTraceDetail,
  shouldShowRunControls,
  shouldSwitchToContextForToolFocus,
} from './traceViewModel.ts';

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

function makeAttempt(over: Partial<AttemptView> = {}): AttemptView {
  return {
    id: 'a1',
    attemptNo: 1,
    method: 'POST',
    path: '/v1/responses',
    state: 'completed',
    recordedAt: 1000,
    sentAt: 1000,
    credentialVersion: 'cred-v1',
    priceBookRevision: 1,
    httpStatus: 200,
    endedAt: 1500,
    usage: {
      finalReport: {
        inputTokens: 100,
        cachedInputTokens: 20,
        outputTokens: 40,
        reasoningTokens: null,
        totalTokens: 140,
        source: 'sse.response.completed',
        raw: '{}',
      },
      snapshot: null,
      late: null,
    },
    error: null,
    hasResponseRecord: true,
    ...over,
  };
}

function makeRequest(over: Partial<ModelRequestView> = {}): ModelRequestView {
  return {
    id: 'req-1',
    seq: 1,
    sourceToolCallIds: [],
    attempts: [makeAttempt()],
    ...over,
  };
}

const EMPTY_BOOK: PriceBook = { rules: [], rates: [] };

test('formatRunClock and formatDurationMs format valid timestamps and refuse to fabricate 0ms for missing bounds', () => {
  const sample = new Date(2026, 11, 8, 9, 5, 3).getTime();
  assert.equal(formatRunClock(sample), '12-08 09:05:03');
  assert.equal(formatRunClock(null), '—');
  assert.equal(formatRunClock(Number.NaN), '—');

  assert.equal(formatDurationMs(1000, 1450), '450 ms');
  assert.equal(formatDurationMs(1000, 3500), '2.5 s');
  assert.equal(formatDurationMs(0, 125_000), '2m 5s');
  assert.equal(formatDurationMs(1000, null, true), '进行中');
  assert.equal(formatDurationMs(null, 2000, false), '未知');
  assert.equal(formatDurationMs(1000, null, false), '未知');
  assert.equal(formatDurationMs(2000, 1000, false), '未知');
});

test('projectTraceTableRows hides cleared text, maps status dot, followups, workspace badge, pick state, and snippets', () => {
  const clearedRun = makeRun({
    id: 'r-cleared',
    turnSeq: 2,
    input: 'secret prompt',
    output: 'secret reply',
    contentClearedAt: 9000,
    workspaceRemoved: true,
    followupCount: 2,
    pendingFollowupCount: 0,
    modelRequestCount: 3,
  });
  const pendingRun = makeRun({
    id: 'r-running',
    turnSeq: 3,
    status: { state: 'running' },
    input: 'active task',
    output: null,
    pendingFollowupCount: 1,
    traceGap: '连接中断',
    acceptedAt: new Date(2026, 0, 1, 0, 0, 0).getTime(),
    endedAt: null,
  });
  const failedRun = makeRun({
    id: 'r-failed',
    turnSeq: 4,
    status: { state: 'failed', stage: 'model', detail: 'bad upstream' },
    input: 'broken',
    output: null,
    reconciledAt: 4000,
  });

  const pickById = togglePick(NO_PICK, 'r-cleared');
  const rows = projectTraceTableRows([clearedRun, pendingRun, failedRun], {
    live: { 'r-running': 'streaming delta' },
    pick: pickById,
    activeDetailRunId: 'r-failed',
    showWorkspaceBadge: true,
  });

  assert.equal(rows.length, 3);
  const [first, second, third] = rows;
  assert.ok(first && second && third);
  assert.equal(first.picked, true);
  assert.equal(first.input, '内容已清理');
  assert.doesNotMatch(first.snippetLines.join(' '), /secret/);
  assert.equal(first.followupBadge, '追问 +2');
  assert.deepEqual(first.workspaceBadge, { label: 'repo-a', removed: true });
  assert.equal(first.dotState, 'ok');
  assert.equal(first.turnLabel, '第 2 轮');

  assert.equal(second.picked, false);
  assert.equal(second.dotState, 'running');
  assert.equal(second.canStop, true);
  assert.equal(second.followupBadge, '追问待处理 1');
  assert.ok(second.snippetLines.some((line) => line.includes('streaming delta')));
  assert.ok(second.snippetLines.some((line) => line.includes('Trace 记录缺口：连接中断')));

  assert.equal(third.selected, true);
  assert.equal(third.dotState, 'failed');
  assert.ok(third.snippetLines.some((line) => line.includes('bad upstream')));

  const beforePick = pickBefore('2026-01-02');
  const [pickedFirst] = projectTraceTableRows([pendingRun], {
    live: {},
    pick: beforePick,
    activeDetailRunId: undefined,
    showWorkspaceBadge: false,
  });
  assert.ok(pickedFirst);
  assert.equal(pickedFirst.picked, true);
  assert.equal(pickedFirst.workspaceBadge, undefined);
});

test('projectAttemptWaterfall computes relative offsets, marks failed states, and stays honest when timestamps are missing', () => {
  const empty = projectAttemptWaterfall([]);
  assert.deepEqual(empty, { rows: [], totalDurationLabel: '—' });

  const requests: ModelRequestView[] = [
    makeRequest({
      id: 'req-1',
      seq: 1,
      attempts: [
        makeAttempt({ id: 'a1', attemptNo: 1, sentAt: 1000, endedAt: 1500, state: 'httpError', httpStatus: 502 }),
        makeAttempt({ id: 'a2', attemptNo: 2, sentAt: 1500, endedAt: 3000, state: 'completed', httpStatus: 200 }),
      ],
    }),
    makeRequest({
      id: 'req-2',
      seq: 2,
      attempts: [
        makeAttempt({ id: 'a3', attemptNo: 1, sentAt: null, recordedAt: 3000, endedAt: null, state: 'inFlight' }),
      ],
    }),
  ];

  const wf = projectAttemptWaterfall(requests);
  assert.equal(wf.rows.length, 3);
  const [wf0, wf1, wf2] = wf.rows;
  assert.ok(wf0 && wf1 && wf2);
  assert.equal(wf.totalDurationLabel, '2.0 s');
  assert.equal(wf0.label, '#1 · Attempt 1');
  assert.equal(wf0.failed, true);
  assert.equal(wf0.leftPct, 0);
  assert.equal(wf0.widthPct, 25);
  assert.equal(wf0.durationLabel, '500 ms');

  assert.equal(wf1.failed, false);
  assert.equal(wf1.leftPct, 25);
  assert.equal(wf1.widthPct, 75);
  assert.equal(wf1.durationLabel, '1.5 s');

  assert.equal(wf2.inFlight, true);
  assert.equal(wf2.failed, false);
  assert.equal(wf2.durationLabel, '进行中');

  for (const row of wf.rows) {
    assert.ok(row.leftPct >= 0, `${row.id} leftPct must be >= 0, got ${row.leftPct}`);
    assert.ok(row.widthPct > 0, `${row.id} widthPct must be > 0, got ${row.widthPct}`);
    assert.ok(
      row.leftPct + row.widthPct <= 100,
      `${row.id} leftPct + widthPct must be <= 100, got ${row.leftPct} + ${row.widthPct}`,
    );
  }
  assert.equal(wf2.leftPct, 92);
  assert.equal(wf2.widthPct, 8);

  // All 0ms completed attempts must report "0 ms" instead of "未知".
  const zeroMs = projectAttemptWaterfall([
    makeRequest({
      attempts: [makeAttempt({ id: 'a-zero', sentAt: 1000, endedAt: 1000, state: 'completed' })],
    }),
  ]);
  assert.equal(zeroMs.totalDurationLabel, '0 ms');
  assert.equal(zeroMs.rows[0]?.durationLabel, '0 ms');
  assert.equal(zeroMs.rows[0]?.leftPct, 0);
  assert.equal(zeroMs.rows[0]?.widthPct, 4);

  // When sentAt is null even if endedAt is set, bar must be minimal placeholder (not fake full width).
  const missingSentAt = projectAttemptWaterfall([
    makeRequest({
      attempts: [makeAttempt({ id: 'a-nosent', sentAt: null, recordedAt: 1000, endedAt: 2000, state: 'httpError' })],
    }),
  ]);
  assert.equal(missingSentAt.rows[0]?.durationLabel, '未知');
  assert.equal(missingSentAt.rows[0]?.leftPct, 0);
  assert.equal(missingSentAt.rows[0]?.widthPct, 4);

  // Standalone inFlight attempt with span === 0 keeps bounds within [0, 100].
  const singleInFlight = projectAttemptWaterfall([
    makeRequest({
      attempts: [makeAttempt({ id: 'a-live', sentAt: 1000, endedAt: null, state: 'inFlight' })],
    }),
  ]);
  assert.equal(singleInFlight.totalDurationLabel, '进行中');
  assert.equal(singleInFlight.rows[0]?.leftPct, 0);
  assert.equal(singleInFlight.rows[0]?.widthPct, 100);

  // Later inFlight attempt starting after earlier endedAt is included in total span.
  const laterInFlight = projectAttemptWaterfall([
    makeRequest({
      attempts: [
        makeAttempt({ id: 'a-early', sentAt: 1000, endedAt: 1500, state: 'completed' }),
        makeAttempt({ id: 'a-late', attemptNo: 2, sentAt: 2500, endedAt: null, state: 'inFlight' }),
      ],
    }),
  ]);
  assert.equal(laterInFlight.rows[1]?.leftPct, 92);
  assert.equal(laterInFlight.rows[1]?.widthPct, 8);
  assert.ok((laterInFlight.rows[0]?.widthPct ?? 0) < 50);

  // 1ms span, sentAt === 0 (falsy), and non-finite endedAt boundary checks.
  const oneMs = projectAttemptWaterfall([
    makeRequest({
      attempts: [
        makeAttempt({ id: 'a-0', sentAt: 0, recordedAt: 500, endedAt: 1, state: 'completed' }),
        makeAttempt({ id: 'a-1', attemptNo: 2, sentAt: 1, recordedAt: 500, endedAt: Number.NaN, state: 'httpError' }),
      ],
    }),
  ]);
  assert.equal(oneMs.totalDurationLabel, '1 ms');
  assert.equal(oneMs.rows[0]?.leftPct, 0);
  assert.equal(oneMs.rows[0]?.widthPct, 100);
  assert.equal(oneMs.rows[1]?.leftPct, 96);
  assert.equal(oneMs.rows[1]?.widthPct, 4);

  // Floating-point upper bound (span = 11: 2/11*100 + 9/11*100 === 100.00000000000001) and Infinity endedAt.
  const floatBound = projectAttemptWaterfall([
    makeRequest({
      attempts: [
        makeAttempt({ id: 'a-f1', attemptNo: 1, sentAt: 1000, endedAt: 1002, state: 'completed' }),
        makeAttempt({ id: 'a-f2', attemptNo: 2, sentAt: 1002, endedAt: 1011, state: 'completed' }),
        makeAttempt({ id: 'a-inf', attemptNo: 3, sentAt: 1005, endedAt: Number.POSITIVE_INFINITY, state: 'httpError' }),
      ],
    }),
  ]);
  for (const row of floatBound.rows) {
    assert.ok(Number.isFinite(row.widthPct), `${row.id} widthPct must be finite, got ${row.widthPct}`);
    assert.ok(
      row.leftPct + row.widthPct <= 100,
      `${row.id} leftPct + widthPct must be <= 100, got ${row.leftPct} + ${row.widthPct}`,
    );
  }
  assert.equal(floatBound.rows[2]?.widthPct, 4);

  const unrecorded = projectAttemptWaterfall([
    makeRequest({
      attempts: [makeAttempt({ id: 'a-gap', sentAt: null, recordedAt: 5000, endedAt: null, state: 'unrecorded' })],
    }),
  ]);
  const [unrecRow] = unrecorded.rows;
  assert.ok(unrecRow);
  assert.equal(unrecRow.failed, true);
  assert.equal(unrecRow.durationLabel, '未知');
  assert.equal(unrecorded.totalDurationLabel, '未知');
});

test('projectAttemptFacts preserves missing != 0 and explicitly reports missing final event and response gaps', () => {
  const scope = { serviceId: 1, modelService: 'svc', modelId: 'm1', protocol: 'openai' };
  const gapAttempt = makeAttempt({
    state: 'streamInterrupted',
    credentialVersion: null,
    hasResponseRecord: false,
    usage: {
      finalReport: null,
      snapshot: {
        inputTokens: 80,
        cachedInputTokens: null,
        outputTokens: 12,
        reasoningTokens: null,
        totalTokens: null,
        source: 'sse.delta',
        raw: '{}',
      },
      late: {
        inputTokens: 90,
        cachedInputTokens: null,
        outputTokens: 20,
        reasoningTokens: null,
        totalTokens: 110,
        source: 'sse.late',
        raw: '{"total":110}',
      },
    },
  });

  const facts = new Map(projectAttemptFacts(gapAttempt, scope, EMPTY_BOOK));
  assert.equal(facts.get('凭证观察版本'), '未记录');
  assert.equal(facts.get('输入'), '80（部分）');
  assert.equal(facts.get('其中缓存'), '未返回');
  assert.equal(facts.get('合计'), '未返回');
  assert.match(facts.get('迟到报告') ?? '', /迟到报告/);
  assert.match(facts.get('参考费用') ?? '', /未知/);
  assert.equal(facts.get('采集缺口'), '无 final 事件（采集缺口）；响应记录未保存');

  const inFlightAttempt = makeAttempt({
    state: 'inFlight',
    endedAt: null,
    hasResponseRecord: false,
    usage: { finalReport: null, snapshot: null, late: null },
  });
  const inFlightFacts = new Map(projectAttemptFacts(inFlightAttempt, scope, EMPTY_BOOK));
  assert.equal(
    inFlightFacts.has('采集缺口'),
    false,
    'inFlight attempt must not be falsely flagged as a collection gap',
  );

  const completeFacts = new Map(projectAttemptFacts(makeAttempt(), scope, EMPTY_BOOK));
  assert.equal(completeFacts.get('凭证观察版本'), 'cred-v1');
  assert.equal(completeFacts.get('输入'), '100');
  assert.equal(completeFacts.get('其中推理'), '未返回');
  assert.equal(completeFacts.has('采集缺口'), false);
  assert.equal(completeFacts.has('迟到报告'), false);
});

test('projectRunDetailMeta summarizes title, traceState, workspace status, duration, and counts', () => {
  const detail = {
    run: makeRun({
      id: 'r1',
      turnSeq: 5,
      workspaceLabel: 'durio',
      workspaceRemoved: true,
      acceptedAt: 1000,
      endedAt: 4200,
      modelRequestCount: 1,
    }),
    binding: {} as RunDetail['binding'],
    modelRequests: [makeRequest()],
    toolCalls: [{ id: 'tc1' } as ToolCallView, { id: 'tc2' } as ToolCallView],
    changeBatches: [],
    turn: { id: 'u1', gateChoice: null, context: null },
    approvals: [],
    controls: [],
    followups: [],
  } as RunDetail;

  const meta = projectRunDetailMeta(detail);
  assert.equal(meta.title, '第 5 轮 · durio');
  assert.equal(meta.subtitle, '已记录 1 次模型调用');
  assert.equal(meta.dotState, 'ok');
  assert.equal(meta.statusLabel, '已完成');
  assert.equal(meta.workspaceLabel, 'durio · 已移除');
  assert.equal(meta.durationLabel, '3.2 s');
  assert.equal(meta.requestCount, 1);
  assert.equal(meta.toolCallCount, 2);

  const activeMeta = projectRunDetailMeta({
    ...detail,
    run: makeRun({
      id: 'r2',
      turnSeq: 1,
      workspaceLabel: '',
      workspaceRemoved: false,
      status: { state: 'accepted' },
      endedAt: null,
      modelRequestCount: 0,
    }),
    modelRequests: [],
    toolCalls: [],
  });
  assert.equal(activeMeta.title, '第 1 轮 · Run');
  assert.equal(activeMeta.dotState, 'running');
  assert.equal(activeMeta.workspaceLabel, 'a');
  assert.equal(activeMeta.durationLabel, '进行中');
});

test('shouldSwitchToContextForToolFocus only switches when a new focus sequence matches a toolCall in the loaded detail', () => {
  const detail = {
    run: makeRun(),
    binding: {} as RunDetail['binding'],
    modelRequests: [],
    toolCalls: [{ id: 'tc-hit' } as ToolCallView],
    changeBatches: [],
    turn: { id: 'u1', gateChoice: null, context: null },
    approvals: [],
    controls: [],
    followups: [],
  } as RunDetail;

  assert.equal(shouldSwitchToContextForToolFocus(detail, 'tc-hit', 0, 0), false);
  assert.equal(shouldSwitchToContextForToolFocus(detail, 'tc-hit', 2, 2), false);
  assert.equal(shouldSwitchToContextForToolFocus(undefined, 'tc-hit', 2, 0), false);
  assert.equal(shouldSwitchToContextForToolFocus(detail, undefined, 2, 0), false);
  assert.equal(shouldSwitchToContextForToolFocus(detail, 'tc-other', 2, 0), false);
  assert.equal(shouldSwitchToContextForToolFocus(detail, 'tc-hit', 2, 1), true);
});

test('trace.css only references CSS custom properties declared in tokens.css', () => {
  const tokensCss = readFileSync(new URL('../tokens.css', import.meta.url), 'utf8');
  const traceCss = readFileSync(new URL('./trace.css', import.meta.url), 'utf8');
  const declared = new Set(Array.from(tokensCss.matchAll(/(--[a-z0-9-]+)\s*:/g), (m) => m[1]));
  const used = Array.from(traceCss.matchAll(/var\((--[a-z0-9-]+)\)/g), (m) => m[1]);
  assert.ok(used.length > 0, 'trace.css must use design tokens from tokens.css');
  for (const token of used) {
    assert.ok(declared.has(token), `trace.css references undeclared token ${token}`);
  }
});

test('shouldShowRunControls only renders RunControls for active, paused, or control-history runs', () => {
  assert.equal(shouldShowRunControls({ run: makeRun({ status: { state: 'completed' } }), controls: [] }), false);
  assert.equal(shouldShowRunControls({ run: makeRun({ status: { state: 'accepted' } }), controls: [] }), true);
  assert.equal(shouldShowRunControls({ run: makeRun({ status: { state: 'running' } }), controls: [] }), true);
  assert.equal(
    shouldShowRunControls({
      run: makeRun({
        status: { state: 'completed' },
        pause: { state: 'pausing', pauseId: 'p1', requestedAt: 1500 },
      }),
      controls: [],
    }),
    true,
  );
  assert.equal(
    shouldShowRunControls({
      run: makeRun({ status: { state: 'completed' } }),
      controls: [{ kind: 'pause', pauseId: 'p1', requestedAt: 1500, outcome: { kind: 'applied' } }],
    }),
    true,
  );
});

test('T185 R1/R2 contracts: ARIA pairing, roleLabel, h4 heading, narrow-viewport specificity/scroll, and :has() controls visibility', () => {
  const detailPane = readFileSync(new URL('./TraceDetailPane.tsx', import.meta.url), 'utf8');
  const traceView = readFileSync(new URL('./TraceView.tsx', import.meta.url), 'utf8');
  const traceCss = readFileSync(new URL('./trace.css', import.meta.url), 'utf8');

  assert.match(detailPane, /role="tablist"/, 'TraceDetailPane must render role="tablist"');
  assert.match(detailPane, /role="tabpanel"/, 'TraceDetailPane must pair tablist with role="tabpanel"');
  assert.match(
    detailPane,
    /aria-label=\{TRACE_DETAIL_TAB_LABELS\[activeTab\]\}/,
    'tabpanel must carry aria-label matching active tab',
  );
  assert.match(detailPane, /meta\?\.roleLabel \?\? '上下文'/, 'ContextRowView must render Chinese roleLabel');
  assert.match(detailPane, /<h4>模型调用 #\{request\.seq\}<\/h4>/, 'ModelRequest heading must use h4');
  assert.match(detailPane, /shouldShowRunControls\(detail\)/, 'RunControls must be gated by shouldShowRunControls');
  assert.match(
    detailPane,
    /<RunControls\b[^>]*\bkey=\{detail\.run\.id\}/,
    'RunControls must retain key={detail.run.id}',
  );
  assert.match(
    detailPane,
    /<RecoveryPanel\b[^>]*\bkey=\{`recovery:\$\{detail\.run\.id\}`\}/,
    'RecoveryPanel must use namespaced key={`recovery:${detail.run.id}`} so stale error state resets without colliding with sibling RunControls',
  );
  assert.doesNotMatch(
    detailPane,
    /<RecoveryPanel\b[^>]*\bkey=\{detail\.run\.id\}/,
    'RecoveryPanel must not reuse bare key={detail.run.id} shared by sibling RunControls',
  );

  // T185-R2-001: narrow-viewport rules must beat styles.css regardless of Vite CSS bundle order,
  // and .du-trace-main must also bind nearBottom onScroll for narrow-viewport pagination.
  const mediaMatch = traceCss.match(/@media\s*\(max-width:\s*1120px\)\s*\{([\s\S]*)\}\s*$/);
  assert.ok(mediaMatch, 'trace.css must declare @media (max-width: 1120px)');
  const mediaBody = mediaMatch[1] ?? '';
  assert.match(mediaBody, /section\.du-trace-root\s*\{/, 'narrow root selector must beat styles.css .du-trace-root');
  assert.match(
    mediaBody,
    /\.du-trace-root\s*>\s*\.du-trace-main\s*\{/,
    'narrow main selector must beat styles.css .du-trace-main',
  );
  assert.match(
    mediaBody,
    /\.du-trace-root\s+\.du-trace-list-scroll\s*\{/,
    'narrow list-scroll selector must beat styles.css .du-trace-list-scroll',
  );
  assert.match(
    mediaBody,
    /\.du-trace-root\s*>\s*\.du-rd\.du-trace-rd\s*\{[\s\S]*?overflow-y:\s*auto;/,
    'narrow detail pane must be a single vertical scroll host with overflow-y: auto',
  );
  assert.match(
    mediaBody,
    /\.du-trace-root\s*>\s*\.du-rd\.du-trace-rd\s*>\s*\.du-trace-rd-controls\s*\{[\s\S]*?flex:\s*none;[\s\S]*?max-height:\s*none;[\s\S]*?overflow-y:\s*visible;/,
    'narrow controls must release nested scroll constraint (flex: none; max-height: none; overflow-y: visible)',
  );
  assert.match(
    mediaBody,
    /\.du-trace-root\s*>\s*\.du-rd\.du-trace-rd\s*>\s*\.du-rd-b\s*\{[\s\S]*?flex:\s*1 0 auto;[\s\S]*?min-height:\s*120px;[\s\S]*?overflow:\s*visible;/,
    'narrow detail body must expand naturally inside single scroll host and beat styles.css .du-rd-b',
  );
  assert.match(
    traceCss,
    /\.du-rd\.du-trace-rd\s*>\s*\.du-trace-rd-controls\s*\{[\s\S]*?max-height:\s*45%;/,
    'wide-screen controls must preserve max-height: 45% independent scrolling',
  );
  assert.match(
    traceView,
    /className="du-trace-main"\s+onScroll=/,
    'du-trace-main must bind onScroll so narrow-viewport scrolling triggers pagination',
  );

  // T185-R2-002: controls container collapses by default and reveals via :has(), while header/meta/tabs stay flex: none.
  assert.doesNotMatch(traceCss, /\.du-trace-rd-controls:empty/, 'dead :empty rule must be replaced with :has()');
  assert.match(
    traceCss,
    /\.du-rd\.du-trace-rd\s*>\s*\.du-trace-rd-controls\s*\{[\s\S]*?display:\s*none;[\s\S]*?overflow-y:\s*auto;[\s\S]*?padding:\s*0;/,
    'controls container must default to display: none and padding: 0 with independent scroll',
  );
  assert.match(
    traceCss,
    /\.du-rd\.du-trace-rd\s*>\s*\.du-trace-rd-controls:has\(p:not\(:empty\),\s*section,\s*\.du-notice,\s*button,\s*ul,\s*form\)\s*\{[\s\S]*?display:\s*flex;[\s\S]*?padding:\s*0 var\(--space-4\) var\(--space-3\);/,
    'controls container must reveal via :has() when visible content is present',
  );
  assert.match(
    traceCss,
    /\.du-rd\.du-trace-rd\s*>\s*\.du-rd-h[\s\S]*?\.du-rd\.du-trace-rd\s*>\s*\.du-rd-meta[\s\S]*?\.du-rd\.du-trace-rd\s*>\s*\.du-rd-tabs[\s\S]*?flex:\s*none;/,
    'detail header, meta, and tabs must set flex: none',
  );

  assert.match(
    traceCss,
    /grid-template-columns:\s*repeat\(2,\s*minmax\(0,\s*1fr\)\)\s*!important/,
    'narrow viewport must override StatTileGroup inline grid-template-columns',
  );
  assert.match(
    traceCss,
    /\.du-tag-outline\.du-trace-tag-err[\s\S]*?box-shadow:\s*inset 0 0 0 1px var\(--ac-err\)/,
    'error outline tag must override box-shadow',
  );
});
