// 项目识别与项目页纯视图模块（票 144；规格 141 §1.4、票 22 Q4）。
// 所有展示结论、清单路径匹配、监听状态转换与项目名边界校验均集中于此；ProjectPage 只负责渲染与绑定。
import type {
  FileWatchEvent,
  IdentificationIssue,
  IdentifiedFact,
  IdentifiedGitRemote,
  IdentifiedScript,
  LanguageBreakdown,
  PackageManagerFact,
  ProjectIdentification,
  ProjectView,
  ProjectWatchState,
  ResyncCause,
  WatchState,
  WorkspaceIdentification,
} from '@durio/protocol';
import { aggregateSync, type SyncState } from './editorView.ts';
import { MAX_PROJECT_NAME_CHARS, validateProjectNameDraft, type ProjectNameValidation } from './projectView.ts';
import type { Tone } from './runView.ts';
import { createWatchCoalescer, type WatchCoalescer } from './watchCoalesce.ts';
import { describeDirectory, problemText } from './workspaceView.ts';

export { MAX_PROJECT_NAME_CHARS, validateProjectNameDraft, type ProjectNameValidation };

export type ViewTone = Tone | 'muted';

/** 页面固定说明：明确声明包管理器结论的下游用途（票 144 必验文案）。 */
export const PACKAGE_MANAGER_DEFAULT_NOTE = '识别出的包管理器将作为 Agent 安装依赖的默认选择';

export const IDENTIFICATION_READONLY_NOTE =
  '仅通过只读扫描清单文件、Git 本地配置与目录扩展名得出，绝不执行项目脚本，也不会写入项目记忆。';

export const UNIDENTIFIED_LABEL = '未识别';
export const TRUNCATED_SCAN_LABEL = '已截断扫描';

/** 触发项目识别自动刷新的根目录清单与配置文件（与 Rust 侧 `identification.rs` 读取集合一致）。 */
export const IDENTIFICATION_MANIFEST_FILES = [
  'package.json',
  'pnpm-lock.yaml',
  'package-lock.json',
  'npm-shrinkwrap.json',
  'yarn.lock',
  'bun.lock',
  'bun.lockb',
  'tsconfig.json',
  'jsconfig.json',
  '.nvmrc',
  '.gitignore',
  '.ignore',
  '.git/config',
  '.git/info/exclude',
] as const;

const MANIFEST_SET: ReadonlySet<string> = new Set(IDENTIFICATION_MANIFEST_FILES);

// —— 项目名编辑提交 ——

export type RenameResult = { ok: true; project: ProjectView } | { ok: false; error: string };

export async function submitProjectRename(
  rename: (projectId: string, name: string) => Promise<ProjectView>,
  projectId: string,
  rawName: string,
): Promise<RenameResult> {
  const checked = validateProjectNameDraft(rawName);
  if (!checked.valid) return { ok: false, error: checked.error };
  try {
    const project = await rename(projectId, checked.normalized);
    return { ok: true, project };
  } catch (error) {
    return { ok: false, error: `重命名失败：${String(error)}` };
  }
}

// —— 文件监听状态与清单变更匹配 ——

export type ProjectWatchStatus =
  | { kind: 'watching'; workspaceId?: string }
  | { kind: 'resyncing'; cause?: ResyncCause }
  | { kind: 'partial'; watching: number; unavailable: number; detail: string }
  | { kind: 'unavailable'; detail: string }
  | { kind: 'idle'; detail?: string };

export type WatchStatusBadge = { tone: ViewTone; label: string; detail: string };

export function watchStatusFromState(state: WatchState | undefined): ProjectWatchStatus {
  if (!state || state.state === 'notWatching') return { kind: 'idle' };
  if (state.state === 'watching') return { kind: 'watching', workspaceId: state.workspaceId };
  return { kind: 'unavailable', detail: state.detail };
}

/** 将 `editorView.ts` 的 `SyncState` 无损映射为 `ProjectWatchStatus`，保留 `resyncing` 与 `partial` 降级信息。 */
export function watchStatusFromSync(sync: SyncState | undefined): ProjectWatchStatus {
  if (!sync || sync.kind === 'idle') return { kind: 'idle' };
  if (sync.kind === 'watching') return { kind: 'watching' };
  if (sync.kind === 'resyncing') return { kind: 'resyncing' };
  if (sync.kind === 'partial') {
    return {
      kind: 'partial',
      watching: sync.watching,
      unavailable: sync.unavailable,
      detail: sync.detail,
    };
  }
  return { kind: 'unavailable', detail: sync.detail };
}

