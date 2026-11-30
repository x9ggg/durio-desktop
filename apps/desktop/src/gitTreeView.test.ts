import { strict as assert } from 'node:assert';
import { test, type TestContext } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import type { GitTreeStatus } from '@durio/protocol';
import { followGitTree, followWindowFocus, gitHeader, gitMark, gitRows, type GitTreeView } from './gitTreeView.ts';
import { treeRows } from './fileTreeView.ts';
import { changesPresentation } from './gitChangesView.ts';
import { gitCommitView } from './gitCommitView.ts';
import { historyWorkspaces } from './gitHistoryView.ts';

const ready = (): Extract<GitTreeStatus, { state: 'ready' }> => ({
  state: 'ready',
  repository: {
    root: '/repo',
    rootAboveWorkspace: true,
    writesUnavailable: '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作',
    commitUnavailable: '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作',
    linkedWorktree: false,
    head: { kind: 'branch', name: 'main' },
    branchCommit: '1111111111111111111111111111111111111111',
    upstream: null,
    operation: null,
    indexLocked: false,
  },
  entries: [],
  changes: { staged: [], unstaged: [], untracked: [], conflicts: [] },
  nested: [],
});

test('the Git header shows the branch and offers the repository root only for a subdirectory', () => {
  assert.deepEqual(gitHeader(ready()), { text: 'main · 仓库根在上级：/repo', root: '/repo' });
});

test('detached worktrees, non repositories and failed reads show their own facts', () => {
  const worktree = ready();
  worktree.repository.rootAboveWorkspace = false;
  worktree.repository.linkedWorktree = true;
  worktree.repository.head = { kind: 'detached', sha: '0123456789abcdef' };
  assert.deepEqual(gitHeader(worktree), { text: '游离 HEAD @01234567 · linked worktree' });
  assert.deepEqual(gitHeader({ state: 'notRepository', nested: [] }), { text: '不是 git 仓库' });
  assert.deepEqual(gitHeader({ state: 'failed', detail: 'index corrupt' }), { text: 'Git 读取失败：index corrupt' });
  assert.deepEqual(gitHeader(undefined), { text: '正在读取 Git 状态…' });
});

test('file letters come from the main repository while conflicts and nested repositories use distinct marks', () => {
  const status = ready();
  status.entries = [
    { path: 'modified', status: 'modified' },
    { path: 'added', status: 'added' },
    { path: 'new', status: 'untracked' },
    { path: 'gone', status: 'deleted' },
    { path: 'renamed', status: 'renamed' },
    { path: 'copy', status: 'copied' },
    { path: 'conflict', status: 'conflict' },
    { path: 'vendor/hidden', status: 'modified' },
  ];
  status.nested = ['vendor'];
  assert.deepEqual(
    ['modified', 'added', 'new', 'gone', 'renamed', 'copy', 'conflict', 'vendor', 'vendor/hidden', 'clean'].map(
      (path) => gitMark(status, path),
    ),
    ['M', 'A', 'U', 'D', 'R', 'C', 'X', '嵌套仓库', '', ''],
  );
  assert.equal(gitMark({ state: 'notRepository', nested: ['vendor'] }, 'vendor'), '嵌套仓库');
  assert.equal(gitMark({ state: 'notRepository', nested: [] }, 'new'), '');
  assert.equal(gitMark({ state: 'failed', detail: 'bad index' }, 'modified'), '');
  assert.equal(gitMark(undefined, 'modified'), '');
});

test('a failed refresh replaces a successful branch and file status with its reason', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  let answer: GitTreeStatus = ready();
  answer.entries = [{ path: 'a', status: 'modified' }];
  const tree = follow(
    async () => answer,
    (next) => {
      state = next;
    },
  );
  let done = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(done);
  assert.equal(gitMark(state.status, 'a'), 'M');
  answer = { state: 'failed', detail: 'invalid index signature' };
  done = tree.refresh();
  t.mock.timers.tick(1000);
  await completed(done);
  assert.deepEqual(gitHeader(state.status), { text: 'Git 读取失败：invalid index signature' });
  assert.equal(gitMark(state.status, 'a'), '');
  assert.ok(state.status, 'a completed read has a result');
});

test('file, metadata and manual refresh bursts coalesce and events from another Workspace do not read', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let reads = 0;
  const tree = follow(
    async () => {
      reads += 1;
      return ready();
    },
    () => {},
  );
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(first);
  const burst = [
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/a'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/.git/index'] }),
    tree.refresh(),
  ];
  t.mock.timers.tick(1000);
  await completed(Promise.all(burst).then(() => {}));
  assert.equal(reads, 2, 'one initial read and one refreshed result for the burst');
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.equal(reads, 2, 'a settled read stays idle until another trigger');
  await completed(tree.fileEvent({ kind: 'resync', workspaceId: 'w2', cause: { kind: 'started' } }));
  assert.equal(reads, 2);
});

