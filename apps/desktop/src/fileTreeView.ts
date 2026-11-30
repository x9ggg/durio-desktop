// 文件树（票 52、票 146；票 22「文件树」「用户文件操作」）：懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。
// 单 Workspace 项目保持扁平单根；多 Workspace 项目以各活动 Workspace 为顶层根节点，以 `(workspaceId, relativePath)`
// 为唯一键维护独立懒加载 `listings`、`expanded`、`busy` 与 `git` 状态，避免多根同名相对路径冲突。
// 列出与操作都由宿主执行并交回实际结果；这里只决定显示什么、操作完成后刷新哪里、标签怎样跟随。
// 票 61：durio 正在修改的文件带 busy 标记（宿主的事实）；用户要新建、重命名或删除它（或含它的文件夹）时先提示，
// 可以等待或仍执行，执行后 Agent 的下一步会重新核对。
import type {
  BusyFiles,
  FileOperation,
  FileOperationOutcome,
  FileWatchEvent,
  GitTreeStatus,
  ListDirectory,
  ProjectView,
  TreeEntry,
} from '@durio/protocol';
import { fileProblemText, refusalText, update, type Move } from './editorView.ts';
import { GIT_STATUS_LABEL, gitHeadText, gitMark, gitRows } from './gitTreeView.ts';
import { primaryWorkspace, workspaceDirName } from './projectView.ts';
import type { Tone } from './runView.ts';
import { createWatchCoalescer, type WatchCoalescer } from './watchCoalesce.ts';
import { describeDirectory } from './workspaceView.ts';

export type Listing =
  | { kind: 'loading' }
  | { kind: 'listed'; entries: TreeEntry[]; total: number; unnamed: number }
  | { kind: 'failed'; text: string };

/** 多根文件树中的一个顶层 Workspace 根节点（票 146）。 */
export type TreeRoot = {
  workspaceId: string;
  rootPath: string;
  label: string;
  available: boolean;
  unavailableLabel?: string;
};

/** 对话：`busy` 是已提示过的、durio 正在修改的文件（再确认即仍执行）；`workspaceId` 标明所属根。 */
export type TreeDialog =
  | { kind: 'createFile' | 'createDirectory'; parent: string; workspaceId?: string; problem?: string; busy?: string }
  | { kind: 'rename'; entry: TreeEntry; workspaceId?: string; problem?: string; busy?: string }
  | { kind: 'delete'; entry: TreeEntry; workspaceId?: string; unsaved: string[]; problem?: string; busy?: string };

export type TreeState = {
  projectId?: string;
  workspaceId?: string;
  /** 当前（或主活动）Workspace 根目录的绝对路径。 */
  root?: string;
  /** 项目内全部未移除 Workspace 根；数量 > 1 时启用多根分层展示，数量 <= 1 保持扁平单根。 */
  roots?: TreeRoot[];
  /** 按目录键记下的列出结果：单根模式为相对路径，多根模式为 `treeNodeKey(workspaceId, relativePath)`。 */
  listings: Record<string, Listing>;
  /** 展开的目录键：单根模式为相对路径，多根模式为 `treeNodeKey(workspaceId, relativePath)`。 */
  expanded: string[];
  selected?: string;
  /** 多根模式下选中项（或选中的根节点）所属 Workspace ID。 */
  selectedWorkspaceId?: string;
  dialog?: TreeDialog;
  notice?: { tone: Tone; text: string };
  working: boolean;
  /** durio 正在修改的文件（相对路径，票 61；单根兼容）。 */
  busy: string[];
  /** 多根模式下按 Workspace 隔离的 busy 文件集合。 */
  busyByWorkspace?: Record<string, string[]>;
  /** 多根模式下按 Workspace 隔离的 Git 树状态。 */
  gitByWorkspace?: Record<string, GitTreeStatus | undefined>;
};

export type TreeHost = {
  list: (path: string, workspaceId?: string) => Promise<ListDirectory>;
  perform: (operation: FileOperation, workspaceId?: string) => Promise<FileOperationOutcome>;
  /** 该 Workspace 里 durio 此刻正在修改的文件。 */
  busy: (workspaceId: string) => Promise<BusyFiles>;
  /** 多根模式下按 Workspace 独立读取 Git 状态（可选；未提供时由外部传入单根 Git 状态）。 */
  gitStatus?: (workspaceId: string) => Promise<GitTreeStatus>;
};

/** 文件树操作对编辑器的影响。 */
export type TreeEffects = {
  open: (path: string, workspaceId?: string) => Promise<void>;
  moved: (move: Move) => Promise<void>;
  removed: (absolute: string) => Promise<void>;
  /** 这个位置及其下未保存的标签。 */
  unsaved: (absolute: string) => string[];
};

/** 行的显示：文字、前缀记号与语气；条目的语气按是否被忽略，说明行按其性质。 */
type RowView = {
  key: string;
  depth: number;
  text: string;
  mark: string;
  tone: Tone | 'primary' | 'faint';
  selected: boolean;
  /** 只有目录与可用根节点有展开状态。 */
  expanded: boolean | undefined;
  /** durio 正在修改这个文件（或其下存在正在修改的文件）。 */
  busy: boolean;
};

export type Row =
  | (RowView & {
      kind: 'root';
      workspaceId: string;
      rootPath: string;
      label: string;
      available: boolean;
      unavailableLabel?: string;
    })
  | (RowView & { kind: 'entry'; workspaceId?: string; path: string; name: string; entry: TreeEntry })
  | (RowView & { kind: 'note'; workspaceId?: string });

