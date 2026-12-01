// 票 52：快速打开的文件名模糊匹配与清单说明、全局搜索的请求、结果分组与说明，以及磁盘事件后的过期标注。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  DirectoryState,
  ListFiles,
  ListedFile,
  Project,
  ProjectView,
  SearchOutcome,
  SearchQuery,
  SearchScope,
  SearchStats,
  WorkspaceView,
} from '@durio/protocol';
import {
  buildSearchScope,
  dispatchQuickOpenShortcut,
  followQuickOpen,
  followSearch,
  fuzzyScore,
  hasBlockingModalDialog,
  isCommandPaletteKey,
  isQuickOpenKey,
  projectSearchContext,
  quickOpenCommandFilter,
  quickOpenFileMatches,
  quickOpenMatches,
  quickOpenMode,
  quickOpenShortcut,
  quickOpenView,
  searchView,
  toQuery,
  type QuickOpenState,
  type SearchForm,
  type SearchState,
} from './searchView.ts';

const listedFile = (path: string, workspaceId = 'w1', workspaceLabel = 'ws'): ListedFile => ({
  workspaceId,
  workspaceLabel,
  path,
});

// —— 快速打开 ——

test('quick open matches characters in order and prefers file names, runs and word starts', () => {
  const files = ['test/m_a_i_n.ts', 'docs/maintenance.md', 'src/app/main.ts', 'src/main.ts', 'README.md'];

  assert.deepEqual(
    quickOpenMatches(files, 'main').map((m) => m.path),
    ['src/main.ts', 'src/app/main.ts', 'docs/maintenance.md', 'test/m_a_i_n.ts'],
  );
  assert.deepEqual(quickOpenMatches(files, 'MAIN.TS')[0]?.path, 'src/main.ts', 'case does not matter');
  assert.deepEqual(
    quickOpenMatches(files, 'app/ma').map((m) => m.path),
    ['src/app/main.ts'],
  );
  assert.deepEqual(quickOpenMatches(files, 'xyz'), []);
  assert.deepEqual(fuzzyScore('mn', 'src/main.ts')?.indices, [4, 7]);
  assert.equal(fuzzyScore('nm', 'src/main.ts'), undefined, 'order matters');
});

test('an empty query lists the files in walk order, up to the limit', () => {
  const files = Array.from({ length: 60 }, (_, i) => `f${i}.ts`);
  const all = quickOpenMatches(files, '');
  assert.equal(all.length, 50);
  assert.deepEqual(all[0], { path: 'f0.ts', indices: [] });
  assert.equal(quickOpenMatches(files, '', 5).length, 5);
});

function quickBench(result: () => Promise<ListFiles>) {
  const states: QuickOpenState[] = [];
  let lists = 0;
  const quick = followQuickOpen(
    {
      list: () => {
        lists += 1;
        return result();
      },
    },
    (s) => states.push(s),
  );
  quick.attach('w1');
  return { quick, last: () => states.at(-1)!, lists: () => lists };
}

test('quick open walks the folder each time it is shown and says what it could not list', async () => {
  const b = quickBench(async () => ({
    outcome: 'listed',
    files: [listedFile('src/a.ts'), listedFile('src/b.ts')],
    truncated: true,
    unreadable: [
      {
        workspaceId: 'w1',
        workspaceLabel: 'ws',
        path: 'locked',
        problem: { kind: 'permissionDenied', detail: 'EACCES' },
      },
    ],
    skippedWorkspaces: [],
  }));

  await b.quick.show();
  b.quick.setQuery('b');
  const view = quickOpenView(b.last());

  assert.deepEqual(
    view.items.map((i) => [i.name, i.folder]),
    [['b.ts', 'src']],
  );
  assert.match(view.status, /列出 2 个文件（遵守忽略规则，不含 \.git、node_modules）/);
  assert.match(view.status, /只列出前 2 个/);
  assert.match(view.status, /读不到：locked（没有文件权限（EACCES））/);
  b.quick.hide();
  assert.equal(b.last().shown, false);
  await b.quick.show();
  assert.equal(b.lists(), 2, 'each showing walks the folder again');
  assert.equal(b.last().query, '', 'and starts with an empty query');
});

test('a disk change while quick open is shown marks the list as possibly out of date', async () => {
  const b = quickBench(async () => ({
    outcome: 'listed',
    files: [listedFile('a.ts')],
    truncated: false,
    unreadable: [],
    skippedWorkspaces: [],
  }));
  await b.quick.show();

  b.quick.fileEvent({ kind: 'changed', workspaceId: 'w2', paths: ['/x'] });
  assert.equal(b.last().stale, undefined, 'another workspace is ignored');
  b.quick.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/new.ts'] });

  assert.match(quickOpenView(b.last()).status, /列出后磁盘有变化，清单可能已过期；重新打开快速打开即重新读取/);
});

test('a list that cannot be read is explained', async () => {
  const refused = quickBench(async () => ({ outcome: 'notListed', reason: { kind: 'noWorkspace' } }));
  await refused.quick.show();
  assert.equal(quickOpenView(refused.last()).error, '没有列出文件：还没有打开文件夹。');

  const broken = quickBench(() => Promise.reject(new Error('ipc down')));
  await broken.quick.show();
  assert.match(quickOpenView(broken.last()).error ?? '', /无法列出文件：.*ipc down/);
  assert.equal(broken.last().loading, false);
});

// —— 全局搜索 ——

const form = (extra: Partial<SearchForm> = {}): SearchForm => ({
  text: 'needle',
  caseSensitive: false,
  wholeWord: false,
  regex: false,
  include: '',
  exclude: '',
  includeIgnored: false,
  ...extra,
});