test('late reads cannot overwrite a new Workspace or a newer refresh', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const old = Promise.withResolvers<GitTreeStatus>();
  const tree = follow(
    async (id) => (id === 'w1' ? old.promise : { state: 'notRepository', nested: [] }),
    (next) => {
      state = next;
    },
  );
  const previous = tree.attach('w1');
  t.mock.timers.tick(1000);
  const current = tree.attach('w2');
  t.mock.timers.tick(1000);
  await completed(current);
  old.resolve(ready());
  await completed(previous);
  assert.equal(state.workspaceId, 'w2');
  assert.equal(gitHeader(state.status).text, '不是 git 仓库', 'an old branch must not be shown in the new Workspace');
  await completed(tree.attach(undefined));
  assert.deepEqual(state, { workspaceId: undefined });
});

test('deleted tracked files remain visible without offering file actions on a missing path', () => {
  const status = ready();
  status.entries = [{ path: 'gone.txt', status: 'deleted' }];
  const rows = gitRows(treeRows({ workspaceId: 'w1', listings: {}, expanded: [''], busy: [], working: false }), status);
  assert.equal(rows.length, 1);
  assert.equal(rows[0]?.kind, 'note');
  assert.equal(rows[0]?.text, 'gone.txt（已删除）');
  assert.equal(rows[0]?.git, 'D');
  assert.equal(rows[0]?.depth, 0, 'a root-relative deletion is not indented under an unrelated directory');
  assert.equal(rows[0]?.selected, false, 'a missing file is not a selected action target');
  assert.equal(rows[0]?.busy, false, 'a deletion does not claim an Agent is currently writing');
  assert.equal(gitRows([], { state: 'failed', detail: 'bad index' }).length, 0);
  assert.deepEqual(gitRows([], undefined), [], 'loading does not show stale deletion rows');
  const listed = treeRows({
    workspaceId: 'w1',
    expanded: [''],
    busy: [],
    working: false,
    listings: {
      '': {
        kind: 'listed',
        total: 2,
        unnamed: 0,
        entries: [
          { path: 'live', name: 'live', kind: 'file', ignored: false, object: 'live-id' },
          { path: 'gone.txt', name: 'gone.txt', kind: 'file', ignored: false, object: 'recreated-id' },
        ],
      },
    },
  });
  status.entries.push({ path: 'live', status: 'modified' });
  assert.deepEqual(
    gitRows(listed, status).map((row) => [row.text, row.git]),
    [
      ['live', 'M'],
      ['gone.txt', 'D'],
    ],
  );
  assert.ok(gitRows(listed, { state: 'failed', detail: 'bad index' }).every((row) => row.git === ''));
});

test('a rejected host read becomes a visible failure and finishes refreshing', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const tree = follow(
    async () => {
      throw new Error('host unavailable');
    },
    (next) => {
      state = next;
    },
  );
  const done = tree.attach('w1');
  t.mock.timers.tick(1000);
  await Promise.resolve();
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(gitHeader(state.status).text, 'Git 读取失败：Error: host unavailable');
  await completed(done);
  assert.ok(state.status, 'a completed read has a result');
});

test('returning to the window rereads the status, so an identity set in ~/.gitconfig reaches the CommitBox', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const missing = '缺少提交者身份（user.name）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置';
  let reason: string | null = missing;
  let reads = 0;
  let state: GitTreeView = {};
  const tree = follow(
    async () => {
      reads += 1;
      const status = ready();
      status.repository.commitUnavailable = reason;
      return status;
    },
    (next) => {
      state = next;
    },
  );
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(first);
  assert.equal(state.status?.state === 'ready' && state.status.repository.commitUnavailable, missing);

  const events = new EventTarget();
  const stop = followWindowFocus(events, tree.reread);
  reason = null;
  events.dispatchEvent(new Event('focus'));
  assert.equal(
    state.status?.state === 'ready' && state.status.repository.commitUnavailable,
    missing,
    'the panel keeps the current status while focus rereads it',
  );
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.equal(reads, 2, 'focus rereads the status');
  assert.equal(
    state.status?.state === 'ready' && state.status.repository.commitUnavailable,
    null,
    'the identity reason follows the reread status',
  );

  stop();
  events.dispatchEvent(new Event('focus'));
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.equal(reads, 2, 'a stopped follower no longer rereads');
});

