import assert from 'node:assert/strict';
import test from 'node:test';
import type { HistorySearchHit, HistorySearchQuery, HistorySearchResult } from '@durio/protocol';
import {
  buildHistorySearchQuery,
  createHistorySearchController,
  describeHitSource,
  describeResultSummary,
  describeSearchMode,
  effectiveScope,
  expandEntityKinds,
  formatHitTimestamp,
  initialHistorySearchState,
  SHORT_QUERY_NOTICE,
  splitSnippetSegments,
  toggleFilterChip,
  type HistorySearchState,
} from './historySearchView.ts';

function sampleHit(overrides: Partial<HistorySearchHit> = {}): HistorySearchHit {
  return {
    entityKind: 'runOutput',
    entityId: 'run-1',
    projectId: 'proj-1',
    projectName: '核心平台',
    projectArchived: false,
    workspaceId: 'ws-1',
    workspaceLabel: 'desktop',
    workspaceRemoved: false,
    taskId: 'task-1',
    runId: 'run-1',
    turnId: 'turn-1',
    recordedAt: 1_730_000_000_000,
    snippet: '已完成 FTS5 全文检索同步',
    matches: [{ start: 4, end: 8 }],
    ...overrides,
  };
}

function sampleResult(overrides: Partial<HistorySearchResult> = {}): HistorySearchResult {
  return {
    query: 'FTS5',
    mode: 'fts5Trigram',
    hits: [sampleHit()],
    truncated: false,
    ...overrides,
  };
}

test('scope defaults and falls back to allProjects when no current project is open', () => {
  assert.equal(initialHistorySearchState(true).scope, 'currentProject');
  assert.equal(initialHistorySearchState(false).scope, 'allProjects');
  assert.equal(effectiveScope('currentProject', undefined), 'allProjects');
  assert.equal(effectiveScope('currentProject', 'proj-1'), 'currentProject');
  assert.equal(effectiveScope('allProjects', 'proj-1'), 'allProjects');

  const noProjectQuery = buildHistorySearchQuery(
    { query: '  搜索词  ', scope: 'currentProject', selectedChips: [] },
    undefined,
  );
  assert.deepEqual(noProjectQuery, { query: '搜索词' });

  const scopedQuery = buildHistorySearchQuery(
    { query: '  FTS5  ', scope: 'currentProject', selectedChips: ['verification'] },
    'proj-1',
  );
  assert.deepEqual(scopedQuery, {
    query: 'FTS5',
    projectId: 'proj-1',
    entityKinds: ['verificationCheck', 'verificationConfirmation', 'verificationGap'],
  });
});

test('filter chips toggle cleanly and expand verification into all three verification kinds', () => {
  let chips = toggleFilterChip([], 'turnInput');
  assert.deepEqual(chips, ['turnInput']);
  chips = toggleFilterChip(chips, 'verification');
  assert.deepEqual(chips, ['turnInput', 'verification']);
  assert.deepEqual(expandEntityKinds(chips), [
    'turnInput',
    'verificationCheck',
    'verificationConfirmation',
    'verificationGap',
  ]);
  chips = toggleFilterChip(chips, 'turnInput');
  assert.deepEqual(chips, ['verification']);
  chips = toggleFilterChip(chips, 'verification');
  assert.deepEqual(chips, []);
  assert.equal(expandEntityKinds(chips), undefined);
});

test('mode notice honestly discloses shortQueryFallback and hides for fts5Trigram or empty query', () => {
  assert.equal(describeSearchMode(undefined), undefined);
  assert.equal(describeSearchMode(sampleResult({ query: '', hits: [] })), undefined);
  assert.equal(describeSearchMode(sampleResult({ mode: 'fts5Trigram' })), undefined);
  assert.equal(describeSearchMode(sampleResult({ query: '配置', mode: 'shortQueryFallback' })), SHORT_QUERY_NOTICE);

  assert.equal(describeResultSummary(sampleResult({ query: '不存在', hits: [] })), '未找到包含「不存在」的历史记录');
  assert.equal(
    describeResultSummary(sampleResult({ query: '配置', mode: 'shortQueryFallback', truncated: true })),
    '共命中 1 条（短词子串扫描）（已达单次展示上限，可加长关键词或限定项目缩小范围）',
  );
  assert.equal(describeResultSummary(sampleResult()), '共命中 1 条（FTS5 全文索引）');
});

