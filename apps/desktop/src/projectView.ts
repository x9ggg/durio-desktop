// 多项目侧栏、排序、归档确认（Q6）、已归档恢复（Q2）与窗口标题同步（票 143；规格 141 §1.3）。
// 展示结论全部来自宿主返回的项目、Workspace 与活跃执行资源，界面不暴露内部 UUID。
import type {
  ArchiveProjectOutcome,
  OpenWorkspace,
  Project,
  ProjectActiveResource,
  ProjectActiveResourceKind,
  ProjectView,
  RunPage,
  RunSummary,
  StopAnswer,
  TerminalAnswer,
  WorkspaceView,
} from '@durio/protocol';
import { describeRun, runRow, stopAnswerLine, turnText, type Tone } from './runView.ts';
import type { ActionMenuItem } from './ui/index.ts';
import { describeDirectory, openNotice, type Notice } from './workspaceView.ts';

export const ARCHIVE_CONTINUES_NOTE = '归档不会停止这些执行，可在监督入口／已归档视图继续查看与停止。';

export const MAX_PROJECT_NAME_CHARS = 200;

export const ACTIVE_RESOURCE_KIND_LABEL: Record<ProjectActiveResourceKind, string> = {
  run: '进行中的 Run',
  pausedRun: '已暂停的 Run',
  terminal: '运行中的终端',
  backgroundJob: '后台作业',
};

/** 窗口标题：有当前项目时为 `<项目名> — durio`，无项目时为 `durio`。 */
export function windowTitle(project: Project | ProjectView | null | undefined): string {
  if (!project) return 'durio';
  const name = ('project' in project ? project.project.name : project.name).trim();
  return name ? `${name} — durio` : 'durio';
}

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** 同步网页标题与 macOS 原生窗口标题；非 Tauri 运行时或未授权时安全降级不报错。 */
export async function syncWindowTitle(title: string, setNativeTitle?: (next: string) => Promise<void>): Promise<void> {
  if (typeof document !== 'undefined') document.title = title;
  if (setNativeTitle) {
    try {
      await setNativeTitle(title);
    } catch {
      // 非 Tauri 环境或原生窗口标题权限尚未授予时不中断工作台。
    }
    return;
  }
  if (!isTauriRuntime()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().setTitle(title);
  } catch {
    // 忽略窗口标题同步异常（例如非 Tauri 环境或能力未开启）。
  }
}

/** 从绝对路径取可读目录名。 */
export function workspaceDirName(rootPath: string): string {
  const trimmed = rootPath.replace(/\/+$/, '');
  const slash = trimmed.lastIndexOf('/');
  const base = slash >= 0 ? trimmed.slice(slash + 1) : trimmed;
  return base || rootPath || '未命名目录';
}

/** 项目的主 Workspace：优先当前选中的活动 Workspace，否则取首个登记的 Workspace。 */
export function primaryWorkspace(project: ProjectView): WorkspaceView | undefined {
  return project.activeWorkspace ?? project.workspaces[0];
}

/** 项目 Workspace 路径摘要：单根显示完整路径，多根显示「<首目录名> 等 N 个工作目录」。 */
export function projectWorkspaceSummary(project: ProjectView): string {
  if (project.workspaces.length === 0) return '暂无工作目录';
  const first = project.workspaces[0]!;
  if (project.workspaces.length === 1) return first.workspace.rootPath;
  return `${workspaceDirName(first.workspace.rootPath)} 等 ${project.workspaces.length} 个工作目录`;
}

/** 项目目录可用性徽标（复用 workspaceView.describeDirectory 唯一判定源）：`权限不足` 或 `目录不可用`。 */
export function projectDirectoryBadge(project: ProjectView): { tone: Tone; label: string } | undefined {
  const primary = primaryWorkspace(project);
  const ordered = primary ? [primary, ...project.workspaces.filter((w) => w !== primary)] : project.workspaces;
  let fallback: { tone: Tone; label: string } | undefined;
  for (const ws of ordered) {
    if (ws.directory.state === 'available') continue;
    const described = describeDirectory(ws.directory);
    if (ws.directory.problem.kind === 'osDenied') {
      return { tone: described.tone, label: described.label };
    }
    fallback ??= { tone: described.tone, label: described.label };
  }
  return fallback;
}