test('a failed focus reread shows the failure, not the previous status', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let fail = false;
  let state: GitTreeView = {};
  const tree = follow(
    async () => {
      if (fail) throw new Error('index unreadable');
      return ready();
    },
    (next) => {
      state = next;
    },
  );
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(first);
  fail = true;
  const reread = tree.reread();
  t.mock.timers.tick(1000);
  await completed(reread);
  assert.equal(gitHeader(state.status).text, 'Git 读取失败：Error: index unreadable');
});

function follow(read: (id: string) => Promise<GitTreeStatus>, render: (state: GitTreeView) => void) {
  return followGitTree(read, render, async () => {});
}

test('opening the repository root uses the current Workspace and shows a refusal', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const opened: string[] = [];
  const tree = followGitTree(
    async () => ready(),
    (next) => {
      state = next;
    },
    async (id) => {
      opened.push(id);
      throw new Error('Workspace changed');
    },
  );
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(first);
  await completed(tree.openRoot());
  assert.deepEqual(opened, ['w1']);
  assert.equal(state.notice, '无法打开仓库根：Error: Workspace changed');
  assert.equal(gitHeader(state.status).text, 'main · 仓库根在上级：/repo');
});

test('refreshing during a pending read discards the superseded result and detaching cancels queued work', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const delayed = Promise.withResolvers<GitTreeStatus>();
  let reads = 0;
  const tree = follow(
    async () => (++reads === 1 ? delayed.promise : { state: 'failed', detail: 'new state' }),
    (next) => {
      state = next;
    },
  );
  const old = tree.attach('w1');
  t.mock.timers.tick(1000);
  const newer = tree.refresh();
  t.mock.timers.tick(1000);
  delayed.resolve(ready());
  await completed(old);
  assert.equal(state.status, undefined, 'an invalidated read stays hidden while its refresh is queued');
  t.mock.timers.tick(1000);
  await completed(newer);
  assert.equal(gitHeader(state.status).text, 'Git 读取失败：new state');
  const pending = tree.refresh();
  await completed(tree.attach(undefined));
  await completed(pending);
  await completed(tree.refresh());
  await completed(tree.openRoot());
  t.mock.timers.tick(1000);
  assert.equal(reads, 2);
  assert.deepEqual(state, { workspaceId: undefined });
});

test('detaching keeps the view empty when an in-flight read arrives late', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const pending = Promise.withResolvers<GitTreeStatus>();
  const tree = follow(
    async () => pending.promise,
    (next) => {
      state = next;
    },
  );
  const old = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(tree.attach(undefined));
  pending.resolve(ready());
  await completed(old);
  assert.deepEqual(state, { workspaceId: undefined });
});

test('a late root-opening refusal does not appear on another Workspace', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const pending = Promise.withResolvers<void>();
  const opened: string[] = [];
  const tree = followGitTree(
    async () => ready(),
    (next) => {
      state = next;
    },
    async (id) => {
      opened.push(id);
      return pending.promise;
    },
  );
  await completed(tree.openRoot());
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(first);
  const action = tree.openRoot();
  const second = tree.attach('w2');
  t.mock.timers.tick(1000);
  await completed(second);
  pending.reject(new Error('late refusal'));
  await completed(action);
  assert.deepEqual(opened, ['w1']);
  assert.equal(state.notice, undefined);
  assert.equal(state.workspaceId, 'w2');
});

test('refreshes during a slow read wait for one coalesced follow-up instead of starting parallel reads', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const slow = Promise.withResolvers<GitTreeStatus>();
  let reads = 0;
  const tree = follow(
    async () => (++reads === 1 ? slow.promise : ready()),
    () => {},
  );
  const first = tree.attach('w1');
  t.mock.timers.tick(1000);
  const requests = [tree.refresh(), tree.refresh()];
  t.mock.timers.tick(1000);
  assert.equal(reads, 1, 'a slow read must not spawn overlapping status scans');
  slow.resolve(ready());
  await completed(first);
  t.mock.timers.tick(1000);
  await completed(Promise.all(requests).then(() => {}));
  assert.equal(reads, 2, 'the accumulated refreshes need only one follow-up');
});

// 票 108：文件事件（含仓库内 .git/config）与 Run 变化触发的重读，在读取期间保留已显示的状态（沿用票 105 的 keep）。
type Retrigger = (tree: ReturnType<typeof follow>) => Promise<unknown>;
const fileEvent: Retrigger = (tree) =>
  tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/.git/config'] });
const runChanged: Retrigger = (tree) => tree.runChanged();

