import assert from 'node:assert/strict';
import test from 'node:test';
import { createHash } from 'node:crypto';
import type { BatchReview, DiffSide, GitComparison, GitTreeStatus } from '@durio/protocol';
import {
  checkpointDiffPane,
  chooseDiff,
  comparisonRequest,
  diffChoices,
  followComparison,
  gitDiffPane,
  selectedDiffError,
  selectedDiffPane,
  type ComparisonView,
  type FileComparison,
} from './gitDiffView.ts';
import type { DiffPane } from './reviewView.ts';

const text = (text: string): DiffSide => ({
  kind: 'text',
  text,
  version: { kind: 'file', sha256: createHash('sha256').update(text).digest('hex'), size: Buffer.byteLength(text) },
});

test('Git diffs label the actual versions and never offer batch acceptance', () => {
  const examples: Array<[GitComparison, string, string, string]> = [
    ['indexToHead', 'index 对 HEAD', 'head', 'staged'],
    ['worktreeToIndex', '工作区对 index', 'staged', 'disk'],
    ['worktreeToHead', '工作区对 HEAD', 'head', 'disk'],
  ];
  for (const [comparison, label, before, after] of examples) {
    const pane = gitDiffPane({ path: 'file.ts', comparison, baseline: text(before), current: text(after) });
    assert.equal(pane.compared, label);
    assert.equal(pane.title, 'file.ts');
    assert.deepEqual(pane.text, { original: before, modified: after });
    assert.equal(pane.accept, undefined, 'Git comparison is not a batch review decision');
  }
});

test('Git diffs keep unreadable and binary versions visible without pretending they are text', () => {
  const pane = gitDiffPane({
    path: 'asset',
    comparison: 'worktreeToIndex',
    baseline: { kind: 'notText', reason: 'binary', version: { kind: 'file', sha256: 'abcd'.padEnd(64, '0'), size: 4 } },
    current: { kind: 'unreadable', detail: 'directory replaced' },
  });
  assert.equal(pane.text, undefined);
  assert.deepEqual(pane.notes, [
    'index · 文件 · abcd00000000 · 4\u00a0字节（不是文本，按完整文件审阅）',
    '工作区 · 读不到：directory replaced',
  ]);
});

test('baseline choices separate batch, saved checkpoint, HEAD and index comparisons', () => {
  const batch: BatchReview = {
    batchId: 'b',
    runId: 'r',
    workspaceId: 'ws',
    workspaceLabel: 'ws',
    workspaceRemoved: false,
    relocationReadOnly: false,
    relocationReadOnlyReason: null,
    seq: 1,
    state: 'released',
    openedAt: 1,
    baselineId: 'before',
    rootPath: '/ws',
    result: { checkpointId: 'after', capturedAt: 2 },
    files: [],
    restores: [],
    checkpointClearedAt: null,
  };
  assert.deepEqual(diffChoices(true, batch), [
    { label: '改动批次', options: [{ value: 'batch', label: '批次基线 · before' }] },
    { label: '代码检查点', options: [{ value: 'checkpoint', label: '批次结果检查点 · after' }] },
    {
      label: 'Git',
      options: [
        { value: 'worktreeToHead', label: 'HEAD · 工作区对 HEAD' },
        { value: 'worktreeToIndex', label: 'index · 工作区对 index' },
        { value: 'indexToHead', label: 'HEAD · index 对 HEAD（已暂存）' },
      ],
    },
  ]);
  assert.deepEqual(diffChoices(false, { ...batch, result: null }), [
    { label: '改动批次', options: [{ value: 'batch', label: '批次基线 · before' }] },
  ]);
  assert.deepEqual(
    diffChoices(true).map((group) => group.label),
    ['Git'],
  );
});

