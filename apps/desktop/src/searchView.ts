// 快速打开与全局搜索（票 52；票 22「快速打开、搜索替换」，不含替换）。文件清单与搜索结果都由宿主此刻遍历
// Workspace 得到（不依赖索引）；这里做文件名模糊匹配、结果分组与说明，并在磁盘事件后标出结果可能已过期。
import type {
  FileVersion,
  FileWatchEvent,
  ListFiles,
  SearchOutcome,
  SearchQuery,
  SearchStats,
  UnreadablePath,
} from '@durio/protocol';
import { fileProblemText, refusalText } from './editorView.ts';

export type QuickOpenState = {
  shown: boolean;
  loading: boolean;
  query: string;
  files?: string[];
  truncated?: boolean;
  unreadable?: UnreadablePath[];
  error?: string;
  /** 列出后收到了磁盘事件。 */
  stale?: boolean;
  workspaceId?: string;
};

/** 快速打开最多显示的结果数。 */
const SHOWN = 50;

const isBoundary = (path: string, i: number) => i === 0 || '/_-. '.includes(path[i - 1]!);

/** 按顺序在 `path` 的 `from` 之后找到查询的每个字符（不分大小写），返回位置；找不到为 undefined。 */
function locate(query: string, path: string, from: number): number[] | undefined {
  const lower = path.toLowerCase();
  const indices: number[] = [];
  let at = from;
  for (const ch of query.toLowerCase()) {
    const found = lower.indexOf(ch, at);
    if (found < 0) return undefined;
    indices.push(found);
    at = found + 1;
  }
  return indices;
}

/**
 * 文件名模糊匹配：查询的字符按顺序出现在路径中（不分大小写）；能全部落在文件名里时只在文件名里找。
 * 每个字符得 1 分，紧接上一个字符再加 5 分、在词首（开头或 `/`、`_`、`-`、`.`、空格之后）加 3 分、在文件名里加 2 分。
 */
export function fuzzyScore(query: string, path: string): { score: number; indices: number[] } | undefined {
  const name = path.lastIndexOf('/') + 1;
  const indices = locate(query, path, name) ?? locate(query, path, 0);
  if (!indices) return undefined;
  const score = indices.reduce(
    (sum, i, n) =>
      sum + 1 + (n > 0 && indices[n - 1] === i - 1 ? 5 : 0) + (isBoundary(path, i) ? 3 : 0) + (i >= name ? 2 : 0),
    0,
  );
  return { score, indices };
}

const nameLength = (path: string) => path.length - path.lastIndexOf('/') - 1;

/** 匹配的文件：分数高的在前，同分时文件名短的、路径短的在前，再按遍历顺序。空查询按遍历顺序。 */
export function quickOpenMatches(
  files: string[],
  query: string,
  limit = SHOWN,
): Array<{ path: string; indices: number[] }> {
  if (!query) return files.slice(0, limit).map((path) => ({ path, indices: [] }));
  return (
    files
      .flatMap((path) => {
        const match = fuzzyScore(query, path);
        return match ? [{ path, ...match }] : [];
      })
      // 排序是稳定的：其余都相同时保持遍历顺序。
      .sort((a, b) => b.score - a.score || nameLength(a.path) - nameLength(b.path) || a.path.length - b.path.length)
      .slice(0, limit)
      .map(({ path, indices }) => ({ path, indices }))
  );
}

