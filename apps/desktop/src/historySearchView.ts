// 历史全文检索纯视图与请求控制器（票 153；票 19 Q19、D1／D3 确认默认）。
// 全部范围解析、类型展开、短词回退提示、摘录高亮切片与竞态保护集中于此，组件只负责呈现与交互。
import type {
  HistoryEntityKind,
  HistorySearchHit,
  HistorySearchQuery,
  HistorySearchResult,
  HistorySnippetRange,
} from '@durio/protocol';

export type HistorySearchScope = 'currentProject' | 'allProjects';

/** 界面筛选芯片：4 类直观入口，「验证结论」合并展开为 3 种 Verification 实体类型。 */
export type HistoryFilterChip = 'projectTitle' | 'turnInput' | 'runOutput' | 'verification';

export type FilterChipOption = {
  id: HistoryFilterChip;
  label: string;
};

/** 票 150 D1 确认默认：1–2 字短词回退时向用户诚实披露扫描模式。 */
export const SHORT_QUERY_NOTICE = '1–2 字短词使用子串扫描，输入 ≥ 3 字启用 FTS5 全文索引';

export const FILTER_CHIPS: readonly FilterChipOption[] = [
  { id: 'projectTitle', label: '项目名' },
  { id: 'turnInput', label: '用户输入' },
  { id: 'runOutput', label: '模型回复' },
  { id: 'verification', label: '验证结论' },
];

export const ENTITY_KIND_LABELS: Record<HistoryEntityKind, string> = {
  projectTitle: '项目名',
  turnInput: '用户输入',
  runOutput: '模型回复',
  verificationCheck: '验证检查',
  verificationConfirmation: '人工确认',
  verificationGap: '带缺口结束',
};

const CHIP_KINDS: Record<HistoryFilterChip, readonly HistoryEntityKind[]> = {
  projectTitle: ['projectTitle'],
  turnInput: ['turnInput'],
  runOutput: ['runOutput'],
  verification: ['verificationCheck', 'verificationConfirmation', 'verificationGap'],
};

export type HistorySearchState = {
  query: string;
  scope: HistorySearchScope;
  selectedChips: HistoryFilterChip[];
  loading: boolean;
  result?: HistorySearchResult;
  error?: string;
};

export function initialHistorySearchState(hasCurrentProject: boolean): HistorySearchState {
  return {
    query: '',
    scope: hasCurrentProject ? 'currentProject' : 'allProjects',
    selectedChips: [],
    loading: false,
  };
}

/** 当前无活动项目时始终回退到「全部项目」，确保无项目打开时也能全局搜索（D3）。 */
export function effectiveScope(scope: HistorySearchScope, currentProjectId?: string): HistorySearchScope {
  if (!currentProjectId) return 'allProjects';
  return scope;
}

/** 将界面选中的筛选芯片展开为宿主协议的 `HistoryEntityKind[]`；未选芯片时返回 undefined（不限类型）。 */
export function expandEntityKinds(chips: readonly HistoryFilterChip[]): HistoryEntityKind[] | undefined {
  if (chips.length === 0) return undefined;
  const kinds: HistoryEntityKind[] = [];
  for (const chip of chips) {
    for (const kind of CHIP_KINDS[chip]) {
      if (!kinds.includes(kind)) kinds.push(kind);
    }
  }
  return kinds;
}

/** 切换某个类型筛选芯片；再次点击取消选中。 */
export function toggleFilterChip(selected: readonly HistoryFilterChip[], chip: HistoryFilterChip): HistoryFilterChip[] {
  return selected.includes(chip) ? selected.filter((item) => item !== chip) : [...selected, chip];
}

/** 构造发往宿主 `search_history` 命令的请求对象。 */
export function buildHistorySearchQuery(
  state: Pick<HistorySearchState, 'query' | 'scope' | 'selectedChips'>,
  currentProjectId?: string,
): HistorySearchQuery {
  const scope = effectiveScope(state.scope, currentProjectId);
  const query: HistorySearchQuery = { query: state.query.trim() };
  if (scope === 'currentProject' && currentProjectId) {
    query.projectId = currentProjectId;
  }
  const entityKinds = expandEntityKinds(state.selectedChips);
  if (entityKinds) {
    query.entityKinds = entityKinds;
  }
  return query;
}

