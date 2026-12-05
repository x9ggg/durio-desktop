import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  EVENT_STORAGE_FULL,
  EVENT_STORE_CORRUPTION,
  type AddWorkspace,
  type ArchiveProjectOutcome,
  type AttachmentRequest,
  type CoreStoreCorruption,
  type GatewayStatus,
  type GatewayStatusUpdate,
  type OpenWorkspace,
  type ProjectView,
  type RunSummary,
  type StartupProgress,
  type StorageFullSnapshot,
  type StorageFullState,
  type VerificationView,
} from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway, type GatewayView } from './gatewayView.ts';
import { EditorGlobalGates, EditorPanel, useEditor } from './EditorPanel.tsx';
import { useEditHistoryMenu } from './editor/monacoHost.ts';
import { CloneDialog } from './CloneDialog.tsx';
import type { ClonePlacementMode } from './cloneView.ts';
import { followStoreCorruption } from './dataManagementView.ts';
import { acceptStorageFullSnapshot, followStorageFull } from './storageFullView.ts';
import { HistorySearchPanel } from './HistorySearchPanel.tsx';
import { QuitPanel } from './QuitPanel.tsx';
import { FilesPanel, QuickOpenDialog, useFiles, type FilesPanelFocusRequest } from './FilesPanel.tsx';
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
import { ChatStreamView } from './chat/index.ts';
import { reconcileSelectedTask, resolveToolCallJumpRoute, useRunHost } from './runs/index.ts';
import { SettingsView } from './settings/index.ts';
import { TraceView } from './trace/index.ts';
import { StartupRecoveryPanel } from './StartupRecoveryPanel.tsx';
import { hasAnyRecoveryOption } from './startupRecoveryView.ts';
import { TerminalPanel } from './TerminalPanel.tsx';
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
import { activeWorkbench, workbenchPanel } from './workspaceView.ts';
import { Button, Icon, Mark, StatusDot, TONE_TO_DOT } from './ui/index.ts';
import {
  INITIAL_RIGHT_PANEL_WIDTH,
  RightPanel,
  activeEditorSnapshot,
  createWorkbenchCommandHandlers,
  dispatchShellFocusRequest,
  isRightPanelWide,
  prepareTraceJump,
  setRightPanelAutoWide,
  toggleRightPanelWidth,
  type ReviewFocusTarget,
  type RightPanelWidthState,
  type ShellFocusDispatchTargets,
} from './rightPanel/index.ts';
import {
  GlobalBanners,
  ShellFrame,
  TitleBar,
  WorkbenchShellBody,
  resolveShellTitle,
  toCompatCommandViewMode,
  useShellState,
  type SettingsSectionId,
  type ShellController,
} from './shell/index.ts';