/** 快速打开：每次显示都让宿主重新遍历；之后的磁盘事件只标出清单可能已过期。 */
export function followQuickOpen(host: { list: () => Promise<ListFiles> }, render: (state: QuickOpenState) => void) {
  let state: QuickOpenState = { shown: false, loading: false, query: '' };
  let epoch = 0;
  let seq = 0;
  const update = (change: Partial<QuickOpenState>) => {
    state = { ...state, ...change };
    render(state);
  };
  render(state);
  return {
    attach: (workspaceId: string | undefined) => {
      epoch += 1;
      seq += 1;
      state = {
        shown: false,
        loading: false,
        query: '',
        workspaceId,
        files: undefined,
        error: undefined,
        stale: undefined,
      };
      render(state);
    },
    show: async () => {
      const myEpoch = epoch;
      const mySeq = ++seq;
      update({ shown: true, loading: true, query: '', stale: undefined, error: undefined });
      const result = await listed(host);
      if (myEpoch !== epoch || mySeq !== seq) return;
      update({ ...result, loading: false });
    },
    hide: () => {
      seq += 1;
      update({ shown: false, loading: false });
    },
    /** 对话中的按键：Esc 关闭。 */
    key: (key: string) => {
      if (key === 'Escape') {
        seq += 1;
        update({ shown: false, loading: false });
      }
    },
    setQuery: (query: string) => update({ query }),
    fileEvent: (event: FileWatchEvent) => {
      if (state.files && event.workspaceId === state.workspaceId) update({ stale: true });
    },
  };
}

async function listed(host: { list: () => Promise<ListFiles> }): Promise<Partial<QuickOpenState>> {
  try {
    const outcome = await host.list();
    if (outcome.outcome === 'notListed') return { files: [], error: `没有列出文件：${refusalText(outcome.reason)}` };
    return { files: outcome.files, truncated: outcome.truncated, unreadable: outcome.unreadable };
  } catch (error) {
    return { files: [], error: `无法列出文件：${String(error)}` };
  }
}

const unreadableText = (items: UnreadablePath[]) =>
  `读不到：${items.map((u) => `${u.path}（${fileProblemText(u.problem)}）`).join('、')}`;

export function quickOpenView(state: QuickOpenState): {
  items: Array<{ path: string; name: string; folder: string; indices: number[] }>;
  status: string;
  error?: string;
} {
  const items = quickOpenMatches(state.files ?? [], state.query).map(({ path, indices }) => ({
    path,
    name: path.slice(path.lastIndexOf('/') + 1),
    folder: path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '',
    indices,
  }));
  const view = { items, status: state.loading ? '正在列出文件…' : quickOpenStatus(state) };
  return state.error ? { ...view, error: state.error } : view;
}

function quickOpenStatus(state: QuickOpenState): string {
  const files = state.files ?? [];
  const parts = [`列出 ${files.length} 个文件（遵守忽略规则，不含 .git、node_modules）`];
  if (state.truncated) parts.push(`只列出前 ${files.length} 个`);
  if (state.unreadable?.length) parts.push(unreadableText(state.unreadable));
  if (state.stale) parts.push('列出后磁盘有变化，清单可能已过期；重新打开快速打开即重新读取');
  return parts.join(' · ');
}

export type SearchForm = {
  text: string;
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
  /** 逗号或空格分隔的 glob。 */
  include: string;
  exclude: string;
  includeIgnored: boolean;
};

export type SearchState = {
  running: boolean;
  outcome?: SearchOutcome;
  error?: string;
  /** 搜索后收到的磁盘事件数。 */
  stale?: number;
  workspaceId?: string;
};

const globList = (text: string) => text.split(/[,\s]+/).filter(Boolean);

export function toQuery(form: SearchForm): SearchQuery {
  return {
    text: form.text,
    caseSensitive: form.caseSensitive,
    wholeWord: form.wholeWord,
    regex: form.regex,
    include: globList(form.include),
    exclude: globList(form.exclude),
    includeIgnored: form.includeIgnored,
  };
}

