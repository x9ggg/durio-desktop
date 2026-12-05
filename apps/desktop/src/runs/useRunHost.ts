// 单一常驻共享 Run 状态宿主（票 164）：
// 统一持有 EVENT_RUN_CHANGED / EVENT_RUN_OUTPUT / EVENT_GATEWAY_STATUS 订阅、全项目与 Trace 两条独立 100-Run 分页流、
// 单一活跃 Run 详情（零 N+1）、三类独立选择态（会话浏览 / 下轮续作 / Trace 批量选定）、价格表与说明文件开关协调。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  EVENT_QUEUE_CHANGED,
  EVENT_RUN_CHANGED,
  EVENT_RUN_OUTPUT,
  type ExecutionOccupancy,
  type ExecutionSettings,
  type HistorySearchHit,
  type PriceBook,
  type ProjectView,
  type ProjectWorkspaceView,
  type QueueReorderDirection,
  type QueuedRunView,
  type RunDetail,
  type RunOutputUpdate,
  type RunPage,
  type RunReadiness,
  type RunSummary,
  type WorkspaceView,
} from '@durio/protocol';
import { selectedReviewSession, type ReviewSession } from '../gitChangesView.ts';
import { followToolCallJumps } from '../gitOperationLogView.ts';
import { PRICE_BOOK_CHANGED } from '../PriceBookPanel.tsx';
import { NO_PICK, runScopeArgs, runScopeKey, type RunPick, type RunScope } from '../runListView.ts';
import { EMPTY_PRICE_BOOK, followPriceBook, type PriceBookState } from '../runsPanelView.ts';
import { traceFor } from '../runView.ts';
import { TOOLCHAIN_CHECKED } from '../toolchainView.ts';
import {
  composerWorkspaceSelector,
  instructionsToggleView,
  runWorkspaceFilterOptions,
  type ComposerWorkspaceSelector,
  type InstructionsToggleView,
  type RunFilterOption,
} from '../turnContextView.ts';
import { WORKSPACE_INSTRUCTIONS_CHANGED } from '../workspaceManagementView.ts';
import {
  createActiveProjectTracker,
  createHistoryHitResolver,
  type ActiveProjectTracker,
  type HistoryJumpDeps,
  type HistoryJumpResolution,
} from './historyJump.ts';
import { createRunDetailController, INITIAL_RUN_DETAIL_STATE, type RunDetailState } from './runDetailController.ts';
import { createRunListController, INITIAL_RUN_LIST_STATE, type RunListState } from './runListController.ts';
import {
  applyPickedInState,
  clearTransientRunsInState,
  initialRunSelectionState,
  reconcileTraceDetail,
  recordAcceptedRunInState,
  resetTaskInState,
  resolveRunSelection,
  selectPinnedRunInState,
  selectSessionInState,
  setTracePickInState,
  setWorkspaceChoiceInState,
  startNewSessionInState,
  type RunSelectionState,
} from './runSelection.ts';
import { projectSessionTree, type SessionSummary, type SessionTreeProjection } from './sessionTree.ts';

export type UseRunHostOptions = {
  project?: ProjectView | null;
  workspace: WorkspaceView | null | undefined;
  /** `durio:focus-tool-call` 命中有效 Run 后通知壳层切至可见对话流或留在追踪页。 */
  onToolCallJump?: (target: { run: RunSummary | null; toolCallId: string }) => void;
};