/** 根据宿主返回的实际检索模式返回诚实披露提示（仅短词回退时提示）。 */
export function describeSearchMode(result: HistorySearchResult | undefined): string | undefined {
  if (!result?.query) return undefined;
  if (result.mode === 'shortQueryFallback') return SHORT_QUERY_NOTICE;
  return undefined;
}

/** 汇总本次检索的结果计数与截断说明。 */
export function describeResultSummary(result: HistorySearchResult | undefined): string | undefined {
  if (!result?.query) return undefined;
  if (result.hits.length === 0) {
    return `未找到包含「${result.query}」的历史记录`;
  }
  const modeLabel = result.mode === 'shortQueryFallback' ? '短词子串扫描' : 'FTS5 全文索引';
  const suffix = result.truncated ? '（已达单次展示上限，可加长关键词或限定项目缩小范围）' : '';
  return `共命中 ${result.hits.length} 条（${modeLabel}）${suffix}`;
}

export type HitSourceView = {
  kindLabel: string;
  projectName: string;
  projectArchived: boolean;
  workspaceLabel?: string;
  workspaceRemoved: boolean;
  actionLabel: string;
};

/** 投影一条命中的来源标注与跳转按钮文案。 */
export function describeHitSource(hit: HistorySearchHit, currentProjectId?: string): HitSourceView {
  let actionLabel = '在工作台查看';
  if (hit.projectArchived) {
    actionLabel = '恢复并查看项目';
  } else if (hit.projectId !== currentProjectId) {
    actionLabel = '切换并查看';
  }
  return {
    kindLabel: ENTITY_KIND_LABELS[hit.entityKind],
    projectName: hit.projectName,
    projectArchived: hit.projectArchived,
    workspaceLabel: hit.workspaceLabel ?? undefined,
    workspaceRemoved: hit.workspaceRemoved,
    actionLabel,
  };
}

export type SnippetSegment = {
  start: number;
  text: string;
  highlight: boolean;
};