type RootGitRunner = {
  coalescer: WatchCoalescer;
  wait: () => Promise<void>;
  cancel: () => void;
};

type Session = {
  host: TreeHost;
  effects: TreeEffects;
  state: TreeState;
  render: (state: TreeState) => void;
  /** 每次切换项目／Workspace 递增；旧上下文的迟到响应一律丢弃。 */
  epoch: number;
  /** 每个 `(workspaceId, relativePath)` 目录键最近一次列出请求的序号；慢响应不覆盖较新的列出结果。 */
  listSeq: Map<string, number>;
  /** 每个 Workspace 独立的防抖＋单飞 Git 状态合流器（票 140／146）。 */
  gitRunners: Map<string, RootGitRunner>;
  gitCoalesceDelayMs?: number;
};

const EMPTY: TreeState = { listings: {}, expanded: [''], working: false, busy: [] };

/** 多根模式下的目录／节点唯一键，避免不同 Workspace 的同名相对路径碰撞。 */
export function treeNodeKey(workspaceId: string, relativePath: string): string {
  return `${workspaceId}:${relativePath}`;
}

/** 当前是否处于多根文件树模式（仅当项目包含至少 2 个未移除 Workspace 时启用）。 */
export function isMultiRootTree(state: TreeState): boolean {
  return (state.roots?.length ?? 0) > 1;
}

/** 为同一项目下多个 Workspace 生成可读且不重名的标签（默认取末级目录名，同名时向上补齐父目录段）。 */
export function workspaceRootLabels(workspaces: ReadonlyArray<{ id: string; rootPath: string }>): Map<string, string> {
  const depths = new Map(workspaces.map((w) => [w.id, 1]));
  const segments = (rootPath: string) => rootPath.replace(/\/+$/, '').split('/').filter(Boolean);
  const suffix = (rootPath: string, depth: number) => {
    const parts = segments(rootPath);
    if (parts.length === 0) return workspaceDirName(rootPath);
    return parts.slice(Math.max(0, parts.length - depth)).join('/');
  };
  for (;;) {
    const groups = new Map<string, Array<{ id: string; rootPath: string }>>();
    for (const w of workspaces) {
      const label = suffix(w.rootPath, depths.get(w.id) ?? 1);
      const list = groups.get(label) ?? [];
      list.push(w);
      groups.set(label, list);
    }
    let widened = false;
    for (const group of groups.values()) {
      if (group.length <= 1) continue;
      for (const w of group) {
        const current = depths.get(w.id) ?? 1;
        const max = Math.max(1, segments(w.rootPath).length);
        if (current < max) {
          depths.set(w.id, current + 1);
          widened = true;
        }
      }
    }
    if (!widened) {
      return new Map(workspaces.map((w) => [w.id, suffix(w.rootPath, depths.get(w.id) ?? 1)]));
    }
  }
}

function nodeKey(state: TreeState, workspaceId: string | undefined, path: string): string {
  return isMultiRootTree(state) && workspaceId !== undefined ? treeNodeKey(workspaceId, path) : path;
}

function rootPathOf(state: TreeState, workspaceId: string | undefined): string {
  if (workspaceId !== undefined) {
    const found = state.roots?.find((r) => r.workspaceId === workspaceId);
    if (found) return found.rootPath;
  }
  return state.root ?? '';
}

function rootLabelOf(state: TreeState, workspaceId: string | undefined): string | undefined {
  if (!isMultiRootTree(state) || !workspaceId) return undefined;
  return state.roots?.find((r) => r.workspaceId === workspaceId)?.label;
}

function busyOf(state: TreeState, workspaceId: string | undefined): string[] {
  if (isMultiRootTree(state) && workspaceId !== undefined) {
    return state.busyByWorkspace?.[workspaceId] ?? [];
  }
  return state.busy;
}

function activeWorkspaceOf(state: TreeState): string | undefined {
  if (!isMultiRootTree(state)) return state.workspaceId;
  const selectedRoot = state.roots?.find((r) => r.workspaceId === state.selectedWorkspaceId && r.available);
  if (selectedRoot) return selectedRoot.workspaceId;
  return (
    state.roots?.find((r) => r.workspaceId === state.workspaceId && r.available)?.workspaceId ??
    state.roots?.find((r) => r.available)?.workspaceId
  );
}

/**
 * 文件树：只列出展开的目录，每次展开重新列出。操作只在宿主报告 `done` 时更新标签与选择；其余结果保留对话
 * 并说明原因。不论结果如何，操作所在的目录都重新列出，树显示磁盘上的实际情况。
 */