export type RunHost = {
  projectId: string | undefined;
  workspaces: WorkspaceView[];
  live: Record<string, string>;
  readiness: RunReadiness | undefined;
  revision: number;
  hostError: string | undefined;
  setHostError: (error: string | undefined) => void;
  refresh: () => void;

  /** 左侧融合树投影：始终基于当前项目全项目 Run 列表（独立于 Trace 工作目录筛选）。 */
  sessionTree: SessionTreeProjection;
  projectRuns: RunSummary[];
  projectHasMore: boolean;
  loadMoreProjectRuns: () => Promise<void>;

  /** Trace 视图列表（按 traceWorkspaceFilter 筛选，筛选为全部时直接复用 projectRuns，零重复查询）。 */
  traceRuns: RunSummary[];
  traceHasMore: boolean;
  traceLoadingMore: boolean;
  traceError: string | undefined;
  loadMoreTraceRuns: () => Promise<void>;
  traceWorkspaceFilter: string | null;
  setTraceWorkspaceFilter: (workspaceId: string | null) => void;
  filterView: { shown: boolean; options: RunFilterOption[] };
  showWorkspaceBadge: boolean;
  runScope: RunScope | undefined;
  runScopeId: string | undefined;

  /** 三类独立选择态：① 会话浏览 ② 下轮续作绑定 ③ Trace 批量选定。 */
  selectedSessionKey: string | null;
  selectedSessionId: string | null;
  isNewSession: boolean;
  activeDetailRunId: string | undefined;
  activeDetail: RunDetail | undefined;
  detailLoading: boolean;
  detailError: string | undefined;
  traceActiveDetailRunId: string | undefined;
  traceActiveDetail: RunDetail | undefined;
  traceDetailLoading: boolean;
  traceDetailError: string | undefined;
  selectedTaskId: string | null;
  taskRuns: RunSummary[];
  reviewSession: ReviewSession;
  tracePick: RunPick;
  setTracePick: (next: RunPick | ((current: RunPick) => RunPick)) => void;

  /** Composer 目标工作目录与说明文件开关。 */
  selector: ComposerWorkspaceSelector;
  targetWorkspace: WorkspaceView | null | undefined;
  selectTargetWorkspace: (workspaceId: string) => void;
  instructionsToggle: InstructionsToggleView;
  projectWorkspaces: ProjectWorkspaceView[];
  instructionsBusy: boolean;
  instructionsError: string | undefined;
  toggleWorkspaceInstructions: (workspaceId: string, enabled: boolean) => Promise<void>;

  /** 价格表与 ToolCall 跳转焦点。 */
  priceBookState: PriceBookState;
  focusedToolCallId: string | undefined;
  focusToolCallSeq: number;
  pendingAccepted: RunSummary | null;
  pinnedRun: RunSummary | null;

  /** 票 173：持久化排队 Run 与应用级并发上限／全局槽位占用（单源取自宿主调度锁）。 */
  queuedRuns: QueuedRunView[];
  executionSettings: ExecutionSettings;
  executionOccupancy: ExecutionOccupancy;
  refreshQueue: () => void;
  reorderQueuedRun: (queueId: string, direction: QueueReorderDirection) => Promise<void>;
  cancelQueuedRun: (queueId: string) => Promise<void>;
  confirmQueuedRun: (queueId: string) => Promise<void>;
  setMaxConcurrentRuns: (limit: number) => Promise<void>;

  /** 交互动作。 */
  selectSession: (session: SessionSummary) => void;
  selectRun: (run: Pick<RunSummary, 'id' | 'projectId' | 'sessionId' | 'taskId' | 'workspaceId'>) => void;
  focusRun: (run: RunSummary) => void;
  startNewSession: () => void;
  resetTask: () => void;
  recordAcceptedRun: (run: RunSummary) => void;
  /** 内容清理或彻底清除完成后，同步抹除流式缓存、临时 Run 槽与多选并触发列表与详情重读。 */
  handleCleaned: () => void;
  /** 历史搜索命中跨项目定位目标 Run／会话（含归档解档、软移除目录与迟到响应隔离）。 */
  openHistoryHit: (
    hit: HistorySearchHit,
    projectActions: Pick<HistoryJumpDeps, 'unarchiveProject' | 'switchProject' | 'selectWorkspace'>,
  ) => Promise<HistoryJumpResolution>;
};

type WorkspaceInstructionsState = {
  projectId?: string;
  items: ProjectWorkspaceView[];
  error?: string;
};

function readRunPageByScope(scopeKey: string, after: number | null): Promise<RunPage> {
  const { projectId, workspaceId } = runScopeArgs(scopeKey);
  return invoke<RunPage>('list_runs', { projectId, workspaceId, after });
}

function buildRunScope(
  projectId: string | undefined,
  workspaceFilter: string | null,
  fallbackWorkspaceId: string | undefined,
): RunScope | undefined {
  if (projectId !== undefined) return { projectId, workspaceId: workspaceFilter };
  return fallbackWorkspaceId ? { projectId: null, workspaceId: fallbackWorkspaceId } : undefined;
}

function upsertWorkspaceItem(
  prev: WorkspaceInstructionsState,
  scope: string | undefined,
  updated: ProjectWorkspaceView,
): WorkspaceInstructionsState {
  const current = prev.projectId === scope ? prev.items : [];
  const exists = current.some((w) => w.workspace.id === updated.workspace.id);
  const items = exists
    ? current.map((w) => (w.workspace.id === updated.workspace.id ? updated : w))
    : [...current, updated];
  return { projectId: scope, items, error: undefined };
}

function withInstructionsError(
  prev: WorkspaceInstructionsState,
  scope: string | undefined,
  error: string | undefined,
): WorkspaceInstructionsState {
  return {
    projectId: scope,
    items: prev.projectId === scope ? prev.items : [],
    error,
  };
}

