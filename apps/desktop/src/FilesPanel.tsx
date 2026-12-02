// 文件面板（票 52、票 146）：单／多根文件树与用户文件操作、多根全局搜索、快速打开（⌘P）。
// 判断都在 fileTreeView.ts 与 searchView.ts（已测试的纯函数与控制器）；这里只按其结果渲染，并把打开、改名与删除的结果交给编辑器。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_FILES_BUSY,
  EVENT_RUN_CHANGED,
  type ApplyReplaceOutcome,
  type ApplyReplaceRequest,
  type AttachmentRequest,
  type BatchDeleteOutcome,
  type BatchDeleteRequest,
  type BatchMoveOutcome,
  type BatchMoveRequest,
  type BusyFiles,
  type FileOperation,
  type FileOperationOutcome,
  type FileWatchEvent,
  type GitBranches,
  type GitTreeStatus,
  type ListDirectory,
  type ListFiles,
  type ProjectView,
  type ReplaceOperationSummary,
  type ReplacePreviewOutcome,
  type ReplacePreviewRequest,
  type SearchOutcome,
  type SearchQuery,
  type SearchScope,
  type UndoReplaceOutcome,
  type UndoReplaceRequest,
} from '@durio/protocol';
import { unsavedUnder, type Editor, type EditorState } from './editorView.ts';
import {
  defaultMoveCandidateIndex,
  dialogView,
  dragItemsForRow,
  dropTargetOf,
  filesPanelView,
  followTree,
  gitRowsForTree,
  isMultiRootTree,
  isRowFocused,
  moveTargetCandidates,
  noticeText,
  resolveMoveDialogSubmission,
  selectedEntries,
  selectedTarget,
  treeRows,
  workspaceTarget,
  type DecoratedRow,
  type DialogView,
  type Row,
  type SelectedTreeItem,
  type Tree,
  type TreeState,
} from './fileTreeView.ts';
import './editor/editorTerminal.css';
import { LITERAL } from './literalInput.ts';
import { Icon, IconButton, Segmented } from './ui/index.ts';
import { followGitTree, gitHeader, gitHeadText, type GitTreeView } from './gitTreeView.ts';
import { GitFileMenu, useGitPanel, type GitPanelControls } from './GitPanelControls.tsx';
import { primaryWorkspace } from './projectView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import { treeAttachment } from './turnContextView.ts';
import {
  collectDirtyBuffers,
  followReplace,
  replacePanelView,
  skipReasonText,
  undoConflictText,
  type ReplaceFileGroupView,
  type ReplaceForm,
  type ReplaceState,
} from './replaceView.ts';
import {
  dispatchQuickOpenShortcut,
  followQuickOpen,
  followSearch,
  hasBlockingModalDialog,
  QUICK_OPEN_DIALOG_ATTR,
  quickOpenCommandFilter,
  quickOpenView,
  searchView,
  type MatchGroup,
  type QuickOpenState,
  type SearchForm,
  type SearchScopeKind,
  type SearchState,
} from './searchView.ts';
import {
  createQuickOpenFocusTracker,
  defaultQuickOpenIndex,
  executeWorkbenchCommand,
  matchWorkbenchCommands,
  moveQuickOpenIndex,
  resolveQuickOpenSubmit,
  type QuickOpenCloseReason,
  type WorkbenchCommandHandlers,
  type WorkbenchCommandItem,
} from './workbenchCommandView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-50';

type Files = ReturnType<typeof useFiles>;

/** 文件树、搜索与快速打开的控制器；跟随当前 Project（含全部活动 Workspace）与文件监听事件。 */
export function useFiles(
  project: ProjectView | null | undefined,
  editorState: EditorState,
  editor: Editor,
  binding: MonacoBinding,
) {
  const workspace = project === undefined ? undefined : project === null ? null : (primaryWorkspace(project) ?? null);
  const latest = useRef(editorState);
  latest.current = editorState;
  const branchCache = useRef(new Map<string, string | null>());
  const [tree, setTree] = useState<TreeState>({ listings: {}, expanded: [''], working: false, busy: [] });
  const [search, setSearch] = useState<SearchState>({ running: false });
  const [replace, setReplace] = useState<ReplaceState>({
    previewing: false,
    refreshingPreview: false,
    applying: false,
    undoing: false,
    recent: [],
  });
  const latestProject = useRef(project);
  latestProject.current = project;
  const [quick, setQuick] = useState<QuickOpenState>({
    shown: false,
    loading: false,
    query: '',
    scope: 'currentWorkspace',
  });
  const [quickShowSeq, setQuickShowSeq] = useState(0);
  const [git, setGit] = useState<GitTreeView>({});
  useEffect(() => {
    if (!git.workspaceId || !git.status) return;
    if (git.status.state === 'ready') {
      branchCache.current.set(git.workspaceId, gitHeadText(git.status.repository.head));
    } else if (git.status.state === 'notRepository') {
      branchCache.current.set(git.workspaceId, null);
    }
  }, [git]);
  const control = useMemo(
    () => ({
      git: followGitTree(
        (workspaceId) => invoke<GitTreeStatus>('git_tree_status', { workspaceId }),
        setGit,
        (workspaceId) => invoke<void>('open_repository_root', { workspaceId }),
      ),
      tree: followTree(
        {
          list: (path, workspaceId) =>
            invoke<ListDirectory>('list_directory', { workspaceId: workspaceId ?? null, path }),
          perform: (operation: FileOperation, workspaceId) =>
            invoke<FileOperationOutcome>('perform_file_operation', { workspaceId: workspaceId ?? null, operation }),
          batchMove: (request: BatchMoveRequest) => invoke<BatchMoveOutcome>('batch_move_files', { request }),
          batchDelete: (request: BatchDeleteRequest) => invoke<BatchDeleteOutcome>('batch_delete_files', { request }),
          busy: (workspaceId) => invoke<BusyFiles>('busy_files', { workspaceId }),
          gitStatus: (workspaceId) => invoke<GitTreeStatus>('git_tree_status', { workspaceId }),
        },
        {
          open: (path, workspaceId) => editor.navigate(path, undefined, workspaceId),
          moved: (move) => editor.moved(move, (key) => binding.snapshot(key)),
          removed: (absolute) => editor.removed(absolute),
          unsaved: (absolute) => unsavedUnder(latest.current, absolute),
        },
        setTree,
      ),
      search: followSearch(
        { search: (query: SearchQuery) => invoke<SearchOutcome>('search_project', { query }) },
        setSearch,
      ),
      replace: followReplace(
        {
          previewReplace: (request: ReplacePreviewRequest) =>
            invoke<ReplacePreviewOutcome>('preview_replace', { request }),
          applyReplace: (request: ApplyReplaceRequest) => invoke<ApplyReplaceOutcome>('apply_replace', { request }),
          undoReplace: (request: UndoReplaceRequest) => invoke<UndoReplaceOutcome>('undo_replace', { request }),
          recentReplaceOperations: (projectId: string, limit?: number) =>
            invoke<ReplaceOperationSummary[]>('recent_replace_operations', { projectId, limit: limit ?? 10 }),
        },
        {
          dirtyBuffers: () => {
            const ids = latestProject.current?.workspaces.map((w) => w.workspace.id);
            const allowed = ids ? new Set(ids) : undefined;
            return collectDirtyBuffers(latest.current, (key) => binding.snapshot(key), allowed);
          },
          applyBufferEdits: (target, generation, revision, edits) =>
            binding.applyReplaceEdits(target, generation, revision, edits),
          refreshReplaced: (targets) => editor.refreshReplaced(targets),
        },
        setReplace,
      ),
      quick: followQuickOpen(
        {
          list: (scope?: SearchScope) => invoke<ListFiles>('list_files', { scope: scope ?? null }),
          listProjects: () => invoke<ProjectView[]>('list_projects', { includeArchived: false }),
          readBranch: async (workspaceId) => {
            try {
              const branches = await invoke<GitBranches>('git_branches', { workspaceId });
              const label = gitHeadText(branches.head);
              branchCache.current.set(workspaceId, label);
              return label;
            } catch {
              return branchCache.current.get(workspaceId) ?? null;
            }
          },
        },
        setQuick,
      ),
    }),
    [editor, binding],
  );
  const showQuick = useCallback(
    (initialQuery?: string) => {
      setQuickShowSeq((seq) => seq + 1);
      return control.quick.show(initialQuery);
    },
    [control],
  );
  useFollowProject(control, project);
  useFileEvents(control);
  useQuickOpenShortcut(showQuick);
  const gitPanel = useGitPanel(workspaceTarget(workspace).id, control.git, editor, git.status);
  return { tree, search, replace, quick, quickShowSeq, showQuick, git, gitPanel, control, workspace, project };
}

/** 当前 Project 或其下 Workspace 集合／目录可用性变化：按项目重新附着单／多根树、搜索与快速打开。 */
function useFollowProject(control: Files['control'], project: ProjectView | null | undefined) {
  const projectRef = useRef(project);
  projectRef.current = project;
  const projectId = project?.project.id ?? '';
  const activeId = project?.project.activeWorkspaceId ?? '';
  const workspacesKey = project
    ? project.workspaces.map((w) => `${w.workspace.id}:${w.workspace.rootPath}:${w.directory.state}`).join('|')
    : '';
  const primary = project ? (primaryWorkspace(project) ?? null) : null;
  const primaryTarget = workspaceTarget(primary);
  const ready = project !== undefined;

  useEffect(() => {
    if (!ready) return;
    const current = projectRef.current;
    void control.tree.attachProject(current);
    control.search.attachProject(current);
    control.replace.attachProject(current);
    control.quick.attachProject(current);
    void control.git.attach(primaryTarget.id);
    return () => {
      control.tree.cancelGit();
      void control.git.attach(undefined);
    };
  }, [control, ready, projectId, activeId, workspacesKey, primaryTarget.id]);
}

