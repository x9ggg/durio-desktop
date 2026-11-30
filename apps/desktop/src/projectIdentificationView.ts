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

/** 将宿主 `watch_project` 返回的多根监听状态投影为项目总状态与每目录状态（复用 `editorView.aggregateSync` 唯一聚合源）。 */
export function watchStatusesFromProjectWatch(state: ProjectWatchState): {
  status: ProjectWatchStatus;
  byWorkspace: Record<string, ProjectWatchStatus>;
} {
  const syncByWorkspace: Record<string, SyncState> = {};
  const byWorkspace: Record<string, ProjectWatchStatus> = {};
  for (const entry of state.workspaces) {
    const wsStatus = watchStatusFromState(entry.state);
    byWorkspace[entry.workspaceId] = wsStatus;
    syncByWorkspace[entry.workspaceId] =
      wsStatus.kind === 'watching'
        ? { kind: 'watching' }
        : wsStatus.kind === 'unavailable'
          ? { kind: 'unavailable', detail: wsStatus.detail }
          : { kind: 'idle' };
  }
  return {
    status: watchStatusFromSync(aggregateSync(syncByWorkspace)),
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

export function watchStatusAfterEvent(
  current: ProjectWatchStatus,
  project: ProjectView | null | undefined,
  event: FileWatchEvent,
): ProjectWatchStatus {
  if (!project?.workspaces.some((w) => w.workspace.id === event.workspaceId)) {
    return current;
  }
  if (event.kind === 'resync') {
    if (event.cause.kind === 'failed') {
      return { kind: 'unavailable', detail: event.cause.detail };
    }
    return { kind: 'resyncing', cause: event.cause };
  }
  if (current.kind === 'idle' || current.kind === 'unavailable') {
    return { kind: 'watching', workspaceId: event.workspaceId };
  }
  return current;
}

export function watchStatusAfterRefreshSettled(
  current: ProjectWatchStatus,
  settledBase: WatchState | ProjectWatchStatus | undefined,
): ProjectWatchStatus {
  if (current.kind === 'unavailable') return current;
  if (settledBase) {
    const resolved = 'kind' in settledBase ? settledBase : watchStatusFromState(settledBase);
    if (resolved.kind === 'resyncing') return current.kind === 'resyncing' ? current : resolved;
    return resolved;
  }
  if (current.kind === 'resyncing') return { kind: 'watching' };
  return current;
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
  onRefreshSettled?: () => void;
  initialWatchState?: WatchState;
  initialWatchStatus?: ProjectWatchStatus;
  delayMs?: number;
};

export type IdentificationFeed = {
  refresh: () => void;
  fileEvent: (event: FileWatchEvent) => void;
  watchState: (state: WatchState) => void;
  watchStatus: (status: ProjectWatchStatus) => void;
  cancel: () => void;
};

/** 基于统一 `watchCoalesce` 的项目识别订阅控制器：清单变更经防抖单飞合流自动重读，不重叠也不丢更新。 */
export function createProjectIdentificationFeed(options: IdentificationFeedOptions): IdentificationFeed {
  let latestBaseStatus: ProjectWatchStatus | undefined =
    options.initialWatchStatus ??
    (options.initialWatchState ? watchStatusFromState(options.initialWatchState) : undefined);
  let status: ProjectWatchStatus = latestBaseStatus ?? { kind: 'idle' };
  let resyncPending = false;

  const emitStatus = (next: ProjectWatchStatus) => {
    status = next;
    options.onWatchStatus?.(next);
  };

  const applyBaseStatus = (nextBase: ProjectWatchStatus) => {
    latestBaseStatus = nextBase;
    if (nextBase.kind === 'unavailable' || nextBase.kind === 'partial') {
      resyncPending = false;
      emitStatus(nextBase);
      return;
    }
    if (nextBase.kind === 'resyncing') {
      if (status.kind === 'resyncing' && status.cause && !nextBase.cause) return;
      emitStatus(nextBase);
      return;
    }
    if (resyncPending && status.kind === 'resyncing') {
      return;
    }
    emitStatus(nextBase);
  };

  const settleRefresh = () => {
    resyncPending = false;
    emitStatus(watchStatusAfterRefreshSettled(status, latestBaseStatus));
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
      if (options.project.workspaces.some((w) => w.workspace.id === event.workspaceId)) {
        if (event.kind === 'resync' && event.cause.kind === 'failed') {
          resyncPending = false;
          latestBaseStatus = {
            kind: 'unavailable',
            detail: event.cause.detail,
          };
        } else if (event.kind === 'resync') {
          resyncPending = true;
          if (!latestBaseStatus || latestBaseStatus.kind === 'idle' || latestBaseStatus.kind === 'unavailable') {
            latestBaseStatus = { kind: 'watching', workspaceId: event.workspaceId };
          }
        } else if (!latestBaseStatus || latestBaseStatus.kind === 'idle' || latestBaseStatus.kind === 'unavailable') {
          latestBaseStatus = { kind: 'watching', workspaceId: event.workspaceId };
        }
      }
      const nextStatus = watchStatusAfterEvent(status, options.project, event);
      if (nextStatus !== status) emitStatus(nextStatus);
      if (shouldRefreshIdentification(options.project, event)) {
        coalescer.schedule();
      }
    },
    watchState(state: WatchState) {
      applyBaseStatus(watchStatusFromState(state));
    },
    watchStatus(nextStatus: ProjectWatchStatus) {
      applyBaseStatus(nextStatus);
    },
    cancel() {
      resyncPending = false;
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