const stats = (extra: Partial<SearchStats> = {}): SearchStats => ({
  searched: 3,
  matches: 2,
  limit: null,
  binary: 0,
  tooLarge: 0,
  restricted: 0,
  links: 0,
  unreadable: [],
  skippedWorkspaces: [],
  ...extra,
});

test('the form becomes a query, with globs split on commas and spaces', () => {
  assert.deepEqual(
    toQuery(form({ include: ' *.ts, src/** ', exclude: 'dist/**  ,', caseSensitive: true, includeIgnored: true })),
    {
      text: 'needle',
      caseSensitive: true,
      wholeWord: false,
      regex: false,
      include: ['*.ts', 'src/**'],
      exclude: ['dist/**'],
      includeIgnored: true,
    } satisfies SearchQuery,
  );
});

function searchBench(result: (q: SearchQuery) => Promise<SearchOutcome>) {
  const states: SearchState[] = [];
  const queries: SearchQuery[] = [];
  const search = followSearch(
    {
      search: (q) => {
        queries.push(q);
        return result(q);
      },
    },
    (s) => states.push(s),
  );
  search.attach('w1');
  return { search, last: () => states.at(-1)!, states, queries };
}

const found: SearchOutcome = {
  outcome: 'searched',
  files: [
    {
      workspaceId: 'w1',
      workspaceLabel: 'ws',
      path: 'src/a.ts',
      version: { sha256: 'aaa', size: 3 },
      matches: [
        { line: 2, column: 6, length: 6, before: 'const ', text: 'needle', after: ' = 1;' },
        { line: 9, column: 1, length: 6, before: '', text: 'needle', after: '()' },
      ],
    },
  ],
  stats: stats(),
};

test('search results are grouped by file with line, column and the surrounding text', async () => {
  const b = searchBench(async () => found);

  await b.search.run(form());

  assert.equal(
    b.states.some((s) => s.running),
    true,
    'running is shown while the host searches',
  );
  const view = searchView(b.last());
  assert.deepEqual(view.summary, ['搜索了 3 个文件，2 处匹配，在 1 个文件中']);
  assert.equal(view.groups.length, 1);
  assert.deepEqual([view.groups[0]!.path, view.groups[0]!.count], ['src/a.ts', '2 处']);
  assert.deepEqual(view.groups[0]!.matches[0], {
    key: 'src/a.ts:2:6',
    line: 2,
    column: 6,
    where: '2:6',
    before: 'const ',
    text: 'needle',
    after: ' = 1;',
  });
});

test('the summary says what was not searched and whether the results are complete', async () => {
  const b = searchBench(async () => ({
    outcome: 'searched',
    files: [],
    stats: stats({
      matches: 0,
      limit: 'matches',
      binary: 2,
      tooLarge: 1,
      restricted: 1,
      links: 3,
      unreadable: [
        {
          workspaceId: 'w1',
          workspaceLabel: 'ws',
          path: 'locked.txt',
          problem: { kind: 'permissionDenied', detail: 'EACCES' },
        },
      ],
    }),
  }));

  await b.search.run(form());

  assert.deepEqual(searchView(b.last()).summary, [
    '搜索了 3 个文件，0 处匹配',
    '已达到上限（10,000 处匹配），结果不完整',
    '未搜索：2 个二进制或无法可靠解码的文件、1 个超过 20 MB 的文件、3 个链接（不跟随）',
    '1 个受限文件未检索（链接指向 durio 应用数据区或系统凭证库），不显示内容',
    '读不到：locked.txt（没有文件权限（EACCES））',
  ]);
  for (const [limit, text] of [
    ['files', '2,000 个文件'],
    ['time', '30 秒'],
  ] as const) {
    const c = searchBench(async () => ({ outcome: 'searched', files: [], stats: stats({ limit }) }));
    await c.search.run(form());
    assert.ok(searchView(c.last()).summary.includes(`已达到上限（${text}），结果不完整`));
  }
});

