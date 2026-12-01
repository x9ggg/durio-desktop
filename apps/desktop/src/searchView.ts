// 快速打开与全局搜索（票 52、票 146；票 22「快速打开、搜索替换」，不含替换）。文件清单与搜索结果都由宿主此刻遍历
// Workspace 或整个 Project 得到（不依赖索引）；这里做文件名模糊匹配、范围切换、结果分组、来源 Workspace 标注与
// 诚实跳过清单展示，并在磁盘事件后标出结果可能已过期。
import type {
  FileVersion,
  FileWatchEvent,
  ListFiles,
  ListedFile,
  ProjectView,
  SearchOutcome,
  SearchQuery,
  SearchScope,
  SearchStats,
  SkippedWorkspace,
  UnreadablePath,
} from '@durio/protocol';
import { fileProblemText, refusalText } from './editorView.ts';
import {
  primaryWorkspace,
  projectRowView,
  projectWorkspaceSummary,
  sortActiveProjects,
  type ProjectRowView,
} from './projectView.ts';
import { problemText } from './workspaceView.ts';

export type QuickOpenMode = 'file' | 'project' | 'command';
export type SearchScopeKind = 'currentWorkspace' | 'wholeProject';

export type SearchContext = {
  projectId?: string;
  workspaceId?: string;
  workspaceIds?: string[];
  multiWorkspace?: boolean;
};

/** 从项目视图提取搜索与快速打开所需的上下文（默认落到主活动且可用的工作目录）。 */
export function projectSearchContext(project: ProjectView | null | undefined): SearchContext {
  if (!project) return {};
  const primary = primaryWorkspace(project);
  const available = project.workspaces.find((w) => w.directory.state === 'available');
  const active = primary?.directory.state === 'available' ? primary : (available ?? primary);
  return {
    projectId: project.project.id,
    workspaceId: active?.workspace.id,
    workspaceIds: project.workspaces.map((w) => w.workspace.id),
    multiWorkspace: project.workspaces.length > 1,
  };
}

/** 构造发往宿主的 `SearchScope`：默认当前工作目录，切换为整个项目时传 `wholeProject`。 */
export function buildSearchScope(kind: SearchScopeKind, context: SearchContext): SearchScope | undefined {
  if (kind === 'wholeProject' && context.projectId) {
    return { kind: 'wholeProject', projectId: context.projectId };
  }
  if (context.workspaceId) {
    return { kind: 'currentWorkspace', workspaceId: context.workspaceId };
  }
  if (context.projectId) {
    return { kind: 'wholeProject', projectId: context.projectId };
  }
  return undefined;
}

export type QuickOpenProjectsState = {
  loading: boolean;
  items?: ProjectView[];
  /** 主 Workspace 的异步分支名（key 为 primaryWorkspace.workspace.id；null 表示非 Git 或不可读取）。 */
  branches: Record<string, string | null>;
  error?: string;
};

export type QuickOpenState = {
  shown: boolean;
  loading: boolean;
  query: string;
  /** 文件模式的范围：默认当前工作目录，多 Workspace 项目下可切换整个项目。 */
  scope?: SearchScopeKind;
  files?: ListedFile[];
  truncated?: boolean;
  unreadable?: UnreadablePath[];
  skippedWorkspaces?: SkippedWorkspace[];
  error?: string;
  /** 列出后收到了磁盘事件。 */
  stale?: boolean;
  projectId?: string;
  workspaceId?: string;
  workspaceIds?: string[];
  multiWorkspace?: boolean;
  /** 仅在进入 `#` 项目模式后填充，与文件名模式严格隔离、互不污染。 */
  projects?: QuickOpenProjectsState;
};

export type QuickOpenHost = {
  list: (scope?: SearchScope) => Promise<ListFiles>;
  listProjects?: () => Promise<ProjectView[]>;
  readBranch?: (workspaceId: string) => Promise<string | null>;
};

export function quickOpenMode(query: string): QuickOpenMode {
  if (query.startsWith('>')) return 'command';
  if (query.startsWith('#')) return 'project';
  return 'file';
}

export function quickOpenProjectFilter(query: string): string {
  return query.startsWith('#') ? query.slice(1).trimStart() : '';
}