/** 票 75：参考价格规则与汇率共享 Hook；只在挂载与 PRICE_BOOK_CHANGED 时读取，不随 revision 重复读取。 */
export function useSharedPriceBook(): PriceBookState {
  const [state, setState] = useState<PriceBookState>({ book: EMPTY_PRICE_BOOK, error: undefined });
  useEffect(() => {
    const controller = followPriceBook(() => invoke<PriceBook>('price_book'), setState);
    void controller.refresh();
    const changed = () => void controller.refresh();
    window.addEventListener(PRICE_BOOK_CHANGED, changed);
    return () => {
      controller.cancel();
      window.removeEventListener(PRICE_BOOK_CHANGED, changed);
    };
  }, []);
  return state;
}

/** 宿主实时输出、状态事件与派发条件单点订阅。 */
function useHostEvents() {
  const [live, setLive] = useState<Record<string, string>>({});
  const [readiness, setReadiness] = useState<RunReadiness>();
  const [revision, setRevision] = useState(0);
  const [queueRevision, setQueueRevision] = useState(0);
  const [hostError, setHostError] = useState<string>();

  const refresh = useCallback(() => setRevision((r) => r + 1), []);
  const refreshQueue = useCallback(() => setQueueRevision((r) => r + 1), []);
  const clearLiveCache = useCallback(() => setLive({}), []);

  useEffect(() => {
    let alive = true;
    const ready = () =>
      invoke<RunReadiness>('run_readiness').then(
        (next) => {
          if (alive) setReadiness(next);
        },
        (e: unknown) => {
          if (alive) setHostError(String(e));
        },
      );
    const subscriptions = [
      listen(EVENT_RUN_CHANGED, () => {
        refresh();
        refreshQueue();
      }),
      listen(EVENT_QUEUE_CHANGED, () => {
        refreshQueue();
        refresh();
      }),
      listen<RunOutputUpdate>(EVENT_RUN_OUTPUT, ({ payload }) =>
        setLive((current) => ({ ...current, [payload.runId]: payload.text })),
      ),
      listen(EVENT_GATEWAY_STATUS, () => void ready()),
    ];
    const reread = () => void ready();
    window.addEventListener(TOOLCHAIN_CHECKED, reread);
    window.addEventListener('focus', reread);
    void Promise.all(subscriptions).then(
      () => {
        if (!alive) return;
        refresh();
        refreshQueue();
        void ready();
      },
      (e: unknown) => {
        if (alive) setHostError(String(e));
      },
    );
    return () => {
      alive = false;
      subscriptions.forEach(
        (s) =>
          void s.then(
            (unlisten) => unlisten(),
            () => {},
          ),
      );
      window.removeEventListener(TOOLCHAIN_CHECKED, reread);
      window.removeEventListener('focus', reread);
    };
  }, [refresh, refreshQueue]);

  return { live, clearLiveCache, readiness, revision, queueRevision, hostError, setHostError, refresh, refreshQueue };
}

/** 票 173：当前项目的持久化 Run 队列与宿主权威全局并发槽位占用。 */
function useExecutionQueue(
  projectId: string | undefined,
  queueRevision: number,
  setHostError: Dispatch<SetStateAction<string | undefined>>,
  refreshQueue: () => void,
) {
  const [queuedRuns, setQueuedRuns] = useState<QueuedRunView[]>([]);
  const [executionOccupancy, setExecutionOccupancy] = useState<ExecutionOccupancy>({ active: 0, max: 2 });
  const executionSettings = useMemo<ExecutionSettings>(
    () => ({ maxConcurrentRuns: executionOccupancy.max }),
    [executionOccupancy.max],
  );

  useEffect(() => {
    let alive = true;
    void invoke<QueuedRunView[]>('list_queued_runs', { projectId: projectId ?? null }).then(
      (items) => {
        if (alive) setQueuedRuns(items);
      },
      (e: unknown) => {
        if (alive) setHostError(String(e));
      },
    );
    void invoke<ExecutionOccupancy>('execution_occupancy').then(
      (occupancy) => {
        if (alive) setExecutionOccupancy(occupancy);
      },
      (e: unknown) => {
        if (alive) setHostError(String(e));
      },
    );
    return () => {
      alive = false;
    };
  }, [projectId, queueRevision, setHostError]);

  const reorderQueuedRun = useCallback(
    async (queueId: string, direction: QueueReorderDirection) => {
      try {
        await invoke<QueuedRunView>('reorder_queued_run', { queueId, direction });
        refreshQueue();
      } catch (e) {
        setHostError(String(e));
      }
    },
    [refreshQueue, setHostError],
  );

  const cancelQueuedRun = useCallback(
    async (queueId: string) => {
      try {
        await invoke<QueuedRunView>('cancel_queued_run', { queueId });
        refreshQueue();
      } catch (e) {
        setHostError(String(e));
      }
    },
    [refreshQueue, setHostError],
  );

  const confirmQueuedRun = useCallback(
    async (queueId: string) => {
      try {
        await invoke<QueuedRunView>('confirm_queued_run', { queueId });
        refreshQueue();
      } catch (e) {
        setHostError(String(e));
      }
    },
    [refreshQueue, setHostError],
  );

  const setMaxConcurrentRuns = useCallback(
    async (limit: number) => {
      try {
        const next = await invoke<ExecutionSettings>('set_max_concurrent_runs', { maxConcurrentRuns: limit });
        setExecutionOccupancy((prev) => ({ ...prev, max: next.maxConcurrentRuns }));
        refreshQueue();
      } catch (e) {
        setHostError(String(e));
      }
    },
    [refreshQueue, setHostError],
  );

  return {
    queuedRuns,
    executionSettings,
    executionOccupancy,
    reorderQueuedRun,
    cancelQueuedRun,
    confirmQueuedRun,
    setMaxConcurrentRuns,
  };
}