/** 将 `editorView.ts` 的按 Workspace 监听状态映射为每目录 `ProjectWatchStatus`，绝不把 `resyncing`/`partial` 压平为 `watching`。 */
export function watchStatusesByWorkspaceFromSync(
  syncByWorkspace: Record<string, SyncState> | undefined,
): Record<string, ProjectWatchStatus> | undefined {
  if (!syncByWorkspace) return undefined;
  const mapped: Record<string, ProjectWatchStatus> = {};
  for (const [id, entry] of Object.entries(syncByWorkspace)) {
    mapped[id] = watchStatusFromSync(entry);
  }
  return mapped;
}

/**
 * 按每目录监听状态聚合项目总监听状态（页面顶部横幅与各目录行的唯一同源派生规则）：
 * - 任一目录处于 `resyncing` -> `resyncing`（保留首个携带原因的 `cause`）；
 * - 健康与不可用（或部分不可用）并存 -> `partial`；
 * - 仅健康目录 -> `watching`；
 * - 仅不可用目录 -> `unavailable`；
 * - 其余 -> `idle`。
 */
export function aggregateProjectWatchStatuses(byWorkspace: Record<string, ProjectWatchStatus>): ProjectWatchStatus {
  const entries = Object.values(byWorkspace);
  if (entries.length === 0) return { kind: 'idle' };
  const resyncing =
    entries.find(
      (s): s is Extract<ProjectWatchStatus, { kind: 'resyncing' }> => s.kind === 'resyncing' && s.cause !== undefined,
    ) ?? entries.find((s): s is Extract<ProjectWatchStatus, { kind: 'resyncing' }> => s.kind === 'resyncing');
  if (resyncing) {
    return resyncing.cause ? { kind: 'resyncing', cause: resyncing.cause } : { kind: 'resyncing' };
  }

  const syncByWorkspace: Record<string, SyncState> = {};
  let hasNestedPartial = false;
  let watching = 0;
  let unavailable = 0;
  const details: string[] = [];
  for (const [id, entry] of Object.entries(byWorkspace)) {
    if (entry.kind === 'partial') {
      hasNestedPartial = true;
      watching += entry.watching;
      unavailable += entry.unavailable;
      if (entry.detail) details.push(entry.detail);
    } else if (entry.kind === 'watching') {
      watching += 1;
      syncByWorkspace[id] = { kind: 'watching' };
    } else if (entry.kind === 'unavailable') {
      unavailable += 1;
      if (entry.detail) details.push(entry.detail);
      syncByWorkspace[id] = { kind: 'unavailable', detail: entry.detail };
    } else {
      syncByWorkspace[id] = { kind: 'idle' };
    }
  }
  if (!hasNestedPartial) {
    return watchStatusFromSync(aggregateSync(syncByWorkspace));
  }
  if (watching > 0 && unavailable > 0) {
    return { kind: 'partial', watching, unavailable, detail: details.join('；') };
  }
  if (unavailable > 0) {
    return { kind: 'unavailable', detail: details.join('；') };
  }
  return watching > 0 ? { kind: 'watching' } : { kind: 'idle' };
}

/** 将宿主 `watch_project` 返回的多根监听状态投影为项目总状态与每目录状态（复用唯一聚合源）。 */
export function watchStatusesFromProjectWatch(state: ProjectWatchState): {
  status: ProjectWatchStatus;
  byWorkspace: Record<string, ProjectWatchStatus>;
} {
  const byWorkspace: Record<string, ProjectWatchStatus> = {};
  for (const entry of state.workspaces) {
    byWorkspace[entry.workspaceId] = watchStatusFromState(entry.state);
  }
  return {
    status: aggregateProjectWatchStatuses(byWorkspace),
    byWorkspace,
  };
}

/** 合并单个 Workspace 的基础监听状态与尚未完成识别重扫的 Resync 覆盖：失败（unavailable）优先，其余正在重同步时保留 `正在重新同步`。 */
export function mergeWorkspaceWatchStatus(
  base: ProjectWatchStatus | undefined,
  resyncCause: ResyncCause | undefined,
): ProjectWatchStatus {
  if (base?.kind === 'unavailable') return base;
  if (resyncCause) {
    if (resyncCause.kind === 'failed') return { kind: 'unavailable', detail: resyncCause.detail };
    return { kind: 'resyncing', cause: resyncCause };
  }
  return base ?? { kind: 'idle' };
}

