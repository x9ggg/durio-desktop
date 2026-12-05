import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { AttemptRecords, PriceBook, RunSelection, ToolCallRecords, WorkspaceRules } from '@durio/protocol';
import { NO_PICK, pickBefore, runScopeArgs, runScopeKey, togglePick } from './runListView.ts';
import type { UsageSummary } from './usageView.ts';
import {
  EMPTY_PRICE_BOOK,
  followClearableContent,
  followEarliestRestorable,
  followPriceBook,
  followSelectedRunCount,
  followTaskUsage,
  followWorkspaceRules,
  type ClearableContentState,
  type EarliestRestorableState,
  type PriceBookState,
  type SelectedRunCountState,
  type TaskUsageState,
  type WorkspaceRulesState,
} from './runsPanelView.ts';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('票 134: count_selected_runs runs only when selection criteria change, not on revision ticks or paging while new runs arrive', async () => {
  const calls: Array<{ workspaceId: string; selection: Extract<RunSelection, { kind: 'before' }> }> = [];
  let hostCount = 42;
  const states: SelectedRunCountState[] = [];
  const counter = followSelectedRunCount(
    async (workspaceId, selection) => {
      calls.push({ workspaceId, selection });
      return hostCount;
    },
    (state) => states.push(state),
  );

  const datePick = pickBefore('2026-11-01');
  await counter.sync('w1', datePick);
  assert.equal(calls.length, 1);
  assert.equal(states.at(-1)?.count, 42);

  // Simulating new runs arriving while paging: revision ticks and re-renders pass the same workspaceId and date.
  hostCount = 43;
  await counter.sync('w1', pickBefore('2026-11-01'));
  await counter.sync('w1', pickBefore('2026-11-01'));
  assert.equal(calls.length, 1, 'same workspaceId and before date must not re-query count_selected_runs');
  assert.equal(states.at(-1)?.count, 42, 'keeps the selection-time snapshot count while paging');

  // Manual run picks never call count_selected_runs.
  await counter.sync('w1', togglePick(NO_PICK, 'r1'));
  assert.equal(calls.length, 1);
  assert.equal(states.at(-1)?.count, undefined);

  // Re-selecting the date after clearing counts as a selection criteria change and picks up the new host count.
  await counter.sync('w1', pickBefore('2026-11-01'));
  assert.equal(calls.length, 2);
  assert.equal(states.at(-1)?.count, 43);
});

test('Fix 2: followSelectedRunCount scopes count_selected_runs to projectId with workspaceId: null under 全部工作目录', async () => {
  const calls: Array<{ projectId: string | null; workspaceId: string | null; before: number }> = [];
  const states: SelectedRunCountState[] = [];
  const counter = followSelectedRunCount(
    async (scope, selection) => {
      const args = runScopeArgs(scope);
      calls.push({ ...args, before: selection.before });
      return args.workspaceId === null ? 9 : 4;
    },
    (state) => states.push(state),
  );

  const allScope = runScopeKey({ projectId: 'p1', workspaceId: null });
  await counter.sync(allScope, pickBefore('2026-11-05'));
  assert.equal(calls.length, 1);
  assert.equal(calls[0]?.projectId, 'p1');
  assert.equal(calls[0]?.workspaceId, null);
  assert.equal(states.at(-1)?.count, 9);

  // Switching filter to single workspace triggers a fresh count for that workspace only.
  const wsBScope = runScopeKey({ projectId: 'p1', workspaceId: 'ws-b' });
  await counter.sync(wsBScope, pickBefore('2026-11-05'));
  assert.equal(calls.length, 2);
  assert.equal(calls[1]?.projectId, 'p1');
  assert.equal(calls[1]?.workspaceId, 'ws-b');
  assert.equal(states.at(-1)?.count, 4);
});