/** 作用域隔离的 100-Run 分页列表 Hook（复用纯 TS createRunListController）。 */
function useScopedRunList(scopeKey: string | undefined, revision: number) {
  const [state, setState] = useState<RunListState>(INITIAL_RUN_LIST_STATE);
  const controller = useMemo(() => createRunListController(readRunPageByScope, setState), []);

  useEffect(() => {
    controller.setScope(scopeKey);
    if (scopeKey !== undefined) {
      void controller.reread();
    }
  }, [controller, scopeKey, revision]);

  useEffect(() => () => controller.cancel(), [controller]);

  const loadMore = useCallback(() => controller.loadMore(), [controller]);
  const scopedState = useMemo(
    () => (state.scopeKey === scopeKey ? state : { ...INITIAL_RUN_LIST_STATE, scopeKey }),
    [state, scopeKey],
  );
  return { state: scopedState, loadMore };
}

/** 单个活跃 Run 的详情 Hook（零 N+1，切项目与进入新会话空白态当帧清空）。 */
function useActiveRunDetail(runId: string | undefined, revision: number) {
  const [state, setState] = useState<RunDetailState>(INITIAL_RUN_DETAIL_STATE);
  const controller = useMemo(
    () => createRunDetailController((id) => invoke<RunDetail | null>('run_detail', { runId: id }), setState),
    [],
  );

  useEffect(() => {
    void controller.sync(runId);
  }, [controller, runId, revision]);

  useEffect(() => () => controller.cancel(), [controller]);
  return state;
}

/** Trace 视图按 `traceWorkspaceFilter` 协调后的详情 Hook：与主选中一致时零重复读取，筛选排除时独立加载首个可见 Run。 */
function useReconciledTraceDetail(params: {
  activeDetailRunId: string | undefined;
  activeDetail: RunDetail | undefined;
  detailState: RunDetailState;
  traceActiveDetailRunId: string | undefined;
  traceWorkspaceFilter: string | null;
  revision: number;
}) {
  const { activeDetailRunId, activeDetail, detailState, traceActiveDetailRunId, traceWorkspaceFilter, revision } =
    params;
  const shareActiveDetail = traceActiveDetailRunId !== undefined && traceActiveDetailRunId === activeDetailRunId;
  const separateRunId = shareActiveDetail ? undefined : traceActiveDetailRunId;
  const separateState = useActiveRunDetail(separateRunId, revision);
  const detail = reconcileTraceDetail(
    shareActiveDetail ? activeDetail : separateState.detail,
    traceActiveDetailRunId,
    traceWorkspaceFilter,
  );
  const loading = shareActiveDetail ? detailState.loading : separateRunId !== undefined ? separateState.loading : false;
  const error = shareActiveDetail ? detailState.error : separateRunId !== undefined ? separateState.error : undefined;
  return { detail, loading, error };
}

/** 当前选中 Task 的全部 Run（按单 Task 读取，切项目隔离错误）。 */
function useScopedTaskRuns(
  projectId: string | undefined,
  taskId: string | null,
  revision: number,
  onError: (error: string) => void,
) {
  const [state, setState] = useState<{ taskId: string | null; runs: RunSummary[] }>({ taskId: null, runs: [] });

  useEffect(() => {
    if (taskId === null) {
      setState({ taskId: null, runs: [] });
      return;
    }
    let active = true;
    void invoke<RunSummary[]>('task_runs', { taskId }).then(
      (runs) => {
        if (active) setState({ taskId, runs });
      },
      (err: unknown) => {
        if (active) onError(String(err));
      },
    );
    return () => {
      active = false;
    };
  }, [projectId, taskId, revision, onError]);

  return state.taskId === taskId ? state.runs : [];
}

