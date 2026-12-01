// 全局替换、两段式手动代码检查点与撤销替换（票 157）纯状态机与视图投影。
// - 预览与执行共用 Rust 同源匹配器（含正则捕获组与未保存脏缓冲实时文本）；
// - 脏缓冲双轨：在编辑器内存中以单次 Monaco 原子撤销事务替换，保持未保存、绝不写盘也不产生磁盘检查点；
// - 磁盘文件经宿主两段式检查点写盘，写盘后刷新干净打开标签，busy 项默认跳过并提供二次确认仅放行子集；
// - 撤销替换默认整批暂缓、提供「仅恢复干净项」，若含脏缓冲替换则明确提示切回标签按 ⌘Z 撤销。
import type {
  ApplyReplaceOutcome,
  ApplyReplaceRequest,
  DirtyBufferInput,
  DirtyBufferReplacedItem,
  FileVersion,
  FileWatchEvent,
  ProjectView,
  ReplaceAppliedItem,
  ReplaceBusyTarget,
  ReplaceFailedItem,
  ReplaceFilePreview,
  ReplaceFileTarget,
  ReplaceMatchPreview,
  ReplaceOperationSummary,
  ReplacePreviewOutcome,
  ReplacePreviewRequest,
  ReplaceRestoredItem,
  ReplaceSkipReason,
  ReplaceSkippedItem,
  ReplaceUndoConflict,
  ReplaceUndoConflictReason,
  ReplaceUndoMode,
  ReplaceUndoRefusal,
  ReplaceUndoStatus,
  SearchQuery,
  SearchStats,
  UndoReplaceOutcome,
  UndoReplaceRequest,
} from '@durio/protocol';
import { fileProblemText, isDirty, refusalText, type EditorState, type Snapshot } from './editorView.ts';
import type { ApplyBufferEditsResult, ReplaceBufferEdit } from './monacoBinding.ts';
import {
  buildSearchScope,
  projectSearchContext,
  toQuery,
  type SearchContext,
  type SearchForm,
  type SearchScopeKind,
} from './searchView.ts';
import { problemText } from './workspaceView.ts';

export type ReplaceForm = SearchForm & {
  replacement: string;
};

export type ReplaceHost = {
  previewReplace: (request: ReplacePreviewRequest) => Promise<ReplacePreviewOutcome>;
  applyReplace: (request: ApplyReplaceRequest) => Promise<ApplyReplaceOutcome>;
  undoReplace: (request: UndoReplaceRequest) => Promise<UndoReplaceOutcome>;
  recentReplaceOperations: (projectId: string, limit?: number) => Promise<ReplaceOperationSummary[]>;
};

export type ReplaceEditorPort = {
  /** 读取当前项目的未保存脏缓冲实时快照（供同源预览扫描未保存内容）。 */
  dirtyBuffers: () => DirtyBufferInput[];
  /** 在编辑器内存中以单次 Monaco 原子撤销事务替换脏缓冲选中匹配。 */
  applyBufferEdits: (
    target: string,
    generation: number,
    revision: number,
    edits: ReadonlyArray<ReplaceBufferEdit>,
  ) => ApplyBufferEditsResult;
  /** 磁盘替换或撤销写盘后刷新干净的已打开标签；刷新窗口变脏时保留内存并标出冲突。 */
  refreshReplaced: (
    targets: ReadonlyArray<{ target: string; version?: FileVersion }>,
  ) => Promise<{ refreshed: string[]; conflicted: string[] }>;
};

export type PendingBusyConfirmation = {
  projectId: string;
  query: SearchQuery;
  replacement: string;
  scopeLimited: boolean;
  items: Array<{
    workspaceId: string;
    path: string;
    expectedVersion: FileVersion;
    matchIndices: number[] | null;
    detail: string;
    selected: boolean;
  }>;
};

export type LastReplaceReport = {
  operationId: string | null;
  canUndo: boolean;
  applied: ReplaceAppliedItem[];
  skipped: ReplaceSkippedItem[];
  failed: ReplaceFailedItem[];
  dirtyBuffers: DirtyBufferReplacedItem[];
  dirtySkipped: Array<{ workspaceId: string; path: string; detail: string }>;
  refreshedConflictPaths: string[];
  persistenceError: string | null;
};

export type LastUndoReport = {
  operationId: string;
  status: ReplaceUndoStatus | 'refused';
  detail?: string;
  restored: ReplaceRestoredItem[];
  alreadyRestored: ReplaceRestoredItem[];
  conflicts: ReplaceUndoConflict[];
  cleanRemaining: number;
  dirtyBufferReminders: DirtyBufferReplacedItem[];
  refreshedConflictPaths: string[];
  persistenceError: string | null;
};

export type ReplaceState = {
  previewing: boolean;
  /** 替换／撤销成功后在后台静默刷新预览，保留 notice 与报告不闪烁。 */
  refreshingPreview: boolean;
  applying: boolean;
  undoing: boolean;
  projectId?: string;
  workspaceId?: string;
  workspaceIds?: string[];
  multiWorkspace?: boolean;
  lastScope?: SearchScopeKind;
  lastQuery?: SearchQuery;
  lastReplacement?: string;
  preview?: ReplacePreviewOutcome;
  error?: string;
  stale?: number;
  notice?: { tone: 'ok' | 'active' | 'err'; text: string };
  lastReport?: LastReplaceReport;
  pendingBusy?: PendingBusyConfirmation;
  lastUndo?: LastUndoReport;
  recent: ReplaceOperationSummary[];
};