export function followTree(
  host: TreeHost,
  effects: TreeEffects,
  render: (state: TreeState) => void,
  options?: { gitCoalesceDelayMs?: number },
) {
  const s: Session = {
    host,
    effects,
    render,
    state: EMPTY,
    epoch: 0,
    listSeq: new Map(),
    gitRunners: new Map(),
    ...(options?.gitCoalesceDelayMs !== undefined ? { gitCoalesceDelayMs: options.gitCoalesceDelayMs } : {}),
  };
  render(s.state);
  return {
    /** 当前 Workspace 变化（单根兼容入口）：从根目录重新开始。 */
    attach: async (workspaceId: string | undefined, root: string | undefined) =>
      void (await attach(s, workspaceId, root)),
    /** 当前项目变化（票 146 多根入口）：1 根保持扁平，≥ 2 根分层独立维护各根状态。 */
    attachProject: (project: ProjectView | null | undefined) => attachProject(s, project),
    toggle: (path: string, workspaceId?: string) => toggle(s, path, workspaceId ?? activeWorkspaceOf(s.state)),
    select: (path: string, workspaceId?: string) =>
      update(s, { selected: path, ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}) }),
    selectRoot: (workspaceId: string) => update(s, { selected: undefined, selectedWorkspaceId: workspaceId }),
    /** 文件与链接打开到编辑器，目录展开或折叠。 */
    activate: (entry: TreeEntry, workspaceId?: string) => activate(s, entry, workspaceId ?? activeWorkspaceOf(s.state)),
    fileEvent: (event: FileWatchEvent) => fileEvent(s, event),
    /** 立即触发单飞合流的 Git 刷新（手动「刷新 Git」按钮使用）。 */
    refreshGit: (workspaceId?: string) => refreshGit(s, workspaceId),
    /** 经防抖窗口单飞合流触发 Git 重读（Run 变化等事件驱动重读使用）。 */
    scheduleGitRefresh: (workspaceId?: string) => scheduleGitRefresh(s, workspaceId),
    /** 取消所有待触发或进行中的多根 Git 合流器（组件卸载时清理定时器）。 */
    cancelGit: () => cancelAllGit(s),
    startCreate: (kind: 'createFile' | 'createDirectory', workspaceId?: string) => {
      const targetWs = workspaceId ?? activeWorkspaceOf(s.state);
      const multi = isMultiRootTree(s.state);
      update(s, {
        dialog: { kind, parent: folderOf(s.state, targetWs), ...(multi && targetWs ? { workspaceId: targetWs } : {}) },
        notice: undefined,
      });
    },
    startRename: () =>
      withSelected(s, (entry, workspaceId) => ({
        kind: 'rename',
        entry,
        ...(workspaceId !== undefined ? { workspaceId } : {}),
      })),
    startDelete: () =>
      withSelected(s, (entry, workspaceId) => ({
        kind: 'delete',
        entry,
        ...(workspaceId !== undefined ? { workspaceId } : {}),
        unsaved: s.effects.unsaved(absoluteIn(s.state, workspaceId, entry.path)),
      })),
    /** 新建或重命名对话中的名称。 */
    submit: (name: string) => submit(s, name),
    confirmDelete: () => confirmDelete(s),
    /** 对话的确认按钮：删除时确认删除，否则以 `name` 新建或重命名。 */
    confirm: (name: string) => (s.state.dialog?.kind === 'delete' ? confirmDelete(s) : submit(s, name.trim())),
    cancel: () => update(s, { dialog: undefined }),
    /** 对话中的按键：Esc 取消。 */
    key: (key: string) => {
      if (key === 'Escape') update(s, { dialog: undefined });
    },
    /** durio 正在修改的文件有变化：单根匹配当前 Workspace，多根按所属 Workspace 独立更新。 */
    busyChanged: (event: BusyFiles) => {
      if (isMultiRootTree(s.state)) {
        if (!s.state.roots?.some((r) => r.workspaceId === event.workspaceId)) return;
        const busyByWorkspace = { ...s.state.busyByWorkspace, [event.workspaceId]: event.paths };
        update(s, {
          busyByWorkspace,
          ...(event.workspaceId === s.state.workspaceId ? { busy: event.paths } : {}),
        });
        return;
      }
      if (event.workspaceId === s.state.workspaceId) update(s, { busy: event.paths });
    },
    /** 点击一行：根节点展开或折叠，条目打开或展开，说明行没有动作。 */
    activateRow: async (row: Row) => {
      if (row.kind === 'root') {
        update(s, { selected: undefined, selectedWorkspaceId: row.workspaceId });
        if (row.available) await toggle(s, '', row.workspaceId);
        return;
      }
      if (row.kind === 'entry') await activate(s, row.entry, row.workspaceId ?? activeWorkspaceOf(s.state));
    },
  };
}

export type Tree = ReturnType<typeof followTree>;

function cancelAllGit(s: Session) {
  for (const runner of s.gitRunners.values()) runner.cancel();
  s.gitRunners.clear();
}

function gitRunnerFor(s: Session, workspaceId: string, epoch: number): RootGitRunner | undefined {
  const reader = s.host.gitStatus;
  if (!reader || s.epoch !== epoch) return undefined;
  const existing = s.gitRunners.get(workspaceId);
  if (existing) return existing;
  let pendingWait: PromiseWithResolvers<void> | undefined;
  const finish = () => {
    pendingWait?.resolve();
    pendingWait = undefined;
  };
  const coalescer = createWatchCoalescer<GitTreeStatus>({
    ...(s.gitCoalesceDelayMs !== undefined ? { delayMs: s.gitCoalesceDelayMs } : {}),
    read: () => {
      pendingWait ??= Promise.withResolvers<void>();
      return reader(workspaceId);
    },
    onValue: (status) => {
      if (s.epoch === epoch) {
        update(s, { gitByWorkspace: { ...s.state.gitByWorkspace, [workspaceId]: status } });
      }
      finish();
    },
    onError: (error) => {
      if (s.epoch === epoch) {
        update(s, {
          gitByWorkspace: {
            ...s.state.gitByWorkspace,
            [workspaceId]: { state: 'failed', detail: String(error) },
          },
        });
      }
      finish();
    },
  });
  const runner: RootGitRunner = {
    coalescer,
    wait: () => pendingWait?.promise ?? Promise.resolve(),
    cancel: () => {
      coalescer.cancel();
      finish();
    },
  };
  s.gitRunners.set(workspaceId, runner);
  return runner;
}

