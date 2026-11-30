import assert from 'node:assert/strict';
import test from 'node:test';
import type { BatchReview, GitTreeStatus, ObjectVersion, ReviewFile } from '@durio/protocol';
import {
  changesPresentation,
  gitChangesView,
  projectSessionBatches,
  reviewSessionKey,
  selectedReviewSession,
  sessionBatches,
  sessionEmptyLine,
} from './gitChangesView.ts';
import { activeComparison, fileComparison } from './gitDiffView.ts';
import { gitHeader, gitMark, gitRows } from './gitTreeView.ts';
import { batchCard } from './reviewView.ts';

const ready = (): Extract<GitTreeStatus, { state: 'ready' }> => ({
  state: 'ready',
  repository: {
    root: '/repository',
    rootAboveWorkspace: false,
    writesUnavailable: null,
    commitUnavailable: null,
    linkedWorktree: false,
    head: { kind: 'branch', name: 'topic' },
    branchCommit: '1111111111111111111111111111111111111111',
    upstream: { name: 'origin/topic', ahead: 2, behind: 3 },
    operation: null,
    indexLocked: false,
  },
  entries: [],
  nested: [],
  changes: {
    conflicts: [],
    staged: [{ path: 'partial', status: 'modified', partiallyStaged: true }],
    unstaged: [{ path: 'partial', status: 'modified', partiallyStaged: true }],
    untracked: [{ path: 'new', status: 'untracked', partiallyStaged: false }],
  },
});

test('merge conflicts have their own typed group and distinct tree letter with honest markerless guidance', () => {
  const status = ready();
  Object.assign(status.repository, { operation: 'merge' });
  Object.assign(status.changes, {
    conflicts: [
      { path: 'text', kind: 'bothModified', binary: false },
      { path: 'image', kind: 'bothModified', binary: true },
      { path: 'deleted', kind: 'deletedByUs', binary: false },
      { path: 'added', kind: 'bothAdded', binary: false },
    ],
  });
  status.entries = [{ path: 'deleted', status: 'conflict' }];
  const view = gitChangesView(status, [batch([reviewFile('text')])]);
  assert.match(view.header, /合并进行中 · 4 个文件有合并冲突/);
  assert.match(gitHeader(status).text, /合并进行中 · 4 个文件有合并冲突/);
  const group = view.groups.find((group) => group.label === '合并冲突');
  assert.ok(group, 'unmerged files must remain visible in their own group');
  assert.deepEqual(
    group.rows.map((row) => [row.path, row.status, row.badges]),
    [
      ['text', '双方修改', ['待审阅']],
      ['image', '双方修改', ['二进制', '需在终端或由 Agent 处理']],
      ['deleted', '当前侧删除，传入侧修改', ['需在终端或由 Agent 处理']],
      ['added', '双方新增', []],
    ],
  );
  assert.equal(group.comparison, null, 'unmerged index has no single diff baseline');
  assert.equal(gitMark(status, 'deleted'), 'X');
  assert.equal(gitRows([], status)[0]?.git, 'X', 'a missing conflicted file remains visible in the tree');
});

test('Git operation headers survive resolution until completion and cleared or failed refreshes remove old conflicts', () => {
  const status = ready();
  for (const [operation, text] of [
    ['merge', '合并进行中'],
    ['rebase', '变基进行中'],
    ['cherryPick', 'Cherry-pick进行中'],
    ['revert', 'Revert进行中'],
  ]) {
    Object.assign(status.repository, { operation });
    assert.ok(gitChangesView(status, []).header.includes(`${text} · 0 个文件有合并冲突`));
    assert.ok(gitHeader(status).text.includes(`${text} · 0 个文件有合并冲突`));
    assert.ok(!gitChangesView(status, []).groups.some((group) => group.label === '合并冲突'));
  }
  Object.assign(status.repository, { operation: null });
  assert.ok(!gitChangesView(status, []).header.includes('进行中'));
  assert.ok(!gitHeader(status).text.includes('合并冲突'));
  Object.assign(status.changes, { conflicts: [{ path: 'unmerged', kind: 'deletedByThem', binary: false }] });
  const unmerged = gitChangesView(status, []);
  assert.match(unmerged.header, /1 个文件有合并冲突/);
  assert.ok(!unmerged.header.includes('进行中'), 'unmerged stages alone never invent a running operation');
  assert.deepEqual(unmerged.groups[0]?.rows[0], {
    path: 'unmerged',
    status: '当前侧修改，传入侧删除',
    badges: ['需在终端或由 Agent 处理'],
    resolve: { action: { kind: 'markResolved', path: 'unmerged' }, hint: '' },
  });
  for (const failed of [undefined, { state: 'failed' as const, detail: 'index corrupt' }]) {
    assert.deepEqual(gitChangesView(failed, []).groups, []);
    assert.ok(!gitHeader(failed).text.includes('进行中'));
  }
});