test('票 134: count_selected_runs cancels stale workspace/date responses and surfaces errors', async () => {
  const slowW1 = deferred<number>();
  const fastW2 = deferred<number>();
  const failDate = deferred<number>();
  let turn = 0;
  const states: SelectedRunCountState[] = [];
  const counter = followSelectedRunCount(
    () => {
      turn += 1;
      if (turn === 1) return slowW1.promise;
      if (turn === 2) return fastW2.promise;
      return failDate.promise;
    },
    (state) => states.push(state),
  );

  const p1 = counter.sync('w1', pickBefore('2026-11-01'));
  const p2 = counter.sync('w2', pickBefore('2026-11-02'));
  fastW2.resolve(7);
  await p2;
  assert.deepEqual(states.at(-1), { workspaceId: 'w2', date: '2026-11-02', count: 7, error: undefined });

  slowW1.resolve(999);
  await p1;
  assert.deepEqual(states.at(-1), { workspaceId: 'w2', date: '2026-11-02', count: 7, error: undefined });

  const p3 = counter.sync('w2', pickBefore('2026-11-03'));
  failDate.reject(new Error('db busy'));
  await p3;
  assert.equal(states.at(-1)?.count, undefined);
  assert.match(states.at(-1)?.error ?? '', /db busy/);
});

test('F-H4: followPriceBook keeps only latest response, surfaces errors, and respects cancel', async () => {
  const first = deferred<PriceBook>();
  const second = deferred<PriceBook>();
  const third = deferred<PriceBook>();
  let call = 0;
  const states: PriceBookState[] = [];
  const controller = followPriceBook(
    () => {
      call += 1;
      if (call === 1) return first.promise;
      if (call === 2) return second.promise;
      return third.promise;
    },
    (state) => states.push(state),
  );

  const bookA: PriceBook = { rules: [], rates: [] };
  const bookB: PriceBook = {
    rules: [],
    rates: [
      {
        fromCurrency: 'USD',
        toCurrency: 'CNY',
        version: 1,
        rate: '7.2',
        effectiveAt: 0,
        note: '',
        savedAt: 0,
        priceBookRevision: 1,
      },
    ],
  };
  const p1 = controller.refresh();
  const p2 = controller.refresh();
  second.resolve(bookB);
  await p2;
  assert.equal(states.at(-1)?.book, bookB);
  assert.equal(states.at(-1)?.error, undefined);

  // Stale first resolution/rejection is dropped.
  first.resolve(bookA);
  await p1;
  assert.equal(states.at(-1)?.book, bookB);

  const p3 = controller.refresh();
  third.reject(new Error('price read failed'));
  await p3;
  assert.equal(states.at(-1)?.book, bookB, 'keeps last valid price book on error');
  assert.match(states.at(-1)?.error ?? '', /price read failed/);

  // Cancel suppresses late settlement.
  const countBefore = states.length;
  const fourth = deferred<PriceBook>();
  const c2 = followPriceBook(
    () => fourth.promise,
    (state) => states.push(state),
  );
  const p4 = c2.refresh();
  c2.cancel();
  fourth.resolve(EMPTY_PRICE_BOOK);
  await p4;
  assert.equal(states.length, countBefore);
});

test('F-H4: followTaskUsage drops stale task reads/errors and surfaces current errors', async () => {
  const slowT1 = deferred<UsageSummary>();
  const fastT2 = deferred<UsageSummary>();
  const failT2 = deferred<UsageSummary>();
  let n = 0;
  const states: TaskUsageState[] = [];
  const reader = followTaskUsage(
    () => {
      n += 1;
      if (n === 1) return slowT1.promise;
      if (n === 2) return fastT2.promise;
      return failT2.promise;
    },
    (state) => states.push(state),
  );

  const summary = (scope: string): UsageSummary => ({
    scope,
    coverage: 'ok',
    rows: [],
    late: null,
    cost: [],
    history: null,
  });

  const p1 = reader.load('t1', EMPTY_PRICE_BOOK);
  const p2 = reader.load('t2', EMPTY_PRICE_BOOK);
  fastT2.resolve(summary('t2'));
  await p2;
  assert.equal(states.at(-1)?.taskId, 't2');
  assert.equal(states.at(-1)?.summary?.scope, 't2');

  slowT1.reject(new Error('stale t1 failure'));
  await p1;
  assert.equal(states.at(-1)?.taskId, 't2');
  assert.equal(states.at(-1)?.error, undefined, 'cancelled old task error must not overwrite current task');

  const p3 = reader.load('t2', EMPTY_PRICE_BOOK);
  failT2.reject(new Error('t2 failure'));
  await p3;
  assert.match(states.at(-1)?.error ?? '', /t2 failure/);
});

