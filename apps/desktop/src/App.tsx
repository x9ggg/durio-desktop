import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  EVENT_STORE_CORRUPTION,
  type AddWorkspace,
  type ArchiveProjectOutcome,
  type AttachmentRequest,
  type CoreStoreCorruption,
  type GatewayStatus,
  type GatewayStatusUpdate,
  type OpenWorkspace,
  type ProjectView,
  type StartupProgress,
} from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway, type GatewayView } from './gatewayView.ts';
import { EditorGlobalGates, EditorPanel, useEditor } from './EditorPanel.tsx';
import { CloneDialog } from './CloneDialog.tsx';
import type { ClonePlacementMode } from './cloneView.ts';
import { DataManagementPanel } from './DataManagementPanel.tsx';
import { followStoreCorruption } from './dataManagementView.ts';
import { HistorySearchPanel } from './HistorySearchPanel.tsx';
import { QuitPanel } from './QuitPanel.tsx';
import { FilesPanel, QuickOpenDialog, useFiles, type FilesPanelFocusRequest } from './FilesPanel.tsx';
import { GlobalInstructionsPanel } from './GlobalInstructionsPanel.tsx';
import { ModelServicePanel } from './ModelServicePanel.tsx';
import { ProjectPage } from './ProjectPage.tsx';
import { ProjectSidebar } from './ProjectSidebar.tsx';
import { describeEraseProjectOutcome, type EraseProjectProjection } from './projectErasureView.ts';
import { watchStatusesByWorkspaceFromSync, watchStatusFromSync } from './projectIdentificationView.ts';
import {
  followProjects,
  initialProjectsState,
  primaryWorkspace,
  syncWindowTitle,
  windowTitle,
  type ProjectsController,
  type ProjectsState,
} from './projectView.ts';
import { ReviewPanel, type ReviewPanelFocusRequest } from './ReviewPanel.tsx';
import type { ReviewSession } from './gitChangesView.ts';
import { RunsPanel } from './RunsPanel.tsx';
import { StartupRecoveryPanel } from './StartupRecoveryPanel.tsx';
import { hasAnyRecoveryOption } from './startupRecoveryView.ts';
import { TerminalPanel } from './TerminalPanel.tsx';
import { ToolchainPanel } from './ToolchainPanel.tsx';
import { VerificationPanel } from './VerificationPanel.tsx';
import { addAttachment, removeAttachment, prefillDraft, type TurnDraft, type NextTurn } from './turnContextView.ts';
import {
  exportNotice,
  viewStartup,
  viewStartupProgress,
  type StartupStep,
  type StartupView,
  type StepState,
} from './startupView.ts';
import type { Tone } from './runView.ts';
import {
  buildWorkbenchCommandContext,
  evaluateWorkbenchCommands,
  type WorkbenchCommandHandlers,
} from './workbenchCommandView.ts';
import { activeWorkbench, workbenchPanel, type CurrentView } from './workspaceView.ts';
import { THEME_OPTIONS, useTheme } from './theme/index.ts';
import { Button, Icon, Mark, Notice, Segmented, StatusDot, Tag, type StatusDotState } from './ui/index.ts';
import {
  GlobalBanners,
  RIGHT_PANEL_TABS,
  SETTINGS_SECTIONS,
  ShellFrame,
  TitleBar,
  WorkbenchShellBody,
  canConsumeFocusRequest,
  resolveShellTitle,
  toCompatCommandViewMode,
  useShellState,
  type RightPanelTab,
  type SettingsSectionId,
  type ShellController,
  type ShellFocusTarget,
} from './shell/index.ts';

const STATUS_TONE_TO_DOT: Record<GatewayView['tone'], StatusDotState> = {
  ok: 'ok',
  err: 'failed',
  active: 'running',
};

const SHORTCUT_REFERENCE = [
  ['⌘P', '快速打开文件'],
  ['⌘P 后输入 #', '快速切换活动项目'],
  ['⌘⇧P', '打开工作台命令面板（>）'],
  ['⌘S', '保存当前编辑器文件'],
  ['Esc', '关闭对话框并返回原焦点'],
] as const;

export function App() {
  const [startup, setStartup] = useState<StartupView>();
  const [progress, setProgress] = useState<RunningStartup>({ state: 'running', step: 'data', migration: null });
  const [failure, setFailure] = useState<string>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    void followStartup(
      () => active,
      setProgress,
      (result) => {
        if (result.state === 'finished') setStartup(viewStartup(result.report));
        else setFailure(result.detail);
      },
    ).catch((err: unknown) => {
      if (active) setError(`无法读取启动结果：${String(err)}`);
    });
    return () => {
      active = false;
    };
  }, []);

  if (startup && !startup.blocked) {
    return <ReadyShell view={startup} />;
  }

  return <BootstrapShell startup={startup} progress={progress} failure={failure} error={error} />;
}

function BootstrapBody({
  startup,
  progress,
  failure,
  error,
}: {
  startup?: StartupView;
  progress: RunningStartup;
  failure?: string;
  error?: string;
}) {
  if (!startup && !error && !failure) {
    return (
      <section className="flex flex-col items-center gap-3 rounded-xl border border-line bg-raised p-8 text-center">
        <Mark size={36} />
        <h2 className="text-lg font-semibold text-primary">durio</h2>
        <p role="status" className="text-sm text-muted">
          {viewStartupProgress(progress)}
        </p>
      </section>
    );
  }
  return (
    <>
      {error && (
        <Panel title="启动读取失败">
          <p className="text-sm text-err">{error}</p>
        </Panel>
      )}
      {startup && (
        <>
          <StartupPanel view={startup} />
          {startup.blocked && hasAnyRecoveryOption(startup) && <StartupRecoveryPanel capabilities={startup} />}
        </>
      )}
      {failure && (
        <Panel title="启动诊断">
          <StatusLine tone="err" label="启动已阻止" detail={failure} />
          <DiagnosticsExport />
        </Panel>
      )}
    </>
  );
}