test('rename conflict stages retain distinct labels and terminal guidance for each affected path', () => {
  const status = ready();
  Object.assign(status.changes, {
    conflicts: [
      { path: 'removed', kind: 'bothDeleted', binary: false },
      { path: 'current', kind: 'addedByUs', binary: false },
      { path: 'incoming', kind: 'addedByThem', binary: false },
    ],
  });
  assert.deepEqual(gitChangesView(status, []).groups[0]?.rows, [
    {
      path: 'removed',
      resolve: { action: { kind: 'markResolved', path: 'removed' }, hint: '' },
      status: '双方删除',
      badges: ['需在终端或由 Agent 处理'],
    },
    {
      path: 'current',
      resolve: { action: { kind: 'markResolved', path: 'current' }, hint: '' },
      status: '当前侧新增',
      badges: ['需在终端或由 Agent 处理'],
    },
    {
      path: 'incoming',
      resolve: { action: { kind: 'markResolved', path: 'incoming' }, hint: '' },
      status: '传入侧新增',
      badges: ['需在终端或由 Agent 处理'],
    },
  ]);
});

test('repository changes display independent scopes, groups, and partial staging with explicit comparisons', () => {
  const view = gitChangesView(ready(), []);
  assert.deepEqual(view.scopes, ['本会话批次改动', '仓库未提交改动']);
  assert.equal(view.header, 'topic · origin/topic · 领先 2／落后 3（相对上次获取）');
  assert.deepEqual(view.groups, [
    {
      label: '已暂存',
      comparison: 'indexToHead',
      compared: 'index 对 HEAD',
      rows: [{ path: 'partial', status: 'M', badges: ['部分暂存'] }],
    },
    {
      label: '未暂存',
      comparison: 'worktreeToIndex',
      compared: '工作区对 index',
      rows: [{ path: 'partial', status: 'M', badges: ['部分暂存'] }],
    },
    {
      label: '未跟踪',
      comparison: 'worktreeToIndex',
      compared: '工作区对 index',
      rows: [{ path: 'new', status: 'U', badges: [] }],
    },
  ]);
});

// 不透明的合成版本身份；文件版本与保存的批次结果保持一致。
const currentVersion: ObjectVersion = { kind: 'file', sha256: '2'.repeat(64), size: 5 };
const reviewFile = (path: string): ReviewFile => ({
  path,
  change: { kind: 'modified' },
  baseline: { kind: 'file', sha256: '1'.repeat(64), size: 4 },
  result: currentVersion,
  current: { state: 'read', version: currentVersion },
  currentObjectIdentity: `object:${path}`,
  sources: [],
  review: { state: 'pending', superseded: null },
});

function batch(files: ReviewFile[]): BatchReview {
  return {
    batchId: 'batch',
    runId: 'run',
    workspaceId: 'ws',
    workspaceLabel: 'repository',
    workspaceRemoved: false,
    relocationReadOnly: false,
    relocationReadOnlyReason: null,
    seq: 1,
    state: 'released',
    openedAt: 1,
    baselineId: 'checkpoint',
    rootPath: '/repository',
    result: { checkpointId: 'result', capturedAt: 2 },
    files,
    restores: [],
    checkpointClearedAt: null,
  };
}

