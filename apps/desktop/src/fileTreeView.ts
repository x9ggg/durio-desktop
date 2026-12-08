// 文件树（票 52、票 146；票 22「文件树」「用户文件操作」）：懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。
// 单 Workspace 项目保持扁平单根；多 Workspace 项目以各活动 Workspace 为顶层根节点，以 `(workspaceId, relativePath)`
// 为唯一键维护独立懒加载 `listings`、`expanded`、`busy` 与 `git` 状态，避免多根同名相对路径冲突。
// 列出与操作都由宿主执行并交回实际结果；这里只决定显示什么、操作完成后刷新哪里、标签怎样跟随。
// 票 61：durio 正在修改的文件带 busy 标记（宿主的事实）；用户要新建、重命名或删除它（或含它的文件夹）时先提示，
// 可以等待或仍执行，执行后 Agent 的下一步会重新核对。
import type {
  BatchDeleteOutcome,
  BatchDeleteRequest,
  BatchMoveOutcome,
  BatchMoveRequest,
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
import {
  buildBatchDeleteReport,
  buildBatchMoveReport,
  busyHitKey,
  collectBusyHits,
  crossesGitRepositoryBoundary,
  defaultMoveCandidateIndex,
  directoryBoundary,
  foldBatchFileItems,
  foldSelectedItems,
  formatPathSummary,
  isStrictComponentPrefix,
  normalizeTargetDir,
  partitionByConfirmedBusy,
  resolveMoveDialogSubmission,
  sameGitRepository,
  type BatchFailureDetail,
  type BatchOperationReport,
  type BusyHit,
  type DirectoryBoundary,
  type DirectoryBoundaryInfo,
  type FoldedSkippedDetail,
  type FoldedTreeItem,
  type MoveTargetCandidate,
  type SelectedTreeItem,
} from './fileTreeBatch.ts';
import { GIT_STATUS_LABEL, gitHeadText, gitMark, gitRows } from './gitTreeView.ts';
import { clampMenuPosition, primaryWorkspace, workspaceDirName } from './projectView.ts';
import type { Tone } from './runView.ts';
import { createWatchCoalescer, type WatchCoalescer } from './watchCoalesce.ts';
import { describeDirectory } from './workspaceView.ts';

export {
  crossesGitRepositoryBoundary,
  defaultMoveCandidateIndex,
  directoryBoundary,
  foldSelectedItems,
  normalizeTargetDir,
  resolveMoveDialogSubmission,
  sameGitRepository,
  type BatchFailureDetail,
  type BatchOperationReport,
  type DirectoryBoundary,
  type DirectoryBoundaryInfo,
  type FoldedSkippedDetail,
  type FoldedTreeItem,
  type MoveTargetCandidate,
  type SelectedTreeItem,
};

export type TreeKeyResult = {
  /** 是否在当前事件派发周期内同步消费该按键（用于同步调用 `event.preventDefault()`）。 */
  handled: boolean;
  /** 若按键触发了目录展开／折叠或打开文件，等待其完成的 Promise。 */
  done: Promise<void>;
};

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
  | {
      kind: 'delete';
      entry: TreeEntry;
      workspaceId?: string;
      unsaved: string[];
      problem?: string;
      busy?: string;
      busyAll?: string[];
      confirmedBusyKeys?: string[];
    }
  | {
      kind: 'batchDelete';
      items: SelectedTreeItem[];
      folded: FoldedTreeItem[];
      unsaved: string[];
      busy: string[];
      confirmedBusyKeys: string[];
      problem?: string;
    }
  | {
      kind: 'move';
      workspaceId?: string;
      items: SelectedTreeItem[];
      folded: FoldedTreeItem[];
      targetDir: string;
      targetDirObject?: string;
      unsaved: string[];
      busy: string[];
      confirmedBusyKeys?: string[];
      confirmedTargetDir?: string;
      confirmOnly?: boolean;
      problem?: string;
    };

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
  /** 多选条目键集合（票 158）：单根为相对路径，多根为 `treeNodeKey(workspaceId, relativePath)`。 */
  selectedKeys?: string[];
  /** ⇧+点击／⇧+方向键 连续多选锚点键（票 158）。 */
  selectionAnchorKey?: string;
  /** 当前键盘焦点行键（票 158）。 */
  focusedKey?: string;
  dialog?: TreeDialog;
  notice?: { tone: Tone; text: string };
  /** 批量移动／批量移到废纸篓包含失败或跳过项时的逐项汇报（票 158）。 */
  batchReport?: BatchOperationReport;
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
  /** 同 Workspace 批量移动（票 158）；缺省时单根单文件可退化到 `perform({ kind: 'move' })`。 */
  batchMove?: (request: BatchMoveRequest) => Promise<BatchMoveOutcome>;
  /** 批量移到废纸篓（票 158）；缺省时可退化到逐项 `perform({ kind: 'delete' })`。 */
  batchDelete?: (request: BatchDeleteRequest) => Promise<BatchDeleteOutcome>;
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
    select: (path: string, workspaceId?: string) => selectSingle(s, path, workspaceId),
    selectRoot: (workspaceId: string) => selectRoot(s, workspaceId),
    /** ⌘+点击／Space：切换单项选中状态而不破坏其他多选项（票 158）。 */
    toggleSelect: (path: string, workspaceId?: string) =>
      toggleSelect(s, path, workspaceId ?? activeWorkspaceOf(s.state)),
    /** ⇧+点击／⇧+方向键：按当前可见树顺序从锚点连续多选到目标条目（票 158）。 */
    selectRange: (path: string, workspaceId?: string, additive = false) =>
      selectRange(s, path, workspaceId ?? activeWorkspaceOf(s.state), additive),
    /** 点击一行：结合修饰键分派单选打开、⌘ 切换多选或 ⇧ 连续多选（票 158）。 */
    clickRow: (row: Row, modifiers?: { metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean }) =>
      clickRow(s, row, modifiers),
    /** 右键一行：若该条目已在多选集合内则保留多选，否则切换为单项选中（票 158）。 */
    contextSelectRow: (row: Extract<Row, { kind: 'entry' | 'root' }>) => contextSelectRow(s, row),
    /** 文件树键盘导航与多选／移动／删除等价操作（票 158）。 */
    treeKey: (event: { key: string; metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean }) =>
      handleTreeKey(s, event),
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
        batchReport: undefined,
      });
    },
    startRename: () =>
      withSelected(s, (entry, workspaceId) => ({
        kind: 'rename',
        entry,
        ...(workspaceId !== undefined ? { workspaceId } : {}),
      })),
    /** 打开无鼠标「移动到…」目标目录选择框（票 158）；跨 Workspace 多选立即拒绝。 */
    startMove: () => startMove(s),
    /** 在「移动到…」选择框内懒加载展开某个目录以浏览其子目录（票 158）。 */
    expandMoveTarget: (path: string) => expandMoveTarget(s, path),
    /** 提交「移动到…」目标目录（首次命中 busy 或脏标签时先触发集中确认，二次确认仅放行已确认集合）。 */
    submitMove: (targetDir: string, targetDirObject?: string) => submitMove(s, targetDir, targetDirObject),
    /** 拖放释放移动：跨 Workspace 立即拒绝；同 Workspace 命中 busy／脏标签先集中确认，否则直接执行（票 158）。 */
    dropItems: (
      items: ReadonlyArray<SelectedTreeItem>,
      targetWorkspaceId: string | undefined,
      targetDir: string,
      targetDirObject?: string,
    ) => dropItems(s, items, targetWorkspaceId, targetDir, targetDirObject),
    /** 删除当前单选或多选条目：单选保留原确认框，多选按同根路径分量折叠后弹出单一废纸篓确认框（票 158）。 */
    startDelete: () => startDelete(s),
    /** 新建或重命名对话中的名称。 */
    submit: (name: string) => submit(s, name),
    confirmDelete: () => confirmDelete(s),
    /** 对话的确认按钮：删除／批删走确认删除，移动走提交移动，其余以 `name` 新建或重命名。 */
    confirm: (name: string) => {
      const dialog = s.state.dialog;
      if (dialog?.kind === 'delete' || dialog?.kind === 'batchDelete') return confirmDelete(s);
      if (dialog?.kind === 'move')
        return submitMove(s, dialog.confirmOnly ? dialog.targetDir : name, dialog.targetDirObject);
      return submit(s, name.trim());
    },
    cancel: () => update(s, { dialog: undefined }),
    dismissBatchReport: () => update(s, { batchReport: undefined }),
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
        selectRoot(s, row.workspaceId);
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
    selectedKeys: undefined,
    selectionAnchorKey: undefined,
    focusedKey: undefined,
    dialog: undefined,
    notice: undefined,
    batchReport: undefined,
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
    selectedKeys: undefined,
    selectionAnchorKey: undefined,
    focusedKey: undefined,
    dialog: undefined,
    notice: undefined,
    batchReport: undefined,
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