function useWorkspaceInstructionsEvent(skipNextSyncRef: React.RefObject<boolean>) {
  const [syncRevision, setSyncRevision] = useState(0);
  useEffect(() => {
    const onChanged = () => {
      if (skipNextSyncRef.current) {
        skipNextSyncRef.current = false;
        return;
      }
      setSyncRevision((n) => n + 1);
    };
    window.addEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onChanged);
    return () => window.removeEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onChanged);
  }, [skipNextSyncRef]);
  return syncRevision;
}

function useWorkspaceInstructionsToggle(
  projectId: string | undefined,
  mountedRef: React.RefObject<boolean>,
  activeProjectRef: React.RefObject<string | undefined>,
  skipNextSyncRef: React.RefObject<boolean>,
  setState: Dispatch<SetStateAction<WorkspaceInstructionsState>>,
) {
  const [busyProjectId, setBusyProjectId] = useState<string>();
  const toggleSeqRef = useRef(0);

  const toggle = useCallback(
    async (workspaceId: string, enabled: boolean) => {
      const scope = projectId;
      const seq = ++toggleSeqRef.current;
      setBusyProjectId(scope);
      setState((prev) => withInstructionsError(prev, scope, undefined));
      try {
        const updated = await invoke<ProjectWorkspaceView>('set_workspace_instructions_enabled', {
          workspaceId,
          enabled,
        });
        if (!mountedRef.current || activeProjectRef.current !== scope) return;
        setState((prev) => upsertWorkspaceItem(prev, scope, updated));
        skipNextSyncRef.current = true;
        window.dispatchEvent(new Event(WORKSPACE_INSTRUCTIONS_CHANGED));
      } catch (e: unknown) {
        if (mountedRef.current && activeProjectRef.current === scope) {
          setState((prev) => withInstructionsError(prev, scope, String(e)));
        }
      } finally {
        if (mountedRef.current && toggleSeqRef.current === seq) setBusyProjectId(undefined);
      }
    },
    [projectId, mountedRef, activeProjectRef, skipNextSyncRef, setState],
  );

  return { busy: busyProjectId !== undefined && busyProjectId === projectId, toggle };
}

/** 项目内未移除 Workspace 的说明文件加载开关状态。 */
function useProjectWorkspaceInstructions(projectId: string | undefined, workspaceIdsKey: string, revision: number) {
  const [state, setState] = useState<WorkspaceInstructionsState>({ items: [] });
  const activeProjectRef = useRef(projectId);
  activeProjectRef.current = projectId;
  const mountedRef = useRef(true);
  const skipNextSyncRef = useRef(false);
  const syncRevision = useWorkspaceInstructionsEvent(skipNextSyncRef);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!projectId) {
      setState({ projectId: undefined, items: [], error: undefined });
      return;
    }
    let cancelled = false;
    void invoke<ProjectWorkspaceView[]>('list_project_workspaces', { projectId }).then(
      (items) => {
        if (!cancelled) setState({ projectId, items, error: undefined });
      },
      (e: unknown) => {
        if (!cancelled) setState((prev) => withInstructionsError(prev, projectId, String(e)));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [projectId, workspaceIdsKey, revision, syncRevision]);

  const { busy, toggle } = useWorkspaceInstructionsToggle(
    projectId,
    mountedRef,
    activeProjectRef,
    skipNextSyncRef,
    setState,
  );
  const sameProject = state.projectId === projectId;
  return {
    items: sameProject ? state.items : [],
    busy,
    error: sameProject ? state.error : undefined,
    toggle,
  };
}

function useProjectScopeMeta(project: ProjectView | null | undefined, workspace: WorkspaceView | null | undefined) {
  const projectId = project?.project.id;
  const workspaces = useMemo(
    () => project?.workspaces ?? (workspace ? [workspace] : []),
    [project?.workspaces, workspace],
  );
  const projectWorkspaceIds = useMemo(() => new Set(workspaces.map((w) => w.workspace.id)), [workspaces]);
  const workspaceIdsKey = useMemo(
    () =>
      workspaces
        .map((w) => w.workspace.id)
        .sort()
        .join('\0'),
    [workspaces],
  );
  return { projectId, workspaces, projectWorkspaceIds, workspaceIdsKey };
}

