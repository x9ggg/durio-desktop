// 项目页（票 144、145、148、149；规格 141 §1.4／§2.1／§2.5、Q3／Q4／Q6）：
// - 项目名编辑（调用宿主 `rename_project`）
// - 带来源文件与识别时间的只读识别摘要（明确注明「识别出的包管理器将作为 Agent 安装依赖的默认选择」）
// - 清单文件经 `FileWatch` 变更后通过 `watchCoalesce` 自动刷新
// - 监听状态（监听中 / 正在重新同步 / 不可用原因）
// - 验证命令分节入口（唯一 VerificationPanel 实例收敛于工作台右侧栏，项目页仅保留跳转入口）
// - 「工作目录」分节：列出全部未移除 Workspace（路径、可用性／TCC、Git 分支摘要、监听状态、按 Workspace 说明文件开关），
//   完整集成添加（票 145）、重复项目披露切换、不可用重新定位（Q3 预演＋确认）与软移除（票 149，Q6 活跃执行拒绝）
// - 「危险区」分节：展示 `storage_usage` 项目＋全局占用分解，与「彻底清除项目应用内数据」预演／确认／执行流
//   （明确删／不删范围、共享附件提示、应用内副本逐份勾选且默认全不勾、诚实披露外部副本／Time Machine／非安全擦除）
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { type ReactNode, useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  type AddWorkspace,
  type EraseProjectOutcome,
  type FileWatchEvent,
  type GitTreeStatus,
  type ProjectErasurePreview,
  type ProjectIdentification,
  type ProjectView,
  type ProjectWatchState,
  type ProjectWorkspaceView,
  type RelocateWorkspace,
  type RemoveWorkspace,
  type ResyncCause,
  type StorageUsage,
  type WorkspaceInstructionsView,
} from '@durio/protocol';
import type { Editor } from './editorView.ts';
import { workspaceRootLabels } from './fileTreeView.ts';
import { isInstructionWatchEvent, projectWorkspaceInstructions } from './instructionsManagementView.ts';
import {
  confirmProjectErasure,
  describeStorageUsage,
  initialProjectErasureState,
  projectCopyChoice,
  reduceProjectErasure,
} from './projectErasureView.ts';
import {
  applyFileWatchEventToResyncCauses,
  buildProjectIdentificationView,
  clearRecoveredFailedResyncCauses,
  clearSettledResyncCauses,
  createProjectIdentificationFeed,
  describeWatchStatus,
  type ProjectWatchStatus,
  resolveProjectWatchStatuses,
  submitProjectRename,
  type ViewTone,
  type WorkspaceIdentificationView,
  watchStatusesFromProjectWatch,
} from './projectIdentificationView.ts';
import './settings/settings.css';
import {
  Button,
  EmptyState,
  Icon,
  Notice,
  StatusDot,
  Switch,
  TONE_TO_DOT,
  Tag,
  TextField,
  type IconName,
  type NoticeTone,
} from './ui/index.ts';
import {
  describeInstructionsToggle,
  describeProjectWorkspace,
  describeWorkspaceGitSummary,
  describeWorkspaceWatchState,
  initialWorkspaceManagementState,
  reduceWorkspaceManagement,
  WORKSPACE_INSTRUCTIONS_CHANGED,
} from './workspaceManagementView.ts';

const TONE_TEXT: Record<ViewTone, string> = {
  ok: 'text-ok',
  err: 'text-err',
  active: 'text-active',
  muted: 'text-muted',
};
const TONE_TO_NOTICE: Record<ViewTone, NoticeTone> = {
  ok: 'ok',
  err: 'err',
  active: 'warn',
  muted: 'info',
};

function workspaceGitIcon(status: GitTreeStatus | undefined): IconName {
  if (status?.state !== 'ready') return 'circle-dashed';
  if (status.repository.operation !== null || status.changes.conflicts.length > 0) return 'merge';
  return status.repository.head.kind === 'detached' ? 'commit' : 'branch';
}

export type ProjectPageProps = {
  /** 当前展示的项目视图；无项目时展示明确空态。 */
  project: ProjectView | null | undefined;
  /** 可选：由外层工作台传入的汇总文件监听状态（完整保留 `watching` / `resyncing` / `partial` / `unavailable`）；未传任何外层监听状态时由项目页统一通过 `watch_project` 获取。 */
  watchStatus?: ProjectWatchStatus;
  /** 可选：由外层工作台传入的按 Workspace 文件监听状态（完整保留 `watching` / `resyncing` / `partial` / `unavailable`）。 */
  watchStatusesByWorkspace?: Record<string, ProjectWatchStatus>;
  /** @deprecated 兼容保留（票 167 已收敛双 VerificationPanel，唯一实例位于工作台右侧栏）。 */
  editor?: Editor;
  /** 可选：返回工作台主视图的顶栏按钮回调（票 167）。 */
  onBackToWorkbench?: () => void;
  /** 项目重命名成功后的回调，便于工作台同步侧栏名称与窗口标题。 */
  onProjectRenamed?: (updated: ProjectView) => void;
  /** 工作目录发生添加、重新定位、说明文件开关变更或移除后的回调，便于工作台刷新项目视图。 */
  onProjectChanged?: () => void | Promise<void>;
  /** 切换项目内当前选定工作目录的回调。 */
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  /** 重复目录归属其他活动项目时的切换回调。 */
  onSwitchProject?: (projectId: string) => void | Promise<void>;
  /** 重复目录归属已归档项目时的「恢复并切换」回调。 */
  onUnarchiveProject?: (projectId: string) => void | Promise<void>;
  /** 彻底清除项目应用内数据完成后的回调（宿主已切换或清空当前项目）。 */
  onProjectErased?: (outcome: Extract<EraseProjectOutcome, { outcome: 'erased' }>) => void | Promise<void>;
  /** 可选：跳转到工作台 Verification 面板的入口回调。 */
  onOpenVerification?: () => void;
  /** 可选：跳转到顶层全局「指令」面板的入口回调（票 155）。 */
  onOpenGlobalInstructions?: () => void;
  /** 可选：顶层全局指令保存后的修订号，用于自动刷新「说明文件与规则」摘要（票 155）。 */
  globalInstructionsRevision?: number;
  /** 可选：打开「克隆仓库…」对话框的入口回调（票 159）。 */
  onCloneRepository?: () => void;
  /** 可选：外部入口（如命令面板 `>`）请求触发当前项目的「添加工作目录…」流程（票 160）。 */
  addWorkspaceRequest?: { projectId: string; seq: number };
  /** 通知外层已消费该次 `addWorkspaceRequest`，避免切换视图重挂后重复弹出目录选择器。 */
  onAddWorkspaceRequestHandled?: (seq: number) => void;
  /** 可选：覆盖内置「工作目录」分节内容（便于测试或外层定制）。 */
  workspacesSection?: ReactNode;
  /** 可选：覆盖内置「危险区」分节内容（便于测试或外层定制）。 */
  dangerZoneSection?: ReactNode;
};