const staged = (branch = 'main') => {
  const status = ready();
  status.repository.rootAboveWorkspace = false;
  status.repository.writesUnavailable = null;
  status.repository.commitUnavailable = null;
  status.repository.head = { kind: 'branch', name: branch };
  status.changes.staged = [{ path: 'f2.txt', status: 'modified', partiallyStaged: false }];
  return status;
};

// ReviewPanel 由同一份 git 状态派生这几个分区（ReviewPanel.tsx 的 changesPresentation、GitCommitBox、historyWorkspaces）。
function panel(state: GitTreeView) {
  const view = changesPresentation(state, 'w1', [], '仓库未提交改动');
  const commit = gitCommitView({
    git: state,
    workspaceId: 'w1',
    workspace: { workspace: { rootPath: '/repo' } },
    message: undefined,
    working: false,
    batches: [],
    tabs: [],
  });
  return {
    header: view.header,
    groups: view.groups.length,
    commitHidden: commit.hidden,
    branchesAndRecords: historyWorkspaces('w1', view.gitReady).length,
  };
}

async function keepsSectionsWhileRereading(t: TestContext, retrigger: Retrigger) {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  let reads = 0;
  const slow = Promise.withResolvers<GitTreeStatus>();
  const tree = follow(
    async () => (++reads === 1 ? staged() : slow.promise),
    (next) => {
      state = next;
    },
  );
  const shown = { header: 'main', groups: 3, commitHidden: false, branchesAndRecords: 1 };

  const first = tree.attach('w1');
  assert.equal(panel(state).header, '正在读取 Git 状态…', 'the first read of a Workspace still shows it is reading');
  t.mock.timers.tick(1000);
  await completed(first);
  assert.deepEqual(panel(state), shown);

  const reread = retrigger(tree);
  assert.deepEqual(panel(state), shown, 'the panel keeps the shown status while it rereads');
  t.mock.timers.tick(74);
  assert.equal(reads, 1, 'the coalescing window has not elapsed');
  t.mock.timers.tick(1);
  assert.equal(reads, 2, 'the reread starts after the 75 ms window');
  await setImmediate();
  assert.deepEqual(panel(state), shown, 'the sections stay for as long as the host read takes');

  slow.resolve(staged('topic'));
  await completed(reread);
  assert.deepEqual(panel(state), { ...shown, header: 'topic' }, 'the new status replaces the shown one');
}

test('a .git/config file event keeps the CommitBox, branches, history and operation log while the reread is in flight (ticket 108)', (t) =>
  keepsSectionsWhileRereading(t, fileEvent));

test('a Run change keeps the CommitBox, branches, history and operation log while the reread is in flight (ticket 108)', (t) =>
  keepsSectionsWhileRereading(t, runChanged));

test('a failed reread after a file event or a Run change shows the failure, not the previous status (ticket 108)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let fail = false;
  let state: GitTreeView = {};
  const tree = follow(
    async () => {
      if (fail) throw new Error('index unreadable');
      return staged();
    },
    (next) => {
      state = next;
    },
  );
  for (const retrigger of [fileEvent, runChanged]) {
    fail = false;
    const shown = tree.attach('w1');
    t.mock.timers.tick(1000);
    await completed(shown);
    assert.equal(gitHeader(state.status).text, 'main');
    fail = true;
    const reread = retrigger(tree);
    t.mock.timers.tick(1000);
    await completed(reread);
    assert.deepEqual(
      panel(state),
      { header: 'Git 读取失败：Error: index unreadable', groups: 0, commitHidden: true, branchesAndRecords: 0 },
      'a failed read replaces the shown status',
    );
  }
});

// 票 112：面板 Git 操作之后的重读同样保留已显示的状态；手动刷新与切换 Workspace 仍先清空。
const panelChanged: Retrigger = (tree) => tree.panelChanged();

test('a reread after a panel Git operation keeps the CommitBox, branches, history and operation log while it is in flight (ticket 112)', (t) =>
  keepsSectionsWhileRereading(t, panelChanged));

test('a failed reread after a panel Git operation shows the failure, not the previous status (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let fail = false;
  let state: GitTreeView = {};
  const tree = follow(
    async () => {
      if (fail) throw new Error('index unreadable');
      return staged();
    },
    (next) => {
      state = next;
    },
  );
  const shown = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(shown);
  fail = true;
  const reread = panelChanged(tree);
  t.mock.timers.tick(1000);
  await completed(reread);
  assert.deepEqual(
    panel(state),
    { header: 'Git 读取失败：Error: index unreadable', groups: 0, commitHidden: true, branchesAndRecords: 0 },
    'a failed read replaces the shown status',
  );
});

