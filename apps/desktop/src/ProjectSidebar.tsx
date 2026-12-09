// 侧栏「项目／会话融合树」（SessionNav 单行树）与「已归档的项目与会话」只读视图。
// 排序、路径摘要、目录徽标、项目菜单与归档确认文案全部取自 projectView.ts；会话归并取自 runs/sessionTree.ts，零 N+1 详情请求。
import './runs/runs.css';
import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type {
  ProjectActiveResource,
  ProjectView,
  RunPage,
  RunSummary,
  StopAnswer,
  TerminalAnswer,
} from '@durio/protocol';
import type { Tone } from './runView.ts';
import { describeDirectory } from './workspaceView.ts';
import {
  ARCHIVE_CONTINUES_NOTE,
  ACTIVE_RESOURCE_KIND_LABEL,
  archiveConfirmView,
  archivedResourceActions,
  archivedRunRow,
  archivedRunStopResult,
  archivedTerminalStopResult,
  buildProjectMenuItems,
  loadArchivedProjectRuns,
  nextProjectMenuState,
  projectRowTooltip,
  projectRowView,
  reconcileProjectMenuState,
  splitProjects,
  validateProjectNameInput,
  type ArchiveConfirmation,
  type ProjectMenuSource,
  type ProjectMenuState,
  type ProjectRowView,
  type ProjectsController,
  type ProjectsState,
} from './projectView.ts';
import type { ShellRoute } from './shell/index.ts';
import { ActionMenu, Button, Dialog, Icon, IconButton, StatusDot, TextField, cx } from './ui/index.ts';
import {
  DEFAULT_SIDEBAR_VERSION,
  SIDEBAR_FOOTER_ENTRIES,
  formatSessionRowMeta,
  hasSidebarPendingAttention,
  projectCollapsedIndicator,
  sessionRowDotState,
  type RunHost,
  type SessionSummary,
  type SidebarFooterRoute,
} from './runs/index.ts';

const COMPACT_ACTION_BTN = 'rounded-md border border-line px-1.5 py-0.5 text-[11px] text-primary disabled:opacity-50';
const TONE_TEXT = { ok: 'text-ok', err: 'text-err', active: 'text-active' } as const;
const PROJECT_MENU_WIDTH = 184;
const PROJECT_MENU_EST_HEIGHT = 172;

export type ProjectSidebarRunHost = Pick<
  RunHost,
  'sessionTree' | 'selectedSessionKey' | 'isNewSession' | 'selectSession' | 'startNewSession' | 'loadMoreProjectRuns'
>;

export type ProjectSidebarFooterProps = {
  route: ShellRoute;
  onOpenSettings: () => void;
  onOpenTrace: () => void;
  onOpenHistory: () => void;
  versionLabel?: string;
  hasPendingAttention?: boolean;
};

export type ProjectSidebarProps = {
  state: ProjectsState;
  controller: ProjectsController;
  onQuickSwitch: () => void;
  onCloneRepository?: () => void;
  archivedFocusSeq?: number;
  /** 票 164 共享常驻 Run 宿主：传入后在当前活动项目下展开独立滚动的会话子区。 */
  runHost?: ProjectSidebarRunHost;
  /** 快捷打开项目页（切换到对应项目并进入 project 路由）。 */
  onOpenProject?: (projectId: string) => void;
  /** 在侧栏点选会话或新建会话后的路由回调（例如从设置／追踪页切回工作台）。 */
  onSessionSelected?: () => void;
  onNewSession?: () => void;
  /** 票 164 固定 3 入口底栏（设置／追踪／历史搜索 + 版本标识，零占位）。 */
  footer?: ProjectSidebarFooterProps;
};