test('pending review badges reflect pending files only and coexist with partial staging', () => {
  const accepted = reviewFile('new');
  accepted.review = { state: 'accepted', acceptance: { version: currentVersion, scope: 'file', acceptedAt: 3 } };
  const view = gitChangesView(ready(), [batch([reviewFile('partial'), accepted])]);
  assert.deepEqual(
    view.groups.map((group) => group.rows.map((row) => row.badges)),
    [[['部分暂存', '待审阅']], [['部分暂存', '待审阅']], [[]]],
  );
});

test('unavailable Git state clears the groups and exposes its reason while non Git has only batch changes', () => {
  assert.deepEqual(gitChangesView({ state: 'notRepository', nested: [] }, []), {
    scopes: ['本会话批次改动'],
    header: '',
    groups: [],
  });
  assert.deepEqual(gitChangesView({ state: 'failed', detail: 'index damaged' }, []), {
    scopes: ['本会话批次改动', '仓库未提交改动'],
    header: 'Git 读取失败：index damaged',
    groups: [],
  });
  assert.deepEqual(gitChangesView(undefined, []), {
    scopes: ['本会话批次改动', '仓库未提交改动'],
    header: '正在读取 Git 状态…',
    groups: [],
  });
  const status = ready();
  status.repository.head = { kind: 'detached', sha: '0123456789abcdef' };
  status.repository.upstream = null;
  assert.equal(gitChangesView(status, []).header, '游离 HEAD @01234567');
});

test('changing Workspace cannot display the prior repository or open a comparison without its current identity', () => {
  const prior = { workspaceId: 'old', status: ready() };
  const changed = changesPresentation(prior, 'new', [], '仓库未提交改动');
  assert.deepEqual(changed.groups, [], 'a prior Workspace must not populate current groups');
  assert.equal(changed.header, '正在读取 Git 状态…');
  assert.equal(changed.gitReady, false);
  const plain = changesPresentation(
    { workspaceId: 'new', status: { state: 'notRepository', nested: [] } },
    'new',
    [],
    '仓库未提交改动',
  );
  assert.equal(plain.scope, '本会话批次改动');
  assert.equal(plain.git, false);
  const empty = changesPresentation(prior, undefined, [], '仓库未提交改动');
  assert.deepEqual(empty.scopes, ['本会话批次改动']);
  const selected = fileComparison('old', 'path', 'worktreeToIndex');
  assert.equal(activeComparison(selected, 'new'), undefined);
  assert.equal(activeComparison(selected, 'old'), selected);
  assert.equal(activeComparison(undefined, 'old'), undefined);
  assert.equal(activeComparison(undefined, undefined), undefined);
  assert.equal(fileComparison(undefined, 'path', 'worktreeToIndex'), undefined);
});

