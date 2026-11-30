// 文件面板（票 52、票 146）：单／多根文件树与用户文件操作、多根全局搜索、快速打开（⌘P）。
// 判断都在 fileTreeView.ts 与 searchView.ts（已测试的纯函数与控制器）；这里只按其结果渲染，并把打开、改名与删除的结果交给编辑器。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useRef, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_FILES_BUSY,
  EVENT_RUN_CHANGED,
  type AttachmentRequest,
  type BusyFiles,
  type FileOperation,
  type FileOperationOutcome,
  type FileWatchEvent,
  type GitBranches,
  type GitTreeStatus,
  type ListDirectory,
  type ListFiles,
  type ProjectView,
  type SearchOutcome,
  type SearchQuery,
  type SearchScope,
} from '@durio/protocol';
import { unsavedUnder, type Editor, type EditorState } from './editorView.ts';
import {
  dialogView,
  filesPanelView,
  followTree,
  gitRowsForTree,
  isMultiRootTree,
  noticeText,
  selectedTarget,
  treeRows,
  workspaceTarget,
  type DialogView,
  type Row,
  type Tree,
  type TreeState,
} from './fileTreeView.ts';
import { LITERAL } from './literalInput.ts';
import { followGitTree, gitHeader, gitHeadText, type GitTreeView } from './gitTreeView.ts';
import { GitFileMenu, useGitPanel, type GitPanelControls } from './GitPanelControls.tsx';
import { primaryWorkspace } from './projectView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import { treeAttachment } from './turnContextView.ts';
import {
  followQuickOpen,
  followSearch,
  isQuickOpenKey,
  quickOpenView,
  searchView,
  type MatchGroup,
  type QuickOpenState,
  type SearchForm,
  type SearchScopeKind,
  type SearchState,
} from './searchView.ts';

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
  const [quick, setQuick] = useState<QuickOpenState>({
    shown: false,
    loading: false,
    query: '',
    scope: 'currentWorkspace',
  });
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
  useFollowProject(control, project);
  useFileEvents(control);
  useQuickOpenKey(control.quick.show);
  const gitPanel = useGitPanel(workspaceTarget(workspace).id, control.git, editor, git.status);
  return { tree, search, quick, git, gitPanel, control, workspace, project };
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

/** ⌘P 打开快速打开（捕获阶段，编辑器获得焦点时也有效）。 */
function useQuickOpenKey(show: (initialQuery?: string) => Promise<void>) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isQuickOpenKey(e)) return;
      e.preventDefault();
      void show();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [show]);
}

export function FilesPanel({
  files,
  editor,
  onAttach,
  onSelectWorkspace,
}: {
  files: Files;
  editor: Editor;
  onAttach: (attachment: AttachmentRequest) => void;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
}) {
  const [page, setPage] = useState<'tree' | 'search'>('tree');
  const view = filesPanelView(files.tree, page);
  const activeWorkspaceId = files.project?.project.activeWorkspaceId ?? files.workspace?.workspace.id;
  return (
    <section className="flex flex-col gap-3 rounded-xl border border-line bg-raised p-5" aria-label="文件">
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="mr-2 text-[15px] font-semibold text-primary">文件</h2>
        <PageButton page="tree" current={page} onSelect={setPage} label="文件树" />
        <PageButton page="search" current={page} onSelect={setPage} label="搜索" />
        <button type="button" onClick={() => void files.control.quick.show(view.enabled ? '' : '#')} className={BUTTON}>
          快速打开（⌘P）
        </button>
      </div>
      <p hidden={view.enabled} className="text-sm text-muted">
        打开文件夹后显示其中的文件。
      </p>
      <div hidden={!view.tree}>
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
      <div hidden={!view.search}>
        <SearchPanel state={files.search} files={files} editor={editor} />
      </div>
    </section>
  );
}