function useFileEvents(control: Files['control']) {
  useEffect(() => {
    const subscription = listen<FileWatchEvent>(EVENT_FILE_WATCH, ({ payload }) => {
      void control.tree.fileEvent(payload);
      control.search.fileEvent(payload);
      control.replace.fileEvent(payload);
      control.quick.fileEvent(payload);
      void control.git.fileEvent(payload);
    });
    const busy = listen<BusyFiles>(EVENT_FILES_BUSY, ({ payload }) => control.tree.busyChanged(payload));
    const runs = listen(EVENT_RUN_CHANGED, () => {
      void control.git.runChanged();
      control.tree.scheduleGitRefresh();
    });
    return () => {
      void subscription.then((unlisten) => unlisten());
      void busy.then((unlisten) => unlisten());
      void runs.then((unlisten) => unlisten());
    };
  }, [control]);
}

/** ⌘P（文件快速打开）与 ⌘⇧P（工作台命令模式）共用的唯一快捷键分发（捕获阶段，编辑器或欢迎屏获得焦点时均有效）。 */
function useQuickOpenShortcut(show: (initialQuery?: string) => Promise<void>) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      dispatchQuickOpenShortcut(e, {
        blocked: hasBlockingModalDialog(document),
        open: (initialQuery) => {
          void show(initialQuery);
        },
      });
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [show]);
}

/** 外部入口（如命令面板 `>`）请求聚焦文件面板指定子页签或全局替换输入框（票 157／160）。 */
export type FilesPanelFocusRequest = {
  target: 'tree' | 'search' | 'replace';
  seq: number;
};

export function FilesPanel({
  files,
  editor,
  onAttach,
  onSelectWorkspace,
  focusRequest,
  workbenchVisible = true,
  isCompact = false,
  onCollapse,
}: {
  files: Files;
  editor: Editor;
  onAttach: (attachment: AttachmentRequest) => void;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  focusRequest?: FilesPanelFocusRequest;
  workbenchVisible?: boolean;
  isCompact?: boolean;
  onCollapse?: () => void;
}) {
  const [page, setPage] = useState<'tree' | 'search'>('tree');
  const [replaceFocusSeq, setReplaceFocusSeq] = useState<{ mode: 'search' | 'replace'; seq: number }>();
  const treeContainerRef = useRef<HTMLDivElement>(null);
  const handledTreeFocusSeqRef = useRef(0);
  useEffect(() => {
    if (!focusRequest) return;
    if (focusRequest.target === 'tree') {
      setPage('tree');
    } else {
      setPage('search');
      setReplaceFocusSeq({ mode: focusRequest.target, seq: focusRequest.seq });
    }
  }, [focusRequest]);
  const view = filesPanelView(files.tree, page);
  useEffect(() => {
    if (focusRequest?.target !== 'tree' || !view.tree || !workbenchVisible) return;
    if (handledTreeFocusSeqRef.current === focusRequest.seq) return;
    const container = treeContainerRef.current;
    const target = container?.querySelector<HTMLElement>('[role="tree"]') ?? container;
    target?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    target?.focus();
    handledTreeFocusSeqRef.current = focusRequest.seq;
  }, [focusRequest, view.tree, workbenchVisible]);
  const activeWorkspaceId = files.project?.project.activeWorkspaceId ?? files.workspace?.workspace.id;
  return (
    <section className="du-ft-panel" aria-label="文件">
      <div className="du-ft-head">
        <Segmented
          role="tablist"
          stretch
          label="文件面板视图"
          value={page}
          onChange={setPage}
          options={[
            { value: 'tree', label: '文件树' },
            { value: 'search', label: '搜索与替换' },
          ]}
        />
        <IconButton
          icon="search"
          size="sm"
          label="快速打开（⌘P）"
          onClick={() => void files.showQuick(view.enabled ? '' : '#')}
        />
        {onCollapse && (
          <IconButton icon="x" size="sm" label={isCompact ? '收起临时文件树' : '收起文件树'} onClick={onCollapse} />
        )}
      </div>
      <div className="du-ft-body">
        <p hidden={view.enabled} className="px-1 py-2 text-xs text-muted">
          打开文件夹后显示其中的文件。
        </p>
        <div
          ref={treeContainerRef}
          tabIndex={-1}
          hidden={!view.tree}
          className="flex min-h-0 flex-1 flex-col outline-none"
        >
          <FileTree
            key={`${files.tree.projectId ?? ''}:${files.tree.workspaceId ?? ''}:${files.tree.root ?? ''}:${files.tree.roots?.length ?? 0}`}
            state={files.tree}
            activeWorkspaceId={activeWorkspaceId}
            tree={files.control.tree}
            git={files.git}
            gitControl={files.control.git}
            panel={files.gitPanel}
            onAttach={onAttach}
            onSelectWorkspace={onSelectWorkspace}
          />
        </div>
        <div hidden={!view.search} className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          <SearchPanel
            state={files.search}
            replaceState={files.replace}
            files={files}
            editor={editor}
            visible={workbenchVisible && view.search}
            focusRequest={replaceFocusSeq}
          />
        </div>
      </div>
    </section>
  );
}

// —— 文件树 ——

type Attach = (attachment: AttachmentRequest) => void;

type TreeMenuTarget =
  | { kind: 'root'; workspaceId: string; rootPath: string; label: string }
  | { kind: 'entry'; workspaceId?: string; path: string; absolute?: string };