function stringListEqual(a: ReadonlyArray<string>, b: ReadonlyArray<string>): boolean {
  return a.length === b.length && a.every((value, idx) => value === b[idx]);
}

function scopeEqual(a: SearchQuery['scope'], b: SearchQuery['scope']): boolean {
  if (a === b) return true;
  if (!a || !b || a.kind !== b.kind) return false;
  if (a.kind === 'currentWorkspace' && b.kind === 'currentWorkspace') {
    return a.workspaceId === b.workspaceId;
  }
  if (a.kind === 'wholeProject' && b.kind === 'wholeProject') {
    return a.projectId === b.projectId;
  }
  return false;
}

const FORM_DIVERGED_HINT = '搜索或替换条件已修改，请先点击「预览替换」更新结果后再执行替换。';

/** 检查当前表单输入是否与已展示的替换预览同源，避免修改表单未重新预览时误执行旧预览。 */
export function isFormSyncedWithPreview(form: ReplaceForm, state: ReplaceState): boolean {
  if (state.lastQuery === undefined || state.lastReplacement === undefined) return false;
  const effectiveScope: SearchScopeKind = state.multiWorkspace
    ? (form.scope ?? 'currentWorkspace')
    : 'currentWorkspace';
  const candidate = toQuery(form, buildSearchScope(effectiveScope, state));
  const last = state.lastQuery;
  return (
    candidate.text === last.text &&
    candidate.caseSensitive === last.caseSensitive &&
    candidate.wholeWord === last.wholeWord &&
    candidate.regex === last.regex &&
    candidate.includeIgnored === last.includeIgnored &&
    stringListEqual(candidate.include, last.include) &&
    stringListEqual(candidate.exclude, last.exclude) &&
    scopeEqual(candidate.scope, last.scope) &&
    form.replacement === state.lastReplacement
  );
}

/** 从编辑器状态与 MonacoBinding 收集当前项目内全部可编辑的未保存脏缓冲快照。 */
export function collectDirtyBuffers(
  editorState: EditorState,
  snapshot: (key: string) => Snapshot,
  allowedWorkspaces?: ReadonlySet<string>,
): DirtyBufferInput[] {
  const result: DirtyBufferInput[] = [];
  for (const tab of editorState.tabs) {
    if (!isDirty(tab)) continue;
    if (!tab.workspaceId || !tab.file.inWorkspace) continue;
    if (allowedWorkspaces && !allowedWorkspaces.has(tab.workspaceId)) continue;
    if (tab.file.content.kind !== 'text' || tab.file.content.readOnly !== null) continue;
    const snap = snapshot(tab.key);
    if (snap.generation !== tab.generation || snap.revision < 0) continue;
    result.push({
      workspaceId: tab.workspaceId,
      path: tab.file.inWorkspace,
      target: tab.file.target,
      text: snap.text,
      base: tab.base,
      revision: snap.revision,
      generation: snap.generation,
    });
  }
  return result;
}

export function skipReasonText(reason: ReplaceSkipReason): string {
  switch (reason.kind) {
    case 'becameDirty':
      return '已变为未保存缓冲，已跳过写盘';
    case 'busy':
      return '活跃执行正在写入此文件，默认已跳过';
    case 'versionChanged':
      return '磁盘文件版本已变化，与预览不一致';
    case 'readOnly':
      return `只读文件（${reason.detail}）`;
    case 'restricted':
      return '受保护禁区路径';
    case 'deleted':
      return '文件已在磁盘删除';
    case 'unreadable':
      return `无法读取（${reason.detail}）`;
    case 'workspaceUnavailable':
      return `工作目录不可用（${reason.detail}）`;
    case 'invalidPath':
      return '无效目标路径或符号链接';
    case 'noMatches':
      return '没有可替换的匹配项';
  }
}

export function undoConflictText(reason: ReplaceUndoConflictReason): string {
  switch (reason.kind) {
    case 'diskModified':
      return '替换后文件已被再次修改';
    case 'dirtyBuffer':
      return '编辑器标签中存在未保存修改（暂缓）';
    case 'workspaceRelocatedDifferentObject':
      return '工作目录已重新定位到不同目录对象（拷贝目录），拒绝写回旧检查点';
    case 'workspaceUnavailable':
      return `工作目录不可用（${reason.detail}）`;
    case 'deleted':
      return '文件已在磁盘删除';
    case 'unreadable':
      return `无法读取或写回（${reason.detail}）`;
    case 'checkpointCorrupted':
      return `检查点数据损坏或缺失（${reason.detail}）`;
    case 'outcomeUnknown':
      return `替换结果未知（${reason.detail}）`;
  }
}

export function undoRefusalText(reason: ReplaceUndoRefusal, detail: string): string {
  switch (reason.kind) {
    case 'notFound':
      return '找不到对应的替换检查点记录';
    case 'checkpointCleared':
      return '该次替换的检查点已按 5 GB / 30 天保留策略清理，无法撤销';
    case 'operationInFlight':
      return '该次替换仍在进行中，暂无法撤销';
    case 'undoInFlight':
      return '该次替换正在撤销中，请稍候';
    case 'storeFailed':
      return detail || `核心库操作失败：${reason.detail}`;
  }
}

function previewProblem(outcome: Exclude<ReplacePreviewOutcome, { outcome: 'previewed' }>): string {
  switch (outcome.outcome) {
    case 'invalidPattern':
      return `搜索模式无效：${outcome.detail}`;
    case 'invalidGlob':
      return `glob「${outcome.glob}」无效：${outcome.detail}`;
    case 'refused':
      return `无法预览替换：${refusalText(outcome.reason)}`;
  }
}