/**
 * 将单次 `FileWatchEvent` 应用到按 Workspace 维护的 Resync 覆盖表：
 * - 仅处理属于当前项目的 `resync` 事件；
 * - 普通 `changed` 事件绝不修改任何监听状态（元数据监听失败时根目录 watcher 仍会继续触发 `changed`，不能借此把 `unavailable` 洗白为 `watching`，也不能提前抹除 `resyncing`）。
 */
export function applyFileWatchEventToResyncCauses(
  prev: Record<string, ResyncCause>,
  project: ProjectView | null | undefined,
  event: FileWatchEvent,
): Record<string, ResyncCause> {
  if (event.kind !== 'resync') return prev;
  if (!project?.workspaces.some((w) => w.workspace.id === event.workspaceId)) {
    return prev;
  }
  return { ...prev, [event.workspaceId]: event.cause };
}

/** 项目识别刷新完成后，仅清理非 `failed` 的正在重同步标记；`failed` 持续保持 `unavailable` 直至宿主重新确认恢复。 */
export function clearSettledResyncCauses(prev: Record<string, ResyncCause>): Record<string, ResyncCause> {
  let changed = false;
  const next: Record<string, ResyncCause> = {};
  for (const [id, cause] of Object.entries(prev)) {
    if (cause.kind === 'failed') {
      next[id] = cause;
    } else {
      changed = true;
    }
  }
  return changed ? next : prev;
}

/** 当宿主或外层工作台明确将某个目录的基础监听状态恢复为 `watching`（或从 `unavailable` 恢复）时，清除该目录残留的 `failed` 覆盖，绝不抹除进行中的非 `failed` 重同步。 */
export function clearRecoveredFailedResyncCauses(
  prev: Record<string, ResyncCause>,
  recoveredWorkspaceIds: Iterable<string>,
): Record<string, ResyncCause> {
  let changed = false;
  let next: Record<string, ResyncCause> | undefined;
  for (const id of recoveredWorkspaceIds) {
    if (prev[id]?.kind === 'failed') {
      if (!next) next = { ...prev };
      delete next[id];
      changed = true;
    }
  }
  return changed && next ? next : prev;
}

export type ResolvedProjectWatch = {
  status: ProjectWatchStatus;
  byWorkspace: Record<string, ProjectWatchStatus>;
};

/**
 * 统一求解项目页顶部监听横幅与每个工作目录行的监听状态（唯一事实来源）：
 * 先合并每目录的基础状态与 Resync 覆盖，再由 `byWorkspace` 直接聚合出项目总状态 `status`，
 * 确保顶部横幅与目录行在单根/多根、元数据监听失败及普通 `Changed` 事件下永不矛盾。
 */
export function resolveProjectWatchStatuses(input: {
  workspaceIds: readonly string[];
  baseByWorkspace?: Record<string, ProjectWatchStatus>;
  fallbackStatus?: ProjectWatchStatus;
  resyncCauseByWorkspace?: Record<string, ResyncCause>;
}): ResolvedProjectWatch {
  const { workspaceIds, baseByWorkspace, fallbackStatus, resyncCauseByWorkspace = {} } = input;
  const allIds = new Set([
    ...workspaceIds,
    ...Object.keys(baseByWorkspace ?? {}),
    ...Object.keys(resyncCauseByWorkspace),
  ]);
  const hasBaseMap = baseByWorkspace !== undefined && Object.keys(baseByWorkspace).length > 0;
  // 仅传入标量总状态（无按目录映射）时，单目录或同质汇总态（watching / unavailable / idle）可直接作为目录基础状态；
  // 多目录的 `partial` / `resyncing` 无法无损反推到单个目录，由下方总状态保留。
  const uniformFallback =
    !hasBaseMap &&
    fallbackStatus &&
    (allIds.size === 1 ||
      fallbackStatus.kind === 'watching' ||
      fallbackStatus.kind === 'unavailable' ||
      fallbackStatus.kind === 'idle')
      ? fallbackStatus
      : undefined;

  const byWorkspace: Record<string, ProjectWatchStatus> = {};
  for (const id of allIds) {
    const base = baseByWorkspace?.[id] ?? uniformFallback;
    byWorkspace[id] = mergeWorkspaceWatchStatus(base, resyncCauseByWorkspace[id]);
  }

  const aggregated = aggregateProjectWatchStatuses(byWorkspace);
  if (hasBaseMap || uniformFallback !== undefined || !fallbackStatus) {
    return { status: aggregated, byWorkspace };
  }
  if (aggregated.kind === 'resyncing') {
    return { status: aggregated, byWorkspace };
  }
  if (aggregated.kind === 'unavailable') {
    if (fallbackStatus.kind === 'partial') {
      const failedCount = Object.values(byWorkspace).filter((s) => s.kind === 'unavailable').length;
      const totalUnavailable = Math.min(allIds.size, Math.max(fallbackStatus.unavailable, failedCount));
      const remainingWatching = Math.max(0, allIds.size - totalUnavailable);
      const detail = [fallbackStatus.detail, aggregated.detail].filter(Boolean).join('；');
      return {
        status:
          remainingWatching > 0
            ? { kind: 'partial', watching: remainingWatching, unavailable: totalUnavailable, detail }
            : { kind: 'unavailable', detail },
        byWorkspace,
      };
    }
    return { status: aggregated, byWorkspace };
  }
  return { status: fallbackStatus, byWorkspace };
}

