import assert from 'node:assert/strict';
import test from 'node:test';
import {
  historyEmpty,
  historyRows,
  historyFlow,
  commitComparison,
  commitDiffPane,
  historyPresentation,
  historyWorkspaces,
  emptyHistory,
  type HistoryView,
} from './gitHistoryView.ts';
import type { GitHistoryCursor, GitHistoryRead, GitHistoryRequest } from '@durio/protocol';

const commit = {
  sha: '1234567890abcdef1234567890abcdef12345678',
  title: 'Ship history',
  author: 'Alice',
  time: 1704067200,
  merge: false,
};

test('history is available only for the currently readable Git Workspace', () => {
  assert.deepEqual(historyWorkspaces('current', true), ['current']);
  assert.deepEqual(historyWorkspaces(undefined, true), []);
  assert.deepEqual(historyWorkspaces('current', false), []);
  assert.deepEqual(historyWorkspaces(undefined, false), []);
});

test('history lists short SHA, title, author, time and merge badge; an empty repository says no commits', () => {
  const rows = historyRows({
    commits: [commit, { ...commit, sha: 'abcdef0123456789abcdef0123456789abcdef01', merge: true }],
    next: null,
  });
  assert.equal(rows.length, 2, 'each returned commit must be visible');
  assert.deepEqual(rows[0], {
    sha: commit.sha,
    shortSha: '12345678',
    title: 'Ship history',
    author: 'Alice',
    time: '2024-01-01 00:00:00 UTC',
    badge: '',
  });
  assert.equal(rows[1]?.badge, '合并提交');
  assert.equal(historyEmpty({ commits: [], next: null }), '还没有提交');
  assert.equal(historyEmpty({ commits: [commit], next: null }), '');
});

test('selecting a commit shows its files then a read-only first-parent diff; root commits name an empty baseline', async () => {
  const views: HistoryView[] = [];
  const requests: GitHistoryRequest[] = [];
  const parent = 'aaaaaaaabbbbbbbbccccccccddddddddeeeeeeee';
  const details = {
    commit: { ...commit, merge: true },
    firstParent: parent,
    files: [{ path: 'changed.txt', status: 'modified' as const }],
  };
  const file = {
    sha: commit.sha,
    firstParent: parent,
    path: 'changed.txt',
    baseline: { kind: 'text' as const, text: 'before\n', version: { kind: 'file' as const, sha256: 'old', size: 7 } },
    current: { kind: 'text' as const, text: 'after\n', version: { kind: 'file' as const, sha256: 'new', size: 6 } },
  };
  const flow = historyFlow(
    async (request) => {
      requests.push(request);
      return request.kind === 'commit' ? { kind: 'commit', details } : { kind: 'diff', diff: file };
    },
    (view) => views.push(view),
  );
  await flow.select(commit.sha);
  assert.equal(views.at(-1)?.busy, false, 'file selection is available after the commit is read');
  assert.deepEqual(views.at(-1)?.details, details, 'the clicked commit exposes its changed files');
  await flow.diff(commit.sha, 'changed.txt');
  assert.equal(views.at(-1)?.busy, false, 'other files can be selected after reading the diff');
  assert.deepEqual(requests, [
    { kind: 'commit', sha: commit.sha },
    { kind: 'diff', sha: commit.sha, path: 'changed.txt' },
  ]);
  const pane = views.at(-1)?.pane;
  assert.equal(pane?.title, 'changed.txt');
  assert.equal(pane?.compared, '提交 12345678 对第一父提交 aaaaaaaa');
  assert.equal(pane?.accept, undefined, 'history does not accept a Change Batch');
  assert.deepEqual(pane?.text, { original: 'before\n', modified: 'after\n' });
  assert.equal(commitComparison(commit.sha, null), '根提交 12345678（全新增，对空树）');
  assert.equal(commitDiffPane({ ...file, firstParent: null }).compared, '根提交 12345678（全新增，对空树）');
});