export function quickOpenCommandFilter(query: string): string {
  return query.startsWith('>') ? query.slice(1).trimStart() : '';
}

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

/** 匹配的文件（纯路径版本）：分数高的在前，同分时文件名短的、路径短的在前，再按遍历顺序。空查询按遍历顺序。 */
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

/** 带来源 Workspace 标注的文件模糊匹配（票 146）：保留每条结果的 `workspaceId` 与 `workspaceLabel`。 */
export function quickOpenFileMatches(
  files: ListedFile[],
  query: string,
  limit = SHOWN,
): Array<ListedFile & { indices: number[] }> {
  if (!query) return files.slice(0, limit).map((file) => ({ ...file, indices: [] }));
  return files
    .flatMap((file) => {
      const match = fuzzyScore(query, file.path);
      return match ? [{ file, ...match }] : [];
    })
    .sort(
      (a, b) =>
        b.score - a.score ||
        nameLength(a.file.path) - nameLength(b.file.path) ||
        a.file.path.length - b.file.path.length,
    )
    .slice(0, limit)
    .map(({ file, indices }) => ({ ...file, indices }));
}

/** 活动项目模糊匹配（`#` 模式）：空筛选保持置顶优先＋最近打开排序，有筛选时优先匹配项目名，再匹配工作目录路径。 */
export function quickOpenProjectMatches(projects: ProjectView[], filter: string, limit = SHOWN): ProjectView[] {
  const active = sortActiveProjects(projects);
  if (!filter) return active.slice(0, limit);
  return active
    .flatMap((item, index) => {
      const nameHit = fuzzyScore(filter, item.project.name);
      const summaryHit = fuzzyScore(filter, projectWorkspaceSummary(item));
      const rootHits = item.workspaces
        .map((w) => fuzzyScore(filter, w.workspace.rootPath)?.score)
        .filter((s): s is number => s !== undefined);
      const pathScore = Math.max(summaryHit?.score ?? -1, ...rootHits);
      const score = nameHit ? nameHit.score + 100 : pathScore >= 0 ? pathScore : undefined;
      return score !== undefined ? [{ item, score, index }] : [];
    })
    .sort((a, b) => b.score - a.score || a.index - b.index)
    .slice(0, limit)
    .map(({ item }) => item);
}

function eventMatchesScope(
  event: FileWatchEvent,
  scope: SearchScopeKind,
  context: { workspaceId?: string; workspaceIds?: string[] },
): boolean {
  if (scope === 'wholeProject') {
    if (context.workspaceIds && context.workspaceIds.length > 0) {
      return context.workspaceIds.includes(event.workspaceId);
    }
    return event.workspaceId === context.workspaceId;
  }
  return event.workspaceId === context.workspaceId;
}