export function ProjectSidebar({
  state,
  controller,
  onQuickSwitch,
  onCloneRepository,
  archivedFocusSeq = 0,
  runHost,
  onOpenProject,
  onSessionSelected,
  onNewSession,
  footer,
}: ProjectSidebarProps) {
  const { active, archived } = splitProjects(state.projects);
  const currentId = state.current?.project.id;
  const [renamingId, setRenamingId] = useState<string>();
  const [collapsedProjectId, setCollapsedProjectId] = useState<string>();
  const [showArchived, setShowArchived] = useState(false);
  const archivedSectionRef = useRef<HTMLDivElement>(null);
  const handledArchivedSeqRef = useRef(0);

  useEffect(() => {
    setCollapsedProjectId(undefined);
  }, [currentId]);

  useEffect(() => {
    if (!archivedFocusSeq || handledArchivedSeqRef.current === archivedFocusSeq) return;
    handledArchivedSeqRef.current = archivedFocusSeq;
    setShowArchived(true);
    archivedSectionRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    archivedSectionRef.current?.focus();
  }, [archivedFocusSeq]);

  const hasPendingAttention = runHost ? hasSidebarPendingAttention(runHost.sessionTree.sessions) : false;

  return (
    <aside aria-label="项目列表" className="du-tree-sidebar">
      <ProjectSidebarHeader
        opening={state.opening}
        onQuickSwitch={onQuickSwitch}
        onCloneRepository={onCloneRepository}
        onOpenFolder={() => void controller.openFolder()}
      />

      <div className="du-tree-body">
        <ProjectStatusNotices error={state.error} notice={state.notice} />
        <ActiveProjectsList
          active={active}
          currentId={currentId}
          collapsedProjectId={collapsedProjectId}
          renamingId={renamingId}
          busy={state.busy}
          runHost={runHost}
          controller={controller}
          onToggleCollapsed={(id) => setCollapsedProjectId((prev) => (prev === id ? undefined : id))}
          onRenamingChange={setRenamingId}
          onOpenProject={onOpenProject}
          onSessionSelected={onSessionSelected}
          onNewSession={onNewSession}
        />

        <ArchivedSectionDisclosure
          sectionRef={archivedSectionRef}
          showArchived={showArchived}
          onToggle={() => setShowArchived((open) => !open)}
          archived={archived}
          archivedActive={state.archivedActive}
          busy={state.busy}
          controller={controller}
        />
      </div>

      {footer && (
        <ProjectSidebarFooter {...footer} hasPendingAttention={footer.hasPendingAttention ?? hasPendingAttention} />
      )}

      {state.archiveConfirm && (
        <ArchiveConfirmDialog
          confirmation={state.archiveConfirm}
          busy={state.busy}
          onConfirm={() => void controller.confirmArchive()}
          onCancel={controller.cancelArchive}
        />
      )}
    </aside>
  );
}

function ArchivedSectionDisclosure({
  sectionRef,
  showArchived,
  onToggle,
  archived,
  archivedActive,
  busy,
  controller,
}: {
  sectionRef: React.RefObject<HTMLDivElement | null>;
  showArchived: boolean;
  onToggle: () => void;
  archived: ProjectView[];
  archivedActive: Record<string, ProjectActiveResource[]>;
  busy: boolean;
  controller: ProjectsController;
}) {
  return (
    <div
      ref={sectionRef}
      tabIndex={-1}
      className="mt-2 border-t border-line pt-1 outline-none focus:ring-2 focus:ring-brand/40"
    >
      <button
        type="button"
        aria-label="已归档的项目与会话"
        aria-expanded={showArchived}
        onClick={onToggle}
        className="du-nav-row du-nav-archived-row"
      >
        <span className="du-nav-chev">
          <Icon name={showArchived ? 'chevron-down' : 'chevron-right'} size={13} />
        </span>
        <Icon name="archive" size={14} className="shrink-0" />
        <span className="du-nav-t">已归档（{archived.length}）</span>
      </button>
      {showArchived && (
        <ArchivedProjectsSection
          archived={archived}
          archivedActive={archivedActive}
          busy={busy}
          controller={controller}
        />
      )}
    </div>
  );
}

function ProjectSidebarHeader({
  opening,
  onQuickSwitch,
  onCloneRepository,
  onOpenFolder,
}: {
  opening: boolean;
  onQuickSwitch: () => void;
  onCloneRepository?: () => void;
  onOpenFolder: () => void;
}) {
  return (
    <div className="du-nav-h du-nav-h-row">
      <span>项目</span>
      <div className="flex items-center gap-0.5">
        <button
          type="button"
          onClick={onQuickSwitch}
          aria-label="快速切换项目"
          title="快速切换项目（⌘P 后键入 #）"
          className="du-nav-add font-mono text-xs"
        >
          #
        </button>
        {onCloneRepository && (
          <IconButton icon="download" size="sm" label="克隆仓库" title="克隆仓库…" onClick={onCloneRepository} />
        )}
        <IconButton
          icon="plus"
          size="sm"
          label="打开文件夹"
          title="打开文件夹…"
          disabled={opening}
          onClick={onOpenFolder}
        />
      </div>
    </div>
  );
}

function ProjectStatusNotices({ error, notice }: { error?: string; notice?: ProjectsState['notice'] }) {
  return (
    <>
      {error && (
        <p role="alert" className="break-all rounded-md bg-raised px-2.5 py-1.5 text-xs text-err">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className={`break-all rounded-md bg-raised px-2.5 py-1.5 text-xs ${TONE_TEXT[notice.tone]}`}>
          {notice.text}
        </p>
      )}
    </>
  );
}