test('history loads successive pages once and clears stale content when a read fails', async () => {
  const requests: GitHistoryRequest[] = [];
  const views: HistoryView[] = [];
  const next = { head: commit.sha, offset: 50 };
  let fail = false;
  const flow = historyFlow(
    async (request) => {
      requests.push(request);
      if (fail) throw new Error('HEAD 已改变，请刷新提交历史');
      assert.equal(request.kind, 'page');
      return {
        kind: 'page',
        page: {
          commits: [{ ...commit, title: requests.length === 1 ? 'new' : 'old' }],
          next: requests.length === 1 ? next : null,
        },
      };
    },
    (view) => views.push(view),
  );
  await flow.refresh();
  assert.equal(views.at(-1)?.page.commits[0]?.title, 'new', 'the first page must appear');
  await Promise.all([flow.more(), flow.more()]);
  assert.deepEqual(requests, [
    { kind: 'page', cursor: null },
    { kind: 'page', cursor: next },
  ]);
  assert.deepEqual(
    views.at(-1)?.page.commits.map((row) => row.title),
    ['new', 'old'],
  );
  await flow.more();
  assert.equal(requests.length, 2, 'there is no read past the last page');
  fail = true;
  await flow.refresh();
  assert.deepEqual(views.at(-1)?.page.commits, []);
  assert.match(views.at(-1)?.error ?? '', /HEAD 已改变/);
});

test('refresh and disposal prevent late history from a previous Workspace from reappearing', async () => {
  const pending: Array<(value: GitHistoryRead) => void> = [];
  const views: HistoryView[] = [];
  const flow = historyFlow(
    () => new Promise((resolve) => pending.push(resolve)),
    (view) => views.push(view),
  );
  const old = flow.refresh();
  const fresh = flow.refresh();
  assert.equal(pending.length, 2, 'refresh starts a new read');
  pendingAt(pending, 1)({ kind: 'page', page: { commits: [commit], next: null } });
  await fresh;
  pendingAt(pending, 0)({ kind: 'page', page: { commits: [{ ...commit, title: 'stale' }], next: null } });
  await old;
  assert.equal(views.at(-1)?.page.commits[0]?.title, 'Ship history');
  const last = flow.refresh();
  flow.dispose();
  const count = views.length;
  pendingAt(pending, 2)({ kind: 'page', page: { commits: [commit], next: null } });
  await last;
  assert.equal(views.length, count, 'unmounted Workspace receives no late render');
});

test('a late commit or diff and a rejected result cannot replace the newer selection', async () => {
  const pending: Array<{ resolve: (value: GitHistoryRead) => void; reject: (error: Error) => void }> = [];
  const views: HistoryView[] = [];
  const flow = historyFlow(
    () => new Promise((resolve, reject) => pending.push({ resolve, reject })),
    (view) => views.push(view),
  );
  const old = flow.select('old');
  const current = flow.select(commit.sha);
  const details = { commit, firstParent: null, files: [] };
  pendingAt(pending, 1).resolve({ kind: 'commit', details });
  await current;
  pendingAt(pending, 0).reject(new Error('old failure'));
  await old;
  assert.deepEqual(views.at(-1)?.details, details);
  assert.equal(views.at(-1)?.error, undefined);
  const wrong = flow.select('wrong');
  assert.equal(views.at(-1)?.details, undefined, 'selection clears the previous details while loading');
  pendingAt(pending, 2).resolve({ kind: 'page', page: { commits: [], next: null } });
  await wrong;
  assert.match(views.at(-1)?.error ?? '', /错误的结果类型/);
});

test('out-of-range Git timestamps remain visible without crashing the history list', () => {
  assert.equal(
    historyRows({ commits: [{ ...commit, time: 9007199254740991 }], next: null })[0]?.time,
    '9007199254740991（Unix 秒，超出日期显示范围）',
  );
});

test('history presentation exposes loading, pagination, empty files and merge labels without stale empty messages', () => {
  const empty = { page: { commits: [], next: null }, busy: false };
  assert.equal(historyPresentation(emptyHistory()).loading, '', 'the initial view does not claim an in-flight request');
  assert.equal(historyPresentation(empty).empty, '还没有提交');
  assert.equal(historyPresentation({ ...empty, busy: true }).empty, '');
  assert.equal(historyPresentation({ ...empty, busy: true }).loading, '正在读取提交历史…');
  assert.equal(historyPresentation({ ...empty, error: 'unreadable' }).empty, '');
  assert.equal(historyPresentation(empty).more, false);
  assert.equal(
    historyPresentation({ ...empty, page: { commits: [commit], next: { head: commit.sha, offset: 50 } } }).more,
    true,
  );
  assert.deepEqual(historyPresentation(empty).cards, []);
  const details = { commit: { ...commit, merge: true }, firstParent: 'aaaaaaaa', files: [] };
  const card = historyPresentation({ ...empty, details }).cards[0];
  assert.ok(card, 'a selected commit has a details card');
  assert.equal(card.badge, '合并提交');
  assert.equal(card.compared, '提交 12345678 对第一父提交 aaaaaaaa');
  assert.equal(card.empty, '此提交没有当前 Workspace 内的文件改动');
  const populated = historyPresentation({
    ...empty,
    details: { ...details, commit, files: [{ path: 'file', status: 'added' }] },
  }).cards[0];
  assert.ok(populated, 'a commit with files has a details card');
  assert.equal(populated.badge, '');
  assert.equal(populated.empty, '');
});