function useReviewSessionForTask(
  projectId: string | undefined,
  projectWorkspaceIds: ReadonlySet<string>,
  targetWorkspaceId: string | undefined,
  taskId: string | null,
  taskRuns: RunSummary[],
): ReviewSession {
  const reviewWorkspaceIds = useMemo(() => {
    const ids = new Set(projectWorkspaceIds);
    for (const run of taskRuns) {
      if (!projectId || run.projectId === projectId) ids.add(run.workspaceId);
    }
    return ids;
  }, [projectWorkspaceIds, taskRuns, projectId]);
  return useMemo(
    () => selectedReviewSession(taskRuns, targetWorkspaceId, taskId, reviewWorkspaceIds),
    [taskRuns, targetWorkspaceId, taskId, reviewWorkspaceIds],
  );
}

function useRunHostActions(
  setSelectionState: Dispatch<SetStateAction<RunSelectionState>>,
  projectId: string | undefined,
  runScopeId: string | undefined,
) {
  const selectSession = useCallback(
    (session: SessionSummary) => setSelectionState((prev) => selectSessionInState(prev, session.latestRun)),
    [setSelectionState],
  );
  const selectRun = useCallback(
    (run: Pick<RunSummary, 'id' | 'projectId' | 'sessionId' | 'taskId' | 'workspaceId'>) =>
      setSelectionState((prev) => selectSessionInState(prev, run)),
    [setSelectionState],
  );
  const focusRun = useCallback(
    (run: RunSummary) => setSelectionState((prev) => selectPinnedRunInState(prev, run)),
    [setSelectionState],
  );
  const startNewSession = useCallback(
    () => setSelectionState((prev) => startNewSessionInState(prev, projectId)),
    [setSelectionState, projectId],
  );
  const resetTask = useCallback(() => setSelectionState((prev) => resetTaskInState(prev)), [setSelectionState]);
  const recordAcceptedRun = useCallback(
    (run: RunSummary) => setSelectionState((prev) => recordAcceptedRunInState(prev, run)),
    [setSelectionState],
  );
  const selectTargetWorkspace = useCallback(
    (workspaceId: string) =>
      setSelectionState((prev) => setWorkspaceChoiceInState(prev, 'targetWorkspace', projectId, workspaceId)),
    [setSelectionState, projectId],
  );
  const setTraceWorkspaceFilter = useCallback(
    (workspaceId: string | null) =>
      setSelectionState((prev) => setWorkspaceChoiceInState(prev, 'traceWorkspaceFilter', projectId, workspaceId)),
    [setSelectionState, projectId],
  );
  const setTracePick = useCallback(
    (next: RunPick | ((current: RunPick) => RunPick)) =>
      setSelectionState((prev) => setTracePickInState(prev, runScopeId, next)),
    [setSelectionState, runScopeId],
  );
  return {
    selectSession,
    selectRun,
    focusRun,
    startNewSession,
    resetTask,
    recordAcceptedRun,
    selectTargetWorkspace,
    setTraceWorkspaceFilter,
    setTracePick,
  };
}

function useRunHostLists(
  projectId: string | undefined,
  targetWorkspaceId: string | undefined,
  traceWorkspaceFilter: string | null,
  revision: number,
) {
  const projectScopeKey = useMemo(
    () => runScopeKey(buildRunScope(projectId, null, targetWorkspaceId)),
    [projectId, targetWorkspaceId],
  );
  const runScope = useMemo(
    () => buildRunScope(projectId, traceWorkspaceFilter, targetWorkspaceId),
    [projectId, traceWorkspaceFilter, targetWorkspaceId],
  );
  const runScopeId = runScopeKey(runScope);
  const projectList = useScopedRunList(projectScopeKey, revision);
  const needsSeparateTraceList = projectId !== undefined && traceWorkspaceFilter !== null;
  const filteredTraceList = useScopedRunList(needsSeparateTraceList ? runScopeId : undefined, revision);
  const effectiveTraceList = needsSeparateTraceList ? filteredTraceList : projectList;
  return { runScope, runScopeId, projectList, effectiveTraceList };
}

function useToolCallJumpListener(
  setSelectionState: Dispatch<SetStateAction<RunSelectionState>>,
  setFocusToolCall: Dispatch<SetStateAction<{ id?: string; seq: number }>>,
  onToolCallJump?: (target: { run: RunSummary | null; toolCallId: string }) => void,
) {
  const onJumpRef = useRef(onToolCallJump);
  onJumpRef.current = onToolCallJump;
  useEffect(() => {
    const resolvedRuns = new Map<string, RunSummary>();
    return followToolCallJumps(
      window,
      (runId) =>
        invoke<RunDetail | null>('run_detail', { runId }).then((detail) => {
          const run = detail?.run ?? null;
          if (run) resolvedRuns.set(run.id, run);
          return run;
        }),
      (picked, toolCallId) => {
        const run = picked.run ? (resolvedRuns.get(picked.run) ?? null) : null;
        if (run) resolvedRuns.delete(run.id);
        setSelectionState((prev) => (run ? selectPinnedRunInState(prev, run) : applyPickedInState(prev, picked)));
        setFocusToolCall((prev) => ({ id: toolCallId, seq: prev.seq + 1 }));
        onJumpRef.current?.({ run, toolCallId });
      },
    );
  }, [setSelectionState, setFocusToolCall]);
}