test('changing or closing a comparison rejects late content and a failed read clears the last diff', async () => {
  const delayed = Promise.withResolvers<ReturnType<typeof gitDiffPane>>();
  const old = gitDiffPane({ path: 'old', comparison: 'indexToHead', baseline: text('old'), current: text('old') });
  const current = gitDiffPane({ path: 'new', comparison: 'worktreeToIndex', baseline: text('a'), current: text('b') });
  let state: ComparisonView | undefined;
  const control = followComparison(
    async (request) => {
      if (request.path === 'old') return delayed.promise;
      if (request.path === 'failed') throw new Error('index unreadable');
      return current;
    },
    (view) => {
      state = view;
    },
  );
  const pending = control.open({ kind: 'git', workspaceId: 'a', path: 'old', comparison: 'indexToHead' });
  assert.deepEqual(state, { loading: true }, 'loading must clear any prior comparison');
  await control.open({ kind: 'git', workspaceId: 'b', path: 'new', comparison: 'worktreeToIndex' });
  assert.deepEqual(state, { loading: false, pane: current });
  delayed.resolve(old);
  await pending;
  assert.deepEqual(state, { loading: false, pane: current }, 'a late read cannot overwrite a new workspace');
  await control.open({ kind: 'git', workspaceId: 'b', path: 'failed', comparison: 'worktreeToHead' });
  assert.deepEqual(state, { loading: false, error: 'Error: index unreadable' });
  const another = Promise.withResolvers<ReturnType<typeof gitDiffPane>>();
  const closing = followComparison(
    () => another.promise,
    (view) => {
      state = view;
    },
  );
  const flight = closing.open({ kind: 'git', workspaceId: 'b', path: 'new', comparison: 'worktreeToIndex' });
  closing.clear();
  another.resolve(current);
  await flight;
  assert.deepEqual(state, { loading: false }, 'closing a comparison also invalidates its in-flight read');
});

test('reopening the same comparison after the repository changes keeps the shown diff until new contents arrive (ticket 113)', async () => {
  const reads: Array<PromiseWithResolvers<DiffPane>> = [];
  let state: ComparisonView | undefined;
  const control = followComparison(
    () => {
      reads.push(Promise.withResolvers<DiffPane>());
      return reads.at(-1)!.promise;
    },
    (view) => {
      state = view;
    },
  );
  const reopen = async (result: DiffPane | Error) => {
    const flight = control.open({ kind: 'git', workspaceId: 'ws', path: 'file', comparison: 'worktreeToHead' });
    const read = reads.at(-1)!;
    if (result instanceof Error) read.reject(result);
    else read.resolve(result);
    await flight;
  };
  const versions = (head: string, disk: string) =>
    gitDiffPane({ path: 'file', comparison: 'worktreeToHead', baseline: text(head), current: text(disk) });
  const shown = versions('a', 'b');
  await reopen(shown);
  const reread = control.open({ kind: 'git', workspaceId: 'ws', path: 'file', comparison: 'worktreeToHead' });
  assert.deepEqual(state, { loading: false, pane: shown }, 'a reread of the same comparison must not clear the diff');
  reads.at(-1)!.resolve(versions('a', 'b'));
  await reread;
  assert.equal(state?.pane, shown, 'unchanged contents keep the shown pane, so the inline diff is not remounted');
  await reopen(versions('b', 'b'));
  assert.deepEqual(state, { loading: false, pane: versions('b', 'b') }, 'a commit shows the new HEAD version');
  await reopen(new Error('文件尚有合并冲突，没有单一的 index 版本'));
  assert.deepEqual(state, { loading: false, error: 'Error: 文件尚有合并冲突，没有单一的 index 版本' });
  await reopen(versions('b', 'c'));
  assert.deepEqual(state, { loading: false, pane: versions('b', 'c') }, 'once the merge is aborted the reason goes');
  await control.open(undefined);
  const recovered = control.open({ kind: 'git', workspaceId: 'ws', path: 'file', comparison: 'worktreeToHead' });
  assert.deepEqual(state, { loading: true }, 'after Git could not be read the comparison opens afresh');
  reads.at(-1)!.resolve(versions('b', 'c'));
  await recovered;
});

