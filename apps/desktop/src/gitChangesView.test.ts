import assert from 'node:assert/strict';
import test from 'node:test';
import type { BatchReview, GitTreeStatus, ObjectVersion, ReviewFile } from '@durio/protocol';
import {
  changesPresentation,
  gitChangesView,
  reviewSessionKey,
  selectedReviewSession,
  sessionBatches,
  sessionEmptyLine,
} from './gitChangesView.ts';
import { activeComparison, fileComparison } from './gitDiffView.ts';

const ready = (): Extract<GitTreeStatus, { state: 'ready' }> => ({
  state: 'ready',
  repository: {
    root: '/repository',
    rootAboveWorkspace: false,
    linkedWorktree: false,
    head: { kind: 'branch', name: 'topic' },
    upstream: { name: 'origin/topic', ahead: 2, behind: 3 },
  },
  entries: [],
  nested: [],
  changes: {
    staged: [{ path: 'partial', status: 'modified', partiallyStaged: true }],
    unstaged: [{ path: 'partial', status: 'modified', partiallyStaged: true }],
    untracked: [{ path: 'new', status: 'untracked', partiallyStaged: false }],
  },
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
    seq: 1,
    state: 'released',
    openedAt: 1,
    baselineId: 'checkpoint',
    rootPath: '/repository',
    result: { checkpointId: 'result', capturedAt: 2 },
    files,
    restores: [],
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
    { id: 'run-a', taskId: 'task-a', sessionId: 'session-a', workspaceId: 'ws' },
    { id: 'run-a2', taskId: 'task-a2', sessionId: 'session-a', workspaceId: 'ws' },
    { id: 'run-b', taskId: 'task-b', sessionId: 'session-b', workspaceId: 'ws' },
    { id: 'run-away', taskId: 'task-away', sessionId: 'session-a', workspaceId: 'away' },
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
    runIds: ['run-a', 'run-a2'],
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