test('an invalid pattern or glob, a refusal and a host error are explained, not shown as no matches', async () => {
  const cases: Array<[() => Promise<SearchOutcome>, RegExp]> = [
    [async () => ({ outcome: 'invalidPattern', detail: 'unclosed group' }), /搜索模式无效：unclosed group/],
    [async () => ({ outcome: 'invalidGlob', glob: 'a[', detail: 'unclosed' }), /glob「a\[」无效：unclosed/],
    [async () => ({ outcome: 'refused', reason: { kind: 'noWorkspace' } }), /没有搜索：还没有打开文件夹。/],
    [() => Promise.reject(new Error('ipc down')), /无法搜索：.*ipc down/],
  ];
  for (const [result, text] of cases) {
    const b = searchBench(result);
    await b.search.run(form());
    const view = searchView(b.last());
    assert.match(view.problem ?? '', text);
    assert.deepEqual(view.summary, []);
    assert.equal(b.last().running, false);
  }
});

test('an empty search text does not ask the host', async () => {
  const b = searchBench(async () => found);
  await b.search.run(form({ text: '' }));
  assert.deepEqual(b.queries, []);
});

test('a disk change after a search marks the results as possibly out of date until searched again', async () => {
  const b = searchBench(async () => found);
  await b.search.run(form());

  b.search.fileEvent({ kind: 'changed', workspaceId: 'w2', paths: ['/x'] });
  assert.equal(searchView(b.last()).stale, undefined);
  b.search.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/src/a.ts'] });
  b.search.fileEvent({ kind: 'resync', workspaceId: 'w1', cause: { kind: 'started' } });

  assert.equal(
    searchView(b.last()).stale,
    '搜索后磁盘有 2 次变化，结果可能已过期；可重新搜索。打开结果时按当时的文件重新核对。',
  );
  await b.search.run(form());
  assert.equal(searchView(b.last()).stale, undefined);
});

test('a disk change before any search, or switching workspaces, leaves no stale results behind', async () => {
  const b = searchBench(async () => found);
  b.search.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a'] });
  assert.equal(searchView(b.last()).stale, undefined);
  await b.search.run(form());
  b.search.attach('w2');
  assert.deepEqual(searchView(b.last()), { summary: [], groups: [] });
});

test('command-P opens quick open, and Escape closes it', async () => {
  assert.equal(isQuickOpenKey({ metaKey: true, key: 'p' }), true);
  assert.equal(isQuickOpenKey({ metaKey: true, key: 'P' }), true);
  assert.equal(isQuickOpenKey({ metaKey: false, key: 'p' }), false);
  assert.equal(isQuickOpenKey({ metaKey: true, key: 'o' }), false);

  const b = quickBench(async () => ({
    outcome: 'listed',
    files: [],
    truncated: false,
    unreadable: [],
    skippedWorkspaces: [],
  }));
  await b.quick.show();
  b.quick.key('a');
  assert.equal(b.last().shown, true);
  b.quick.key('Escape');
  assert.equal(b.last().shown, false);
});

// —— 变异引出的边界（打分、排序与初始状态） ——

test('the score adds word starts, runs and file-name hits, and falls back to the whole path', () => {
  assert.deepEqual(fuzzyScore('ma', 'src/main.ts'), { score: 14, indices: [4, 5] });
  assert.deepEqual(fuzzyScore('sm', 'src/main.ts'), { score: 10, indices: [0, 4] }, 'not all in the name: whole path');
  assert.deepEqual(fuzzyScore('oo', 'foo'), { score: 11, indices: [1, 2] }, 'each character is found after the last');
  assert.equal(fuzzyScore('b', 'a_b')?.score, 6, 'after _ is a word start');
  assert.equal(fuzzyScore('b', 'ab')?.score, 3);
  assert.equal(fuzzyScore('f', 'foo')?.score, 6, 'the first character is a word start');
  assert.deepEqual(fuzzyScore('/m', 'src/main.ts'), { score: 12, indices: [3, 4] }, 'the slash is not in the name');
});

test('equal scores prefer the shorter file name, then the shorter path, then walk order', () => {
  assert.deepEqual(
    quickOpenMatches(['a/xyz-long.ts', 'b/xyz.ts'], 'xyz').map((m) => m.path),
    ['b/xyz.ts', 'a/xyz-long.ts'],
  );
  assert.deepEqual(
    quickOpenMatches(['xyz-long.ts', 'deep/dir/xyz.ts'], 'xyz').map((m) => m.path),
    ['deep/dir/xyz.ts', 'xyz-long.ts'],
    'the file name decides before the path',
  );
  assert.deepEqual(
    quickOpenMatches(['deep/dir/x.ts', 'a/x.ts'], 'x').map((m) => m.path),
    ['a/x.ts', 'deep/dir/x.ts'],
  );
  assert.deepEqual(
    quickOpenMatches(['b/x.ts', 'a/x.ts'], 'x').map((m) => m.path),
    ['b/x.ts', 'a/x.ts'],
  );
});

test('quick open and search start closed and idle, and show loading or running only while the host works', async () => {
  const quick = quickBench(async () => ({
    outcome: 'listed',
    files: [],
    truncated: false,
    unreadable: [],
    skippedWorkspaces: [],
  }));
  assert.deepEqual(quick.last(), {
    shown: false,
    loading: false,
    query: '',
    workspaceId: 'w1',
    files: undefined,
    error: undefined,
    stale: undefined,
  });
  const states: QuickOpenState[] = [];
  const watched = followQuickOpen(
    {
      list: async () => ({ outcome: 'listed', files: [], truncated: false, unreadable: [], skippedWorkspaces: [] }),
    },
    (s) => states.push(s),
  );
  assert.deepEqual(states[0], { shown: false, loading: false, query: '' });
  await watched.show();
  assert.deepEqual([states[1]!.shown, states[1]!.loading], [true, true]);
  assert.equal(states.at(-1)!.loading, false);

  const search = searchBench(async () => found);
  assert.deepEqual(search.states[0], { running: false });
  assert.deepEqual(search.last(), { running: false, workspaceId: 'w1' });
});

// —— F-H4: Workspace epoch 与搜索／快速打开请求保序 ——

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('F-H4: slow search from Workspace A never overwrites Workspace B or stamps Workspace B id onto Workspace A matches', async () => {
  const slowResolve = deferred<SearchOutcome>();
  const slowReject = deferred<SearchOutcome>();
  let call = 0;
  const b = searchBench(() => {
    call += 1;
    return call === 1 ? slowResolve.promise : slowReject.promise;
  });

  const runA = b.search.run(form({ text: 'secret-in-a' }));
  b.search.attach('w2');
  slowResolve.resolve(found);
  await runA;
  assert.deepEqual(b.last(), { running: false, workspaceId: 'w2' });
  assert.deepEqual(searchView(b.last()), { summary: [], groups: [] });

  const runB = b.search.run(form({ text: 'fail-in-b' }));
  b.search.attach('w3');
  slowReject.reject(new Error('w2 search failed'));
  await runB;
  assert.deepEqual(b.last(), { running: false, workspaceId: 'w3' });
  assert.equal(searchView(b.last()).problem, undefined);
});

test('F-H4: overlapping searches in the same workspace keep only the newest query result', async () => {
  const first = deferred<SearchOutcome>();
  const second = deferred<SearchOutcome>();
  let call = 0;
  const b = searchBench(() => {
    call += 1;
    return call === 1 ? first.promise : second.promise;
  });

  const newer: SearchOutcome = {
    outcome: 'searched',
    files: [
      {
        workspaceId: 'w1',
        workspaceLabel: 'ws',
        path: 'src/newer.ts',
        version: { sha256: 'bbb', size: 4 },
        matches: [{ line: 1, column: 1, length: 3, before: '', text: 'new', after: '' }],
      },
    ],
    stats: stats({ matches: 1 }),
  };

  const p1 = b.search.run(form({ text: 'old' }));
  const p2 = b.search.run(form({ text: 'new' }));
  second.resolve(newer);
  await p2;
  assert.equal(searchView(b.last()).groups[0]?.path, 'src/newer.ts');

  first.resolve(found);
  await p1;
  assert.equal(searchView(b.last()).groups[0]?.path, 'src/newer.ts', 'stale first search must not overwrite newer one');
});

test('F-H4: quick open drops slow list responses after workspace switch, newer show(), or hide()', async () => {
  const slowA = deferred<ListFiles>();
  const slowShow1 = deferred<ListFiles>();
  const fastShow2 = deferred<ListFiles>();
  const slowHidden = deferred<ListFiles>();
  let call = 0;
  const b = quickBench(() => {
    call += 1;
    if (call === 1) return slowA.promise;
    if (call === 2) return slowShow1.promise;
    if (call === 3) return fastShow2.promise;
    return slowHidden.promise;
  });

  // 1. Workspace switch while show() is in flight drops Workspace A files.
  const showA = b.quick.show();
  b.quick.attach('w2');
  slowA.resolve({
    outcome: 'listed',
    files: [listedFile('a-only.ts')],
    truncated: true,
    unreadable: [
      {
        workspaceId: 'w1',
        workspaceLabel: 'ws',
        path: 'locked',
        problem: { kind: 'permissionDenied', detail: 'EACCES' },
      },
    ],
    skippedWorkspaces: [],
  });
  await showA;
  assert.equal(b.last().workspaceId, 'w2');
  assert.equal(b.last().shown, false);
  assert.equal(b.last().files, undefined);

  // 2. Overlapping show() keeps only latest response, and switching workspace afterwards clears truncated/unreadable.
  const p1 = b.quick.show();
  const p2 = b.quick.show();
  fastShow2.resolve({
    outcome: 'listed',
    files: [listedFile('b-new.ts', 'w2', 'ws2')],
    truncated: true,
    unreadable: [
      { workspaceId: 'w2', workspaceLabel: 'ws2', path: 'u', problem: { kind: 'permissionDenied', detail: 'EACCES' } },
    ],
    skippedWorkspaces: [],
  });
  await p2;
  slowShow1.resolve({
    outcome: 'listed',
    files: [listedFile('b-old.ts', 'w2', 'ws2')],
    truncated: false,
    unreadable: [],
    skippedWorkspaces: [],
  });
  await p1;
  assert.deepEqual(b.last().files, [listedFile('b-new.ts', 'w2', 'ws2')]);

  b.quick.attach('w3');
  assert.equal(b.last().truncated, undefined, 'attach clears prior workspace truncation flag');
  assert.equal(b.last().unreadable, undefined, 'attach clears prior workspace unreadable list');

  // 3. Hiding while list() is in flight cancels applying late response.
  const p3 = b.quick.show();
  b.quick.hide();
  assert.equal(b.last().shown, false);
  assert.equal(b.last().loading, false);
  slowHidden.resolve({
    outcome: 'listed',
    files: [listedFile('late.ts', 'w3', 'ws3')],
    truncated: false,
    unreadable: [],
    skippedWorkspaces: [],
  });
  await p3;
  assert.equal(b.last().files, undefined);
});

// —— 票 143：QuickOpen `#` 项目模式与模式隔离 ——

function wsView(
  id: string,
  projectId: string,
  rootPath: string,
  directory: DirectoryState = { state: 'available', empty: false },
): WorkspaceView {
  return { workspace: { id, projectId, rootPath, registeredAt: 10 }, directory };
}

function makeProject(
  id: string,
  name: string,
  extra: Partial<Project> = {},
  workspaces?: WorkspaceView[],
): ProjectView {
  const list = workspaces ?? [wsView(`ws-${id}`, id, `/work/${id}`)];
  const activeWorkspaceId =
    extra.activeWorkspaceId !== undefined ? extra.activeWorkspaceId : (list[0]?.workspace.id ?? null);
  const project: Project = {
    id,
    name,
    createdAt: 10,
    pinnedAt: null,
    archivedAt: null,
    lastOpenedAt: 100,
    ...extra,
    activeWorkspaceId,
  };
  return {
    project,
    workspaces: list,
    activeWorkspace: list.find((w) => w.workspace.id === activeWorkspaceId) ?? null,
  };
}

test('ticket 143: typing # switches QuickOpen to project mode with non-blocking branch reads, badges, pin order, and path summaries', async () => {
  assert.equal(quickOpenMode(''), 'file');
  assert.equal(quickOpenMode('src/a.ts'), 'file');
  assert.equal(quickOpenMode('#'), 'project');
  assert.equal(quickOpenMode('#durio'), 'project');

  const branchA = deferred<string | null>();
  const branchB = deferred<string | null>();
  const archived = makeProject('arch', 'Archived', { archivedAt: 999 });
  const recent = makeProject('p-recent', 'Recent Multi', { lastOpenedAt: 300 }, [
    wsView('ws-r1', 'p-recent', '/code/frontend'),
    wsView('ws-r2', 'p-recent', '/code/backend'),
  ]);
  const pinned = makeProject('p-pin', 'Pinned App', { pinnedAt: 50, lastOpenedAt: 100 }, [
    wsView('ws-p1', 'p-pin', '/code/pinned'),
  ]);
  const unavailable = makeProject('p-miss', 'Missing Dir', { lastOpenedAt: 200 }, [
    wsView('ws-m1', 'p-miss', '/code/missing', {
      state: 'unavailable',
      problem: { kind: 'missing', detail: 'ENOENT' },
    }),
  ]);
  const denied = makeProject('p-tcc', 'Denied Dir', { lastOpenedAt: 150 }, [
    wsView('ws-t1', 'p-tcc', '/code/denied', {
      state: 'unavailable',
      problem: { kind: 'osDenied', detail: 'EPERM' },
    }),
  ]);

  const states: QuickOpenState[] = [];
  let listFilesCalls = 0;
  const branchRequests: string[] = [];
  const quick = followQuickOpen(
    {
      list: async () => {
        listFilesCalls += 1;
        return {
          outcome: 'listed',
          files: [listedFile('src/index.ts', 'ws-p1', 'pinned')],
          truncated: false,
          unreadable: [],
          skippedWorkspaces: [],
        };
      },
      listProjects: async () => [recent, archived, denied, unavailable, pinned],
      readBranch: (workspaceId) => {
        branchRequests.push(workspaceId);
        if (workspaceId === 'ws-p1') return branchA.promise;
        if (workspaceId === 'ws-r1') return branchB.promise;
        return Promise.resolve(null);
      },
    },
    (s) => states.push(s),
  );
  quick.attach('ws-p1');

  // Opening directly in # project mode does NOT block on branch reads and does NOT trigger list_files.
  await quick.show('#');
  assert.equal(listFilesCalls, 0);
  const initialView = quickOpenView(states.at(-1)!, 'p-pin');
  assert.equal(initialView.mode, 'project');
  assert.deepEqual(initialView.items, []);
  assert.deepEqual(
    initialView.projects.map((p) => p.id),
    ['p-pin', 'p-recent', 'p-miss', 'p-tcc'],
    'archived project excluded; pinned first then lastOpenedAt DESC',
  );
  assert.equal(initialView.projects[0]?.pinned, true);
  assert.equal(initialView.projects[0]?.workspaceSummary, '/code/pinned');
  assert.equal(initialView.projects[0]?.branch, undefined, 'list displays before async branch finishes');
  assert.equal(initialView.projects[1]?.workspaceSummary, 'frontend 等 2 个工作目录');
  assert.equal(initialView.projects[2]?.badge?.label, '目录不可用');
  assert.equal(initialView.projects[3]?.badge?.label, '权限不足');
  // Unavailable workspaces are skipped for branch reads.
  assert.deepEqual(branchRequests, ['ws-p1', 'ws-r1']);

  // Async branch reads resolve and patch in without losing project order.
  branchA.resolve('main');
  branchB.resolve('feat/multi');
  await new Promise((r) => setImmediate(r));
  const withBranches = quickOpenView(states.at(-1)!, 'p-pin');
  assert.equal(withBranches.projects[0]?.branch, 'main');
  assert.equal(withBranches.projects[1]?.branch, 'feat/multi');

  // Filtering in # mode narrows projects without leaking into file mode.
  quick.setQuery('#multi');
  const filtered = quickOpenView(states.at(-1)!, 'p-pin');
  assert.deepEqual(
    filtered.projects.map((p) => p.id),
    ['p-recent'],
  );
});

test('ticket 143: switching between # project mode and filename mode never leaks state, errors, or stale flags across modes', async () => {
  const states: QuickOpenState[] = [];
  const quick = followQuickOpen(
    {
      list: async () => ({ outcome: 'notListed', reason: { kind: 'noWorkspace' } }),
      listProjects: async () => [makeProject('p1', 'SoloApp')],
      readBranch: async () => 'main',
    },
    (s) => states.push(s),
  );
  quick.attach('w1');

  // Start in file mode where list_files returns a refusal error.
  await quick.show();
  assert.equal(quickOpenView(states.at(-1)!).mode, 'file');
  assert.match(quickOpenView(states.at(-1)!).error ?? '', /还没有打开文件夹/);

  // Type # -> enters project mode; file-mode error MUST NOT leak into project mode.
  quick.setQuery('#');
  await new Promise((r) => setImmediate(r));
  const projView = quickOpenView(states.at(-1)!);
  assert.equal(projView.mode, 'project');
  assert.equal(projView.error, undefined, 'file mode error must not leak into # mode');
  assert.deepEqual(projView.items, []);
  assert.deepEqual(
    projView.projects.map((p) => p.name),
    ['SoloApp'],
  );

  // Backspace # -> returns to file mode; project items MUST NOT leak into file mode.
  quick.setQuery('app');
  const backToFile = quickOpenView(states.at(-1)!);
  assert.equal(backToFile.mode, 'file');
  assert.deepEqual(backToFile.projects, []);
  assert.match(backToFile.error ?? '', /还没有打开文件夹/);
});

test('ticket 143: hiding QuickOpen discards late project list and branch reads', async () => {
  const slowProjects = deferred<ProjectView[]>();
  const states: QuickOpenState[] = [];
  const quick = followQuickOpen(
    {
      list: async () => ({ outcome: 'listed', files: [], truncated: false, unreadable: [], skippedWorkspaces: [] }),
      listProjects: () => slowProjects.promise,
      readBranch: async () => 'main',
    },
    (s) => states.push(s),
  );
  const showing = quick.show('#');
  quick.hide();
  slowProjects.resolve([makeProject('p1', 'Late')]);
  await showing;
  assert.equal(states.at(-1)?.shown, false);
  assert.equal(states.at(-1)?.projects?.items, undefined);
});

// —— 票 146：多 Workspace 项目的 QuickOpen 范围切换、全局搜索来源标注与诚实跳过清单 ——

test('ticket 146: QuickOpen defaults to currentWorkspace, toggles wholeProject, labels provenance and lists skipped workspaces', async () => {
  const multi = makeProject('p-multi', 'FullStack', {}, [
    wsView('ws-fe', 'p-multi', '/code/frontend'),
    wsView('ws-be', 'p-multi', '/code/backend'),
    wsView('ws-miss', 'p-multi', '/code/offline', {
      state: 'unavailable',
      problem: { kind: 'missing', detail: 'ENOENT' },
    }),
  ]);
  const ctx = projectSearchContext(multi);
  assert.deepEqual(ctx, {
    projectId: 'p-multi',
    workspaceId: 'ws-fe',
    workspaceIds: ['ws-fe', 'ws-be', 'ws-miss'],
    multiWorkspace: true,
  });
  assert.deepEqual(buildSearchScope('currentWorkspace', ctx), { kind: 'currentWorkspace', workspaceId: 'ws-fe' });
  assert.deepEqual(buildSearchScope('wholeProject', ctx), { kind: 'wholeProject', projectId: 'p-multi' });

  const requestedScopes: Array<SearchScope | undefined> = [];
  const states: QuickOpenState[] = [];
  const quick = followQuickOpen(
    {
      list: async (scope) => {
        requestedScopes.push(scope);
        if (scope?.kind === 'wholeProject') {
          return {
            outcome: 'listed',
            files: [listedFile('src/index.ts', 'ws-fe', 'frontend'), listedFile('src/index.ts', 'ws-be', 'backend')],
            truncated: false,
            unreadable: [],
            skippedWorkspaces: [
              {
                workspaceId: 'ws-miss',
                workspaceLabel: 'offline',
                rootPath: '/code/offline',
                problem: { kind: 'missing', detail: 'ENOENT' },
              },
            ],
          };
        }
        return {
          outcome: 'listed',
          files: [listedFile('src/index.ts', 'ws-fe', 'frontend')],
          truncated: false,
          unreadable: [],
          skippedWorkspaces: [],
        };
      },
      listProjects: async () => [multi],
    },
    (s) => states.push(s),
  );
  quick.attachProject(multi);

  // Default scope is CurrentWorkspace.
  await quick.show();
  assert.deepEqual(requestedScopes, [{ kind: 'currentWorkspace', workspaceId: 'ws-fe' }]);
  const currentView = quickOpenView(states.at(-1)!);
  assert.equal(currentView.canToggleScope, true);
  assert.equal(currentView.scope, 'currentWorkspace');
  assert.equal(currentView.items.length, 1);
  assert.equal(currentView.items[0]?.showWorkspace, true);
  assert.equal(currentView.items[0]?.workspaceLabel, 'frontend');

  // Event on ws-be does NOT stale CurrentWorkspace (ws-fe) listing.
  quick.fileEvent({ kind: 'changed', workspaceId: 'ws-be', paths: ['/code/backend/src/index.ts'] });
  assert.equal(states.at(-1)!.stale, undefined);

  // Toggle to WholeProject -> re-lists across all available roots, keeps distinct keys & provenance, reports skipped workspace.
  await quick.setScope('wholeProject');
  assert.deepEqual(requestedScopes.at(-1), { kind: 'wholeProject', projectId: 'p-multi' });
  const wholeView = quickOpenView(states.at(-1)!);
  assert.equal(wholeView.scope, 'wholeProject');
  assert.deepEqual(
    wholeView.items.map((i) => [i.key, i.workspaceId, i.workspaceLabel, i.path]),
    [
      ['ws-fe:src/index.ts', 'ws-fe', 'frontend', 'src/index.ts'],
      ['ws-be:src/index.ts', 'ws-be', 'backend', 'src/index.ts'],
    ],
  );
  assert.match(wholeView.status, /已跳过不可用工作目录：offline（目录不存在/);

  // Event on ws-be DOES stale WholeProject listing.
  quick.fileEvent({ kind: 'changed', workspaceId: 'ws-be', paths: ['/code/backend/src/index.ts'] });
  assert.equal(states.at(-1)!.stale, true);

  // quickOpenFileMatches preserves workspace provenance while scoring paths.
  const matched = quickOpenFileMatches(
    [listedFile('src/main.ts', 'ws-fe', 'frontend'), listedFile('lib/main.ts', 'ws-be', 'backend')],
    'main',
  );
  assert.deepEqual(
    matched.map((m) => [m.workspaceId, m.path]),
    [
      ['ws-fe', 'src/main.ts'],
      ['ws-be', 'lib/main.ts'],
    ],
  );
});

test('ticket 146: Project Search supports currentWorkspace and wholeProject scopes with provenance headers and skipped workspaces', async () => {
  const multi = makeProject('p-multi', 'FullStack', {}, [
    wsView('ws-fe', 'p-multi', '/code/frontend'),
    wsView('ws-be', 'p-multi', '/code/backend'),
    wsView('ws-denied', 'p-multi', '/code/secret', {
      state: 'unavailable',
      problem: { kind: 'osDenied', detail: 'EPERM' },
    }),
  ]);
  const queries: SearchQuery[] = [];
  const states: SearchState[] = [];
  const search = followSearch(
    {
      search: async (q) => {
        queries.push(q);
        return {
          outcome: 'searched',
          files: [
            {
              workspaceId: 'ws-fe',
              workspaceLabel: 'frontend',
              path: 'src/index.ts',
              version: { sha256: '111', size: 10 },
              matches: [{ line: 1, column: 1, length: 6, before: '', text: 'needle', after: '' }],
            },
            {
              workspaceId: 'ws-be',
              workspaceLabel: 'backend',
              path: 'src/index.ts',
              version: { sha256: '222', size: 10 },
              matches: [{ line: 3, column: 5, length: 6, before: 'let ', text: 'needle', after: '' }],
            },
          ],
          stats: stats({
            searched: 2,
            matches: 2,
            skippedWorkspaces: [
              {
                workspaceId: 'ws-denied',
                workspaceLabel: 'secret',
                rootPath: '/code/secret',
                problem: { kind: 'osDenied', detail: 'EPERM' },
              },
            ],
            unreadable: [
              {
                workspaceId: 'ws-be',
                workspaceLabel: 'backend',
                path: 'private.key',
                problem: { kind: 'permissionDenied', detail: 'EACCES' },
              },
            ],
          }),
        };
      },
    },
    (s) => states.push(s),
  );
  search.attachProject(multi);

  // Default scope: currentWorkspace.
  await search.run(form());
  assert.deepEqual(queries.at(-1)?.scope, { kind: 'currentWorkspace', workspaceId: 'ws-fe' });

  // WholeProject scope: sends wholeProject, keeps distinct keys for duplicate relative paths, shows provenance & skipped workspaces.
  await search.run(form({ scope: 'wholeProject' }));
  assert.deepEqual(queries.at(-1)?.scope, { kind: 'wholeProject', projectId: 'p-multi' });
  const view = searchView(states.at(-1)!);
  assert.deepEqual(
    view.groups.map((g) => [g.key, g.workspaceId, g.workspaceLabel, g.showWorkspace, g.path]),
    [
      ['ws-fe:src/index.ts', 'ws-fe', 'frontend', true, 'src/index.ts'],
      ['ws-be:src/index.ts', 'ws-be', 'backend', true, 'src/index.ts'],
    ],
  );
  assert.ok(
    view.summary.some((line) => line.includes('已跳过不可用工作目录：secret（macOS 未允许 durio 访问此文件夹')),
  );
  assert.ok(view.summary.some((line) => line.includes('[backend] private.key')));

  // WholeProject search marks stale on file event from sibling root ws-be.
  search.fileEvent({ kind: 'changed', workspaceId: 'ws-be', paths: ['/code/backend/src/index.ts'] });
  assert.match(searchView(states.at(-1)!).stale ?? '', /搜索后磁盘有 1 次变化/);
});

// —— 票 160：⌘P / ⌘⇧P 快捷键严格区分与 file / project / command 三模式无损切换 ——

test('ticket 160: ⌘P and ⌘⇧P are strictly distinguished and respect modifiers, IME composing, and blocking modals', () => {
  // ⌘P -> file mode only
  assert.equal(isQuickOpenKey({ metaKey: true, shiftKey: false, key: 'p' }), true);
  assert.equal(isQuickOpenKey({ metaKey: true, shiftKey: false, key: 'P' }), true);
  assert.equal(isQuickOpenKey({ metaKey: true, shiftKey: true, key: 'P' }), false);
  assert.equal(isQuickOpenKey({ metaKey: true, shiftKey: true, key: 'p' }), false);
  assert.equal(isQuickOpenKey({ metaKey: true, altKey: true, key: 'p' }), false);
  assert.equal(isQuickOpenKey({ metaKey: true, ctrlKey: true, key: 'p' }), false);
  assert.equal(isQuickOpenKey({ metaKey: true, isComposing: true, key: 'p' }), false);

  // ⌘⇧P -> command mode only
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: true, key: 'P' }), true);
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: true, key: 'p' }), true);
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: false, key: 'p' }), false);
  assert.equal(isCommandPaletteKey({ metaKey: true, key: 'P' }), false);
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: true, altKey: true, key: 'P' }), false);
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: true, ctrlKey: true, key: 'P' }), false);
  assert.equal(isCommandPaletteKey({ metaKey: true, shiftKey: true, isComposing: true, key: 'P' }), false);

  // Unified shortcut resolver
  assert.equal(quickOpenShortcut({ metaKey: true, shiftKey: false, key: 'p' }), 'file');
  assert.equal(quickOpenShortcut({ metaKey: true, shiftKey: true, key: 'P' }), 'command');
  assert.equal(quickOpenShortcut({ metaKey: false, shiftKey: true, key: 'P' }), undefined);

  // Unified dispatcher: single dispatch, preventDefault, respects blocking modals
  const opened: string[] = [];
  let prevented = 0;
  const dispatch = (
    event: {
      metaKey: boolean;
      shiftKey?: boolean;
      altKey?: boolean;
      ctrlKey?: boolean;
      isComposing?: boolean;
      key: string;
    },
    blocked = false,
  ) =>
    dispatchQuickOpenShortcut(
      {
        ...event,
        preventDefault: () => {
          prevented += 1;
        },
      },
      {
        blocked,
        open: (initialQuery) => {
          opened.push(initialQuery);
        },
      },
    );

  assert.equal(dispatch({ metaKey: true, shiftKey: false, key: 'p' }), 'file');
  assert.equal(dispatch({ metaKey: true, shiftKey: true, key: 'P' }), 'command');
  assert.equal(dispatch({ metaKey: true, shiftKey: true, key: 'P' }, true), undefined);
  assert.equal(dispatch({ metaKey: true, shiftKey: false, key: 'p' }, true), undefined);
  assert.equal(dispatch({ metaKey: true, shiftKey: true, isComposing: true, key: 'P' }), undefined);
  assert.deepEqual(opened, ['', '>']);
  assert.equal(prevented, 2);

  // Blocking modal detection ignores null/empty and matches non-QuickOpen modals via selector
  assert.equal(hasBlockingModalDialog(null), false);
  let seenSelector = '';
  assert.equal(
    hasBlockingModalDialog({
      querySelector: (selector) => {
        seenSelector = selector;
        return {};
      },
    }),
    true,
  );
  assert.match(seenSelector, /aria-modal="true"/);
  assert.match(seenSelector, /data-quick-open-dialog="true"/);
  assert.match(seenSelector, /dialog\[open\]/);
});