async function attach(s: Session, workspaceId: string | undefined, root: string | undefined): Promise<number> {
  const epoch = ++s.epoch;
  s.listSeq.clear();
  cancelAllGit(s);
  update(s, {
    ...EMPTY,
    projectId: undefined,
    roots: undefined,
    selected: undefined,
    selectedWorkspaceId: undefined,
    dialog: undefined,
    notice: undefined,
    busyByWorkspace: undefined,
    gitByWorkspace: undefined,
    workspaceId,
    root,
  });
  if (!workspaceId) return epoch;
  await list(s, workspaceId, '', epoch);
  if (s.epoch !== epoch) return epoch;
  const busy = await s.host.busy(workspaceId).catch(() => undefined);
  if (s.epoch === epoch && busy && busy.workspaceId === s.state.workspaceId) update(s, { busy: busy.paths });
  return epoch;
}

async function attachProject(s: Session, project: ProjectView | null | undefined) {
  if (!project) {
    await attach(s, undefined, undefined);
    return;
  }
  const labels = workspaceRootLabels(
    project.workspaces.map((w) => ({ id: w.workspace.id, rootPath: w.workspace.rootPath })),
  );
  const roots: TreeRoot[] = project.workspaces.map((w) => {
    const available = w.directory.state === 'available';
    return {
      workspaceId: w.workspace.id,
      rootPath: w.workspace.rootPath,
      label: labels.get(w.workspace.id) ?? workspaceDirName(w.workspace.rootPath),
      available,
      ...(!available ? { unavailableLabel: describeDirectory(w.directory).label } : {}),
    };
  });
  if (roots.length <= 1) {
    const single = project.workspaces[0];
    const target = workspaceTarget(single);
    const attachEpoch = await attach(s, target.id, target.root);
    if (s.epoch === attachEpoch) {
      update(s, { projectId: project.project.id, roots });
    }
    return;
  }

  const epoch = ++s.epoch;
  s.listSeq.clear();
  cancelAllGit(s);
  const availableRoots = roots.filter((r) => r.available);
  const primary = primaryWorkspace(project);
  const primaryAvailable = availableRoots.find((r) => r.workspaceId === primary?.workspace.id) ?? availableRoots[0];
  const expanded = availableRoots.map((r) => treeNodeKey(r.workspaceId, ''));
  update(s, {
    projectId: project.project.id,
    workspaceId: primaryAvailable?.workspaceId,
    root: primaryAvailable?.rootPath,
    roots,
    listings: {},
    expanded,
    selected: undefined,
    selectedWorkspaceId: primaryAvailable?.workspaceId ?? roots[0]?.workspaceId,
    dialog: undefined,
    notice: undefined,
    working: false,
    busy: [],
    busyByWorkspace: {},
    gitByWorkspace: {},
  });
  await Promise.all(
    availableRoots.map(async (r) => {
      await list(s, r.workspaceId, '', epoch);
      if (s.epoch !== epoch) return;
      const busy = await s.host.busy(r.workspaceId).catch(() => undefined);
      if (s.epoch === epoch && busy && busy.workspaceId === r.workspaceId) {
        const busyByWorkspace = { ...s.state.busyByWorkspace, [r.workspaceId]: busy.paths };
        update(s, {
          busyByWorkspace,
          ...(r.workspaceId === s.state.workspaceId ? { busy: busy.paths } : {}),
        });
      }
      if (s.epoch === epoch && s.host.gitStatus) {
        const runner = gitRunnerFor(s, r.workspaceId, epoch);
        if (runner) {
          runner.coalescer.refresh();
          await runner.wait();
        }
      }
    }),
  );
}

function gitTargetWorkspaces(state: TreeState, workspaceId?: string): string[] {
  if (workspaceId) return [workspaceId];
  return (
    state.roots?.filter((r) => r.available).map((r) => r.workspaceId) ?? (state.workspaceId ? [state.workspaceId] : [])
  );
}

async function refreshGit(s: Session, workspaceId?: string) {
  if (!s.host.gitStatus || !isMultiRootTree(s.state)) return;
  const epoch = s.epoch;
  const targets = gitTargetWorkspaces(s.state, workspaceId);
  await Promise.all(
    targets.map(async (id) => {
      const runner = gitRunnerFor(s, id, epoch);
      if (!runner) return;
      runner.coalescer.refresh();
      await runner.wait();
    }),
  );
}

function scheduleGitRefresh(s: Session, workspaceId?: string) {
  if (!s.host.gitStatus || !isMultiRootTree(s.state)) return;
  const epoch = s.epoch;
  for (const id of gitTargetWorkspaces(s.state, workspaceId)) {
    gitRunnerFor(s, id, epoch)?.coalescer.schedule();
  }
}

async function list(s: Session, workspaceId: string | undefined, path: string, epoch = s.epoch) {
  if (s.epoch !== epoch) return;
  const key = nodeKey(s.state, workspaceId, path);
  const seq = (s.listSeq.get(key) ?? 0) + 1;
  s.listSeq.set(key, seq);
  update(s, { listings: { ...s.state.listings, [key]: s.state.listings[key] ?? { kind: 'loading' } } });
  let listing: Listing;
  try {
    const outcome = await s.host.list(path, workspaceId);
    listing =
      outcome.outcome === 'listed'
        ? { kind: 'listed', entries: outcome.entries, total: outcome.total, unnamed: outcome.unnamed }
        : { kind: 'failed', text: refusalText(outcome.reason) };
  } catch (error) {
    listing = { kind: 'failed', text: `无法列出：${String(error)}` };
  }
  if (s.epoch !== epoch || s.listSeq.get(key) !== seq) return;
  update(s, { listings: { ...s.state.listings, [key]: listing } });
}