function useHistoryHitJump(
  projectId: string | undefined,
  setSelectionState: Dispatch<SetStateAction<RunSelectionState>>,
) {
  const projectTrackerRef = useRef<ActiveProjectTracker | null>(null);
  if (projectTrackerRef.current === null) {
    projectTrackerRef.current = createActiveProjectTracker(projectId);
  }
  projectTrackerRef.current.syncProp(projectId);
  const resolverRef = useRef<ReturnType<typeof createHistoryHitResolver> | null>(null);

  useEffect(() => () => resolverRef.current?.cancel(), []);

  return useCallback(
    (
      hit: HistorySearchHit,
      projectActions: Pick<HistoryJumpDeps, 'unarchiveProject' | 'switchProject' | 'selectWorkspace'>,
    ) => {
      resolverRef.current?.cancel();
      const tracker = projectTrackerRef.current!;
      const resolver = createHistoryHitResolver(
        {
          getCurrentProjectId: () => tracker.current(),
          unarchiveProject: projectActions.unarchiveProject,
          switchProject: async (nextProjectId) => {
            const ok = await projectActions.switchProject(nextProjectId);
            if (ok) tracker.markSwitched(nextProjectId);
            return ok;
          },
          selectWorkspace: projectActions.selectWorkspace,
          readRunDetail: (runId) => invoke<RunDetail | null>('run_detail', { runId }),
          readTaskRuns: (taskId) => invoke<RunSummary[]>('task_runs', { taskId }),
        },
        (resolution) => {
          if (resolution.targetRun) {
            setSelectionState((prev) => selectPinnedRunInState(prev, resolution.targetRun!));
          }
        },
      );
      resolverRef.current = resolver;
      return resolver.open(hit);
    },
    [setSelectionState],
  );
}