test('ticket 160: QuickOpen > command mode switches losslessly with file and # project modes without cross-mode leaks', async () => {
  assert.equal(quickOpenMode(''), 'file');
  assert.equal(quickOpenMode('src/app.ts'), 'file');
  assert.equal(quickOpenMode('#'), 'project');
  assert.equal(quickOpenMode('#durio'), 'project');
  assert.equal(quickOpenMode('>'), 'command');
  assert.equal(quickOpenMode('>  git '), 'command');
  assert.equal(quickOpenCommandFilter('>  git '), 'git ');
  assert.equal(quickOpenCommandFilter('#proj'), '');
  assert.equal(quickOpenCommandFilter('file.ts'), '');

  let listCalls = 0;
  let listProjectCalls = 0;
  const states: QuickOpenState[] = [];
  const quick = followQuickOpen(
    {
      list: async () => {
        listCalls += 1;
        return {
          outcome: 'listed',
          files: [listedFile('src/App.tsx', 'w1', 'main')],
          truncated: false,
          unreadable: [],
          skippedWorkspaces: [],
        };
      },
      listProjects: async () => {
        listProjectCalls += 1;
        return [makeProject('p1', 'Durio')];
      },
    },
    (s) => states.push(s),
  );
  quick.attach('w1');

  // 1. Opening directly with '>' enters command mode immediately without host list calls.
  await quick.show('>');
  assert.equal(listCalls, 0);
  assert.equal(listProjectCalls, 0);
  assert.equal(states.at(-1)?.shown, true);
  assert.equal(states.at(-1)?.loading, false);
  const cmdView = quickOpenView(states.at(-1)!);
  assert.equal(cmdView.mode, 'command');
  assert.deepEqual(cmdView.items, []);
  assert.deepEqual(cmdView.projects, []);
  assert.equal(cmdView.error, undefined);

  // 2. Deleting '>' switches to file mode and lazily fetches files once.
  quick.setQuery('App');
  await new Promise((r) => setImmediate(r));
  assert.equal(listCalls, 1);
  const fileView = quickOpenView(states.at(-1)!);
  assert.equal(fileView.mode, 'file');
  assert.deepEqual(
    fileView.items.map((i) => i.path),
    ['src/App.tsx'],
  );

  // 3. Typing '#' switches to project mode and lazily fetches projects once.
  quick.setQuery('#Dur');
  await new Promise((r) => setImmediate(r));
  assert.equal(listProjectCalls, 1);
  const projView = quickOpenView(states.at(-1)!);
  assert.equal(projView.mode, 'project');
  assert.deepEqual(
    projView.projects.map((p) => p.name),
    ['Durio'],
  );

  // 4. Returning to '>' command mode and back to file/project mode within same session does NOT re-fetch.
  quick.setQuery('>git');
  assert.equal(quickOpenView(states.at(-1)!).mode, 'command');
  quick.setQuery('App');
  assert.equal(quickOpenView(states.at(-1)!).items[0]?.path, 'src/App.tsx');
  quick.setQuery('#');
  assert.equal(quickOpenView(states.at(-1)!).projects[0]?.name, 'Durio');
  assert.equal(listCalls, 1);
  assert.equal(listProjectCalls, 1);

  // 5. File mode error never leaks into '>' command mode, and stays intact when deleting '>'.
  const errStates: QuickOpenState[] = [];
  const errQuick = followQuickOpen(
    {
      list: async () => ({ outcome: 'notListed', reason: { kind: 'noWorkspace' } }),
      listProjects: async () => [],
    },
    (s) => errStates.push(s),
  );
  await errQuick.show('');
  assert.match(quickOpenView(errStates.at(-1)!).error ?? '', /还没有打开文件夹/);
  errQuick.setQuery('>克隆');
  const cleanCmdView = quickOpenView(errStates.at(-1)!);
  assert.equal(cleanCmdView.mode, 'command');
  assert.equal(cleanCmdView.error, undefined, 'file error must not leak into command mode');
  errQuick.setQuery('');
  assert.match(quickOpenView(errStates.at(-1)!).error ?? '', /还没有打开文件夹/);
});