async function toggle(s: Session, path: string, workspaceId: string | undefined, epoch = s.epoch) {
  if (s.epoch !== epoch) return;
  const key = nodeKey(s.state, workspaceId, path);
  const expanded = s.state.expanded;
  if (expanded.includes(key)) return update(s, { expanded: expanded.filter((p) => p !== key) });
  update(s, { expanded: [...expanded, key] });
  await list(s, workspaceId, path, epoch);
}

async function activate(s: Session, entry: TreeEntry, workspaceId: string | undefined) {
  update(s, {
    selected: entry.path,
    ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
  });
  if (entry.kind === 'directory') return toggle(s, entry.path, workspaceId);
  await s.effects.open(entry.path, workspaceId);
}

const parentOf = (path: string) => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '');
const join = (parent: string, name: string) => (parent ? `${parent}/${name}` : name);
const absoluteFromRoot = (rootPath: string, path: string) => (path ? `${rootPath}/${path}` : rootPath);
const absoluteIn = (state: TreeState, workspaceId: string | undefined, path: string) =>
  absoluteFromRoot(rootPathOf(state, workspaceId), path);

/** 选中项所在的位置（列出时看到的项）；多根模式下按 `(selectedWorkspaceId, selected)` 精确定位。 */
export function selectedEntry(state: TreeState): TreeEntry | undefined {
  const path = state.selected;
  if (path === undefined) return undefined;
  const wsId = isMultiRootTree(state) ? state.selectedWorkspaceId : state.workspaceId;
  const listing = state.listings[nodeKey(state, wsId, parentOf(path))];
  return listing?.kind === 'listed' ? listing.entries.find((e) => e.path === path) : undefined;
}

/** 当前选中条目（或根）所属的 Workspace 与绝对路径，供工具栏操作使用。 */
export function selectedTarget(state: TreeState): {
  workspaceId: string | undefined;
  root: string | undefined;
  path: string | undefined;
  absolute: string | undefined;
} {
  const workspaceId = activeWorkspaceOf(state);
  const root = workspaceId ? rootPathOf(state, workspaceId) : state.root;
  const path = state.selected;
  const absolute = path !== undefined && root ? `${root}/${path}` : undefined;
  return { workspaceId, root, path, absolute };
}

/** 新建的位置：选中的目录本身，或选中文件所在的目录；没有选中（或选中了其他根）时为目标根的根目录。 */
function folderOf(state: TreeState, targetWorkspaceId?: string): string {
  if (isMultiRootTree(state) && targetWorkspaceId && state.selectedWorkspaceId !== targetWorkspaceId) return '';
  const entry = selectedEntry(state);
  if (!entry) return '';
  return entry.kind === 'directory' ? entry.path : parentOf(entry.path);
}

function withSelected(s: Session, dialog: (entry: TreeEntry, workspaceId: string | undefined) => TreeDialog) {
  const entry = selectedEntry(s.state);
  if (!entry) return;
  const workspaceId = isMultiRootTree(s.state) ? s.state.selectedWorkspaceId : undefined;
  update(s, { dialog: dialog(entry, workspaceId), notice: undefined });
}

async function submit(s: Session, name: string) {
  const dialog = s.state.dialog;
  if (dialog?.kind === 'createFile' || dialog?.kind === 'createDirectory') {
    const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
    if (warned(s, wsId, [join(dialog.parent, name)])) return;
    await operate(s, wsId, { kind: dialog.kind, parent: dialog.parent, name }, dialog.parent);
  } else if (dialog?.kind === 'rename') {
    const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
    const { path, object } = dialog.entry;
    if (warned(s, wsId, [path, join(parentOf(path), name)])) return;
    await operate(s, wsId, { kind: 'rename', path, object, name }, parentOf(path));
  }
}

async function confirmDelete(s: Session) {
  const dialog = s.state.dialog;
  if (dialog?.kind !== 'delete') return;
  const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
  const { path, object } = dialog.entry;
  if (warned(s, wsId, [path])) return;
  await operate(s, wsId, { kind: 'delete', path, object }, parentOf(path));
}

/** durio 正在修改的、就是 `path` 或在它之下的第一个文件（严格限定在所属 Workspace 内）。 */
const busyAt = (state: TreeState, workspaceId: string | undefined, path: string) =>
  busyOf(state, workspaceId).find((busy) => busy === path || busy.startsWith(`${path}/`));

/**
 * 操作的对象里有 durio 正在修改的文件、且还没提示过它：在对话中提示并停下（返回 true）；已提示过再确认即仍执行。
 */
function warned(s: Session, workspaceId: string | undefined, paths: string[]): boolean {
  const dialog = s.state.dialog!;
  const busy = paths.map((path) => busyAt(s.state, workspaceId, path)).find((found) => found !== undefined);
  if (busy === undefined || dialog.busy === busy) return false;
  update(s, { dialog: { ...dialog, busy } });
  return true;
}

/** 交给宿主执行；之后重新列出所在根的目录，完成时更新标签与选择，否则在对话中说明。 */
async function operate(s: Session, workspaceId: string | undefined, operation: FileOperation, folder: string) {
  const epoch = s.epoch;
  const dialog = s.state.dialog;
  update(s, { working: true });
  let outcome: FileOperationOutcome | string;
  try {
    outcome = await s.host.perform(operation, workspaceId);
  } catch (error) {
    outcome = `没有操作：无法联系宿主（${String(error)}）。`;
  }
  if (s.epoch !== epoch) return;
  update(s, { working: false });
  if (typeof outcome === 'string' || outcome.outcome !== 'done') {
    const problem = typeof outcome === 'string' ? outcome : outcomeText(outcome);
    update(s, { dialog: s.state.dialog === dialog && dialog ? { ...dialog, problem } : s.state.dialog });
    return list(s, workspaceId, folder, epoch);
  }
  update(s, { dialog: undefined });
  await list(s, workspaceId, folder, epoch);
  if (s.epoch !== epoch) return;
  await DONE[operation.kind](s, workspaceId, operation, outcome, epoch);
}