/** 工作台尚未创建时（启动中、启动阻止、三选一恢复与诊断导出）的满屏可用壳层。 */
function BootstrapShell({
  startup,
  progress,
  failure,
  error,
}: {
  startup?: StartupView;
  progress: RunningStartup;
  failure?: string;
  error?: string;
}) {
  const theme = useTheme();
  const subtitle = startup?.blocked ? '启动恢复' : failure ? '启动诊断' : '启动中';
  const showQuit = Boolean(startup?.blocked || failure);

  return (
    <ShellFrame
      titleBar={
        <TitleBar
          title="durio"
          subtitle={subtitle}
          trailingExtra={
            <Segmented
              options={THEME_OPTIONS}
              value={theme.preference}
              onChange={theme.setPreference}
              label="外观主题"
            />
          }
        />
      }
      banners={<GlobalBanners />}
      overlays={showQuit ? <QuitPanel /> : undefined}
    >
      <main className="flex min-h-0 flex-1 flex-col items-center overflow-y-auto px-6 py-8">
        <div className="my-auto flex w-full max-w-2xl flex-col gap-5">
          <BootstrapBody startup={startup} progress={progress} failure={failure} error={error} />
        </div>
      </main>
    </ShellFrame>
  );
}

/** 宿主就绪后的完整满屏五页壳层：持续监听运行时核心库损坏并向全局通知槽与设置页同步。 */
function ReadyShell({ view }: { view: StartupView }) {
  const [storeCorruption, setStoreCorruption] = useState<CoreStoreCorruption | null>(null);
  const [globalInstructionsRevision, setGlobalInstructionsRevision] = useState(0);
  const [modelSettingsRevision, setModelSettingsRevision] = useState(0);

  useEffect(
    () =>
      followStoreCorruption(
        {
          subscribe: (onEvent) =>
            listen<CoreStoreCorruption>(EVENT_STORE_CORRUPTION, (event) => onEvent(event.payload)),
          snapshot: () => invoke<CoreStoreCorruption | null>('store_corruption_status'),
        },
        setStoreCorruption,
      ),
    [],
  );

  return (
    <Workbench
      startupView={view}
      storeCorruption={storeCorruption}
      globalInstructionsRevision={globalInstructionsRevision + modelSettingsRevision}
      modelSettingsRevision={modelSettingsRevision}
      onModelSettingsChanged={() => setModelSettingsRevision((n) => n + 1)}
      onGlobalInstructionsChanged={() => setGlobalInstructionsRevision((n) => n + 1)}
    />
  );
}

type RunningStartup = Extract<StartupProgress, { state: 'running' }>;

/** 每次等到与上次看到的不同的进度；迁移的每一步都会单独送达。 */
async function followStartup(
  active: () => boolean,
  step: (progress: RunningStartup) => void,
  finished: (result: Exclude<StartupProgress, { state: 'running' }>) => void,
) {
  let after: StartupProgress | null = null;
  while (active()) {
    const progress: StartupProgress = await invoke('startup_report', { after });
    if (!active()) return;
    if (progress.state !== 'running') {
      finished(progress);
      return;
    }
    after = progress;
    step(progress);
  }
}

function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">{title}</h2>
      {children}
    </section>
  );
}

const STEP_MARK: Record<StepState, { mark: string; color: string }> = {
  done: { mark: '✓', color: 'text-ok' },
  warn: { mark: '!', color: 'text-active' },
  failed: { mark: '✕', color: 'text-err' },
  skipped: { mark: '–', color: 'text-muted' },
  notReached: { mark: '·', color: 'text-muted' },
};

function StartupPanel({ view }: { view: StartupView }) {
  return (
    <Panel title="启动诊断">
      <StatusLine
        tone={view.blocked ? 'err' : view.degraded ? 'active' : 'ok'}
        label={view.title}
        detail={view.summary}
      />
      <StartupSteps steps={view.steps} />
      <DiagnosticsExport />
    </Panel>
  );
}

export function DiagnosticsExport() {
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: Tone; detail: string }>();
  async function save() {
    setBusy(true);
    setNotice(undefined);
    try {
      setNotice(exportNotice(await invoke<string | null>('export_diagnostics')));
    } catch (error) {
      setNotice({ tone: 'err', detail: String(error) });
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="mt-3 flex flex-col gap-2 text-sm">
      <Button icon="download" className="self-start" disabled={busy} onClick={() => void save()}>
        {busy ? '正在导出诊断包…' : '导出诊断包'}
      </Button>
      {notice && <StatusLine tone={notice.tone} label="诊断包" detail={notice.detail} />}
      <p className="text-muted">系统崩溃报告位于 ~/Library/Logs/DiagnosticReports。</p>
    </div>
  );
}