const LIMIT_TEXT: Record<NonNullable<SearchStats['limit']>, string> = {
  matches: '10,000 处匹配',
  files: '2,000 个文件',
  time: '30 秒',
};

function distinctWorkspaceCount(items: ReadonlyArray<{ workspaceId: string }>): number {
  return new Set(items.map((item) => item.workspaceId).filter(Boolean)).size;
}

function previewSummary(stats: SearchStats, files: number, showWorkspace: boolean): string[] {
  const lines = [`扫描了 ${stats.searched} 个文件，${stats.matches} 处匹配${files ? `，在 ${files} 个文件中` : ''}`];
  if (stats.limit) lines.push(`已达到搜索上限（${LIMIT_TEXT[stats.limit]}），结果不完整`);
  if (stats.skippedWorkspaces.length) {
    const names = stats.skippedWorkspaces.map((w) => `${w.workspaceLabel}（${problemText(w.problem)}）`).join('、');
    lines.push(`已跳过不可用工作目录：${names}`);
  }
  const skipped = [
    [stats.binary, '个二进制或无法可靠解码的文件'],
    [stats.tooLarge, '个超过 20 MB 的文件'],
    [stats.links, '个链接（不跟随）'],
  ] as const;
  const parts = skipped.filter(([n]) => n > 0).map(([n, what]) => `${n} ${what}`);
  if (parts.length) lines.push(`未搜索：${parts.join('、')}`);
  if (stats.restricted) {
    lines.push(`${stats.restricted} 个受限文件未检索（链接指向 durio 应用数据区或系统凭证库）`);
  }
  if (stats.unreadable.length) {
    const items = stats.unreadable
      .map((u) => {
        const prefix = showWorkspace && u.workspaceLabel ? `[${u.workspaceLabel}] ` : '';
        return `${prefix}${u.path}（${fileProblemText(u.problem)}）`;
      })
      .join('、');
    lines.push(`读不到：${items}`);
  }
  return lines;
}

export type ReplaceMatchRowView = {
  key: string;
  matchIndex: number;
  line: number;
  column: number;
  length: number;
  where: string;
  before: string;
  text: string;
  after: string;
  replacementPreview: string;
  canReplace: boolean;
  match: ReplaceMatchPreview;
};

export type ReplaceFileGroupView = {
  key: string;
  workspaceId: string;
  workspaceLabel: string;
  showWorkspace: boolean;
  path: string;
  target: string;
  source: ReplaceFilePreview['source'];
  count: string;
  busy: boolean;
  readOnly: boolean;
  canReplace: boolean;
  file: ReplaceFilePreview;
  matches: ReplaceMatchRowView[];
};

export type ReplacePanelProjection = {
  summary: string[];
  groups: ReplaceFileGroupView[];
  problem?: string;
  stale?: string;
  formDiverged: boolean;
  formDivergedHint?: string;
  scopeLimited: boolean;
  scopeLimitReasons: string[];
  totalReplaceableFiles: number;
  totalReplaceableMatches: number;
  replaceAllLabel: string;
  canReplaceAll: boolean;
  undoTarget?: { operationId: string; label: string; dirtyCount: number };
};

function isFileReplaceable(file: ReplaceFilePreview): boolean {
  if (file.matches.length === 0) return false;
  if (file.source === 'dirtyBuffer') return file.revision !== undefined && file.generation !== undefined;
  return file.readOnly === undefined && !file.readOnlyPermission;
}