test('the manual refresh button and switching Workspace still clear the shown status first (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const tree = follow(
    async () => staged(),
    (next) => {
      state = next;
    },
  );
  const reading = { header: '正在读取 Git 状态…', groups: 0, commitHidden: true, branchesAndRecords: 0 };
  for (const clear of [() => tree.refresh(), () => tree.attach('w1')]) {
    const shown = tree.attach('w1');
    t.mock.timers.tick(1000);
    await completed(shown);
    assert.equal(panel(state).header, 'main');
    const cleared = clear();
    assert.deepEqual(panel(state), reading, 'the status is cleared until the new read arrives');
    t.mock.timers.tick(1000);
    await completed(cleared);
    assert.equal(panel(state).header, 'main');
  }
});

test('a same-workspace trailing fileEvent or reread does not discard an in-flight read and still runs one coalesced follow-up (ticket 140)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const firstRead = Promise.withResolvers<GitTreeStatus>();
  const secondRead = Promise.withResolvers<GitTreeStatus>();
  let reads = 0;
  const tree = follow(
    async () => {
      reads += 1;
      if (reads === 1) return staged('initial');
      if (reads === 2) return firstRead.promise;
      return secondRead.promise;
    },
    (next) => {
      state = next;
    },
  );

  const attached = tree.attach('w1');
  t.mock.timers.tick(1000);
  await completed(attached);
  assert.equal(panel(state).header, 'initial');

  // Event #1 starts read #2 (in-flight).
  const firstTrigger = tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/a.txt'] });
  t.mock.timers.tick(75);
  assert.equal(reads, 2);

  // Trailing FSEvents and a reread arrive while read #2 is still in flight.
  const trailing = [
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/.git/index'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/repo/b.txt'] }),
    tree.reread(),
  ];
  t.mock.timers.tick(1000);
  assert.equal(reads, 2, 'trailing events must wait while read #2 is still in flight');

  // When read #2 finishes, its result MUST render immediately instead of being silently discarded.
  firstRead.resolve(staged('after-restore'));
  await completed(firstTrigger);
  assert.equal(
    panel(state).header,
    'after-restore',
    'a completed same-workspace read must render even when trailing events queued a follow-up',
  );

  // The queued follow-up read still runs after the debounce window and updates the view again.
  t.mock.timers.tick(74);
  assert.equal(reads, 2);
  t.mock.timers.tick(1);
  assert.equal(reads, 3, 'one coalesced follow-up read runs for the trailing events');

  secondRead.resolve(staged('after-followup'));
  await completed(Promise.all(trailing).then(() => {}));
  assert.equal(panel(state).header, 'after-followup');
  assert.equal(reads, 3);
});

test('switching Workspace while a read is in flight discards the stale read and preserves the new Workspace timer (ticket 140)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let state: GitTreeView = {};
  const stale = Promise.withResolvers<GitTreeStatus>();
  const fresh = Promise.withResolvers<GitTreeStatus>();
  const reads: string[] = [];
  const tree = follow(
    async (id) => {
      reads.push(id);
      return id === 'w1' ? stale.promise : fresh.promise;
    },
    (next) => {
      state = next;
    },
  );

  const oldRead = tree.attach('w1');
  t.mock.timers.tick(75);
  assert.deepEqual(reads, ['w1']);

  const newRead = tree.attach('w2');
  // Resolve the old workspace read before w2's 75ms debounce expires.
  t.mock.timers.tick(40);
  stale.resolve(staged('stale-w1'));
  await completed(oldRead);
  assert.equal(state.workspaceId, 'w2');
  assert.equal(state.status, undefined, 'a late read from w1 must never render in w2');

  // Completing w1 must not reset w2's remaining 35ms timer.
  t.mock.timers.tick(35);
  assert.deepEqual(reads, ['w1', 'w2'], 'w2 read starts on its original 75ms schedule');

  fresh.resolve(staged('fresh-w2'));
  await completed(newRead);
  assert.equal(state.workspaceId, 'w2');
  assert.equal(gitHeader(state.status).text, 'fresh-w2');
});

/** 让已排出的微任务完成，再断言请求确已收束；变异不能靠挂起 Promise 伪装成测试杀死。 */
async function completed(promise: Promise<unknown>) {
  let settled = false;
  void promise.then(
    () => {
      settled = true;
    },
    () => {
      settled = true;
    },
  );
  await setImmediate();
  assert.ok(settled, 'the Git view request must settle after its read or cancellation');
  await promise;
}