/** 快速打开：文件名模式与 `#` 项目模式严格隔离；每次显示重新拉取清单，支持范围切换，分支名异步非阻塞补全。 */
export function followQuickOpen(host: QuickOpenHost, render: (state: QuickOpenState) => void) {
  let state: QuickOpenState = { shown: false, loading: false, query: '' };
  let epoch = 0;
  let fileSeq = 0;
  let projectSeq = 0;
  let filesRequested = false;
  let projectsRequested = false;

  const update = (change: Partial<QuickOpenState>) => {
    state = { ...state, ...change };
    render(state);
  };

  const loadFiles = async () => {
    filesRequested = true;
    const myEpoch = epoch;
    const mySeq = ++fileSeq;
    const scope = buildSearchScope(state.scope ?? 'currentWorkspace', state);
    update({ loading: true, stale: undefined, error: undefined });
    const result = await listed(host, scope);
    if (myEpoch !== epoch || mySeq !== fileSeq || !state.shown) return;
    update({ ...result, loading: false });
  };

  const loadBranches = (myEpoch: number, mySeq: number, active: ProjectView[]) => {
    const readBranch = host.readBranch;
    if (!readBranch) return;
    const seen = new Set<string>();
    for (const item of active) {
      const primary = primaryWorkspace(item);
      if (primary?.directory.state !== 'available') continue;
      const wsId = primary.workspace.id;
      if (seen.has(wsId)) continue;
      seen.add(wsId);
      void readBranch(wsId).then(
        (branch) => {
          if (myEpoch !== epoch || mySeq !== projectSeq || !state.shown || !state.projects) return;
          update({
            projects: {
              ...state.projects,
              branches: { ...state.projects.branches, [wsId]: branch },
            },
          });
        },
        () => {
          if (myEpoch !== epoch || mySeq !== projectSeq || !state.shown || !state.projects) return;
          update({
            projects: {
              ...state.projects,
              branches: { ...state.projects.branches, [wsId]: null },
            },
          });
        },
      );
    }
  };

  const loadProjects = async () => {
    projectsRequested = true;
    const myEpoch = epoch;
    const mySeq = ++projectSeq;
    if (!host.listProjects) {
      update({ projects: { loading: false, items: [], branches: {} } });
      return;
    }
    update({ projects: { loading: true, branches: {} } });
    try {
      const all = await host.listProjects();
      if (myEpoch !== epoch || mySeq !== projectSeq || !state.shown) return;
      const active = sortActiveProjects(all);
      update({ projects: { loading: false, items: active, branches: {} } });
      loadBranches(myEpoch, mySeq, active);
    } catch (error) {
      if (myEpoch !== epoch || mySeq !== projectSeq || !state.shown) return;
      update({ projects: { loading: false, items: [], branches: {}, error: `无法列出项目：${String(error)}` } });
    }
  };

  const close = () => {
    fileSeq += 1;
    projectSeq += 1;
    filesRequested = false;
    projectsRequested = false;
    update({ shown: false, loading: false });
  };

  const resetContext = (context: SearchContext) => {
    epoch += 1;
    fileSeq += 1;
    projectSeq += 1;
    filesRequested = false;
    projectsRequested = false;
    state = {
      shown: false,
      loading: false,
      query: '',
      ...context,
      files: undefined,
      error: undefined,
      stale: undefined,
    };
    render(state);
  };

  render(state);
  return {
    attach: (workspaceId: string | undefined) => resetContext({ workspaceId }),
    attachProject: (project: ProjectView | null | undefined) => resetContext(projectSearchContext(project)),
    setScope: async (scope: SearchScopeKind) => {
      if ((state.scope ?? 'currentWorkspace') === scope) return;
      update({ scope });
      if (state.shown && quickOpenMode(state.query) === 'file') {
        await loadFiles();
      }
    },
    show: async (initialQuery = '') => {
      filesRequested = false;
      projectsRequested = false;
      const mode = quickOpenMode(initialQuery);
      if (mode === 'command') {
        fileSeq += 1;
        projectSeq += 1;
        const reset: Partial<QuickOpenState> = {
          shown: true,
          loading: false,
          query: initialQuery,
          files: undefined,
          truncated: undefined,
          unreadable: undefined,
          skippedWorkspaces: undefined,
          stale: undefined,
          error: undefined,
        };
        if (state.projects !== undefined) reset.projects = undefined;
        update(reset);
        return;
      }
      if (mode === 'project') {
        fileSeq += 1;
        update({
          shown: true,
          loading: false,
          query: initialQuery,
          files: undefined,
          truncated: undefined,
          unreadable: undefined,
          skippedWorkspaces: undefined,
          stale: undefined,
          error: undefined,
        });
        await loadProjects();
        return;
      }
      projectSeq += 1;
      const reset: Partial<QuickOpenState> = {
        shown: true,
        loading: true,
        query: initialQuery,
        stale: undefined,
        error: undefined,
      };
      if (state.projects !== undefined) reset.projects = undefined;
      update(reset);
      await loadFiles();
    },
    hide: close,
    /** 对话中的按键：Esc 关闭。 */
    key: (key: string) => {
      if (key === 'Escape') close();
    },
    setQuery: (query: string) => {
      update({ query });
      if (!state.shown) return;
      const mode = quickOpenMode(query);
      if (mode === 'project') {
        if (!projectsRequested) void loadProjects();
      } else if (mode === 'file') {
        if (!filesRequested) void loadFiles();
      }
    },
    fileEvent: (event: FileWatchEvent) => {
      if (state.files && eventMatchesScope(event, state.scope ?? 'currentWorkspace', state)) {
        update({ stale: true });
      }
    },
  };
}