function selectSingle(s: Session, path: string, workspaceId?: string) {
  const wsId = workspaceId ?? (isMultiRootTree(s.state) ? s.state.selectedWorkspaceId : s.state.workspaceId);
  const key = nodeKey(s.state, wsId, path);
  update(s, {
    selected: path,
    ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
    selectedKeys: [key],
    selectionAnchorKey: key,
    focusedKey: key,
  });
}

function selectRoot(s: Session, workspaceId: string) {
  const key = treeNodeKey(workspaceId, '');
  update(s, {
    selected: undefined,
    selectedWorkspaceId: workspaceId,
    selectedKeys: [],
    selectionAnchorKey: undefined,
    focusedKey: key,
  });
}

/** 当前全部选中的条目键（单选状态自动兼容为 1 项集合）。 */
export function selectedItemKeys(state: TreeState): string[] {
  if (state.selectedKeys !== undefined) return state.selectedKeys;
  if (state.selected === undefined) return [];
  const wsId = isMultiRootTree(state) ? state.selectedWorkspaceId : state.workspaceId;
  return [nodeKey(state, wsId, state.selected)];
}

/** 当前全部选中且在已列出目录中可定位到的条目（按选择顺序、去重）。 */
export function selectedEntries(state: TreeState): SelectedTreeItem[] {
  const seen = new Set<string>();
  const out: SelectedTreeItem[] = [];
  for (const key of selectedItemKeys(state)) {
    if (seen.has(key)) continue;
    seen.add(key);
    const parsed = splitNodeKey(state, key);
    if (!parsed.path) continue;
    const wsId = parsed.workspaceId ?? (isMultiRootTree(state) ? undefined : state.workspaceId);
    const listing = state.listings[nodeKey(state, wsId, parentOf(parsed.path))];
    const entry = listing?.kind === 'listed' ? listing.entries.find((e) => e.path === parsed.path) : undefined;
    if (entry) out.push({ key, workspaceId: wsId, path: parsed.path, entry });
  }
  return out;
}

function entryByKey(state: TreeState, key: string): SelectedTreeItem | undefined {
  const parsed = splitNodeKey(state, key);
  if (!parsed.path) return undefined;
  const wsId = parsed.workspaceId ?? (isMultiRootTree(state) ? undefined : state.workspaceId);
  const listing = state.listings[nodeKey(state, wsId, parentOf(parsed.path))];
  const entry = listing?.kind === 'listed' ? listing.entries.find((e) => e.path === parsed.path) : undefined;
  return entry ? { key, workspaceId: wsId, path: parsed.path, entry } : undefined;
}

function toggleSelect(s: Session, path: string, workspaceId: string | undefined) {
  const key = nodeKey(s.state, workspaceId, path);
  const current = selectedItemKeys(s.state);
  const exists = current.includes(key);
  const nextKeys = exists ? current.filter((k) => k !== key) : [...current, key];
  if (nextKeys.length === 0) {
    update(s, {
      selected: undefined,
      selectedKeys: [],
      selectionAnchorKey: undefined,
      focusedKey: key,
    });
    return;
  }
  const primaryKey = exists ? nextKeys.at(-1)! : key;
  const parsed = splitNodeKey(s.state, primaryKey);
  update(s, {
    selected: parsed.path,
    ...(parsed.workspaceId !== undefined ? { selectedWorkspaceId: parsed.workspaceId } : {}),
    selectedKeys: nextKeys,
    selectionAnchorKey: key,
    focusedKey: key,
  });
}

function selectRange(s: Session, path: string, workspaceId: string | undefined, additive: boolean) {
  const targetKey = nodeKey(s.state, workspaceId, path);
  const visibleEntries = treeRows(s.state).filter((r): r is Extract<Row, { kind: 'entry' }> => r.kind === 'entry');
  const targetIdx = visibleEntries.findIndex((r) => r.key === targetKey);
  if (targetIdx < 0) {
    selectSingle(s, path, workspaceId);
    return;
  }
  const anchorKey = s.state.selectionAnchorKey ?? s.state.focusedKey ?? selectedItemKeys(s.state).at(-1);
  const anchorIdx = anchorKey ? visibleEntries.findIndex((r) => r.key === anchorKey) : -1;
  if (anchorIdx < 0) {
    selectSingle(s, path, workspaceId);
    return;
  }
  const start = Math.min(anchorIdx, targetIdx);
  const end = Math.max(anchorIdx, targetIdx);
  const rangeKeys = visibleEntries.slice(start, end + 1).map((r) => r.key);
  const nextKeys = additive ? Array.from(new Set([...selectedItemKeys(s.state), ...rangeKeys])) : rangeKeys;
  update(s, {
    selected: path,
    ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
    selectedKeys: nextKeys,
    selectionAnchorKey: anchorKey,
    focusedKey: targetKey,
  });
}

async function clickRow(
  s: Session,
  row: Row,
  modifiers?: { metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean },
) {
  if (row.kind === 'note') return;
  if (row.kind === 'root') {
    selectRoot(s, row.workspaceId);
    if (row.available) await toggle(s, '', row.workspaceId);
    return;
  }
  const wsId = row.workspaceId ?? activeWorkspaceOf(s.state);
  const meta = !!(modifiers?.metaKey || modifiers?.ctrlKey);
  if (modifiers?.shiftKey) {
    selectRange(s, row.path, wsId, meta);
    return;
  }
  if (meta) {
    toggleSelect(s, row.path, wsId);
    return;
  }
  await activate(s, row.entry, wsId);
}

function contextSelectRow(s: Session, row: Extract<Row, { kind: 'entry' | 'root' }>) {
  if (row.kind === 'root') {
    selectRoot(s, row.workspaceId);
    return;
  }
  const current = selectedItemKeys(s.state);
  if (current.length > 1 && current.includes(row.key)) {
    update(s, { focusedKey: row.key });
    return;
  }
  selectSingle(s, row.path, row.workspaceId ?? activeWorkspaceOf(s.state));
}

const RESOLVED = Promise.resolve();
const NOT_HANDLED: TreeKeyResult = { handled: false, done: RESOLVED };
const HANDLED_SYNC = (done: Promise<void> = RESOLVED): TreeKeyResult => ({ handled: true, done });