export function describeWatchStatus(status: ProjectWatchStatus): WatchStatusBadge {
  switch (status.kind) {
    case 'watching':
      return {
        tone: 'ok',
        label: '监听中',
        detail: '清单文件变更后自动重新识别，不中断当前编辑。',
      };
    case 'resyncing':
      return {
        tone: 'active',
        label: '正在重新同步',
        detail: resyncCauseDetail(status.cause),
      };
    case 'partial':
      return {
        tone: 'active',
        label: `部分监听中（${status.watching} 个监听中，${status.unavailable} 个不可用）`,
        detail: `不可用原因：${status.detail}`,
      };
    case 'unavailable':
      return {
        tone: 'err',
        label: '监听不可用',
        detail: `不可用原因：${status.detail}`,
      };
    case 'idle':
      return {
        tone: 'muted',
        label: '未监听',
        detail: status.detail ?? '当前项目尚无可用工作目录处于监听中。',
      };
  }
}

function resyncCauseDetail(cause: ResyncCause | undefined): string {
  if (!cause) return '正在重新核对目录变化并更新识别结果…';
  switch (cause.kind) {
    case 'started':
      return '文件监听刚启动或重新连接，正在同步并重新识别…';
    case 'dropped':
      return `系统报告丢弃了文件事件（${cause.detail}），正在全量核对并重新识别…`;
    case 'rootChanged':
      return '工作目录根发生变化，正在重新同步并识别…';
    case 'failed':
      return `监听报告异常（${cause.detail}），正在尝试重新同步…`;
  }
}

function trimTrailingSlash(path: string): string {
  return path.length > 1 && path.endsWith('/') ? path.slice(0, -1) : path;
}

/**
 * 判断一次 `FileWatchEvent::Changed` 携带的绝对路径是否命中本 Workspace 的清单／配置／Git 远端配置。
 * - 命中根目录清单文件（`package.json`、各类 JS 锁文件、`tsconfig.json`、`jsconfig.json`、`.nvmrc`、忽略文件与 `.git/config`）；
 * - 命中外部 linked worktree 的 `/.git/config` 或 `/config.worktree`；
 * - 忽略普通源码文件修改，避免高频编码触发无意义的整仓重扫。
 */
export function isIdentificationManifestPath(workspaceRoot: string, absolutePath: string): boolean {
  const root = trimTrailingSlash(workspaceRoot);
  const changed = trimTrailingSlash(absolutePath);
  if (changed.endsWith('/.git/config') || changed.endsWith('/config.worktree')) {
    return true;
  }
  const prefix = `${root}/`;
  if (!changed.startsWith(prefix)) return false;
  const rel = changed.slice(prefix.length);
  if (MANIFEST_SET.has(rel)) return true;
  // macOS FSEvents 有时以目录粒度报告 `.git` 或 `.git/info` 变化。
  return rel === '.git' || rel === '.git/info';
}