/** 按宿主返回的 UTF-16 命中区间将摘录拆分为普通文本与高亮片段，对越界或重叠区间做防御性归一。 */
export function splitSnippetSegments(snippet: string, matches: readonly HistorySnippetRange[]): SnippetSegment[] {
  if (!snippet) return [];
  if (matches.length === 0) return [{ start: 0, text: snippet, highlight: false }];

  const len = snippet.length;
  const normalized = matches
    .map((range) => ({
      start: Math.max(0, Math.min(len, range.start)),
      end: Math.max(0, Math.min(len, range.end)),
    }))
    .filter((range) => range.end > range.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  if (normalized.length === 0) return [{ start: 0, text: snippet, highlight: false }];

  const merged: Array<{ start: number; end: number }> = [];
  for (const range of normalized) {
    const prev = merged[merged.length - 1];
    if (prev && range.start <= prev.end) {
      prev.end = Math.max(prev.end, range.end);
    } else {
      merged.push({ ...range });
    }
  }

  const segments: SnippetSegment[] = [];
  let cursor = 0;
  for (const range of merged) {
    if (range.start > cursor) {
      segments.push({ start: cursor, text: snippet.slice(cursor, range.start), highlight: false });
    }
    segments.push({ start: range.start, text: snippet.slice(range.start, range.end), highlight: true });
    cursor = range.end;
  }
  if (cursor < len) {
    segments.push({ start: cursor, text: snippet.slice(cursor), highlight: false });
  }
  return segments;
}

export function formatHitTimestamp(recordedAt: number): string {
  if (!Number.isFinite(recordedAt) || recordedAt <= 0) return '';
  const date = new Date(recordedAt);
  if (Number.isNaN(date.getTime())) return '';
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export type HistorySearchHost = {
  search: (query: HistorySearchQuery) => Promise<HistorySearchResult>;
};

export type HistorySearchController = {
  open: () => void;
  setQuery: (query: string) => void;
  setScope: (scope: HistorySearchScope) => void;
  toggleChip: (chip: HistoryFilterChip) => void;
  clearChips: () => void;
  setCurrentProject: (projectId?: string) => void;
  submitNow: () => void;
  close: () => void;
};

export type HistorySearchTimer = {
  schedule: (fn: () => void, ms: number) => unknown;
  cancel: (handle: unknown) => void;
};

const DEFAULT_TIMER: HistorySearchTimer = {
  schedule: (fn, ms) => setTimeout(fn, ms),
  cancel: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/**
 * 历史搜索控制器：
 * - 对输入防抖（默认 180 ms），切换范围／筛选芯片／回车立即触发；
 * - 每次触发递增请求序号，仅采纳最新一次请求的返回或错误，杜绝慢响应覆盖新结果；
 * - 输入清空时立即取消待发计时器、作废在途请求并清空结果与错误。
 */
export function createHistorySearchController(
  host: HistorySearchHost,
  onChange: (state: HistorySearchState) => void,
  options: { currentProjectId?: string; debounceMs?: number; timer?: HistorySearchTimer } = {},
): HistorySearchController {
  const debounceMs = options.debounceMs ?? 180;
  const timer = options.timer ?? DEFAULT_TIMER;
  let currentProjectId = options.currentProjectId;
  let state = initialHistorySearchState(Boolean(currentProjectId));
  let seq = 0;
  let pendingTimer: unknown;
  let closed = false;

  const publish = (next: HistorySearchState) => {
    state = next;
    if (!closed) onChange(state);
  };

  const cancelPending = () => {
    if (pendingTimer !== undefined) {
      timer.cancel(pendingTimer);
      pendingTimer = undefined;
    }
  };

  const execute = () => {
    cancelPending();
    const request = buildHistorySearchQuery(state, currentProjectId);
    if (!request.query) {
      seq += 1;
      publish({ ...state, loading: false, result: undefined, error: undefined });
      return;
    }
    const mySeq = ++seq;
    publish({ ...state, loading: true, error: undefined });
    void host.search(request).then(
      (result) => {
        if (closed || mySeq !== seq) return;
        publish({ ...state, loading: false, result, error: undefined });
      },
      (error: unknown) => {
        if (closed || mySeq !== seq) return;
        publish({ ...state, loading: false, result: undefined, error: String(error) });
      },
    );
  };

  const scheduleOrClear = () => {
    cancelPending();
    if (!state.query.trim()) {
      seq += 1;
      publish({ ...state, loading: false, result: undefined, error: undefined });
      return;
    }
    if (debounceMs <= 0) {
      execute();
      return;
    }
    pendingTimer = timer.schedule(() => {
      pendingTimer = undefined;
      execute();
    }, debounceMs);
  };

  return {
    open() {
      closed = false;
      if (state.loading) {
        publish({ ...state, loading: false });
      }
    },
    setQuery(query: string) {
      if (closed) return;
      publish({ ...state, query });
      scheduleOrClear();
    },
    setScope(scope: HistorySearchScope) {
      if (closed) return;
      const resolved = effectiveScope(scope, currentProjectId);
      if (state.scope === resolved) return;
      publish({ ...state, scope: resolved });
      if (state.query.trim()) execute();
    },
    toggleChip(chip: HistoryFilterChip) {
      if (closed) return;
      publish({ ...state, selectedChips: toggleFilterChip(state.selectedChips, chip) });
      if (state.query.trim()) execute();
    },
    clearChips() {
      if (closed || state.selectedChips.length === 0) return;
      publish({ ...state, selectedChips: [] });
      if (state.query.trim()) execute();
    },
    setCurrentProject(projectId?: string) {
      if (currentProjectId === projectId) return;
      const hadProject = Boolean(currentProjectId);
      currentProjectId = projectId;
      const nextScope = !projectId
        ? 'allProjects'
        : !hadProject && state.scope === 'allProjects'
          ? state.scope
          : state.scope;
      const scopeChanged = nextScope !== state.scope;
      if (scopeChanged) {
        publish({ ...state, scope: nextScope });
      }
      if (!closed && state.query.trim() && (state.scope === 'currentProject' || scopeChanged)) {
        execute();
      }
    },
    submitNow() {
      if (closed) return;
      execute();
    },
    close() {
      closed = true;
      seq += 1;
      cancelPending();
    },
  };
}
