import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  type AddWorkspace,
  type ArchiveProjectOutcome,
  type AttachmentRequest,
  type GatewayStatus,
  type GatewayStatusUpdate,
  type OpenWorkspace,
  type ProjectView,
  type SnapshotRestored,
  type SnapshotRestoreOptions,
  type StartupProgress,
} from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway, type GatewayView } from './gatewayView.ts';
import { EditorPanel, useEditor } from './EditorPanel.tsx';
import { DataManagementPanel } from './DataManagementPanel.tsx';
import { HistorySearchPanel } from './HistorySearchPanel.tsx';
import { QuitPanel } from './QuitPanel.tsx';
import { FilesPanel, QuickOpenDialog, useFiles } from './FilesPanel.tsx';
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
import { ReviewPanel } from './ReviewPanel.tsx';
import type { ReviewSession } from './gitChangesView.ts';
import { RunsPanel } from './RunsPanel.tsx';
import { TerminalPanel } from './TerminalPanel.tsx';
import { ToolchainPanel } from './ToolchainPanel.tsx';
import { VerificationPanel } from './VerificationPanel.tsx';
import { addAttachment, removeAttachment, prefillDraft, type TurnDraft, type NextTurn } from './turnContextView.ts';
import { confirmSnapshotRestore, viewSnapshotChoices } from './snapshotRestoreView.ts';
import {
  exportNotice,
  viewStartup,
  viewStartupProgress,
  type StartupStep,
  type StartupView,
  type StepState,
} from './startupView.ts';
import type { Tone } from './runView.ts';
import { activeWorkbench, workbenchPanel, type CurrentView } from './workspaceView.ts';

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
      (progress) => {
        if (progress.state === 'finished') setStartup(viewStartup(progress.report));
        else setFailure(progress.detail);
      },
    ).catch((error: unknown) => {
      if (active) setError(`无法读取启动结果：${String(error)}`);
    });
    return () => {
      active = false;
    };
  }, []);

  return (
    <div className="flex min-h-screen flex-col">
      <DevelopmentBanner />
      <main className="mx-auto flex w-full max-w-6xl flex-col gap-6 p-8">
        <h1 className="text-2xl font-semibold text-primary">durio</h1>
        {!startup && !error && !failure && (
          <p role="status" className="text-sm text-muted">
            {viewStartupProgress(progress)}
          </p>
        )}
        <p className="text-sm text-err empty:hidden">{error}</p>
        {startup && <Started view={startup} />}
        {failure && (
          <Panel title="启动诊断">
            <StatusLine tone="err" label="启动已阻止" detail={failure} />
            <DiagnosticsExport />
          </Panel>
        )}
        {(startup?.blocked || failure) && <QuitPanel />}
      </main>
    </div>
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

function DevelopmentBanner() {
  if (!import.meta.env.DEV) return null;
  return (
    <div className="bg-durio px-4 py-1 text-center text-xs font-medium text-on-durio">
      开发模式 · tauri dev 未签名运行，不代表开发构建的 Keychain／TCC 行为
    </div>
  );
}

/** 读到启动结果之后：启动诊断，以及宿主就绪时依赖它的面板。 */
function Started({ view }: { view: StartupView }) {
  return (
    <>
      <StartupPanel view={view} />
      {view.blocked && view.snapshotRestore && <SnapshotRestorePanel />}
      {/* 核心库未就绪时宿主没有启动，依赖它的面板不显示（票 21 启动步骤 ②）。 */}
      {!view.blocked && (
        <>
          <GatewayPanel />
          <ModelServicePanel />
          <ToolchainPanel />
          <DataManagementPanel />
          <Workbench />
        </>
      )}
    </>
  );
}

function Panel({ title, children }: { title: string; children: React.ReactNode }) {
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

/** 快照恢复（票 115）：列表、不可选原因与确认文案来自视图函数；成功后宿主重新启动应用。 */
function SnapshotRestorePanel() {
  const [options, setOptions] = useState<SnapshotRestoreOptions>();
  const [chosen, setChosen] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: Tone; label: string; detail: string }>();
  useEffect(() => {
    invoke<SnapshotRestoreOptions>('snapshot_restore_options').then(setOptions, (error: unknown) =>
      setNotice({ tone: 'err', label: '无法列出迁移前快照', detail: String(error) }),
    );
  }, []);
  const view = useMemo(() => options && viewSnapshotChoices(options), [options]);
  const confirm = options && chosen ? confirmSnapshotRestore(options, chosen) : undefined;
  async function restore(name: string) {
    setBusy(true);
    try {
      const restored = await invoke<SnapshotRestored>('restore_snapshot', { name });
      setNotice({
        tone: 'active',
        label: '快照恢复已完成',
        detail: `被替换的核心库保留在 ${restored.replaced}；正在重新启动…`,
      });
    } catch (error) {
      setNotice({ tone: 'err', label: '快照恢复未完成', detail: String(error) });
      setBusy(false);
    }
    setChosen(undefined);
  }
  return (
    <Panel title="快照恢复">
      {notice && <StatusLine tone={notice.tone} label={notice.label} detail={notice.detail} />}
      {view?.empty && <p className="text-sm text-muted">{view.empty}</p>}
      <ul className="mt-2 flex flex-col gap-1 text-sm">
        {view?.choices.map((choice) => (
          <li key={choice.name} className="flex items-center gap-3">
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={!choice.selectable || busy}
              onClick={() => setChosen(choice.name)}
            >
              选择
            </button>
            <span className="text-primary">{choice.label}</span>
            {choice.reason && <span className="text-muted">{choice.reason}</span>}
          </li>
        ))}
      </ul>
      {chosen && confirm && (
        <div role="alertdialog" aria-label={confirm.title} className="mt-3 rounded border border-line p-3 text-sm">
          <p className="font-medium text-primary">{confirm.title}</p>
          {confirm.lines.map((line) => (
            <p key={line} className="mt-1 text-muted">
              {line}
            </p>
          ))}
          <div className="mt-3 flex gap-2">
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={busy}
              onClick={() => void restore(chosen)}
            >
              {busy ? '正在恢复…' : '恢复'}
            </button>
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={busy}
              onClick={() => setChosen(undefined)}
            >
              取消
            </button>
          </div>
        </div>
      )}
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
      <button
        type="button"
        className="self-start rounded border border-line px-3 py-1 disabled:opacity-50"
        disabled={busy}
        onClick={() => void save()}
      >
        {busy ? '正在导出诊断包…' : '导出诊断包'}
      </button>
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
  const color = { ok: 'bg-ok', err: 'bg-err', active: 'bg-active' }[tone];
  return (
    <p className="flex items-start gap-2 text-sm">
      <span className={`mt-1.5 size-2 shrink-0 rounded-full ${color}`} />
      <span className="shrink-0 font-medium text-primary">{label}</span>
      <span className="text-muted">{detail}</span>
    </p>
  );
}

/** 票 144 项目页集成槽位：合并时可直接挂载 ProjectPage，不改动工作台核心布局。 */
export type WorkbenchProps = {
  topBarExtra?: ReactNode;
  renderProjectPage?: (project: ProjectView) => ReactNode;
};

/** 工作台：多项目侧栏、当前项目与主 Workspace（宿主读回）、窗口标题同步，以及按项目隔离的编辑与执行面板。 */
export function Workbench({ topBarExtra, renderProjectPage }: WorkbenchProps = {}) {
  const [projectsState, setProjectsState] = useState<ProjectsState>(initialProjectsState);
  const [viewMode, setViewMode] = useState<'workbench' | 'project' | 'history'>('workbench');
  const [erasureBanner, setErasureBanner] = useState<EraseProjectProjection>();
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
    if (!currentProject && viewMode === 'project') setViewMode('workbench');
  }, [currentProject, viewMode]);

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
          setViewMode('workbench');
          await projects.refresh();
        }}
        onOpenVerification={() => setViewMode('workbench')}
      />
    ));
  const showProjectPage = viewMode === 'project' && !!currentProject;
  const showHistorySearch = viewMode === 'history';

  return (
    <div className="grid grid-cols-1 items-start gap-6 lg:grid-cols-[270px_minmax(0,1fr)]">
      <ProjectSidebar
        state={projectsState}
        controller={projects}
        onQuickSwitch={() => void files.control.quick.show('#')}
      />
      <div className="flex min-w-0 flex-col gap-6">
        <Panel title={currentProject ? currentProject.project.name : '工作台'}>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => void projects.openFolder()}
                disabled={panel.button.disabled}
                className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
              >
                {panel.button.label}
              </button>
              <button
                type="button"
                onClick={() => void files.control.quick.show('#')}
                className="rounded-md border border-line px-3 py-1.5 text-xs text-primary"
              >
                切换项目（⌘P #）
              </button>
              <div role="tablist" aria-label="工作台视图" className="flex items-center gap-1">
                <button
                  type="button"
                  role="tab"
                  aria-selected={!showProjectPage && !showHistorySearch}
                  onClick={() => setViewMode('workbench')}
                  className="rounded-md px-2.5 py-1 text-xs text-primary aria-selected:bg-subtle"
                >
                  工作台
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={showProjectPage}
                  disabled={!currentProject}
                  onClick={() => setViewMode('project')}
                  className="rounded-md px-2.5 py-1 text-xs text-primary aria-selected:bg-subtle disabled:opacity-40"
                >
                  项目页
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={showHistorySearch}
                  onClick={() => setViewMode('history')}
                  className="rounded-md px-2.5 py-1 text-xs text-primary aria-selected:bg-subtle"
                >
                  历史搜索
                </button>
              </div>
              {topBarExtra}
            </div>
            <p className={`text-sm break-all empty:hidden ${panel.notice.className}`}>{panel.notice.text}</p>
          </div>
          <p className="mt-2 text-sm text-err empty:hidden">{panel.error}</p>
          {erasureBanner && (
            <div
              role="status"
              aria-label="项目清除结果"
              className="mt-3 rounded-md border border-line bg-subtle p-3 text-xs"
            >
              <div className="flex flex-wrap items-start justify-between gap-2">
                <p className="font-medium text-primary">{erasureBanner.text}</p>
                <button
                  type="button"
                  onClick={() => setErasureBanner(undefined)}
                  className="rounded border border-line px-2 py-0.5 text-[11px] text-primary hover:bg-raised"
                >
                  关闭提示
                </button>
              </div>
              {erasureBanner.details.length > 0 && (
                <ul className="mt-1.5 list-disc space-y-0.5 pl-4 text-muted">
                  {erasureBanner.details.map((line) => (
                    <li key={line} className="break-all">
                      {line}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
          <CurrentWorkspace view={panel.current} />
        </Panel>
        {showProjectPage && currentProject && projectPageRenderer(currentProject)}
        {showHistorySearch && (
          <HistorySearchPanel
            currentProject={currentProject}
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
              setViewMode('workbench');
            }}
          />
        )}
        <div hidden={showProjectPage || showHistorySearch} className="flex min-w-0 flex-col gap-6">
          <FilesPanel
            files={files}
            editor={editor.editor}
            onAttach={next.attach}
            onSelectWorkspace={(workspaceId) => projects.selectWorkspace(workspaceId)}
          />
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
          <RunsPanel
            workspace={currentWorkspace}
            project={currentProject}
            buffers={editor}
            next={next}
            onRefused={() => void projects.refresh()}
            onReviewSession={setReviewSession}
            onSelectedTask={handleSelectedTask}
          />
          <TerminalPanel
            workspace={currentWorkspace}
            projectId={currentProject?.project.id}
            workspaces={currentProject?.workspaces}
          />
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
          />
          <VerificationPanel
            workspace={currentWorkspace}
            project={currentProject}
            taskId={selectedTaskId}
            editor={editor.editor}
          />
        </div>
        <QuickOpenDialog
          state={files.quick}
          files={files}
          editor={editor.editor}
          currentProjectId={currentProject?.project.id}
          onSwitchProject={(projectId) => void projects.switchProject(projectId)}
          onOpenFolder={() => void projects.openFolder()}
          onOpenFile={() => setViewMode('workbench')}
        />
        <QuitPanel {...editor} />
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

function CurrentWorkspace({ view }: { view: CurrentView }) {
  if (!view.shown) return <p className="mt-4 text-sm text-muted">{view.message}</p>;
  return (
    <div className="mt-4 flex flex-col gap-2 rounded-md bg-subtle px-3 py-2">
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