function FileTree({
  state,
  activeWorkspaceId,
  tree,
  git,
  gitControl,
  panel,
  onAttach,
  onSelectWorkspace,
}: {
  state: TreeState;
  activeWorkspaceId?: string;
  tree: Tree;
  git: GitTreeView;
  gitControl: Files['control']['git'];
  panel: GitPanelControls;
  onAttach: Attach;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
}) {
  const multi = isMultiRootTree(state);
  const [menu, setMenu] = useState<TreeMenuTarget>();
  const [dragItems, setDragItems] = useState<SelectedTreeItem[]>();
  const [dropKey, setDropKey] = useState<string>();
  const selection = selectedEntries(state);
  const openMenu = (row: Extract<Row, { kind: 'entry' | 'root' }>) => {
    if (row.kind === 'root') {
      if (!row.available) return;
      tree.contextSelectRow(row);
      setMenu({ kind: 'root', workspaceId: row.workspaceId, rootPath: row.rootPath, label: row.label });
      return;
    }
    const workspaceId = row.workspaceId ?? state.workspaceId;
    tree.contextSelectRow(row);
    const rootPath = workspaceId
      ? (state.roots?.find((r) => r.workspaceId === workspaceId)?.rootPath ?? state.root)
      : state.root;
    setMenu({
      kind: 'entry',
      workspaceId,
      path: row.path,
      ...(rootPath ? { absolute: `${rootPath}/${row.path}` } : {}),
    });
  };
  // GitFileMenu 的 panel 绑定到当前主 Workspace（git.workspaceId），绝不能把其他根的 Git 状态喂给它，
  // 否则右键非主根的暂存／放弃会误改主 Workspace 的同名路径（票 146）。
  const menuEntry = menu?.kind === 'entry' ? menu : undefined;
  const menuMatchesPrimaryGit =
    !!menuEntry &&
    selection.length <= 1 &&
    !!git.workspaceId &&
    (menuEntry.workspaceId ?? state.workspaceId) === git.workspaceId;
  const noticeTone =
    state.notice?.tone === 'err' ? 'text-err' : state.notice?.tone === 'active' ? 'text-active' : 'text-ok';
  const rows = gitRowsForTree(treeRows(state), state, git.status);
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2">
      {multi ? (
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
          <span>多工作目录（{state.roots?.length ?? 0} 个根）</span>
          <button
            type="button"
            onClick={() => {
              void tree.refreshGit();
              void gitControl.refresh();
            }}
            className={BUTTON}
          >
            刷新 Git
          </button>
        </div>
      ) : (
        <GitTreeHeader state={git} control={gitControl} />
      )}
      <TreeToolbar state={state} selectionCount={selection.length} tree={tree} onAttach={onAttach} />
      {menu && (
        <TreeContextMenu
          menu={menu}
          selectionCount={selection.length}
          tree={tree}
          activeWorkspaceId={activeWorkspaceId}
          showNonPrimaryGitHint={multi && menu.kind === 'entry' && selection.length <= 1 && !menuMatchesPrimaryGit}
          onSelectWorkspace={onSelectWorkspace}
          close={() => setMenu(undefined)}
        />
      )}
      <GitFileMenu
        panel={panel}
        git={git}
        workspaceId={git.workspaceId}
        path={menuMatchesPrimaryGit ? menuEntry.path : undefined}
        close={() => setMenu(undefined)}
      />
      <p
        role={state.notice?.tone === 'err' ? 'alert' : 'status'}
        className={`text-sm break-all empty:hidden ${noticeTone}`}
      >
        {noticeText(state)}
      </p>
      {state.batchReport && (
        <div
          role="alert"
          className="flex flex-col gap-1 rounded-md border border-line bg-subtle px-3 py-2 text-xs text-body"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="font-medium text-err">
              {state.batchReport.kind === 'move' ? '批量移动明细' : '批量移到废纸篓明细'}（成功{' '}
              {state.batchReport.succeededCount} 项，失败／跳过{' '}
              {state.batchReport.failed.length + state.batchReport.foldedSkipped.length} 项）
            </span>
            <button type="button" onClick={tree.dismissBatchReport} className={BUTTON}>
              关闭
            </button>
          </div>
          <ul className="list-disc space-y-0.5 pl-4">
            {state.batchReport.failed.map((item) => (
              <li key={`${item.workspaceId}:${item.path}`} className="break-all text-err">
                <span className="font-mono">{item.path}</span>：{item.reason}
              </li>
            ))}
            {state.batchReport.foldedSkipped.map((item) => (
              <li key={`folded:${item.workspaceId}:${item.path}`} className="break-all text-muted">
                <span className="font-mono">{item.path}</span>：父目录{' '}
                <span className="font-mono">{item.coveredBy}</span> 未完成，已跳过
              </li>
            ))}
          </ul>
        </div>
      )}
      <TreeDialogForm state={state} gitStatus={git.status} tree={tree} />
      <div
        role="tree"
        aria-label="文件树"
        aria-multiselectable={true}
        tabIndex={0}
        onKeyDown={(e) => {
          const target = e.target as HTMLElement | null;
          if ((e.key === 'Enter' || e.key === ' ') && target?.closest('[data-tree-aux-action]')) return;
          const result = tree.treeKey({
            key: e.key,
            metaKey: e.metaKey,
            ctrlKey: e.ctrlKey,
            shiftKey: e.shiftKey,
          });
          if (result.handled) e.preventDefault();
        }}
        onDragOver={(e) => {
          if (!dragItems || multi || !state.workspaceId) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = 'move';
        }}
        onDrop={(e) => {
          if (!dragItems || multi || !state.workspaceId) return;
          e.preventDefault();
          const items = dragItems;
          setDragItems(undefined);
          setDropKey(undefined);
          void tree.dropItems(items, state.workspaceId, '');
        }}
        className="du-ft-tree focus:outline-none"
      >
        {rows.map((row) => (
          <TreeRow
            key={row.key}
            row={row}
            state={state}
            tree={tree}
            activeWorkspaceId={activeWorkspaceId}
            dragging={!!dragItems}
            isDropTarget={dropKey === row.key}
            onDragStartRow={(entryRow) => setDragItems(dragItemsForRow(state, entryRow))}
            onDragEndRow={() => {
              setDragItems(undefined);
              setDropKey(undefined);
            }}
            onDragOverRow={(targetRow) => setDropKey(targetRow.key)}
            onDragLeaveRow={(targetRow) => setDropKey((prev) => (prev === targetRow.key ? undefined : prev))}
            onDropOnRow={(targetRow) => {
              const items = dragItems;
              setDragItems(undefined);
              setDropKey(undefined);
              if (!items) return;
              const target = dropTargetOf(state, targetRow);
              if (!target) return;
              void tree.dropItems(items, target.workspaceId, target.targetDir, target.targetDirObject);
            }}
            onSelectWorkspace={onSelectWorkspace}
            onMenu={openMenu}
          />
        ))}
      </div>
    </div>
  );
}

function GitTreeHeader({ state, control }: { state: GitTreeView; control: Files['control']['git'] }) {
  const view = gitHeader(state.status);
  return (
    <div hidden={!state.workspaceId} className="flex flex-wrap items-center gap-2 text-xs">
      <span role="status" className="break-all">
        {view.text}
      </span>
      <span role="alert" className="text-err empty:hidden">
        {state.notice}
      </span>
      <button type="button" onClick={() => void control.refresh()} className={BUTTON}>
        刷新 Git
      </button>
      {view.root && (
        <button type="button" onClick={() => void control.openRoot()} className={BUTTON}>
          改为打开仓库根
        </button>
      )}
    </div>
  );
}

const reveal = (path: string) => invoke<void>('show_file', { path, reveal: true });

function TreeToolbar({
  state,
  selectionCount,
  tree,
  onAttach,
}: {
  state: TreeState;
  selectionCount: number;
  tree: Tree;
  onAttach: Attach;
}) {
  const target = selectedTarget(state);
  const absolute = target.absolute;
  const canCreate = !!target.workspaceId;
  const hasSelection = selectionCount > 0;
  const singleSelected = selectionCount === 1 && !!absolute;
  const attachment = selectionCount <= 1 ? treeAttachment(state) : undefined;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <button
        type="button"
        disabled={!canCreate}
        onClick={() => tree.startCreate('createFile', target.workspaceId)}
        className={BUTTON}
      >
        新建文件
      </button>
      <button
        type="button"
        disabled={!canCreate}
        onClick={() => tree.startCreate('createDirectory', target.workspaceId)}
        className={BUTTON}
      >
        新建文件夹
      </button>
      <button type="button" disabled={!singleSelected} onClick={tree.startRename} className={BUTTON}>
        重命名
      </button>
      <button type="button" disabled={!hasSelection} onClick={tree.startMove} className={BUTTON}>
        移动到…
      </button>
      <button type="button" disabled={!hasSelection} onClick={tree.startDelete} className={BUTTON}>
        {selectionCount > 1 ? `移到废纸篓（${selectionCount}）` : '删除'}
      </button>
      <button type="button" disabled={!singleSelected} onClick={() => void reveal(absolute!)} className={BUTTON}>
        在访达中显示
      </button>
      <button
        type="button"
        disabled={!singleSelected}
        onClick={() => void navigator.clipboard.writeText(absolute!)}
        className={BUTTON}
      >
        复制路径
      </button>
      <button type="button" disabled={!attachment} onClick={() => onAttach(attachment!)} className={BUTTON}>
        加入下一 Turn
      </button>
      {selectionCount > 1 && <span className="text-xs text-muted">已选 {selectionCount} 项</span>}
    </div>
  );
}

const TONE: Record<Row['tone'], string> = {
  primary: 'text-primary',
  faint: 'text-faint',
  ok: 'text-muted',
  active: 'text-active',
  err: 'text-err',
};

/** 右键菜单：严格携带目标根节点／条目所属的 workspaceId，多选时保留多选并提供批量移动与批量移到废纸篓。 */
function TreeContextMenu({
  menu,
  selectionCount,
  tree,
  activeWorkspaceId,
  showNonPrimaryGitHint,
  onSelectWorkspace,
  close,
}: {
  menu: TreeMenuTarget;
  selectionCount: number;
  tree: Tree;
  activeWorkspaceId?: string;
  showNonPrimaryGitHint: boolean;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  close: () => void;
}) {
  const isBatch = menu.kind === 'entry' && selectionCount > 1;
  const absolute = menu.kind === 'root' ? menu.rootPath : menu.absolute;
  const targetLabel = isBatch ? `已选 ${selectionCount} 项` : menu.kind === 'root' ? menu.label : menu.path;
  const canSetActive =
    !!onSelectWorkspace &&
    !!menu.workspaceId &&
    menu.workspaceId !== activeWorkspaceId &&
    !isBatch &&
    (menu.kind === 'root' || showNonPrimaryGitHint);
  return (
    <div
      role="menu"
      aria-label={`${targetLabel} 文件操作`}
      className="flex flex-wrap items-center gap-1.5 rounded-md border border-line bg-subtle px-2.5 py-1.5 text-xs"
    >
      <span className="font-mono text-muted">{targetLabel}</span>
      {canSetActive && menu.workspaceId && (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            void onSelectWorkspace(menu.workspaceId!);
            close();
          }}
          className={BUTTON}
        >
          设为当前工作目录
        </button>
      )}
      {!isBatch && (
        <>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              tree.startCreate('createFile', menu.workspaceId);
              close();
            }}
            className={BUTTON}
          >
            新建文件
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              tree.startCreate('createDirectory', menu.workspaceId);
              close();
            }}
            className={BUTTON}
          >
            新建文件夹
          </button>
        </>
      )}
      {menu.kind === 'entry' && (
        <>
          {!isBatch && (
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                tree.startRename();
                close();
              }}
              className={BUTTON}
            >
              重命名
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              tree.startMove();
              close();
            }}
            className={BUTTON}
          >
            移动到…
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              tree.startDelete();
              close();
            }}
            className={BUTTON}
          >
            {isBatch ? `移到废纸篓（${selectionCount}）` : '删除'}
          </button>
        </>
      )}
      {!isBatch && absolute && (
        <>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              void reveal(absolute);
              close();
            }}
            className={BUTTON}
          >
            在访达中显示
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              void navigator.clipboard.writeText(absolute);
              close();
            }}
            className={BUTTON}
          >
            复制路径
          </button>
        </>
      )}
      {showNonPrimaryGitHint && <span className="text-muted">（非当前工作目录的 Git 操作请先切换活动目录）</span>}
      <button type="button" onClick={close} className={BUTTON}>
        关闭
      </button>
    </div>
  );
}