type Done = Extract<FileOperationOutcome, { outcome: 'done' }>;

function splitNodeKey(state: TreeState, key: string): { workspaceId: string | undefined; path: string } {
  if (!isMultiRootTree(state)) return { workspaceId: state.workspaceId, path: key };
  const idx = key.indexOf(':');
  if (idx < 0) return { workspaceId: undefined, path: key };
  return { workspaceId: key.slice(0, idx), path: key.slice(idx + 1) };
}

const DONE: Record<
  FileOperation['kind'],
  (s: Session, workspaceId: string | undefined, op: FileOperation, done: Done, epoch: number) => Promise<void>
> = {
  createFile: async (s, workspaceId, _op, done) => {
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      notice: { tone: 'ok', text: `已新建 ${done.path}` },
    });
    await s.effects.open(done.path, workspaceId);
  },
  createDirectory: async (s, workspaceId, _op, done, epoch) => {
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      notice: { tone: 'ok', text: `已新建文件夹 ${done.path}` },
    });
    await toggle(s, done.path, workspaceId, epoch);
  },
  rename: async (s, workspaceId, op, done, epoch) => {
    const from = (op as Extract<FileOperation, { kind: 'rename' }>).path;
    const renamePath = (p: string) =>
      p === from ? done.path : p.startsWith(`${from}/`) ? done.path + p.slice(from.length) : p;
    const renameKey = (k: string) => {
      const parsed = splitNodeKey(s.state, k);
      if (parsed.workspaceId !== workspaceId) return k;
      const next = renamePath(parsed.path);
      return next === parsed.path ? k : nodeKey(s.state, workspaceId, next);
    };
    const listings = Object.fromEntries(Object.entries(s.state.listings).filter(([k]) => renameKey(k) === k));
    const expanded = s.state.expanded.map(renameKey);
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      expanded,
      listings,
      notice: { tone: 'ok', text: `已将 ${from} 重命名为 ${done.path}` },
    });
    await s.effects.moved({ from: done.previous ?? '', to: done.absolute, fromPath: from, toPath: done.path });
    for (const k of expanded.filter((p) => !listings[p])) {
      if (s.epoch !== epoch) return;
      const parsed = splitNodeKey(s.state, k);
      await list(s, parsed.workspaceId, parsed.path, epoch);
    }
  },
  delete: async (s, workspaceId, _op, done) => {
    const isGoneKey = (k: string) => {
      const parsed = splitNodeKey(s.state, k);
      if (parsed.workspaceId !== workspaceId) return false;
      return parsed.path === done.path || parsed.path.startsWith(`${done.path}/`);
    };
    update(s, {
      selected: undefined,
      expanded: s.state.expanded.filter((k) => !isGoneKey(k)),
      listings: Object.fromEntries(Object.entries(s.state.listings).filter(([k]) => !isGoneKey(k))),
      notice: { tone: 'ok', text: `已将 ${done.path} 移到废纸篓（可在访达中恢复）` },
    });
    await s.effects.removed(done.absolute);
  },
};

/** 没有完成的操作怎么说。 */
export function outcomeText(outcome: Exclude<FileOperationOutcome, Done>): string {
  switch (outcome.outcome) {
    case 'exists':
      return `${outcome.path} 已存在，没有覆盖。请换一个名称。`;
    case 'changed':
      return `${outcome.path} 在列出后已变化，没有操作。已重新列出，请核对后再试。`;
    case 'outsideWorkspace':
      return `${outcome.path} 不在当前工作目录内，没有操作。`;
    case 'refused':
      return `没有操作：${refusalText(outcome.reason)}`;
    case 'failed':
      return `操作失败：${fileProblemText(outcome.problem)}。已重新列出，树中显示磁盘上的实际情况。`;
  }
}

/** 磁盘事件：只重新列出事件所属 Workspace 下受影响的、正在显示的目录；重新同步时仅重列该根。 */
async function fileEvent(s: Session, event: FileWatchEvent) {
  const epoch = s.epoch;
  if (isMultiRootTree(s.state)) {
    const root = s.state.roots?.find((r) => r.workspaceId === event.workspaceId && r.available);
    if (!root) return;
    const prefix = `${root.workspaceId}:`;
    const shownDirs = Object.keys(s.state.listings)
      .filter((k) => k.startsWith(prefix))
      .map((k) => k.slice(prefix.length));
    const touched =
      event.kind === 'resync'
        ? shownDirs
        : shownDirs.filter((dir) => event.paths.some((p) => touches(p, absoluteFromRoot(root.rootPath, dir))));
    for (const dir of touched) {
      if (s.epoch !== epoch) return;
      await list(s, root.workspaceId, dir, epoch);
    }
    if (s.epoch === epoch && s.host.gitStatus) {
      gitRunnerFor(s, root.workspaceId, epoch)?.coalescer.schedule();
    }
    return;
  }
  const { workspaceId, root, listings } = s.state;
  if (event.workspaceId !== workspaceId || root === undefined) return;
  const shown = Object.keys(listings);
  const touched =
    event.kind === 'resync'
      ? shown
      : shown.filter((dir) => event.paths.some((p) => touches(p, absoluteFromRoot(root, dir))));
  for (const dir of touched) {
    if (s.epoch !== epoch) return;
    await list(s, workspaceId, dir, epoch);
  }
}