function handleTreeKey(
  s: Session,
  event: { key: string; metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean },
): TreeKeyResult {
  const meta = !!(event.metaKey || event.ctrlKey);
  const lower = event.key.toLowerCase();
  if (event.key === 'Escape') {
    if (s.state.dialog) {
      update(s, { dialog: undefined });
      return HANDLED_SYNC();
    }
    const keys = selectedItemKeys(s.state);
    if (keys.length > 1) {
      const keep = s.state.focusedKey ?? keys.at(-1)!;
      const item = entryByKey(s.state, keep);
      if (item) selectSingle(s, item.path, item.workspaceId);
      else update(s, { selected: undefined, selectedKeys: [], selectionAnchorKey: undefined });
      return HANDLED_SYNC();
    }
    return NOT_HANDLED;
  }
  if (s.state.dialog) return NOT_HANDLED;

  if (meta && event.shiftKey && lower === 'm') {
    startMove(s);
    return HANDLED_SYNC();
  }
  if (meta && lower === 'a') {
    const entries = treeRows(s.state).filter((r): r is Extract<Row, { kind: 'entry' }> => r.kind === 'entry');
    const targetWs = activeWorkspaceOf(s.state);
    const inWs = isMultiRootTree(s.state) ? entries.filter((r) => r.workspaceId === targetWs) : entries;
    if (inWs.length === 0) return HANDLED_SYNC();
    const keys = inWs.map((r) => r.key);
    const last = inWs.at(-1)!;
    update(s, {
      selected: last.path,
      ...(last.workspaceId !== undefined ? { selectedWorkspaceId: last.workspaceId } : {}),
      selectedKeys: keys,
      selectionAnchorKey: keys[0],
      focusedKey: last.key,
    });
    return HANDLED_SYNC();
  }
  if (event.key === 'Backspace' || event.key === 'Delete') {
    if (selectedEntries(s.state).length > 0) {
      startDelete(s);
      return HANDLED_SYNC();
    }
    return NOT_HANDLED;
  }
  if (event.key === 'F2') {
    if (selectedEntries(s.state).length === 1) {
      withSelected(s, (entry, workspaceId) => ({
        kind: 'rename',
        entry,
        ...(workspaceId !== undefined ? { workspaceId } : {}),
      }));
      return HANDLED_SYNC();
    }
    return NOT_HANDLED;
  }

  const focusable = treeRows(s.state).filter(
    (r): r is Extract<Row, { kind: 'root' | 'entry' }> => r.kind === 'root' || r.kind === 'entry',
  );
  if (focusable.length === 0) return NOT_HANDLED;
  const focusKey =
    s.state.focusedKey ??
    selectedItemKeys(s.state).at(-1) ??
    (isMultiRootTree(s.state) && s.state.selectedWorkspaceId
      ? treeNodeKey(s.state.selectedWorkspaceId, '')
      : undefined);
  const currentIdx = focusKey ? focusable.findIndex((r) => r.key === focusKey) : -1;

  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    const step = event.key === 'ArrowDown' ? 1 : -1;
    if (event.shiftKey) {
      const entries = focusable.filter((r): r is Extract<Row, { kind: 'entry' }> => r.kind === 'entry');
      if (entries.length === 0) return HANDLED_SYNC();
      const entryIdx = focusKey ? entries.findIndex((r) => r.key === focusKey) : -1;
      const nextIdx =
        entryIdx < 0 ? (step > 0 ? 0 : entries.length - 1) : Math.max(0, Math.min(entries.length - 1, entryIdx + step));
      const target = entries[nextIdx]!;
      selectRange(s, target.path, target.workspaceId ?? activeWorkspaceOf(s.state), false);
      return HANDLED_SYNC();
    }
    const nextIdx =
      currentIdx < 0
        ? step > 0
          ? 0
          : focusable.length - 1
        : Math.max(0, Math.min(focusable.length - 1, currentIdx + step));
    const target = focusable[nextIdx]!;
    if (meta) {
      update(s, { focusedKey: target.key });
    } else if (target.kind === 'root') {
      selectRoot(s, target.workspaceId);
    } else {
      selectSingle(s, target.path, target.workspaceId ?? activeWorkspaceOf(s.state));
    }
    return HANDLED_SYNC();
  }

  const focused = currentIdx >= 0 ? focusable[currentIdx] : undefined;
  if (!focused) return NOT_HANDLED;

  if (event.key === ' ') {
    if (focused.kind === 'entry') {
      toggleSelect(s, focused.path, focused.workspaceId ?? activeWorkspaceOf(s.state));
    }
    return HANDLED_SYNC();
  }
  if (event.key === 'Enter') {
    if (focused.kind === 'root') {
      selectRoot(s, focused.workspaceId);
      return HANDLED_SYNC(focused.available ? toggle(s, '', focused.workspaceId) : RESOLVED);
    }
    return HANDLED_SYNC(activate(s, focused.entry, focused.workspaceId ?? activeWorkspaceOf(s.state)));
  }
  if (event.key === 'ArrowRight') {
    if (focused.kind === 'root' && focused.available) {
      if (!focused.expanded) return HANDLED_SYNC(toggle(s, '', focused.workspaceId));
      if (currentIdx + 1 < focusable.length) {
        const next = focusable[currentIdx + 1]!;
        if (next.kind === 'entry' && next.workspaceId === focused.workspaceId) {
          selectSingle(s, next.path, next.workspaceId);
        }
      }
      return HANDLED_SYNC();
    }
    if (focused.kind === 'entry' && focused.entry.kind === 'directory') {
      const wsId = focused.workspaceId ?? activeWorkspaceOf(s.state);
      if (!focused.expanded) return HANDLED_SYNC(toggle(s, focused.path, wsId));
      if (currentIdx + 1 < focusable.length) {
        const next = focusable[currentIdx + 1]!;
        if (next.kind === 'entry' && isStrictComponentPrefix(focused.path, next.path)) {
          selectSingle(s, next.path, next.workspaceId ?? wsId);
        }
      }
      return HANDLED_SYNC();
    }
    return NOT_HANDLED;
  }
  if (event.key === 'ArrowLeft') {
    if (focused.kind === 'root' && focused.available && focused.expanded) {
      return HANDLED_SYNC(toggle(s, '', focused.workspaceId));
    }
    if (focused.kind === 'entry') {
      const wsId = focused.workspaceId ?? activeWorkspaceOf(s.state);
      if (focused.entry.kind === 'directory' && focused.expanded) {
        return HANDLED_SYNC(toggle(s, focused.path, wsId));
      }
      const parent = parentOf(focused.path);
      if (parent) {
        selectSingle(s, parent, wsId);
        return HANDLED_SYNC();
      }
      if (isMultiRootTree(s.state) && wsId) {
        selectRoot(s, wsId);
        return HANDLED_SYNC();
      }
    }
    return NOT_HANDLED;
  }
  return NOT_HANDLED;
}

/** 拖拽某一行时携带的条目集合：若该行属于当前多选，则携带全部多选项；否则仅携带该行。 */
export function dragItemsForRow(state: TreeState, row: Extract<Row, { kind: 'entry' }>): SelectedTreeItem[] {
  const keys = selectedItemKeys(state);
  if (keys.length > 1 && keys.includes(row.key)) {
    const items = selectedEntries(state);
    if (items.length > 0) return items;
  }
  return [
    {
      key: row.key,
      workspaceId: row.workspaceId ?? (isMultiRootTree(state) ? undefined : state.workspaceId),
      path: row.path,
      entry: row.entry,
    },
  ];
}

/** 从已列出目录中查找目录 `dirPath` 对应的对象身份（根目录为 undefined）。 */
function directoryEntryObject(state: TreeState, workspaceId: string | undefined, dirPath: string): string | undefined {
  if (!dirPath) return undefined;
  const listing = state.listings[nodeKey(state, workspaceId, parentOf(dirPath))];
  return listing?.kind === 'listed' ? listing.entries.find((e) => e.path === dirPath)?.object : undefined;
}

/** 拖拽释放到某一行时解析出的目标 Workspace、目标目录与目录对象身份（票 158）。 */
export function dropTargetOf(
  state: TreeState,
  row: Extract<Row, { kind: 'root' | 'entry' }>,
): { workspaceId: string | undefined; targetDir: string; targetDirObject?: string } | undefined {
  if (row.kind === 'root') {
    if (!row.available) return undefined;
    return { workspaceId: row.workspaceId, targetDir: '' };
  }
  const workspaceId = row.workspaceId ?? activeWorkspaceOf(state);
  if (row.entry.kind === 'directory') {
    return { workspaceId, targetDir: row.path, targetDirObject: row.entry.object };
  }
  const targetDir = parentOf(row.path);
  const obj = directoryEntryObject(state, workspaceId, targetDir);
  return { workspaceId, targetDir, ...(obj !== undefined ? { targetDirObject: obj } : {}) };
}

/** 行当前是否带有键盘焦点。 */
export function isRowFocused(state: TreeState, row: Row): boolean {
  return state.focusedKey === row.key;
}

async function activate(s: Session, entry: TreeEntry, workspaceId: string | undefined) {
  selectSingle(s, entry.path, workspaceId);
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
  update(s, { dialog: dialog(entry, workspaceId), notice: undefined, batchReport: undefined });
}

function collectUnsavedTabs(s: Session, items: ReadonlyArray<SelectedTreeItem>): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const item of items) {
    for (const tab of s.effects.unsaved(absoluteIn(s.state, item.workspaceId, item.path))) {
      if (!seen.has(tab)) {
        seen.add(tab);
        out.push(tab);
      }
    }
  }
  return out;
}

function formatBusyHits(state: TreeState, hits: ReadonlyArray<BusyHit>): string[] {
  const multi = isMultiRootTree(state);
  return hits.map((hit) => {
    const label = multi ? rootLabelOf(state, hit.workspaceId) : undefined;
    return label ? `[${label}] ${hit.path}` : hit.path;
  });
}

function partitionFoldedByAllowed(
  folded: ReadonlyArray<FoldedTreeItem>,
  allowed: ReadonlyArray<SelectedTreeItem>,
  fallbackWorkspaceId: string | undefined,
): { forwarded: FoldedTreeItem[]; withheldSkipped: FoldedSkippedDetail[] } {
  const allowedKeys = new Set(allowed.map((item) => `${item.workspaceId ?? fallbackWorkspaceId ?? ''}\0${item.path}`));
  const forwarded: FoldedTreeItem[] = [];
  const withheldSkipped: FoldedSkippedDetail[] = [];
  for (const entry of folded) {
    const wsId = entry.item.workspaceId ?? fallbackWorkspaceId ?? '';
    if (allowedKeys.has(`${wsId}\0${entry.coveredBy}`)) {
      forwarded.push(entry);
    } else {
      withheldSkipped.push({ workspaceId: wsId, path: entry.item.path, coveredBy: entry.coveredBy });
    }
  }
  return { forwarded, withheldSkipped };
}