test('F-H4: followWorkspaceRules resets on workspace switch, surfaces read errors, and guards races with mutations', async () => {
  const w1Read = deferred<WorkspaceRules>();
  const w2Read = deferred<WorkspaceRules>();
  const w2Fail = deferred<WorkspaceRules>();
  const w2Remove = deferred<WorkspaceRules>();
  const bgReadDuringRemove = deferred<WorkspaceRules>();
  let reads = 0;
  const states: WorkspaceRulesState[] = [];

  const rulesOf = (version: number): WorkspaceRules => ({ version, rules: [] });
  const controller = followWorkspaceRules(
    {
      read: () => {
        reads += 1;
        if (reads === 1) return w1Read.promise;
        if (reads === 2) return w2Read.promise;
        if (reads === 3) return w2Fail.promise;
        return bgReadDuringRemove.promise;
      },
      remove: () => w2Remove.promise,
      enable: async () => rulesOf(99),
    },
    (state) => states.push(state),
  );

  // Switch w1 -> w2 while w1 read is in flight.
  const pW1 = controller.sync('w1');
  const pW2 = controller.sync('w2');
  assert.deepEqual(states.at(-1), { workspaceId: 'w2', rules: undefined, error: undefined });
  w2Read.resolve(rulesOf(2));
  await pW2;
  assert.equal(states.at(-1)?.rules?.version, 2);

  w1Read.resolve(rulesOf(1));
  await pW1;
  assert.equal(states.at(-1)?.rules?.version, 2, 'stale w1 rules must not overwrite w2');

  // Read error must be surfaced, not swallowed.
  const pFail = controller.sync('w2');
  w2Fail.reject(new Error('rules unreadable'));
  await pFail;
  assert.match(states.at(-1)?.error ?? '', /rules unreadable/);

  // Mutation overlapping with a background revision read: mutation result wins and late pre-mutation read is dropped.
  const pRemove = controller.remove(7);
  const pBg = controller.sync('w2');
  w2Remove.resolve(rulesOf(3));
  await pRemove;
  assert.equal(states.at(-1)?.rules?.version, 3);
  assert.equal(states.at(-1)?.error, undefined);

  bgReadDuringRemove.resolve(rulesOf(2));
  await pBg;
  assert.equal(states.at(-1)?.rules?.version, 3, 'stale background read must not revert mutation result');

  // Switching workspace while a mutation is in flight drops the old workspace mutation result.
  const slowEnable = deferred<WorkspaceRules>();
  const c2States: WorkspaceRulesState[] = [];
  const c2 = followWorkspaceRules(
    {
      read: async () => rulesOf(1),
      remove: async () => rulesOf(1),
      enable: () => slowEnable.promise,
    },
    (s) => c2States.push(s),
  );
  await c2.sync('w1');
  const pendingEnable = c2.enable(9);
  await c2.sync('w2');
  slowEnable.resolve(rulesOf(88));
  await pendingEnable;
  assert.equal(c2States.at(-1)?.workspaceId, 'w2');
  assert.equal(c2States.at(-1)?.rules?.version, 1, 'old workspace mutation must not overwrite new workspace');

  // Clearing workspace resets state immediately without reading.
  await controller.sync(undefined);
  assert.deepEqual(states.at(-1), { workspaceId: undefined, rules: undefined, error: undefined });
});

test('F-H4: followEarliestRestorable resets on workspace switch, cancels stale reads, and separates errors', async () => {
  const slowW1 = deferred<number | null>();
  const fastW2 = deferred<number | null>();
  const failW2 = deferred<number | null>();
  let call = 0;
  const states: EarliestRestorableState[] = [];
  const controller = followEarliestRestorable(
    () => {
      call += 1;
      if (call === 1) return slowW1.promise;
      if (call === 2) return fastW2.promise;
      return failW2.promise;
    },
    (state) => states.push(state),
  );

  const p1 = controller.sync('w1');
  const p2 = controller.sync('w2');
  assert.deepEqual(states.at(-1), { workspaceId: 'w2', line: '', error: undefined });
  fastW2.resolve(Date.UTC(2026, 10, 1));
  await p2;
  assert.match(states.at(-1)?.line ?? '', /2026-11-01/);
  assert.equal(states.at(-1)?.error, undefined);

  slowW1.resolve(Date.UTC(2025, 0, 1));
  await p1;
  assert.match(states.at(-1)?.line ?? '', /2026-11-01/, 'stale w1 result must not overwrite w2');

  const p3 = controller.sync('w2');
  failW2.reject(new Error('checkpoint db error'));
  await p3;
  assert.equal(states.at(-1)?.line, '');
  assert.match(states.at(-1)?.error ?? '', /checkpoint db error/);
});