test('switching Session changes visible batches and same-path pending badges without mixing other sessions or Workspaces', () => {
  const runs = [
    { id: 'run-a', taskId: 'task-a', sessionId: 'session-a', workspaceId: 'ws', turnSeq: 1 },
    { id: 'run-a2', taskId: 'task-a2', sessionId: 'session-a', workspaceId: 'ws', turnSeq: 1 },
    { id: 'run-b', taskId: 'task-b', sessionId: 'session-b', workspaceId: 'ws', turnSeq: 1 },
    { id: 'run-away', taskId: 'task-away', sessionId: 'session-a', workspaceId: 'away', turnSeq: 1 },
  ];
  const accepted = reviewFile('partial');
  accepted.review = { state: 'accepted', acceptance: { version: currentVersion, scope: 'file', acceptedAt: 3 } };
  const all = [
    { ...batch([accepted]), batchId: 'batch-a', runId: 'run-a' },
    { ...batch([]), batchId: 'batch-a2', runId: 'run-a2' },
    { ...batch([reviewFile('partial')]), batchId: 'batch-b', runId: 'run-b' },
    { ...batch([reviewFile('partial')]), batchId: 'batch-away', runId: 'run-away' },
  ];
  const first = selectedReviewSession(runs, 'ws', 'task-a');
  assert.deepEqual(first, {
    state: 'selected',
    workspaceId: 'ws',
    sessionId: 'session-a',
    runs: [
      { id: 'run-a', turnSeq: 1 },
      { id: 'run-a2', turnSeq: 1 },
    ],
  });
  const shownA = sessionBatches(all, 'ws', first);
  assert.deepEqual(
    shownA.map((batch) => batch.batchId),
    ['batch-a', 'batch-a2'],
  );
  assert.deepEqual(gitChangesView(ready(), shownA).groups[0]?.rows[0]?.badges, ['部分暂存']);
  const second = selectedReviewSession(runs, 'ws', 'task-b');
  assert.notEqual(
    reviewSessionKey(first),
    reviewSessionKey(second),
    'changing Session invalidates its open comparison',
  );
  assert.equal(
    reviewSessionKey(first),
    reviewSessionKey(selectedReviewSession(runs, 'ws', 'task-a2')),
    'another Task in the same Session keeps the same scope',
  );
  const shownB = sessionBatches(all, 'ws', second);
  assert.deepEqual(
    shownB.map((batch) => batch.batchId),
    ['batch-b'],
  );
  assert.deepEqual(gitChangesView(ready(), shownB).groups[0]?.rows[0]?.badges, ['部分暂存', '待审阅']);
  const oldDiff = fileComparison('ws', 'partial', 'batch', shownA[0]);
  assert.equal(
    activeComparison(oldDiff, 'ws', shownB),
    undefined,
    'a batch diff from the previous Session must disappear',
  );
  assert.equal(activeComparison(oldDiff, 'ws', shownA), oldDiff);
  assert.deepEqual(sessionBatches(all, 'away', second), []);
  const fresh = selectedReviewSession(runs, 'ws', null);
  assert.equal(reviewSessionKey(fresh), undefined);
  assert.deepEqual(sessionBatches(all, 'ws', fresh), []);
  assert.match(sessionEmptyLine(fresh, []), /请选择一个 Run/);
  assert.match(sessionEmptyLine(first, []), /本会话还没有/);
  assert.equal(sessionEmptyLine(first, shownA), '');
  assert.deepEqual(selectedReviewSession(runs, 'ws', 'not-read-yet'), { state: 'none', workspaceId: 'ws' });
});

// 票 109：seq 是 Run 内序号，同一会话两个 Run 的首个批次都是 #1；标题补上 Run 列表里对它的称呼（第几轮）。
test('batches from different Runs of one Session name their Run in the title while a Run keeps its own seq', () => {
  const runs = [
    { id: 'run-2', taskId: 'task', sessionId: 'session', workspaceId: 'ws', turnSeq: 2 },
    { id: 'run-1', taskId: 'task', sessionId: 'session', workspaceId: 'ws', turnSeq: 1 },
  ];
  const all = [
    { ...batch([]), batchId: 'second-run-2', runId: 'run-2', seq: 2 },
    { ...batch([]), batchId: 'first-run-2', runId: 'run-2', seq: 1 },
    { ...batch([]), batchId: 'first-run-1', runId: 'run-1', seq: 1 },
  ];
  const shown = sessionBatches(all, 'ws', selectedReviewSession(runs, 'ws', 'task'));
  assert.deepEqual(
    shown.map((batch) => [batch.batchId, batch.seq, batchCard(batch).title]),
    [
      ['second-run-2', 2, 'Change Batch #2 · 第 2 轮'],
      ['first-run-2', 1, 'Change Batch #1 · 第 2 轮'],
      ['first-run-1', 1, 'Change Batch #1 · 第 1 轮'],
    ],
  );
});

test('staged-only, unstaged-only and untracked files stay in their own visible groups', () => {
  const status = ready();
  status.changes.staged.push({ path: 'only-index', status: 'added', partiallyStaged: false });
  status.changes.unstaged.push({ path: 'only-worktree', status: 'deleted', partiallyStaged: false });
  const groups = gitChangesView(status, []).groups;
  assert.deepEqual(
    groups.map((group) => group.rows.map((row) => row.path)),
    [['partial', 'only-index'], ['partial', 'only-worktree'], ['new']],
    'staged group must show its own files, even when a partially staged path appears in both groups',
  );
});