async function listed(
  host: { list: (scope?: SearchScope) => Promise<ListFiles> },
  scope: SearchScope | undefined,
): Promise<Partial<QuickOpenState>> {
  try {
    const outcome = await host.list(scope);
    if (outcome.outcome === 'notListed') {
      return { files: [], skippedWorkspaces: [], error: `没有列出文件：${refusalText(outcome.reason)}` };
    }
    return {
      files: outcome.files,
      truncated: outcome.truncated,
      unreadable: outcome.unreadable,
      skippedWorkspaces: outcome.skippedWorkspaces,
    };
  } catch (error) {
    return { files: [], skippedWorkspaces: [], error: `无法列出文件：${String(error)}` };
  }
}

const unreadableText = (items: UnreadablePath[], showWorkspace = false) =>
  `读不到：${items
    .map((u) => {
      const prefix = showWorkspace && u.workspaceLabel ? `[${u.workspaceLabel}] ` : '';
      return `${prefix}${u.path}（${fileProblemText(u.problem)}）`;
    })
    .join('、')}`;

const skippedWorkspacesText = (items: SkippedWorkspace[]) =>
  `已跳过不可用工作目录：${items.map((w) => `${w.workspaceLabel}（${problemText(w.problem)}）`).join('、')}`;

const distinctWorkspaceCount = (items: ReadonlyArray<{ workspaceId: string }>) =>
  new Set(items.map((item) => item.workspaceId).filter(Boolean)).size;

export type QuickOpenFileItem = {
  key: string;
  workspaceId: string;
  workspaceLabel: string;
  showWorkspace: boolean;
  path: string;
  name: string;
  folder: string;
  indices: number[];
};

export function quickOpenView(
  state: QuickOpenState,
  currentProjectId?: string,
): {
  mode: QuickOpenMode;
  scope: SearchScopeKind;
  canToggleScope: boolean;
  items: QuickOpenFileItem[];
  projects: ProjectRowView[];
  status: string;
  error?: string;
} {
  const mode = quickOpenMode(state.query);
  const scope = state.scope ?? 'currentWorkspace';
  const canToggleScope = !!state.multiWorkspace && !!state.projectId;
  if (mode === 'command') {
    return {
      mode,
      scope,
      canToggleScope,
      items: [],
      projects: [],
      status: '输入中文或英文关键词筛选工作台命令（↑↓ 选择，回车执行，Esc 关闭）',
    };
  }
  if (mode === 'project') {
    const bucket = state.projects;
    const allActive = sortActiveProjects(bucket?.items ?? []);
    const matched = quickOpenProjectMatches(allActive, quickOpenProjectFilter(state.query));
    const projects = matched.map((item) => {
      const primary = primaryWorkspace(item);
      const branch = primary ? bucket?.branches[primary.workspace.id] : undefined;
      return projectRowView(item, currentProjectId, branch);
    });
    const status = bucket?.loading
      ? '正在读取活动项目…'
      : `列出 ${allActive.length} 个活动项目（置顶优先，按最近打开排序；选择后切换项目）`;
    return {
      mode,
      scope,
      canToggleScope,
      items: [],
      projects,
      status,
      ...(bucket?.error ? { error: bucket.error } : {}),
    };
  }
  const files = state.files ?? [];
  const showWorkspace = !!state.multiWorkspace || distinctWorkspaceCount(files) > 1;
  const items: QuickOpenFileItem[] = quickOpenFileMatches(files, state.query).map((file) => ({
    key: `${file.workspaceId}:${file.path}`,
    workspaceId: file.workspaceId,
    workspaceLabel: file.workspaceLabel,
    showWorkspace,
    path: file.path,
    name: file.path.slice(file.path.lastIndexOf('/') + 1),
    folder: file.path.includes('/') ? file.path.slice(0, file.path.lastIndexOf('/')) : '',
    indices: file.indices,
  }));
  const view = {
    mode,
    scope,
    canToggleScope,
    items,
    projects: [],
    status: state.loading ? '正在列出文件…' : quickOpenStatus(state, showWorkspace),
  };
  return state.error ? { ...view, error: state.error } : view;
}