test('M-1: followClearableContent wipes loaded sensitive content on cleared=true and drops late loads', async () => {
  const states: ClearableContentState<string>[] = [];
  const content = followClearableContent<string>((s) => states.push(s));

  await content.load(async () => 'secret prompt text');
  assert.equal(states.at(-1)?.value, 'secret prompt text');

  // Transitioning to cleared=true immediately clears already-loaded text.
  content.setCleared(true);
  assert.deepEqual(states.at(-1), { value: undefined, error: undefined });

  // While cleared, load() does not invoke reader.
  let invoked = false;
  await content.load(async () => {
    invoked = true;
    return 'should not load';
  });
  assert.equal(invoked, false);

  // An in-flight load that resolves AFTER cleared becomes true is discarded.
  content.setCleared(false);
  const inFlight = deferred<string>();
  const p = content.load(() => inFlight.promise);
  content.setCleared(true);
  inFlight.resolve('late secret');
  await p;
  assert.deepEqual(states.at(-1), { value: undefined, error: undefined });
});

test('票 152 (p2.md:48): followClearableContent clears stale value and surfaces 内容损坏 (never 内容缺失) across Attempt, ToolCall, and Turn context blobs', async () => {
  const validAttempt: AttemptRecords = {
    request: {
      method: 'POST',
      path: '/responses',
      headers: [],
      body: '{"input":"clean"}',
    },
    response: {
      status: 200,
      headers: [],
      events: [{ seq: 1, receivedAt: 1000, event: 'response.completed', data: '{"output":"ok"}' }],
      body: null,
      transportError: null,
    },
  };
  const validToolCall: ToolCallRecords = {
    output: 'previous valid stdout',
    modelView: { modelRequestId: 'mr-1', attemptId: 'att-1', output: 'previous valid stdout' },
  };
  const validContext = 'previous valid turn context snapshot';

  // 1. Attempt 请求与响应 Blob 损坏
  for (const hostError of [
    '请求记录读取失败（Blob aaa111）：内容损坏：内容与标识不符',
    '响应记录读取失败（Blob bbb222）：内容损坏：内容与标识不符',
  ]) {
    const states: ClearableContentState<AttemptRecords>[] = [];
    const controller = followClearableContent<AttemptRecords>((s) => states.push(s));
    await controller.load(async () => validAttempt);
    assert.deepEqual(states.at(-1), { value: validAttempt, error: undefined });

    await controller.load(async () => {
      throw hostError;
    });
    const last = states.at(-1);
    assert.equal(last?.value, undefined, 'stale Attempt payload must be cleared on blob corruption');
    assert.ok(last?.error?.includes('内容损坏：内容与标识不符'), last?.error);
    assert.ok(!last?.error?.includes('内容缺失'), `must not disguise corruption as missing: ${last?.error}`);
  }

  // 2. ToolCall 输出 Blob 损坏
  {
    const states: ClearableContentState<ToolCallRecords>[] = [];
    const controller = followClearableContent<ToolCallRecords>((s) => states.push(s));
    await controller.load(async () => validToolCall);
    assert.deepEqual(states.at(-1), { value: validToolCall, error: undefined });

    await controller.load(async () => {
      throw '工具输出读取失败（Blob ccc333）：内容损坏：内容与标识不符';
    });
    const last = states.at(-1);
    assert.equal(last?.value, undefined, 'stale ToolCall output must be cleared on blob corruption');
    assert.ok(last?.error?.includes('内容损坏：内容与标识不符'), last?.error);
    assert.ok(!last?.error?.includes('内容缺失'), `must not disguise corruption as missing: ${last?.error}`);
  }

  // 3. Turn 上下文快照 Blob 损坏
  {
    const states: ClearableContentState<string>[] = [];
    const controller = followClearableContent<string>((s) => states.push(s));
    await controller.load(async () => validContext);
    assert.deepEqual(states.at(-1), { value: validContext, error: undefined });

    await controller.load(async () => {
      throw '上下文快照读取失败（Blob ddd444）：内容损坏：内容与标识不符';
    });
    const last = states.at(-1);
    assert.equal(last?.value, undefined, 'stale Turn context snapshot must be cleared on blob corruption');
    assert.ok(last?.error?.includes('内容损坏：内容与标识不符'), last?.error);
    assert.ok(!last?.error?.includes('内容缺失'), `must not disguise corruption as missing: ${last?.error}`);
  }
});