export function ProjectPage({
  project,
  watchStatus: externalWatchStatus,
  watchStatusesByWorkspace: externalWatchStatusesByWorkspace,
  onBackToWorkbench,
  onProjectRenamed,
  onProjectChanged,
  onSelectWorkspace,
  onSwitchProject,
  onUnarchiveProject,
  onProjectErased,
  onOpenVerification,
  onOpenGlobalInstructions,
  globalInstructionsRevision = 0,
  onCloneRepository,
  addWorkspaceRequest,
  onAddWorkspaceRequestHandled,
  workspacesSection,
  dangerZoneSection,
}: ProjectPageProps) {
  const projectId = project?.project.id;
  const projectName = project?.project.name ?? '';
  const workspacesKey = project
    ? project.workspaces.map((w) => `${w.workspace.id}:${w.workspace.rootPath}`).join('|')
    : '';
  const projectRef = useRef(project);
  projectRef.current = project;
  const mountedRef = useRef(true);
  const renameTokenRef = useRef(0);
  const prevExternalByWorkspaceRef = useRef<Record<string, ProjectWatchStatus> | undefined>(undefined);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const [identification, setIdentification] = useState<ProjectIdentification | null | undefined>(
    project ? undefined : null,
  );
  const [loadError, setLoadError] = useState<string>();
  const [standaloneWatchByWorkspace, setStandaloneWatchByWorkspace] = useState<Record<string, ProjectWatchStatus>>({});
  const [standaloneWatchError, setStandaloneWatchError] = useState<string>();
  const [resyncCauseByWorkspace, setResyncCauseByWorkspace] = useState<Record<string, ResyncCause>>({});
  const [editingName, setEditingName] = useState(false);
  const [nameDraft, setNameDraft] = useState(projectName);
  const [savingName, setSavingName] = useState(false);
  const [renameNotice, setRenameNotice] = useState<{ tone: ViewTone; text: string }>();
  const [storageRevision, setStorageRevision] = useState(0);

  useEffect(() => {
    renameTokenRef.current += 1;
    setEditingName(false);
    setSavingName(false);
    setRenameNotice(undefined);
    setNameDraft(projectRef.current?.project.name ?? '');
    setIdentification(projectId ? undefined : null);
    setLoadError(undefined);
    setStorageRevision(0);
    setStandaloneWatchByWorkspace({});
    setStandaloneWatchError(undefined);
    setResyncCauseByWorkspace({});
    prevExternalByWorkspaceRef.current = undefined;
  }, [projectId]);

  useEffect(() => {
    if (!editingName) setNameDraft(projectName);
  }, [editingName, projectName]);

  // 若外层按目录监听状态明确从 unavailable 恢复为 watching，则清除该目录本地残留的 failed 覆盖。
  useEffect(() => {
    const prev = prevExternalByWorkspaceRef.current;
    prevExternalByWorkspaceRef.current = externalWatchStatusesByWorkspace;
    if (!prev || !externalWatchStatusesByWorkspace) return;
    const recovered: string[] = [];
    for (const [id, status] of Object.entries(externalWatchStatusesByWorkspace)) {
      if (prev[id]?.kind === 'unavailable' && status.kind === 'watching') {
        recovered.push(id);
      }
    }
    if (recovered.length > 0) {
      setResyncCauseByWorkspace((current) => clearRecoveredFailedResyncCauses(current, recovered));
    }
  }, [externalWatchStatusesByWorkspace]);

  const onIdentifySuccess = useCallback((value: ProjectIdentification) => {
    setIdentification(value);
    setLoadError(undefined);
  }, []);

  const onIdentifyError = useCallback((error: unknown) => {
    setLoadError(`项目识别失败：${String(error)}`);
  }, []);

  const onRefreshSettled = useCallback(() => {
    setResyncCauseByWorkspace(clearSettledResyncCauses);
  }, []);

  const feed = useMemo(() => {
    const current = projectRef.current;
    if (!projectId || !current) return undefined;
    void workspacesKey;
    return createProjectIdentificationFeed({
      project: current,
      identify: (id) => invoke<ProjectIdentification>('identify_project', { projectId: id }),
      onUpdate: onIdentifySuccess,
      onError: onIdentifyError,
      onRefreshSettled,
    });
  }, [projectId, workspacesKey, onIdentifySuccess, onIdentifyError, onRefreshSettled]);

  const hasExternalWatch = externalWatchStatus !== undefined || externalWatchStatusesByWorkspace !== undefined;
  useEffect(() => {
    if (!feed || !projectId) {
      setIdentification(null);
      setLoadError(undefined);
      return;
    }
    let active = true;
    feed.refresh();

    if (!hasExternalWatch) {
      // 统一经 `watch_project` 监听项目全部可用工作目录，绝不再调用单根 `watch_workspace` 卸载兄弟监听器。
      void invoke<ProjectWatchState>('watch_project', { projectId }).then(
        (projectWatch) => {
          if (!active) return;
          const projected = watchStatusesFromProjectWatch(projectWatch);
          setStandaloneWatchByWorkspace(projected.byWorkspace);
          setStandaloneWatchError(undefined);
          const recovered = Object.entries(projected.byWorkspace)
            .filter(([, entry]) => entry.kind === 'watching')
            .map(([id]) => id);
          if (recovered.length > 0) {
            setResyncCauseByWorkspace((prev) => clearRecoveredFailedResyncCauses(prev, recovered));
          }
        },
        (error: unknown) => {
          if (!active) return;
          setStandaloneWatchByWorkspace({});
          setStandaloneWatchError(String(error));
        },
      );
    }

    const subscription = listen<FileWatchEvent>(EVENT_FILE_WATCH, ({ payload }) => {
      if (!active) return;
      setResyncCauseByWorkspace((prev) => applyFileWatchEventToResyncCauses(prev, projectRef.current, payload));
      feed.fileEvent(payload);
    });

    return () => {
      active = false;
      feed.cancel();
      void subscription.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [feed, projectId, hasExternalWatch]);

  // 唯一事实来源：先合并每目录监听状态，再由此聚合页面顶部横幅状态，确保顶部横幅与各目录行永不矛盾。
  const resolvedWatch = useMemo(() => {
    const workspaceIds = project?.workspaces.map((w) => w.workspace.id) ?? [];
    const baseByWorkspace = hasExternalWatch
      ? externalWatchStatusesByWorkspace
      : standaloneWatchError !== undefined
        ? undefined
        : standaloneWatchByWorkspace;
    const fallbackStatus: ProjectWatchStatus | undefined = hasExternalWatch
      ? externalWatchStatus
      : standaloneWatchError !== undefined
        ? { kind: 'unavailable', detail: standaloneWatchError }
        : undefined;
    return resolveProjectWatchStatuses({
      workspaceIds,
      baseByWorkspace,
      fallbackStatus,
      resyncCauseByWorkspace,
    });
  }, [
    project?.workspaces,
    hasExternalWatch,
    externalWatchStatus,
    externalWatchStatusesByWorkspace,
    standaloneWatchByWorkspace,
    standaloneWatchError,
    resyncCauseByWorkspace,
  ]);

  const handleWorkspacesMutated = useCallback(async () => {
    setStorageRevision((n) => n + 1);
    feed?.refresh();
    await onProjectChanged?.();
  }, [feed, onProjectChanged]);

  const handleRenameSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!project || savingName) return;
    const submittedProjectId = project.project.id;
    const token = ++renameTokenRef.current;
    setSavingName(true);
    setRenameNotice(undefined);
    const result = await submitProjectRename(
      (id, name) => invoke<ProjectView>('rename_project', { projectId: id, name }),
      submittedProjectId,
      nameDraft,
    );
    if (!mountedRef.current) return;
    const stillCurrent = renameTokenRef.current === token && projectRef.current?.project.id === submittedProjectId;
    if (!result.ok) {
      if (stillCurrent) {
        setSavingName(false);
        setRenameNotice({ tone: 'err', text: result.error });
      }
      return;
    }
    onProjectRenamed?.(result.project);
    if (!stillCurrent) return;
    setSavingName(false);
    setEditingName(false);
    setNameDraft(result.project.project.name);
    setRenameNotice({ tone: 'ok', text: `已将项目重命名为「${result.project.project.name}」。` });
    feed?.refresh();
  };

  if (!project) {
    return (
      <section aria-label="项目页" className="du-page">
        <div className="du-sset-card">
          <EmptyState
            icon="folder"
            title="尚未选择项目"
            description="打开一个文件夹后可在此查看项目识别、说明文件与规则、工作目录及存储管理。"
            action={
              onBackToWorkbench ? (
                <Button variant="primary" size="sm" icon="arrow-left" onClick={onBackToWorkbench}>
                  返回工作台
                </Button>
              ) : undefined
            }
          />
        </div>
      </section>
    );
  }

  const view = buildProjectIdentificationView(identification);
  const watchBadge = describeWatchStatus(resolvedWatch.status);

  return (
    <section aria-label="项目页" className="du-page">
      {/* .du-page 顶栏：返回工作台 + 项目名编辑 + 重新识别 */}
      <header className="du-page-h">
        <div className="du-page-ht">
          {onBackToWorkbench && (
            <div className="mb-2">
              <Button variant="ghost" size="sm" icon="arrow-left" onClick={onBackToWorkbench}>
                返回工作台
              </Button>
            </div>
          )}
          {editingName ? (
            <form className="flex flex-wrap items-center gap-2" onSubmit={(e) => void handleRenameSubmit(e)}>
              <TextField
                aria-label="项目名称"
                value={nameDraft}
                onChange={setNameDraft}
                disabled={savingName}
                className="min-w-48 flex-1"
              />
              <Button type="submit" variant="primary" size="sm" disabled={savingName}>
                {savingName ? '正在保存…' : '保存名称'}
              </Button>
              <Button
                size="sm"
                disabled={savingName}
                onClick={() => {
                  setEditingName(false);
                  setNameDraft(project.project.name);
                  setRenameNotice(undefined);
                }}
              >
                取消
              </Button>
            </form>
          ) : (
            <div className="flex flex-wrap items-center gap-2.5">
              <h1 className="du-settings-t">{project.project.name}</h1>
              <Tag tone="outline">{project.workspaces.length} 个工作目录</Tag>
            </div>
          )}
          <div className="du-settings-sub">
            <StatusDot state={TONE_TO_DOT[watchBadge.tone]} label={`文件监听 · ${watchBadge.label}`} />
            <span>·</span>
            <span>{watchBadge.detail}</span>
          </div>
        </div>
        {!editingName && (
          <div className="flex flex-wrap items-center gap-2">
            <Button size="sm" icon="pencil" onClick={() => setEditingName(true)}>
              重命名
            </Button>
            <Button size="sm" icon="refresh" onClick={() => feed?.refresh()}>
              重新识别
            </Button>
          </div>
        )}
      </header>

      {renameNotice && <Notice tone={TONE_TO_NOTICE[renameNotice.tone]}>{renameNotice.text}</Notice>}

      {/* 项目识别摘要 */}
      <section aria-label="项目识别摘要" className="du-sset-card p-5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 className="text-[15px] font-semibold text-primary">项目识别</h2>
          {view.identifiedAtText && <span className="text-xs text-muted">最近识别：{view.identifiedAtText}</span>}
        </div>
        <p className="mt-1 text-xs text-muted">{view.readOnlyNote}</p>
        <div className="mt-3">
          <Notice tone="info">{view.packageManagerNote}</Notice>
        </div>
        <p role="alert" className="mt-2 text-xs break-all text-err empty:hidden">
          {loadError}
        </p>
        {view.emptyMessage && <p className="mt-3 text-sm text-muted">{view.emptyMessage}</p>}
        <div className="mt-3 flex flex-col gap-4">
          {view.workspaces.map((ws) => (
            <WorkspaceIdentificationCard key={ws.workspaceId} workspace={ws} />
          ))}
        </div>
      </section>

      {/* 验证命令分节入口（票 167 收敛双 VerificationPanel：唯一实例位于工作台右侧栏） */}
      <section aria-label="验证命令" data-section="verification" className="du-sset-card p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[15px] font-semibold text-primary">验证命令</h2>
            <p className="mt-1 text-xs text-muted">
              与工作台右侧栏唯一 Verification 面板共用同一份发现与调整结果，包管理器判断同源，避免重复监听与作用域漂移。
            </p>
          </div>
          {onOpenVerification && (
            <Button variant="primary" size="sm" icon="check" onClick={onOpenVerification}>
              打开 Verification 面板
            </Button>
          )}
        </div>
        <p className="mt-3 rounded-md bg-subtle px-3 py-2 text-xs text-muted">
          点击「打开 Verification
          面板」将直接切回工作台并展开右侧栏「验证」标签页，查看与调整当前任务的验证计划、命令及证据。
        </p>
      </section>

      {/* 说明文件与规则管理分节（票 155）：全局指令直达、Workspace 总开关、根说明文件优先级与按文件启停、按需说明文件及票 156 规则子区 */}
      <section aria-label="说明文件与规则" data-section="instructions" className="du-sset-card p-5">
        <ProjectInstructionsSection
          key={project.project.id}
          project={project}
          globalInstructionsRevision={globalInstructionsRevision}
          onOpenGlobalInstructions={onOpenGlobalInstructions}
          onWorkspaceMasterChanged={handleWorkspacesMutated}
        />
      </section>

      {/* 工作目录分节（票 145、148、149）：添加／重复归属切换／重定位（Q3）／说明文件开关／移除（Q6） */}
      <section aria-label="工作目录" data-section="workspaces" className="du-sset-card p-5">
        {workspacesSection ? (
          <>
            <h2 className="text-[15px] font-semibold text-primary">工作目录</h2>
            {workspacesSection}
          </>
        ) : (
          <ProjectWorkspacesSection
            key={project.project.id}
            project={project}
            watchStatusesByWorkspace={resolvedWatch.byWorkspace}
            onWorkspacesMutated={handleWorkspacesMutated}
            onSelectWorkspace={onSelectWorkspace}
            onSwitchProject={onSwitchProject}
            onUnarchiveProject={onUnarchiveProject}
            onCloneRepository={onCloneRepository}
            addWorkspaceRequest={addWorkspaceRequest}
            onAddWorkspaceRequestHandled={onAddWorkspaceRequestHandled}
          />
        )}
      </section>

      {/* 危险区分节（票 149、Q4／Q6）：存储占用分解与彻底清除项目应用内数据 */}
      <section aria-label="危险区" data-section="danger-zone" className="du-sset-card p-5">
        {dangerZoneSection ? (
          <>
            <h2 className="text-[15px] font-semibold text-primary">危险区</h2>
            {dangerZoneSection}
          </>
        ) : (
          <ProjectDangerZoneSection
            key={project.project.id}
            project={project}
            refreshRevision={storageRevision}
            onProjectErased={onProjectErased}
          />
        )}
      </section>
    </section>
  );
}