export function formatLastOpened(timestamp: number): string {
  return timestamp > 0 ? new Date(timestamp).toLocaleString('zh-CN') : '尚未打开';
}

/** 活动项目排序：置顶优先（按置顶时刻升序），其余按 `lastOpenedAt DESC`。 */
export function sortActiveProjects(projects: ProjectView[]): ProjectView[] {
  return projects
    .filter((item) => item.project.archivedAt === null)
    .slice()
    .sort((a, b) => {
      const aPinned = a.project.pinnedAt !== null;
      const bPinned = b.project.pinnedAt !== null;
      if (aPinned !== bPinned) return aPinned ? -1 : 1;
      if (aPinned && bPinned && a.project.pinnedAt !== b.project.pinnedAt) {
        return a.project.pinnedAt! - b.project.pinnedAt!;
      }
      if (a.project.lastOpenedAt !== b.project.lastOpenedAt) {
        return b.project.lastOpenedAt - a.project.lastOpenedAt;
      }
      return b.project.createdAt - a.project.createdAt;
    });
}

/** 已归档项目排序：按归档时刻倒序。 */
export function sortArchivedProjects(projects: ProjectView[]): ProjectView[] {
  return projects
    .filter((item) => item.project.archivedAt !== null)
    .slice()
    .sort((a, b) => {
      const aAt = a.project.archivedAt ?? 0;
      const bAt = b.project.archivedAt ?? 0;
      if (aAt !== bAt) return bAt - aAt;
      return b.project.lastOpenedAt - a.project.lastOpenedAt;
    });
}

export function splitProjects(projects: ProjectView[]): { active: ProjectView[]; archived: ProjectView[] } {
  return {
    active: sortActiveProjects(projects),
    archived: sortArchivedProjects(projects),
  };
}

export type ProjectNameValidation = { valid: true; normalized: string } | { valid: false; error: string };

/** 项目名称边界校验唯一实现（与宿主 `store/projects.rs` 一致）：去首尾空白，拒绝空名、控制字符与超长名称。 */
export function validateProjectNameDraft(raw: string): ProjectNameValidation {
  const normalized = raw.trim();
  if (normalized.length === 0) return { valid: false, error: '项目名称不能为空' };
  for (const ch of normalized) {
    const code = ch.codePointAt(0) ?? 0;
    if (code <= 0x1f || (code >= 0x7f && code <= 0x9f)) {
      return { valid: false, error: '项目名称不能包含控制字符' };
    }
  }
  if (Array.from(normalized).length > MAX_PROJECT_NAME_CHARS) {
    return { valid: false, error: `项目名称不能超过 ${MAX_PROJECT_NAME_CHARS} 个字符` };
  }
  return { valid: true, normalized };
}

/** 重命名输入预校验（返回错误信息或 undefined）；最终仍由宿主裁定。 */
export function validateProjectNameInput(raw: string): string | undefined {
  const checked = validateProjectNameDraft(raw);
  return checked.valid ? undefined : checked.error;
}

export type ProjectRowView = {
  id: string;
  name: string;
  current: boolean;
  pinned: boolean;
  workspaceSummary: string;
  primaryWorkspaceId: string | undefined;
  lastOpened: string;
  badge: { tone: Tone; label: string } | undefined;
  branch: string | null | undefined;
  archivedAt: string | undefined;
  workspaceCount: number;
};