/** 一行：支持 ⌘/⇧ 多选、同 Workspace 拖放移动，并区分嵌套仓库与已登记子工作目录徽标。 */
function TreeRow({
  row,
  state,
  tree,
  activeWorkspaceId,
  dragging,
  isDropTarget,
  onDragStartRow,
  onDragEndRow,
  onDragOverRow,
  onDragLeaveRow,
  onDropOnRow,
  onSelectWorkspace,
  onMenu,
}: {
  row: DecoratedRow;
  state: TreeState;
  tree: Tree;
  activeWorkspaceId?: string;
  dragging: boolean;
  isDropTarget: boolean;
  onDragStartRow: (row: Extract<Row, { kind: 'entry' }>) => void;
  onDragEndRow: () => void;
  onDragOverRow: (row: Extract<Row, { kind: 'entry' | 'root' }>) => void;
  onDragLeaveRow: (row: Extract<Row, { kind: 'entry' | 'root' }>) => void;
  onDropOnRow: (row: Extract<Row, { kind: 'entry' | 'root' }>) => void;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  onMenu: (row: Extract<Row, { kind: 'entry' | 'root' }>) => void;
}) {
  const title = row.kind === 'root' ? row.rootPath : row.kind === 'entry' ? row.path : row.text;
  const isActiveRoot = row.kind === 'root' && row.workspaceId === activeWorkspaceId;
  const focused = isRowFocused(state, row);
  const canDropHere = dragging && (row.kind === 'entry' || (row.kind === 'root' && row.available));
  const subWsBadge = row.kind === 'entry' && row.boundary?.kind === 'subWorkspace' ? row.boundary.badge : '';
  const shownGit = subWsBadge ? '' : row.git;
  return (
    <div
      role="treeitem"
      tabIndex={-1}
      aria-selected={row.selected}
      aria-expanded={row.expanded}
      draggable={row.kind === 'entry'}
      onDragStart={(e) => {
        if (row.kind !== 'entry') return;
        e.dataTransfer.effectAllowed = 'move';
        e.dataTransfer.setData('application/x-durio-tree', row.key);
        onDragStartRow(row);
      }}
      onDragEnd={onDragEndRow}
      onDragOver={(e) => {
        if (row.kind === 'note' || !canDropHere) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = 'move';
        onDragOverRow(row);
      }}
      onDragLeave={() => {
        if (row.kind !== 'note') onDragLeaveRow(row);
      }}
      onDrop={(e) => {
        if (row.kind === 'note' || !canDropHere) return;
        e.preventDefault();
        e.stopPropagation();
        onDropOnRow(row);
      }}
      className={`du-ft-row ${isDropTarget ? 'rounded bg-subtle ring-1 ring-durio' : ''}`}
    >
      <button
        type="button"
        style={{ paddingLeft: `${row.depth * 14 + 6}px` }}
        title={title}
        onClick={(e) => void tree.clickRow(row, { metaKey: e.metaKey, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey })}
        onContextMenu={(event) => {
          if (row.kind === 'note') return;
          if (row.kind === 'root' && !row.available) return;
          event.preventDefault();
          onMenu(row);
        }}
        className={`du-ft-row-btn ${row.kind === 'root' ? 'min-w-0 flex-1 font-semibold' : 'w-full'} ${row.selected ? 'du-ft-row-sel' : ''} ${focused ? 'ring-1 ring-line' : ''} ${TONE[row.tone]}`}
      >
        <span className="inline-block w-3.5 shrink-0 text-center text-muted">{row.mark}</span>
        {row.kind !== 'note' && (
          <Icon
            name={row.kind === 'root' || row.expanded !== undefined ? 'folder' : 'file'}
            size={13}
            className="shrink-0 text-muted"
          />
        )}
        <span className="min-w-0 truncate">{row.text}</span>
        {row.kind === 'root' && !row.available && row.unavailableLabel && (
          <span className="ml-1 shrink-0 rounded bg-subtle px-1 py-0.5 text-[10px] font-medium text-err">
            {row.unavailableLabel}
          </span>
        )}
        {subWsBadge && (
          <span className="ml-1 shrink-0 rounded border border-line bg-subtle px-1 py-0.5 font-sans text-[10px] text-body">
            {subWsBadge}
          </span>
        )}
        <span hidden={!shownGit} className="du-ft-git text-active">
          {shownGit}
        </span>
        {row.busy && (
          <span
            role="img"
            aria-label="durio 正在修改此文件"
            title="durio 正在修改此文件"
            className="shrink-0 text-durio"
          >
            ●
          </span>
        )}
      </button>
      {row.kind === 'root' &&
        (isActiveRoot ? (
          <span className="shrink-0 rounded border border-line bg-subtle px-1.5 py-0.5 font-sans text-[10px] text-body">
            当前工作目录
          </span>
        ) : (
          onSelectWorkspace && (
            <button
              type="button"
              data-tree-aux-action="true"
              onClick={() => void onSelectWorkspace(row.workspaceId)}
              className="shrink-0 rounded border border-line px-1.5 py-0.5 font-sans text-[10px] text-primary hover:bg-subtle"
            >
              设为当前工作目录
            </button>
          )
        ))}
    </div>
  );
}

/** 新建／重命名的名称输入、「移动到…」无鼠标目标目录选择框，或删除／移动前的集中确认。 */
function TreeDialogForm({ state, gitStatus, tree }: { state: TreeState; gitStatus?: GitTreeStatus; tree: Tree }) {
  const view = dialogView(state);
  if (!view) return null;
  if (state.dialog?.kind === 'move' && !state.dialog.confirmOnly) {
    return (
      <MoveTargetDialog
        key={view.title}
        state={state}
        view={view}
        gitStatus={gitStatus}
        working={state.working}
        tree={tree}
      />
    );
  }
  return <DialogBody key={view.title} view={view} working={state.working} tree={tree} />;
}

function MoveTargetDialog({
  state,
  view,
  gitStatus,
  working,
  tree,
}: {
  state: TreeState;
  view: DialogView;
  gitStatus?: GitTreeStatus;
  working: boolean;
  tree: Tree;
}) {
  const [query, setQuery] = useState(view.value);
  const candidates = moveTargetCandidates(state, query, gitStatus);
  const [activeIndex, setActiveIndex] = useState(() => defaultMoveCandidateIndex(candidates));
  const safeIndex = candidates.length > 0 ? Math.max(0, Math.min(activeIndex, candidates.length - 1)) : -1;
  const activeCandidate = safeIndex >= 0 ? candidates[safeIndex] : undefined;
  const submission = resolveMoveDialogSubmission(candidates, safeIndex, query);

  const submitCurrent = () => {
    if (submission.kind !== 'submit') return;
    void tree.submitMove(submission.targetDir, submission.targetDirObject);
  };

  return (
    <form
      role={view.role}
      aria-label={view.title}
      onSubmit={(e) => {
        e.preventDefault();
        submitCurrent();
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          tree.cancel();
          return;
        }
        if (e.key === 'ArrowDown' && candidates.length > 0) {
          e.preventDefault();
          setActiveIndex((idx) => Math.min(candidates.length - 1, Math.max(0, idx) + 1));
          return;
        }
        if (e.key === 'ArrowUp' && candidates.length > 0) {
          e.preventDefault();
          setActiveIndex((idx) => Math.max(0, idx - 1));
          return;
        }
        if (e.key === 'ArrowRight' && activeCandidate?.expandable) {
          const input = e.target instanceof HTMLInputElement ? e.target : null;
          const atEnd =
            !input || (input.selectionStart === input.value.length && input.selectionEnd === input.value.length);
          if (atEnd) {
            e.preventDefault();
            void tree.expandMoveTarget(activeCandidate.path);
          }
        }
      }}
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-sm"
    >
      <p className="break-all font-medium text-primary">{view.title}</p>
      <p className="break-all text-xs text-body empty:hidden">{view.text}</p>
      <input
        {...LITERAL}
        aria-label="目标目录路径"
        placeholder="筛选或输入相对目录路径（留空为根目录）"
        autoFocus
        value={query}
        onChange={(e) => {
          const nextQuery = e.target.value;
          setQuery(nextQuery);
          setActiveIndex(defaultMoveCandidateIndex(moveTargetCandidates(state, nextQuery, gitStatus)));
        }}
        className="rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
      />
      <div
        role="listbox"
        aria-label="目标目录列表"
        className="flex max-h-[180px] flex-col gap-0.5 overflow-auto rounded border border-line bg-base p-1 font-mono text-xs"
      >
        {candidates.length === 0 ? (
          <p className="px-2 py-1 text-muted">无匹配已加载目录，可直接按回车移动到输入路径「{query || '根目录'}」。</p>
        ) : (
          candidates.map((cand, index) => {
            const isHighlighted = index === safeIndex;
            return (
              <div
                key={cand.path || '__root__'}
                role="option"
                tabIndex={-1}
                aria-selected={isHighlighted}
                aria-disabled={!!cand.disabledReason}
                className={`flex items-center justify-between gap-2 rounded px-2 py-1 ${isHighlighted ? 'bg-subtle' : ''} ${cand.disabledReason ? 'opacity-50' : ''}`}
              >
                <button
                  type="button"
                  disabled={!!cand.disabledReason || working}
                  onMouseEnter={() => setActiveIndex(index)}
                  onClick={() => void tree.submitMove(cand.path, cand.object)}
                  className="min-w-0 flex-1 truncate text-left text-primary"
                >
                  {cand.label}
                  {cand.boundary.badge && (
                    <span className="ml-2 rounded border border-line px-1 py-0.5 font-sans text-[10px] text-body">
                      {cand.boundary.badge}
                    </span>
                  )}
                  {cand.crossesGitRepo && !cand.boundary.badge && (
                    <span className="ml-2 font-sans text-[10px] text-active">不同 Git 仓库</span>
                  )}
                  {cand.disabledReason && (
                    <span className="ml-2 font-sans text-[10px] text-muted">（{cand.disabledReason}）</span>
                  )}
                </button>
                {cand.expandable && (
                  <button
                    type="button"
                    aria-label={`展开 ${cand.label}`}
                    onClick={() => void tree.expandMoveTarget(cand.path)}
                    className={BUTTON}
                  >
                    展开子目录
                  </button>
                )}
              </div>
            );
          })
        )}
      </div>
      <div className="flex gap-2">
        <button type="submit" disabled={working || submission.kind === 'blocked'} className={BUTTON}>
          {view.confirm}
        </button>
        <button type="button" onClick={tree.cancel} className={BUTTON}>
          {view.cancel}
        </button>
      </div>
      <p className="break-all text-err empty:hidden">{view.problem}</p>
    </form>
  );
}