/** 路径 `changed` 是否影响目录 `dir` 的列出：就是这个目录，或是它的直接子项。 */
function touches(changed: string, dir: string): boolean {
  return changed === dir || parentOf(changed) === dir;
}

/** 多根文件树顶层节点标题：`<目录名> · <分支名或"不是 git 仓库">`，不可用时展示不可用标记。 */
export function rootHeaderText(root: TreeRoot, git: GitTreeStatus | undefined): string {
  if (!root.available) {
    return `${root.label} · ${root.unavailableLabel ?? '目录不可用'}`;
  }
  if (!git) return `${root.label} · 正在读取 Git…`;
  if (git.state === 'notRepository') return `${root.label} · 不是 git 仓库`;
  if (git.state === 'failed') return `${root.label} · Git 读取失败`;
  return `${root.label} · ${gitHeadText(git.repository.head)}`;
}

/** 展开的树按显示顺序排成行；单根保持扁平（depth 从 0 起），多根以各活动 Workspace 为顶层根节点。 */
export function treeRows(state: TreeState): Row[] {
  if (!isMultiRootTree(state)) {
    return state.workspaceId ? rowsOf(state, state.workspaceId, '', 0) : [];
  }
  const out: Row[] = [];
  for (const root of state.roots ?? []) {
    const key = treeNodeKey(root.workspaceId, '');
    const expanded = root.available ? state.expanded.includes(key) : undefined;
    const git = state.gitByWorkspace?.[root.workspaceId];
    out.push({
      kind: 'root',
      key,
      workspaceId: root.workspaceId,
      rootPath: root.rootPath,
      label: root.label,
      available: root.available,
      ...(root.unavailableLabel ? { unavailableLabel: root.unavailableLabel } : {}),
      depth: 0,
      text: rootHeaderText(root, git),
      mark: !root.available ? '!' : expanded ? '▾' : '▸',
      tone: root.available ? 'primary' : 'err',
      selected: state.selected === undefined && state.selectedWorkspaceId === root.workspaceId,
      expanded,
      busy: (state.busyByWorkspace?.[root.workspaceId]?.length ?? 0) > 0,
    });
    if (root.available && expanded) {
      out.push(...rowsOf(state, root.workspaceId, '', 1));
    }
  }
  return out;
}

/** 为文件树行附加各自所属 Workspace 的 Git 状态徽标（单根委托 `gitRows`，多根按根独立隔离）。 */
export function gitRowsForTree(rows: Row[], state: TreeState, singleGit?: GitTreeStatus): Array<Row & { git: string }> {
  if (!isMultiRootTree(state)) {
    return gitRows(rows, singleGit ?? (state.workspaceId ? state.gitByWorkspace?.[state.workspaceId] : undefined));
  }
  const byWorkspace = state.gitByWorkspace ?? {};
  const existingByWs = new Map<string, Set<string>>();
  for (const row of rows) {
    if (row.kind === 'entry' && row.workspaceId) {
      const set = existingByWs.get(row.workspaceId) ?? new Set<string>();
      set.add(row.path);
      existingByWs.set(row.workspaceId, set);
    }
  }
  const out: Array<Row & { git: string }> = [];
  const flushMissing = (workspaceId: string) => {
    const status = byWorkspace[workspaceId];
    if (status?.state !== 'ready') return;
    if (!state.expanded.includes(treeNodeKey(workspaceId, ''))) return;
    const existing = existingByWs.get(workspaceId) ?? new Set<string>();
    for (const entry of status.entries) {
      if ((entry.status === 'deleted' || entry.status === 'conflict') && !existing.has(entry.path)) {
        const description = entry.status === 'conflict' ? '合并冲突' : '已删除';
        out.push({
          kind: 'note',
          workspaceId,
          key: `${workspaceId}:git-deleted:${entry.path}`,
          depth: 1,
          text: `${entry.path}（${description}）`,
          mark: '',
          git: GIT_STATUS_LABEL[entry.status],
          tone: 'faint',
          selected: false,
          expanded: undefined,
          busy: false,
        });
      }
    }
  };
  let currentRootId: string | undefined;
  for (const row of rows) {
    if (row.kind === 'root') {
      if (currentRootId) flushMissing(currentRootId);
      currentRootId = row.workspaceId;
      out.push({ ...row, git: '' });
    } else if (row.kind === 'entry') {
      out.push({ ...row, git: gitMark(row.workspaceId ? byWorkspace[row.workspaceId] : undefined, row.path) });
    } else {
      out.push({ ...row, git: '' });
    }
  }
  if (currentRootId) flushMissing(currentRootId);
  return out;
}

const note = (key: string, depth: number, text: string, tone: Tone, workspaceId?: string): Row => ({
  kind: 'note',
  ...(workspaceId !== undefined ? { workspaceId } : {}),
  key,
  depth,
  text,
  mark: '',
  tone,
  selected: false,
  expanded: undefined,
  busy: false,
});

const MARK: Record<TreeEntry['kind'], string> = { directory: '▸', file: ' ', link: '↪', other: '·' };