function startDelete(s: Session) {
  const items = selectedEntries(s.state);
  if (items.length === 0) return;
  if (items.length === 1) {
    const only = items[0]!;
    const workspaceId = isMultiRootTree(s.state) ? only.workspaceId : undefined;
    update(s, {
      dialog: {
        kind: 'delete',
        entry: only.entry,
        ...(workspaceId !== undefined ? { workspaceId } : {}),
        unsaved: s.effects.unsaved(absoluteIn(s.state, only.workspaceId, only.path)),
      },
      notice: undefined,
      batchReport: undefined,
    });
    return;
  }
  const { effective, folded } = foldSelectedItems(items);
  const unsaved = collectUnsavedTabs(s, effective);
  const busyHits = collectBusyHits((wsId) => busyOf(s.state, wsId), effective);
  update(s, {
    dialog: {
      kind: 'batchDelete',
      items: effective,
      folded,
      unsaved,
      busy: formatBusyHits(s.state, busyHits),
      confirmedBusyKeys: busyHits.map(busyHitKey),
    },
    notice: undefined,
    batchReport: undefined,
  });
}

function startMove(s: Session) {
  const items = selectedEntries(s.state);
  if (items.length === 0) return;
  const workspaces = new Set(items.map((i) => i.workspaceId ?? s.state.workspaceId));
  if (workspaces.size > 1) {
    update(s, {
      dialog: undefined,
      notice: { tone: 'err', text: '不支持跨工作目录移动。' },
      batchReport: undefined,
    });
    return;
  }
  const workspaceId = items[0]!.workspaceId ?? activeWorkspaceOf(s.state);
  const { effective, folded } = foldSelectedItems(items);
  const unsaved = collectUnsavedTabs(s, effective);
  const busyHits = collectBusyHits((wsId) => busyOf(s.state, wsId), effective);
  update(s, {
    dialog: {
      kind: 'move',
      workspaceId,
      items: effective,
      folded,
      targetDir: '',
      unsaved,
      busy: formatBusyHits(s.state, busyHits),
      confirmOnly: false,
    },
    notice: undefined,
    batchReport: undefined,
  });
}

async function expandMoveTarget(s: Session, path: string) {
  const dialog = s.state.dialog;
  if (dialog?.kind !== 'move') return;
  const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
  await list(s, wsId, path, s.epoch);
}

async function dropItems(
  s: Session,
  rawItems: ReadonlyArray<SelectedTreeItem>,
  targetWorkspaceId: string | undefined,
  rawTargetDir: string,
  targetDirObject?: string,
) {
  if (rawItems.length === 0) return;
  const targetWs = targetWorkspaceId ?? activeWorkspaceOf(s.state);
  const crossWs = rawItems.some((item) => (item.workspaceId ?? s.state.workspaceId) !== targetWs);
  if (crossWs) {
    update(s, {
      dialog: undefined,
      notice: { tone: 'err', text: '不支持跨工作目录移动。' },
      batchReport: undefined,
    });
    return;
  }
  const targetDir = normalizeTargetDir(rawTargetDir);
  const resolvedTargetObj = targetDirObject ?? directoryEntryObject(s.state, targetWs, targetDir);
  const { effective, folded } = foldSelectedItems(rawItems);
  const busyHits = collectBusyHits((wsId) => busyOf(s.state, wsId), effective, targetDir);
  const unsaved = collectUnsavedTabs(s, effective);
  if (busyHits.length > 0 || unsaved.length > 0) {
    update(s, {
      dialog: {
        kind: 'move',
        workspaceId: targetWs,
        items: effective,
        folded,
        targetDir,
        ...(resolvedTargetObj !== undefined ? { targetDirObject: resolvedTargetObj } : {}),
        unsaved,
        busy: formatBusyHits(s.state, busyHits),
        confirmedBusyKeys: busyHits.map(busyHitKey),
        confirmedTargetDir: targetDir,
        confirmOnly: true,
      },
      notice: undefined,
      batchReport: undefined,
    });
    return;
  }
  await executeBatchMove(s, targetWs, effective, folded, targetDir, resolvedTargetObj, [], []);
}

async function submitMove(s: Session, rawTargetDir: string, explicitTargetObject?: string) {
  const dialog = s.state.dialog;
  if (dialog?.kind !== 'move') return;
  const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
  const targetDir = normalizeTargetDir(rawTargetDir);
  const targetDirObject = explicitTargetObject ?? directoryEntryObject(s.state, wsId, targetDir);
  const liveBusyHits = collectBusyHits((id) => busyOf(s.state, id), dialog.items, targetDir);
  const liveUnsaved = collectUnsavedTabs(s, dialog.items);

  const alreadyConfirmed = dialog.confirmedBusyKeys !== undefined && dialog.confirmedTargetDir === targetDir;
  if (!alreadyConfirmed && (liveBusyHits.length > 0 || liveUnsaved.length > 0)) {
    update(s, {
      dialog: {
        ...dialog,
        targetDir,
        ...(targetDirObject !== undefined ? { targetDirObject } : {}),
        unsaved: liveUnsaved,
        busy: formatBusyHits(s.state, liveBusyHits),
        confirmedBusyKeys: liveBusyHits.map(busyHitKey),
        confirmedTargetDir: targetDir,
        confirmOnly: true,
        problem: undefined,
      },
    });
    return;
  }

  const confirmedSet = new Set(dialog.confirmedBusyKeys ?? []);
  const { allowed, withheld } = partitionByConfirmedBusy(
    dialog.items,
    confirmedSet,
    (id) => busyOf(s.state, id),
    targetDir,
  );
  if (allowed.length === 0) {
    update(s, {
      dialog: {
        ...dialog,
        targetDir,
        ...(targetDirObject !== undefined ? { targetDirObject } : {}),
        unsaved: liveUnsaved,
        busy: formatBusyHits(s.state, liveBusyHits),
        confirmedBusyKeys: liveBusyHits.map(busyHitKey),
        confirmedTargetDir: targetDir,
        confirmOnly: true,
        problem: '确认之后有新文件正在被 durio 修改，请重新确认后再继续。',
      },
    });
    return;
  }

  const withheldDetails: BatchFailureDetail[] = withheld.map(({ item, newBusy }) => ({
    workspaceId: item.workspaceId ?? wsId ?? '',
    path: item.path,
    reason: `确认后新增 durio 正在修改的文件（${formatBusyHits(s.state, newBusy).join('、')}），未经确认已跳过。`,
  }));
  const { forwarded, withheldSkipped } = partitionFoldedByAllowed(dialog.folded, allowed, wsId);
  await executeBatchMove(s, wsId, allowed, forwarded, targetDir, targetDirObject, withheldDetails, withheldSkipped);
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
  if (!dialog) return;
  if (dialog.kind === 'delete') {
    const wsId = dialog.workspaceId ?? activeWorkspaceOf(s.state);
    const item: SelectedTreeItem = {
      key: nodeKey(s.state, wsId, dialog.entry.path),
      workspaceId: wsId,
      path: dialog.entry.path,
      entry: dialog.entry,
    };
    const liveBusyHits = collectBusyHits((id) => busyOf(s.state, id), [item]);
    const confirmedSet = new Set(
      dialog.confirmedBusyKeys ?? (dialog.busy ? [busyHitKey({ workspaceId: wsId, path: dialog.busy })] : []),
    );
    const hasUnconfirmed = liveBusyHits.some((hit) => !confirmedSet.has(busyHitKey(hit)));
    if (hasUnconfirmed) {
      const firstUnconfirmed = liveBusyHits.find((hit) => !confirmedSet.has(busyHitKey(hit))) ?? liveBusyHits[0]!;
      const orderedBusy = [
        firstUnconfirmed.path,
        ...liveBusyHits.filter((hit) => hit !== firstUnconfirmed).map((hit) => hit.path),
      ];
      update(s, {
        dialog: {
          ...dialog,
          busy: firstUnconfirmed.path,
          busyAll: orderedBusy,
          confirmedBusyKeys: liveBusyHits.map(busyHitKey),
        },
      });
      return;
    }
    const { path, object } = dialog.entry;
    await operate(s, wsId, { kind: 'delete', path, object }, parentOf(path));
    return;
  }
  if (dialog.kind !== 'batchDelete') return;

  const confirmedSet = new Set(dialog.confirmedBusyKeys);
  const { allowed, withheld } = partitionByConfirmedBusy(dialog.items, confirmedSet, (id) => busyOf(s.state, id));
  if (allowed.length === 0) {
    const liveBusyHits = collectBusyHits((id) => busyOf(s.state, id), dialog.items);
    update(s, {
      dialog: {
        ...dialog,
        busy: formatBusyHits(s.state, liveBusyHits),
        confirmedBusyKeys: liveBusyHits.map(busyHitKey),
        problem: '确认之后有新文件正在被 durio 修改，请重新确认后再继续。',
      },
    });
    return;
  }
  const withheldDetails: BatchFailureDetail[] = withheld.map(({ item, newBusy }) => ({
    workspaceId: item.workspaceId ?? s.state.workspaceId ?? '',
    path: item.path,
    reason: `确认后新增 durio 正在修改的文件（${formatBusyHits(s.state, newBusy).join('、')}），未经确认已跳过。`,
  }));
  const { forwarded, withheldSkipped } = partitionFoldedByAllowed(dialog.folded, allowed, s.state.workspaceId);
  await executeBatchDelete(s, allowed, forwarded, withheldDetails, withheldSkipped);
}