function DialogBody({ view, working, tree }: { view: DialogView; working: boolean; tree: Tree }) {
  const [name, setName] = useState(view.value);
  return (
    <form
      role={view.role}
      aria-label={view.title}
      onSubmit={(e) => {
        e.preventDefault();
        void tree.confirm(name);
      }}
      onKeyDown={(e) => tree.key(e.key)}
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-sm"
    >
      <p className="break-all text-primary">{view.title}</p>
      <p className="break-all text-body empty:hidden">{view.text}</p>
      <input
        {...LITERAL}
        hidden={!view.input}
        aria-label="名称"
        autoFocus
        value={name}
        onChange={(e) => setName(e.target.value)}
        className="rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
      />
      <div className="flex gap-2">
        <button type="submit" disabled={working} autoFocus={!view.input} className={BUTTON}>
          {view.confirm}
        </button>
        <button type="button" onClick={tree.cancel} className={BUTTON}>
          {view.cancel}
        </button>
      </div>
      <p className="break-all text-err empty:hidden">{view.problem}</p>
    </form>
  );
}

// —— 搜索 ——

const NO_SEARCH: ReplaceForm = {
  text: '',
  replacement: '',
  caseSensitive: false,
  wholeWord: false,
  regex: false,
  include: '',
  exclude: '',
  includeIgnored: false,
  scope: 'currentWorkspace',
};

const OPTIONS: Array<[keyof Omit<SearchForm, 'text' | 'include' | 'exclude' | 'scope'>, string]> = [
  ['caseSensitive', '区分大小写'],
  ['wholeWord', '全词匹配'],
  ['regex', '正则表达式'],
  ['includeIgnored', '包含忽略的文件'],
];

function ScopeToggle({
  scope,
  onChange,
  label,
}: {
  scope: SearchScopeKind;
  onChange: (scope: SearchScopeKind) => void;
  label: string;
}) {
  return (
    <fieldset aria-label={label} className="flex items-center gap-1 border-0 p-0 text-xs">
      <button
        type="button"
        aria-pressed={scope === 'currentWorkspace'}
        onClick={() => onChange('currentWorkspace')}
        className={`rounded-md border border-line px-2 py-0.5 ${scope === 'currentWorkspace' ? 'bg-subtle font-medium text-primary' : 'text-muted'}`}
      >
        当前工作目录
      </button>
      <button
        type="button"
        aria-pressed={scope === 'wholeProject'}
        onClick={() => onChange('wholeProject')}
        className={`rounded-md border border-line px-2 py-0.5 ${scope === 'wholeProject' ? 'bg-subtle font-medium text-primary' : 'text-muted'}`}
      >
        整个项目
      </button>
    </fieldset>
  );
}