/** 侧栏与 QuickOpen `#` 共用的项目行展示模型；不把内部 UUID 放入可见文本字段。 */
export function projectRowView(
  view: ProjectView,
  currentProjectId: string | undefined,
  branch?: string | null,
): ProjectRowView {
  const primary = primaryWorkspace(view);
  return {
    id: view.project.id,
    name: view.project.name,
    current: view.project.id === currentProjectId,
    pinned: view.project.pinnedAt !== null,
    workspaceSummary: projectWorkspaceSummary(view),
    primaryWorkspaceId: primary?.workspace.id,
    lastOpened: formatLastOpened(view.project.lastOpenedAt),
    badge: projectDirectoryBadge(view),
    branch,
    archivedAt: view.project.archivedAt !== null ? formatLastOpened(view.project.archivedAt) : undefined,
    workspaceCount: view.workspaces.length,
  };
}

export function projectRowTooltip(row: Pick<ProjectRowView, 'name' | 'workspaceSummary' | 'pinned' | 'badge'>): string {
  const parts = [row.name];
  if (row.pinned) parts.push('已置顶');
  if (row.badge) parts.push(row.badge.label);
  parts.push(row.workspaceSummary);
  return parts.join(' · ');
}

export type ProjectMenuActions = {
  onOpenProject?: () => void;
  onTogglePin: () => void;
  onStartRename: () => void;
  onArchive: () => void;
};

export type ProjectMenuSource = 'more' | 'context';

export type ProjectMenuState = {
  source: ProjectMenuSource;
  left: number;
  top: number;
};

export type ProjectMenuViewport = {
  width: number;
  height: number;
};

export type ProjectMenuTrigger = {
  source: ProjectMenuSource;
  x: number;
  y: number;
  menuWidth: number;
  menuHeight: number;
  viewport: ProjectMenuViewport;
  busy: boolean;
  renaming: boolean;
};

export function buildProjectMenuItems(
  row: Pick<ProjectRowView, 'pinned'>,
  actions: ProjectMenuActions,
  options?: { disabled?: boolean },
): ActionMenuItem[] {
  const disabled = Boolean(options?.disabled);
  const items: ActionMenuItem[] = [];
  if (actions.onOpenProject) {
    items.push({
      id: 'open-project',
      label: '打开项目页',
      icon: 'external',
      disabled,
      onSelect: actions.onOpenProject,
    });
  }
  items.push(
    {
      id: 'toggle-pin',
      label: row.pinned ? '取消置顶' : '置顶',
      icon: 'star',
      disabled,
      onSelect: actions.onTogglePin,
    },
    { id: 'rename', label: '重命名', icon: 'pencil', disabled, onSelect: actions.onStartRename },
    { kind: 'separator', id: 'sep-archive' },
    { id: 'archive', label: '归档项目', icon: 'archive', danger: true, disabled, onSelect: actions.onArchive },
  );
  return items;
}

function clampCoord(pos: number, size: number, viewport: number, margin: number): number {
  const max = Math.max(margin, viewport - size - margin);
  return Math.min(Math.max(pos, margin), max);
}

export function clampMenuPosition(
  x: number,
  y: number,
  menuWidth: number,
  menuHeight: number,
  viewportWidth: number,
  viewportHeight: number,
  margin = 8,
): { left: number; top: number } {
  return {
    left: clampCoord(x, menuWidth, viewportWidth, margin),
    top: clampCoord(y, menuHeight, viewportHeight, margin),
  };
}

/** 侧栏项目操作菜单开关与位置状态转移：重复点击 `⋯` 时收起，busy/renaming 时禁止打开。 */
export function nextProjectMenuState(
  current: ProjectMenuState | null,
  trigger: ProjectMenuTrigger,
): ProjectMenuState | null {
  if (trigger.busy || trigger.renaming) return null;
  if (trigger.source === 'more' && current?.source === 'more') return null;
  const pos = clampMenuPosition(
    trigger.x,
    trigger.y,
    trigger.menuWidth,
    trigger.menuHeight,
    trigger.viewport.width,
    trigger.viewport.height,
  );
  return { source: trigger.source, left: pos.left, top: pos.top };
}