/** 单一常驻共享 Run 宿主 Hook：供左侧会话树、对话主流（票 165）、右侧栏（票 168）与独立追踪页共用。 */
export function useRunHost({ project, workspace, onToolCallJump }: UseRunHostOptions): RunHost {
  const { live, clearLiveCache, readiness, revision, queueRevision, hostError, setHostError, refresh, refreshQueue } =
    useHostEvents();
  const [selectionState, setSelectionState] = useState<RunSelectionState>(initialRunSelectionState);
  const [focusToolCall, setFocusToolCall] = useState<{ id?: string; seq: number }>({ seq: 0 });

  const { projectId, workspaces, projectWorkspaceIds, workspaceIdsKey } = useProjectScopeMeta(project, workspace);
  const executionQueue = useExecutionQueue(projectId, queueRevision, setHostError, refreshQueue);
  const selectedTargetId =
    selectionState.targetWorkspace.projectId === projectId ? selectionState.targetWorkspace.workspaceId : undefined;
  const selector = useMemo(
    () => composerWorkspaceSelector(workspaces, selectedTargetId, workspace),
    [workspaces, selectedTargetId, workspace],
  );
  const targetWorkspace = selector.target;
  const traceWorkspaceFilter =
    selectionState.traceWorkspaceFilter.projectId === projectId
      ? selectionState.traceWorkspaceFilter.workspaceId
      : null;

  const { runScope, runScopeId, projectList, effectiveTraceList } = useRunHostLists(
    projectId,
    targetWorkspace?.workspace.id,
    traceWorkspaceFilter,
    revision,
  );
  const resolved = useMemo(
    () =>
      resolveRunSelection(selectionState, {
        projectId,
        workspaceId: targetWorkspace?.workspace.id,
        projectWorkspaceIds,
        traceScopeId: runScopeId,
        loadedRuns: projectList.state.list.runs,
        traceRuns: effectiveTraceList.state.list.runs,
      }),
    [
      selectionState,
      projectId,
      targetWorkspace?.workspace.id,
      projectWorkspaceIds,
      runScopeId,
      projectList.state.list.runs,
      effectiveTraceList.state.list.runs,
    ],
  );

  const detailState = useActiveRunDetail(resolved.activeDetailRunId, revision);
  const activeDetail = traceFor(detailState.detail, resolved.activeDetailRunId);
  const traceDetailState = useReconciledTraceDetail({
    activeDetailRunId: resolved.activeDetailRunId,
    activeDetail,
    detailState,
    traceActiveDetailRunId: resolved.traceActiveDetailRunId,
    traceWorkspaceFilter,
    revision,
  });
  const sessionTree = useMemo(
    () =>
      projectSessionTree({
        projectId,
        runs: projectList.state.list.runs,
        hasMore: projectList.state.hasMore,
        loading: projectList.state.loading,
        loadingMore: projectList.state.loadingMore,
        error: projectList.state.error,
        loadedDetail: activeDetail,
        pendingAccepted: resolved.pendingAccepted,
        pinnedRun: resolved.pinnedRun,
        lastPageAddedSessions: projectList.state.lastPageAddedSessions,
      }),
    [projectId, projectList.state, activeDetail, resolved.pendingAccepted, resolved.pinnedRun],
  );

  const taskRuns = useScopedTaskRuns(projectId, resolved.selectedTaskId, revision, setHostError);
  const reviewSession = useReviewSessionForTask(
    projectId,
    projectWorkspaceIds,
    targetWorkspace?.workspace.id,
    resolved.selectedTaskId,
    taskRuns,
  );
  const wsInstructions = useProjectWorkspaceInstructions(projectId, workspaceIdsKey, revision);
  const instructionsToggle = useMemo(
    () =>
      instructionsToggleView(
        targetWorkspace,
        wsInstructions.items,
        wsInstructions.busy,
        wsInstructions.error,
        selector.labels,
      ),
    [targetWorkspace, wsInstructions.items, wsInstructions.busy, wsInstructions.error, selector.labels],
  );
  const filterView = useMemo(
    () => runWorkspaceFilterOptions(workspaces, projectList.state.list.runs),
    [workspaces, projectList.state.list.runs],
  );
  const priceBookState = useSharedPriceBook();
  const actions = useRunHostActions(setSelectionState, projectId, runScopeId);
  const openHistoryHit = useHistoryHitJump(projectId, setSelectionState);
  const handleCleaned = useCallback(() => {
    clearLiveCache();
    setSelectionState((prev) => clearTransientRunsInState(setTracePickInState(prev, runScopeId, NO_PICK)));
    refresh();
  }, [clearLiveCache, runScopeId, refresh]);
  useToolCallJumpListener(setSelectionState, setFocusToolCall, onToolCallJump);

  return {
    projectId,
    workspaces,
    live,
    readiness,
    revision,
    hostError,
    setHostError,
    refresh,
    sessionTree,
    projectRuns: projectList.state.list.runs,
    projectHasMore: projectList.state.hasMore,
    loadMoreProjectRuns: projectList.loadMore,
    traceRuns: effectiveTraceList.state.list.runs,
    traceHasMore: effectiveTraceList.state.hasMore,
    traceLoadingMore: effectiveTraceList.state.loadingMore,
    traceError: effectiveTraceList.state.error,
    loadMoreTraceRuns: effectiveTraceList.loadMore,
    traceWorkspaceFilter,
    filterView,
    showWorkspaceBadge: selector.visible || filterView.shown,
    runScope,
    runScopeId,
    selectedSessionKey: resolved.selectedSessionKey,
    selectedSessionId: resolved.selectedSessionId,
    isNewSession: resolved.isNewSession,
    activeDetailRunId: resolved.activeDetailRunId,
    activeDetail,
    detailLoading: detailState.loading,
    detailError: detailState.error,
    traceActiveDetailRunId: resolved.traceActiveDetailRunId,
    traceActiveDetail: traceDetailState.detail,
    traceDetailLoading: traceDetailState.loading,
    traceDetailError: traceDetailState.error,
    selectedTaskId: resolved.selectedTaskId,
    taskRuns,
    reviewSession,
    tracePick: resolved.tracePick,
    selector,
    targetWorkspace,
    instructionsToggle,
    projectWorkspaces: wsInstructions.items,
    instructionsBusy: wsInstructions.busy,
    instructionsError: wsInstructions.error,
    toggleWorkspaceInstructions: wsInstructions.toggle,
    priceBookState,
    focusedToolCallId: focusToolCall.id,
    focusToolCallSeq: focusToolCall.seq,
    pendingAccepted: resolved.pendingAccepted,
    pinnedRun: resolved.pinnedRun,
    queuedRuns: executionQueue.queuedRuns,
    executionSettings: executionQueue.executionSettings,
    executionOccupancy: executionQueue.executionOccupancy,
    refreshQueue,
    reorderQueuedRun: executionQueue.reorderQueuedRun,
    cancelQueuedRun: executionQueue.cancelQueuedRun,
    confirmQueuedRun: executionQueue.confirmQueuedRun,
    setMaxConcurrentRuns: executionQueue.setMaxConcurrentRuns,
    handleCleaned,
    openHistoryHit,
    ...actions,
  };
}