function ActiveProjectsList({
  active,
  currentId,
  collapsedProjectId,
  renamingId,
  busy,
  runHost,
  controller,
  onToggleCollapsed,
  onRenamingChange,
  onOpenProject,
  onSessionSelected,
  onNewSession,
}: {
  active: ProjectView[];
  currentId: string | undefined;
  collapsedProjectId: string | undefined;
  renamingId: string | undefined;
  busy: boolean;
  runHost?: ProjectSidebarRunHost;
  controller: ProjectsController;
  onToggleCollapsed: (projectId: string) => void;
  onRenamingChange: (projectId: string | undefined) => void;
  onOpenProject?: (projectId: string) => void;
  onSessionSelected?: () => void;
  onNewSession?: () => void;
}) {
  if (active.length === 0) {
    return (
      <p className="rounded-md bg-subtle px-3 py-2 text-xs text-muted">
        暂无活动项目。点击「+」打开文件夹、点击「克隆…」克隆仓库，或从下方已归档视图恢复。
      </p>
    );
  }
  return (
    <ul aria-label="活动项目" className="du-nav">
      {active.map((item) => {
        const row = projectRowView(item, currentId);
        const expanded = row.current && collapsedProjectId !== row.id;
        return (
          <ActiveProjectItem
            key={row.id}
            row={row}
            expanded={expanded}
            busy={busy}
            renaming={renamingId === row.id}
            runHost={row.current ? runHost : undefined}
            onStartRename={() => onRenamingChange(row.id)}
            onCancelRename={() => onRenamingChange(undefined)}
            onRename={async (nextName) => {
              const res = await controller.renameProject(row.id, nextName);
              if (res.ok) onRenamingChange(undefined);
              return res.error;
            }}
            onSwitch={() => {
              if (row.current) onToggleCollapsed(row.id);
              else void controller.switchProject(row.id);
            }}
            onTogglePin={() => void controller.togglePin(row.id, !row.pinned)}
            onOpenProject={onOpenProject ? () => onOpenProject(row.id) : undefined}
            onArchive={() => void controller.requestArchive(row.id)}
            onSessionSelected={onSessionSelected}
            onNewSession={onNewSession}
          />
        );
      })}
    </ul>
  );
}

/** 侧栏紧凑底栏：仅暴露「设置」「追踪」「历史搜索」3 个真实入口＋等宽版本标识，待处理时在「追踪」右上角叠加空心橙环。 */
export function ProjectSidebarFooter({
  route,
  onOpenSettings,
  onOpenTrace,
  onOpenHistory,
  versionLabel = DEFAULT_SIDEBAR_VERSION,
  hasPendingAttention = false,
}: ProjectSidebarFooterProps) {
  const handlers: Record<SidebarFooterRoute, () => void> = {
    settings: onOpenSettings,
    trace: onOpenTrace,
    history: onOpenHistory,
  };
  return (
    <nav aria-label="侧栏底栏导航" className="du-side-foot du-tree-foot-sep">
      {SIDEBAR_FOOTER_ENTRIES.map((entry) => {
        const active = route === entry.route;
        const showAttention = entry.route === 'trace' && hasPendingAttention;
        const button = (
          <IconButton
            key={entry.route}
            icon={entry.icon}
            label={showAttention ? `${entry.ariaLabel}（有待处理事项）` : entry.ariaLabel}
            active={active}
            aria-current={active ? 'page' : undefined}
            onClick={handlers[entry.route]}
          />
        );
        if (showAttention) {
          return (
            <span key={entry.route} className="du-badge">
              {button}
              <span className="du-ring-dot" aria-hidden="true" />
            </span>
          );
        }
        return button;
      })}
      <span className="du-side-ver" title={`应用版本 ${versionLabel}`}>
        {versionLabel}
      </span>
    </nav>
  );
}

function isDocumentFocusLost(): boolean {
  const active = typeof document !== 'undefined' ? document.activeElement : null;
  return !active || active === document.body || active === document.documentElement;
}