test('票 165 TraceView / TraceDetailPane / FloatingRunBar / useRunHost / UsageCard wiring: no revision in RunPickBar/useSharedPriceBook, keyed ContextRowView/RunControls, no silent rules catch', () => {
  const traceView = readFileSync(new URL('./trace/TraceView.tsx', import.meta.url), 'utf8');
  const traceDetail = readFileSync(new URL('./trace/TraceDetailPane.tsx', import.meta.url), 'utf8');
  const floatingRunBar = readFileSync(new URL('./chat/FloatingRunBar.tsx', import.meta.url), 'utf8');
  const useRunHostSrc = readFileSync(new URL('./runs/useRunHost.ts', import.meta.url), 'utf8');
  const runsPanel = readFileSync(new URL('./RunsPanel.tsx', import.meta.url), 'utf8');
  const usageCard = readFileSync(new URL('./UsageCard.tsx', import.meta.url), 'utf8');

  assert.match(traceView, /<RunPickBar\b/, 'TraceView must own live RunPickBar');
  assert.doesNotMatch(traceView, /<RunPickBar\b[^>]*\brevision=/, 'RunPickBar must not depend on revision');
  assert.match(useRunHostSrc, /export function useSharedPriceBook\(\)/, 'useSharedPriceBook must not take revision');
  assert.match(
    traceDetail,
    /<RunControls\b[^>]*\bkey=\{detail\.run\.id\}/,
    'TraceDetailPane RunControls must be keyed by detail.run.id',
  );
  assert.match(
    floatingRunBar,
    /<RunControls\b[^>]*\bkey=\{`controls:\$\{detail\.run\.id\}`\}/,
    'FloatingRunBar RunControls must be keyed by controls:${detail.run.id} so it never collides with sibling StopButton',
  );
  assert.match(
    traceDetail,
    /<ContextRowView\b[\s\S]*?\bkey=\{`\$\{runId\}:\$\{row\.ordinal\}`\}/,
    'ContextRowView must be keyed by runId:ordinal',
  );
  assert.match(traceDetail, /workspace_rules/, 'TraceDetailPane must own live RulesList');
  assert.doesNotMatch(
    traceDetail,
    /workspace_rules[\s\S]*?\(\)\s*=>\s*\{\s*\}/,
    'RulesList must not swallow read errors',
  );
  assert.match(usageCard, /followTaskUsage/, 'TaskUsageCard must use guarded task usage controller');

  // 负断言：确认所有权已真实迁出 RunsPanel.tsx，不存在空桥、废弃包装或注释骗正则。
  assert.doesNotMatch(runsPanel, /<RunControls\b/, 'RunsPanel must not keep duplicate RunControls');
  assert.doesNotMatch(runsPanel, /<ContextRowView\b/, 'RunsPanel must not keep duplicate ContextRowView');
  assert.doesNotMatch(runsPanel, /workspace_rules/, 'RunsPanel must not keep duplicate RulesList');
  assert.doesNotMatch(runsPanel, /\bexport function RunsPanel\b/, 'RunsPanel.tsx must remove dead RunsPanel wrapper');
  assert.doesNotMatch(runsPanel, /\bStandaloneRunsPanel\b|\bRunsPanelBridge\b|\bNOOP\b/);

  // 共享展示原语：ContextBreakdownView 与 ToolRecordsList 分别单源复用，保留既有 testid 与 aria-label。
  const usageTab = readFileSync(new URL('./rightPanel/UsageTab.tsx', import.meta.url), 'utf8');
  const chatStream = readFileSync(new URL('./chat/ChatStreamView.tsx', import.meta.url), 'utf8');
  assert.match(traceDetail, /<ContextBreakdownView\b[^>]*testId="context-breakdown"/);
  assert.match(usageTab, /<ContextBreakdownView\b[\s\S]*testId="right-panel-context-breakdown"/);
  assert.match(usageTab, /ariaLabel="Turn 上下文构成"/);
  assert.doesNotMatch(traceDetail, /\bfunction ContextBreakdownBar\b/);
  assert.doesNotMatch(usageTab, /\bfunction ContextBreakdownCard\b/);
  assert.match(traceDetail, /<ToolRecordsList\b/);
  assert.match(chatStream, /<ToolRecordsList\b/);
  assert.doesNotMatch(traceDetail, /\bfunction ToolRecordsView\b/);
  assert.doesNotMatch(chatStream, /完整输出（宿主记录，stdout／stderr 合并，已脱敏）/);
});