/** 当项目进入 busy 或 renaming 状态时自动关闭已打开的操作菜单。 */
export function reconcileProjectMenuState(
  current: ProjectMenuState | null,
  opts: { busy: boolean; renaming: boolean },
): ProjectMenuState | null {
  if (!current || opts.busy || opts.renaming) return null;
  return current;
}

export type ArchiveConfirmResourceRow = {
  key: string;
  kindLabel: string;
  label: string;
  workspaceRoot: string;
  detail: string;
};

export type ArchiveConfirmView = {
  title: string;
  note: string;
  resources: ArchiveConfirmResourceRow[];
  confirmLabel: string;
  cancelLabel: string;
};

/** 归档活跃资源确认框（Q6）：逐项列出运行中／暂停 Run、终端与后台作业，不暴露内部 UUID。 */
export function archiveConfirmView(project: Project, activeResources: ProjectActiveResource[]): ArchiveConfirmView {
  return {
    title: `归档项目「${project.name}」？`,
    note: ARCHIVE_CONTINUES_NOTE,
    resources: activeResources.map((resource) => ({
      key: `${resource.kind}:${resource.id}`,
      kindLabel: ACTIVE_RESOURCE_KIND_LABEL[resource.kind],
      label: resource.label,
      workspaceRoot: resource.workspaceRoot,
      detail: resource.detail,
    })),
    confirmLabel: '确认归档项目',
    cancelLabel: '取消',
  };
}

/** 已归档视图中一条活跃资源是否可直接调用停止命令。 */
export function archivedResourceActions(resource: ProjectActiveResource): {
  canStop: boolean;
  stopKind?: 'run' | 'terminal';
} {
  if (resource.kind === 'run' || resource.kind === 'pausedRun') return { canStop: true, stopKind: 'run' };
  if (resource.kind === 'terminal') return { canStop: true, stopKind: 'terminal' };
  return { canStop: false };
}

export type ArchivedStopOutcome = { ok: boolean; tone: Tone; text: string };

/** 已归档视图停止 Run 的结果说明（复用 runView.stopAnswerLine 唯一判定源）。 */
export function archivedRunStopResult(label: string, answer: StopAnswer): ArchivedStopOutcome {
  const line = stopAnswerLine(answer);
  return {
    ok: true,
    tone: answer.kind === 'ended' ? 'active' : line.tone,
    text: `${label}：${line.text}`,
  };
}

/** 已归档视图停止终端的结果说明：宿主拒绝或未落盘时如实回报，不伪报成功。 */
export function archivedTerminalStopResult(label: string, answer: TerminalAnswer): ArchivedStopOutcome {
  if (answer.kind === 'refused') {
    return { ok: false, tone: 'err', text: `无法停止终端「${label}」：${answer.detail}` };
  }
  if (answer.kind === 'attemptedUnpersisted') {
    return { ok: true, tone: 'active', text: `已尝试停止终端「${label}」（请求未落盘）：${answer.detail}` };
  }
  return { ok: true, tone: 'ok', text: `已请求停止终端：${label}` };
}

export type ArchivedRunRow = {
  id: string;
  input: string;
  tone: Tone;
  statusLabel: string;
  turnLabel: string;
  acceptedAtText: string;
  workspaceLabel: string;
  workspaceRemoved: boolean;
  removedBadge?: string;
};

/** 按项目维度查询已归档项目的全部历史 Run（含已软移除工作目录的历史 Run，绝不按活动工作目录过滤丢弃）。 */
export async function loadArchivedProjectRuns(
  listRuns: (args: { projectId: string; workspaceId: null; after: null }) => Promise<RunPage>,
  projectId: string,
): Promise<RunSummary[]> {
  const page = await listRuns({ projectId, workspaceId: null, after: null });
  return page.runs;
}