function ActiveProjectItem({
  row,
  expanded,
  busy,
  renaming,
  runHost,
  onStartRename,
  onCancelRename,
  onRename,
  onSwitch,
  onTogglePin,
  onOpenProject,
  onArchive,
  onSessionSelected,
  onNewSession,
}: {
  row: ProjectRowView;
  expanded: boolean;
  busy: boolean;
  renaming: boolean;
  runHost?: ProjectSidebarRunHost;
  onStartRename: () => void;
  onCancelRename: () => void;
  onRename: (nextName: string) => Promise<string | undefined>;
  onSwitch: () => void;
  onTogglePin: () => void;
  onOpenProject?: () => void;
  onArchive: () => void;
  onSessionSelected?: () => void;
  onNewSession?: () => void;
}) {
  const rowBtnRef = useRef<HTMLButtonElement>(null);
  const menuAnchorRef = useRef<HTMLElement | null>(null);
  const wasRenamingRef = useRef(false);
  const wasBusyRef = useRef(false);
  const pendingFocusRef = useRef<HTMLElement | null>(null);
  const [menu, setMenu] = useState<ProjectMenuState | null>(null);

  const visibleMenu = reconcileProjectMenuState(menu, { busy, renaming });
  const closeMenu = useCallback(() => setMenu(null), []);

  useEffect(() => {
    setMenu((prev) => {
      const next = reconcileProjectMenuState(prev, { busy, renaming });
      if (prev !== null && next === null && busy && !pendingFocusRef.current) {
        pendingFocusRef.current = menuAnchorRef.current ?? rowBtnRef.current;
      }
      return next;
    });
  }, [busy, renaming]);

  useLayoutEffect(() => {
    if (wasRenamingRef.current && !renaming) {
      if (busy) pendingFocusRef.current = rowBtnRef.current;
      else if (isDocumentFocusLost()) rowBtnRef.current?.focus();
    }
    wasRenamingRef.current = renaming;
  }, [renaming, busy]);

  useLayoutEffect(() => {
    if (wasBusyRef.current && !busy && !renaming && pendingFocusRef.current) {
      const target = pendingFocusRef.current;
      pendingFocusRef.current = null;
      if (isDocumentFocusLost()) {
        if (target.isConnected) target.focus();
        else rowBtnRef.current?.focus();
      }
    }
    wasBusyRef.current = busy;
  }, [busy, renaming]);

  const openOrToggleMenu = (source: ProjectMenuSource, x: number, y: number, triggerEl: HTMLElement | null) => {
    const viewport = {
      width: typeof window !== 'undefined' ? window.innerWidth : 1280,
      height: typeof window !== 'undefined' ? window.innerHeight : 820,
    };
    menuAnchorRef.current = triggerEl;
    setMenu((prev) =>
      nextProjectMenuState(prev, {
        source,
        x,
        y,
        menuWidth: PROJECT_MENU_WIDTH,
        menuHeight: PROJECT_MENU_EST_HEIGHT,
        viewport,
        busy,
        renaming,
      }),
    );
  };

  const runMenuAction = (action: () => void, restoreTarget: HTMLElement | null) => {
    pendingFocusRef.current = restoreTarget;
    closeMenu();
    action();
  };

  const menuItems = buildProjectMenuItems(
    row,
    {
      onOpenProject,
      onTogglePin: () => runMenuAction(onTogglePin, menuAnchorRef.current ?? rowBtnRef.current),
      onStartRename,
      onArchive: () => runMenuAction(onArchive, rowBtnRef.current),
    },
    { disabled: busy },
  );

  const collapsedIndicator =
    row.current && !expanded && runHost ? projectCollapsedIndicator(runHost.sessionTree.sessions) : null;

  return (
    <li className="du-nav-proj-item">
      {renaming ? (
        <RenameForm initialName={row.name} busy={busy} onSubmit={onRename} onCancel={onCancelRename} />
      ) : (
        <div className={cx('du-nav-proj-wrap', visibleMenu && 'du-nav-proj-wrap-menu-open')}>
          <button
            ref={rowBtnRef}
            type="button"
            aria-current={row.current ? 'page' : undefined}
            aria-expanded={row.current && runHost ? expanded : undefined}
            title={projectRowTooltip(row)}
            onClick={() => {
              if (visibleMenu) closeMenu();
              onSwitch();
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              openOrToggleMenu('context', e.clientX, e.clientY, rowBtnRef.current);
            }}
            disabled={busy}
            className={cx('du-nav-row du-nav-proj', row.current && 'du-nav-row-on', 'disabled:opacity-60')}
          >
            <span className="du-nav-chev">
              <Icon name={row.current && expanded ? 'chevron-down' : 'chevron-right'} size={14} />
            </span>
            <Icon name={row.pinned ? 'star' : 'folder'} size={15} className="shrink-0" />
            <span className="du-nav-t">{row.name}</span>
            {row.badge && (
              <span className="du-nav-proj-warn" role="img" aria-label={row.badge.label} title={row.badge.label}>
                <Icon name="alert" size={14} />
              </span>
            )}
            {collapsedIndicator && (
              <StatusDot state={collapsedIndicator.state} label={collapsedIndicator.label} showLabel={false} />
            )}
          </button>
          <IconButton
            icon="more"
            size="sm"
            label={`项目操作：${row.name}`}
            aria-haspopup="menu"
            aria-expanded={visibleMenu !== null}
            disabled={busy}
            className="du-nav-proj-more"
            onClick={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              openOrToggleMenu('more', rect.right - PROJECT_MENU_WIDTH, rect.bottom + 4, e.currentTarget);
            }}
          />
        </div>
      )}
      {visibleMenu && (
        <div className="du-nav-menu-portal" style={{ left: visibleMenu.left, top: visibleMenu.top }}>
          <ActionMenu
            open
            onClose={closeMenu}
            label={`项目操作：${row.name}`}
            items={menuItems}
            anchorRef={menuAnchorRef}
            className="du-nav-menu"
          />
        </div>
      )}
      {row.current && expanded && runHost && (
        <ProjectSessionSubtree
          projectId={row.id}
          runHost={runHost}
          onSessionSelected={onSessionSelected}
          onNewSession={onNewSession}
        />
      )}
    </li>
  );
}