export function shouldRefreshIdentification(project: ProjectView | null | undefined, event: FileWatchEvent): boolean {
  if (!project) return false;
  const workspace = project.workspaces.find((w) => w.workspace.id === event.workspaceId);
  if (!workspace) return false;
  if (event.kind === 'resync') return true;
  return event.paths.some((path) => isIdentificationManifestPath(workspace.workspace.rootPath, path));
}

export type IdentificationFeedOptions = {
  project: ProjectView;
  identify: (projectId: string) => Promise<ProjectIdentification>;
  onUpdate: (identification: ProjectIdentification) => void;
  onError: (error: unknown) => void;
  onWatchStatus?: (status: ProjectWatchStatus) => void;
  onWatchStatuses?: (resolved: ResolvedProjectWatch) => void;
  onRefreshSettled?: () => void;
  initialWatchState?: WatchState;
  initialWatchStatus?: ProjectWatchStatus;
  initialWatchStatusesByWorkspace?: Record<string, ProjectWatchStatus>;
  delayMs?: number;
};

export type IdentificationFeed = {
  refresh: () => void;
  fileEvent: (event: FileWatchEvent) => void;
  watchState: (state: WatchState) => void;
  watchStatus: (status: ProjectWatchStatus) => void;
  watchStatusesByWorkspace: (byWorkspace: Record<string, ProjectWatchStatus>) => void;
  cancel: () => void;
};

function sameResyncCause(a: ResyncCause | undefined, b: ResyncCause | undefined): boolean {
  if (a === b) return true;
  if (!a || !b || a.kind !== b.kind) return false;
  if ('detail' in a && 'detail' in b) return a.detail === b.detail;
  return true;
}

function sameWatchStatus(a: ProjectWatchStatus | undefined, b: ProjectWatchStatus | undefined): boolean {
  if (a === b) return true;
  if (!a || !b || a.kind !== b.kind) return false;
  switch (a.kind) {
    case 'watching':
      return b.kind === 'watching' && a.workspaceId === b.workspaceId;
    case 'resyncing':
      return b.kind === 'resyncing' && sameResyncCause(a.cause, b.cause);
    case 'partial':
      return (
        b.kind === 'partial' && a.watching === b.watching && a.unavailable === b.unavailable && a.detail === b.detail
      );
    case 'unavailable':
      return b.kind === 'unavailable' && a.detail === b.detail;
    case 'idle':
      return b.kind === 'idle' && a.detail === b.detail;
  }
}

function sameWatchMap(a: Record<string, ProjectWatchStatus>, b: Record<string, ProjectWatchStatus>): boolean {
  const keysA = Object.keys(a);
  const keysB = Object.keys(b);
  if (keysA.length !== keysB.length) return false;
  return keysA.every((k) => sameWatchStatus(a[k], b[k]));
}