function StartupSteps({ steps }: { steps: StartupStep[] }) {
  return (
    <ol className="mt-3 flex flex-col gap-1 text-sm">
      {steps.map((step) => (
        <li key={step.label}>
          <div className="grid grid-cols-[1rem_7rem_1fr] gap-2">
            <span className={STEP_MARK[step.state].color}>{STEP_MARK[step.state].mark}</span>
            <span className="text-primary">{step.label}</span>
            <span className="break-all text-muted">{step.detail}</span>
          </div>
          {step.children && (
            <div className="ml-6 mb-2">
              <StartupSteps steps={step.children} />
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}

function GatewayPanel() {
  const [status, setStatus] = useState<GatewayStatus>();
  const [error, setError] = useState<string>();

  useEffect(
    () =>
      followGatewayStatus(
        {
          subscribe: (onEvent) => listen<GatewayStatusUpdate>(EVENT_GATEWAY_STATUS, (event) => onEvent(event.payload)),
          snapshot: () => invoke<GatewayStatusUpdate>('gateway_status'),
        },
        (update) => setStatus(update.status),
        (e) => setError(`无法读取宿主状态：${String(e)}`),
      ),
    [],
  );

  return (
    <Panel title="Gateway 连接">
      {error && <p className="mb-2 text-sm text-err">{error}</p>}
      {status ? <GatewayDetail status={status} /> : <p className="text-sm text-muted">正在读取宿主状态…</p>}
    </Panel>
  );
}

function GatewayDetail({ status }: { status: GatewayStatus }) {
  const view = viewGateway(status);
  return (
    <div className="flex flex-col gap-3">
      <StatusLine tone={view.tone} label={view.label} detail={view.detail} />
      {view.facts.length > 0 && (
        <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
          {view.facts.map(([term, value]) => (
            <Fragment key={term}>
              <dt>{term}</dt>
              <dd>{value}</dd>
            </Fragment>
          ))}
        </dl>
      )}
      <p className="rounded-md bg-subtle px-3 py-2 text-sm text-body">Agent 执行 · {view.agent}</p>
    </div>
  );
}

function StatusLine({ tone, label, detail }: Pick<GatewayView, 'tone' | 'label' | 'detail'>) {
  return (
    <p className="flex items-start gap-2 text-sm">
      <StatusDot state={STATUS_TONE_TO_DOT[tone]} label={label} className="shrink-0 font-medium text-primary" />
      <span className="text-muted">{detail}</span>
    </p>
  );
}

/** 票 144 / 163 集成槽位契约：供 Wave 3（#164/#166/#167）与独立挂载保持兼容。 */
export type WorkbenchProps = {
  topBarExtra?: ReactNode;
  renderProjectPage?: (project: ProjectView) => ReactNode;
  startupView?: StartupView;
  storeCorruption?: CoreStoreCorruption | null;
  globalInstructionsRevision?: number;
  modelSettingsRevision?: number;
  onModelSettingsChanged?: () => void;
  onGlobalInstructionsChanged?: () => void;
  onOpenModelService?: () => void;
  onOpenToolchain?: () => void;
  onOpenDataManagement?: () => void;
  onOpenGlobalInstructions?: () => void;
};

/** 满屏桌面工作台：五页壳层路由、响应式互斥布局、单次聚焦命令管线与常驻全局门禁。 */
export function Workbench({
  topBarExtra,
  renderProjectPage,
  startupView,
  storeCorruption = null,
  globalInstructionsRevision = 0,
  modelSettingsRevision = 0,
  onModelSettingsChanged,
  onGlobalInstructionsChanged,
  onOpenModelService,
  onOpenToolchain,
  onOpenDataManagement,
  onOpenGlobalInstructions,
}: WorkbenchProps = {}) {
  const shell = useShellState();
  const [projectsState, setProjectsState] = useState<ProjectsState>(initialProjectsState);
  const [erasureBanner, setErasureBanner] = useState<EraseProjectProjection>();
  const [filesFocusRequest, setFilesFocusRequest] = useState<FilesPanelFocusRequest>();
  const [reviewFocusRequest, setReviewFocusRequest] = useState<ReviewPanelFocusRequest>();
  const [archivedFocusSeq, setArchivedFocusSeq] = useState(0);
  const [historyFocusSeq, setHistoryFocusSeq] = useState(0);
  const [addWorkspaceRequest, setAddWorkspaceRequest] = useState<{ projectId: string; seq: number }>();
  const [cloneDialog, setCloneDialog] = useState<{ open: boolean; defaultPlacement: ClonePlacementMode }>({
    open: false,
    defaultPlacement: 'newProject',
  });

  const modelServiceRef = useRef<HTMLElement | null>(null);
  const globalInstructionsRef = useRef<HTMLElement | null>(null);
  const toolchainRef = useRef<HTMLElement | null>(null);
  const dataManagementRef = useRef<HTMLElement | null>(null);

  const openCloneDialog = useCallback((defaultPlacement: ClonePlacementMode = 'newProject') => {
    setCloneDialog({ open: true, defaultPlacement });
  }, []);
  const handleAddWorkspaceRequestHandled = useCallback((seq: number) => {
    setAddWorkspaceRequest((prev) => (prev?.seq === seq ? undefined : prev));
  }, []);
  const handleHistoryFocusHandled = useCallback(
    (seq: number) => {
      setHistoryFocusSeq((prev) => (prev === seq ? 0 : prev));
      shell.consumeFocus(seq);
    },
    [shell],
  );

  const projects = useMemo(
    () =>
      followProjects(
        {
          list: (includeArchived) => invoke<ProjectView[]>('list_projects', { includeArchived }),
          current: () => invoke<ProjectView | null>('current_project'),
          openFolder: () => invoke<OpenWorkspace>('open_workspace'),
          takeRequested: () => invoke<OpenWorkspace | null>('open_requested_workspace'),
          switchProject: (projectId) => invoke<ProjectView>('switch_project', { projectId }),
          selectWorkspace: (workspaceId) => invoke<ProjectView>('select_workspace', { workspaceId }),
          renameProject: (projectId, name) => invoke<ProjectView>('rename_project', { projectId, name }),
          pinProject: (projectId, pinned) => invoke<ProjectView>('pin_project', { projectId, pinned }),
          archiveProject: (projectId, confirmed) =>
            invoke<ArchiveProjectOutcome>('archive_project', { projectId, confirmed }),
          unarchiveProject: (projectId) => invoke<ProjectView>('unarchive_project', { projectId }),
        },
        setProjectsState,
      ),
    [],
  );

  useWorkspaceEvents(projects);

  const currentProject = projectsState.current;
  useEffect(() => {
    void syncWindowTitle(windowTitle(currentProject));
  }, [currentProject]);

  useEffect(() => {
    shell.reconcileProject(Boolean(currentProject));
  }, [currentProject, shell]);

  const currentWorkspace =
    currentProject === undefined
      ? undefined
      : currentProject === null
        ? null
        : (primaryWorkspace(currentProject) ?? null);

  const editor = useEditor(currentProject);
  const files = useFiles(currentProject, editor.state, editor.editor, editor.binding);
  const next = useNextTurn(currentProject?.project.id);
  const [reviewSession, setReviewSession] = useState<ReviewSession>({ state: 'none' });
  const currentProjectId = currentProject?.project.id;
  const [selectedTask, setSelectedTask] = useState<{ projectId?: string; taskId: string | null }>({ taskId: null });
  const selectedTaskId = selectedTask.projectId === currentProjectId ? selectedTask.taskId : null;
  const handleSelectedTask = useCallback(
    (taskId: string | null) => setSelectedTask({ projectId: currentProjectId, taskId }),
    [currentProjectId],
  );

  const panel = workbenchPanel(
    {
      current: currentWorkspace,
      notice: projectsState.notice,
      opening: projectsState.opening,
    },
    projectsState.error,
    currentProject?.project,
  );
  const projectWatchStatus = useMemo(() => watchStatusFromSync(editor.state.sync), [editor.state.sync]);
  const watchStatusesByWorkspace = useMemo(
    () => watchStatusesByWorkspaceFromSync(editor.state.syncByWorkspace),
    [editor.state.syncByWorkspace],
  );

  useShellFocusDispatch(shell, {
    setFilesFocusRequest,
    setReviewFocusRequest,
    setArchivedFocusSeq,
    setHistoryFocusSeq,
    settingsRefs: {
      'settings.model': modelServiceRef,
      'settings.instructions': globalInstructionsRef,
      'settings.toolchain': toolchainRef,
      'settings.data': dataManagementRef,
    },
  });

  const openModelSettings = useCallback(() => {
    if (onOpenModelService) {
      onOpenModelService();
      return;
    }
    shell.requestFocus('settings.model');
  }, [onOpenModelService, shell]);

  const openToolchainSettings = useCallback(() => {
    if (onOpenToolchain) {
      onOpenToolchain();
      return;
    }
    shell.requestFocus('settings.toolchain');
  }, [onOpenToolchain, shell]);

  const openDataSettings = useCallback(() => {
    if (onOpenDataManagement) {
      onOpenDataManagement();
      return;
    }
    shell.requestFocus('settings.data');
  }, [onOpenDataManagement, shell]);

  const openInstructionsSettings = useCallback(() => {
    if (onOpenGlobalInstructions) {
      onOpenGlobalInstructions();
      return;
    }
    shell.requestFocus('settings.instructions');
  }, [onOpenGlobalInstructions, shell]);

  const projectPageRenderer =
    renderProjectPage ??
    ((project: ProjectView) => (
      <ProjectPage
        project={project}
        watchStatus={projectWatchStatus}
        watchStatusesByWorkspace={watchStatusesByWorkspace}
        editor={editor.editor}
        onProjectRenamed={() => void projects.refresh()}
        onProjectChanged={() => void projects.refresh()}
        onSelectWorkspace={(workspaceId) => projects.selectWorkspace(workspaceId)}
        onSwitchProject={async (projectId) => {
          await projects.switchProject(projectId);
        }}
        onUnarchiveProject={async (projectId) => {
          if (await projects.unarchiveProject(projectId)) {
            await projects.switchProject(projectId);
          }
        }}
        onProjectErased={async (outcome) => {
          setErasureBanner(describeEraseProjectOutcome(outcome));
          shell.setRoute('workbench');
          await projects.refresh();
        }}
        onOpenVerification={() => shell.openRightPanel('verification')}
        globalInstructionsRevision={globalInstructionsRevision}
        onOpenGlobalInstructions={openInstructionsSettings}
        onCloneRepository={() => openCloneDialog(project.project.archivedAt === null ? 'addToProject' : 'newProject')}
        addWorkspaceRequest={addWorkspaceRequest}
        onAddWorkspaceRequestHandled={handleAddWorkspaceRequestHandled}
      />
    ));

  const workbenchCommands = useMemo(
    () =>
      evaluateWorkbenchCommands(
        buildWorkbenchCommandContext({
          viewMode: toCompatCommandViewMode(shell.state.route),
          currentProject,
          allProjects: projectsState.projects,
          openingFolder: projectsState.opening,
          treeState: files.tree,
          editorState: editor.state,
          git: files.git,
          gitWorking: files.gitPanel.state.working,
          topPanels: {
            modelService: true,
            toolchain: true,
            dataManagement: true,
            globalInstructions: true,
          },
        }),
      ),
    [
      shell.state.route,
      currentProject,
      projectsState.projects,
      projectsState.opening,
      files.tree,
      editor.state,
      files.git,
      files.gitPanel.state.working,
    ],
  );

  const workbenchCommandHandlers: WorkbenchCommandHandlers = useMemo(
    () => ({
      'view.workbench': () => shell.setRoute('workbench'),
      'view.project': () => {
        if (currentProject) shell.setRoute('project', true);
      },
      'view.history': () => shell.requestFocus('history.search'),
      'panel.focusFileTree': () => shell.requestFocus('files.tree'),
      'panel.focusSearch': () => shell.requestFocus('files.search'),
      'panel.focusReplace': () => shell.requestFocus('files.replace'),
      'panel.modelService': openModelSettings,
      'panel.toolchain': openToolchainSettings,
      'panel.dataManagement': openDataSettings,
      'panel.globalInstructions': openInstructionsSettings,
      'quickOpen.files': () => files.control.quick.setQuery(''),
      'quickOpen.projects': () => files.control.quick.setQuery('#'),
      'project.openFolder': () => void projects.openFolder(),
      'project.cloneRepository': () => openCloneDialog('newProject'),
      'project.addWorkspace': () => {
        if (!currentProject || currentProject.project.archivedAt !== null) return;
        shell.setRoute('project', true);
        setAddWorkspaceRequest((prev) => ({
          projectId: currentProject.project.id,
          seq: (prev?.seq ?? 0) + 1,
        }));
      },
      'project.viewArchived': () => shell.requestFocus('sidebar.archived'),
      'editor.save': () => {
        const activeTab = editor.state.tabs.find((tab) => tab.key === editor.state.active);
        if (activeTab?.file.content.kind !== 'text' || activeTab.file.content.readOnly !== null || activeTab.saving) {
          return;
        }
        shell.setEditor(true);
        editor.binding.save(activeTab.key);
      },
      'editor.closeTab': () => {
        const activeTab = editor.state.tabs.find((tab) => tab.key === editor.state.active);
        if (!activeTab) return;
        editor.editor.close(activeTab.key);
      },
      'editor.toggleEol': () => {
        const activeTab = editor.state.tabs.find((tab) => tab.key === editor.state.active);
        if (activeTab?.file.content.kind !== 'text' || activeTab.file.content.readOnly !== null) return;
        const currentEol = activeTab.current?.eol ?? activeTab.file.content.eol;
        shell.setEditor(true);
        editor.binding.switchEol(activeTab.key, currentEol === 'crlf' ? 'lf' : 'crlf');
      },
      'git.refresh': () => {
        void files.control.tree.refreshGit();
        void files.control.git.refresh();
      },
      'git.init': () => {
        shell.requestFocus('review.gitPanel');
        void files.gitPanel.control.request({ kind: 'init' });
      },
      'git.focusCommitBox': () => shell.requestFocus('review.commitBox'),
      'git.openBranchPicker': () => shell.requestFocus('review.branchPicker'),
    }),
    [
      currentProject,
      editor.binding,
      editor.editor,
      editor.state.active,
      editor.state.tabs,
      files.control.git,
      files.control.quick,
      files.control.tree,
      files.gitPanel.control,
      openCloneDialog,
      openDataSettings,
      openInstructionsSettings,
      openModelSettings,
      openToolchainSettings,
      projects,
      shell,
    ],
  );

  const shellTitle = resolveShellTitle(shell.state, currentProject?.project.name);

  return (
    <ShellFrame
      titleBar={
        <TitleBar
          title={shellTitle}
          trailingExtra={topBarExtra}
          controls={{
            route: shell.state.route,
            sidebarVisible: shell.visibility.sidebarVisible,
            editorVisible: shell.visibility.editorVisible,
            rightPanelVisible: shell.visibility.rightPanelVisible,
            terminalVisible: shell.visibility.terminalVisible,
            hasCurrentProject: Boolean(currentProject),
            onToggleSidebar: shell.toggleSidebar,
            onBackToWorkbench: () => shell.setRoute('workbench'),
            onNewSession: () => {
              handleSelectedTask(null);
              shell.setRoute('workbench');
            },
            onOpenHistory: () => shell.requestFocus('history.search'),
            onOpenProject: () => {
              if (currentProject) shell.setRoute('project', true);
            },
            onOpenTrace: () => shell.setRoute('trace'),
            onToggleTerminal: shell.toggleTerminal,
            onToggleEditor: shell.toggleEditor,
            onToggleRightPanel: () => shell.toggleRightPanel(),
            onOpenSettings: () =>
              shell.state.route === 'settings' ? shell.setRoute('workbench') : shell.openSettings(),
          }}
        />
      }
      banners={<GlobalBanners storeCorruption={storeCorruption} />}
      overlays={
        <>
          <EditorGlobalGates {...editor} />
          <QuickOpenDialog
            state={files.quick}
            files={files}
            editor={editor.editor}
            currentProjectId={currentProject?.project.id}
            commands={workbenchCommands}
            commandHandlers={workbenchCommandHandlers}
            onSwitchProject={(projectId) => void projects.switchProject(projectId)}
            onOpenFolder={() => void projects.openFolder()}
            onOpenFile={() => shell.setEditor(true)}
          />
          <CloneDialog
            open={cloneDialog.open}
            defaultPlacement={cloneDialog.defaultPlacement}
            currentProject={currentProject}
            projects={projectsState.projects}
            onClose={() => setCloneDialog((prev) => ({ ...prev, open: false }))}
            onDoneClose={() => {
              setCloneDialog((prev) => ({ ...prev, open: false }));
              shell.setRoute('workbench');
            }}
            onRegistered={() => projects.refresh()}
          />
          <QuitPanel {...editor} />
        </>
      }
    >
      <WorkbenchShellBody
        visibility={shell.visibility}
        rightPanelWide={shell.state.rightPanelWide}
        sidebar={
          <ShellSidebarSlot
            projectsState={projectsState}
            projects={projects}
            archivedFocusSeq={archivedFocusSeq}
            route={shell.state.route}
            onQuickSwitch={() => void files.showQuick('#')}
            onCloneRepository={() => openCloneDialog('newProject')}
            onOpenSettings={() => shell.openSettings()}
            onOpenTrace={() => shell.setRoute('trace')}
            onOpenHistory={() => shell.requestFocus('history.search')}
          />
        }
        traceHeader={
          <div className="flex shrink-0 items-center justify-between gap-3 border-b border-line bg-sidebar px-5 py-3">
            <div className="flex min-w-0 items-center gap-2">
              <Icon name="activity" size={16} />
              <h2 className="truncate text-sm font-semibold text-primary">调用追踪与用量</h2>
              <span className="text-xs text-muted">查看 Run、模型请求、用量、内容清理与导出</span>
            </div>
            <Button size="sm" variant="ghost" icon="arrow-left" onClick={() => shell.setRoute('workbench')}>
              返回工作台
            </Button>
          </div>
        }
        workbenchCenter={
          <div className="flex flex-col gap-4 p-5">
            {shell.visibility.workbenchVisible && (
              <section className="rounded-xl border border-line bg-raised p-4" aria-label="工作台摘要与快捷入口">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <Button
                      size="sm"
                      variant="primary"
                      icon="folder"
                      onClick={() => void projects.openFolder()}
                      disabled={panel.button.disabled}
                    >
                      {panel.button.label}
                    </Button>
                    <Button size="sm" icon="branch" onClick={() => openCloneDialog('newProject')}>
                      克隆仓库…
                    </Button>
                    <Button size="sm" icon="search" onClick={() => void files.showQuick('#')}>
                      切换项目（⌘P #）
                    </Button>
                    <Button size="sm" icon="keyboard" onClick={() => void files.showQuick('>')}>
                      命令（⌘⇧P）
                    </Button>
                  </div>
                  <p className={`text-xs break-all empty:hidden ${panel.notice.className}`}>{panel.notice.text}</p>
                </div>
                <p className="mt-2 text-xs text-err empty:hidden">{panel.error}</p>
                {erasureBanner && (
                  <Notice
                    tone="info"
                    aria-label="项目清除结果"
                    title={erasureBanner.text}
                    onClose={() => setErasureBanner(undefined)}
                    className="mt-3"
                  >
                    {erasureBanner.details.length > 0 && (
                      <ul className="mt-1.5 list-disc space-y-0.5 pl-4 text-muted">
                        {erasureBanner.details.map((line) => (
                          <li key={line} className="break-all">
                            {line}
                          </li>
                        ))}
                      </ul>
                    )}
                  </Notice>
                )}
                <CurrentWorkspace view={panel.current} onCloneRepository={() => openCloneDialog('newProject')} />
              </section>
            )}
            <RunsPanel
              workspace={currentWorkspace}
              project={currentProject}
              buffers={editor}
              next={next}
              onRefused={() => void projects.refresh()}
              onReviewSession={setReviewSession}
              onSelectedTask={handleSelectedTask}
            />
          </div>
        }
        editorFileTree={
          <div className="p-3">
            <FilesPanel
              files={files}
              editor={editor.editor}
              onAttach={next.attach}
              onSelectWorkspace={(workspaceId) => projects.selectWorkspace(workspaceId)}
              focusRequest={filesFocusRequest}
              workbenchVisible={shell.visibility.fileTreeVisible}
            />
          </div>
        }
        editorPane={
          <div className="flex min-h-0 flex-1 flex-col gap-3 p-3">
            <div className="flex shrink-0 items-center justify-between gap-2 border-b border-line pb-2">
              <div className="flex items-center gap-2">
                <Button
                  size="sm"
                  variant="ghost"
                  icon="sidebar"
                  aria-expanded={shell.visibility.fileTreeVisible}
                  onClick={shell.toggleFileTree}
                >
                  {shell.visibility.fileTreeVisible ? '收起文件树' : '展开文件树'}
                </Button>
                {shell.visibility.isCompactFileTree && (
                  <span className="text-xs text-muted">窄口模式：文件树可独立展开</span>
                )}
              </div>
              <Button size="sm" variant="ghost" icon="x" onClick={() => shell.setEditor(false)}>
                收起编辑器
              </Button>
            </div>
            <EditorPanel
              workspace={currentWorkspace}
              project={currentProject}
              onAddWorkspace={
                currentProject
                  ? async () => {
                      const outcome = await invoke<AddWorkspace>('add_workspace', {
                        projectId: currentProject.project.id,
                      });
                      if (outcome.outcome === 'added' || outcome.outcome === 'alreadyInProject') {
                        await projects.refresh();
                      }
                      return outcome;
                    }
                  : undefined
              }
              onSwitchProject={async (projectId) => {
                await projects.switchProject(projectId);
              }}
              onUnarchiveProject={async (projectId) => {
                if (await projects.unarchiveProject(projectId)) {
                  await projects.switchProject(projectId);
                }
              }}
              {...editor}
            />
          </div>
        }
        rightPanel={
          <ShellRightPanelSlot
            activeTab={shell.state.rightPanelTab}
            onSelectTab={shell.setRightPanelTab}
            onClose={shell.closeRightPanel}
            onOpenTrace={() => shell.setRoute('trace')}
            reviewSlot={
              <ReviewPanel
                workspace={currentWorkspace}
                projectId={currentProject?.project.id}
                workspaces={currentProject?.workspaces}
                git={files.git}
                gitPanel={files.gitPanel}
                refreshGit={files.control.git.refresh}
                rereadGit={files.control.git.reread}
                session={reviewSession}
                buffers={editor}
                draft={next}
                resolve={next.prefill}
                focusRequest={reviewFocusRequest}
                workbenchVisible={shell.visibility.rightPanelVisible && shell.state.rightPanelTab === 'changes'}
              />
            }
            verificationSlot={
              <VerificationPanel
                workspace={currentWorkspace}
                project={currentProject}
                taskId={selectedTaskId}
                editor={editor.editor}
              />
            }
          />
        }
        terminalDrawer={
          shell.state.terminalEverOpened ? (
            <div className="min-h-0 flex-1 overflow-y-auto p-3">
              <TerminalPanel
                workspace={currentWorkspace}
                projectId={currentProject?.project.id}
                workspaces={currentProject?.workspaces}
              />
            </div>
          ) : undefined
        }
        settingsView={
          <ShellSettingsSlot
            activeSection={shell.state.settingsSection}
            onSelectSection={(section) => shell.openSettings(section)}
            startupView={startupView}
            storeCorruption={storeCorruption}
            modelSettingsRevision={modelSettingsRevision}
            onModelSettingsChanged={onModelSettingsChanged}
            onGlobalInstructionsChanged={onGlobalInstructionsChanged}
            modelServiceRef={modelServiceRef}
            globalInstructionsRef={globalInstructionsRef}
            toolchainRef={toolchainRef}
            dataManagementRef={dataManagementRef}
          />
        }
        projectView={currentProject ? projectPageRenderer(currentProject) : undefined}
        historyView={
          <HistorySearchPanel
            currentProject={currentProject}
            focusSeq={historyFocusSeq}
            onFocusHandled={handleHistoryFocusHandled}
            onOpenHit={async (hit) => {
              if (hit.projectArchived) {
                if (!(await projects.unarchiveProject(hit.projectId))) return;
                if (!(await projects.switchProject(hit.projectId))) return;
              } else if (hit.projectId !== currentProject?.project.id) {
                if (!(await projects.switchProject(hit.projectId))) return;
              }
              if (hit.workspaceId && !hit.workspaceRemoved) {
                await projects.selectWorkspace(hit.workspaceId);
              }
              if (hit.taskId) {
                setSelectedTask({ projectId: hit.projectId, taskId: hit.taskId });
              }
              shell.setRoute('workbench');
            }}
          />
        }
      />
    </ShellFrame>
  );
}

const FILES_FOCUS_SUBTARGET: Partial<Record<ShellFocusTarget, FilesPanelFocusRequest['target']>> = {
  'files.tree': 'tree',
  'files.search': 'search',
  'files.replace': 'replace',
};

const REVIEW_FOCUS_SUBTARGET: Partial<Record<ShellFocusTarget, ReviewPanelFocusRequest['target']>> = {
  'review.gitPanel': 'gitPanel',
  'review.commitBox': 'commitBox',
  'review.branchPicker': 'branchPicker',
};

type FocusDispatchTargets = {
  setFilesFocusRequest: (req: FilesPanelFocusRequest) => void;
  setReviewFocusRequest: (req: ReviewPanelFocusRequest) => void;
  setArchivedFocusSeq: (seq: number) => void;
  setHistoryFocusSeq: (seq: number) => void;
  settingsRefs: Partial<Record<ShellFocusTarget, React.RefObject<HTMLElement | null>>>;
};

function dispatchReadyFocus(
  ready: { target: ShellFocusTarget; seq: number },
  shell: ShellController,
  targets: FocusDispatchTargets,
): boolean {
  const fileTarget = FILES_FOCUS_SUBTARGET[ready.target];
  if (fileTarget) {
    targets.setFilesFocusRequest({ target: fileTarget, seq: ready.seq });
    shell.consumeFocus(ready.seq);
    return true;
  }
  const reviewTarget = REVIEW_FOCUS_SUBTARGET[ready.target];
  if (reviewTarget) {
    targets.setReviewFocusRequest({ target: reviewTarget, seq: ready.seq });
    shell.consumeFocus(ready.seq);
    return true;
  }
  if (ready.target === 'sidebar.archived') {
    targets.setArchivedFocusSeq(ready.seq);
    shell.consumeFocus(ready.seq);
    return true;
  }
  if (ready.target === 'history.search') {
    targets.setHistoryFocusSeq(ready.seq);
    return true;
  }
  const el = targets.settingsRefs[ready.target]?.current;
  if (!el) return false;
  el.scrollIntoView({ behavior: 'smooth', block: 'start' });
  el.focus();
  shell.consumeFocus(ready.seq);
  return true;
}

/** 单次聚焦消费调度：仅在目标路由与面板可见后消费 seq 并落焦。 */
function useShellFocusDispatch(shell: ShellController, targets: FocusDispatchTargets) {
  const consumedSeqRef = useRef(0);
  const { focusRequest } = shell.state;

  useEffect(() => {
    if (!focusRequest) return;
    const ready = canConsumeFocusRequest(shell.state, focusRequest.target, consumedSeqRef.current);
    if (!ready) return;
    if (dispatchReadyFocus(ready, shell, targets)) {
      consumedSeqRef.current = ready.seq;
    }
  }, [focusRequest, shell, targets]);
}

function ShellSidebarSlot({
  projectsState,
  projects,
  archivedFocusSeq,
  route,
  onQuickSwitch,
  onCloneRepository,
  onOpenSettings,
  onOpenTrace,
  onOpenHistory,
}: {
  projectsState: ProjectsState;
  projects: ProjectsController;
  archivedFocusSeq: number;
  route: string;
  onQuickSwitch: () => void;
  onCloneRepository: () => void;
  onOpenSettings: () => void;
  onOpenTrace: () => void;
  onOpenHistory: () => void;
}) {
  const theme = useTheme();
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        <ProjectSidebar
          state={projectsState}
          controller={projects}
          onQuickSwitch={onQuickSwitch}
          onCloneRepository={onCloneRepository}
          archivedFocusSeq={archivedFocusSeq}
        />
      </div>
      <nav aria-label="壳层底栏导航" className="flex shrink-0 items-center gap-1 border-t border-line px-2 py-2">
        <Button size="sm" variant={route === 'settings' ? 'default' : 'ghost'} icon="settings" onClick={onOpenSettings}>
          设置
        </Button>
        <Button size="sm" variant={route === 'trace' ? 'default' : 'ghost'} icon="activity" onClick={onOpenTrace}>
          追踪
        </Button>
        <Button size="sm" variant={route === 'history' ? 'default' : 'ghost'} icon="search" onClick={onOpenHistory}>
          历史
        </Button>
        <Tag tone="brand" className="ml-auto">
          {theme.effective === 'dark' ? 'Husk' : 'Custard'}
        </Tag>
      </nav>
    </div>
  );
}

function ShellRightPanelSlot({
  activeTab,
  onSelectTab,
  onClose,
  onOpenTrace,
  reviewSlot,
  verificationSlot,
}: {
  activeTab: RightPanelTab;
  onSelectTab: (tab: RightPanelTab) => void;
  onClose: () => void;
  onOpenTrace: () => void;
  reviewSlot: ReactNode;
  verificationSlot: ReactNode;
}) {
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="flex h-titlebar shrink-0 items-center gap-1.5 border-b border-line px-2">
        <Segmented
          role="tablist"
          stretch
          label="右侧面板"
          value={activeTab}
          onChange={onSelectTab}
          options={RIGHT_PANEL_TABS.map((tab) => ({ value: tab.id, label: tab.label }))}
        />
        <Button size="sm" variant="ghost" icon="x" aria-label="关闭右侧面板" onClick={onClose} />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-3">
        <div hidden={activeTab !== 'changes'}>{reviewSlot}</div>
        <div hidden={activeTab !== 'verification'}>{verificationSlot}</div>
        {activeTab === 'process' && (
          <Panel title="当前执行过程">
            <p className="text-sm text-muted">
              当前 Run 的步骤、工具调用与权限规则可在工作台主区与独立追踪视图中查看。
            </p>
            <Button size="sm" icon="activity" className="mt-3" onClick={onOpenTrace}>
              在追踪中查看完整请求
            </Button>
          </Panel>
        )}
        {activeTab === 'usage' && (
          <Panel title="模型用量与参考费用">
            <p className="text-sm text-muted">查看按 Run 与 Task 统计的输入／输出 tokens、缺失提示与参考费用估算。</p>
            <Button size="sm" icon="chart" className="mt-3" onClick={onOpenTrace}>
              在追踪中查看用量明细
            </Button>
          </Panel>
        )}
      </div>
    </div>
  );
}

type SettingsBodyProps = {
  activeSection: SettingsSectionId;
  startupView?: StartupView;
  storeCorruption: CoreStoreCorruption | null;
  modelSettingsRevision: number;
  onModelSettingsChanged?: () => void;
  onGlobalInstructionsChanged?: () => void;
  modelServiceRef: React.RefObject<HTMLElement | null>;
  globalInstructionsRef: React.RefObject<HTMLElement | null>;
  toolchainRef: React.RefObject<HTMLElement | null>;
  dataManagementRef: React.RefObject<HTMLElement | null>;
};

function AppearanceSettingsPanel() {
  const theme = useTheme();
  return (
    <Panel title="外观主题">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="text-sm font-medium text-primary">界面配色</p>
          <p className="text-xs text-muted">
            当前生效：{theme.effective === 'dark' ? '夜 · Husk（深色）' : '淡黄 · Custard（浅色）'}，同步系统窗口外观。
          </p>
        </div>
        <Segmented options={THEME_OPTIONS} value={theme.preference} onChange={theme.setPreference} label="外观主题" />
      </div>
    </Panel>
  );
}

function ShortcutsSettingsPanel() {
  return (
    <Panel title="快捷键（只读）">
      <dl className="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
        {SHORTCUT_REFERENCE.map(([keys, desc]) => (
          <Fragment key={keys}>
            <dt className="font-mono text-xs text-primary">{keys}</dt>
            <dd className="text-muted">{desc}</dd>
          </Fragment>
        ))}
      </dl>
    </Panel>
  );
}

const SETTINGS_SECTION_RENDERERS: Record<SettingsSectionId, (props: SettingsBodyProps) => ReactNode> = {
  appearance: () => <AppearanceSettingsPanel />,
  model: (p) => <ModelServicePanel panelRef={p.modelServiceRef} onChanged={p.onModelSettingsChanged} />,
  instructions: (p) => (
    <GlobalInstructionsPanel
      panelRef={p.globalInstructionsRef}
      recheckRevision={p.modelSettingsRevision}
      onChanged={p.onGlobalInstructionsChanged}
    />
  ),
  toolchain: (p) => <ToolchainPanel panelRef={p.toolchainRef} />,
  data: (p) => <DataManagementPanel panelRef={p.dataManagementRef} storeCorruption={p.storeCorruption} />,
  diagnostics: (p) => (
    <>
      <GatewayPanel />
      {p.startupView && <StartupPanel view={p.startupView} />}
    </>
  ),
  shortcuts: () => <ShortcutsSettingsPanel />,
};

function ShellSettingsSlot(props: SettingsBodyProps & { onSelectSection: (section: SettingsSectionId) => void }) {
  return (
    <div className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
      <nav aria-label="设置分组" className="flex w-[220px] shrink-0 flex-col gap-1 border-r border-line bg-sidebar p-3">
        {SETTINGS_SECTIONS.map((section) => {
          const active = props.activeSection === section.id;
          return (
            <button
              key={section.id}
              type="button"
              aria-current={active ? 'page' : undefined}
              onClick={() => props.onSelectSection(section.id)}
              className={`flex items-center gap-2 rounded-md px-3 py-2 text-left text-sm ${
                active ? 'bg-selected font-medium text-primary' : 'text-body hover:bg-hover'
              }`}
            >
              <Icon name={section.icon} size={15} />
              <span className="truncate">{section.label}</span>
            </button>
          );
        })}
      </nav>

      <div className="min-h-0 min-w-0 flex-1 overflow-y-auto p-6">
        <div className="mx-auto flex w-full max-w-[760px] flex-col gap-5">
          {SETTINGS_SECTION_RENDERERS[props.activeSection](props)}
        </div>
      </div>
    </div>
  );
}

function useWorkspaceEvents(projects: ProjectsController) {
  useEffect(() => {
    const active = activeWorkbench(projects);
    const refresh = active.refresh;
    const subscription = listen('workspace-open-requested', active.receive);
    void subscription.then(refresh, refresh);
    window.addEventListener('focus', refresh);
    return () => {
      active.close();
      window.removeEventListener('focus', refresh);
      void subscription.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [projects]);
}

/** 加入下一 Turn 的附件（票 60、票 148），随当前 Project 清空；同 Project 内切目标 Workspace 时保留跨根附件。 */
function useNextTurn(projectId: string | undefined): NextTurn {
  const [draft, setDraft] = useState<TurnDraft>({ input: '', attachments: [] });
  const clear = () => setDraft({ input: '', attachments: [] });
  useEffect(() => setDraft((current) => ({ ...current, attachments: [] })), [projectId]);
  return {
    ...draft,
    edit: (input) => setDraft((current) => ({ ...current, input })),
    prefill: (incoming) => setDraft((current) => prefillDraft(current, incoming)),
    attach: (attachment: AttachmentRequest | undefined) =>
      setDraft((current) => ({ ...current, attachments: addAttachment(current.attachments, attachment) })),
    remove: (index: number) =>
      setDraft((current) => ({ ...current, attachments: removeAttachment(current.attachments, index) })),
    clear,
  };
}

function CurrentWorkspace({ view, onCloneRepository }: { view: CurrentView; onCloneRepository: () => void }) {
  if (!view.shown) {
    return (
      <div className="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-md bg-subtle px-3 py-2.5">
        <p className="text-sm text-muted">{view.message}</p>
        <Button size="sm" onClick={onCloneRepository}>
          克隆仓库…
        </Button>
      </div>
    );
  }
  return (
    <div className="mt-3 flex flex-col gap-2 rounded-md bg-subtle px-3 py-2">
      <p className="font-mono text-sm break-all text-primary">{view.root}</p>
      <StatusLine tone={view.status.tone} label={view.status.label} detail={view.status.detail} />
      <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
        {view.facts.map(([term, value]) => (
          <Fragment key={term}>
            <dt>{term}</dt>
            <dd>{value}</dd>
          </Fragment>
        ))}
      </dl>
    </div>
  );
}