/** 批量移动执行与部分成功同步（仅同步成功项的标签／草稿键与展开目录，并刷新源／目标两端目录）。 */
async function executeBatchMove(
  s: Session,
  workspaceId: string | undefined,
  items: ReadonlyArray<SelectedTreeItem>,
  forwardedFolded: ReadonlyArray<FoldedTreeItem>,
  targetDir: string,
  targetDirObject: string | undefined,
  withheld: ReadonlyArray<BatchFailureDetail>,
  withheldFolded: ReadonlyArray<FoldedSkippedDetail>,
) {
  const wsId = workspaceId ?? activeWorkspaceOf(s.state);
  if (!wsId) return;
  const epoch = s.epoch;
  const dialog = s.state.dialog;
  update(s, { working: true });

  const requestItems = [...items, ...forwardedFolded.map((entry) => entry.item)];
  const request: BatchMoveRequest = {
    sourceWorkspaceId: wsId,
    targetWorkspaceId: wsId,
    targetDir,
    ...(targetDirObject !== undefined ? { targetDirObject } : {}),
    items: requestItems.map((item) => ({
      workspaceId: item.workspaceId ?? wsId,
      path: item.path,
      object: item.entry.object,
    })),
  };

  let outcome: BatchMoveOutcome | string;
  try {
    outcome = await runBatchMoveHost(s.host, request);
  } catch (error) {
    outcome = `没有操作：无法联系宿主（${String(error)}）。`;
  }
  if (s.epoch !== epoch) return;
  update(s, { working: false });

  if (typeof outcome === 'string') {
    update(s, {
      dialog: s.state.dialog === dialog && dialog ? { ...dialog, problem: outcome } : s.state.dialog,
      notice: dialog ? s.state.notice : { tone: 'err', text: outcome },
    });
    return;
  }
  if (outcome.outcome === 'crossWorkspace') {
    const text = '不支持跨工作目录移动。';
    update(s, {
      dialog: undefined,
      notice: { tone: 'err', text },
      batchReport: undefined,
    });
    return;
  }

  // 刷新涉及的全部源父目录与目标目录（含规范化后的实际落盘父目录）。
  const dirsToRefresh = new Set<string>([targetDir]);
  for (const moved of outcome.succeeded) {
    dirsToRefresh.add(parentOf(moved.fromPath));
    dirsToRefresh.add(parentOf(moved.toPath));
  }
  for (const failed of outcome.failed) dirsToRefresh.add(parentOf(failed.path));
  for (const item of items) dirsToRefresh.add(parentOf(item.path));

  const { tone, summary, report } = buildBatchMoveReport(outcome, withheld, outcomeText, withheldFolded);
  const totalFailure =
    outcome.succeeded.length === 0 &&
    (outcome.failed.length > 0 || withheld.length > 0 || (report?.foldedSkipped.length ?? 0) > 0);

  if (totalFailure && dialog && s.state.dialog === dialog) {
    update(s, {
      dialog: { ...dialog, problem: summary },
      batchReport: report,
    });
    for (const dir of dirsToRefresh) {
      if (s.epoch !== epoch) return;
      await list(s, wsId, dir, epoch);
    }
    return;
  }

  update(s, { dialog: undefined });

  // 仅对成功项迁移展开路径、失效缓存、同步编辑器标签与缓冲草稿键。
  const relocations = outcome.succeeded.map((m) => ({
    fromPath: m.fromPath,
    toPath: m.toPath,
    fromAbsolute: m.fromAbsolute,
    toAbsolute: m.toAbsolute,
  }));
  const movedKeys = outcome.succeeded.map((m) => nodeKey(s.state, wsId, m.toPath));
  const lastMoved = outcome.succeeded.at(-1);

  const relocated = applyRelocatedKeys(s.state, wsId, relocations);
  update(s, {
    selected: lastMoved ? lastMoved.toPath : s.state.selected,
    ...(lastMoved ? { selectedWorkspaceId: wsId } : {}),
    selectedKeys: movedKeys.length > 0 ? movedKeys : selectedItemKeys(s.state),
    selectionAnchorKey: movedKeys[0] ?? s.state.selectionAnchorKey,
    focusedKey: movedKeys.at(-1) ?? s.state.focusedKey,
    expanded: relocated.expanded,
    listings: relocated.listings,
    notice: { tone, text: summary },
    batchReport: report,
  });

  for (const move of relocations) {
    if (s.epoch !== epoch) return;
    await s.effects.moved({
      from: move.fromAbsolute,
      to: move.toAbsolute,
      fromPath: move.fromPath,
      toPath: move.toPath,
    });
  }

  for (const dir of dirsToRefresh) {
    if (s.epoch !== epoch) return;
    await list(s, wsId, dir, epoch);
  }
  for (const k of relocated.expanded.filter((p) => !relocated.listings[p])) {
    if (s.epoch !== epoch) return;
    const parsed = splitNodeKey(s.state, k);
    if (parsed.workspaceId === wsId && !dirsToRefresh.has(parsed.path)) {
      await list(s, parsed.workspaceId, parsed.path, epoch);
    }
  }
  if (s.epoch === epoch && s.host.gitStatus && isMultiRootTree(s.state)) {
    scheduleGitRefresh(s, wsId);
  }
}