/** 基于统一 `watchCoalesce` 的项目识别订阅控制器：清单变更经防抖单飞合流自动重读，并与目录级监听状态共用唯一求解源。 */
export function createProjectIdentificationFeed(options: IdentificationFeedOptions): IdentificationFeed {
  const workspaceIds = options.project.workspaces.map((w) => w.workspace.id);
  let baseByWorkspace: Record<string, ProjectWatchStatus> | undefined = options.initialWatchStatusesByWorkspace
    ? { ...options.initialWatchStatusesByWorkspace }
    : undefined;
  let fallbackStatus: ProjectWatchStatus | undefined =
    options.initialWatchStatus ??
    (options.initialWatchState ? watchStatusFromState(options.initialWatchState) : undefined);
  let resyncCauseByWorkspace: Record<string, ResyncCause> = {};

  const compute = (): ResolvedProjectWatch =>
    resolveProjectWatchStatuses({
      workspaceIds,
      baseByWorkspace,
      fallbackStatus,
      resyncCauseByWorkspace,
    });

  let current: ResolvedProjectWatch = compute();

  const emitResolved = () => {
    const next = compute();
    const statusChanged = !sameWatchStatus(current.status, next.status);
    const mapChanged = !sameWatchMap(current.byWorkspace, next.byWorkspace);
    current = next;
    if (statusChanged) options.onWatchStatus?.(next.status);
    if (statusChanged || mapChanged) options.onWatchStatuses?.(next);
  };

  const settleRefresh = () => {
    resyncCauseByWorkspace = clearSettledResyncCauses(resyncCauseByWorkspace);
    emitResolved();
    options.onRefreshSettled?.();
  };

  const coalescer: WatchCoalescer = createWatchCoalescer<ProjectIdentification>({
    read: () => options.identify(options.project.project.id),
    onValue: (value) => {
      options.onUpdate(value);
      settleRefresh();
    },
    onError: (error) => {
      options.onError(error);
      settleRefresh();
    },
    delayMs: options.delayMs,
  });

  return {
    refresh() {
      coalescer.refresh();
    },
    fileEvent(event: FileWatchEvent) {
      const nextResync = applyFileWatchEventToResyncCauses(resyncCauseByWorkspace, options.project, event);
      if (nextResync !== resyncCauseByWorkspace) {
        resyncCauseByWorkspace = nextResync;
        emitResolved();
      }
      if (shouldRefreshIdentification(options.project, event)) {
        coalescer.schedule();
      }
    },
    watchState(state: WatchState) {
      const next = watchStatusFromState(state);
      if (state.state !== 'notWatching' && (baseByWorkspace !== undefined || workspaceIds.length > 1)) {
        baseByWorkspace = { ...(baseByWorkspace ?? {}), [state.workspaceId]: next };
        fallbackStatus = undefined;
      } else {
        baseByWorkspace = undefined;
        fallbackStatus = next;
      }
      if (state.state === 'watching') {
        resyncCauseByWorkspace = clearRecoveredFailedResyncCauses(resyncCauseByWorkspace, [state.workspaceId]);
      }
      emitResolved();
    },
    watchStatus(nextStatus: ProjectWatchStatus) {
      baseByWorkspace = undefined;
      fallbackStatus = nextStatus;
      if (nextStatus.kind === 'watching') {
        resyncCauseByWorkspace = clearRecoveredFailedResyncCauses(resyncCauseByWorkspace, workspaceIds);
      }
      emitResolved();
    },
    watchStatusesByWorkspace(byWorkspace: Record<string, ProjectWatchStatus>) {
      baseByWorkspace = { ...byWorkspace };
      fallbackStatus = undefined;
      const recovered = Object.entries(byWorkspace)
        .filter(([, entry]) => entry.kind === 'watching')
        .map(([id]) => id);
      if (recovered.length > 0) {
        resyncCauseByWorkspace = clearRecoveredFailedResyncCauses(resyncCauseByWorkspace, recovered);
      }
      emitResolved();
    },
    cancel() {
      resyncCauseByWorkspace = {};
      coalescer.cancel();
    },
  };
}

// —— 识别摘要投影 ——

export function formatIdentifiedAt(timestampMs: number): string {
  if (!Number.isFinite(timestampMs) || timestampMs <= 0) return '时间未知';
  return new Date(timestampMs).toLocaleString('zh-CN');
}

export function formatPermille(permille: number): string {
  const clamped = Math.max(0, Math.min(1000, permille));
  return `${(clamped / 10).toFixed(1)}%`;
}

export type ProvenanceItemView = {
  value: string;
  sourceFile: string;
  identifiedAtText: string;
};

export type PackageManagerView = {
  tone: ViewTone;
  label: string;
  detail: string;
  sourceFile: string | null;
  identifiedAtText: string;
};

export type ScriptItemView = {
  name: string;
  value: string;
  sourceFile: string;
  identifiedAtText: string;
};

export type GitRemoteItemView = {
  name: string;
  value: string;
  sourceFile: string;
  identifiedAtText: string;
};

export type LanguageItemView = {
  value: string;
  files: number;
  percentText: string;
  sourceFile: string;
  identifiedAtText: string;
};

export type LanguageBreakdownView = {
  items: LanguageItemView[];
  summaryText: string;
  truncationNotice: string | null;
  unreadableNotice: string | null;
  sourceFile: string;
  identifiedAtText: string;
};

export type IssueItemView = {
  sourceFile: string;
  reason: string;
  identifiedAtText: string;
};

export type WorkspaceIdentificationView =
  | {
      workspaceId: string;
      label: string;
      rootPath: string;
      identifiedAtText: string;
      available: false;
      unavailableTitle: string;
      unavailableDetail: string;
    }
  | {
      workspaceId: string;
      label: string;
      rootPath: string;
      identifiedAtText: string;
      available: true;
      ecosystem: 'tsJs' | 'other';
      ecosystemLabel: string;
      packageName: ProvenanceItemView | null;
      packageManager: PackageManagerView;
      frameworks: ProvenanceItemView[];
      frameworksEmptyLabel: string;
      frameworksNote: string | null;
      jsConfigs: ProvenanceItemView[];
      runtimeConstraints: ProvenanceItemView[];
      scripts: ScriptItemView[];
      gitRemotes: GitRemoteItemView[];
      languages: LanguageBreakdownView;
      issues: IssueItemView[];
    };