export function replacePanelView(state: ReplaceState, form?: ReplaceForm): ReplacePanelProjection {
  const undoTarget = resolveUndoTarget(state);
  if (state.error) {
    return {
      summary: [],
      groups: [],
      problem: state.error,
      formDiverged: false,
      scopeLimited: false,
      scopeLimitReasons: [],
      totalReplaceableFiles: 0,
      totalReplaceableMatches: 0,
      replaceAllLabel: '全部替换',
      canReplaceAll: false,
      ...(undoTarget ? { undoTarget } : {}),
    };
  }
  const preview = state.preview;
  if (!preview) {
    return {
      summary: [],
      groups: [],
      formDiverged: false,
      scopeLimited: false,
      scopeLimitReasons: [],
      totalReplaceableFiles: 0,
      totalReplaceableMatches: 0,
      replaceAllLabel: '全部替换',
      canReplaceAll: false,
      ...(undoTarget ? { undoTarget } : {}),
    };
  }
  if (preview.outcome !== 'previewed') {
    return {
      summary: [],
      groups: [],
      problem: previewProblem(preview),
      formDiverged: false,
      scopeLimited: false,
      scopeLimitReasons: [],
      totalReplaceableFiles: 0,
      totalReplaceableMatches: 0,
      replaceAllLabel: '全部替换',
      canReplaceAll: false,
      ...(undoTarget ? { undoTarget } : {}),
    };
  }

  const formDiverged = form !== undefined && !isFormSyncedWithPreview(form, state);
  const showWorkspace =
    !!state.multiWorkspace ||
    state.lastScope === 'wholeProject' ||
    distinctWorkspaceCount(preview.files) > 1 ||
    distinctWorkspaceCount(preview.stats.unreadable) > 1;

  let totalReplaceableFiles = 0;
  let totalReplaceableMatches = 0;

  const groups: ReplaceFileGroupView[] = preview.files.map((file) => {
    const fileReplaceable = isFileReplaceable(file);
    if (fileReplaceable) {
      totalReplaceableFiles += 1;
      totalReplaceableMatches += file.matches.length;
    }
    const canReplace = fileReplaceable && !formDiverged && !state.refreshingPreview;
    return {
      key: `${file.workspaceId}:${file.path}:${file.source}`,
      workspaceId: file.workspaceId,
      workspaceLabel: file.workspaceLabel,
      showWorkspace,
      path: file.path,
      target: file.target,
      source: file.source,
      count: `${file.matches.length} 处`,
      busy: file.busy,
      readOnly: file.readOnly !== undefined || file.readOnlyPermission,
      canReplace,
      file,
      matches: file.matches.map((m) => ({
        key: `${file.workspaceId}:${file.path}:${m.matchIndex}:${m.line}:${m.column}`,
        matchIndex: m.matchIndex,
        line: m.line,
        column: m.column,
        length: m.length,
        where: `${m.line}:${m.column}`,
        before: m.before,
        text: m.text,
        after: m.after,
        replacementPreview: m.replacementPreview,
        canReplace,
        match: m,
      })),
    };
  });

  const replaceAllLabel = preview.scopeLimited
    ? `仅替换当前已预览范围（${totalReplaceableMatches} 处，${totalReplaceableFiles} 个文件）`
    : `全部替换（${totalReplaceableMatches} 处，${totalReplaceableFiles} 个文件）`;

  return {
    summary: previewSummary(preview.stats, preview.files.length, showWorkspace),
    groups,
    ...(state.stale ? { stale: `预览后磁盘有 ${state.stale} 次变化，结果可能已过期；建议重新预览后再替换。` } : {}),
    formDiverged,
    ...(formDiverged ? { formDivergedHint: FORM_DIVERGED_HINT } : {}),
    scopeLimited: preview.scopeLimited,
    scopeLimitReasons: preview.scopeLimitReasons,
    totalReplaceableFiles,
    totalReplaceableMatches,
    replaceAllLabel,
    canReplaceAll:
      totalReplaceableMatches > 0 &&
      !formDiverged &&
      !state.applying &&
      !state.previewing &&
      !state.refreshingPreview &&
      !state.undoing,
    ...(undoTarget ? { undoTarget } : {}),
  };
}

function resolveUndoTarget(
  state: ReplaceState,
): { operationId: string; label: string; dirtyCount: number } | undefined {
  if (state.lastReport?.operationId && state.lastReport.canUndo) {
    return {
      operationId: state.lastReport.operationId,
      label: `撤销最近替换（${state.lastReport.applied.length} 个磁盘文件）`,
      dirtyCount: state.lastReport.dirtyBuffers.length,
    };
  }
  const latest = state.recent.find((op) => op.canUndo);
  if (!latest) return undefined;
  const undoableDiskFiles = latest.appliedFiles + latest.heldFiles;
  return {
    operationId: latest.id,
    label: `撤销替换「${latest.queryText}」→「${latest.replacement}」（${undoableDiskFiles} 个磁盘文件）`,
    dirtyCount: latest.dirtyBuffers.length,
  };
}