/** 当前活动项目的独立滚动会话子区（零 N+1 详情调用，按 hasMore 翻页）。 */
function ProjectSessionSubtree({
  projectId,
  runHost,
  onSessionSelected,
  onNewSession,
}: {
  projectId: string;
  runHost: ProjectSidebarRunHost;
  onSessionSelected?: () => void;
  onNewSession?: () => void;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const { sessionTree, selectedSessionKey, isNewSession } = runHost;

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = 0;
    }
  }, [projectId]);

  const handleNewSession = () => {
    runHost.startNewSession();
    onNewSession?.();
  };

  const handleSelectSession = (session: SessionSummary) => {
    runHost.selectSession(session);
    onSessionSelected?.();
  };

  return (
    <section className="du-tree-sessions" aria-label="当前项目会话子区">
      <button
        type="button"
        aria-label="新建会话"
        aria-current={isNewSession ? 'true' : undefined}
        onClick={handleNewSession}
        className={cx('du-nav-row du-nav-in', isNewSession && 'du-nav-row-on')}
      >
        <span className="du-nav-t text-muted">+ 新会话</span>
      </button>

      {sessionTree.error && (
        <p role="alert" className="break-all px-3 py-1 text-[11px] text-err">
          {sessionTree.error}
        </p>
      )}

      <div ref={scrollRef} className="du-tree-sessions-scroll">
        <ProjectSessionListBody
          loading={sessionTree.loading}
          sessions={sessionTree.sessions}
          selectedSessionKey={selectedSessionKey}
          isNewSession={isNewSession}
          onSelectSession={handleSelectSession}
        />
      </div>

      <SessionLoadMoreBar
        hasMore={sessionTree.hasMore}
        canLoadMore={sessionTree.canLoadMore}
        loadingMore={sessionTree.loadingMore}
        zeroNewSessions={sessionTree.lastPageYieldedZeroNewSessions}
        onLoadMore={() => void runHost.loadMoreProjectRuns()}
      />
    </section>
  );
}

function ProjectSessionListBody({
  loading,
  sessions,
  selectedSessionKey,
  isNewSession,
  onSelectSession,
}: {
  loading: boolean;
  sessions: SessionSummary[];
  selectedSessionKey: string | null;
  isNewSession: boolean;
  onSelectSession: (session: SessionSummary) => void;
}) {
  if (loading && sessions.length === 0) {
    return <p className="du-nav-sub">正在读取会话记录…</p>;
  }
  if (sessions.length === 0) {
    return <p className="du-nav-sub">暂无会话记录。</p>;
  }
  return (
    <ul aria-label="当前项目会话列表" className="du-nav">
      {sessions.map((session) => (
        <SessionTreeRow
          key={session.key}
          session={session}
          selected={!isNewSession && selectedSessionKey === session.key}
          onSelect={() => onSelectSession(session)}
        />
      ))}
    </ul>
  );
}