function pendingAt<T>(pending: T[], index: number): T {
  const value = pending[index];
  assert.ok(value, `request ${index} must be in flight`);
  return value;
}

const A = { ...commit, sha: 'aaaaaaaa11111111111111111111111111111111', title: 'A' };
const B = { ...commit, sha: 'bbbbbbbb22222222222222222222222222222222', title: 'B' };
const C = { ...commit, sha: 'cccccccc33333333333333333333333333333333', title: 'C' };

function historyHarness() {
  const pending: Array<{ resolve: (value: GitHistoryRead) => void; reject: (error: Error) => void }> = [];
  const views: HistoryView[] = [];
  const flow = historyFlow(
    () => new Promise((resolve, reject) => pending.push({ resolve, reject })),
    (view) => views.push(view),
  );
  const last = () => pendingAt(pending, pending.length - 1);
  const page = (commits: (typeof commit)[], next: GitHistoryCursor | null): GitHistoryRead => ({
    kind: 'page',
    page: { commits: commits.map((row) => ({ ...row })), next: next && { ...next } },
  });
  /** 第一页 A、C（还有下一页）→ 加载更多 B → 点开 A → 看它的 diff。 */
  async function opened() {
    await answered(flow.reread(), page([A, C], { head: A.sha, offset: 2 }));
    await answered(flow.more(), page([B], null));
    await answered(flow.select(A.sha), { kind: 'commit', details: { commit: A, firstParent: null, files: [] } });
    await answered(flow.diff(A.sha, 'f'), { kind: 'diff', diff: diffOf(A.sha) });
    return views.at(-1);
  }
  async function answered(read: Promise<void>, value: GitHistoryRead) {
    last().resolve(value);
    await read;
  }
  return { flow, views, pending, last, page, opened, answered };
}

function diffOf(sha: string) {
  const text = { kind: 'text' as const, text: 'x\n', version: { kind: 'file' as const, sha256: 'x', size: 2 } };
  return { sha, firstParent: null, path: 'f', baseline: text, current: text };
}

test('a status reread keeps the shown history while it reads and keeps later pages and the opened commit when the first page is unchanged (ticket 108)', async () => {
  const h = historyHarness();
  const first = h.flow.reread();
  assert.equal(
    historyPresentation(h.views.at(-1)!).loading,
    '正在读取提交历史…',
    'nothing shown yet still says loading',
  );
  await h.answered(first, h.page([A], { head: A.sha, offset: 1 }));
  await h.answered(h.flow.more(), h.page([B], null));
  await h.answered(h.flow.select(A.sha), { kind: 'commit', details: { commit: A, firstParent: null, files: [] } });
  await h.answered(h.flow.diff(A.sha, 'f'), { kind: 'diff', diff: diffOf(A.sha) });
  const shown = h.views.at(-1);
  assert.deepEqual(
    shown?.page.commits.map((row) => row.title),
    ['A', 'B'],
  );
  assert.ok(shown?.details && shown.pane, 'the opened commit and its diff are shown');
  const again = h.flow.reread();
  assert.deepEqual(h.views.at(-1), shown, 'the panel keeps the shown history while it rereads');
  assert.equal(historyPresentation(h.views.at(-1)!).loading, '');
  await h.answered(again, h.page([A], { head: A.sha, offset: 1 }));
  assert.deepEqual(h.views.at(-1), shown, 'an unchanged first page keeps later pages, the opened commit and its diff');

  const loading = historyHarness();
  await loading.answered(loading.flow.reread(), loading.page([A], { head: A.sha, offset: 1 }));
  const more = loading.flow.more();
  const moreRead = loading.last();
  const reread = loading.flow.reread();
  await loading.answered(reread, loading.page([A], { head: A.sha, offset: 1 }));
  moreRead.resolve(loading.page([B], null));
  await more;
  assert.deepEqual(
    loading.views.at(-1)?.page.commits.map((row) => row.title),
    ['A', 'B'],
    'an unchanged reread does not drop a later page that is still loading',
  );
  assert.equal(loading.views.at(-1)?.busy, false);
});