function entryRow(state: TreeState, workspaceId: string | undefined, entry: TreeEntry, depth: number): Row {
  const multi = isMultiRootTree(state);
  const key = nodeKey(state, workspaceId, entry.path);
  const folder = entry.kind === 'directory';
  const expanded = folder ? state.expanded.includes(key) : undefined;
  const selected = multi
    ? state.selected === entry.path && state.selectedWorkspaceId === workspaceId
    : state.selected === entry.path;
  return {
    kind: 'entry',
    ...(multi && workspaceId !== undefined ? { workspaceId } : {}),
    key,
    path: entry.path,
    name: entry.name,
    text: entry.name,
    depth,
    entry,
    mark: expanded ? '▾' : MARK[entry.kind],
    tone: entry.ignored ? 'faint' : 'primary',
    expanded,
    selected,
    busy: busyOf(state, workspaceId).includes(entry.path),
  };
}

function rowsOf(state: TreeState, workspaceId: string | undefined, dir: string, depth: number): Row[] {
  const key = nodeKey(state, workspaceId, dir);
  const listing = state.listings[key];
  const noteWs = isMultiRootTree(state) ? workspaceId : undefined;
  if (!listing) return [];
  if (listing.kind === 'loading') return [note(`${key}:loading`, depth, '正在读取…', 'active', noteWs)];
  if (listing.kind === 'failed') return [note(`${key}:failed`, depth, listing.text, 'err', noteWs)];
  const rows = listing.entries.flatMap((entry) => {
    const row = entryRow(state, workspaceId, entry, depth);
    return row.expanded ? [row, ...rowsOf(state, workspaceId, entry.path, depth + 1)] : [row];
  });
  return [...rows, ...notes(listing, key, depth, noteWs)];
}

function notes(
  listing: Extract<Listing, { kind: 'listed' }>,
  dirKey: string,
  depth: number,
  workspaceId?: string,
): Row[] {
  const out: Row[] = [];
  if (listing.total > listing.entries.length) {
    out.push(
      note(
        `${dirKey}:more`,
        depth,
        `只显示前 ${listing.entries.length} 项，共 ${listing.total} 项`,
        'active',
        workspaceId,
      ),
    );
  }
  if (listing.unnamed > 0) {
    out.push(note(`${dirKey}:unnamed`, depth, `${listing.unnamed} 项的名称不是 UTF-8，未显示`, 'active', workspaceId));
  }
  return out;
}

/** 最近一次完成的操作；没有时为空。 */
export const noticeText = (state: TreeState) => state.notice?.text ?? '';

/** 文件面板显示哪一页：单根需有可用 Workspace；多根项目展示各根（含不可用标记）。 */
export function filesPanelView(state: TreeState, page: 'tree' | 'search') {
  const enabled = !!state.workspaceId || isMultiRootTree(state);
  return { enabled, tree: enabled && page === 'tree', search: enabled && page === 'search' };
}

/** 文件面板跟随的 Workspace：目录此刻可用时的身份与根目录。 */
export function workspaceTarget(
  workspace: { workspace: { id: string; rootPath: string }; directory: { state: string } } | null | undefined,
): { id: string | undefined; root: string | undefined } {
  if (workspace?.directory.state !== 'available') return { id: undefined, root: undefined };
  return { id: workspace.workspace.id, root: workspace.workspace.rootPath };
}

const WHERE = (parent: string, rootLabel?: string) => {
  const prefix = rootLabel ? `[${rootLabel}] ` : '';
  return parent ? `在 ${prefix}${parent} 中` : rootLabel ? `在 [${rootLabel}] 根目录中` : '在根目录中';
};

export type DialogView = {
  title: string;
  text: string;
  confirm: string;
  /** 取消按钮：提示过 durio 正在修改时是「等待」。 */
  cancel: string;
  value: string;
  /** 删除是确认对话（alertdialog），没有名称输入。 */
  role: 'dialog' | 'alertdialog';
  input: boolean;
  problem: string;
};

/** 对话的标题、说明、按钮与没有成功的原因；提示过 durio 正在修改时，确认即仍执行、取消即等待。 */
export function dialogView(state: TreeState): DialogView | undefined {
  const view = kindView(state);
  const busy = state.dialog?.busy;
  if (!view || busy === undefined) return view;
  const text = `durio 正在修改此文件（${busy}）：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。`;
  return { ...view, text: view.text ? `${text}${view.text}` : text, confirm: '仍执行', cancel: '等待' };
}

function kindView(state: TreeState): DialogView | undefined {
  const dialog = state.dialog;
  if (!dialog) return undefined;
  const label = rootLabelOf(state, dialog.workspaceId);
  const tag = label ? `[${label}] ` : '';
  const base = {
    text: '',
    value: '',
    cancel: '取消',
    role: 'dialog' as const,
    input: true,
    problem: dialog.problem ?? '',
  };
  switch (dialog.kind) {
    case 'createFile':
      return { ...base, title: `${WHERE(dialog.parent, label)}新建文件`, confirm: '新建' };
    case 'createDirectory':
      return { ...base, title: `${WHERE(dialog.parent, label)}新建文件夹`, confirm: '新建' };
    case 'rename':
      return { ...base, title: `重命名 ${tag}${dialog.entry.path}`, confirm: '重命名', value: dialog.entry.name };
    case 'delete': {
      const text = deleteText(dialog.unsaved);
      return {
        ...base,
        title: `删除 ${tag}${dialog.entry.path}？`,
        text,
        confirm: '移到废纸篓',
        role: 'alertdialog',
        input: false,
      };
    }
  }
}

function deleteText(unsaved: string[]): string {
  const base = '会移到废纸篓，可在访达中恢复；不会永久删除。';
  if (unsaved.length === 0) return base;
  return `${base}${unsaved.join('、')} 有未保存的修改：删除后内容仍保留在标签中，标为「已在磁盘删除」，可另存。`;
}