function quickOpenStatus(state: QuickOpenState, showWorkspace: boolean): string {
  const files = state.files ?? [];
  const parts = [`列出 ${files.length} 个文件（遵守忽略规则，不含 .git、node_modules）`];
  if (state.truncated) parts.push(`只列出前 ${files.length} 个`);
  if (state.skippedWorkspaces?.length) parts.push(skippedWorkspacesText(state.skippedWorkspaces));
  if (state.unreadable?.length) parts.push(unreadableText(state.unreadable, showWorkspace));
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
  /** 搜索范围（票 146）：默认当前工作目录，多 Workspace 项目下可切换整个项目。 */
  scope?: SearchScopeKind;
};

export type SearchState = {
  running: boolean;
  outcome?: SearchOutcome;
  error?: string;
  /** 搜索后收到的磁盘事件数。 */
  stale?: number;
  projectId?: string;
  workspaceId?: string;
  workspaceIds?: string[];
  multiWorkspace?: boolean;
  lastScope?: SearchScopeKind;
};

const globList = (text: string) => text.split(/[,\s]+/).filter(Boolean);

export function toQuery(form: SearchForm, scope?: SearchScope): SearchQuery {
  return {
    ...(scope ? { scope } : {}),
    text: form.text,
    caseSensitive: form.caseSensitive,
    wholeWord: form.wholeWord,
    regex: form.regex,
    include: globList(form.include),
    exclude: globList(form.exclude),
    includeIgnored: form.includeIgnored,
  };
}