test('hit provenance labels distinguish current project, other project, archived project, and removed workspace', () => {
  const current = describeHitSource(sampleHit(), 'proj-1');
  assert.equal(current.kindLabel, '模型回复');
  assert.equal(current.actionLabel, '在工作台查看');
  assert.equal(current.workspaceRemoved, false);

  const other = describeHitSource(sampleHit({ projectId: 'proj-2', entityKind: 'verificationCheck' }), 'proj-1');
  assert.equal(other.kindLabel, '验证检查');
  assert.equal(other.actionLabel, '切换并查看');

  const archived = describeHitSource(
    sampleHit({ projectId: 'proj-3', projectArchived: true, workspaceRemoved: true, entityKind: 'verificationGap' }),
    'proj-1',
  );
  assert.equal(archived.kindLabel, '带缺口结束');
  assert.equal(archived.projectArchived, true);
  assert.equal(archived.workspaceRemoved, true);
  assert.equal(archived.actionLabel, '恢复并查看项目');
});

test('splitSnippetSegments handles CJK, emoji surrogate pairs, overlaps, and out-of-bounds ranges safely', () => {
  const emojiSnippet = '核心 🚀 Phoenix 与 Phoenix';
  const firstStart = emojiSnippet.indexOf('Phoenix');
  const secondStart = emojiSnippet.lastIndexOf('Phoenix');
  const segments = splitSnippetSegments(emojiSnippet, [
    { start: secondStart, end: secondStart + 7 },
    { start: firstStart, end: firstStart + 7 },
  ]);
  assert.deepEqual(segments, [
    { start: 0, text: '核心 🚀 ', highlight: false },
    { start: firstStart, text: 'Phoenix', highlight: true },
    { start: firstStart + 7, text: ' 与 ', highlight: false },
    { start: secondStart, text: 'Phoenix', highlight: true },
  ]);

  // 重叠与越界区间安全归一，不截断也不抛错。
  const merged = splitSnippetSegments('abcdef', [
    { start: -5, end: 3 },
    { start: 2, end: 5 },
    { start: 10, end: 20 },
  ]);
  assert.deepEqual(merged, [
    { start: 0, text: 'abcde', highlight: true },
    { start: 5, text: 'f', highlight: false },
  ]);
  assert.deepEqual(splitSnippetSegments('', [{ start: 0, end: 1 }]), []);
  assert.match(formatHitTimestamp(1_730_000_000_000), /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/);
  assert.equal(formatHitTimestamp(0), '');
});