function PageButton({
  page,
  current,
  onSelect,
  label,
}: {
  page: 'tree' | 'search';
  current: string;
  onSelect: (page: 'tree' | 'search') => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="tab"
      aria-selected={page === current}
      onClick={() => onSelect(page)}
      className="rounded-md px-2 py-1 text-sm text-primary aria-selected:bg-subtle"
    >
      {label}
    </button>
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
  const openMenu = (row: Extract<Row, { kind: 'entry' | 'root' }>) => {
    if (row.kind === 'root') {
      if (!row.available) return;
      tree.selectRoot(row.workspaceId);
      setMenu({ kind: 'root', workspaceId: row.workspaceId, rootPath: row.rootPath, label: row.label });
      return;
    }
    const workspaceId = row.workspaceId ?? state.workspaceId;
    tree.select(row.path, workspaceId);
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
    !!menuEntry && !!git.workspaceId && (menuEntry.workspaceId ?? state.workspaceId) === git.workspaceId;
  return (
    <div className="flex flex-col gap-2">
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
      <TreeToolbar state={state} tree={tree} onAttach={onAttach} />
      {menu && (
        <TreeContextMenu
          menu={menu}
          tree={tree}
          activeWorkspaceId={activeWorkspaceId}
          showNonPrimaryGitHint={multi && menu.kind === 'entry' && !menuMatchesPrimaryGit}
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
      <p role="status" className="text-sm break-all text-ok empty:hidden">
        {noticeText(state)}
      </p>
      <TreeDialogForm state={state} tree={tree} />
      <div role="tree" aria-label="文件树" className="flex max-h-[360px] flex-col overflow-auto font-mono text-sm">
        {gitRowsForTree(treeRows(state), state, git.status).map((row) => (
          <TreeRow
            key={row.key}
            row={row}
            tree={tree}
            activeWorkspaceId={activeWorkspaceId}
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

function TreeToolbar({ state, tree, onAttach }: { state: TreeState; tree: Tree; onAttach: Attach }) {
  const target = selectedTarget(state);
  const absolute = target.absolute;
  const canCreate = !!target.workspaceId;
  const attachment = treeAttachment(state);
  return (
    <div className="flex flex-wrap gap-2">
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
      <button type="button" disabled={!absolute} onClick={tree.startRename} className={BUTTON}>
        重命名
      </button>
      <button type="button" disabled={!absolute} onClick={tree.startDelete} className={BUTTON}>
        删除
      </button>
      <button type="button" disabled={!absolute} onClick={() => void reveal(absolute!)} className={BUTTON}>
        在访达中显示
      </button>
      <button
        type="button"
        disabled={!absolute}
        onClick={() => void navigator.clipboard.writeText(absolute!)}
        className={BUTTON}
      >
        复制路径
      </button>
      <button type="button" disabled={!attachment} onClick={() => onAttach(attachment!)} className={BUTTON}>
        加入下一 Turn
      </button>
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

/** 右键菜单：严格携带目标根节点／条目所属的 workspaceId，不跨根误触发主 Workspace 的 Git 写操作。 */
function TreeContextMenu({
  menu,
  tree,
  activeWorkspaceId,
  showNonPrimaryGitHint,
  onSelectWorkspace,
  close,
}: {
  menu: TreeMenuTarget;
  tree: Tree;
  activeWorkspaceId?: string;
  showNonPrimaryGitHint: boolean;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  close: () => void;
}) {
  const absolute = menu.kind === 'root' ? menu.rootPath : menu.absolute;
  const targetLabel = menu.kind === 'root' ? menu.label : menu.path;
  const canSetActive =
    !!onSelectWorkspace &&
    !!menu.workspaceId &&
    menu.workspaceId !== activeWorkspaceId &&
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
      {menu.kind === 'entry' && (
        <>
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
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              tree.startDelete();
              close();
            }}
            className={BUTTON}
          >
            删除
          </button>
        </>
      )}
      {absolute && (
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

/** 一行：根节点展示目录名、分支／不可用状态与当前工作目录切换入口，条目可点击（打开文件或展开目录），说明行只显示文字。 */
function TreeRow({
  row,
  tree,
  activeWorkspaceId,
  onSelectWorkspace,
  onMenu,
}: {
  row: Row & { git: string };
  tree: Tree;
  activeWorkspaceId?: string;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  onMenu: (row: Extract<Row, { kind: 'entry' | 'root' }>) => void;
}) {
  const title = row.kind === 'root' ? row.rootPath : row.kind === 'entry' ? row.path : row.text;
  const isActiveRoot = row.kind === 'root' && row.workspaceId === activeWorkspaceId;
  return (
    <div
      role="treeitem"
      tabIndex={-1}
      aria-selected={row.selected}
      aria-expanded={row.expanded}
      className={row.kind === 'root' ? 'flex items-center gap-1.5' : undefined}
    >
      <button
        type="button"
        style={{ paddingLeft: `${row.depth * 16}px` }}
        title={title}
        onClick={() => void tree.activateRow(row)}
        onContextMenu={(event) => {
          if (row.kind === 'note') return;
          if (row.kind === 'root' && !row.available) return;
          event.preventDefault();
          onMenu(row);
        }}
        className={`${row.kind === 'root' ? 'min-w-0 flex-1 font-semibold' : 'w-full'} rounded px-1 text-left aria-selected:bg-subtle ${TONE[row.tone]}`}
      >
        <span className="inline-block w-4 text-muted">{row.mark}</span>
        {row.text}
        {row.kind === 'root' && !row.available && row.unavailableLabel && (
          <span className="ml-2 rounded bg-subtle px-1.5 py-0.5 text-[10px] font-medium text-err">
            {row.unavailableLabel}
          </span>
        )}
        <span hidden={!row.git} className="ml-2 text-active">
          {row.git}
        </span>
        {row.busy && (
          <span role="img" aria-label="durio 正在修改此文件" title="durio 正在修改此文件" className="ml-1 text-durio">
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

/** 新建／重命名的名称输入，或删除前的确认；不成功时原因留在这里。 */
function TreeDialogForm({ state, tree }: { state: TreeState; tree: Tree }) {
  const view = dialogView(state);
  if (!view) return null;
  return <DialogBody key={view.title} view={view} working={state.working} tree={tree} />;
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

const NO_SEARCH: SearchForm = {
  text: '',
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

function SearchPanel({ state, files, editor }: { state: SearchState; files: Files; editor: Editor }) {
  const [form, setForm] = useState(NO_SEARCH);
  const effectiveScope: SearchScopeKind = state.multiWorkspace
    ? (form.scope ?? 'currentWorkspace')
    : 'currentWorkspace';
  const set = (change: Partial<SearchForm>) => setForm({ ...form, ...change });
  const view = searchView(state);
  return (
    <div className="flex flex-col gap-2 text-sm">
      <form
        aria-label="全局搜索"
        className="flex flex-col gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void files.control.search.run({ ...form, scope: effectiveScope });
        }}
      >
        {state.multiWorkspace && (
          <ScopeToggle scope={effectiveScope} onChange={(scope) => set({ scope })} label="搜索范围" />
        )}
        <div className="flex gap-2">
          <input
            {...LITERAL}
            aria-label="搜索内容"
            value={form.text}
            onChange={(e) => set({ text: e.target.value })}
            placeholder={
              effectiveScope === 'wholeProject' ? '在整个项目中搜索（不含替换）' : '在当前工作目录中搜索（不含替换）'
            }
            className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
          />
          <button type="submit" disabled={state.running} className={BUTTON}>
            {state.running ? '搜索中…' : '搜索'}
          </button>
        </div>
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
      <ul aria-label="搜索结果" className="flex max-h-[360px] flex-col gap-2 overflow-auto">
        {view.groups.map((group) => (
          <MatchList key={group.key} group={group} editor={editor} />
        ))}
      </ul>
    </div>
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

/** 快速打开对话框（文件查找与 # 切换项目）；挂载在工作台顶层以避免被子视图 hidden 遮蔽。 */
export function QuickOpenDialog({
  state,
  files,
  editor,
  currentProjectId,
  onSwitchProject,
  onOpenFolder,
  onOpenFile,
}: {
  state: QuickOpenState;
  files: Files;
  editor: Editor;
  currentProjectId?: string;
  onSwitchProject?: (projectId: string) => void;
  onOpenFolder?: () => void;
  onOpenFile?: () => void;
}) {
  if (!state.shown) return null;
  return (
    <QuickOpenBody
      state={state}
      files={files}
      editor={editor}
      currentProjectId={currentProjectId}
      onSwitchProject={onSwitchProject}
      onOpenFolder={onOpenFolder}
      onOpenFile={onOpenFile}
    />
  );
}

function QuickOpenBody({
  state,
  files,
  editor,
  currentProjectId,
  onSwitchProject,
  onOpenFolder,
  onOpenFile,
}: {
  state: QuickOpenState;
  files: Files;
  editor: Editor;
  currentProjectId?: string;
  onSwitchProject?: (projectId: string) => void;
  onOpenFolder?: () => void;
  onOpenFile?: () => void;
}) {
  const view = quickOpenView(state, currentProjectId);
  const quick = files.control.quick;
  const open = (path: string, workspaceId?: string) => {
    quick.hide();
    onOpenFile?.();
    void editor.navigate(path, undefined, workspaceId);
  };
  const selectProject = (projectId: string) => {
    quick.hide();
    onSwitchProject?.(projectId);
  };
  const openFolder = () => {
    quick.hide();
    onOpenFolder?.();
  };
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="快速打开"
      onKeyDown={(e) => quick.key(e.key)}
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/30 pt-24"
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (view.mode === 'project') {
            const firstProject = view.projects[0];
            if (firstProject) selectProject(firstProject.id);
            return;
          }
          const first = view.items[0];
          if (first) open(first.path, first.workspaceId);
        }}
        className="flex w-[560px] flex-col gap-2 rounded-xl border border-line bg-raised p-4 text-sm"
      >
        <input
          {...LITERAL}
          aria-label={view.mode === 'project' ? '按项目名或路径切换项目' : '按文件名查找（键入 # 切换项目）'}
          autoFocus
          value={state.query}
          onChange={(e) => quick.setQuery(e.target.value)}
          placeholder="按文件名查找，或键入 # 切换活动项目"
          className="rounded-md border border-line bg-base px-3 py-1.5 font-mono text-sm text-primary"
        />
        {view.mode === 'file' && view.canToggleScope && (
          <ScopeToggle
            scope={view.scope}
            onChange={(nextScope) => void quick.setScope(nextScope)}
            label="快速打开范围"
          />
        )}
        <p className="text-xs text-muted">{view.status}</p>
        <p role="alert" className="text-xs text-err empty:hidden">
          {view.error}
        </p>
        {view.mode === 'project' ? (
          <div className="flex flex-col gap-2">
            <div role="listbox" aria-label="活动项目" className="flex max-h-[340px] flex-col gap-1 overflow-auto">
              {view.projects.length === 0 ? (
                <p className="px-2 py-2 text-xs text-muted">没有匹配的活动项目。</p>
              ) : (
                view.projects.map((project) => (
                  <div key={project.id} role="option" tabIndex={-1} aria-selected={project.current}>
                    <button
                      type="button"
                      onClick={() => selectProject(project.id)}
                      className={`flex w-full flex-col gap-0.5 rounded-md px-2.5 py-1.5 text-left text-xs hover:bg-subtle ${
                        project.current ? 'bg-subtle' : ''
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
                ))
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
            {view.items.map((item) => (
              <div key={item.key} role="option" tabIndex={-1} aria-selected={false}>
                <button
                  type="button"
                  onClick={() => open(item.path, item.workspaceId)}
                  className="w-full rounded px-2 py-0.5 text-left font-mono text-xs hover:bg-subtle"
                >
                  {item.showWorkspace && (
                    <span className="mr-1.5 rounded bg-subtle px-1 py-0.5 text-[10px] font-medium text-body">
                      [{item.workspaceLabel}]
                    </span>
                  )}
                  <span className="text-primary">{item.name}</span> <span className="text-muted">{item.folder}</span>
                </button>
              </div>
            ))}
          </div>
        )}
      </form>
    </div>
  );
}