test('a Workspace below the repository root says so in the changes header and offers no marking resolved', () => {
  const status = ready();
  status.repository.writesUnavailable = '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作';
  status.changes.conflicts = [{ path: 'text', kind: 'bothModified', binary: false }];
  const view = gitChangesView(status, []);
  assert.match(view.header, /请改为打开仓库根后操作/);
  const conflicts = view.groups.find((group) => group.label === '合并冲突');
  assert.equal(conflicts?.rows[0]?.resolve, undefined);
  assert.ok(conflicts?.resolve, 'asking durio to resolve only edits working files and stays available');
});

test('票 147: session batches aggregate across project Workspaces while Git changes isolate badges and scope headers to the selected Workspace', () => {
  const runs = [
    { id: 'run-web', taskId: 'task-1', sessionId: 'sess-1', workspaceId: 'ws-web', turnSeq: 1 },
    { id: 'run-api', taskId: 'task-2', sessionId: 'sess-1', workspaceId: 'ws-api', turnSeq: 2 },
  ];
  const session = selectedReviewSession(runs, 'ws-web', 'task-1', new Set(['ws-web', 'ws-api']));
  assert.equal(session.state, 'selected');
  assert.deepEqual(session.runs, [
    { id: 'run-web', turnSeq: 1 },
    { id: 'run-api', turnSeq: 2 },
  ]);

  const batchWeb: BatchReview = {
    ...batch([]),
    batchId: 'b-web',
    runId: 'run-web',
    workspaceId: 'ws-web',
    workspaceLabel: 'web',
  };
  const batchApi: BatchReview = {
    ...batch([reviewFile('partial')]),
    batchId: 'b-api',
    runId: 'run-api',
    workspaceId: 'ws-api',
    workspaceLabel: 'api',
  };
  const aggregated = projectSessionBatches([batchApi, batchWeb], session);
  assert.deepEqual(
    aggregated.map((b) => [b.batchId, b.workspaceId, b.turnSeq]),
    [
      ['b-api', 'ws-api', 2],
      ['b-web', 'ws-web', 1],
    ],
  );

  // Selected Workspace is ws-web: pending 'partial' in sibling ws-api must NOT leak a '待审阅' badge onto ws-web!
  const webView = changesPresentation(
    { workspaceId: 'ws-web', status: ready() },
    'ws-web',
    aggregated,
    '仓库未提交改动',
    'web',
  );
  assert.equal(webView.header, 'web · topic · origin/topic · 领先 2／落后 3（相对上次获取）');
  assert.equal(webView.branchLabel, 'topic');
  assert.deepEqual(webView.groups[0]?.rows[0]?.badges, ['部分暂存']);

  // Selected Workspace is ws-api: its own pending 'partial' DOES show '待审阅'.
  const apiView = changesPresentation(
    { workspaceId: 'ws-api', status: ready() },
    'ws-api',
    aggregated,
    '仓库未提交改动',
    'api',
  );
  assert.equal(apiView.header, 'api · topic · origin/topic · 领先 2／落后 3（相对上次获取）');
  assert.deepEqual(apiView.groups[0]?.rows[0]?.badges, ['部分暂存', '待审阅']);

  // Non-Git Workspace hides '仓库未提交改动' and explicitly reports '不是 git 仓库'.
  const docsView = changesPresentation(
    { workspaceId: 'ws-docs', status: { state: 'notRepository', nested: [] } },
    'ws-docs',
    aggregated,
    '仓库未提交改动',
    'docs',
  );
  assert.deepEqual(docsView.scopes, ['本会话批次改动']);
  assert.equal(docsView.scope, '本会话批次改动');
  assert.equal(docsView.header, 'docs · 不是 git 仓库');
  assert.equal(docsView.branchLabel, undefined);
});