test('choosing a baseline keeps Git workspace identity separate from batch and checkpoint identity', () => {
  const selection: FileComparison = { workspaceId: 'workspace', path: 'file', choice: 'indexToHead' };
  assert.deepEqual(comparisonRequest(selection, 'worktreeToIndex'), {
    kind: 'git',
    workspaceId: 'workspace',
    path: 'file',
    comparison: 'worktreeToIndex',
  });
  assert.equal(comparisonRequest(selection, 'batch'), undefined);
  assert.equal(comparisonRequest(selection, 'checkpoint'), undefined);
  selection.batch = {
    batchId: 'batch',
    runId: 'r',
    workspaceId: 'workspace',
    workspaceLabel: 'ws',
    workspaceRemoved: false,
    relocationReadOnly: false,
    relocationReadOnlyReason: null,
    seq: 1,
    state: 'released',
    openedAt: 1,
    baselineId: 'before',
    rootPath: '/ws',
    result: { checkpointId: 'after', capturedAt: 2 },
    files: [],
    restores: [],
    checkpointClearedAt: null,
  };
  assert.deepEqual(comparisonRequest(selection, 'batch'), {
    kind: 'batch',
    batchId: 'batch',
    path: 'file',
    baselineId: 'before',
  });
  assert.deepEqual(comparisonRequest(selection, 'checkpoint'), {
    kind: 'checkpoint',
    batchId: 'batch',
    path: 'file',
    baselineId: 'after',
  });
  selection.batch.result = null;
  assert.equal(comparisonRequest(selection, 'checkpoint'), undefined);
});

test('an unavailable comparison clears content and cannot keep the previous Git versions on screen', async () => {
  const selection: FileComparison = { workspaceId: 'ws', path: 'file', choice: 'worktreeToHead' };
  assert.equal(comparisonRequest(selection, 'worktreeToHead', false), undefined);
  const pane = gitDiffPane({ path: 'file', comparison: 'indexToHead', baseline: text('a'), current: text('b') });
  assert.equal(selectedDiffPane({ loading: false, pane }, undefined), undefined);
  const request = comparisonRequest(selection, 'worktreeToHead', true)!;
  assert.equal(selectedDiffPane({ loading: false, pane }, request), pane);
  let view: ComparisonView | undefined;
  const control = followComparison(
    async () => pane,
    (state) => {
      view = state;
    },
  );
  await control.open(request);
  await control.open(undefined);
  assert.deepEqual(view, { loading: false });
  assert.equal(chooseDiff(diffChoices(true), 'worktreeToIndex', 'worktreeToHead'), 'worktreeToIndex');
  assert.equal(chooseDiff(diffChoices(false), 'worktreeToIndex', 'batch'), 'batch');
});

test('a Git comparison not read because Git failed says why, in the words of the status header (ticket 113)', () => {
  const selection: FileComparison = { workspaceId: 'ws', path: 'file', choice: 'worktreeToHead' };
  const failed: GitTreeStatus = {
    state: 'failed',
    detail: "index 文件内容无效：'/ws/.git/index' 只有 17 字节，短于 Git index 的最小长度; class=Index (10)",
  };
  const stale: ComparisonView = { loading: false, error: 'Error: 文件尚有合并冲突，没有单一的 index 版本' };
  for (const choice of ['worktreeToHead', 'worktreeToIndex', 'indexToHead'] as const) {
    assert.equal(
      selectedDiffError(stale, comparisonRequest(selection, choice, false), choice, failed),
      "Git 读取失败：index 文件内容无效：'/ws/.git/index' 只有 17 字节，短于 Git index 的最小长度; class=Index (10)",
    );
  }
  const request = comparisonRequest(selection, 'worktreeToHead', true);
  assert.equal(
    selectedDiffError(stale, request, 'worktreeToHead', failed),
    stale.error,
    'a comparison that was read shows the reason its read gave',
  );
  assert.equal(
    selectedDiffError(stale, undefined, 'worktreeToHead', undefined),
    undefined,
    'a manual refresh is no failure',
  );
  assert.equal(selectedDiffError(stale, undefined, 'batch', failed), undefined, 'a missing batch is not a Git failure');
});

test('a saved checkpoint comparison names that checkpoint and does not act as batch acceptance', () => {
  const pane = checkpointDiffPane(
    {
      batchId: 'batch',
      path: 'file',
      baseline: text('saved'),
      current: text('disk'),
      currentObjectIdentity: 'object',
    },
    'saved-checkpoint',
  );
  assert.equal(pane.compared, '代码检查点（saved-checkpoint）→ 磁盘现在');
  assert.deepEqual(pane.text, { original: 'saved', modified: 'disk' });
  assert.equal(pane.accept, undefined);
});