/** 全局搜索：每次由宿主重新遍历；支持当前工作目录／整个项目范围切换，搜索后的磁盘事件只标出结果可能已过期。 */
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
  const resetContext = (context: SearchContext) => {
    epoch += 1;
    seq += 1;
    update({ running: false, ...context });
  };
  render(state);
  return {
    attach: (workspaceId: string | undefined) => resetContext({ workspaceId }),
    attachProject: (project: ProjectView | null | undefined) => resetContext(projectSearchContext(project)),
    run: async (form: SearchForm) => {
      if (!form.text) return;
      const myEpoch = epoch;
      const mySeq = ++seq;
      const scopeKind = form.scope ?? 'currentWorkspace';
      const scope = buildSearchScope(scopeKind, state);
      const snapshot: SearchContext = {
        ...(state.projectId !== undefined ? { projectId: state.projectId } : {}),
        ...(state.workspaceId !== undefined ? { workspaceId: state.workspaceId } : {}),
        ...(state.workspaceIds !== undefined ? { workspaceIds: state.workspaceIds } : {}),
        ...(state.multiWorkspace !== undefined ? { multiWorkspace: state.multiWorkspace } : {}),
      };
      update({ ...state, running: true, error: undefined });
      try {
        const outcome = await host.search(toQuery(form, scope));
        if (myEpoch !== epoch || mySeq !== seq) return;
        update({ running: false, ...snapshot, lastScope: scopeKind, outcome });
      } catch (error) {
        if (myEpoch !== epoch || mySeq !== seq) return;
        update({ running: false, ...snapshot, lastScope: scopeKind, error: `无法搜索：${String(error)}` });
      }
    },
    fileEvent: (event: FileWatchEvent) => {
      if (state.outcome && eventMatchesScope(event, state.lastScope ?? 'currentWorkspace', state)) {
        update({ ...state, stale: (state.stale ?? 0) + 1 });
      }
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
export type MatchGroup = {
  key: string;
  workspaceId: string;
  workspaceLabel: string;
  showWorkspace: boolean;
  path: string;
  count: string;
  version: FileVersion;
  matches: MatchRow[];
};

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

/** 搜索范围与没有搜索的部分（含诚实跳过的不可用工作目录）。 */
function summary(stats: SearchStats, files: number, showWorkspace: boolean): string[] {
  const lines = [`搜索了 ${stats.searched} 个文件，${stats.matches} 处匹配${files ? `，在 ${files} 个文件中` : ''}`];
  if (stats.limit) lines.push(`已达到上限（${LIMIT[stats.limit]}），结果不完整`);
  if (stats.skippedWorkspaces.length) lines.push(skippedWorkspacesText(stats.skippedWorkspaces));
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
  if (stats.unreadable.length) lines.push(unreadableText(stats.unreadable, showWorkspace));
  return lines;
}

function groupOf(
  file: Extract<SearchOutcome, { outcome: 'searched' }>['files'][number],
  showWorkspace: boolean,
): MatchGroup {
  const prefix = showWorkspace ? `${file.workspaceId}:` : '';
  return {
    key: `${file.workspaceId}:${file.path}`,
    workspaceId: file.workspaceId,
    workspaceLabel: file.workspaceLabel,
    showWorkspace,
    path: file.path,
    count: `${file.matches.length} 处`,
    version: file.version,
    matches: file.matches.map((m) => ({
      key: `${prefix}${file.path}:${m.line}:${m.column}`,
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
  const showWorkspace =
    !!state.multiWorkspace ||
    state.lastScope === 'wholeProject' ||
    distinctWorkspaceCount(outcome.files) > 1 ||
    distinctWorkspaceCount(outcome.stats.unreadable) > 1;
  const view = {
    summary: summary(outcome.stats, outcome.files.length, showWorkspace),
    groups: outcome.files.map((file) => groupOf(file, showWorkspace)),
  };
  if (!stale) return view;
  return {
    ...view,
    stale: `搜索后磁盘有 ${stale} 次变化，结果可能已过期；可重新搜索。打开结果时按当时的文件重新核对。`,
  };
}

export type QuickOpenShortcut = 'file' | 'command';

export type ShortcutKeyEvent = {
  metaKey: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  ctrlKey?: boolean;
  isComposing?: boolean;
  key: string;
};

/** 统一快捷键判定（唯一来源）：⌘P 打开文件快速打开，⌘⇧P 打开工作台命令模式；忽略组合键与 IME 输入法组合态。 */
export function quickOpenShortcut(event: ShortcutKeyEvent): QuickOpenShortcut | undefined {
  if (event.isComposing || !event.metaKey || event.altKey || event.ctrlKey) return undefined;
  if (event.key.toLowerCase() !== 'p') return undefined;
  return event.shiftKey ? 'command' : 'file';
}

/** ⌘P：打开快速打开（文件模式），严格排除 ⌘⇧P 与其他修饰键。 */
export function isQuickOpenKey(event: ShortcutKeyEvent): boolean {
  return quickOpenShortcut(event) === 'file';
}

/** ⌘⇧P：打开快速打开（工作台命令模式 `>`）。 */
export function isCommandPaletteKey(event: ShortcutKeyEvent): boolean {
  return quickOpenShortcut(event) === 'command';
}

/** QuickOpen 自身对话框的标记属性，用于区分其他阻塞模态框。 */
export const QUICK_OPEN_DIALOG_ATTR = 'data-quick-open-dialog';

const BLOCKING_MODAL_SELECTOR = `[aria-modal="true"]:not([${QUICK_OPEN_DIALOG_ATTR}="true"]), dialog[open]:not([${QUICK_OPEN_DIALOG_ATTR}="true"])`;

/** 检测页面此刻是否存在除 QuickOpen 之外的阻塞模态框（如退出确认、主机门控、克隆仓库等）。 */
export function hasBlockingModalDialog(
  root: { querySelector: (selector: string) => unknown } | null | undefined,
): boolean {
  if (!root) return false;
  return Boolean(root.querySelector(BLOCKING_MODAL_SELECTOR));
}

/** 文件面板与主工作台共用的唯一快捷键分发入口；存在其他阻塞模态框时不抢占。 */
export function dispatchQuickOpenShortcut(
  event: ShortcutKeyEvent & { preventDefault: () => void },
  options: {
    blocked?: boolean;
    open: (initialQuery: '' | '>') => void;
  },
): QuickOpenShortcut | undefined {
  if (options.blocked) return undefined;
  const shortcut = quickOpenShortcut(event);
  if (!shortcut) return undefined;
  event.preventDefault();
  options.open(shortcut === 'command' ? '>' : '');
  return shortcut;
}