function eventMatchesReplaceScope(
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

type SelectionSlice = {
  file: ReplaceFilePreview;
  /** `null` 表示替换该文件全部匹配项；数字数组表示逐条选中。 */
  matchIndices: number[] | null;
};

/**
 * 全局替换控制器：统一协调预览、脏缓冲单次原子事务替换、磁盘两段式替换、busy 二次确认与撤销替换。
 */
export function followReplace(host: ReplaceHost, editorPort: ReplaceEditorPort, render: (state: ReplaceState) => void) {
  let state: ReplaceState = {
    previewing: false,
    refreshingPreview: false,
    applying: false,
    undoing: false,
    recent: [],
  };
  let epoch = 0;
  let seq = 0;
  let recentSeq = 0;

  const emit = (next: ReplaceState) => {
    state = next;
    render(state);
  };

  const patch = (change: Partial<ReplaceState>) => {
    emit({ ...state, ...change });
  };

  const loadRecent = async (projectId: string | undefined, myEpoch: number) => {
    if (!projectId) return;
    const myRecentSeq = ++recentSeq;
    try {
      const recent = await host.recentReplaceOperations(projectId, 10);
      if (myEpoch !== epoch || myRecentSeq !== recentSeq) return;
      patch({ recent });
    } catch {
      // 读取历史失败不阻断面板使用
    }
  };

  const resetContext = (context: SearchContext) => {
    epoch += 1;
    seq += 1;
    recentSeq += 1;
    const myEpoch = epoch;
    emit({
      previewing: false,
      refreshingPreview: false,
      applying: false,
      undoing: false,
      ...context,
      recent: [],
    });
    void loadRecent(context.projectId, myEpoch);
  };

  const markOperationNotUndoable = (operationId: string) => ({
    lastReport:
      state.lastReport && state.lastReport.operationId === operationId
        ? { ...state.lastReport, canUndo: false }
        : state.lastReport,
    recent: state.recent.map((op) => (op.id === operationId ? { ...op, canUndo: false } : op)),
  });

  const refreshPreviewSilently = async (myEpoch: number) => {
    if (state.preview?.outcome !== 'previewed' || !state.lastQuery) return;
    const mySeq = ++seq;
    const query = state.lastQuery;
    const replacement = state.lastReplacement ?? '';
    patch({ refreshingPreview: true });
    try {
      const outcome = await host.previewReplace({
        query,
        replacement,
        dirtyBuffers: editorPort.dirtyBuffers(),
      });
      if (myEpoch !== epoch || mySeq !== seq) return;
      patch({
        preview: outcome,
        stale: undefined,
        refreshingPreview: false,
      });
    } catch {
      if (myEpoch !== epoch || mySeq !== seq) return;
      patch({ refreshingPreview: false });
    }
  };

  const ensureFormSynced = (form?: ReplaceForm): boolean => {
    if (form === undefined || isFormSyncedWithPreview(form, state)) return true;
    patch({
      notice: { tone: 'active', text: FORM_DIVERGED_HINT },
    });
    return false;
  };

  const fileMatchIndices = (file: ReplaceFilePreview): number[] | null => {
    if (state.preview?.outcome === 'previewed' && state.preview.scopeLimited && file.source === 'disk') {
      return file.matches.map((m) => m.matchIndex);
    }
    return null;
  };

  const reportPartialDirtyOnDiskFailure = async (
    diskFailureText: string,
    dirtyReplaced: DirtyBufferReplacedItem[],
    dirtySkipped: Array<{ workspaceId: string; path: string; detail: string }>,
    myEpoch: number,
  ) => {
    const parts: string[] = [diskFailureText];
    if (dirtyReplaced.length > 0) {
      const hits = dirtyReplaced.reduce((sum, item) => sum + item.replacedCount, 0);
      parts.push(`已在内存中替换 ${dirtyReplaced.length} 个未保存缓冲（${hits} 处，按 ⌘Z 单次撤销）`);
    }
    if (dirtySkipped.length > 0) {
      parts.push(`未保存缓冲跳过 ${dirtySkipped.length} 项`);
    }
    patch({
      applying: false,
      error: undefined,
      notice: { tone: 'err', text: parts.join('；') },
      lastReport: {
        operationId: null,
        canUndo: false,
        applied: [],
        skipped: [],
        failed: [],
        dirtyBuffers: dirtyReplaced,
        dirtySkipped,
        refreshedConflictPaths: [],
        persistenceError: null,
      },
      pendingBusy: undefined,
      lastUndo: undefined,
    });
    if (dirtyReplaced.length > 0) {
      await refreshPreviewSilently(myEpoch);
    }
  };

  const executeSelection = async (slices: SelectionSlice[]) => {
    if (state.applying || state.undoing || state.previewing || state.refreshingPreview) return;
    const myEpoch = epoch;
    const query = state.lastQuery;
    const replacement = state.lastReplacement ?? '';
    const projectId = state.projectId;
    if (!query || !projectId) return;
    const scopeLimited = state.preview?.outcome === 'previewed' ? state.preview.scopeLimited : false;

    const dirtyReplaced: DirtyBufferReplacedItem[] = [];
    const dirtySkipped: Array<{ workspaceId: string; path: string; detail: string }> = [];
    const diskTargets: ReplaceFileTarget[] = [];
    const matchIndexByKey = new Map<string, number[] | null>();

    for (const slice of slices) {
      const { file, matchIndices } = slice;
      if (file.source === 'dirtyBuffer') {
        const chosen =
          matchIndices === null ? file.matches : file.matches.filter((m) => matchIndices.includes(m.matchIndex));
        if (chosen.length === 0) continue;
        if (file.generation === undefined || file.revision === undefined) {
          dirtySkipped.push({
            workspaceId: file.workspaceId,
            path: file.path,
            detail: '缺少编辑器缓冲版本信息，已跳过',
          });
          continue;
        }
        const edits: ReplaceBufferEdit[] = [];
        let missingReplacement = false;
        for (const m of chosen) {
          if (m.replacementText === undefined) {
            missingReplacement = true;
            break;
          }
          edits.push({ line: m.line, column: m.column, length: m.length, text: m.replacementText });
        }
        if (missingReplacement) {
          dirtySkipped.push({
            workspaceId: file.workspaceId,
            path: file.path,
            detail: '缺少完整替换文本，请重新预览',
          });
          continue;
        }
        const applied = editorPort.applyBufferEdits(file.target, file.generation, file.revision, edits);
        if (applied.applied) {
          dirtyReplaced.push({
            workspaceId: file.workspaceId,
            path: file.path,
            target: file.target,
            replacedCount: applied.count,
          });
        } else {
          const reasonText =
            applied.reason === 'stale'
              ? '未保存缓冲内容已变化，请重新预览后再替换'
              : applied.reason === 'readOnly'
                ? '编辑器缓冲当前受写保护，暂无法替换'
                : '编辑器标签已关闭或不可用，已跳过';
          dirtySkipped.push({
            workspaceId: file.workspaceId,
            path: file.path,
            detail: reasonText,
          });
        }
      } else {
        diskTargets.push({
          workspaceId: file.workspaceId,
          path: file.path,
          expectedVersion: file.version,
          ...(matchIndices !== null ? { matchIndices } : {}),
        });
        matchIndexByKey.set(`${file.workspaceId}:${file.path}`, matchIndices);
      }
    }

    // 仅脏缓冲替换：绝不写盘、绝不写磁盘检查点，直接提示单次 ⌘Z 撤销。
    if (diskTargets.length === 0) {
      const totalHits = dirtyReplaced.reduce((sum, item) => sum + item.replacedCount, 0);
      const notice =
        dirtyReplaced.length > 0
          ? {
              tone: 'ok' as const,
              text: `已在编辑器内存中替换 ${totalHits} 处（${dirtyReplaced.length} 个未保存缓冲），保持未保存状态，按 ⌘Z 可单次撤销${dirtySkipped.length ? `；另有 ${dirtySkipped.length} 项跳过` : ''}。`,
            }
          : {
              tone: 'active' as const,
              text: dirtySkipped[0]?.detail ?? '没有可执行替换的项。',
            };
      patch({
        notice,
        lastReport: {
          operationId: null,
          canUndo: false,
          applied: [],
          skipped: [],
          failed: [],
          dirtyBuffers: dirtyReplaced,
          dirtySkipped,
          refreshedConflictPaths: [],
          persistenceError: null,
        },
        pendingBusy: undefined,
        lastUndo: undefined,
      });
      if (dirtyReplaced.length > 0) {
        await refreshPreviewSilently(myEpoch);
      }
      return;
    }

    patch({ applying: true, error: undefined, notice: undefined, pendingBusy: undefined });
    try {
      const outcome = await host.applyReplace({
        projectId,
        query,
        replacement,
        targets: diskTargets,
        forceBusyTargets: [],
        scopeLimited,
        dirtyBuffers: dirtyReplaced,
      });
      if (myEpoch !== epoch) return;
      await handleApplyOutcome(outcome, {
        projectId,
        query,
        replacement,
        scopeLimited,
        dirtyReplaced,
        dirtySkipped,
        matchIndexByKey,
        myEpoch,
      });
    } catch (error) {
      if (myEpoch !== epoch) return;
      if (dirtyReplaced.length > 0 || dirtySkipped.length > 0) {
        await reportPartialDirtyOnDiskFailure(
          `磁盘替换调用失败：${String(error)}`,
          dirtyReplaced,
          dirtySkipped,
          myEpoch,
        );
      } else {
        patch({
          applying: false,
          error: `无法执行全局替换：${String(error)}`,
        });
      }
    }
  };

  const handleApplyOutcome = async (
    outcome: ApplyReplaceOutcome,
    ctx: {
      projectId: string;
      query: SearchQuery;
      replacement: string;
      scopeLimited: boolean;
      dirtyReplaced: DirtyBufferReplacedItem[];
      dirtySkipped: Array<{ workspaceId: string; path: string; detail: string }>;
      matchIndexByKey: Map<string, number[] | null>;
      myEpoch: number;
    },
  ) => {
    if (outcome.outcome !== 'completed') {
      const detail =
        outcome.outcome === 'invalidPattern'
          ? `搜索模式无效：${outcome.detail}`
          : outcome.outcome === 'invalidGlob'
            ? `glob「${outcome.glob}」无效：${outcome.detail}`
            : outcome.detail;
      if (ctx.dirtyReplaced.length > 0 || ctx.dirtySkipped.length > 0) {
        await reportPartialDirtyOnDiskFailure(
          `未写入磁盘：${detail}`,
          ctx.dirtyReplaced,
          ctx.dirtySkipped,
          ctx.myEpoch,
        );
      } else {
        patch({
          applying: false,
          notice: { tone: 'err', text: `未写入磁盘：${detail}` },
        });
      }
      return;
    }

    const refreshed =
      outcome.applied.length > 0
        ? await editorPort.refreshReplaced(
            outcome.applied.map((item) => ({ target: item.absolute, version: item.afterVersion })),
          )
        : { refreshed: [], conflicted: [] };
    if (ctx.myEpoch !== epoch) return;

    const busyItems = outcome.skipped
      .filter((s) => s.reason.kind === 'busy')
      .map((s) => ({
        workspaceId: s.workspaceId,
        path: s.path,
        expectedVersion: s.expectedVersion,
        matchIndices: ctx.matchIndexByKey.get(`${s.workspaceId}:${s.path}`) ?? null,
        detail: s.detail,
        selected: true,
      }));

    const parts: string[] = [];
    if (outcome.applied.length > 0) {
      const hits = outcome.applied.reduce((sum, item) => sum + item.replacedCount, 0);
      parts.push(`已写入 ${outcome.applied.length} 个磁盘文件（${hits} 处）`);
    }
    if (ctx.dirtyReplaced.length > 0) {
      const hits = ctx.dirtyReplaced.reduce((sum, item) => sum + item.replacedCount, 0);
      parts.push(`已在内存中替换 ${ctx.dirtyReplaced.length} 个未保存缓冲（${hits} 处，按 ⌘Z 撤销）`);
    }
    if (outcome.skipped.length + ctx.dirtySkipped.length > 0) {
      parts.push(`跳过 ${outcome.skipped.length + ctx.dirtySkipped.length} 项`);
    }
    if (outcome.failed.length > 0) {
      parts.push(`失败 ${outcome.failed.length} 项`);
    }
    if (refreshed.conflicted.length > 0) {
      parts.push(`${refreshed.conflicted.length} 个打开标签在刷新窗口变脏，已保留内存修改`);
    }
    if (outcome.persistenceError) {
      parts.push(`持久化异常已中止后续写入：${outcome.persistenceError}`);
    }

    const tone: 'ok' | 'active' | 'err' =
      outcome.persistenceError || outcome.failed.length > 0
        ? 'err'
        : outcome.skipped.length > 0 || ctx.dirtySkipped.length > 0 || refreshed.conflicted.length > 0
          ? 'active'
          : 'ok';

    patch({
      applying: false,
      notice: { tone, text: parts.join('；') || '未产生文件变化。' },
      lastReport: {
        operationId: outcome.applied.length > 0 ? outcome.operationId : null,
        canUndo: outcome.canUndo,
        applied: outcome.applied,
        skipped: outcome.skipped,
        failed: outcome.failed,
        dirtyBuffers: outcome.dirtyBuffers,
        dirtySkipped: ctx.dirtySkipped,
        refreshedConflictPaths: refreshed.conflicted,
        persistenceError: outcome.persistenceError ?? null,
      },
      pendingBusy:
        busyItems.length > 0
          ? {
              projectId: ctx.projectId,
              query: ctx.query,
              replacement: ctx.replacement,
              scopeLimited: ctx.scopeLimited,
              items: busyItems,
            }
          : undefined,
      lastUndo: undefined,
    });
    void loadRecent(ctx.projectId, ctx.myEpoch);
    if (outcome.applied.length > 0 || ctx.dirtyReplaced.length > 0) {
      await refreshPreviewSilently(ctx.myEpoch);
    }
  };

  render(state);

  return {
    attach: (workspaceId: string | undefined) => resetContext({ workspaceId }),
    attachProject: (project: ProjectView | null | undefined) => resetContext(projectSearchContext(project)),

    preview: async (form: ReplaceForm) => {
      if (!form.text || state.applying || state.undoing) return;
      const myEpoch = epoch;
      const mySeq = ++seq;
      const scopeKind = form.scope ?? 'currentWorkspace';
      const scope = buildSearchScope(scopeKind, state);
      const query = toQuery(form, scope);
      const dirtyBuffers = editorPort.dirtyBuffers();
      patch({
        previewing: true,
        refreshingPreview: false,
        error: undefined,
        stale: undefined,
        notice: undefined,
        pendingBusy: undefined,
      });
      try {
        const outcome = await host.previewReplace({
          query,
          replacement: form.replacement,
          dirtyBuffers,
        });
        if (myEpoch !== epoch || mySeq !== seq) return;
        patch({
          previewing: false,
          lastScope: scopeKind,
          lastQuery: query,
          lastReplacement: form.replacement,
          preview: outcome,
          stale: undefined,
        });
      } catch (error) {
        if (myEpoch !== epoch || mySeq !== seq) return;
        patch({
          previewing: false,
          error: `无法预览替换：${String(error)}`,
        });
      }
    },

    replaceMatch: (file: ReplaceFilePreview, match: ReplaceMatchPreview, form?: ReplaceForm) => {
      if (state.applying || state.undoing || state.previewing || state.refreshingPreview) return Promise.resolve();
      if (!ensureFormSynced(form)) return Promise.resolve();
      return executeSelection([{ file, matchIndices: [match.matchIndex] }]);
    },

    replaceFile: (file: ReplaceFilePreview, form?: ReplaceForm) => {
      if (state.applying || state.undoing || state.previewing || state.refreshingPreview) return Promise.resolve();
      if (!ensureFormSynced(form)) return Promise.resolve();
      return executeSelection([{ file, matchIndices: fileMatchIndices(file) }]);
    },

    replaceAll: (form?: ReplaceForm) => {
      if (state.applying || state.undoing || state.previewing || state.refreshingPreview) return Promise.resolve();
      if (state.preview?.outcome !== 'previewed') return Promise.resolve();
      if (!ensureFormSynced(form)) return Promise.resolve();
      const slices: SelectionSlice[] = state.preview.files
        .filter(isFileReplaceable)
        .map((file) => ({ file, matchIndices: fileMatchIndices(file) }));
      return executeSelection(slices);
    },

    toggleBusySelection: (workspaceId: string, path: string, selected: boolean) => {
      if (!state.pendingBusy) return;
      patch({
        pendingBusy: {
          ...state.pendingBusy,
          items: state.pendingBusy.items.map((item) =>
            item.workspaceId === workspaceId && item.path === path ? { ...item, selected } : item,
          ),
        },
      });
    },

    dismissBusyConfirmation: () => {
      patch({ pendingBusy: undefined });
    },

    /** 二次确认「强制替换被跳过项」：仅放行用户明确勾选的 busy 子集，并原样携带原预览 FileVersion。 */
    confirmForceBusy: async () => {
      const pending = state.pendingBusy;
      if (!pending || state.applying || state.undoing || state.previewing || state.refreshingPreview) return;
      const chosen = pending.items.filter((item) => item.selected);
      if (chosen.length === 0) {
        patch({ pendingBusy: undefined });
        return;
      }
      const myEpoch = epoch;
      const targets: ReplaceFileTarget[] = chosen.map((item) => ({
        workspaceId: item.workspaceId,
        path: item.path,
        expectedVersion: item.expectedVersion,
        ...(item.matchIndices !== null ? { matchIndices: item.matchIndices } : {}),
      }));
      const forceBusyTargets: ReplaceBusyTarget[] = chosen.map((item) => ({
        workspaceId: item.workspaceId,
        path: item.path,
      }));
      const matchIndexByKey = new Map<string, number[] | null>(
        chosen.map((item) => [`${item.workspaceId}:${item.path}`, item.matchIndices]),
      );
      patch({ applying: true, error: undefined, notice: undefined, pendingBusy: undefined });
      try {
        const outcome = await host.applyReplace({
          projectId: pending.projectId,
          query: pending.query,
          replacement: pending.replacement,
          targets,
          forceBusyTargets,
          scopeLimited: pending.scopeLimited,
          dirtyBuffers: [],
        });
        if (myEpoch !== epoch) return;
        await handleApplyOutcome(outcome, {
          projectId: pending.projectId,
          query: pending.query,
          replacement: pending.replacement,
          scopeLimited: pending.scopeLimited,
          dirtyReplaced: [],
          dirtySkipped: [],
          matchIndexByKey,
          myEpoch,
        });
      } catch (error) {
        if (myEpoch !== epoch) return;
        patch({
          applying: false,
          error: `强制替换被跳过项失败：${String(error)}`,
        });
      }
    },

    undo: async (operationId: string, mode: ReplaceUndoMode = 'holdAll') => {
      if (state.undoing || state.applying || state.previewing || state.refreshingPreview) return;
      const myEpoch = epoch;
      patch({ undoing: true, error: undefined, notice: undefined });
      try {
        const outcome = await host.undoReplace({ operationId, mode });
        if (myEpoch !== epoch) return;
        if (outcome.outcome === 'refused') {
          const text = undoRefusalText(outcome.reason, outcome.detail);
          const clearUndoable =
            outcome.reason.kind === 'checkpointCleared' || outcome.reason.kind === 'notFound'
              ? markOperationNotUndoable(operationId)
              : {};
          patch({
            undoing: false,
            ...clearUndoable,
            notice: { tone: 'err', text },
            lastUndo: {
              operationId,
              status: 'refused',
              detail: text,
              restored: [],
              alreadyRestored: [],
              conflicts: [],
              cleanRemaining: 0,
              dirtyBufferReminders: [],
              refreshedConflictPaths: [],
              persistenceError: null,
            },
          });
          void loadRecent(state.projectId, myEpoch);
          return;
        }

        const refreshed =
          outcome.restored.length > 0
            ? await editorPort.refreshReplaced(
                outcome.restored.map((item) => ({
                  target: item.absolute,
                  version: item.restoredVersion,
                })),
              )
            : { refreshed: [], conflicted: [] };
        if (myEpoch !== epoch) return;

        const dirtyHint =
          outcome.dirtyBufferReminders.length > 0
            ? `；另有 ${outcome.dirtyBufferReminders.length} 个未保存缓冲替换项（${outcome.dirtyBufferReminders.map((d) => d.path).join('、')}），请切换到对应标签按 ⌘Z 单次撤销`
            : '';

        const isPersistenceUnknown = Boolean(outcome.persistenceError) || outcome.status === 'unknown';
        let tone: 'ok' | 'active' | 'err' = 'ok';
        let text: string;
        if (isPersistenceUnknown) {
          tone = 'err';
          const restoredNote =
            outcome.restored.length > 0
              ? `已有 ${outcome.restored.length} 个磁盘文件写回并刷新，核心库状态可能与磁盘不一致；`
              : '核心库持久化状态未知，请核对磁盘与历史记录；';
          const detail = outcome.persistenceError ?? '撤销状态未知，已中止后续写盘';
          text = `撤销写盘持久化异常：${restoredNote}${detail}${dirtyHint}`;
        } else if (outcome.status === 'undone') {
          text = `已撤销替换并恢复 ${outcome.restored.length} 个磁盘文件${dirtyHint}。`;
        } else if (outcome.status === 'partiallyUndone') {
          tone = 'active';
          text = `已恢复 ${outcome.restored.length} 个干净文件，仍有 ${outcome.conflicts.length} 项存在冲突已保留原状${dirtyHint}。`;
        } else if (outcome.status === 'held') {
          tone = 'active';
          text = `检测到 ${outcome.conflicts.length} 项冲突，已默认整批暂缓、零磁盘写入${outcome.cleanRemaining > 0 ? `（可选择「仅恢复干净项」恢复其余 ${outcome.cleanRemaining} 个文件）` : ''}${dirtyHint}。`;
        } else if (outcome.status === 'alreadyUndone') {
          text = `该次替换已全部撤销（${outcome.alreadyRestored.length} 个文件），未重复覆写${dirtyHint}。`;
        } else {
          tone = 'active';
          text = `没有可恢复的磁盘文件${dirtyHint}。`;
        }

        if (refreshed.conflicted.length > 0) {
          if (tone === 'ok') tone = 'active';
          text = `${text}（另有 ${refreshed.conflicted.length} 个打开标签存在未保存编辑，已保留内存修改并标出磁盘版本冲突）`;
        }

        const stillCanUndo =
          !isPersistenceUnknown &&
          (outcome.status === 'held' || outcome.status === 'partiallyUndone' || outcome.conflicts.length > 0);
        const undoablePatch = stillCanUndo
          ? {
              lastReport:
                state.lastReport && state.lastReport.operationId === operationId
                  ? { ...state.lastReport, canUndo: true }
                  : state.lastReport,
            }
          : markOperationNotUndoable(operationId);

        patch({
          undoing: false,
          notice: { tone, text },
          ...undoablePatch,
          lastUndo: {
            operationId: outcome.operationId,
            status: outcome.status,
            restored: outcome.restored,
            alreadyRestored: outcome.alreadyRestored,
            conflicts: outcome.conflicts,
            cleanRemaining: isPersistenceUnknown ? 0 : outcome.cleanRemaining,
            dirtyBufferReminders: outcome.dirtyBufferReminders,
            refreshedConflictPaths: refreshed.conflicted,
            persistenceError: outcome.persistenceError ?? null,
          },
        });
        void loadRecent(state.projectId, myEpoch);
        if (outcome.restored.length > 0) {
          await refreshPreviewSilently(myEpoch);
        }
      } catch (error) {
        if (myEpoch !== epoch) return;
        patch({
          undoing: false,
          error: `无法撤销替换：${String(error)}`,
        });
      }
    },

    fileEvent: (event: FileWatchEvent) => {
      if (state.preview && eventMatchesReplaceScope(event, state.lastScope ?? 'currentWorkspace', state)) {
        patch({ stale: (state.stale ?? 0) + 1 });
      }
    },
  };
}