test('controller debounces input, discards stale out-of-order responses, and clears immediately on empty query', async () => {
  const scheduled: Array<() => void> = [];
  const calls: Array<{
    query: HistorySearchQuery;
    resolve: (r: HistorySearchResult) => void;
    reject: (e: unknown) => void;
  }> = [];
  let latest: HistorySearchState = initialHistorySearchState(true);

  const controller = createHistorySearchController(
    {
      search: (query) =>
        new Promise<HistorySearchResult>((resolve, reject) => {
          calls.push({ query, resolve, reject });
        }),
    },
    (next) => {
      latest = next;
    },
    {
      currentProjectId: 'proj-1',
      debounceMs: 180,
      timer: {
        schedule: (fn) => {
          scheduled.push(fn);
          return fn;
        },
        cancel: (handle) => {
          const idx = scheduled.indexOf(handle as () => void);
          if (idx >= 0) scheduled.splice(idx, 1);
        },
      },
    },
  );

  // 输入防抖：快速键入两次只发出最后一次。
  controller.setQuery('配置');
  assert.equal(calls.length, 0);
  assert.equal(scheduled.length, 1);
  controller.setQuery('配置索引');
  assert.equal(scheduled.length, 1, 'previous debounce timer cancelled');
  scheduled.shift()?.();
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0]?.query, { query: '配置索引', projectId: 'proj-1' });
  assert.equal(latest.loading, true);

  // 竞态保护：切换范围立即发起第 2 次请求；即便第 1 次慢响应更晚到达，也绝不覆盖第 2 次结果。
  controller.setScope('allProjects');
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1]?.query, { query: '配置索引' });

  const newer = sampleResult({ query: '配置索引', hits: [sampleHit({ entityId: 'new-hit' })] });
  const stale = sampleResult({ query: '配置索引', hits: [sampleHit({ entityId: 'stale-hit' })] });
  calls[1]?.resolve(newer);
  await Promise.resolve();
  assert.equal(latest.loading, false);
  assert.equal(latest.result?.hits[0]?.entityId, 'new-hit');

  calls[0]?.resolve(stale);
  await Promise.resolve();
  assert.equal(latest.result?.hits[0]?.entityId, 'new-hit', 'stale response must be discarded');

  // 切筛选芯片并模拟报错后，清空输入立刻重置结果与错误，且后续迟到错误被忽略。
  controller.toggleChip('runOutput');
  assert.equal(calls.length, 3);
  assert.deepEqual(calls[2]?.query, { query: '配置索引', entityKinds: ['runOutput'] });
  controller.setQuery('   ');
  assert.equal(latest.loading, false);
  assert.equal(latest.result, undefined);
  assert.equal(latest.error, undefined);
  calls[2]?.reject(new Error('stale error'));
  await Promise.resolve();
  assert.equal(latest.error, undefined, 'stale error after clear must be ignored');

  // 正常错误能如实呈现。
  controller.setQuery('测试错误');
  scheduled.shift()?.();
  calls[3]?.reject('只读查询失败');
  await Promise.resolve();
  assert.equal(latest.loading, false);
  assert.equal(latest.error, '只读查询失败');

  // 关闭后不再回调。
  const snapshotBeforeClose = latest;
  controller.close();
  controller.setQuery('已关闭');
  assert.equal(latest, snapshotBeforeClose);
});

test('controller recovers cleanly across React StrictMode close -> open cycle while invalidating prior in-flight requests', async () => {
  const scheduled: Array<() => void> = [];
  const calls: Array<{
    query: HistorySearchQuery;
    resolve: (r: HistorySearchResult) => void;
    reject: (e: unknown) => void;
  }> = [];
  let latest: HistorySearchState = initialHistorySearchState(true);
  const current = () => latest;

  const controller = createHistorySearchController(
    {
      search: (query) =>
        new Promise<HistorySearchResult>((resolve, reject) => {
          calls.push({ query, resolve, reject });
        }),
    },
    (next) => {
      latest = next;
    },
    {
      currentProjectId: 'proj-1',
      debounceMs: 180,
      timer: {
        schedule: (fn) => {
          scheduled.push(fn);
          return fn;
        },
        cancel: (handle) => {
          const idx = scheduled.indexOf(handle as () => void);
          if (idx >= 0) scheduled.splice(idx, 1);
        },
      },
    },
  );

  // 模拟 StrictMode：挂载 -> 发起请求 -> 清理 close() -> 重新挂载 open()。
  controller.open();
  controller.setQuery('严格模式');
  controller.submitNow();
  assert.equal(calls.length, 1);
  assert.equal(current().loading, true);

  controller.close();
  controller.setQuery('关闭期间忽略');
  assert.equal(calls.length, 1, 'calls while closed must not trigger new requests');
  assert.equal(scheduled.length, 0, 'closed controller must not schedule timers');

  controller.open();
  assert.equal(current().loading, false, 'open() must clear stale loading state from cancelled in-flight request');

  // close() 之前发出的在途请求即使在 open() 之后到达，也必须继续被作废。
  calls[0]?.resolve(sampleResult({ query: '严格模式', hits: [sampleHit({ entityId: 'stale-before-close' })] }));
  await Promise.resolve();
  assert.equal(current().result, undefined, 'pre-close in-flight request must remain invalidated after open()');

  // open() 之后的正常输入与提交完全恢复可用。
  controller.setQuery('恢复可用');
  assert.equal(current().query, '恢复可用');
  scheduled.shift()?.();
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1]?.query, { query: '恢复可用', projectId: 'proj-1' });
  calls[1]?.resolve(sampleResult({ query: '恢复可用', hits: [sampleHit({ entityId: 'fresh-after-open' })] }));
  await Promise.resolve();
  assert.equal(current().loading, false);
  assert.equal(current().result?.hits[0]?.entityId, 'fresh-after-open');
});