/** 已归档历史面板中的单条 Run 展示模型（复用 `runView.ts` 的状态、轮次、清理文案与工作目录徽标）。 */
export function archivedRunRow(run: RunSummary): ArchivedRunRow {
  const row = runRow(run, undefined, false, true);
  const status = describeRun(run.status, run.lastAttemptUnreachable);
  const workspaceLabel = row.workspaceBadge?.label ?? run.workspaceLabel ?? workspaceDirName(run.workspaceRoot);
  return {
    id: run.id,
    input: row.input || '（无输入内容）',
    tone: status.tone,
    statusLabel: row.label,
    turnLabel: turnText(run.turnSeq),
    acceptedAtText: formatLastOpened(run.acceptedAt),
    workspaceLabel,
    workspaceRemoved: run.workspaceRemoved,
    ...(run.workspaceRemoved ? { removedBadge: 'Workspace 已移除' } : {}),
  };
}

export type ArchiveConfirmation = {
  project: Project;
  activeResources: ProjectActiveResource[];
};

export type ProjectsState = {
  projects: ProjectView[];
  /** undefined 表示尚未读回；null 表示无活动项目（欢迎态）。 */
  current: ProjectView | null | undefined;
  opening: boolean;
  busy: boolean;
  notice?: Notice;
  error?: string;
  archiveConfirm?: ArchiveConfirmation;
  archivedActive: Record<string, ProjectActiveResource[]>;
};

export type ProjectsHost = {
  list: (includeArchived: boolean) => Promise<ProjectView[]>;
  current: () => Promise<ProjectView | null>;
  openFolder: () => Promise<OpenWorkspace>;
  takeRequested?: () => Promise<OpenWorkspace | null>;
  switchProject: (projectId: string) => Promise<ProjectView>;
  selectWorkspace: (workspaceId: string) => Promise<ProjectView>;
  renameProject: (projectId: string, name: string) => Promise<ProjectView>;
  pinProject: (projectId: string, pinned: boolean) => Promise<ProjectView>;
  archiveProject: (projectId: string, confirmed: boolean) => Promise<ArchiveProjectOutcome>;
  unarchiveProject: (projectId: string) => Promise<ProjectView>;
};

export function initialProjectsState(): ProjectsState {
  return {
    projects: [],
    current: undefined,
    opening: false,
    busy: false,
    archivedActive: {},
  };
}