function SessionLoadMoreBar({
  hasMore,
  canLoadMore,
  loadingMore,
  zeroNewSessions,
  onLoadMore,
}: {
  hasMore: boolean;
  canLoadMore: boolean;
  loadingMore: boolean;
  zeroNewSessions: boolean;
  onLoadMore: () => void;
}) {
  if (!hasMore) return null;
  return (
    <div className="flex flex-col gap-0.5">
      {zeroNewSessions && <p className="du-nav-sub">本页记录均归属已有会话，可继续加载更早记录</p>}
      <button type="button" disabled={!canLoadMore} onClick={onLoadMore} className="du-nav-more du-nav-more-btn">
        {loadingMore ? '正在加载更早记录…' : '加载更早记录'}
      </button>
    </div>
  );
}

function SessionTreeRow({
  session,
  selected,
  onSelect,
}: {
  session: SessionSummary;
  selected: boolean;
  onSelect: () => void;
}) {
  const dotState = sessionRowDotState(session.status);
  const meta = formatSessionRowMeta(session);
  return (
    <li>
      <button
        type="button"
        data-session-key={session.key}
        aria-current={selected ? 'true' : undefined}
        aria-label={meta.ariaLabel}
        title={meta.tooltip}
        onClick={onSelect}
        className={cx('du-nav-row du-nav-in', selected && 'du-nav-row-on')}
      >
        {dotState && <StatusDot state={dotState} label={session.status.label} showLabel={false} />}
        <span className={cx('du-nav-t', session.titleCleared && 'italic text-muted')}>{session.title}</span>
      </button>
    </li>
  );
}

function RenameForm({
  initialName,
  busy,
  onSubmit,
  onCancel,
}: {
  initialName: string;
  busy: boolean;
  onSubmit: (nextName: string) => Promise<string | undefined>;
  onCancel: () => void;
}) {
  const [name, setName] = useState(initialName);
  const [problem, setProblem] = useState<string>();
  const inputRef = useRef<HTMLInputElement>(null);

  useLayoutEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);

  async function save() {
    const invalid = validateProjectNameInput(name);
    if (invalid) {
      setProblem(invalid);
      return;
    }
    setProblem(undefined);
    const error = await onSubmit(name);
    if (error) setProblem(error);
  }

  return (
    <form
      aria-label="重命名项目"
      className="du-nav-proj-rename"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && !e.nativeEvent.isComposing) {
          e.preventDefault();
          onCancel();
        }
      }}
    >
      <TextField
        inputRef={inputRef}
        aria-label="项目名称"
        value={name}
        onChange={setName}
        error={problem}
        disabled={busy}
      />
    </form>
  );
}