/** 批量移到废纸篓执行与部分成功同步（仅对成功项移除展开态并通知编辑器标记「已在磁盘删除」）。 */
async function executeBatchDelete(
  s: Session,
  items: ReadonlyArray<SelectedTreeItem>,
  forwardedFolded: ReadonlyArray<FoldedTreeItem>,
  withheld: ReadonlyArray<BatchFailureDetail>,
  withheldFolded: ReadonlyArray<FoldedSkippedDetail>,
) {
  const epoch = s.epoch;
  const dialog = s.state.dialog;
  update(s, { working: true });

  const requestItems = [...items, ...forwardedFolded.map((entry) => entry.item)];
  const request: BatchDeleteRequest = {
    items: requestItems.map((item) => ({
      workspaceId: item.workspaceId ?? s.state.workspaceId ?? '',
      path: item.path,
      object: item.entry.object,
    })),
  };

  let outcome: BatchDeleteOutcome | string;
  try {
    outcome = await runBatchDeleteHost(s.host, request);
  } catch (error) {
    outcome = `没有操作：无法联系宿主（${String(error)}）。`;
  }
  if (s.epoch !== epoch) return;
  update(s, { working: false });

  if (typeof outcome === 'string') {
    update(s, {
      dialog: s.state.dialog === dialog && dialog ? { ...dialog, problem: outcome } : s.state.dialog,
    });
    return;
  }

  const dirsToRefresh = new Map<string, Set<string>>();
  const markRefresh = (wsId: string, path: string) => {
    const set = dirsToRefresh.get(wsId) ?? new Set<string>();
    set.add(parentOf(path));
    dirsToRefresh.set(wsId, set);
  };
  for (const item of items) markRefresh(item.workspaceId ?? s.state.workspaceId ?? '', item.path);
  for (const ok of outcome.succeeded) markRefresh(ok.workspaceId, ok.path);
  for (const fail of outcome.failed) markRefresh(fail.workspaceId, fail.path);

  const { tone, summary, report } = buildBatchDeleteReport(outcome, withheld, outcomeText, withheldFolded);
  const totalFailure =
    outcome.succeeded.length === 0 &&
    (outcome.failed.length > 0 || withheld.length > 0 || (report?.foldedSkipped.length ?? 0) > 0);
  if (totalFailure && dialog && s.state.dialog === dialog) {
    update(s, {
      dialog: { ...dialog, problem: summary },
      batchReport: report,
    });
    for (const [wsId, dirs] of dirsToRefresh) {
      for (const dir of dirs) {
        if (s.epoch !== epoch) return;
        await list(s, wsId, dir, epoch);
      }
    }
    return;
  }

  const isGoneKey = (k: string) => {
    const parsed = splitNodeKey(s.state, k);
    return outcome.succeeded.some(
      (ok) =>
        (parsed.workspaceId ?? s.state.workspaceId) === ok.workspaceId &&
        (parsed.path === ok.path || parsed.path.startsWith(`${ok.path}/`)),
    );
  };
  const remainingSelected = selectedItemKeys(s.state).filter((k) => !isGoneKey(k));
  const nextPrimary = remainingSelected.at(-1);
  const parsedPrimary = nextPrimary ? splitNodeKey(s.state, nextPrimary) : undefined;

  update(s, {
    dialog: undefined,
    selected: parsedPrimary?.path,
    ...(parsedPrimary?.workspaceId !== undefined ? { selectedWorkspaceId: parsedPrimary.workspaceId } : {}),
    selectedKeys: remainingSelected,
    selectionAnchorKey: remainingSelected[0],
    expanded: s.state.expanded.filter((k) => !isGoneKey(k)),
    listings: Object.fromEntries(Object.entries(s.state.listings).filter(([k]) => !isGoneKey(k))),
    notice: { tone, text: summary },
    batchReport: report,
  });

  for (const ok of outcome.succeeded) {
    if (s.epoch !== epoch) return;
    await s.effects.removed(ok.absolute);
  }
  for (const [wsId, dirs] of dirsToRefresh) {
    for (const dir of dirs) {
      if (s.epoch !== epoch) return;
      await list(s, wsId, dir, epoch);
    }
    if (s.epoch === epoch && s.host.gitStatus && isMultiRootTree(s.state)) {
      scheduleGitRefresh(s, wsId);
    }
  }
}

async function runBatchMoveHost(host: TreeHost, request: BatchMoveRequest): Promise<BatchMoveOutcome> {
  if (host.batchMove) return host.batchMove(request);
  if (request.sourceWorkspaceId !== request.targetWorkspaceId) {
    return {
      outcome: 'crossWorkspace',
      sourceWorkspaceId: request.sourceWorkspaceId,
      targetWorkspaceId: request.targetWorkspaceId,
    };
  }
  const { active, folded: foldedSpecs } = foldBatchFileItems(request.items);
  const succeeded: Extract<BatchMoveOutcome, { outcome: 'completed' }>['succeeded'] = [];
  const succeededKeys = new Set<string>();
  const failed: Extract<BatchMoveOutcome, { outcome: 'completed' }>['failed'] = [];
  for (const entry of active) {
    const item = entry.item;
    const res = await host.perform(
      { kind: 'move', path: item.path, object: item.object, targetDir: request.targetDir },
      item.workspaceId,
    );
    if (res.outcome === 'done') {
      succeededKeys.add(`${item.workspaceId}\0${entry.keyPath}`);
      succeeded.push({
        workspaceId: item.workspaceId,
        fromPath: item.path,
        toPath: res.path,
        fromAbsolute: res.previous ?? '',
        toAbsolute: res.absolute,
      });
    } else {
      failed.push({ workspaceId: item.workspaceId, path: item.path, outcome: res });
    }
  }
  return {
    outcome: 'completed',
    workspaceId: request.targetWorkspaceId,
    targetDir: request.targetDir,
    succeeded,
    failed,
    folded: foldedSpecs.map((spec) => ({
      workspaceId: spec.workspaceId,
      path: spec.path,
      coveredBy: spec.coveredBy,
      ancestorSucceeded: succeededKeys.has(`${spec.workspaceId}\0${spec.coveredByKey}`),
    })),
  };
}

async function runBatchDeleteHost(host: TreeHost, request: BatchDeleteRequest): Promise<BatchDeleteOutcome> {
  if (host.batchDelete) return host.batchDelete(request);
  const { active, folded: foldedSpecs } = foldBatchFileItems(request.items);
  const succeeded: BatchDeleteOutcome['succeeded'] = [];
  const succeededKeys = new Set<string>();
  const failed: BatchDeleteOutcome['failed'] = [];
  for (const entry of active) {
    const item = entry.item;
    const res = await host.perform({ kind: 'delete', path: item.path, object: item.object }, item.workspaceId);
    if (res.outcome === 'done') {
      succeededKeys.add(`${item.workspaceId}\0${entry.keyPath}`);
      succeeded.push({ workspaceId: item.workspaceId, path: res.path, absolute: res.absolute });
    } else {
      failed.push({ workspaceId: item.workspaceId, path: item.path, outcome: res });
    }
  }
  return {
    succeeded,
    failed,
    folded: foldedSpecs.map((spec) => ({
      workspaceId: spec.workspaceId,
      path: spec.path,
      coveredBy: spec.coveredBy,
      ancestorSucceeded: succeededKeys.has(`${spec.workspaceId}\0${spec.coveredByKey}`),
    })),
  };
}

function applyRelocatedKeys(
  state: TreeState,
  workspaceId: string | undefined,
  relocations: ReadonlyArray<{ fromPath: string; toPath: string }>,
): { expanded: string[]; listings: Record<string, Listing> } {
  const rewritePath = (p: string) => {
    for (const r of relocations) {
      if (p === r.fromPath) return r.toPath;
      if (p.startsWith(`${r.fromPath}/`)) return r.toPath + p.slice(r.fromPath.length);
    }
    return p;
  };
  const rewriteKey = (k: string) => {
    const parsed = splitNodeKey(state, k);
    if ((parsed.workspaceId ?? state.workspaceId) !== (workspaceId ?? state.workspaceId)) return k;
    const next = rewritePath(parsed.path);
    return next === parsed.path ? k : nodeKey(state, workspaceId, next);
  };
  const listings = Object.fromEntries(Object.entries(state.listings).filter(([k]) => rewriteKey(k) === k));
  const expanded = Array.from(new Set(state.expanded.map(rewriteKey)));
  return { expanded, listings };
}

/** durio 正在修改的、就是 `path` 或在它之下的第一个文件（严格限定在所属 Workspace 内）。 */
const busyAt = (state: TreeState, workspaceId: string | undefined, path: string) =>
  busyOf(state, workspaceId).find((busy) => busy === path || busy.startsWith(`${path}/`));

/**
 * 操作的对象里有 durio 正在修改的文件、且还没提示过它：在对话中提示并停下（返回 true）；已提示过再确认即仍执行。
 */