/** 多项目工作台控制器：维护项目列表、当前项目、打开目录、切换、重命名、置顶、归档确认与恢复。 */
export function followProjects(host: ProjectsHost, render: (state: ProjectsState) => void) {
  let state: ProjectsState = initialProjectsState();
  let seq = 0;
  let requested = false;
  const transitioning = new Set<string>();
  const archivedReads = new Map<string, Promise<void>>();

  const update = (change: Partial<ProjectsState>) => {
    state = { ...state, ...change };
    render(state);
  };

  const isArchived = (projectId: string) =>
    state.projects.some((item) => item.project.id === projectId && item.project.archivedAt !== null);

  const waitForArchivedReads = async (projectId?: string) => {
    if (projectId !== undefined) {
      while (archivedReads.has(projectId)) {
        await archivedReads.get(projectId);
      }
      return;
    }
    while (archivedReads.size > 0) {
      await Promise.all([...archivedReads.values()]);
    }
  };

  const syncList = async (token: number) => {
    const projects = await host.list(true);
    if (token !== seq) return;
    update({ projects, error: undefined });
  };

  const acceptOpen = async (outcome: OpenWorkspace) => {
    const notice = openNotice(outcome);
    if (outcome.outcome === 'opened') {
      const token = ++seq;
      const [current, projects] = await Promise.all([host.current(), host.list(true)]);
      if (token === seq) {
        const nextArchivedActive = { ...state.archivedActive };
        delete nextArchivedActive[outcome.project.id];
        update({ current, projects, notice, error: undefined, archivedActive: nextArchivedActive });
      }
      return;
    }
    update({ notice });
  };

  const drainRequests = async () => {
    const take = host.takeRequested;
    if (!take) return;
    requested = true;
    if (state.opening) return;
    update({ opening: true });
    try {
      await waitForArchivedReads();
      while (requested) {
        requested = false;
        for (let outcome = await take(); outcome; outcome = await take()) {
          await acceptOpen(outcome);
        }
      }
    } catch (error) {
      update({ error: `无法处理打开文件夹请求：${String(error)}` });
    } finally {
      update({ opening: false });
    }
  };

  const refresh = async () => {
    const token = ++seq;
    try {
      const [current, projects] = await Promise.all([host.current(), host.list(true)]);
      if (token === seq) update({ current, projects, error: undefined });
    } catch (error) {
      if (token === seq) update({ error: `无法读取项目列表：${String(error)}` });
    }
    await drainRequests();
  };

  const openFolder = async () => {
    if (state.opening) return;
    update({ opening: true, notice: undefined, error: undefined });
    try {
      await waitForArchivedReads();
      await acceptOpen(await host.openFolder());
    } catch (error) {
      update({ notice: { tone: 'err', text: `无法打开文件夹：${String(error)}` } });
    } finally {
      update({ opening: false });
    }
    if (requested) await drainRequests();
  };

  const switchProject = async (projectId: string): Promise<boolean> => {
    const token = ++seq;
    update({ busy: true, error: undefined, notice: undefined });
    try {
      const switched = await host.switchProject(projectId);
      if (token !== seq) return false;
      update({ current: switched, busy: false });
      await syncList(token);
      return true;
    } catch (error) {
      if (token === seq) update({ busy: false, error: `无法切换项目：${String(error)}` });
      return false;
    }
  };

  const selectWorkspace = async (workspaceId: string): Promise<boolean> => {
    const token = ++seq;
    update({ busy: true, error: undefined, notice: undefined });
    try {
      const updated = await host.selectWorkspace(workspaceId);
      if (token !== seq) return false;
      const current = state.current?.project.id === updated.project.id ? updated : state.current;
      const selected = updated.workspaces.find((w) => w.workspace.id === workspaceId);
      const label = selected ? workspaceDirName(selected.workspace.rootPath) : workspaceId;
      update({
        current,
        busy: false,
        notice: { tone: 'ok', text: `已将工作目录「${label}」设为当前工作目录` },
      });
      await syncList(token);
      return true;
    } catch (error) {
      if (token === seq) update({ busy: false, error: `无法切换当前工作目录：${String(error)}` });
      return false;
    }
  };

  const renameProject = async (projectId: string, name: string): Promise<{ ok: boolean; error?: string }> => {
    const invalid = validateProjectNameInput(name);
    if (invalid) return { ok: false, error: invalid };
    const token = ++seq;
    update({ busy: true, error: undefined });
    try {
      const updated = await host.renameProject(projectId, name.trim());
      if (token !== seq) return { ok: false };
      const current = state.current?.project.id === projectId ? updated : state.current;
      update({ current, busy: false, notice: { tone: 'ok', text: `已将项目重命名为「${updated.project.name}」` } });
      await syncList(token);
      return { ok: true };
    } catch (error) {
      const message = String(error);
      if (token === seq) update({ busy: false, error: message });
      return { ok: false, error: message };
    }
  };

  const togglePin = async (projectId: string, pinned: boolean) => {
    const token = ++seq;
    update({ busy: true, error: undefined });
    try {
      const updated = await host.pinProject(projectId, pinned);
      if (token !== seq) return;
      const current = state.current?.project.id === projectId ? updated : state.current;
      update({ current, busy: false });
      await syncList(token);
    } catch (error) {
      if (token === seq) update({ busy: false, error: `无法更新置顶状态：${String(error)}` });
    }
  };

  const applyArchive = async (
    projectId: string,
    confirmed: boolean,
  ): Promise<'needsConfirmation' | 'archived' | 'error'> => {
    const token = ++seq;
    update({ busy: true, error: undefined });
    try {
      const outcome = await host.archiveProject(projectId, confirmed);
      if (token !== seq) return 'error';
      if (outcome.outcome === 'needsConfirmation') {
        update({
          busy: false,
          archiveConfirm: { project: outcome.project, activeResources: outcome.activeResources },
        });
        return 'needsConfirmation';
      }
      const archivedActive = { ...state.archivedActive };
      if (outcome.activeResources.length > 0) archivedActive[projectId] = outcome.activeResources;
      else delete archivedActive[projectId];
      const noticeText =
        outcome.activeResources.length > 0
          ? `已归档项目「${outcome.project.name}」（仍有 ${outcome.activeResources.length} 项执行在运行；${ARCHIVE_CONTINUES_NOTE}）`
          : `已归档项目「${outcome.project.name}」，可在「已归档的项目与会话」中查看或恢复。`;
      update({
        busy: false,
        archiveConfirm: undefined,
        current: outcome.currentProject,
        archivedActive,
        notice: { tone: outcome.activeResources.length > 0 ? 'active' : 'ok', text: noticeText },
      });
      await syncList(token);
      return 'archived';
    } catch (error) {
      if (token === seq) update({ busy: false, error: `无法归档项目：${String(error)}` });
      return 'error';
    }
  };

  const unarchiveProject = async (projectId: string): Promise<boolean> => {
    transitioning.add(projectId);
    const token = ++seq;
    update({ busy: true, error: undefined });
    try {
      await waitForArchivedReads(projectId);
      const restored = await host.unarchiveProject(projectId);
      if (token !== seq) return false;
      const archivedActive = { ...state.archivedActive };
      delete archivedActive[projectId];
      update({
        busy: false,
        archivedActive,
        notice: { tone: 'ok', text: `已恢复项目「${restored.project.name}」到活动列表` },
      });
      await syncList(token);
      return true;
    } catch (error) {
      if (token === seq) update({ busy: false, error: `无法恢复项目：${String(error)}` });
      return false;
    } finally {
      transitioning.delete(projectId);
    }
  };

  const refreshArchivedResources = (projectId: string): Promise<void> => {
    if (!isArchived(projectId) || transitioning.has(projectId) || state.opening) {
      return Promise.resolve();
    }
    const run = async () => {
      if (!isArchived(projectId) || transitioning.has(projectId) || state.opening) return;
      try {
        const outcome = await host.archiveProject(projectId, false);
        if (!isArchived(projectId) || transitioning.has(projectId) || state.opening) return;
        if (outcome.project.archivedAt === null) return;
        const resources = outcome.activeResources;
        const archivedActive = { ...state.archivedActive };
        if (resources.length > 0) archivedActive[projectId] = resources;
        else delete archivedActive[projectId];
        update({ archivedActive });
      } catch (error) {
        if (!isArchived(projectId) || transitioning.has(projectId) || state.opening) return;
        update({ error: `无法读取已归档项目的活跃执行：${String(error)}` });
      }
    };
    const previous = archivedReads.get(projectId);
    const task = previous ? previous.then(run) : run();
    archivedReads.set(projectId, task);
    void task.finally(() => {
      if (archivedReads.get(projectId) === task) archivedReads.delete(projectId);
    });
    return task;
  };

  return {
    refresh,
    receive: drainRequests,
    openFolder,
    switchProject,
    selectWorkspace,
    renameProject,
    togglePin,
    requestArchive: (projectId: string) => applyArchive(projectId, false),
    confirmArchive: () => {
      const pending = state.archiveConfirm;
      return pending ? applyArchive(pending.project.id, true) : Promise.resolve('error' as const);
    },
    cancelArchive: () => update({ archiveConfirm: undefined }),
    unarchiveProject,
    refreshArchivedResources,
  };
}

export type ProjectsController = ReturnType<typeof followProjects>;