/** Q6 归档前活跃资源确认对话框：逐项列出活跃执行并明确说明归档不会停止执行。 */
function ArchiveConfirmDialog({
  confirmation,
  busy,
  onConfirm,
  onCancel,
}: {
  confirmation: ArchiveConfirmation;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const view = archiveConfirmView(confirmation.project, confirmation.activeResources);
  return (
    <Dialog
      open
      role="alertdialog"
      title={view.title}
      maxWidth={480}
      className="max-h-[80vh] overflow-y-auto"
      onClose={() => {
        if (!busy) onCancel();
      }}
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={onCancel}>
            {view.cancelLabel}
          </Button>
          <Button variant="primary" disabled={busy} onClick={onConfirm}>
            {busy ? '正在归档…' : view.confirmLabel}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        <p className="rounded-md bg-subtle px-3 py-2 text-xs text-active">{view.note}</p>
        <p className="text-xs text-muted">以下执行当前仍在活动（共 {view.resources.length} 项）：</p>
        <ul aria-label="活跃执行资源清单" className="flex flex-col gap-2 text-xs">
          {view.resources.map((resource) => (
            <li key={resource.key} className="rounded-md border border-line bg-base p-2">
              <p className="font-medium text-primary">
                <span className="mr-1.5 rounded bg-subtle px-1.5 py-0.5 text-[11px] text-active">
                  {resource.kindLabel}
                </span>
                {resource.label}
              </p>
              <p className="mt-0.5 break-all font-mono text-[11px] text-muted">{resource.workspaceRoot}</p>
              <p className="mt-0.5 text-[11px] text-body">{resource.detail}</p>
            </li>
          ))}
        </ul>
      </div>
    </Dialog>
  );
}

/** 「已归档的项目与会话」只读视图：可查看已归档项目历史、监督并停止仍在运行的执行、一键恢复。 */
function ArchivedProjectsSection({
  archived,
  archivedActive,
  busy,
  controller,
}: {
  archived: ProjectView[];
  archivedActive: Record<string, ProjectActiveResource[]>;
  busy: boolean;
  controller: ProjectsController;
}) {
  const [inspectingId, setInspectingId] = useState<string>();

  if (archived.length === 0) {
    return <p className="mt-2 px-2 text-xs text-muted">暂无已归档项目。</p>;
  }

  return (
    <ul aria-label="已归档的项目与会话" className="mt-1 flex flex-col gap-1">
      {archived.map((item) => {
        const row = projectRowView(item, undefined);
        const inspecting = inspectingId === row.id;
        const tooltip = [projectRowTooltip(row), row.archivedAt ? `归档于：${row.archivedAt}` : undefined]
          .filter(Boolean)
          .join(' · ');
        return (
          <li key={row.id} className="flex flex-col gap-1">
            <div className="du-nav-row du-nav-archived-row" title={tooltip}>
              <Icon name="eye-off" size={13} className="shrink-0 text-faint" />
              <span className="du-nav-t">{row.name}</span>
              {row.badge && (
                <span className="du-nav-proj-warn" role="img" aria-label={row.badge.label} title={row.badge.label}>
                  <Icon name="alert" size={14} />
                </span>
              )}
              <button
                type="button"
                disabled={busy}
                onClick={() => void controller.unarchiveProject(row.id)}
                className="shrink-0 rounded-md bg-durio px-1.5 py-0.5 text-[11px] font-medium text-on-durio disabled:opacity-50"
              >
                恢复
              </button>
              <button
                type="button"
                onClick={() => setInspectingId(inspecting ? undefined : row.id)}
                className={COMPACT_ACTION_BTN}
              >
                {inspecting ? '收起' : '历史'}
              </button>
            </div>
            {inspecting && (
              <ArchivedHistoryInspector
                project={item}
                activeResources={archivedActive[row.id] ?? []}
                controller={controller}
              />
            )}
          </li>
        );
      })}
    </ul>
  );
}

async function executeArchivedResourceStop(
  resource: ProjectActiveResource,
  stopKind: 'run' | 'terminal' | undefined,
): Promise<{ notice?: { tone: Tone; text: string }; error?: string }> {
  if (stopKind === 'run') {
    const answer = await invoke<StopAnswer>('stop_run', { runId: resource.id });
    const outcome = archivedRunStopResult(resource.label, answer);
    return { notice: { tone: outcome.tone, text: outcome.text } };
  }
  if (stopKind === 'terminal') {
    const answer = await invoke<TerminalAnswer>('stop_terminal', { instanceId: resource.id });
    const outcome = archivedTerminalStopResult(resource.label, answer);
    return outcome.ok ? { notice: { tone: outcome.tone, text: outcome.text } } : { error: outcome.text };
  }
  return {};
}

function useArchivedProjectHistory(projectId: string, controller: ProjectsController) {
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setError(undefined);
    const loadRuns = loadArchivedProjectRuns((args) => invoke<RunPage>('list_runs', args), projectId);
    void Promise.all([loadRuns, controller.refreshArchivedResources(projectId)]).then(
      ([loadedRuns]) => {
        if (!alive) return;
        setRuns(loadedRuns);
        setLoading(false);
      },
      (err: unknown) => {
        if (!alive) return;
        setError(`无法读取归档历史：${String(err)}`);
        setLoading(false);
      },
    );
    return () => {
      alive = false;
    };
  }, [projectId, controller]);

  return { runs, loading, error, setError };
}

/** 单个已归档项目的只读历史与活跃执行监督面板。 */
function ArchivedHistoryInspector({
  project,
  activeResources,
  controller,
}: {
  project: ProjectView;
  activeResources: ProjectActiveResource[];
  controller: ProjectsController;
}) {
  const projectId = project.project.id;
  const { runs, loading, error, setError } = useArchivedProjectHistory(projectId, controller);
  const [stopNotice, setStopNotice] = useState<{ tone: Tone; text: string }>();
  const [stoppingKeys, setStoppingKeys] = useState<ReadonlySet<string>>(() => new Set());
  const stoppingRef = useRef(new Set<string>());
  const aliveRef = useRef(true);

  useEffect(() => {
    aliveRef.current = true;
    return () => {
      aliveRef.current = false;
    };
  }, []);

  async function stopResource(resource: ProjectActiveResource) {
    const action = archivedResourceActions(resource);
    const resourceKey = `${resource.kind}:${resource.id}`;
    if (!action.canStop || stoppingRef.current.has(resourceKey)) return;
    stoppingRef.current.add(resourceKey);
    setStoppingKeys(new Set(stoppingRef.current));
    setError(undefined);
    setStopNotice(undefined);
    try {
      const result = await executeArchivedResourceStop(resource, action.stopKind);
      if (!aliveRef.current) return;
      if (result.error) setError(result.error);
      if (result.notice) setStopNotice(result.notice);
      await controller.refreshArchivedResources(projectId);
    } catch (err) {
      if (aliveRef.current) setError(`停止执行失败：${String(err)}`);
    } finally {
      stoppingRef.current.delete(resourceKey);
      if (aliveRef.current) setStoppingKeys(new Set(stoppingRef.current));
    }
  }

  return (
    <div className="flex flex-col gap-2 rounded-md bg-subtle p-2.5 text-[11px]">
      <p className="text-muted">只读查看历史与会话。如需继续编辑或发起新执行，请先点击「恢复」。</p>
      {error && (
        <p role="alert" className="text-err">
          {error}
        </p>
      )}
      {stopNotice && (
        <p role="status" className={TONE_TEXT[stopNotice.tone]}>
          {stopNotice.text}
        </p>
      )}
      <ArchivedWorkspacesList workspaces={project.workspaces} />
      <ArchivedActiveResourcesList
        activeResources={activeResources}
        stoppingKeys={stoppingKeys}
        onStop={(resource) => void stopResource(resource)}
      />
      <ArchivedRunsList loading={loading} runs={runs} />
    </div>
  );
}