function warned(s: Session, workspaceId: string | undefined, paths: string[]): boolean {
  const dialog = s.state.dialog;
  if (!dialog || (dialog.kind !== 'createFile' && dialog.kind !== 'createDirectory' && dialog.kind !== 'rename')) {
    return false;
  }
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
    const key = nodeKey(s.state, workspaceId, done.path);
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      selectedKeys: [key],
      selectionAnchorKey: key,
      focusedKey: key,
      notice: { tone: 'ok', text: `已新建 ${done.path}` },
    });
    await s.effects.open(done.path, workspaceId);
  },
  createDirectory: async (s, workspaceId, _op, done, epoch) => {
    const key = nodeKey(s.state, workspaceId, done.path);
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      selectedKeys: [key],
      selectionAnchorKey: key,
      focusedKey: key,
      notice: { tone: 'ok', text: `已新建文件夹 ${done.path}` },
    });
    await toggle(s, done.path, workspaceId, epoch);
  },
  rename: async (s, workspaceId, op, done, epoch) => {
    const from = (op as Extract<FileOperation, { kind: 'rename' }>).path;
    const relocated = applyRelocatedKeys(s.state, workspaceId, [{ fromPath: from, toPath: done.path }]);
    const key = nodeKey(s.state, workspaceId, done.path);
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      selectedKeys: [key],
      selectionAnchorKey: key,
      focusedKey: key,
      expanded: relocated.expanded,
      listings: relocated.listings,
      notice: { tone: 'ok', text: `已将 ${from} 重命名为 ${done.path}` },
    });
    await s.effects.moved({ from: done.previous ?? '', to: done.absolute, fromPath: from, toPath: done.path });
    for (const k of relocated.expanded.filter((p) => !relocated.listings[p])) {
      if (s.epoch !== epoch) return;
      const parsed = splitNodeKey(s.state, k);
      await list(s, parsed.workspaceId, parsed.path, epoch);
    }
  },
  move: async (s, workspaceId, op, done, epoch) => {
    const moveOp = op as Extract<FileOperation, { kind: 'move' }>;
    const from = moveOp.path;
    const relocated = applyRelocatedKeys(s.state, workspaceId, [{ fromPath: from, toPath: done.path }]);
    const key = nodeKey(s.state, workspaceId, done.path);
    update(s, {
      selected: done.path,
      ...(workspaceId !== undefined ? { selectedWorkspaceId: workspaceId } : {}),
      selectedKeys: [key],
      selectionAnchorKey: key,
      focusedKey: key,
      expanded: relocated.expanded,
      listings: relocated.listings,
      notice: { tone: 'ok', text: `已将 ${from} 移动到 ${done.path}` },
    });
    await s.effects.moved({ from: done.previous ?? '', to: done.absolute, fromPath: from, toPath: done.path });
    await list(s, workspaceId, moveOp.targetDir, epoch);
    const actualParent = parentOf(done.path);
    if (s.epoch === epoch && actualParent !== moveOp.targetDir) {
      await list(s, workspaceId, actualParent, epoch);
    }
    for (const k of relocated.expanded.filter((p) => !relocated.listings[p])) {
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
      selectedKeys: [],
      selectionAnchorKey: undefined,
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
    case 'crossWorkspace':
      return '不支持跨工作目录移动。';
    case 'intoSelfOrDescendant':
      return `不能将目录 ${outcome.path} 移动到自身或其子目录（${outcome.targetDir || '根目录'}）中，没有操作。`;
    case 'sameParent':
      return `${outcome.path} 已在目标目录中，无需移动。`;
    case 'subWorkspaceRoot':
      return `${outcome.path} 是（或包含）已登记的子工作目录，不能通过文件树移动或删除。`;
    case 'targetNotDirectory':
      return `目标位置 ${outcome.targetDir} 不是目录，无法移入。`;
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

export type DecoratedRow = Row & { git: string; boundary?: DirectoryBoundaryInfo };

/** 为文件树行附加各自所属 Workspace 的 Git 状态徽标与目录边界信息（区分嵌套仓库、已登记子 Workspace 与普通子目录）。 */
export function gitRowsForTree(rows: Row[], state: TreeState, singleGit?: GitTreeStatus): DecoratedRow[] {
  if (!isMultiRootTree(state)) {
    const git = singleGit ?? (state.workspaceId ? state.gitByWorkspace?.[state.workspaceId] : undefined);
    const wsId = state.workspaceId;
    const rootPath = rootPathOf(state, wsId);
    return gitRows(rows, git).map((row) =>
      row.kind === 'entry' && row.entry.kind === 'directory'
        ? { ...row, boundary: directoryBoundary(row.entry, wsId, rootPath, state.roots, git) }
        : row,
    );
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
  const out: DecoratedRow[] = [];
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
      const status = row.workspaceId ? byWorkspace[row.workspaceId] : undefined;
      const boundary =
        row.entry.kind === 'directory'
          ? directoryBoundary(row.entry, row.workspaceId, rootPathOf(state, row.workspaceId), state.roots, status)
          : undefined;
      out.push({
        ...row,
        git: gitMark(status, row.path),
        ...(boundary ? { boundary } : {}),
      });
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
  const selected =
    state.selectedKeys !== undefined
      ? state.selectedKeys.includes(key)
      : multi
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
  const dialog = state.dialog;
  if (!view || !dialog) return view;
  if (dialog.kind === 'batchDelete') {
    if (dialog.busy.length === 0) return view;
    const text = `durio 正在修改以下文件（${dialog.busy.join('、')}）：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。`;
    return { ...view, text: view.text ? `${text}${view.text}` : text, confirm: '仍执行', cancel: '等待' };
  }
  if (dialog.kind === 'move') {
    if (!dialog.confirmOnly || dialog.busy.length === 0) return view;
    const text = `durio 正在修改以下文件（${dialog.busy.join('、')}）：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。`;
    return { ...view, text: view.text ? `${text}${view.text}` : text, confirm: '仍执行', cancel: '等待' };
  }
  const busy = dialog.busy;
  if (busy === undefined) return view;
  const extraBusy =
    dialog.kind === 'delete' && dialog.busyAll && dialog.busyAll.length > 1
      ? `（另有 ${dialog.busyAll.slice(1).join('、')}）`
      : '';
  const text = `durio 正在修改此文件（${busy}）${extraBusy}：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。`;
  return { ...view, text: view.text ? `${text}${view.text}` : text, confirm: '仍执行', cancel: '等待' };
}

function kindView(state: TreeState): DialogView | undefined {
  const dialog = state.dialog;
  if (!dialog) return undefined;
  const label = dialog.kind === 'batchDelete' ? undefined : rootLabelOf(state, dialog.workspaceId);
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
    case 'batchDelete': {
      const multi = isMultiRootTree(state);
      const itemLabels = dialog.items.map((item) => {
        const wsLabel = multi ? rootLabelOf(state, item.workspaceId) : undefined;
        return wsLabel ? `[${wsLabel}] ${item.path}` : item.path;
      });
      const foldedNote = dialog.folded.length > 0 ? `（含已折叠的 ${dialog.folded.length} 个子项）` : '';
      const summary = formatPathSummary(itemLabels);
      return {
        ...base,
        title: `删除所选的 ${dialog.items.length} 项${foldedNote}？`,
        text: `将移到废纸篓：${summary}。${deleteText(dialog.unsaved)}`,
        confirm: '移到废纸篓',
        role: 'alertdialog',
        input: false,
      };
    }
    case 'move': {
      const itemPaths = dialog.items.map((i) => `${tag}${i.path}`);
      const targetLabel = dialog.targetDir ? `${tag}${dialog.targetDir}` : label ? `[${label}] 根目录` : '根目录';
      const foldedNote = dialog.folded.length > 0 ? `（含已折叠的 ${dialog.folded.length} 个子项）` : '';
      const dirtyNote =
        dialog.unsaved.length > 0
          ? `${dialog.unsaved.join('、')} 有未保存的修改：移动后未保存缓冲与草稿键会自动跟随新路径，仍保持未保存状态。`
          : '';
      if (dialog.confirmOnly) {
        const summary = dialog.items.length > 1 ? `移动对象：${formatPathSummary(itemPaths)}。` : '';
        return {
          ...base,
          title:
            dialog.items.length === 1
              ? `确认将 ${itemPaths[0]} 移动到 ${targetLabel}？`
              : `确认将所选的 ${dialog.items.length} 项${foldedNote}移动到 ${targetLabel}？`,
          text: `${summary}${dirtyNote}`,
          confirm: '确认移动',
          value: dialog.targetDir,
          role: 'alertdialog',
          input: false,
        };
      }
      const header =
        dialog.items.length === 1 ? `移动 ${itemPaths[0]} 到…` : `移动所选的 ${dialog.items.length} 项${foldedNote}到…`;
      const hint = dialog.items.length > 1 ? `对象：${formatPathSummary(itemPaths)}。` : '';
      return {
        ...base,
        title: header,
        text: `${hint}选择同一工作目录内的目标目录（可用方向键导航、→ 展开子目录、回车确认，或直接输入相对路径，留空表示根目录）。${dirtyNote}`,
        confirm: '移动',
        value: dialog.targetDir,
        role: 'dialog',
        input: true,
      };
    }
  }
}

/** 为无鼠标「移动到…」选择框生成目标目录候选清单，按树序列出已加载目录并标注普通目录／嵌套仓库／子工作目录边界。 */
export function moveTargetCandidates(state: TreeState, query = '', singleGit?: GitTreeStatus): MoveTargetCandidate[] {
  const dialog = state.dialog;
  if (dialog?.kind !== 'move') return [];
  const wsId = dialog.workspaceId ?? activeWorkspaceOf(state);
  const rootPath = rootPathOf(state, wsId);
  const rootLabel = rootLabelOf(state, wsId);
  const git = isMultiRootTree(state)
    ? wsId
      ? state.gitByWorkspace?.[wsId]
      : undefined
    : (singleGit ?? (wsId ? state.gitByWorkspace?.[wsId] : undefined));

  const out: MoveTargetCandidate[] = [];
  const allAtRoot = dialog.items.every((item) => parentOf(item.path) === '');
  const rootCrossesGit = dialog.items.some((item) => crossesGitRepositoryBoundary(git, item.path, '') === true);
  out.push({
    path: '',
    label: rootLabel ? `[${rootLabel}] 根目录` : '根目录',
    boundary: { kind: 'directory', nestedRepo: false, badge: '' },
    crossesGitRepo: rootCrossesGit,
    ...(allAtRoot ? { disabledReason: '已在当前目录' } : {}),
    expandable: false,
    expanded: true,
  });

  const walk = (dirPath: string) => {
    const listing = state.listings[nodeKey(state, wsId, dirPath)];
    if (listing?.kind !== 'listed') return;
    for (const entry of listing.entries) {
      if (entry.kind !== 'directory') continue;
      const boundary = directoryBoundary(entry, wsId, rootPath, state.roots, git);
      const isCycle = dialog.items.some(
        (item) =>
          item.entry.kind === 'directory' &&
          (entry.path === item.path || isStrictComponentPrefix(item.path, entry.path)),
      );
      const isSameParent = dialog.items.every((item) => parentOf(item.path) === entry.path);
      const disabledReason = isCycle ? '不能移入自身或子目录' : isSameParent ? '已在当前目录' : undefined;
      const childListing = state.listings[nodeKey(state, wsId, entry.path)];
      const expanded = childListing?.kind === 'listed';
      const crossesGitRepo = dialog.items.some(
        (item) => crossesGitRepositoryBoundary(git, item.path, entry.path) === true,
      );
      out.push({
        path: entry.path,
        label: entry.path,
        object: entry.object,
        boundary,
        crossesGitRepo,
        ...(disabledReason ? { disabledReason } : {}),
        expandable: !expanded,
        expanded,
      });
      if (expanded) walk(entry.path);
    }
  };
  walk('');

  const needle = query.trim().toLowerCase();
  if (!needle) return out;
  return out.filter((c) => c.path.toLowerCase().includes(needle) || c.label.toLowerCase().includes(needle));
}

function deleteText(unsaved: string[]): string {
  const base = '会移到废纸篓，可在访达中恢复；不会永久删除。';
  if (unsaved.length === 0) return base;
  return `${base}${unsaved.join('、')} 有未保存的修改：删除后内容仍保留在标签中，标为「已在磁盘删除」，可另存。`;
}

export type TreeMenuTarget =
  | { kind: 'root'; key: string; workspaceId: string; rootPath: string; label: string }
  | { kind: 'entry'; key: string; workspaceId?: string; path: string; absolute?: string };

export type TreeMenuGitActionKind = 'stage' | 'unstage' | 'discard';

export type TreeMenuGitAction = {
  kind: TreeMenuGitActionKind;
  label: string;
};

export type TreeMenuActionId =
  | 'setActiveWorkspace'
  | 'createFile'
  | 'createDirectory'
  | 'rename'
  | 'move'
  | 'delete'
  | 'reveal'
  | 'copyPath'
  | 'attach'
  | 'gitStage'
  | 'gitUnstage'
  | 'gitDiscard';

export type TreeMenuItemSpec =
  | { kind: 'item'; id: TreeMenuActionId; label: string; danger?: boolean; disabled?: boolean }
  | { kind: 'separator'; id: string };

export type FileTreeMenuOptions = {
  target: TreeMenuTarget;
  selectionCount: number;
  canSetActiveWorkspace: boolean;
  canAttach: boolean;
  gitActions?: ReadonlyArray<TreeMenuGitAction>;
  gitWorking?: boolean;
};

export type TreeMenuState = {
  target: TreeMenuTarget;
  source: 'more' | 'context' | 'keyboard';
  left: number;
  top: number;
};

export type TreeMenuTrigger = {
  target: TreeMenuTarget;
  source: 'more' | 'context' | 'keyboard';
  x: number;
  y: number;
  menuWidth: number;
  menuHeight: number;
  viewport: { width: number; height: number };
  disabled: boolean;
};

const GIT_ACTION_ID: Record<TreeMenuGitActionKind, 'gitStage' | 'gitUnstage' | 'gitDiscard'> = {
  stage: 'gitStage',
  unstage: 'gitUnstage',
  discard: 'gitDiscard',
};

function auxMenuItems(target: TreeMenuTarget, canAttach: boolean): TreeMenuItemSpec[] {
  const absolute = target.kind === 'root' ? target.rootPath : target.absolute;
  const aux: TreeMenuItemSpec[] = [];
  if (absolute) {
    aux.push(
      { kind: 'item', id: 'reveal', label: '在访达中显示' },
      { kind: 'item', id: 'copyPath', label: '复制路径' },
    );
  }
  if (canAttach) {
    aux.push({ kind: 'item', id: 'attach', label: '添加到上下文' });
  }
  return aux.length > 0 ? [{ kind: 'separator', id: 'sep-aux' }, ...aux] : [];
}

function gitMenuItems(actions: ReadonlyArray<TreeMenuGitAction> | undefined, working: boolean): TreeMenuItemSpec[] {
  if (!actions || actions.length === 0) return [];
  return [
    { kind: 'separator', id: 'sep-git' },
    ...actions.map((action): TreeMenuItemSpec => ({
      kind: 'item',
      id: GIT_ACTION_ID[action.kind],
      label: action.label,
      ...(action.kind === 'discard' ? { danger: true } : {}),
      ...(working ? { disabled: true } : {}),
    })),
  ];
}

/** 投影文件树浮层操作菜单项：多选时收敛为批量移动与批量移到废纸篓，单选/根按权限完整展开并合并可用 Git 文件动作。 */
export function buildFileTreeMenuItems(options: FileTreeMenuOptions): TreeMenuItemSpec[] {
  if (options.target.kind === 'entry' && options.selectionCount > 1) {
    return [
      { kind: 'item', id: 'move', label: '移动到…' },
      { kind: 'item', id: 'delete', label: `移到废纸篓（${options.selectionCount}）`, danger: true },
    ];
  }
  const items: TreeMenuItemSpec[] = [];
  if (options.canSetActiveWorkspace) {
    items.push({ kind: 'item', id: 'setActiveWorkspace', label: '设为当前工作目录' });
    items.push({ kind: 'separator', id: 'sep-workspace' });
  }
  items.push(
    { kind: 'item', id: 'createFile', label: '新建文件' },
    { kind: 'item', id: 'createDirectory', label: '新建文件夹' },
  );
  if (options.target.kind === 'entry') {
    items.push(
      { kind: 'item', id: 'rename', label: '重命名' },
      { kind: 'item', id: 'move', label: '移动到…' },
      { kind: 'item', id: 'delete', label: '删除', danger: true },
    );
  }
  items.push(...auxMenuItems(options.target, options.canAttach));
  items.push(...gitMenuItems(options.gitActions, Boolean(options.gitWorking)));
  return items;
}

/** 键盘 ContextMenu / Shift+F10 解析目标行：优先匹配当前 DOM 聚焦行，再回退到状态焦点行。 */
export function resolveContextMenuRow<T extends Row>(
  rows: ReadonlyArray<T>,
  state: TreeState,
  domRowKey?: string,
): Extract<T, { kind: 'entry' | 'root' }> | undefined {
  const isActionable = (r: T): r is Extract<T, { kind: 'entry' | 'root' }> => r.kind !== 'note';
  if (domRowKey) {
    const byDom = rows.find((r): r is Extract<T, { kind: 'entry' | 'root' }> => isActionable(r) && r.key === domRowKey);
    if (byDom) return byDom;
  }
  return rows.find((r): r is Extract<T, { kind: 'entry' | 'root' }> => isActionable(r) && isRowFocused(state, r));
}

/** 文件树浮层菜单状态转移：重复点击同一行 `⋯` 收起，禁用态禁止打开，坐标按视口钳制。 */
export function nextTreeMenuState(current: TreeMenuState | null, trigger: TreeMenuTrigger): TreeMenuState | null {
  if (trigger.disabled) return null;
  if (trigger.source === 'more' && current?.source === 'more' && current.target.key === trigger.target.key) {
    return null;
  }
  const { left, top } = clampMenuPosition(
    trigger.x,
    trigger.y,
    trigger.menuWidth,
    trigger.menuHeight,
    trigger.viewport.width,
    trigger.viewport.height,
  );
  return { target: trigger.target, source: trigger.source, left, top };
}