test('a status reread that finds a different first page replaces the history and drops later pages and the opened commit (ticket 108)', async () => {
  const cases: Array<[string, GitHistoryRead]> = [];
  const probe = historyHarness();
  cases.push(['another commit, same next page', probe.page([A, B], { head: A.sha, offset: 2 })]);
  cases.push(['same commits, another next page', probe.page([A, C], { head: C.sha, offset: 2 })]);
  cases.push(['same commits, a later next offset', probe.page([A, C], { head: A.sha, offset: 3 })]);
  cases.push(['one more commit on the first page', probe.page([A, C, B], { head: A.sha, offset: 2 })]);
  cases.push(['one commit fewer on the first page', probe.page([A], { head: A.sha, offset: 2 })]);
  for (const [name, changed] of cases) {
    const h = historyHarness();
    const shown = await h.opened();
    const again = h.flow.reread();
    assert.deepEqual(h.views.at(-1), shown, `${name}: the panel keeps the shown history while it rereads`);
    await h.answered(again, changed);
    assert.ok(changed.kind === 'page');
    assert.deepEqual(
      h.views.at(-1),
      { page: changed.page, busy: false },
      `${name}: changed history replaces the first page and drops later pages and the opened commit`,
    );
  }
});

test('a failed status reread clears the history and shows the reason (ticket 108)', async () => {
  const h = historyHarness();
  await h.opened();
  const failed = h.flow.reread();
  h.last().reject(new Error('HEAD 不可读'));
  await failed;
  assert.deepEqual(h.views.at(-1), { ...emptyHistory(), error: 'Error: HEAD 不可读' });
  const next = h.flow.reread();
  assert.equal(
    historyPresentation(h.views.at(-1)!).loading,
    '正在读取提交历史…',
    'with nothing shown the next reread says loading',
  );
  await h.answered(next, h.page([A], null));
  assert.deepEqual(h.views.at(-1), { page: { commits: [A], next: null }, busy: false });

  const cleared = historyHarness();
  await cleared.opened();
  const reread = cleared.flow.reread();
  const rereadRead = cleared.last();
  const select = cleared.flow.select(C.sha);
  cleared.last().reject(new Error('提交不可读'));
  await select;
  rereadRead.resolve(cleared.page([A, C], { head: A.sha, offset: 2 }));
  await reread;
  assert.deepEqual(
    cleared.views.at(-1),
    { page: { commits: [A, C], next: { head: A.sha, offset: 2 } }, busy: false },
    'a reread that returns after a failed read cleared the list shows the first page again',
  );
});

test('the refresh button still clears the history and says loading while it reads (ticket 108)', async () => {
  const h = historyHarness();
  await h.opened();
  const refreshed = h.flow.refresh();
  assert.deepEqual(h.views.at(-1), { ...emptyHistory(), busy: true }, 'an explicit refresh starts from an empty list');
  assert.equal(historyPresentation(h.views.at(-1)!).loading, '正在读取提交历史…');
  await h.answered(refreshed, h.page([A], { head: A.sha, offset: 1 }));
  assert.deepEqual(h.views.at(-1), { page: { commits: [A], next: { head: A.sha, offset: 1 } }, busy: false });
});

test('an older status reread cannot overwrite a newer history read, and disposal drops it (ticket 108)', async () => {
  const h = historyHarness();
  await h.answered(h.flow.reread(), h.page([A], { head: A.sha, offset: 1 }));
  const stale = h.flow.reread();
  const staleRead = h.last();
  await h.answered(h.flow.refresh(), h.page([B], null));
  staleRead.resolve(h.page([C], null));
  await stale;
  assert.deepEqual(h.views.at(-1)?.page.commits, [B], 'a reread older than a refresh does not win');
  const older = h.flow.reread();
  const olderRead = h.last();
  await h.answered(h.flow.reread(), h.page([A], null));
  olderRead.resolve(h.page([C], null));
  await older;
  assert.deepEqual(h.views.at(-1)?.page.commits, [A], 'an older reread does not overwrite a newer one');
  const late = h.flow.reread();
  h.flow.dispose();
  const count = h.views.length;
  await h.answered(late, h.page([C], null));
  assert.equal(h.views.length, count, 'an unmounted Workspace receives no late reread');
});