function ArchivedWorkspacesList({ workspaces }: { workspaces: ProjectView['workspaces'] }) {
  return (
    <div>
      <p className="font-medium text-primary">已登记工作目录（{workspaces.length}）</p>
      <ul className="mt-1 flex flex-col gap-1">
        {workspaces.map((ws) => {
          const dir = describeDirectory(ws.directory);
          return (
            <li key={ws.workspace.id} className="flex flex-col rounded bg-base px-2 py-1">
              <span className="break-all font-mono text-primary">{ws.workspace.rootPath}</span>
              <span className={TONE_TEXT[dir.tone]}>{dir.label}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function ArchivedActiveResourcesList({
  activeResources,
  stoppingKeys,
  onStop,
}: {
  activeResources: ProjectActiveResource[];
  stoppingKeys: ReadonlySet<string>;
  onStop: (resource: ProjectActiveResource) => void;
}) {
  if (activeResources.length === 0) return null;
  return (
    <div>
      <p className="font-medium text-active">仍在活动的执行（{activeResources.length}）</p>
      <p className="text-muted">{ARCHIVE_CONTINUES_NOTE}</p>
      <ul className="mt-1 flex flex-col gap-1">
        {activeResources.map((resource) => {
          const action = archivedResourceActions(resource);
          const resourceKey = `${resource.kind}:${resource.id}`;
          const stopping = stoppingKeys.has(resourceKey);
          return (
            <li key={resourceKey} className="flex flex-col gap-1 rounded border border-line bg-base p-2">
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium text-primary">
                  {ACTIVE_RESOURCE_KIND_LABEL[resource.kind]} · {resource.label}
                </span>
                {action.canStop && (
                  <button
                    type="button"
                    disabled={stopping}
                    onClick={() => onStop(resource)}
                    className={COMPACT_ACTION_BTN}
                  >
                    {stopping ? '停止中…' : '停止'}
                  </button>
                )}
              </div>
              <span className="text-muted">{resource.detail}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function ArchivedRunsList({ loading, runs }: { loading: boolean; runs: RunSummary[] }) {
  return (
    <div>
      <p className="font-medium text-primary">历史会话与 Run（只读）</p>
      {loading ? (
        <p className="mt-1 text-muted">正在读取历史记录…</p>
      ) : runs.length === 0 ? (
        <p className="mt-1 text-muted">暂无历史 Run 记录。</p>
      ) : (
        <ul className="mt-1 flex max-h-[200px] flex-col gap-1 overflow-auto">
          {runs.map((run) => {
            const row = archivedRunRow(run);
            return (
              <li key={row.id} className="flex flex-col gap-0.5 rounded bg-base px-2 py-1.5">
                <span className="break-all font-medium text-primary">{row.input}</span>
                <span className="flex flex-wrap items-center gap-2 text-muted">
                  <span className={TONE_TEXT[row.tone]}>{row.statusLabel}</span>
                  <span>{row.turnLabel}</span>
                  <span className="rounded border border-line bg-subtle px-1 py-0.5 font-mono text-[10px] text-body">
                    {row.workspaceLabel}
                  </span>
                  {row.removedBadge && (
                    <span className="rounded border border-line bg-subtle px-1 py-0.5 text-[10px] font-medium text-active">
                      {row.removedBadge}
                    </span>
                  )}
                  <span>{row.acceptedAtText}</span>
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