type GitSummaryMap = Record<string, { status?: GitTreeStatus; error?: string }>;

function ProjectWorkspacesSection({
  project,
  watchStatusesByWorkspace,
  onWorkspacesMutated,
  onSelectWorkspace,
  onSwitchProject,
  onUnarchiveProject,
  onCloneRepository,
  addWorkspaceRequest,
  onAddWorkspaceRequestHandled,
}: {
  project: ProjectView;
  watchStatusesByWorkspace: Record<string, ProjectWatchStatus>;
  onWorkspacesMutated: () => Promise<void>;
  onSelectWorkspace?: (workspaceId: string) => void | Promise<boolean> | Promise<void>;
  onSwitchProject?: (projectId: string) => void | Promise<void>;
  onUnarchiveProject?: (projectId: string) => void | Promise<void>;
  onCloneRepository?: () => void;
  addWorkspaceRequest?: { projectId: string; seq: number };
  onAddWorkspaceRequestHandled?: (seq: number) => void;
}) {
  const projectId = project.project.id;
  const externalWorkspacesKey = [
    project.project.activeWorkspaceId ?? '',
    ...project.workspaces.map((w) => `${w.workspace.id}:${w.workspace.rootPath}:${w.directory.state}`),
  ].join('|');
  const [state, dispatch] = useReducer(reduceWorkspaceManagement, undefined, () => initialWorkspaceManagementState());
  const [loading, setLoading] = useState(true);
  const [listError, setListError] = useState<string>();
  const [gitByWorkspace, setGitByWorkspace] = useState<GitSummaryMap>({});
  const mountedRef = useRef(true);
  const loadEpochRef = useRef(0);
  const actionEpochRef = useRef(0);
  const skipNextSyncRef = useRef(false);
  const sectionRef = useRef<HTMLDivElement>(null);
  const handledAddSeqRef = useRef(0);
  const handleAddWorkspaceRef = useRef<() => Promise<void>>(async () => {});

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const refreshWorkspaces = useCallback(async () => {
    const epoch = ++loadEpochRef.current;
    setLoading(true);
    setListError(undefined);
    try {
      const items = await invoke<ProjectWorkspaceView[]>('list_project_workspaces', { projectId });
      if (!mountedRef.current || loadEpochRef.current !== epoch) return;
      dispatch({ type: 'setWorkspaces', workspaces: items });
      setLoading(false);

      // 并行读取每个可用 Workspace 的 Git 分支摘要（单目录失败不影响其他目录）。
      const availableItems = items.filter((item) => item.directory.state === 'available');
      const gitEntries = await Promise.all(
        availableItems.map(async (item) => {
          try {
            const status = await invoke<GitTreeStatus>('git_tree_status', { workspaceId: item.workspace.id });
            return [item.workspace.id, { status }] as const;
          } catch (error: unknown) {
            return [item.workspace.id, { error: String(error) }] as const;
          }
        }),
      );
      if (!mountedRef.current || loadEpochRef.current !== epoch) return;
      const nextGit: GitSummaryMap = {};
      for (const [id, entry] of gitEntries) {
        nextGit[id] = entry;
      }
      setGitByWorkspace(nextGit);
    } catch (error: unknown) {
      if (!mountedRef.current || loadEpochRef.current !== epoch) return;
      setLoading(false);
      setListError(`无法读取工作目录列表：${String(error)}`);
    }
  }, [projectId]);

  useEffect(() => {
    void externalWorkspacesKey;
    void refreshWorkspaces();
  }, [refreshWorkspaces, externalWorkspacesKey]);

  useEffect(() => {
    const onInstructionsChanged = () => {
      if (skipNextSyncRef.current) {
        skipNextSyncRef.current = false;
        return;
      }
      void refreshWorkspaces();
    };
    window.addEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onInstructionsChanged);
    return () => {
      window.removeEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onInstructionsChanged);
    };
  }, [refreshWorkspaces]);

  const busyAny = state.busy !== 'idle';

  const handleSelectWorkspace = async (workspaceId: string, workspaceName: string) => {
    if (busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginSelectWorkspace', workspaceId });
    try {
      if (onSelectWorkspace) {
        const result = await onSelectWorkspace(workspaceId);
        if (!mountedRef.current || actionEpochRef.current !== token) return;
        if (result === false) {
          dispatch({ type: 'failSelectWorkspace', error: '请检查工作目录状态后重试' });
          return;
        }
      } else {
        await invoke<ProjectView>('select_workspace', { workspaceId });
        if (!mountedRef.current || actionEpochRef.current !== token) return;
      }
      dispatch({ type: 'finishSelectWorkspace', workspaceId, workspaceName });
      await refreshWorkspaces();
      if (!onSelectWorkspace) {
        await onWorkspacesMutated();
      }
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failSelectWorkspace', error });
    }
  };

  const handleAddWorkspace = async () => {
    if (busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginAdd' });
    try {
      const outcome = await invoke<AddWorkspace>('add_workspace', { projectId });
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'finishAdd', outcome });
      if (outcome.outcome === 'added' || outcome.outcome === 'alreadyInProject') {
        await refreshWorkspaces();
        await onWorkspacesMutated();
      }
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failAdd', error });
    }
  };
  handleAddWorkspaceRef.current = handleAddWorkspace;

  useEffect(() => {
    if (!addWorkspaceRequest || addWorkspaceRequest.projectId !== projectId) return;
    if (handledAddSeqRef.current === addWorkspaceRequest.seq) return;
    handledAddSeqRef.current = addWorkspaceRequest.seq;
    onAddWorkspaceRequestHandled?.(addWorkspaceRequest.seq);
    sectionRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    void handleAddWorkspaceRef.current();
  }, [addWorkspaceRequest, onAddWorkspaceRequestHandled, projectId]);

  const handleRelocatePreview = async (workspaceId: string) => {
    if (busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginRelocatePreview' });
    try {
      const outcome = await invoke<RelocateWorkspace>('relocate_workspace', { workspaceId, confirm: null });
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'finishRelocatePreview', outcome });
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failRelocate', error });
    }
  };

  const handleRelocateConfirm = async () => {
    const dialog = state.relocateDialog;
    if (!dialog || busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginRelocateConfirm' });
    try {
      const outcome = await invoke<RelocateWorkspace>('relocate_workspace', {
        workspaceId: dialog.workspaceId,
        confirm: dialog.confirmation,
      });
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'finishRelocateConfirm', outcome });
      if (outcome.outcome === 'relocated') {
        await refreshWorkspaces();
        await onWorkspacesMutated();
      }
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failRelocate', error });
    }
  };

  const handleToggleInstructions = async (workspaceId: string, enabled: boolean) => {
    if (busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginToggleInstructions', workspaceId });
    try {
      const updated = await invoke<ProjectWorkspaceView>('set_workspace_instructions_enabled', {
        workspaceId,
        enabled,
      });
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'finishToggleInstructions', updated });
      skipNextSyncRef.current = true;
      window.dispatchEvent(new Event(WORKSPACE_INSTRUCTIONS_CHANGED));
      await onWorkspacesMutated();
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failToggleInstructions', error });
    }
  };

  const handleRemoveConfirm = async () => {
    const dialog = state.removeDialog;
    if (!dialog || busyAny) return;
    const token = ++actionEpochRef.current;
    dispatch({ type: 'beginRemove' });
    try {
      const outcome = await invoke<RemoveWorkspace>('remove_workspace', { workspaceId: dialog.workspaceId });
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'finishRemove', outcome });
      if (outcome.outcome === 'removed') {
        await refreshWorkspaces();
        await onWorkspacesMutated();
      }
    } catch (error: unknown) {
      if (!mountedRef.current || actionEpochRef.current !== token) return;
      dispatch({ type: 'failRemove', error });
    }
  };

  return (
    <div ref={sectionRef} className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-[15px] font-semibold text-primary">工作目录</h3>
          <p className="mt-0.5 text-xs text-muted">
            管理本项目下的全部活动工作目录；移除工作目录会保留历史记录且绝不触碰磁盘文件。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary" size="sm" icon="plus" disabled={busyAny} onClick={() => void handleAddWorkspace()}>
            {state.busy === 'adding' ? '正在选择目录…' : '添加工作目录'}
          </Button>
          {onCloneRepository && (
            <Button size="sm" icon="copy" disabled={busyAny} onClick={onCloneRepository}>
              克隆仓库…
            </Button>
          )}
          <Button size="sm" icon="refresh" disabled={loading} onClick={() => void refreshWorkspaces()}>
            刷新列表
          </Button>
        </div>
      </div>

      {listError && (
        <p role="alert" className="text-xs break-all text-err">
          {listError}
        </p>
      )}
      {state.notice && (
        <p role="status" className={`text-xs break-all ${TONE_TEXT[state.notice.tone]}`}>
          {state.notice.text}
        </p>
      )}
      {state.removeWarnings && state.removeWarnings.length > 0 && (
        <div role="status" className="rounded-md border border-line bg-subtle px-3 py-2 text-xs text-active">
          <p className="font-medium">移除后目录清理提示</p>
          <ul className="mt-1 list-disc pl-4">
            {state.removeWarnings.map((warning) => (
              <li key={warning} className="break-all">
                {warning}
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* 目录已归属其他项目的披露卡片（票 145） */}
      {state.duplicateOwner && (
        <div role="alert" className="rounded-lg border border-line bg-subtle p-3 text-xs">
          <p className="font-medium text-primary">{state.duplicateOwner.title}</p>
          <p className="mt-1 text-body">{state.duplicateOwner.description}</p>
          <div className="mt-2 flex flex-wrap gap-2">
            {state.duplicateOwner.actionKind === 'switchProject' && onSwitchProject && (
              <Button
                size="sm"
                onClick={() => {
                  const id = state.duplicateOwner?.ownerProjectId;
                  dispatch({ type: 'dismissDuplicateOwner' });
                  if (id) void onSwitchProject(id);
                }}
              >
                {state.duplicateOwner.actionLabel}
              </Button>
            )}
            {state.duplicateOwner.actionKind === 'unarchiveAndSwitch' && onUnarchiveProject && (
              <Button
                size="sm"
                onClick={() => {
                  const id = state.duplicateOwner?.ownerProjectId;
                  dispatch({ type: 'dismissDuplicateOwner' });
                  if (id) void onUnarchiveProject(id);
                }}
              >
                {state.duplicateOwner.actionLabel}
              </Button>
            )}
            <Button size="sm" onClick={() => dispatch({ type: 'dismissDuplicateOwner' })}>
              关闭提示
            </Button>
          </div>
        </div>
      )}

      {/* 活跃执行拒绝移除对话框（票 149、Q6） */}
      {state.removeBlockers && (
        <div
          role="alertdialog"
          aria-label={`无法移除工作目录「${state.removeBlockers.workspaceName}」`}
          className="rounded-lg border border-err/50 bg-subtle p-4 text-xs"
        >
          <p className="font-medium text-err">
            无法移除工作目录「{state.removeBlockers.workspaceName}」：存在 {state.removeBlockers.blockers.length}{' '}
            项活跃执行资源
          </p>
          <p className="mt-1 text-muted">请先停止或收束以下资源后再重新尝试移除，当前未做任何修改：</p>
          <ul className="mt-2 list-disc space-y-1 pl-4 text-primary">
            {state.removeBlockers.blockers.map((blocker) => (
              <li key={blocker.key} className="break-all">
                {blocker.summaryLine}
              </li>
            ))}
          </ul>
          <div className="mt-3">
            <Button size="sm" onClick={() => dispatch({ type: 'dismissRemoveBlockers' })}>
              知道了
            </Button>
          </div>
        </div>
      )}

      {/* 重新定位确认对话框（票 145、Q3） */}
      {state.relocateDialog && (
        <div
          role="dialog"
          aria-label={`确认重新定位工作目录「${state.relocateDialog.workspaceName}」`}
          className="rounded-lg border border-line bg-base p-4 text-xs"
        >
          <p className="font-medium text-primary">确认重新定位工作目录「{state.relocateDialog.workspaceName}」</p>
          <dl className="mt-2 grid grid-cols-[5.5rem_1fr] gap-x-2 gap-y-1">
            <dt className="text-muted">原路径</dt>
            <dd className="font-mono break-all text-body">{state.relocateDialog.oldPath}</dd>
            <dt className="text-muted">新路径</dt>
            <dd className="font-mono break-all text-primary">{state.relocateDialog.newPath}</dd>
            <dt className="text-muted">目录身份</dt>
            <dd className="font-medium text-primary">{state.relocateDialog.identityBadge}</dd>
          </dl>
          <p className="mt-2 text-muted">{state.relocateDialog.continuityNote}</p>
          <p className="mt-1 text-body">{state.relocateDialog.restoreSemanticsNote}</p>
          <div className="mt-3 flex gap-2">
            <Button
              variant="primary"
              size="sm"
              disabled={state.relocateDialog.confirming}
              onClick={() => void handleRelocateConfirm()}
            >
              {state.relocateDialog.confirming ? '正在重新定位…' : state.relocateDialog.confirmLabel}
            </Button>
            <Button
              size="sm"
              disabled={state.relocateDialog.confirming}
              onClick={() => dispatch({ type: 'cancelRelocateDialog' })}
            >
              {state.relocateDialog.cancelLabel}
            </Button>
          </div>
        </div>
      )}

      {/* 移除工作目录确认对话框（票 149） */}
      {state.removeDialog && (
        <div
          role="dialog"
          aria-label={state.removeDialog.title}
          className="rounded-lg border border-line bg-base p-4 text-xs"
        >
          <p className="font-medium text-primary">{state.removeDialog.title}</p>
          <p className="mt-1 font-mono break-all text-muted">{state.removeDialog.rootPath}</p>
          <div className="mt-2 space-y-2">
            <div>
              <p className="font-medium text-primary">将清理以下内容：</p>
              <ul className="mt-1 list-disc space-y-0.5 pl-4 text-body">
                {state.removeDialog.deleteScope.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
            <div>
              <p className="font-medium text-primary">以下内容保持完整：</p>
              <ul className="mt-1 list-disc space-y-0.5 pl-4 text-muted">
                {state.removeDialog.preserveScope.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          </div>
          <div className="mt-3 flex gap-2">
            <Button
              variant="danger"
              size="sm"
              disabled={state.removeDialog.removing}
              onClick={() => void handleRemoveConfirm()}
            >
              {state.removeDialog.removing ? '正在移除…' : state.removeDialog.confirmLabel}
            </Button>
            <Button
              size="sm"
              disabled={state.removeDialog.removing}
              onClick={() => dispatch({ type: 'cancelRemoveDialog' })}
            >
              {state.removeDialog.cancelLabel}
            </Button>
          </div>
        </div>
      )}

      {/* 工作目录列表 */}
      {loading && state.workspaces.length === 0 ? (
        <p className="text-xs text-muted">正在读取项目工作目录…</p>
      ) : state.workspaces.length === 0 ? (
        <p className="text-xs text-muted">当前项目尚未登记活动的工作目录。你可以点击「添加工作目录」重新加入文件夹。</p>
      ) : (
        <ul className="flex flex-col gap-3 text-xs">
          {state.workspaces.map((item) => {
            const row = describeProjectWorkspace(item);
            const available = item.directory.state === 'available';
            const gitEntry = gitByWorkspace[row.id];
            const gitSummary = describeWorkspaceGitSummary(available, gitEntry?.status, gitEntry?.error);
            const watchBadge = describeWorkspaceWatchState(available, watchStatusesByWorkspace[row.id]);
            const instructions = describeInstructionsToggle(row.instructionsDisabled);
            const selectingThis = state.busy === 'selectingWorkspace' && state.selectingWorkspaceId === row.id;
            const togglingThis = state.busy === 'togglingInstructions' && state.togglingWorkspaceId === row.id;

            return (
              <li key={row.id} className="rounded-lg border border-line bg-subtle p-3.5">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <StatusDot state={TONE_TO_DOT[row.status.tone]} label={row.status.label} showLabel={false} />
                    <span className="text-sm font-medium text-primary">{row.name}</span>
                    {row.active ? (
                      <Tag tone="brand">当前选定</Tag>
                    ) : (
                      <Button size="sm" disabled={busyAny} onClick={() => void handleSelectWorkspace(row.id, row.name)}>
                        {selectingThis ? '切换中…' : '设为当前目录'}
                      </Button>
                    )}
                    <span className={`font-medium ${TONE_TEXT[row.status.tone]}`}>{row.status.label}</span>
                    {row.relocationBadge && (
                      <Tag
                        tone="outline"
                        title={row.relocationBadge.detail}
                        className={TONE_TEXT[row.relocationBadge.tone]}
                      >
                        {row.relocationBadge.label}
                      </Tag>
                    )}
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    {row.canRelocate && (
                      <Button size="sm" disabled={busyAny} onClick={() => void handleRelocatePreview(row.id)}>
                        重新定位…
                      </Button>
                    )}
                    <Button
                      variant="danger"
                      size="sm"
                      disabled={busyAny}
                      onClick={() => dispatch({ type: 'openRemoveConfirm', workspace: item })}
                    >
                      移除…
                    </Button>
                  </div>
                </div>

                <p className="mt-1 font-mono break-all text-muted">{row.rootPath}</p>
                {row.status.detail && <p className="mt-1 text-muted">{row.status.detail}</p>}
                {row.relocationBadge && <p className="mt-1 text-muted">{row.relocationBadge.detail}</p>}

                <div className="mt-2 grid grid-cols-1 gap-2 rounded-md bg-raised px-3 py-2 sm:grid-cols-2">
                  <div className="flex items-center gap-1.5">
                    <Icon name={workspaceGitIcon(gitEntry?.status)} size={13} className="shrink-0 text-muted" />
                    <span className="text-muted">Git 状态：</span>
                    <span className="font-mono text-primary">{gitSummary}</span>
                  </div>
                  <div className="flex flex-col gap-0.5">
                    <div className="flex items-center gap-1.5">
                      <StatusDot state={TONE_TO_DOT[watchBadge.tone]} label={watchBadge.label} showLabel={false} />
                      <span className="text-muted">文件监听：</span>
                      <span className={`font-medium ${TONE_TEXT[watchBadge.tone]}`}>{watchBadge.label}</span>
                    </div>
                    {(watchBadge.tone === 'err' || watchBadge.tone === 'active') && (
                      <span className="text-muted">{watchBadge.detail}</span>
                    )}
                  </div>
                </div>

                {/* 按 Workspace 持久化说明文件开关（票 148／149） */}
                <div className="mt-2.5 flex items-start gap-2.5">
                  <Switch
                    id={`workspace-instructions-switch-${row.id}`}
                    label={`${row.name} ${instructions.label}`}
                    checked={instructions.enabled}
                    disabled={busyAny}
                    onChange={(enabled) => void handleToggleInstructions(row.id, enabled)}
                    className="mt-0.5"
                  />
                  <label htmlFor={`workspace-instructions-switch-${row.id}`} className="flex cursor-pointer flex-col">
                    <span className="font-medium text-primary">
                      {instructions.label}
                      {togglingThis ? '（保存中…）' : ''}
                    </span>
                    <span className="text-muted">{instructions.detail}</span>
                  </label>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

function ProjectDangerZoneSection({
  project,
  refreshRevision,
  onProjectErased,
}: {
  project: ProjectView;
  refreshRevision: number;
  onProjectErased?: (outcome: Extract<EraseProjectOutcome, { outcome: 'erased' }>) => void | Promise<void>;
}) {
  const projectId = project.project.id;
  const [state, dispatch] = useReducer(reduceProjectErasure, projectId, initialProjectErasureState);
  const mountedRef = useRef(true);
  const usageEpochRef = useRef(0);
  const previewEpochRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    usageEpochRef.current += 1;
    previewEpochRef.current += 1;
    dispatch({ type: 'attach', projectId });
  }, [projectId]);

  const loadStorageUsage = useCallback(async () => {
    const epoch = ++usageEpochRef.current;
    dispatch({ type: 'beginUsage' });
    try {
      const usage = await invoke<StorageUsage>('storage_usage', { projectId });
      if (!mountedRef.current || usageEpochRef.current !== epoch) return;
      dispatch({ type: 'finishUsage', usage });
    } catch (error: unknown) {
      if (!mountedRef.current || usageEpochRef.current !== epoch) return;
      dispatch({ type: 'failUsage', error });
    }
  }, [projectId]);

  useEffect(() => {
    void refreshRevision;
    void loadStorageUsage();
  }, [loadStorageUsage, refreshRevision]);

  const handleOpenPreview = async () => {
    if (state.loadingPreview || state.erasing) return;
    const epoch = ++previewEpochRef.current;
    dispatch({ type: 'beginPreview' });
    try {
      const preview = await invoke<ProjectErasurePreview>('preview_project_erasure', { projectId });
      if (!mountedRef.current || previewEpochRef.current !== epoch) return;
      dispatch({ type: 'finishPreview', preview });
    } catch (error: unknown) {
      if (!mountedRef.current || previewEpochRef.current !== epoch) return;
      dispatch({ type: 'failPreview', error });
    }
  };

  const handleConfirmErase = async () => {
    const preview = state.preview;
    if (!preview || state.erasing) return;
    const epoch = ++previewEpochRef.current;
    dispatch({ type: 'beginErase' });
    try {
      const copies = projectCopyChoice(preview, state.tickedCopies);
      const outcome = await invoke<EraseProjectOutcome>('erase_project', { projectId, copies });
      if (!mountedRef.current || previewEpochRef.current !== epoch) return;
      dispatch({ type: 'finishErase', outcome });
      if (outcome.outcome === 'erased') {
        await onProjectErased?.(outcome);
      }
    } catch (error: unknown) {
      if (!mountedRef.current || previewEpochRef.current !== epoch) return;
      dispatch({ type: 'failErase', error });
    }
  };

  const usageView = useMemo(() => (state.usage ? describeStorageUsage(state.usage) : undefined), [state.usage]);
  const dialog = useMemo(() => (state.preview ? confirmProjectErasure(state.preview) : undefined), [state.preview]);
  const displayedBlockers = state.refusalBlockers.length > 0 ? state.refusalBlockers : (dialog?.blockers ?? []);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-[15px] font-semibold text-primary">危险区</h3>
          <p className="mt-0.5 text-xs text-muted">
            查看本项目与应用数据区的存储占用，或在确认边界后彻底清除本项目在 durio 内的全部应用数据。
          </p>
        </div>
        <Button
          size="sm"
          icon="refresh"
          disabled={state.loadingUsage || state.erasing}
          onClick={() => void loadStorageUsage()}
        >
          {state.loadingUsage ? '正在统计…' : '刷新占用'}
        </Button>
      </div>

      {/* 存储占用统计（票 149 AC2） */}
      {state.usageError && (
        <p role="alert" className="text-xs break-all text-err">
          {state.usageError}
        </p>
      )}
      {usageView ? (
        <div className="grid grid-cols-1 gap-3 text-xs lg:grid-cols-2">
          <div className="rounded-lg border border-line bg-subtle p-3.5">
            <p className="font-medium text-primary">本项目存储占用（{usageView.projectName}）</p>
            <dl className="mt-2 flex flex-col gap-2">
              {usageView.projectRows.map((row) => (
                <div key={row.label} className="flex flex-col gap-0.5">
                  <div className="flex items-baseline justify-between gap-2">
                    <dt className="text-body">{row.label}</dt>
                    <dd className="shrink-0 font-mono font-medium text-primary">{row.value}</dd>
                  </div>
                  <p className="text-[11px] text-muted">{row.detail}</p>
                </div>
              ))}
            </dl>
          </div>
          <div className="rounded-lg border border-line bg-subtle p-3.5">
            <p className="font-medium text-primary">应用数据区全局占用</p>
            <dl className="mt-2 flex flex-col gap-2">
              {usageView.globalRows.map((row) => (
                <div key={row.label} className="flex flex-col gap-0.5">
                  <div className="flex items-baseline justify-between gap-2">
                    <dt className="text-body">{row.label}</dt>
                    <dd className="shrink-0 font-mono font-medium text-primary">{row.value}</dd>
                  </div>
                  <p className="font-mono text-[11px] break-all text-muted">{row.detail}</p>
                </div>
              ))}
            </dl>
          </div>
          {usageView.warnings.length > 0 && (
            <div className="rounded-md border border-line bg-subtle p-3 text-active lg:col-span-2">
              <p className="font-medium">统计告警</p>
              <ul className="mt-1 list-disc pl-4">
                {usageView.warnings.map((w) => (
                  <li key={w} className="break-all">
                    {w}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      ) : (
        !state.usageError && <p className="text-xs text-muted">正在统计本项目与应用数据区存储占用…</p>
      )}

      {/* 彻底清除项目应用内数据入口（票 149 AC3／AC4） */}
      <div className="rounded-lg border border-err/40 bg-subtle p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p className="font-medium text-primary">彻底清除项目应用内数据</p>
            <p className="mt-0.5 text-muted">
              删除该项目在核心库、独占附件与派生目录中的全部记录并写入账本防止复活；绝不删除磁盘上的项目代码与全局配置。
            </p>
          </div>
          <Button
            variant="danger"
            size="sm"
            icon="trash"
            disabled={state.loadingPreview || state.erasing}
            onClick={() => void handleOpenPreview()}
          >
            {state.loadingPreview ? '正在生成清除预演…' : '彻底清除项目应用内数据'}
          </Button>
        </div>

        {state.previewError && (
          <p role="alert" className="mt-2 break-all text-err">
            {state.previewError}
          </p>
        )}

        {state.notice && (
          <div
            role={state.notice.tone === 'err' ? 'alert' : 'status'}
            className="mt-3 rounded-md border border-line bg-raised p-3"
          >
            <p className={`font-medium ${TONE_TEXT[state.notice.tone]}`}>{state.notice.text}</p>
            {state.notice.details && state.notice.details.length > 0 && (
              <ul className="mt-1 list-disc space-y-0.5 pl-4 text-muted">
                {state.notice.details.map((line) => (
                  <li key={line} className="break-all">
                    {line}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {/* 彻底清除确认对话框 */}
        {dialog && (
          <div
            role="alertdialog"
            aria-label={dialog.title}
            className="mt-3 flex flex-col gap-3 rounded-lg border border-err/50 bg-base p-4"
          >
            <p className="text-sm font-semibold text-primary">{dialog.title}</p>

            {/* Q6 活跃执行阻塞清单 */}
            {displayedBlockers.length > 0 && (
              <div role="alert" className="rounded-md border border-err/50 bg-subtle p-3">
                <p className="font-medium text-err">
                  检测到 {displayedBlockers.length} 项活跃执行资源，已禁止清除（未修改任何数据）：
                </p>
                <ul className="mt-1.5 list-disc space-y-1 pl-4 text-primary">
                  {displayedBlockers.map((blocker) => (
                    <li key={blocker.key} className="break-all">
                      {blocker.summaryLine}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div>
              <p className="font-medium text-primary">将彻底删除以下应用内数据：</p>
              <ul className="mt-1 list-disc space-y-1 pl-4 text-body">
                {dialog.deleteScope.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>

            <div>
              <p className="font-medium text-primary">以下内容保持完整、绝不删除：</p>
              <ul className="mt-1 list-disc space-y-1 pl-4 text-muted">
                {dialog.preserveScope.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>

            <p className="rounded-md bg-subtle px-3 py-2 text-body">{dialog.sharedBlobNotice}</p>

            {dialog.warnings.length > 0 && (
              <div role="alert" className="rounded-md border border-line bg-subtle p-3 text-active">
                <p className="font-medium">预演统计告警（部分派生目录未能读取）</p>
                <ul className="mt-1 list-disc space-y-0.5 pl-4">
                  {dialog.warnings.map((warning) => (
                    <li key={warning} className="break-all">
                      {warning}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {/* 应用内副本逐份勾选（默认一律不勾选） */}
            <div className="rounded-md border border-line bg-subtle p-3">
              <p className="font-medium text-primary">应用内副本处理（默认全部保留、不勾选）</p>
              {dialog.copiesNote && <p className="mt-1 text-muted">{dialog.copiesNote}</p>}
              {dialog.copiesUnverified && (
                <p role="alert" className="mt-1 text-active">
                  {dialog.copiesUnverified}
                </p>
              )}
              {dialog.copies.length > 0 && (
                <div className="mt-2 flex flex-col gap-1.5">
                  {dialog.copies.map((copy) => (
                    <label key={copy.path} className="flex cursor-pointer items-start gap-2 text-primary">
                      <input
                        type="checkbox"
                        checked={state.tickedCopies.includes(copy.path)}
                        disabled={state.erasing}
                        onChange={(e) => dispatch({ type: 'toggleCopy', path: copy.path, checked: e.target.checked })}
                        className="mt-0.5"
                      />
                      <span className="font-mono break-all">{copy.label}</span>
                    </label>
                  ))}
                </div>
              )}
            </div>

            {/* 诚实披露：外部副本／Time Machine 与普通文件删除边界 */}
            <div className="rounded-md bg-subtle px-3 py-2 text-muted">
              <p className="font-medium text-body">范围边界说明</p>
              <ul className="mt-1 list-disc space-y-0.5 pl-4">
                {dialog.honestDisclosures.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>

            <div className="flex flex-wrap gap-2">
              <Button
                variant="danger"
                size="sm"
                disabled={!dialog.canConfirm || state.erasing}
                onClick={() => void handleConfirmErase()}
              >
                {state.erasing ? '正在彻底清除…' : dialog.confirmLabel}
              </Button>
              <Button size="sm" disabled={state.erasing} onClick={() => dispatch({ type: 'cancelDialog' })}>
                {dialog.cancelLabel}
              </Button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function WorkspaceIdentificationCard({ workspace }: { workspace: WorkspaceIdentificationView }) {
  if (!workspace.available) {
    return (
      <div className="rounded-lg border border-line bg-subtle p-4 text-xs">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <span className="font-medium text-primary">{workspace.label}</span>
          <span className="text-err">{workspace.unavailableTitle}</span>
        </div>
        <p className="mt-1 font-mono break-all text-muted">{workspace.rootPath}</p>
        <p className="mt-2 text-err">{workspace.unavailableDetail}</p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-3 rounded-lg border border-line bg-subtle p-4 text-xs">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <span className="text-sm font-medium text-primary">{workspace.label}</span>
          <span className="ml-2 rounded border border-line px-1.5 py-0.5 text-[11px] text-body">
            {workspace.ecosystemLabel}
          </span>
        </div>
        <span className="font-mono break-all text-muted">{workspace.rootPath}</span>
      </div>

      {/* 解析／读取失败提示 */}
      {workspace.issues.length > 0 && (
        <div role="alert" className="rounded-md border border-line bg-raised p-3">
          <p className="font-medium text-err">清单与配置读取问题</p>
          <ul className="mt-1 flex flex-col gap-1">
            {workspace.issues.map((issue) => (
              <li key={`${issue.sourceFile}-${issue.reason}`} className="text-err">
                <span className="font-mono">{issue.sourceFile}</span>：{issue.reason}
                <span className="ml-2 text-muted">（{issue.identifiedAtText}）</span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* 核心事实：包名、包管理器、框架 */}
      <dl className="grid grid-cols-[6.5rem_1fr] gap-x-3 gap-y-2">
        {workspace.packageName && (
          <>
            <dt className="text-muted">包名称</dt>
            <dd className="text-primary">
              <span className="font-mono">{workspace.packageName.value}</span>
              <ProvenanceMeta
                sourceFile={workspace.packageName.sourceFile}
                identifiedAtText={workspace.packageName.identifiedAtText}
              />
            </dd>
          </>
        )}

        <dt className="text-muted">包管理器</dt>
        <dd>
          {workspace.packageManager.tone === 'muted' && (
            <Icon name="circle-dashed" size={13} className="mr-1 text-faint" />
          )}
          <span className={`font-medium ${TONE_TEXT[workspace.packageManager.tone]}`}>
            {workspace.packageManager.label}
          </span>
          <span className="ml-2 text-muted">{workspace.packageManager.detail}</span>
          <ProvenanceMeta
            sourceFile={workspace.packageManager.sourceFile}
            identifiedAtText={workspace.packageManager.identifiedAtText}
          />
        </dd>

        <dt className="text-muted">框架</dt>
        <dd>
          {workspace.frameworks.length === 0 ? (
            <div className="inline-flex flex-wrap items-center gap-1.5">
              <Icon name="circle-dashed" size={13} className="shrink-0 text-faint" />
              <span className="text-muted">{workspace.frameworksEmptyLabel}</span>
              {workspace.frameworksNote && <span className="ml-1 text-muted">{workspace.frameworksNote}</span>}
            </div>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {workspace.frameworks.map((fw) => (
                <li key={fw.value} className="rounded border border-line bg-raised px-2 py-0.5 text-primary">
                  {fw.value}
                  <ProvenanceMeta sourceFile={fw.sourceFile} identifiedAtText={fw.identifiedAtText} />
                </li>
              ))}
            </ul>
          )}
        </dd>

        {workspace.jsConfigs.length > 0 && (
          <>
            <dt className="text-muted">语言配置</dt>
            <dd>
              <ul className="flex flex-col gap-1">
                {workspace.jsConfigs.map((cfg) => (
                  <li key={cfg.sourceFile} className="text-primary">
                    {cfg.value}
                    <ProvenanceMeta sourceFile={cfg.sourceFile} identifiedAtText={cfg.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}

        {workspace.runtimeConstraints.length > 0 && (
          <>
            <dt className="text-muted">运行时约束</dt>
            <dd>
              <ul className="flex flex-col gap-1">
                {workspace.runtimeConstraints.map((item) => (
                  <li key={`${item.sourceFile}-${item.value}`} className="font-mono text-primary">
                    {item.value}
                    <ProvenanceMeta sourceFile={item.sourceFile} identifiedAtText={item.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}

        <dt className="text-muted">Git 远端</dt>
        <dd>
          {workspace.gitRemotes.length === 0 ? (
            <span className="inline-flex items-center gap-1.5 text-muted">
              <Icon name="circle-dashed" size={13} className="shrink-0 text-faint" />
              未检测到 Git 远端
            </span>
          ) : (
            <ul className="flex flex-col gap-1">
              {workspace.gitRemotes.map((remote) => (
                <li key={`${remote.name}-${remote.value}`} className="break-all text-primary">
                  <span className="font-medium">{remote.name}</span>{' '}
                  <span className="font-mono text-body">{remote.value}</span>
                  <ProvenanceMeta sourceFile={remote.sourceFile} identifiedAtText={remote.identifiedAtText} />
                </li>
              ))}
            </ul>
          )}
        </dd>

        <dt className="text-muted">语言占比</dt>
        <dd className="flex flex-col gap-1">
          <p className="text-muted">{workspace.languages.summaryText}</p>
          {workspace.languages.truncationNotice && (
            <p className="font-medium text-active">{workspace.languages.truncationNotice}</p>
          )}
          {workspace.languages.unreadableNotice && (
            <p className="text-active">{workspace.languages.unreadableNotice}</p>
          )}
          {workspace.languages.items.length > 0 && (
            <ul className="mt-1 flex flex-wrap gap-2">
              {workspace.languages.items.map((lang) => (
                <li key={lang.value} className="rounded border border-line bg-raised px-2 py-0.5 text-primary">
                  {lang.value} {lang.percentText}
                  <span className="ml-1 text-muted">（{lang.files}）</span>
                </li>
              ))}
            </ul>
          )}
          <ProvenanceMeta
            sourceFile={workspace.languages.sourceFile}
            identifiedAtText={workspace.languages.identifiedAtText}
          />
        </dd>

        {workspace.scripts.length > 0 && (
          <>
            <dt className="text-muted">package 脚本</dt>
            <dd>
              <ul className="flex flex-col gap-1 font-mono">
                {workspace.scripts.map((script) => (
                  <li key={script.name} className="break-all text-body">
                    <span className="text-primary">{script.name}</span>: {script.value}
                    <ProvenanceMeta sourceFile={script.sourceFile} identifiedAtText={script.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}
      </dl>
    </div>
  );
}

function ProvenanceMeta({ sourceFile, identifiedAtText }: { sourceFile: string | null; identifiedAtText: string }) {
  return (
    <span className="ml-2 font-sans text-[11px] text-muted">
      {sourceFile ? `来源 ${sourceFile} · ${identifiedAtText}` : identifiedAtText}
    </span>
  );
}

/** 项目页「说明文件与规则」分节（票 155）：共享宿主统一根说明解析入口，并预留票 156 规则文件子区。 */
function ProjectInstructionsSection({
  project,
  globalInstructionsRevision,
  onOpenGlobalInstructions,
  onWorkspaceMasterChanged,
}: {
  project: ProjectView;
  globalInstructionsRevision: number;
  onOpenGlobalInstructions?: () => void;
  onWorkspaceMasterChanged: () => void | Promise<void>;
}) {
  const defaultWorkspaceId = project.activeWorkspace?.workspace.id ?? project.workspaces[0]?.workspace.id ?? '';
  const [selectedWorkspaceId, setSelectedWorkspaceId] = useState(defaultWorkspaceId);
  const [rawView, setRawView] = useState<WorkspaceInstructionsView>();
  const [loading, setLoading] = useState(false);
  const [busyKey, setBusyKey] = useState<string>();
  const [error, setError] = useState<string>();
  const [syncRevision, setSyncRevision] = useState(0);
  const mountedRef = useRef(true);
  const epochRef = useRef(0);
  const loadSeqRef = useRef(0);
  const toggleSeqRef = useRef(0);
  const busyRef = useRef(false);
  const skipNextSyncRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    const onExternalToggle = () => {
      if (skipNextSyncRef.current) {
        skipNextSyncRef.current = false;
        return;
      }
      setSyncRevision((n) => n + 1);
    };
    window.addEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onExternalToggle);
    return () => {
      mountedRef.current = false;
      window.removeEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onExternalToggle);
    };
  }, []);

  // 当项目内工作目录列表或默认活动目录变化且当前选中项不再存在时，自动切回有效目录。
  const effectiveWorkspace =
    project.workspaces.find((w) => w.workspace.id === selectedWorkspaceId) ??
    project.workspaces.find((w) => w.workspace.id === defaultWorkspaceId);
  const effectiveWorkspaceId = effectiveWorkspace?.workspace.id ?? '';
  const effectiveWorkspaceRoot = effectiveWorkspace?.workspace.rootPath;
  const selectedWorkspaceRef = useRef(effectiveWorkspaceId);
  selectedWorkspaceRef.current = effectiveWorkspaceId;

  const workspaceLabels = useMemo(
    () => workspaceRootLabels(project.workspaces.map((w) => ({ id: w.workspace.id, rootPath: w.workspace.rootPath }))),
    [project.workspaces],
  );

  const refresh = useCallback(async () => {
    const wsId = effectiveWorkspaceId;
    if (!wsId) {
      epochRef.current += 1;
      loadSeqRef.current += 1;
      setLoading(false);
      setRawView(undefined);
      setError(undefined);
      return;
    }
    const epoch = ++epochRef.current;
    const loadSeq = ++loadSeqRef.current;
    setLoading(true);
    setError(undefined);
    try {
      const next = await invoke<WorkspaceInstructionsView>('workspace_instructions', {
        workspaceId: wsId,
      });
      if (!mountedRef.current || epochRef.current !== epoch || selectedWorkspaceRef.current !== wsId) return;
      if (next.workspaceId !== wsId) return;
      setRawView(next);
    } catch (err: unknown) {
      if (!mountedRef.current || epochRef.current !== epoch || selectedWorkspaceRef.current !== wsId) return;
      setError(`读取说明文件视图失败：${String(err)}`);
    } finally {
      if (mountedRef.current && loadSeqRef.current === loadSeq) {
        setLoading(false);
      }
    }
  }, [effectiveWorkspaceId]);

  useEffect(() => {
    void globalInstructionsRevision;
    void syncRevision;
    void refresh();
  }, [refresh, globalInstructionsRevision, syncRevision]);

  useEffect(() => {
    if (!effectiveWorkspaceId) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const scheduleRefresh = () => {
      if (timer !== undefined) clearTimeout(timer);
      timer = setTimeout(() => {
        timer = undefined;
        if (active) setSyncRevision((n) => n + 1);
      }, 150);
    };
    const unlistenPromise = listen<FileWatchEvent>(EVENT_FILE_WATCH, (event) => {
      if (!active) return;
      if (!isInstructionWatchEvent(event.payload, effectiveWorkspaceId, effectiveWorkspaceRoot)) return;
      scheduleRefresh();
    });
    return () => {
      active = false;
      if (timer !== undefined) clearTimeout(timer);
      void unlistenPromise.then((fn) => fn());
    };
  }, [effectiveWorkspaceId, effectiveWorkspaceRoot]);

  const handleToggleMaster = async (enabled: boolean) => {
    const wsId = effectiveWorkspaceId;
    if (!wsId || busyRef.current || busyKey) return;
    busyRef.current = true;
    const toggleSeq = ++toggleSeqRef.current;
    epochRef.current += 1;
    setBusyKey('master');
    setError(undefined);
    try {
      await invoke<ProjectWorkspaceView>('set_workspace_instructions_enabled', {
        workspaceId: wsId,
        enabled,
      });
      if (!mountedRef.current) return;
      skipNextSyncRef.current = true;
      window.dispatchEvent(new Event(WORKSPACE_INSTRUCTIONS_CHANGED));
      await onWorkspaceMasterChanged();
      if (!mountedRef.current || selectedWorkspaceRef.current !== wsId) return;
      // 变更落盘后再推进读取代次，使切换期间并发触发的旧 refresh 无法覆盖最新视图。
      const readEpoch = ++epochRef.current;
      const next = await invoke<WorkspaceInstructionsView>('workspace_instructions', {
        workspaceId: wsId,
      });
      if (!mountedRef.current || epochRef.current !== readEpoch || selectedWorkspaceRef.current !== wsId) return;
      if (next.workspaceId === wsId) setRawView(next);
    } catch (err: unknown) {
      if (mountedRef.current && toggleSeqRef.current === toggleSeq && selectedWorkspaceRef.current === wsId) {
        setError(`更新工作目录说明文件总开关失败：${String(err)}`);
      }
    } finally {
      if (toggleSeqRef.current === toggleSeq) {
        busyRef.current = false;
        if (mountedRef.current) setBusyKey(undefined);
      }
    }
  };

  const handleToggleFile = async (relPath: string, enabled: boolean) => {
    const wsId = effectiveWorkspaceId;
    if (!wsId || busyRef.current || busyKey) return;
    busyRef.current = true;
    const toggleSeq = ++toggleSeqRef.current;
    const epoch = ++epochRef.current;
    setBusyKey(relPath);
    setError(undefined);
    try {
      const updated = await invoke<WorkspaceInstructionsView>('set_workspace_instruction_file_enabled', {
        workspaceId: wsId,
        relPath,
        enabled,
      });
      if (!mountedRef.current || selectedWorkspaceRef.current !== wsId) return;
      if (epochRef.current === epoch) {
        if (updated.workspaceId === wsId) setRawView(updated);
      } else {
        // 切换期间有并发 refresh 推进了 epoch（可能读到变更前快照），补一次尾随刷新以收敛到最新状态。
        void refresh();
      }
    } catch (err: unknown) {
      if (mountedRef.current && toggleSeqRef.current === toggleSeq && selectedWorkspaceRef.current === wsId) {
        setError(`更新 ${relPath} 开关失败：${String(err)}`);
      }
    } finally {
      if (toggleSeqRef.current === toggleSeq) {
        busyRef.current = false;
        if (mountedRef.current) setBusyKey(undefined);
      }
    }
  };

  const view = useMemo(() => (rawView ? projectWorkspaceInstructions(rawView) : undefined), [rawView]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-[15px] font-semibold text-primary">说明文件与规则</h3>
          <p className="mt-0.5 text-xs text-muted">
            与 Turn 上下文准备、Verification Plan 共享同一说明文件解析入口；展示加载顺序、覆盖关系、截断与预览估算。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {project.workspaces.length > 1 && (
            <label className="flex items-center gap-1.5 text-xs text-body">
              <span>工作目录：</span>
              <select
                aria-label="选择说明文件管理工作目录"
                value={effectiveWorkspaceId}
                disabled={Boolean(busyKey)}
                onChange={(e) => setSelectedWorkspaceId(e.target.value)}
                className="rounded-md border border-line bg-base px-2 py-1 text-xs text-primary disabled:opacity-40"
              >
                {project.workspaces.map((ws) => (
                  <option key={ws.workspace.id} value={ws.workspace.id}>
                    {workspaceLabels.get(ws.workspace.id) ?? ws.workspace.rootPath}
                  </option>
                ))}
              </select>
            </label>
          )}
          <Button size="sm" icon="refresh" disabled={loading || Boolean(busyKey)} onClick={() => void refresh()}>
            {loading ? '正在刷新…' : '刷新清单'}
          </Button>
        </div>
      </div>

      {error && (
        <p role="alert" className="text-xs break-all text-err">
          {error}
        </p>
      )}

      {!effectiveWorkspaceId ? (
        <p className="text-xs text-muted">当前项目没有活动的工作目录；添加工作目录后可管理其说明文件。</p>
      ) : !view ? (
        <p className="text-xs text-muted">正在读取说明文件清单…</p>
      ) : (
        <div className="flex flex-col gap-3 text-xs">
          {/* 1. 全局指令摘要与直达入口 */}
          <div className="rounded-lg border border-line bg-subtle p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <StatusDot
                  state={TONE_TO_DOT[view.globalInstructions.tone]}
                  label={view.globalInstructions.badge}
                  showLabel={false}
                />
                <span className="font-medium text-primary">全局指令（应用顶层）</span>
                <span className={`font-medium ${TONE_TEXT[view.globalInstructions.tone]}`}>
                  {view.globalInstructions.badge}
                </span>
              </div>
              {onOpenGlobalInstructions && (
                <Button size="sm" icon="book" onClick={onOpenGlobalInstructions}>
                  前往全局指令设置
                </Button>
              )}
            </div>
            <p className="mt-1 text-body">{view.globalInstructions.statusNote}</p>
            {view.globalInstructions.estimateText && (
              <p className="mt-1 font-mono text-muted">{view.globalInstructions.estimateText}</p>
            )}
            {view.globalInstructions.secretWarning && (
              <p role="alert" className="mt-1.5 font-medium text-err">
                {view.globalInstructions.secretWarning}
              </p>
            )}
          </div>

          {/* 2. Workspace 总开关与根说明文件列表 */}
          <div className="rounded-lg border border-line bg-subtle p-3.5">
            <div className="flex items-start gap-2.5">
              <Switch
                id="workspace-instructions-master-switch"
                label={`切换 ${view.workspaceLabel} 说明文件总开关`}
                checked={view.masterEnabled}
                disabled={Boolean(busyKey)}
                onChange={(enabled) => void handleToggleMaster(enabled)}
                className="mt-0.5"
              />
              <label htmlFor="workspace-instructions-master-switch" className="flex cursor-pointer flex-col">
                <span className="font-medium text-primary">
                  {view.masterStatusText}
                  {busyKey === 'master' ? '（保存中…）' : ''}
                </span>
                <span className="text-muted">{view.masterDetailText}</span>
              </label>
            </div>

            <ul className="mt-3 flex flex-col gap-2">
              {view.rootFiles.map((file) => (
                <li
                  key={file.relPath}
                  data-instruction-file={file.relPath}
                  className="rounded-md border border-line bg-raised p-3"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2">
                      <StatusDot state={TONE_TO_DOT[file.tone]} label={file.stateLabel} showLabel={false} />
                      <Tag tone="outline">{file.loadOrderLabel}</Tag>
                      <span className="font-mono font-medium text-primary">{file.relPath}</span>
                      <span className={`font-medium ${TONE_TEXT[file.tone]}`}>{file.stateLabel}</span>
                      {file.truncatedBadge && (
                        <Tag tone="outline" className="text-active">
                          {file.truncatedBadge}
                        </Tag>
                      )}
                    </div>
                    <div className="flex items-center gap-2 text-body">
                      <Switch
                        id={`instruction-file-switch-${file.relPath}`}
                        label={`启用 ${file.relPath}`}
                        checked={file.enabled}
                        disabled={!file.canToggle || Boolean(busyKey)}
                        onChange={(enabled) => void handleToggleFile(file.relPath, enabled)}
                      />
                      <label htmlFor={`instruction-file-switch-${file.relPath}`} className="cursor-pointer">
                        {file.enabled ? '单文件已启用' : '单文件已停用'}
                        {busyKey === file.relPath ? '（保存中…）' : ''}
                      </label>
                    </div>
                  </div>
                  <p className="mt-1 text-body">{file.reason}</p>
                  {file.sizeSummary && <p className="mt-1 font-mono text-muted">{file.sizeSummary}</p>}
                </li>
              ))}
            </ul>
          </div>

          {/* 3. 按需说明文件列表（根 README.md 与子目录 AGENTS.md / CLAUDE.md） */}
          <div className="rounded-lg border border-line bg-subtle p-3.5">
            <p className="font-medium text-primary">按需说明文件（不自动注入每轮 Turn）</p>
            {view.onDemandFiles.length === 0 ? (
              <p className="mt-1 text-muted">未发现根 README.md 或子目录说明文件。</p>
            ) : (
              <ul className="mt-2 flex flex-col gap-1.5">
                {view.onDemandFiles.map((file) => (
                  <li
                    key={file.relPath}
                    className="flex flex-wrap items-center justify-between gap-2 rounded bg-raised px-2.5 py-1.5"
                  >
                    <span className="font-mono break-all text-primary">{file.relPath}</span>
                    <span className="text-muted">
                      {file.note}
                      {file.sizeText ? ` · ${file.sizeText}` : ''}
                    </span>
                  </li>
                ))}
              </ul>
            )}
            {view.onDemandTruncated && (
              <p className="mt-1.5 text-active">目录规模较大，按需说明文件列表已按上限截断。</p>
            )}
            {view.scanWarnings.length > 0 && (
              <ul className="mt-1.5 list-disc pl-4 text-active">
                {view.scanWarnings.map((warning) => (
                  <li key={warning} className="break-all">
                    {warning}
                  </li>
                ))}
              </ul>
            )}
          </div>

          {/* 4. 规则文件子区（票 156：顶层 .durio/rules/*.md 列表、路径模式、单文件启停与预算估算） */}
          <div data-subsection="rules-slot" className="rounded-lg border border-line bg-subtle p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <p className="font-medium text-primary">{view.rulesSlot.title}</p>
              <span className="font-mono text-[11px] text-muted">{view.rulesSlot.budgetSummary}</span>
            </div>
            <p className="mt-1 text-muted">{view.rulesSlot.description}</p>
            {view.rulesSlot.truncated && (
              <p role="status" className="mt-2 font-medium text-active">
                顶层 .durio/rules/ 候选文件或目录项超过上限（候选上限 {view.rulesSlot.candidateLimit}{' '}
                份），超限文件已记为未加载且不会自动注入。
              </p>
            )}
            {view.rulesSlot.files.length === 0 ? (
              <p className="mt-2 text-muted">未在工作目录顶层 .durio/rules/ 下发现 .md 规则文件。</p>
            ) : (
              <ul className="mt-2.5 flex flex-col gap-2">
                {view.rulesSlot.files.map((rule) => (
                  <li
                    key={rule.relPath}
                    data-rule-file={rule.relPath}
                    data-rule-state={rule.effectiveState}
                    className="rounded-md border border-line bg-raised p-3"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2">
                        <StatusDot state={TONE_TO_DOT[rule.tone]} label={rule.stateLabel} showLabel={false} />
                        <span className="font-mono font-medium break-all text-primary">{rule.relPath}</span>
                        <span className={`font-medium ${TONE_TEXT[rule.tone]}`}>{rule.stateLabel}</span>
                        {rule.truncatedBadge && (
                          <Tag tone="outline" className="text-active">
                            {rule.truncatedBadge}
                          </Tag>
                        )}
                      </div>
                      {rule.toggleable ? (
                        <div className="flex items-center gap-2 text-body">
                          <Switch
                            id={`rule-file-switch-${rule.relPath}`}
                            label={`启用 ${rule.relPath}`}
                            checked={rule.enabled}
                            disabled={!rule.canToggle || Boolean(busyKey)}
                            onChange={(enabled) => void handleToggleFile(rule.relPath, enabled)}
                          />
                          <label htmlFor={`rule-file-switch-${rule.relPath}`} className="cursor-pointer">
                            {rule.enabled ? '单文件已启用' : '单文件已停用'}
                            {busyKey === rule.relPath ? '（保存中…）' : ''}
                          </label>
                        </div>
                      ) : (
                        <span className="text-[11px] text-muted">不可启用</span>
                      )}
                    </div>
                    {rule.patterns.length > 0 && (
                      <ul className="mt-1.5 flex flex-wrap gap-1.5" aria-label={`${rule.relPath} 匹配路径模式`}>
                        {rule.patterns.map((pattern) => (
                          <li
                            key={pattern}
                            className="rounded border border-line bg-subtle px-1.5 py-0.5 font-mono text-[11px] text-body"
                          >
                            {pattern}
                          </li>
                        ))}
                      </ul>
                    )}
                    <p className="mt-1 text-body">{rule.reason}</p>
                    {rule.sizeSummary && <p className="mt-1 font-mono text-muted">{rule.sizeSummary}</p>}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