/** 全局搜索：每次由宿主重新遍历；搜索后的磁盘事件只标出结果可能已过期。 */
export function followSearch(
  host: { search: (query: SearchQuery) => Promise<SearchOutcome> },
  render: (state: SearchState) => void,
) {
  let state: SearchState = { running: false };
  let epoch = 0;
  let seq = 0;
  const update = (next: SearchState) => {
    state = next;
    render(state);
  };
  render(state);
  return {
    attach: (workspaceId: string | undefined) => {
      epoch += 1;
      seq += 1;
      update({ running: false, workspaceId });
    },
    run: async (form: SearchForm) => {
      if (!form.text) return;
      const myEpoch = epoch;
      const mySeq = ++seq;
      const myWorkspaceId = state.workspaceId;
      update({ ...state, running: true, error: undefined });
      try {
        const outcome = await host.search(toQuery(form));
        if (myEpoch !== epoch || mySeq !== seq) return;
        update({ running: false, workspaceId: myWorkspaceId, outcome });
      } catch (error) {
        if (myEpoch !== epoch || mySeq !== seq) return;
        update({ running: false, workspaceId: myWorkspaceId, error: `无法搜索：${String(error)}` });
      }
    },
    fileEvent: (event: FileWatchEvent) => {
      if (state.outcome && event.workspaceId === state.workspaceId) update({ ...state, stale: (state.stale ?? 0) + 1 });
    },
  };
}

export type MatchRow = {
  key: string;
  line: number;
  column: number;
  where: string;
  before: string;
  text: string;
  after: string;
};
export type MatchGroup = { path: string; count: string; version: FileVersion; matches: MatchRow[] };

const LIMIT: Record<NonNullable<SearchStats['limit']>, string> = {
  matches: '10,000 处匹配',
  files: '2,000 个文件',
  time: '30 秒',
};

function outcomeProblem(outcome: Exclude<SearchOutcome, { outcome: 'searched' }>): string {
  switch (outcome.outcome) {
    case 'invalidPattern':
      return `搜索模式无效：${outcome.detail}`;
    case 'invalidGlob':
      return `glob「${outcome.glob}」无效：${outcome.detail}`;
    case 'refused':
      return `没有搜索：${refusalText(outcome.reason)}`;
  }
}

/** 搜索范围与没有搜索的部分。 */
function summary(stats: SearchStats, files: number): string[] {
  const lines = [`搜索了 ${stats.searched} 个文件，${stats.matches} 处匹配${files ? `，在 ${files} 个文件中` : ''}`];
  if (stats.limit) lines.push(`已达到上限（${LIMIT[stats.limit]}），结果不完整`);
  const skipped = [
    [stats.binary, '个二进制或无法可靠解码的文件'],
    [stats.tooLarge, '个超过 20 MB 的文件'],
    [stats.links, '个链接（不跟随）'],
  ] as const;
  const parts = skipped.filter(([n]) => n > 0).map(([n, what]) => `${n} ${what}`);
  if (parts.length) lines.push(`未搜索：${parts.join('、')}`);
  if (stats.restricted) {
    lines.push(`${stats.restricted} 个受限文件未检索（链接指向 durio 应用数据区或系统凭证库），不显示内容`);
  }
  if (stats.unreadable.length) lines.push(unreadableText(stats.unreadable));
  return lines;
}

function groupOf(file: Extract<SearchOutcome, { outcome: 'searched' }>['files'][number]): MatchGroup {
  return {
    path: file.path,
    count: `${file.matches.length} 处`,
    version: file.version,
    matches: file.matches.map((m) => ({
      key: `${file.path}:${m.line}:${m.column}`,
      line: m.line,
      column: m.column,
      where: `${m.line}:${m.column}`,
      before: m.before,
      text: m.text,
      after: m.after,
    })),
  };
}

export function searchView(state: SearchState): {
  summary: string[];
  groups: MatchGroup[];
  problem?: string;
  stale?: string;
} {
  const { outcome, error, stale } = state;
  if (error) return { summary: [], groups: [], problem: error };
  if (!outcome) return { summary: [], groups: [] };
  if (outcome.outcome !== 'searched') return { summary: [], groups: [], problem: outcomeProblem(outcome) };
  const view = { summary: summary(outcome.stats, outcome.files.length), groups: outcome.files.map(groupOf) };
  if (!stale) return view;
  return {
    ...view,
    stale: `搜索后磁盘有 ${stale} 次变化，结果可能已过期；可重新搜索。打开结果时按当时的文件重新核对。`,
  };
}

/** ⌘P：打开快速打开。 */
export function isQuickOpenKey(event: { metaKey: boolean; key: string }): boolean {
  return event.metaKey && event.key.toLowerCase() === 'p';
}