function SearchPanel({
  state,
  replaceState,
  files,
  editor,
  visible,
  focusRequest,
}: {
  state: SearchState;
  replaceState: ReplaceState;
  files: Files;
  editor: Editor;
  visible: boolean;
  focusRequest?: { mode: 'search' | 'replace'; seq: number };
}) {
  const [form, setForm] = useState<ReplaceForm>(NO_SEARCH);
  const [replaceExpanded, setReplaceExpanded] = useState(false);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const replaceInputRef = useRef<HTMLInputElement>(null);
  const formTextRef = useRef(form.text);
  formTextRef.current = form.text;
  const handledFocusSeqRef = useRef(0);

  useEffect(() => {
    if (!focusRequest || !visible) return;
    if (handledFocusSeqRef.current === focusRequest.seq) return;
    if (focusRequest.mode === 'replace') {
      if (!replaceExpanded) {
        setReplaceExpanded(true);
        return;
      }
      const target = formTextRef.current ? replaceInputRef.current : searchInputRef.current;
      target?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
      target?.focus();
      handledFocusSeqRef.current = focusRequest.seq;
    } else {
      searchInputRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
      searchInputRef.current?.focus();
      handledFocusSeqRef.current = focusRequest.seq;
    }
  }, [focusRequest, replaceExpanded, visible]);

  const multiWorkspace = state.multiWorkspace || replaceState.multiWorkspace;
  const effectiveScope: SearchScopeKind = multiWorkspace ? (form.scope ?? 'currentWorkspace') : 'currentWorkspace';
  const activeForm: ReplaceForm = { ...form, scope: effectiveScope };
  const set = (change: Partial<ReplaceForm>) => setForm((prev) => ({ ...prev, ...change }));
  const view = searchView(state);
  const repView = replacePanelView(replaceState, activeForm);
  const busyWorking =
    replaceState.previewing || replaceState.refreshingPreview || replaceState.applying || replaceState.undoing;

  const workspaceLabels = useMemo(() => {
    const map = new Map<string, string>();
    for (const w of files.project?.workspaces ?? []) {
      const label = w.workspace.rootPath.split(/[/\\]/).filter(Boolean).pop() ?? w.workspace.rootPath;
      map.set(w.workspace.id, label);
    }
    return map;
  }, [files.project?.workspaces]);
  const formatItemPath = (workspaceId: string, path: string): string => {
    if (!multiWorkspace) return path;
    const label = workspaceLabels.get(workspaceId);
    return label ? `[${label}] ${path}` : path;
  };

  const noticeTone =
    replaceState.notice?.tone === 'err'
      ? 'text-err'
      : replaceState.notice?.tone === 'active'
        ? 'text-active'
        : 'text-ok';

  return (
    <div className="flex flex-col gap-2 text-sm">
      <form
        aria-label="全局搜索与替换"
        className="flex flex-col gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (replaceExpanded) {
            void files.control.replace.preview(activeForm);
          } else {
            void files.control.search.run(activeForm);
          }
        }}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          {multiWorkspace ? (
            <ScopeToggle scope={effectiveScope} onChange={(scope) => set({ scope })} label="搜索范围" />
          ) : (
            <span />
          )}
          <button
            type="button"
            aria-expanded={replaceExpanded}
            onClick={() => setReplaceExpanded((open) => !open)}
            className={BUTTON}
          >
            {replaceExpanded ? '收起替换' : '展开替换'}
          </button>
        </div>
        <div className="flex gap-2">
          <input
            ref={searchInputRef}
            {...LITERAL}
            aria-label="搜索内容"
            value={form.text}
            onChange={(e) => set({ text: e.target.value })}
            placeholder={effectiveScope === 'wholeProject' ? '在整个项目中搜索或替换' : '在当前工作目录中搜索或替换'}
            className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
          />
          <button
            type="submit"
            disabled={replaceExpanded ? replaceState.applying || replaceState.undoing : state.running}
            className={BUTTON}
          >
            {replaceExpanded ? (replaceState.previewing ? '预览中…' : '预览替换') : state.running ? '搜索中…' : '搜索'}
          </button>
        </div>
        {replaceExpanded && (
          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={replaceInputRef}
              {...LITERAL}
              aria-label="替换为"
              value={form.replacement}
              onChange={(e) => set({ replacement: e.target.value })}
              placeholder={form.regex ? '替换为（支持 $1、$&、$$ 正则捕获组）' : '替换为'}
              className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
            />
            <button
              type="button"
              disabled={!repView.canReplaceAll}
              onClick={() => void files.control.replace.replaceAll(activeForm)}
              className={BUTTON}
            >
              {replaceState.applying ? '替换中…' : repView.replaceAllLabel}
            </button>
          </div>
        )}
        <div className="flex flex-wrap gap-3 text-xs text-body">
          {OPTIONS.map(([key, label]) => (
            <label key={key} className="flex items-center gap-1">
              <input type="checkbox" checked={!!form[key]} onChange={(e) => set({ [key]: e.target.checked })} />
              {label}
            </label>
          ))}
        </div>
        <div className="flex gap-2">
          <GlobInput label="包含的文件" value={form.include} onChange={(include) => set({ include })} />
          <GlobInput label="排除的文件" value={form.exclude} onChange={(exclude) => set({ exclude })} />
        </div>
      </form>

      {replaceState.notice && (
        <p role={replaceState.notice.tone === 'err' ? 'alert' : 'status'} className={`break-all text-xs ${noticeTone}`}>
          {replaceState.notice.text}
        </p>
      )}

      {repView.undoTarget && (
        <section
          aria-label="撤销全局替换"
          className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-subtle px-3 py-2 text-xs"
        >
          <span className="text-primary">
            {repView.undoTarget.label}
            {repView.undoTarget.dirtyCount > 0 && (
              <span className="ml-1 text-muted">（另含 {repView.undoTarget.dirtyCount} 个未保存缓冲，按 ⌘Z 撤销）</span>
            )}
          </span>
          <button
            type="button"
            disabled={busyWorking}
            onClick={() => void files.control.replace.undo(repView.undoTarget!.operationId, 'holdAll')}
            className={BUTTON}
          >
            {replaceState.undoing ? '撤销中…' : '撤销替换'}
          </button>
        </section>
      )}

      {replaceState.pendingBusy && (
        <section
          aria-label="活跃执行占用项二次确认"
          className="flex flex-col gap-2 rounded-md border border-line bg-subtle px-3 py-2 text-xs"
        >
          <p className="font-medium text-active">
            以下文件正被活跃执行写入，已默认跳过。如确认强制替换，仅放行勾选子集并仍按原预览磁盘版本核对：
          </p>
          <ul className="flex flex-col gap-1 font-mono">
            {replaceState.pendingBusy.items.map((item) => (
              <li key={`${item.workspaceId}:${item.path}`} className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={item.selected}
                  onChange={(e) =>
                    files.control.replace.toggleBusySelection(item.workspaceId, item.path, e.target.checked)
                  }
                />
                <span className="text-primary">{formatItemPath(item.workspaceId, item.path)}</span>
                <span className="font-sans text-muted">（{item.detail}）</span>
              </li>
            ))}
          </ul>
          <div className="flex gap-2">
            <button
              type="button"
              disabled={busyWorking || !replaceState.pendingBusy.items.some((i) => i.selected)}
              onClick={() => void files.control.replace.confirmForceBusy()}
              className={BUTTON}
            >
              强制替换被跳过项（{replaceState.pendingBusy.items.filter((i) => i.selected).length} 个文件）
            </button>
            <button type="button" onClick={() => files.control.replace.dismissBusyConfirmation()} className={BUTTON}>
              取消
            </button>
          </div>
        </section>
      )}

      {replaceState.lastUndo &&
        (replaceState.lastUndo.persistenceError !== null ||
          replaceState.lastUndo.status === 'unknown' ||
          replaceState.lastUndo.conflicts.length > 0 ||
          replaceState.lastUndo.dirtyBufferReminders.length > 0 ||
          replaceState.lastUndo.refreshedConflictPaths.length > 0) && (
          <section
            aria-label="撤销替换详情"
            className="flex flex-col gap-2 rounded-md border border-line bg-subtle px-3 py-2 text-xs"
          >
            {(replaceState.lastUndo.persistenceError !== null || replaceState.lastUndo.status === 'unknown') && (
              <p className="font-medium text-err">
                持久化异常（磁盘与核心库可能不一致，已中止后续写盘）：
                {replaceState.lastUndo.persistenceError ?? '撤销状态未知'}
                {replaceState.lastUndo.restored.length > 0 && (
                  <span className="ml-1 font-mono">
                    （已写回磁盘并刷新：
                    {replaceState.lastUndo.restored
                      .map((item) => formatItemPath(item.workspaceId, item.path))
                      .join('、')}
                    ）
                  </span>
                )}
              </p>
            )}
            {replaceState.lastUndo.conflicts.length > 0 && (
              <>
                <p className="font-medium text-active">撤销冲突项（已保持原状，未覆写）：</p>
                <ul className="flex flex-col gap-1 font-mono">
                  {replaceState.lastUndo.conflicts.map((c) => (
                    <li key={`${c.workspaceId}:${c.path}`} className="text-body">
                      <span className="text-primary">{formatItemPath(c.workspaceId, c.path)}</span>：
                      <span className="font-sans">{undoConflictText(c.reason)}</span>
                    </li>
                  ))}
                </ul>
                {replaceState.lastUndo.persistenceError === null &&
                  replaceState.lastUndo.status !== 'unknown' &&
                  replaceState.lastUndo.cleanRemaining > 0 && (
                    <div>
                      <button
                        type="button"
                        disabled={busyWorking}
                        onClick={() => void files.control.replace.undo(replaceState.lastUndo!.operationId, 'cleanOnly')}
                        className={BUTTON}
                      >
                        仅恢复干净项（{replaceState.lastUndo.cleanRemaining} 个文件）
                      </button>
                    </div>
                  )}
              </>
            )}
            {replaceState.lastUndo.refreshedConflictPaths.length > 0 && (
              <p className="text-active">
                标签刷新冲突（已保留编辑器内存编辑，未覆写）：
                <span className="ml-1 font-mono text-primary">
                  {replaceState.lastUndo.refreshedConflictPaths.join('、')}
                </span>
              </p>
            )}
            {replaceState.lastUndo.dirtyBufferReminders.length > 0 && (
              <p className="text-body">
                未保存缓冲提醒：以下标签在替换时仅修改了编辑器内存、未写入磁盘检查点，请切回对应标签按 ⌘Z 单次撤销：
                <span className="ml-1 font-mono text-primary">
                  {replaceState.lastUndo.dirtyBufferReminders
                    .map((d) => `${formatItemPath(d.workspaceId, d.path)}（${d.replacedCount} 处）`)
                    .join('、')}
                </span>
              </p>
            )}
          </section>
        )}

      {replaceState.lastReport &&
        (replaceState.lastReport.skipped.length > 0 ||
          replaceState.lastReport.dirtySkipped.length > 0 ||
          replaceState.lastReport.failed.length > 0 ||
          replaceState.lastReport.refreshedConflictPaths.length > 0) && (
          <section
            aria-label="替换跳过与失败明细"
            className="flex flex-col gap-1 rounded-md border border-line bg-base px-3 py-2 text-xs"
          >
            {replaceState.lastReport.skipped.map((s) => (
              <p key={`${s.workspaceId}:${s.path}:skip`} className="text-body">
                <span className="font-mono text-primary">{formatItemPath(s.workspaceId, s.path)}</span>：已跳过（
                {skipReasonText(s.reason)}）
              </p>
            ))}
            {replaceState.lastReport.dirtySkipped.map((s) => (
              <p key={`${s.workspaceId}:${s.path}:dirty-skip`} className="text-body">
                <span className="font-mono text-primary">{formatItemPath(s.workspaceId, s.path)}</span>：{s.detail}
              </p>
            ))}
            {replaceState.lastReport.failed.map((f) => (
              <p key={`${f.workspaceId}:${f.path}:fail`} className="text-err">
                <span className="font-mono">{formatItemPath(f.workspaceId, f.path)}</span>：写入失败（{f.detail}）
              </p>
            ))}
            {replaceState.lastReport.refreshedConflictPaths.length > 0 && (
              <p className="text-active">
                标签刷新冲突（已保留内存编辑，未覆写）：
                <span className="ml-1 font-mono text-primary">
                  {replaceState.lastReport.refreshedConflictPaths.join('、')}
                </span>
              </p>
            )}
          </section>
        )}

      {replaceExpanded ? (
        <>
          <p role="alert" className="break-all text-err empty:hidden">
            {repView.problem}
          </p>
          <p role="status" className="text-active empty:hidden">
            {repView.formDivergedHint}
          </p>
          <p role="status" className="text-active empty:hidden">
            {repView.stale}
          </p>
          {repView.scopeLimited && (
            <div role="status" className="rounded-md border border-line bg-subtle px-3 py-1.5 text-xs text-active">
              {repView.scopeLimitReasons.map((line) => (
                <p key={line}>{line}</p>
              ))}
            </div>
          )}
          <ul className="flex flex-col gap-0.5 text-xs text-muted">
            {repView.summary.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <ul aria-label="替换预览结果" className="flex min-h-0 flex-1 flex-col gap-2 overflow-auto">
            {repView.groups.map((group) => (
              <ReplaceMatchList
                key={group.key}
                group={group}
                busyWorking={busyWorking}
                editor={editor}
                onReplaceFile={() => void files.control.replace.replaceFile(group.file, activeForm)}
                onReplaceMatch={(m) => void files.control.replace.replaceMatch(group.file, m, activeForm)}
              />
            ))}
          </ul>
        </>
      ) : (
        <>
          <p role="alert" className="break-all text-err empty:hidden">
            {view.problem}
          </p>
          <p role="status" className="text-active empty:hidden">
            {view.stale}
          </p>
          <ul className="flex flex-col gap-0.5 text-xs text-muted">
            {view.summary.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <ul aria-label="搜索结果" className="flex min-h-0 flex-1 flex-col gap-2 overflow-auto">
            {view.groups.map((group) => (
              <MatchList key={group.key} group={group} editor={editor} />
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

function ReplaceMatchList({
  group,
  busyWorking,
  editor,
  onReplaceFile,
  onReplaceMatch,
}: {
  group: ReplaceFileGroupView;
  busyWorking: boolean;
  editor: Editor;
  onReplaceFile: () => void;
  onReplaceMatch: (match: ReplaceFileGroupView['matches'][number]['match']) => void;
}) {
  return (
    <li className="flex flex-col gap-0.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="min-w-0 font-mono text-xs text-primary">
          {group.showWorkspace && (
            <span className="mr-1.5 rounded bg-subtle px-1 py-0.5 text-[10px] font-medium text-body">
              [{group.workspaceLabel}]
            </span>
          )}
          {group.path} <span className="text-muted">· {group.count}</span>
          {group.source === 'dirtyBuffer' && (
            <span className="ml-1.5 rounded border border-line px-1 py-0.5 font-sans text-[10px] text-active">
              未保存缓冲（单次 ⌘Z 撤销）
            </span>
          )}
          {group.busy && (
            <span className="ml-1.5 rounded border border-line px-1 py-0.5 font-sans text-[10px] text-active">
              活跃执行写入中
            </span>
          )}
          {group.readOnly && (
            <span className="ml-1.5 rounded border border-line px-1 py-0.5 font-sans text-[10px] text-muted">只读</span>
          )}
        </p>
        <button type="button" disabled={!group.canReplace || busyWorking} onClick={onReplaceFile} className={BUTTON}>
          替换此文件
        </button>
      </div>
      {group.matches.map((m) => (
        <div key={m.key} className="flex items-center gap-2 rounded px-2 hover:bg-subtle">
          <button
            type="button"
            onClick={() =>
              void editor.navigate(
                group.path,
                group.source === 'dirtyBuffer'
                  ? { line: m.line, column: m.column }
                  : { line: m.line, column: m.column, version: group.file.version },
                group.workspaceId,
              )
            }
            className="min-w-0 flex-1 truncate text-left font-mono text-xs text-body"
          >
            <span className="text-muted">{m.where}</span> {m.before}
            <del className="bg-err/15 text-err">{m.text}</del>
            <span className="mx-1 text-muted">→</span>
            <ins className="bg-ok/15 text-ok no-underline">{m.replacementPreview}</ins>
            {m.after}
          </button>
          <button
            type="button"
            disabled={!m.canReplace || busyWorking}
            onClick={() => onReplaceMatch(m.match)}
            className="shrink-0 rounded border border-line px-1.5 py-0.5 text-[11px] text-primary disabled:opacity-50"
          >
            替换
          </button>
        </div>
      ))}
    </li>
  );
}

function GlobInput({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <input
      {...LITERAL}
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={`${label}（glob，逗号分隔）`}
      className="min-w-0 flex-1 rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary"
    />
  );
}

function MatchList({ group, editor }: { group: MatchGroup; editor: Editor }) {
  return (
    <li className="flex flex-col">
      <p className="font-mono text-xs text-primary">
        {group.showWorkspace && (
          <span className="mr-1.5 rounded bg-subtle px-1 py-0.5 text-[10px] font-medium text-body">
            [{group.workspaceLabel}]
          </span>
        )}
        {group.path} <span className="text-muted">· {group.count}</span>
      </p>
      {group.matches.map((m) => (
        <button
          key={m.key}
          type="button"
          onClick={() =>
            void editor.navigate(
              group.path,
              { line: m.line, column: m.column, version: group.version },
              group.workspaceId,
            )
          }
          className="truncate rounded px-2 text-left font-mono text-xs text-body hover:bg-subtle"
        >
          <span className="text-muted">{m.where}</span> {m.before}
          <mark className="bg-durio text-on-durio">{m.text}</mark>
          {m.after}
        </button>
      ))}
    </li>
  );
}

// —— 快速打开 ——

/** 快速打开对话框（文件查找、`#` 切换项目与 `>` 工作台命令模式）；挂载在工作台顶层以避免被子视图 hidden 遮蔽。 */
export function QuickOpenDialog({
  state,
  files,
  editor,
  currentProjectId,
  commands,
  commandHandlers,
  onSwitchProject,
  onOpenFolder,
  onOpenFile,
}: {
  state: QuickOpenState;
  files: Files;
  editor: Editor;
  currentProjectId?: string;
  commands?: WorkbenchCommandItem[];
  commandHandlers?: WorkbenchCommandHandlers;
  onSwitchProject?: (projectId: string) => void;
  onOpenFolder?: () => void;
  onOpenFile?: () => void;
}) {
  const focusTracker = useMemo(() => createQuickOpenFocusTracker<HTMLElement>(), []);
  const closeReasonRef = useRef<QuickOpenCloseReason>('reset');
  const inputRef = useRef<HTMLInputElement>(null);
  const prevShownRef = useRef(false);

  useLayoutEffect(() => {
    if (state.shown && !prevShownRef.current) {
      prevShownRef.current = true;
      closeReasonRef.current = 'reset';
      focusTracker.onOpen(document.activeElement instanceof HTMLElement ? document.activeElement : null);
      const input = inputRef.current;
      if (input) {
        input.focus();
        const end = input.value.length;
        input.setSelectionRange(end, end);
      }
    } else if (!state.shown && prevShownRef.current) {
      prevShownRef.current = false;
      const reason = closeReasonRef.current;
      closeReasonRef.current = 'reset';
      focusTracker.onClose(reason);
    }
  }, [focusTracker, state.shown]);

  const cancel = useCallback(() => {
    closeReasonRef.current = 'cancel';
    files.control.quick.hide();
  }, [files.control.quick]);

  const closeForExecute = useCallback(() => {
    closeReasonRef.current = 'execute';
    files.control.quick.hide();
  }, [files.control.quick]);

  if (!state.shown) return null;
  return (
    <QuickOpenBody
      state={state}
      files={files}
      editor={editor}
      inputRef={inputRef}
      currentProjectId={currentProjectId}
      commands={commands}
      commandHandlers={commandHandlers}
      onSwitchProject={onSwitchProject}
      onOpenFolder={onOpenFolder}
      onOpenFile={onOpenFile}
      onCancel={cancel}
      onCloseForExecute={closeForExecute}
    />
  );
}

const QUICK_OPEN_DIALOG_PROPS = { [QUICK_OPEN_DIALOG_ATTR]: 'true' } as const;

function QuickOpenBody({
  state,
  files,
  editor,
  inputRef,
  currentProjectId,
  commands,
  commandHandlers,
  onSwitchProject,
  onOpenFolder,
  onOpenFile,
  onCancel,
  onCloseForExecute,
}: {
  state: QuickOpenState;
  files: Files;
  editor: Editor;
  inputRef: RefObject<HTMLInputElement | null>;
  currentProjectId?: string;
  commands?: WorkbenchCommandItem[];
  commandHandlers?: WorkbenchCommandHandlers;
  onSwitchProject?: (projectId: string) => void;
  onOpenFolder?: () => void;
  onOpenFile?: () => void;
  onCancel: () => void;
  onCloseForExecute: () => void;
}) {
  const view = quickOpenView(state, currentProjectId);
  const quick = files.control.quick;
  const matchedCommands = useMemo(
    () => (view.mode === 'command' ? matchWorkbenchCommands(commands ?? [], quickOpenCommandFilter(state.query)) : []),
    [view.mode, commands, state.query],
  );
  const scopeKey = `${view.mode}:${state.query}`;
  const [selection, setSelection] = useState<{ scopeKey: string; index: number }>({ scopeKey: '', index: 0 });
  const composingRef = useRef(false);
  const optionNodesRef = useRef(new Map<string, HTMLDivElement>());

  const navItems: ReadonlyArray<{ enabled: boolean; optionId: string }> =
    view.mode === 'command'
      ? matchedCommands.map((cmd) => ({ enabled: cmd.enabled, optionId: `qo-cmd-${cmd.id}` }))
      : view.mode === 'project'
        ? view.projects.map((project) => ({ enabled: true, optionId: `qo-proj-${project.id}` }))
        : view.items.map((item) => ({ enabled: true, optionId: `qo-file-${item.key}` }));

  const activeIndex =
    selection.scopeKey === scopeKey &&
    selection.index >= 0 &&
    selection.index < navItems.length &&
    navItems[selection.index]!.enabled
      ? selection.index
      : defaultQuickOpenIndex(navItems);
  const activeOptionId = activeIndex >= 0 ? navItems[activeIndex]?.optionId : undefined;

  const focusInputAtEnd = useCallback(() => {
    const input = inputRef.current;
    if (!input) return;
    input.focus();
    const end = input.value.length;
    input.setSelectionRange(end, end);
  }, [inputRef]);

  useEffect(() => {
    if (document.activeElement !== inputRef.current) {
      focusInputAtEnd();
    }
  }, [view.mode, files.quickShowSeq, focusInputAtEnd, inputRef]);

  useEffect(() => {
    if (!activeOptionId) return;
    optionNodesRef.current.get(activeOptionId)?.scrollIntoView({ block: 'nearest' });
  }, [activeOptionId]);

  useEffect(() => {
    const onWindowKeyDown = (e: KeyboardEvent) => {
      if (e.isComposing || composingRef.current) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        onCancel();
      }
    };
    window.addEventListener('keydown', onWindowKeyDown);
    return () => window.removeEventListener('keydown', onWindowKeyDown);
  }, [onCancel]);

  const openFile = (path: string, workspaceId?: string) => {
    onCloseForExecute();
    onOpenFile?.();
    void editor.navigate(path, undefined, workspaceId);
  };
  const selectProject = (projectId: string) => {
    onCloseForExecute();
    onSwitchProject?.(projectId);
  };
  const openFolder = () => {
    onCloseForExecute();
    onOpenFolder?.();
  };
  const runCommand = (cmd: WorkbenchCommandItem) => {
    if (!cmd.enabled || !commandHandlers) return;
    if (cmd.afterExecute === 'close') {
      onCloseForExecute();
    }
    const result = executeWorkbenchCommand(cmd, commandHandlers);
    if (result.executed && result.afterExecute === 'keepOpen') {
      requestAnimationFrame(focusInputAtEnd);
    }
  };

  const submitActive = () => {
    if (view.mode === 'command') {
      const chosen = resolveQuickOpenSubmit(matchedCommands, activeIndex);
      if (chosen) runCommand(chosen);
      return;
    }
    if (view.mode === 'project') {
      const chosen = resolveQuickOpenSubmit(
        view.projects.map((project) => ({ enabled: true, project })),
        activeIndex,
      );
      if (chosen) selectProject(chosen.project.id);
      return;
    }
    const chosen = resolveQuickOpenSubmit(
      view.items.map((item) => ({ enabled: true, item })),
      activeIndex,
    );
    if (chosen) openFile(chosen.item.path, chosen.item.workspaceId);
  };

  const setOptionNode = (id: string) => (node: HTMLDivElement | null) => {
    if (node) optionNodesRef.current.set(id, node);
    else optionNodesRef.current.delete(id);
  };

  const inputAriaLabel =
    view.mode === 'command'
      ? '按中英文关键词筛选工作台命令'
      : view.mode === 'project'
        ? '按项目名或路径切换项目'
        : '按文件名查找（键入 # 切换项目，键入 > 执行命令）';

  const statusText =
    view.mode === 'command'
      ? `${matchedCommands.length} 条匹配命令（可用 ${matchedCommands.filter((c) => c.enabled).length} 条）· ${view.status}`
      : view.status;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={view.mode === 'command' ? '工作台命令面板' : '快速打开'}
      {...QUICK_OPEN_DIALOG_PROPS}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          e.preventDefault();
          onCancel();
        }
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing || composingRef.current) return;
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          onCancel();
          return;
        }
        if (e.key === 'ArrowDown') {
          e.preventDefault();
          setSelection({ scopeKey, index: moveQuickOpenIndex(navItems, activeIndex, 1) });
          return;
        }
        if (e.key === 'ArrowUp') {
          e.preventDefault();
          setSelection({ scopeKey, index: moveQuickOpenIndex(navItems, activeIndex, -1) });
        }
      }}
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/30 pt-24"
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (composingRef.current) return;
          submitActive();
        }}
        className="flex w-[600px] max-w-[92vw] flex-col gap-2 rounded-xl border border-line bg-raised p-4 text-sm"
      >
        <input
          ref={inputRef}
          {...LITERAL}
          aria-label={inputAriaLabel}
          aria-activedescendant={activeOptionId}
          value={state.query}
          onCompositionStart={() => {
            composingRef.current = true;
          }}
          onCompositionEnd={() => {
            composingRef.current = false;
          }}
          onChange={(e) => quick.setQuery(e.target.value)}
          placeholder="按文件名查找，键入 # 切换项目，或键入 > 执行工作台命令"
          className="rounded-md border border-line bg-base px-3 py-1.5 font-mono text-sm text-primary"
        />
        {view.mode === 'file' && view.canToggleScope && (
          <ScopeToggle
            scope={view.scope}
            onChange={(nextScope) => void quick.setScope(nextScope)}
            label="快速打开范围"
          />
        )}
        <p className="text-xs text-muted">{statusText}</p>
        <p role="alert" className="text-xs text-err empty:hidden">
          {view.error}
        </p>
        {view.mode === 'command' ? (
          <div role="listbox" aria-label="工作台命令" className="flex max-h-[360px] flex-col gap-1 overflow-auto">
            {matchedCommands.length === 0 ? (
              <p className="px-2 py-2 text-xs text-muted">没有匹配的工作台命令。</p>
            ) : (
              matchedCommands.map((cmd, index) => {
                const optionId = `qo-cmd-${cmd.id}`;
                const isSelected = index === activeIndex && cmd.enabled;
                return (
                  <div
                    key={cmd.id}
                    ref={setOptionNode(optionId)}
                    id={optionId}
                    role="option"
                    tabIndex={-1}
                    aria-selected={isSelected}
                    aria-disabled={!cmd.enabled}
                    className={cmd.enabled ? '' : 'opacity-50'}
                  >
                    <button
                      type="button"
                      disabled={!cmd.enabled}
                      onMouseEnter={() => {
                        if (cmd.enabled) setSelection({ scopeKey, index });
                      }}
                      onClick={() => runCommand(cmd)}
                      className={`flex w-full flex-col gap-0.5 rounded-md px-2.5 py-1.5 text-left text-xs disabled:cursor-not-allowed ${
                        isSelected ? 'bg-subtle ring-1 ring-line' : cmd.enabled ? 'hover:bg-subtle' : ''
                      }`}
                    >
                      <span className="flex flex-wrap items-center justify-between gap-2">
                        <span className="flex flex-wrap items-center gap-1.5">
                          <span className="rounded bg-subtle px-1.5 py-0.5 text-[10px] text-muted">{cmd.category}</span>
                          <span className="font-medium text-primary">{cmd.title}</span>
                        </span>
                        {cmd.shortcut && (
                          <kbd className="rounded border border-line bg-base px-1.5 py-0.5 font-mono text-[10px] text-muted">
                            {cmd.shortcut}
                          </kbd>
                        )}
                      </span>
                      {cmd.enabled && cmd.detail && <span className="text-[11px] text-muted">{cmd.detail}</span>}
                      {!cmd.enabled && cmd.disabledReason && (
                        <span className="text-[11px] text-muted">不可用：{cmd.disabledReason}</span>
                      )}
                    </button>
                  </div>
                );
              })
            )}
          </div>
        ) : view.mode === 'project' ? (
          <div className="flex flex-col gap-2">
            <div role="listbox" aria-label="活动项目" className="flex max-h-[340px] flex-col gap-1 overflow-auto">
              {view.projects.length === 0 ? (
                <p className="px-2 py-2 text-xs text-muted">没有匹配的活动项目。</p>
              ) : (
                view.projects.map((project, index) => {
                  const optionId = `qo-proj-${project.id}`;
                  const isSelected = index === activeIndex;
                  return (
                    <div
                      key={project.id}
                      ref={setOptionNode(optionId)}
                      id={optionId}
                      role="option"
                      tabIndex={-1}
                      aria-selected={isSelected}
                    >
                      <button
                        type="button"
                        onMouseEnter={() => setSelection({ scopeKey, index })}
                        onClick={() => selectProject(project.id)}
                        className={`flex w-full flex-col gap-0.5 rounded-md px-2.5 py-1.5 text-left text-xs hover:bg-subtle ${
                          isSelected ? 'bg-subtle ring-1 ring-line' : project.current ? 'bg-subtle' : ''
                        }`}
                      >
                        <span className="flex flex-wrap items-center gap-1.5">
                          <span className="font-medium text-primary">{project.name}</span>
                          {project.pinned && (
                            <span className="rounded bg-durio px-1.5 py-0.5 text-[10px] font-medium text-on-durio">
                              置顶
                            </span>
                          )}
                          {project.current && (
                            <span className="rounded bg-raised px-1.5 py-0.5 text-[10px] text-ok">当前</span>
                          )}
                          {project.branch && (
                            <span className="rounded bg-raised px-1.5 py-0.5 font-mono text-[10px] text-body">
                              {project.branch}
                            </span>
                          )}
                          {project.badge && (
                            <span className="rounded bg-raised px-1.5 py-0.5 text-[10px] font-medium text-err">
                              {project.badge.label}
                            </span>
                          )}
                        </span>
                        <span className="break-all font-mono text-[11px] text-muted">{project.workspaceSummary}</span>
                        <span className="text-[11px] text-faint">上次打开：{project.lastOpened}</span>
                      </button>
                    </div>
                  );
                })
              )}
            </div>
            {onOpenFolder && (
              <div className="border-t border-line pt-2">
                <button type="button" onClick={openFolder} className={BUTTON}>
                  打开文件夹…
                </button>
              </div>
            )}
          </div>
        ) : (
          <div role="listbox" aria-label="匹配的文件" className="flex max-h-[360px] flex-col overflow-auto">
            {view.items.map((item, index) => {
              const optionId = `qo-file-${item.key}`;
              const isSelected = index === activeIndex;
              return (
                <div
                  key={item.key}
                  ref={setOptionNode(optionId)}
                  id={optionId}
                  role="option"
                  tabIndex={-1}
                  aria-selected={isSelected}
                >
                  <button
                    type="button"
                    onMouseEnter={() => setSelection({ scopeKey, index })}
                    onClick={() => openFile(item.path, item.workspaceId)}
                    className={`w-full rounded px-2 py-0.5 text-left font-mono text-xs hover:bg-subtle ${
                      isSelected ? 'bg-subtle ring-1 ring-line' : ''
                    }`}
                  >
                    {item.showWorkspace && (
                      <span className="mr-1.5 rounded bg-subtle px-1 py-0.5 text-[10px] font-medium text-body">
                        [{item.workspaceLabel}]
                      </span>
                    )}
                    <span className="text-primary">{item.name}</span> <span className="text-muted">{item.folder}</span>
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </form>
    </div>
  );
}
