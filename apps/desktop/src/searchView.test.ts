// 票 52：快速打开的文件名模糊匹配与清单说明、全局搜索的请求、结果分组与说明，以及磁盘事件后的过期标注。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ListFiles, SearchOutcome, SearchQuery, SearchStats } from '@durio/protocol';
import {
  followQuickOpen,
  followSearch,
  fuzzyScore,
  isQuickOpenKey,
  quickOpenMatches,
  quickOpenView,
  searchView,
  toQuery,
  type QuickOpenState,
  type SearchForm,
  type SearchState,
} from './searchView.ts';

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
    files: ['src/a.ts', 'src/b.ts'],
    truncated: true,
    unreadable: [{ path: 'locked', problem: { kind: 'permissionDenied', detail: 'EACCES' } }],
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
  const b = quickBench(async () => ({ outcome: 'listed', files: ['a.ts'], truncated: false, unreadable: [] }));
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
      unreadable: [{ path: 'locked.txt', problem: { kind: 'permissionDenied', detail: 'EACCES' } }],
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

  const b = quickBench(async () => ({ outcome: 'listed', files: [], truncated: false, unreadable: [] }));
  await b.quick.show();
  b.quick.key('a');
  assert.equal(b.last().shown, true);
  b.quick.key('Escape');
  assert.equal(b.last().shown, false);
});