export type ProjectIdentificationView = {
  ready: boolean;
  emptyMessage: string | null;
  identifiedAtText: string | null;
  packageManagerNote: string;
  readOnlyNote: string;
  workspaces: WorkspaceIdentificationView[];
};

function mapFact(fact: IdentifiedFact): ProvenanceItemView {
  return {
    value: fact.value,
    sourceFile: fact.sourceFile,
    identifiedAtText: formatIdentifiedAt(fact.identifiedAt),
  };
}

function mapScript(script: IdentifiedScript): ScriptItemView {
  return {
    name: script.name,
    value: script.value,
    sourceFile: script.sourceFile,
    identifiedAtText: formatIdentifiedAt(script.identifiedAt),
  };
}

function mapRemote(remote: IdentifiedGitRemote): GitRemoteItemView {
  return {
    name: remote.name,
    value: remote.value,
    sourceFile: remote.sourceFile,
    identifiedAtText: formatIdentifiedAt(remote.identifiedAt),
  };
}

function mapIssue(issue: IdentificationIssue): IssueItemView {
  return {
    sourceFile: issue.sourceFile,
    reason: issue.reason,
    identifiedAtText: formatIdentifiedAt(issue.identifiedAt),
  };
}

function mapPackageManager(pm: PackageManagerFact, ecosystem: 'tsJs' | 'other'): PackageManagerView {
  const identifiedAtText = formatIdentifiedAt(pm.identifiedAt);
  switch (pm.state) {
    case 'identified': {
      const label = pm.declared ? `${pm.value}（${pm.declared}）` : pm.value;
      const detail = pm.declared
        ? `来自 package.json 的 packageManager 字段。`
        : `来自锁文件：${pm.lockfiles.join('、')}。`;
      return {
        tone: 'ok',
        label,
        detail,
        sourceFile: pm.sourceFile,
        identifiedAtText,
      };
    }
    case 'ambiguous':
      return {
        tone: 'active',
        label: '未确定',
        detail: pm.reason,
        sourceFile: pm.sourceFile,
        identifiedAtText,
      };
    case 'unidentified':
      return {
        tone: 'muted',
        label: UNIDENTIFIED_LABEL,
        detail:
          ecosystem === 'other'
            ? '非 TS/JS 生态不猜测包管理器，保持「未识别」。'
            : '未找到 packageManager 字段或 JS 锁文件。',
        sourceFile: null,
        identifiedAtText,
      };
  }
}

function mapLanguages(breakdown: LanguageBreakdown): LanguageBreakdownView {
  const items: LanguageItemView[] = breakdown.languages.map((lang) => ({
    value: lang.value,
    files: lang.files,
    percentText: formatPermille(lang.permille),
    sourceFile: lang.sourceFile,
    identifiedAtText: formatIdentifiedAt(lang.identifiedAt),
  }));
  const summaryText =
    breakdown.scannedFiles === 0
      ? '目录内尚无普通文件（已排除 .git、node_modules 与忽略规则命中项）。'
      : `已扫描 ${breakdown.scannedFiles} 个文件，其中 ${breakdown.recognizedFiles} 个归入已知语言（已排除 .git、node_modules 与忽略规则命中项）。`;

  let truncationNotice: string | null = null;
  if (breakdown.truncated === 'fileLimit') {
    truncationNotice = `${TRUNCATED_SCAN_LABEL}：已达到文件数上限（最多 ${breakdown.maxFiles} 个文件），语言占比基于前 ${breakdown.scannedFiles} 个已扫描文件。`;
  } else if (breakdown.truncated === 'timeLimit') {
    const seconds = (breakdown.maxDurationMs / 1000).toFixed(1);
    truncationNotice = `${TRUNCATED_SCAN_LABEL}：已达到扫描时间上限（${seconds} 秒），语言占比基于已扫描的 ${breakdown.scannedFiles} 个文件。`;
  }

  const unreadableNotice =
    breakdown.unreadableEntries > 0 ? `扫描期间有 ${breakdown.unreadableEntries} 个目录项无法读取，已如实跳过。` : null;

  return {
    items,
    summaryText,
    truncationNotice,
    unreadableNotice,
    sourceFile: breakdown.sourceFile,
    identifiedAtText: formatIdentifiedAt(breakdown.identifiedAt),
  };
}