export function App() {
  useEditHistoryMenu();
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
        <section aria-label="启动读取失败" className="rounded-xl border border-line bg-raised p-5">
          <h2 className="mb-3 text-[15px] font-semibold text-primary">启动读取失败</h2>
          <p className="text-sm text-err">{error}</p>
        </section>
      )}
      {startup && (
        <>
          <StartupDiagnosticsSection view={startup} />
          {startup.blocked && hasAnyRecoveryOption(startup) && <StartupRecoveryPanel capabilities={startup} />}
        </>
      )}
      {failure && (
        <section aria-label="启动诊断" className="rounded-xl border border-line bg-raised p-5">
          <h2 className="mb-3 text-[15px] font-semibold text-primary">启动诊断</h2>
          <StatusLine tone="err" label="启动已阻止" detail={failure} />
          <DiagnosticsExport />
        </section>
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
  const subtitle = startup?.blocked ? '启动恢复' : failure ? '启动诊断' : '启动中';
  const showQuit = Boolean(startup?.blocked || failure);

  return (
    <ShellFrame
      titleBar={<TitleBar title="durio" subtitle={subtitle} />}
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

/** 宿主就绪后的完整满屏五页壳层：持续监听运行时核心库损坏与全局磁盘满门禁，向全局通知槽与设置页同步。 */
function ReadyShell({ view }: { view: StartupView }) {
  const [storeCorruption, setStoreCorruption] = useState<CoreStoreCorruption | null>(null);
  const [storageFull, setStorageFull] = useState<StorageFullState | null>(null);
  const [gatewayStatus, setGatewayStatus] = useState<GatewayStatus | null>(null);
  const [gatewayError, setGatewayError] = useState<string>();
  const storageFullGenRef = useRef(-1);
  const [globalInstructionsRevision, setGlobalInstructionsRevision] = useState(0);
  const [modelSettingsRevision, setModelSettingsRevision] = useState(0);

  const applyStorageFullSnapshot = useCallback((snapshot: StorageFullSnapshot) => {
    const merged = acceptStorageFullSnapshot(storageFullGenRef.current, snapshot);
    if (!merged.accepted) return;
    storageFullGenRef.current = merged.generation;
    setStorageFull(merged.state);
  }, []);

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

  useEffect(
    () =>
      followStorageFull(
        {
          subscribe: (onEvent) => listen<StorageFullSnapshot>(EVENT_STORAGE_FULL, (event) => onEvent(event.payload)),
          snapshot: () => invoke<StorageFullSnapshot>('storage_full_status'),
        },
        applyStorageFullSnapshot,
      ),
    [applyStorageFullSnapshot],
  );

  useEffect(
    () =>
      followGatewayStatus(
        {
          subscribe: (onEvent) => listen<GatewayStatusUpdate>(EVENT_GATEWAY_STATUS, (event) => onEvent(event.payload)),
          snapshot: () => invoke<GatewayStatusUpdate>('gateway_status'),
        },
        (update) => {
          setGatewayError(undefined);
          setGatewayStatus(update.status);
        },
        (e) => setGatewayError(`无法读取宿主状态：${String(e)}`),
      ),
    [],
  );

  return (
    <Workbench
      startupView={view}
      storeCorruption={storeCorruption}
      storageFull={storageFull}
      onStorageFullSnapshot={applyStorageFullSnapshot}
      gatewayStatus={gatewayStatus}
      gatewayError={gatewayError}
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

const STEP_MARK: Record<StepState, { mark: string; color: string }> = {
  done: { mark: '✓', color: 'text-ok' },
  warn: { mark: '!', color: 'text-active' },
  failed: { mark: '✕', color: 'text-err' },
  skipped: { mark: '–', color: 'text-muted' },
  notReached: { mark: '·', color: 'text-muted' },
};

function StartupDiagnosticsSection({ view }: { view: StartupView }) {
  const [retrying, setRetrying] = useState(false);
  const [retryError, setRetryError] = useState<string>();

  async function handleRetryStartup() {
    if (retrying) return;
    setRetrying(true);
    setRetryError(undefined);
    try {
      await invoke('retry_blocked_startup');
    } catch (error) {
      setRetryError(`无法重启重试：${String(error)}`);
      setRetrying(false);
    }
  }

  return (
    <section aria-label="启动诊断" className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">启动诊断</h2>
      <StatusLine
        tone={view.blocked ? 'err' : view.degraded ? 'active' : 'ok'}
        label={view.title}
        detail={view.summary}
      />
      <StartupSteps steps={view.steps} />
      {view.storageRetryable && (
        <div className="mt-3 flex flex-col gap-2">
          <Button size="sm" className="self-start" disabled={retrying} onClick={() => void handleRetryStartup()}>
            {retrying ? '正在重新启动…' : '释放空间后重新启动重试'}
          </Button>
          {retryError && <p className="text-xs text-err">{retryError}</p>}
        </div>
      )}
      <DiagnosticsExport />
    </section>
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

function GatewayPanel({
  status: rootStatus,
  error: rootError,
}: {
  status?: GatewayStatus | null;
  error?: string;
} = {}) {
  const managed = rootStatus !== undefined || rootError !== undefined;
  const [localStatus, setLocalStatus] = useState<GatewayStatus>();
  const [localError, setLocalError] = useState<string>();

  useEffect(() => {
    if (managed) return;
    return followGatewayStatus(
      {
        subscribe: (onEvent) => listen<GatewayStatusUpdate>(EVENT_GATEWAY_STATUS, (event) => onEvent(event.payload)),
        snapshot: () => invoke<GatewayStatusUpdate>('gateway_status'),
      },
      (update) => setLocalStatus(update.status),
      (e) => setLocalError(`无法读取宿主状态：${String(e)}`),
    );
  }, [managed]);

  const status = managed ? (rootStatus ?? undefined) : localStatus;
  const error = managed ? rootError : localError;

  return (
    <section aria-label="Gateway 连接" className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">Gateway 连接</h2>
      {error && <p className="mb-2 text-sm text-err">{error}</p>}
      {status ? <GatewayDetail status={status} /> : <p className="text-sm text-muted">正在读取宿主状态…</p>}
    </section>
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
      <StatusDot state={TONE_TO_DOT[tone]} label={label} className="shrink-0 font-medium text-primary" />
      <span className="text-muted">{detail}</span>
    </p>
  );
}

/** 满屏桌面工作台属性契约（票 168 收口：移除过渡期顶层竖排卡片回调）。 */
export type WorkbenchProps = {
  startupView?: StartupView;
  storeCorruption?: CoreStoreCorruption | null;
  storageFull?: StorageFullState | null;
  onStorageFullSnapshot?: (snapshot: StorageFullSnapshot) => void;
  gatewayStatus?: GatewayStatus | null;
  gatewayError?: string;
  globalInstructionsRevision?: number;
  modelSettingsRevision?: number;
  onModelSettingsChanged?: () => void;
  onGlobalInstructionsChanged?: () => void;
};

/** 满屏桌面工作台：五页壳层路由、响应式互斥布局、单次聚焦命令管线与常驻全局门禁。 */
export function Workbench({
  startupView,
  storeCorruption = null,
  storageFull = null,
  onStorageFullSnapshot,
  gatewayStatus = null,
  gatewayError,
  globalInstructionsRevision = 0,
  modelSettingsRevision = 0,
  onModelSettingsChanged,
  onGlobalInstructionsChanged,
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
  const [rightWidthState, setRightWidthState] = useState<RightPanelWidthState>(INITIAL_RIGHT_PANEL_WIDTH);
  const [inlineDiffOpen, setInlineDiffOpen] = useState(false);
  const [processDetailExpanded, setProcessDetailExpanded] = useState(false);
  const [verificationView, setVerificationView] = useState<VerificationView | null>(null);

  const appearanceRef = useRef<HTMLElement | null>(null);
  const modelServiceRef = useRef<HTMLElement | null>(null);
  const globalInstructionsRef = useRef<HTMLElement | null>(null);
  const toolchainRef = useRef<HTMLElement | null>(null);
  const dataManagementRef = useRef<HTMLElement | null>(null);
  const diagnosticsRef = useRef<HTMLElement | null>(null);
  const shortcutsRef = useRef<HTMLElement | null>(null);

  const settingsSectionRefs = useMemo<Record<SettingsSectionId, React.RefObject<HTMLElement | null>>>(
    () => ({
      appearance: appearanceRef,
      model: modelServiceRef,
      instructions: globalInstructionsRef,
      toolchain: toolchainRef,
      data: dataManagementRef,
      diagnostics: diagnosticsRef,
      shortcuts: shortcutsRef,
    }),
    [],
  );

  const { consumeFocus, openRightPanel, reconcileProject, requestFocus, setEditor, setRoute } = shell;
  const autoWide =
    (shell.state.rightPanelTab === 'changes' && inlineDiffOpen) ||
    (shell.state.rightPanelTab === 'process' && processDetailExpanded);
  useEffect(() => {
    setRightWidthState((prev) => setRightPanelAutoWide(prev, autoWide));
  }, [autoWide]);
  const rightPanelWide = isRightPanelWide(rightWidthState);
  const handleToggleRightPanelWide = useCallback(() => {
    setRightWidthState((prev) => toggleRightPanelWidth(prev));
  }, []);

  const openCloneDialog = useCallback((defaultPlacement: ClonePlacementMode = 'newProject') => {
    setCloneDialog({ open: true, defaultPlacement });
  }, []);
  const handleAddWorkspaceRequestHandled = useCallback((seq: number) => {
    setAddWorkspaceRequest((prev) => (prev?.seq === seq ? undefined : prev));
  }, []);
  const handleHistoryFocusHandled = useCallback(
    (seq: number) => {
      setHistoryFocusSeq((prev) => (prev === seq ? 0 : prev));
      consumeFocus(seq);
    },
    [consumeFocus],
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
    reconcileProject(Boolean(currentProject));
  }, [currentProject, reconcileProject]);

  const currentWorkspace =
    currentProject === undefined
      ? undefined
      : currentProject === null
        ? null
        : (primaryWorkspace(currentProject) ?? null);

  const editor = useEditor(currentProject);
  const files = useFiles(currentProject, editor.state, editor.editor, editor.binding);
  const next = useNextTurn(currentProject?.project.id);
  const routeRef = useRef(shell.state.route);
  routeRef.current = shell.state.route;
  const handleToolCallJump = useCallback(() => {
    setRoute(resolveToolCallJumpRoute(routeRef.current));
  }, [setRoute]);
  const runHost = useRunHost({
    project: currentProject,
    workspace: currentWorkspace,
    onToolCallJump: handleToolCallJump,
  });
  const currentProjectId = currentProject?.project.id;
  const [selectedTask, setSelectedTask] = useState<{ projectId?: string; taskId: string | null }>({ taskId: null });
  const selectedTaskId =
    (selectedTask.projectId === currentProjectId ? selectedTask.taskId : null) ?? runHost.selectedTaskId;
  const handleSelectedTask = useCallback(
    (taskId: string | null) => setSelectedTask({ projectId: currentProjectId, taskId }),
    [currentProjectId],
  );
  useEffect(() => {
    setSelectedTask((prev) => reconcileSelectedTask(prev, currentProjectId, runHost.selectedTaskId));
  }, [currentProjectId, runHost.selectedTaskId]);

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

  const pushReviewFocus = useCallback((target: ReviewFocusTarget, batchId?: string) => {
    setReviewFocusRequest((prev) => ({ target, batchId, seq: (prev?.seq ?? 0) + 1 }));
  }, []);
  const handleOpenChangesTab = useCallback(
    (batchId?: string) => {
      openRightPanel('changes');
      pushReviewFocus('sessionBatch', batchId);
    },
    [openRightPanel, pushReviewFocus],
  );
  const focusDispatchTargets = useMemo<ShellFocusDispatchTargets>(
    () => ({
      onFilesFocus: setFilesFocusRequest,
      onReviewFocus: (req) => pushReviewFocus(req.target),
      onArchivedFocus: setArchivedFocusSeq,
      onHistoryFocus: setHistoryFocusSeq,
      getSettingsElement: (section) => settingsSectionRefs[section].current,
    }),
    [pushReviewFocus, settingsSectionRefs],
  );
  useShellFocusDispatch(shell, focusDispatchTargets);

  const openModelSettings = useCallback(() => requestFocus('settings.model'), [requestFocus]);
  const openInstructionsSettings = useCallback(() => requestFocus('settings.instructions'), [requestFocus]);

  const handleOpenTrace = useCallback(
    (targetRun: RunSummary | null) => {
      const plan = prepareTraceJump(targetRun, runHost.traceWorkspaceFilter);
      if (plan.clearWorkspaceFilter) runHost.setTraceWorkspaceFilter(null);
      if (plan.pinRun) runHost.focusRun(plan.pinRun);
      setRoute(plan.nextRoute);
    },
    [runHost.traceWorkspaceFilter, runHost.setTraceWorkspaceFilter, runHost.focusRun, setRoute],
  );

  const verificationEditor = useMemo(
    () => ({
      ...editor.editor,
      navigate: (...args: Parameters<typeof editor.editor.navigate>) => {
        setEditor(true);
        return editor.editor.navigate(...args);
      },
    }),
    [editor.editor, setEditor],
  );

  const renderCurrentProjectPage = (project: ProjectView) => (
    <ProjectPage
      project={project}
      watchStatus={projectWatchStatus}
      watchStatusesByWorkspace={watchStatusesByWorkspace}
      onBackToWorkbench={() => shell.setRoute('workbench')}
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
  );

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

  const activeEditor = useMemo(() => activeEditorSnapshot(editor.state), [editor.state]);
  const commandShellAdapter = useMemo(
    () => ({ setRoute, setEditor, requestFocus }),
    [setRoute, setEditor, requestFocus],
  );
  const workbenchCommandHandlers: WorkbenchCommandHandlers = useMemo(
    () =>
      createWorkbenchCommandHandlers({
        currentProject: currentProject
          ? { id: currentProject.project.id, archived: currentProject.project.archivedAt !== null }
          : null,
        activeEditor,
        shell: commandShellAdapter,
        setQuickOpenQuery: files.control.quick.setQuery,
        openFolder: () => void projects.openFolder(),
        openCloneDialog: () => openCloneDialog('newProject'),
        requestAddWorkspace: (projectId) =>
          setAddWorkspaceRequest((prev) => ({
            projectId,
            seq: (prev?.seq ?? 0) + 1,
          })),
        saveEditor: editor.binding.save,
        closeEditorTab: editor.editor.close,
        switchEditorEol: editor.binding.switchEol,
        refreshGit: () => {
          void files.control.tree.refreshGit();
          void files.control.git.refresh();
        },
        initGit: () => void files.gitPanel.control.request({ kind: 'init' }),
      }),
    [
      activeEditor,
      commandShellAdapter,
      currentProject,
      editor.binding.save,
      editor.binding.switchEol,
      editor.editor.close,
      files.control.git,
      files.control.quick.setQuery,
      files.control.tree,
      files.gitPanel.control,
      openCloneDialog,
      projects,
    ],
  );

  const activeSessionTitle = currentProject
    ? runHost.isNewSession
      ? '新会话'
      : runHost.sessionTree.sessions.find((s) => s.key === runHost.selectedSessionKey)?.title
    : undefined;
  const shellTitle = resolveShellTitle(shell.state, currentProject?.project.name, activeSessionTitle);

  return (
    <ShellFrame
      titleBar={
        <TitleBar
          title={shellTitle}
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
              runHost.startNewSession();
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
      banners={
        <GlobalBanners
          storeCorruption={storeCorruption}
          storageFull={storageFull}
          onStorageFullSnapshot={onStorageFullSnapshot}
          gatewayStatus={gatewayStatus}
        />
      }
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
        rightPanelWide={rightPanelWide}
        sidebar={
          <ProjectSidebar
            state={projectsState}
            controller={projects}
            onQuickSwitch={() => void files.showQuick('#')}
            onCloneRepository={() => openCloneDialog('newProject')}
            archivedFocusSeq={archivedFocusSeq}
            runHost={runHost}
            onOpenProject={(projectId) => {
              if (projectId === currentProject?.project.id) {
                shell.setRoute('project', true);
              } else {
                void projects.switchProject(projectId).then((ok) => {
                  if (ok) shell.setRoute('project', true);
                });
              }
            }}
            onSessionSelected={() => shell.setRoute('workbench')}
            onNewSession={() => {
              handleSelectedTask(null);
              shell.setRoute('workbench');
            }}
            footer={{
              route: shell.state.route,
              onOpenSettings: () => shell.openSettings(),
              onOpenTrace: () => shell.setRoute('trace'),
              onOpenHistory: () => shell.requestFocus('history.search'),
            }}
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
          shell.visibility.traceVisible ? (
            <TraceView runHost={runHost} />
          ) : (
            <ChatStreamView
              project={currentProject}
              workspace={currentWorkspace}
              workspaceSummary={panel.current}
              openFolderLabel={panel.button.label}
              openFolderDisabled={panel.button.disabled}
              noticeText={panel.notice.text}
              noticeClassName={panel.notice.className}
              projectsError={panel.error}
              erasureBanner={erasureBanner}
              onDismissErasureBanner={() => setErasureBanner(undefined)}
              buffers={editor}
              next={next}
              runHost={runHost}
              gatewayStatus={gatewayStatus}
              verificationView={verificationView}
              onRefused={() => void projects.refresh()}
              onOpenFolder={() => void projects.openFolder()}
              onCloneRepository={() => openCloneDialog('newProject')}
              onQuickSwitchProject={() => void files.showQuick('#')}
              onOpenChangesTab={handleOpenChangesTab}
              onOpenVerificationTab={() => openRightPanel('verification')}
              onOpenModelSettings={openModelSettings}
              onOpenTrace={handleOpenTrace}
            />
          )
        }
        editorFileTree={
          <FilesPanel
            files={files}
            editor={editor.editor}
            onAttach={next.attach}
            onSelectWorkspace={(workspaceId) => projects.selectWorkspace(workspaceId)}
            focusRequest={filesFocusRequest}
            workbenchVisible={shell.visibility.fileTreeVisible}
            isCompact={shell.visibility.isCompactFileTree}
            onCollapse={shell.toggleFileTree}
          />
        }
        editorPane={
          <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
            <div className="flex shrink-0 items-center justify-between gap-2 border-b border-line bg-sidebar px-2 py-1">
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
              visible={shell.visibility.editorVisible}
              onOpenVerification={() => shell.openRightPanel('verification')}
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
          <RightPanel
            activeTab={shell.state.rightPanelTab}
            onSelectTab={shell.setRightPanelTab}
            widthState={rightWidthState}
            onToggleWide={handleToggleRightPanelWide}
            onDetailExpandChange={setProcessDetailExpanded}
            onClose={shell.closeRightPanel}
            onOpenTrace={handleOpenTrace}
            runHost={runHost}
            reviewSlot={
              <ReviewPanel
                workspace={currentWorkspace}
                projectId={currentProject?.project.id}
                workspaces={currentProject?.workspaces}
                git={files.git}
                gitPanel={files.gitPanel}
                refreshGit={files.control.git.refresh}
                rereadGit={files.control.git.reread}
                session={runHost.reviewSession}
                buffers={editor}
                draft={next}
                resolve={next.prefill}
                focusRequest={reviewFocusRequest}
                workbenchVisible={shell.visibility.rightPanelVisible && shell.state.rightPanelTab === 'changes'}
                onInlineDiffChange={setInlineDiffOpen}
              />
            }
            verificationSlot={
              <VerificationPanel
                workspace={currentWorkspace}
                project={currentProject}
                taskId={selectedTaskId}
                editor={verificationEditor}
                onViewChange={setVerificationView}
              />
            }
          />
        }
        terminalDrawer={
          shell.state.terminalEverOpened ? (
            <TerminalPanel
              workspace={currentWorkspace}
              projectId={currentProject?.project.id}
              workspaces={currentProject?.workspaces}
              visible={shell.visibility.terminalVisible}
              onCollapse={() => shell.setTerminal(false)}
            />
          ) : undefined
        }
        settingsView={
          <SettingsView
            activeSection={shell.state.settingsSection}
            onSelectSection={(section) => shell.openSettings(section)}
            onBackToWorkbench={() => shell.setRoute('workbench')}
            storeCorruption={storeCorruption}
            modelSettingsRevision={modelSettingsRevision}
            onModelSettingsChanged={onModelSettingsChanged}
            onGlobalInstructionsChanged={onGlobalInstructionsChanged}
            maxConcurrentRuns={runHost.executionSettings.maxConcurrentRuns}
            onChangeMaxConcurrentRuns={(limit) => void runHost.setMaxConcurrentRuns(limit)}
            diagnosticsSlot={
              <>
                <GatewayPanel status={gatewayStatus} error={gatewayError} />
                {startupView ? (
                  <StartupDiagnosticsSection view={startupView} />
                ) : (
                  <section aria-label="启动诊断" className="rounded-xl border border-line bg-raised p-5">
                    <h2 className="mb-3 text-[15px] font-semibold text-primary">启动诊断</h2>
                    <DiagnosticsExport />
                  </section>
                )}
              </>
            }
            sectionRefs={settingsSectionRefs}
          />
        }
        projectView={currentProject ? renderCurrentProjectPage(currentProject) : undefined}
        historyView={
          <HistorySearchPanel
            currentProject={currentProject}
            focusSeq={historyFocusSeq}
            onFocusHandled={handleHistoryFocusHandled}
            onBackToWorkbench={() => shell.setRoute('workbench')}
            onOpenHit={async (hit) => {
              const resolved = await runHost.openHistoryHit(hit, {
                unarchiveProject: (projectId) => projects.unarchiveProject(projectId),
                switchProject: (projectId) => projects.switchProject(projectId),
                selectWorkspace: (workspaceId) => projects.selectWorkspace(workspaceId),
              });
              if (!resolved.applied) return;
              if (resolved.taskId) {
                setSelectedTask({ projectId: resolved.projectId, taskId: resolved.taskId });
              }
              shell.setRoute('workbench');
            }}
          />
        }
      />
    </ShellFrame>
  );
}

/** 单次聚焦消费调度：仅在目标路由、面板与 DOM 元素可见就绪后消费 seq 并落焦。 */
function useShellFocusDispatch(shell: ShellController, targets: ShellFocusDispatchTargets) {
  const consumedSeqRef = useRef(0);
  const { focusRequest } = shell.state;

  useEffect(() => {
    if (!focusRequest) return;
    consumedSeqRef.current = dispatchShellFocusRequest(
      shell.state,
      consumedSeqRef.current,
      shell.consumeFocus,
      targets,
    );
  }, [focusRequest, shell.state, shell.consumeFocus, targets]);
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