export function describeWorkspaceIdentification(workspace: WorkspaceIdentification): WorkspaceIdentificationView {
  const identifiedAtText = formatIdentifiedAt(workspace.identifiedAt);
  if (workspace.status.state === 'unavailable') {
    const { problem } = workspace.status;
    return {
      workspaceId: workspace.workspaceId,
      label: workspace.label,
      rootPath: workspace.rootPath,
      identifiedAtText,
      available: false,
      unavailableTitle: problem.kind === 'osDenied' ? '权限不足' : '目录不可用',
      unavailableDetail: problemText(problem),
    };
  }

  const s = workspace.status;
  const ecosystemLabel = s.ecosystem === 'tsJs' ? 'TS / JS 生态' : '非 TS / JS 生态（仅报告语言占比与 Git 远端）';

  return {
    workspaceId: workspace.workspaceId,
    label: workspace.label,
    rootPath: workspace.rootPath,
    identifiedAtText,
    available: true,
    ecosystem: s.ecosystem,
    ecosystemLabel,
    packageName: s.packageName ? mapFact(s.packageName) : null,
    packageManager: mapPackageManager(s.packageManager, s.ecosystem),
    frameworks: s.frameworks.map(mapFact),
    frameworksEmptyLabel: UNIDENTIFIED_LABEL,
    frameworksNote: s.ecosystem === 'other' ? '非 TS/JS 生态仅报告语言占比与 Git 远端，不猜测框架。' : null,
    jsConfigs: s.jsConfigs.map(mapFact),
    runtimeConstraints: s.runtimeConstraints.map(mapFact),
    scripts: s.scripts.map(mapScript),
    gitRemotes: s.gitRemotes.map(mapRemote),
    languages: mapLanguages(s.languages),
    issues: s.issues.map(mapIssue),
  };
}

export function buildProjectIdentificationView(
  identification: ProjectIdentification | null | undefined,
): ProjectIdentificationView {
  if (identification === undefined) {
    return {
      ready: false,
      emptyMessage: '正在只读识别项目清单与目录结构…',
      identifiedAtText: null,
      packageManagerNote: PACKAGE_MANAGER_DEFAULT_NOTE,
      readOnlyNote: IDENTIFICATION_READONLY_NOTE,
      workspaces: [],
    };
  }
  if (identification === null) {
    return {
      ready: false,
      emptyMessage: '尚未选择项目，无法展示识别结果。',
      identifiedAtText: null,
      packageManagerNote: PACKAGE_MANAGER_DEFAULT_NOTE,
      readOnlyNote: IDENTIFICATION_READONLY_NOTE,
      workspaces: [],
    };
  }
  const workspaces = identification.workspaces.map(describeWorkspaceIdentification);
  return {
    ready: true,
    emptyMessage: workspaces.length === 0 ? '该项目当前没有活动的工作目录。' : null,
    identifiedAtText: formatIdentifiedAt(identification.identifiedAt),
    packageManagerNote: PACKAGE_MANAGER_DEFAULT_NOTE,
    readOnlyNote: IDENTIFICATION_READONLY_NOTE,
    workspaces,
  };
}

export type ProjectWorkspaceRow = {
  id: string;
  label: string;
  rootPath: string;
  isActive: boolean;
  status: ReturnType<typeof describeDirectory>;
};

/** 供「工作目录」默认容器展示项目当前登记的活动工作目录（票 149 将接入添加／重定位／说明文件开关／移除）。 */
export function describeProjectWorkspaces(project: ProjectView): ProjectWorkspaceRow[] {
  return project.workspaces.map((entry) => {
    const trimmed = trimTrailingSlash(entry.workspace.rootPath);
    const slash = trimmed.lastIndexOf('/');
    const label = slash >= 0 && slash < trimmed.length - 1 ? trimmed.slice(slash + 1) : entry.workspace.rootPath;
    return {
      id: entry.workspace.id,
      label,
      rootPath: entry.workspace.rootPath,
      isActive: project.project.activeWorkspaceId === entry.workspace.id,
      status: describeDirectory(entry.directory),
    };
  });
}
