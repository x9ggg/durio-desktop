// 发送一句话、查看 Run 与其 Trace。展示的 Run、请求与响应全部经宿主命令从核心库／Blob 库读取。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  EVENT_RUN_CHANGED,
  EVENT_RUN_OUTPUT,
  type ApprovalAnswer,
  type ApprovalView,
  type AttemptRecords,
  type AttemptView,
  type ChangeBatchView,
  type ModelRequestView,
  type PriceBook,
  type ProjectView,
  type ProjectWorkspaceView,
  type RunDetail,
  type RunAcceptance,
  type RunControlAnswer,
  type RunControlView,
  type RunOutputUpdate,
  type RunPage,
  type RunReadiness,
  type RunSummary,
  type StopAnswer,
  type ToolCallRecords,
  type ToolCallView,
  type TurnSubmission,
  type TurnView,
  type WorkspaceRules,
  type WorkspaceView,
} from '@durio/protocol';
import {
  answerLine,
  canRevoke,
  decision,
  describeApproval,
  restartNote,
  revokeLine,
  rulesView,
  TEXT,
  type ToneText,
} from './approvalView.ts';
import { sendGateView, type Editor, type EditorState, type GatePurpose } from './editorView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import {
  acceptanceOutcome,
  attemptLabel,
  bindingFacts,
  canSend,
  composerTarget,
  credentialVersionLine,
  describeChangeBatch,
  DOT,
  describeToolCall,
  isolationLine,
  latestOnly,
  readinessLine,
  recordsText,
  requestSources,
  runRow,
  stopAnswerLine,
  submission,
  toolRecordsText,
  turnSubmission,
  turnText,
  traceFor,
  traceState,
  usageRows,
  type Submission,
} from './runView.ts';
import {
  controlAnswerLine,
  controlButtons,
  controlHistory,
  controlRequest,
  pauseLine,
  type ControlButton,
} from './pauseView.ts';
import { reconciledNote } from './recoveryView.ts';
import { RecoveryPanel } from './RecoveryPanel.tsx';
import { TOOLCHAIN_CHECKED } from './toolchainView.ts';
import { attemptCost, attemptCostLines } from './costView.ts';
import { PRICE_BOOK_CHANGED } from './PriceBookPanel.tsx';
import { WORKSPACE_INSTRUCTIONS_CHANGED } from './workspaceManagementView.ts';
import { selectedReviewSession, type ReviewSession } from './gitChangesView.ts';
import { followToolCallJumps, revealFocused } from './gitOperationLogView.ts';
import { TaskUsageCard, UsageCard } from './UsageCard.tsx';
import { LITERAL } from './literalInput.ts';
import { ContentCleanupBar } from './ContentCleanupBar.tsx';
import { CLEARED } from './contentCleanupView.ts';
import { TraceExportButton } from './TraceExportButton.tsx';
import {
  EMPTY_RUN_LIST,
  NO_PICK,
  isPicked,
  nearBottom,
  pickBefore,
  pickLine,
  readNextPage,
  rereadRunList,
  runScopeArgs,
  runScopeKey,
  selectionOf,
  togglePick,
  type RunList,
  type RunPick,
  type RunScope,
} from './runListView.ts';
import {
  EMPTY_PRICE_BOOK,
  followClearableContent,
  followEarliestRestorable,
  followPriceBook,
  followSelectedRunCount,
  followWorkspaceRules,
  type ClearableContentState,
  type EarliestRestorableState,
  type PriceBookState,
  type SelectedRunCountState,
  type WorkspaceRulesState,
} from './runsPanelView.ts';
import { requestUsage } from './usageView.ts';
import {
  attachmentLabel,
  composerTask,
  composerWorkspaceSelector,
  contentText,
  inProjectScope,
  instructionsToggleView,
  inWorkspace,
  resetTaskSelection,
  pickSelection,
  runWorkspaceFilterOptions,
  turnContextView,
  type ComposerWorkspaceSelector,
  type ContextBreakdown,
  type ContextRow,
  type ContextRowMeta,
  type InstructionsToggleView,
  type NextTurn,
  type Picked,
} from './turnContextView.ts';

/** 当前 Project 或 Workspace 的 Run 列表按页读取（票 132、票 148）：宿主有变化时从头重读已显示的页数，滚到底时读下一页。 */
function useRunList(
  projectId: string | undefined,
  workspaceId: string | undefined,
  workspaceFilter: string | null,
  revision: number,
  setError: (error: string) => void,
) {
  const [list, setList] = useState<RunList>(EMPTY_RUN_LIST);
  const shown = useRef(list);
  shown.current = list;
  const reads = useMemo(() => latestOnly<RunList>(), []);
  const scopeKey = projectId !== undefined ? `p:${projectId}:${workspaceFilter ?? ''}` : `w:${workspaceId ?? ''}`;
  const read = useCallback(
    (after: number | null) =>
      projectId !== undefined
        ? invoke<RunPage>('list_runs', { projectId, workspaceId: workspaceFilter, after })
        : invoke<RunPage>('list_runs', { projectId: null, workspaceId, after }),
    [projectId, workspaceId, workspaceFilter],
  );
  const pages = useRef(1);
  useEffect(() => {
    pages.current = 1;
    setList(EMPTY_RUN_LIST);
  }, [scopeKey]);
  useEffect(() => {
    if (projectId === undefined && workspaceId === undefined) return;
    reads(() => rereadRunList(read, pages.current), setList).catch((e: unknown) => setError(String(e)));
  }, [projectId, workspaceId, workspaceFilter, revision, read, reads, setError]);
  const more = useCallback(() => {
    const current = shown.current;
    if ((projectId === undefined && workspaceId === undefined) || current.next === null) return;
    reads(
      () => readNextPage(current, read),
      (next) => {
        pages.current = next.pages;
        setList(next);
      },
    ).catch((e: unknown) => setError(String(e)));
  }, [projectId, workspaceId, read, reads, setError]);
  return { runs: list.runs, more };
}

/** 票 148：项目内未移除 Workspace 的说明文件加载开关状态，支持在 TurnContext 区域即时切换并持久化。 */
function useProjectWorkspaceInstructions(projectId: string | undefined, workspaceIdsKey: string, revision: number) {
  const [state, setState] = useState<{ projectId?: string; items: ProjectWorkspaceView[]; error?: string }>({
    items: [],
  });
  const [busyProjectId, setBusyProjectId] = useState<string>();
  const [syncRevision, setSyncRevision] = useState(0);
  const activeProjectRef = useRef(projectId);
  activeProjectRef.current = projectId;
  const mountedRef = useRef(true);
  const toggleSeqRef = useRef(0);
  const skipNextSyncRef = useRef(false);
  useEffect(() => {
    mountedRef.current = true;
    const onChanged = () => {
      if (skipNextSyncRef.current) {
        skipNextSyncRef.current = false;
        return;
      }
      setSyncRevision((n) => n + 1);
    };
    window.addEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onChanged);
    return () => {
      mountedRef.current = false;
      window.removeEventListener(WORKSPACE_INSTRUCTIONS_CHANGED, onChanged);
    };
  }, []);

  useEffect(() => {
    if (!projectId) {
      setState({ projectId: undefined, items: [], error: undefined });
      return;
    }
    let cancelled = false;
    void invoke<ProjectWorkspaceView[]>('list_project_workspaces', { projectId }).then(
      (next) => {
        if (!cancelled) setState({ projectId, items: next, error: undefined });
      },
      (e: unknown) => {
        if (!cancelled) {
          setState((prev) => ({
            projectId,
            items: prev.projectId === projectId ? prev.items : [],
            error: String(e),
          }));
        }
      },
    );
    return () => {
      cancelled = true;
    };
  }, [projectId, workspaceIdsKey, revision, syncRevision]);

  const toggle = useCallback(
    async (workspaceId: string, enabled: boolean) => {
      const scope = projectId;
      const seq = ++toggleSeqRef.current;
      setBusyProjectId(scope);
      setState((prev) => ({
        projectId: scope,
        items: prev.projectId === scope ? prev.items : [],
        error: undefined,
      }));
      try {
        const updated = await invoke<ProjectWorkspaceView>('set_workspace_instructions_enabled', {
          workspaceId,
          enabled,
        });
        if (!mountedRef.current || activeProjectRef.current !== scope) return;
        setState((prev) => {
          const current = prev.projectId === scope ? prev.items : [];
          const exists = current.some((w) => w.workspace.id === updated.workspace.id);
          const items = exists
            ? current.map((w) => (w.workspace.id === updated.workspace.id ? updated : w))
            : [...current, updated];
          return { projectId: scope, items, error: undefined };
        });
        skipNextSyncRef.current = true;
        window.dispatchEvent(new Event(WORKSPACE_INSTRUCTIONS_CHANGED));
      } catch (e: unknown) {
        if (!mountedRef.current || activeProjectRef.current !== scope) return;
        setState((prev) => ({
          projectId: scope,
          items: prev.projectId === scope ? prev.items : [],
          error: String(e),
        }));
      } finally {
        if (mountedRef.current && toggleSeqRef.current === seq) {
          setBusyProjectId(undefined);
        }
      }
    },
    [projectId],
  );

  return {
    items: state.projectId === projectId ? state.items : [],
    busy: busyProjectId !== undefined && busyProjectId === projectId,
    error: state.projectId === projectId ? state.error : undefined,
    toggle,
  };
}

/** 一个 Task 的全部 Run（票 132），按 Task 向宿主读取：续作说明与本会话批次不依赖列表读到了哪一页。 */
function useTaskRuns(taskId: string | null, revision: number, setError: (error: string) => void) {
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const reads = useMemo(() => latestOnly<RunSummary[]>(), []);
  useEffect(() => {
    const read = taskId === null ? async () => [] : () => invoke<RunSummary[]>('task_runs', { taskId });
    reads(read, setRuns).catch((e: unknown) => setError(String(e)));
  }, [taskId, revision, reads, setError]);
  return runs;
}

/** 宿主的实时输出与派发条件；收到宿主事件后递增修订号，列表据此重新查询。 */
function useHostRuns() {
  const [live, setLive] = useState<Record<string, string>>({});
  const [readiness, setReadiness] = useState<RunReadiness>();
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState<string>();

  useEffect(() => {
    const refresh = () => setRevision((r) => r + 1);
    const ready = () => invoke<RunReadiness>('run_readiness').then(setReadiness, (e: unknown) => setError(String(e)));
    const subscriptions = [
      listen(EVENT_RUN_CHANGED, refresh),
      listen<RunOutputUpdate>(EVENT_RUN_OUTPUT, ({ payload }) =>
        setLive((current) => ({ ...current, [payload.runId]: payload.text })),
      ),
      listen(EVENT_GATEWAY_STATUS, () => void ready()),
    ];
    // 派发条件还取决于此刻的项目工具链：工具链面板核对之后、回到窗口时重新读取。
    const reread = () => void ready();
    window.addEventListener(TOOLCHAIN_CHECKED, reread);
    window.addEventListener('focus', reread);
    Promise.all(subscriptions).then(() => {
      refresh();
      void ready();
    });
    return () => {
      subscriptions.forEach((s) => void s.then((unlisten) => unlisten()));
      window.removeEventListener(TOOLCHAIN_CHECKED, reread);
      window.removeEventListener('focus', reread);
    };
  }, []);

  return { live, readiness, revision, error, setError, refresh: () => setRevision((r) => r + 1) };
}

/** `workspace` 是工作台的当前 Workspace；宿主拒绝受理时调用 `onRefused`，让工作台重新读取目录。 */
/** 发送任务前的未保存门控所需的编辑器（票 51）。 */
export type Buffers = { state: EditorState; editor: Editor; binding: MonacoBinding };

export function RunsPanel({
  workspace,
  project,
  buffers,
  next,
  onRefused,
  onReviewSession,
  onSelectedTask,
}: {
  workspace: WorkspaceView | null | undefined;
  project?: ProjectView | null;
  buffers: Buffers;
  next: NextTurn;
  onRefused: () => void;
  onReviewSession: (session: ReviewSession) => void;
  onSelectedTask?: (taskId: string | null) => void;
}) {
  const { live, readiness, revision, error, setError, refresh } = useHostRuns();
  // 下一输入继续的 Task（票 60、票 148）：同 Project 内跨 Workspace 续作保持选中，切换 Project 自动隔离。
  const [picked, setPicked] = useState<Picked>();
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
  // Composer 目标 Workspace 选择（票 148）：按 Project 隔离，切换只作用于下一 Run，不影响已在途 Run。
  const [targetChoice, setTargetChoice] = useState<{ projectId?: string; workspaceId?: string }>({});
  const selectedTargetId = targetChoice.projectId === projectId ? targetChoice.workspaceId : undefined;
  const selector = useMemo(
    () => composerWorkspaceSelector(workspaces, selectedTargetId, workspace),
    [workspaces, selectedTargetId, workspace],
  );
  const targetWorkspace = selector.target;
  // Run 列表按工作目录筛选（全部 / 单 Workspace，票 148）。
  const [filterChoice, setFilterChoice] = useState<{ projectId?: string; workspaceId: string | null }>({
    workspaceId: null,
  });
  const workspaceFilter = filterChoice.projectId === projectId ? filterChoice.workspaceId : null;
  const list = useRunList(projectId, targetWorkspace?.workspace.id, workspaceFilter, revision, setError);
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
  const filterView = useMemo(() => runWorkspaceFilterOptions(workspaces, list.runs), [workspaces, list.runs]);
  const showWorkspaceBadge = selector.visible || filterView.shown;

  const {
    runs,
    task,
    run: selected,
  } = projectId !== undefined
    ? inProjectScope(list.runs, projectId, workspaceFilter, picked, projectWorkspaceIds)
    : inWorkspace(list.runs, targetWorkspace?.workspace.id, picked);
  useEffect(() => onSelectedTask?.(task), [onSelectedTask, task]);

  const taskRuns = useTaskRuns(task, revision, setError);
  const reviewWorkspaceIds = useMemo(() => {
    const ids = new Set(projectWorkspaceIds);
    for (const run of taskRuns) {
      if (!projectId || run.projectId === projectId) ids.add(run.workspaceId);
    }
    return ids;
  }, [projectWorkspaceIds, taskRuns, projectId]);
  const reviewSession = useMemo(
    () => selectedReviewSession(taskRuns, targetWorkspace?.workspace.id, task, reviewWorkspaceIds),
    [taskRuns, targetWorkspace?.workspace.id, task, reviewWorkspaceIds],
  );
  useEffect(() => onReviewSession(reviewSession), [onReviewSession, reviewSession]);
  const select = (owner: string, run: string, nextTask: string | null, ownerProjectId?: string) =>
    setPicked({ workspaceId: owner, projectId: ownerProjectId ?? projectId, run, task: nextTask });
  // 提交历史与「操作记录」的跳转（票 100）：选中该 Run 与 Task，并把该 ToolCall 滚到视野内。
  const [focus, setFocus] = useState<string>();
  useEffect(
    () =>
      followToolCallJumps(
        window,
        (runId) => invoke<RunDetail | null>('run_detail', { runId }).then((detail) => detail?.run ?? null),
        (next, toolCallId) => {
          setPicked(next);
          setFocus(toolCallId);
        },
      ),
    [],
  );
  const rulesWorkspaceId = workspaceFilter ?? targetWorkspace?.workspace.id;
  // 票 148：「全部工作目录」（workspaceFilter === null）时以整个 Project 为作用域，覆盖全部工作目录（含已软移除目录的历史 Run），
  // 绝不静默钉死在 targetWorkspace 上而丢弃兄弟工作目录的 Run。
  const runScope: RunScope | undefined =
    projectId !== undefined
      ? { projectId, workspaceId: workspaceFilter }
      : targetWorkspace
        ? { projectId: null, workspaceId: targetWorkspace.workspace.id }
        : undefined;
  const runScopeId = runScopeKey(runScope);
  // 将选法绑定到当前列表作用域：切换项目或工作目录筛选的同一帧立即归零，避免旧选择短暂落到新作用域上。
  const [pickState, setPickState] = useState<{ scopeId?: string; pick: RunPick }>({
    scopeId: runScopeId,
    pick: NO_PICK,
  });
  const pick = pickState.scopeId === runScopeId ? pickState.pick : NO_PICK;
  const setPick = useCallback(
    (next: RunPick | ((current: RunPick) => RunPick)) => {
      setPickState((prev) => {
        const current = prev.scopeId === runScopeId ? prev.pick : NO_PICK;
        return { scopeId: runScopeId, pick: typeof next === 'function' ? next(current) : next };
      });
    },
    [runScopeId],
  );

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">发送一句话</h2>
      <Composer
        readiness={readiness}
        workspace={targetWorkspace}
        selector={selector}
        onSelectWorkspace={(wsId) => setTargetChoice({ projectId, workspaceId: wsId })}
        instructionsToggle={instructionsToggle}
        onToggleInstructions={(wsId, enabled) => void wsInstructions.toggle(wsId, enabled)}
        buffers={buffers}
        next={next}
        task={{ id: task, line: composerTask(taskRuns, task), reset: () => setPicked(resetTaskSelection) }}
        onStarted={(wsId, runId, startedTaskId) => select(wsId, runId, startedTaskId, projectId)}
        onRefused={onRefused}
      />
      <ErrorLine error={error} />
      <RulesList workspaceId={rulesWorkspaceId} revision={revision} />
      {filterView.shown && (
        <div className="mt-3 flex flex-wrap items-center gap-2 text-xs text-body">
          <label className="flex items-center gap-2">
            工作目录筛选
            <select
              aria-label="按工作目录筛选 Run"
              value={workspaceFilter ?? ''}
              onChange={(e) => setFilterChoice({ projectId, workspaceId: e.target.value || null })}
              className="rounded-md border border-line bg-base px-2 py-1 text-xs text-primary"
            >
              {filterView.options.map((opt) => (
                <option key={opt.value || '__all__'} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}
      <RunPickBar
        projectId={runScope?.projectId ?? null}
        workspaceId={runScope?.workspaceId ?? null}
        pick={pick}
        onPick={setPick}
      />
      <ContentCleanupBar
        key={runScopeId ?? ''}
        projectId={runScope?.projectId ?? null}
        workspaceId={runScope?.workspaceId ?? null}
        pick={pick}
        onCleaned={() => {
          setPick(NO_PICK);
          refresh();
        }}
      />
      <ul
        aria-label="Run 列表"
        onScroll={(e) => nearBottom(e.currentTarget) && list.more()}
        className="mt-2 flex max-h-[60vh] flex-col gap-2 overflow-y-auto"
      >
        {runs.map((run) => (
          <RunRow
            key={run.id}
            row={runRow(run, live[run.id], run.id === selected, showWorkspaceBadge)}
            run={run}
            picked={isPicked(pick, run)}
            onPick={() => setPick((current) => togglePick(current, run.id))}
            onSelect={() => select(run.workspaceId, run.id, run.taskId, run.projectId || projectId)}
          />
        ))}
      </ul>
      <RunTrace
        runId={selected}
        revision={revision}
        focus={focus}
        projectWorkspaces={wsInstructions.items}
        instructionsBusy={wsInstructions.busy}
        instructionsError={wsInstructions.error}
        onToggleInstructions={(wsId, enabled) => void wsInstructions.toggle(wsId, enabled)}
      />
    </section>
  );
}

function ErrorLine({ error }: { error?: string }) {
  return error ? <p className="mt-2 text-sm text-err">{error}</p> : null;
}

/** 提交一次输入；成功返回受理的 Run 与其 Task（重复提交为原 Run），失败返回宿主给出的原因。 */
async function submitRun(submission: TurnSubmission): Promise<{ runId?: string; taskId?: string; error?: string }> {
  try {
    return acceptanceOutcome(await invoke<RunAcceptance>('start_run', { submission }));
  } catch (err) {
    return { error: String(err) };
  }
}

/** 本次启动的隔离自检结果。 */
function IsolationLine({ readiness }: { readiness: RunReadiness | undefined }) {
  const line = isolationLine(readiness);
  if (!line) return null;
  return (
    <p className="flex items-start gap-2 text-xs text-body">
      <span className={`mt-1 size-2 shrink-0 rounded-full ${DOT[line.tone]}`} />
      <span className="break-all">{line.text}</span>
    </p>
  );
}

/** 发送框继续的 Task：身份、说明与「新任务」。 */
type ComposerTask = { id: string | null; line: ReturnType<typeof composerTask>; reset: () => void };

function Composer(props: {
  readiness?: RunReadiness;
  workspace: WorkspaceView | null | undefined;
  selector: ComposerWorkspaceSelector;
  onSelectWorkspace: (workspaceId: string) => void;
  instructionsToggle: InstructionsToggleView;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
  buffers: Buffers;
  next: NextTurn;
  task: ComposerTask;
  onStarted: (workspaceId: string, runId: string, taskId: string) => void;
  onRefused: () => void;
}) {
  const {
    readiness,
    workspace,
    selector,
    onSelectWorkspace,
    instructionsToggle,
    onToggleInstructions,
    buffers,
    next,
    task,
  } = props;
  const { input, edit: setInput } = next;
  const [error, setError] = useState<string>();
  // 没有收到受理答复的提交：重试同一内容时沿用它的幂等键。
  const pending = useRef<Submission>(undefined);
  const target = composerTarget(workspace);

  const send = async (decision: string | undefined) => {
    const content = { workspaceId: target.id, input, taskId: task.id, attachments: next.attachments };
    const attempt = submission(pending.current, content, () => crypto.randomUUID());
    pending.current = attempt;
    const result = await submitRun(turnSubmission(target.id, attempt, decision));
    setError(result.error);
    if (result.runId) {
      pending.current = undefined;
      next.clear();
      props.onStarted(target.id!, result.runId, result.taskId!);
    } else {
      props.onRefused();
    }
  };
  // 票 148 Q5：只检查目标 Workspace 与显式附件的未保存缓冲，不拦无关兄弟 Workspace 的脏草稿。
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void buffers.editor.send(send, undefined, {
      targetWorkspaceId: target.id,
      attachments: next.attachments,
    });
  };
  const choose = (choice: 'save' | 'diskOnly' | 'cancel') =>
    buffers.editor.resolveSend(choice, (key) => buffers.binding.snapshot(key));

  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <SendGate buffers={buffers} choose={(choice) => void choose(choice)} />
      <p className="rounded-md bg-subtle px-3 py-2 text-xs text-body">{readinessLine(readiness)}</p>
      <IsolationLine readiness={readiness} />
      {selector.visible ? (
        <div className="flex flex-wrap items-center gap-2 text-xs text-body">
          <label className="flex items-center gap-2">
            目标工作目录
            <select
              aria-label="下一 Run 的目标工作目录"
              value={target.id ?? ''}
              onChange={(e) => onSelectWorkspace(e.target.value)}
              className="rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary"
            >
              {selector.options.map((opt) => (
                <option key={opt.id} value={opt.id}>
                  {opt.label}
                  {opt.available ? '' : '（不可用）'}
                </option>
              ))}
            </select>
          </label>
          <span className="font-mono break-all text-muted">{target.line}</span>
          <span className="text-muted">切换仅影响下一 Run，不打断已在途执行</span>
        </div>
      ) : (
        <p className="font-mono text-xs break-all text-muted">工作目录 · {target.line}</p>
      )}
      <NextTurnLine
        next={next}
        task={task}
        buffers={buffers}
        multiWorkspace={selector.visible}
        workspaceLabels={selector.labels}
        instructionsToggle={instructionsToggle}
        onToggleInstructions={onToggleInstructions}
      />
      <div className="flex gap-2">
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="对 Pi 说一句话"
          className="flex-1 rounded-md border border-line bg-base px-3 py-1.5 text-sm text-primary outline-none focus:border-brand"
        />
        <button
          type="submit"
          disabled={!canSend(input, readiness, workspace)}
          className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          发送
        </button>
        <button type="button" onClick={next.clear} className="rounded-md border border-line px-2 py-1 text-xs">
          清空草稿
        </button>
      </div>
      <ErrorLine error={error} />
    </form>
  );
}

/** 下一 Turn：继续哪个任务、加入的附件（可移除）、Turn 上下文说明文件开关，以及把当前编辑器选区加入（票 60、票 148）。 */
function NextTurnLine({
  next,
  task,
  buffers,
  multiWorkspace,
  workspaceLabels,
  instructionsToggle,
  onToggleInstructions,
}: {
  next: NextTurn;
  task: ComposerTask;
  buffers: Buffers;
  multiWorkspace: boolean;
  workspaceLabels: ReadonlyMap<string, string>;
  instructionsToggle: InstructionsToggleView;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
}) {
  const [problem, setProblem] = useState<string>();
  const addSelection = () => {
    const picked = pickSelection(buffers.state, buffers.binding.selection(), multiWorkspace);
    setProblem(picked.problem);
    next.attach(picked.attachment);
  };
  const button = 'shrink-0 rounded-md border border-line px-2 py-1 text-xs whitespace-nowrap disabled:opacity-50';
  return (
    <div className="flex flex-col gap-1 text-xs">
      <p className="flex items-center gap-2 text-body">
        <span className="break-all">{task.line.line}</span>
        <button type="button" disabled={!task.line.continuing} onClick={task.reset} className={button}>
          新任务
        </button>
        <button type="button" onClick={addSelection} className={button}>
          加入编辑器选区
        </button>
      </p>
      {instructionsToggle.shown && instructionsToggle.workspaceId && (
        <div className="flex flex-wrap items-center gap-2 rounded-md bg-subtle px-2.5 py-1.5 text-xs text-body">
          <label className="flex items-center gap-1.5 font-medium text-primary">
            <input
              type="checkbox"
              aria-label={`为工作目录 ${instructionsToggle.label} 加载说明文件`}
              checked={instructionsToggle.enabled}
              disabled={instructionsToggle.busy}
              onChange={(e) => onToggleInstructions(instructionsToggle.workspaceId!, e.target.checked)}
            />
            Turn 上下文 · {instructionsToggle.label} 说明文件（AGENTS.md / CLAUDE.md）
          </label>
          <span className="text-muted">{instructionsToggle.statusText}</span>
          <span className="text-muted">{instructionsToggle.note}</span>
          <ErrorLine error={instructionsToggle.error} />
        </div>
      )}
      <ul aria-label="下一 Turn 的附件" className="flex flex-wrap gap-1 font-mono">
        {next.attachments.map((attachment, index) => {
          const label = attachmentLabel(attachment, multiWorkspace ? workspaceLabels : undefined);
          const wsKey = attachment.kind === 'gitConflicts' ? '' : (attachment.workspaceId ?? '');
          return (
            <li key={`${wsKey}:${label}`} className="flex items-center gap-1 rounded bg-subtle px-2 py-0.5">
              <span className="break-all">{label}</span>
              <button type="button" aria-label="移除" onClick={() => next.remove(index)} className="text-muted">
                ×
              </button>
            </li>
          );
        })}
      </ul>
      <ErrorLine error={problem} />
    </div>
  );
}

/** 未保存门控：未保存文件清单与三选（保存／另存／只用磁盘版），以及取消（票 51）；票 97 的切换分支沿用。 */
export function SendGate({
  buffers,
  choose,
  purpose,
}: {
  buffers: Buffers;
  choose: (c: 'save' | 'diskOnly' | 'cancel') => void;
  purpose?: GatePurpose;
}) {
  const view = sendGateView(buffers.state, purpose);
  if (!view) return null;
  const button = 'rounded-md border border-line px-2 py-1 text-xs';
  return (
    <div
      role="alertdialog"
      aria-label="未保存的文件"
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-sm"
    >
      <p className="text-primary">{view.text}</p>
      <ul className="flex flex-col gap-1 font-mono text-xs">
        {view.files.map((f) => (
          <li key={f.key} className="flex items-center gap-2">
            <span className="break-all">{f.name}</span>
            <button type="button" onClick={() => void buffers.editor.gateSaveAs(f.key)} className={button}>
              另存为…
            </button>
          </li>
        ))}
      </ul>
      <p className="text-err empty:hidden">{view.problem}</p>
      <div className="flex flex-wrap justify-end gap-2">
        <button type="button" onClick={() => choose('cancel')} className={button}>
          {view.choices.cancel}
        </button>
        <button type="button" onClick={() => choose('diskOnly')} className={button}>
          {view.choices.diskOnly}
        </button>
        <button type="button" onClick={() => choose('save')} className={button}>
          {view.choices.save}
        </button>
      </div>
    </div>
  );
}

/**
 * Run 列表的选法（票 132／134）：逐个勾选，或某日期之前的全部；后者的个数只在选择条件变化时由宿主求出，
 * 不随每次 `EVENT_RUN_CHANGED`（`revision`）或翻页重算。翻页期间有新 Run 写入时的行为见 `followSelectedRunCount`。
 */
function RunPickBar(props: {
  projectId?: string | null;
  workspaceId?: string | null;
  pick: RunPick;
  onPick: (pick: RunPick) => void;
}) {
  const { projectId = null, workspaceId = null, pick } = props;
  const scopeKey = runScopeKey({ projectId, workspaceId });
  const [countState, setCountState] = useState<SelectedRunCountState>({
    workspaceId: undefined,
    date: undefined,
    count: undefined,
    error: undefined,
  });
  const counter = useMemo(
    () =>
      followSelectedRunCount(
        (scope, selection) => invoke<number>('count_selected_runs', { ...runScopeArgs(scope), selection }),
        setCountState,
      ),
    [],
  );
  const date = pick.kind === 'before' ? pick.date : '';
  useEffect(() => {
    void counter.sync(scopeKey, pickBefore(date));
  }, [counter, scopeKey, date]);
  useEffect(() => () => counter.cancel(), [counter]);
  const sameSelection = countState.workspaceId === scopeKey && countState.date === date;
  const line = pickLine(pick, sameSelection ? countState.count : undefined);
  const countError = sameSelection ? countState.error : undefined;
  return (
    <div className="mt-4 flex flex-wrap items-center gap-2 text-xs text-body">
      <label className="flex items-center gap-1">
        选择此日期之前的全部
        <input
          type="date"
          {...LITERAL}
          aria-label="选择此日期之前的全部 Run"
          value={date}
          onChange={(e) => props.onPick(pickBefore(e.target.value))}
          className="rounded-md border border-line bg-base px-2 py-0.5"
        />
      </label>
      <span>{line}</span>
      {countError && <span className="text-err">{countError}</span>}
      {line && (
        <button
          type="button"
          onClick={() => props.onPick(NO_PICK)}
          className="rounded-md border border-line px-2 py-0.5"
        >
          取消选择
        </button>
      )}
      <TraceExportButton projectId={projectId} workspaceId={workspaceId} selection={selectionOf(pick)} />
    </div>
  );
}

function RunRow(props: {
  row: ReturnType<typeof runRow>;
  run: RunSummary;
  picked: boolean;
  onPick: () => void;
  onSelect: () => void;
}) {
  const { row, run } = props;
  return (
    <li
      onClick={props.onSelect}
      onKeyDown={(e) => {
        if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault();
          props.onSelect();
        }
      }}
      data-selected={row.selected}
      className="cursor-pointer rounded-md bg-subtle px-3 py-2 data-[selected=true]:ring-1 data-[selected=true]:ring-brand"
    >
      <p className="flex items-start gap-2 text-sm">
        <input
          type="checkbox"
          aria-label="选中此 Run"
          checked={props.picked}
          onClick={(e) => e.stopPropagation()}
          onChange={props.onPick}
          className="mt-1 shrink-0"
        />
        <span className={`mt-1.5 size-2 shrink-0 rounded-full ${row.dot}`} />
        <span className="shrink-0 font-medium text-primary">{row.label}</span>
        <span className="shrink-0 text-xs text-muted">{turnText(run.turnSeq)}</span>
        {row.workspaceBadge && (
          <span className="shrink-0 rounded border border-line px-1.5 py-0.5 font-mono text-xs text-body">
            {row.workspaceBadge.label}
            {row.workspaceBadge.removed ? ' · 已移除' : ''}
          </span>
        )}
        <span className="truncate text-muted">{row.input}</span>
        <StopButton runId={run.id} canStop={row.canStop} />
      </p>
      <p className="mt-1 whitespace-pre-wrap text-sm text-body">{row.output}</p>
      <p className="mt-1 text-xs text-muted">{row.note}</p>
      <RebuildNote text={reconciledNote(run, row.selected)} />
    </li>
  );
}

/** 票 72：宿主重开后结束的 Run——原执行不能重连，继续即以新 Run 重建。 */
function RebuildNote({ text }: { text: string | null }) {
  return text ? <p className="mt-1 text-xs text-active">{text}</p> : null;
}

/** 票 59：停止执行中的 Run；结果以宿主答复为准，Run 的实际状态随后从宿主重新读取。 */
function StopButton({ runId, canStop }: { runId: string; canStop: boolean }) {
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const stop = (e: React.MouseEvent) => {
    e.stopPropagation();
    void invoke<StopAnswer>('stop_run', { runId })
      .then(stopAnswerLine, (err: unknown) => ({
        tone: 'err' as const,
        text: String(err),
      }))
      .then(setReply);
  };
  return (
    <span className="ml-auto flex shrink-0 items-center gap-2 text-xs">
      <span className={`empty:hidden ${TEXT[reply.tone]}`}>{reply.text}</span>
      {canStop ? (
        <button type="button" onClick={stop} className="rounded border border-line px-2 py-0.5 text-err">
          停止
        </button>
      ) : null}
    </span>
  );
}

/** 选中 Run 的 Provider Binding 与逐次模型调用；Run 有变化时重新从宿主读取。 */
function RunTrace({
  runId,
  revision,
  focus,
  projectWorkspaces,
  instructionsBusy,
  instructionsError,
  onToggleInstructions,
}: {
  runId?: string;
  revision: number;
  focus?: string;
  projectWorkspaces: ProjectWorkspaceView[];
  instructionsBusy: boolean;
  instructionsError?: string;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
}) {
  const [detail, setDetail] = useState<RunDetail | null>();
  const [detailError, setDetailError] = useState<string>();
  const read = useMemo(() => latestOnly<RunDetail | null>(), []);

  useEffect(() => {
    let active = true;
    setDetailError(undefined);
    if (!runId) return;
    void read(
      () => invoke<RunDetail | null>('run_detail', { runId }),
      (next) => {
        if (active) setDetail(next);
      },
    ).catch((e: unknown) => {
      if (active) setDetailError(String(e));
    });
    return () => {
      active = false;
    };
  }, [runId, revision, read]);
  const { book, error: bookError } = usePriceBook();

  const shown = traceFor(detail, runId);
  return (
    <>
      <ErrorLine error={detailError ?? bookError} />
      {shown ? (
        <TraceDetail
          detail={shown}
          revision={revision}
          book={book}
          focus={focus}
          projectWorkspaces={projectWorkspaces}
          instructionsBusy={instructionsBusy}
          instructionsError={instructionsError}
          onToggleInstructions={onToggleInstructions}
        />
      ) : null}
    </>
  );
}

/** 票 75：参考价格规则与汇率；只在挂载与模型服务面板保存新版本时重新读取，不随 `revision` 重复读取。 */
function usePriceBook(): PriceBookState {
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

/** 按需展开且会在内容清理后失效的原文／记录状态；`cleared` 为 true 时立即清掉并丢弃在途读取。 */
function useClearableContent<T>(cleared: boolean) {
  const [state, setState] = useState<ClearableContentState<T>>({ value: undefined, error: undefined });
  const controller = useMemo(() => followClearableContent<T>(setState), []);
  useEffect(() => {
    controller.setCleared(cleared);
  }, [controller, cleared]);
  useEffect(() => () => controller.cancel(), [controller]);
  return {
    value: cleared ? undefined : state.value,
    error: cleared ? undefined : state.error,
    load: (read: () => Promise<T>) => void controller.load(read),
  };
}

function TraceDetail({
  detail,
  revision,
  book,
  focus,
  projectWorkspaces,
  instructionsBusy,
  instructionsError,
  onToggleInstructions,
}: {
  detail: RunDetail;
  revision: number;
  book: PriceBook;
  focus?: string;
  projectWorkspaces: ProjectWorkspaceView[];
  instructionsBusy: boolean;
  instructionsError?: string;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
}) {
  const attempts = detail.modelRequests.flatMap((r) => r.attempts);
  const scope = detail.binding;
  // 票 129：内容已清理的 Run 只剩骨架，原内容处显示「内容已清理」，不再提供查看。
  const cleared = detail.run.contentClearedAt !== null;
  const runWorkspace = projectWorkspaces.find((w) => w.workspace.id === detail.run.workspaceId);
  return (
    <div className="mt-4 flex flex-col gap-3 border-t border-line pt-4">
      <RunControls key={detail.run.id} run={detail.run} controls={detail.controls} />
      <RecoveryPanel runId={detail.run.id} revision={revision} />
      <h3 className="text-sm font-semibold text-primary">Trace · {traceState(detail.run, attempts)}</h3>
      <Facts facts={bindingFacts(detail.binding)} />
      <TaskUsageCard run={detail.run} revision={revision} book={book} />
      <TurnContextCard
        runId={detail.run.id}
        targetWorkspaceId={detail.run.workspaceId}
        targetWorkspaceLabel={detail.run.workspaceLabel}
        targetWorkspaceRemoved={detail.run.workspaceRemoved}
        instructionsEnabled={runWorkspace ? !runWorkspace.instructionsDisabled : undefined}
        instructionsBusy={instructionsBusy}
        instructionsError={instructionsError}
        onToggleInstructions={onToggleInstructions}
        turn={detail.turn}
        cleared={cleared}
      />
      {detail.approvals.map((approval) => (
        <ApprovalCard key={approval.id} approval={approval} tools={detail.toolCalls} run={detail.run} />
      ))}
      {detail.changeBatches.length > 0 ? (
        <EarliestRestorable workspaceId={detail.run.workspaceId} revision={revision} />
      ) : null}
      {detail.changeBatches.map((batch) => (
        <ChangeBatchCard key={`${batch.id}:${batch.pinned}`} batch={batch} />
      ))}
      {detail.toolCalls.map((tool) => (
        <ToolCallCard
          key={tool.id}
          tool={tool}
          requests={detail.modelRequests}
          restart={restartNote(tool, detail.approvals)}
          focused={tool.id === focus}
          cleared={cleared}
        />
      ))}
      {detail.modelRequests.map((request) => (
        <div key={request.id} className="flex flex-col gap-2">
          <p className="text-xs font-medium text-primary">
            模型调用 #{request.seq} <span className="text-muted">{requestSources(request, detail.toolCalls)}</span>
          </p>
          <UsageCard summary={requestUsage(request, scope, book)} />
          {request.attempts.map((attempt) => (
            <AttemptCard
              key={attempt.id}
              attempt={attempt}
              cost={attemptCostLines(attemptCost(attempt, scope, book))}
              cleared={cleared}
            />
          ))}
        </div>
      ))}
    </div>
  );
}

/** 触发本 Run 的 Turn 的上下文记录：来源、版本与是否交给了模型；交出的内容从宿主读回（票 60、票 148）。 */
function TurnContextCard({
  runId,
  targetWorkspaceId,
  targetWorkspaceLabel,
  targetWorkspaceRemoved,
  instructionsEnabled,
  instructionsBusy,
  instructionsError,
  onToggleInstructions,
  turn,
  cleared,
}: {
  runId: string;
  targetWorkspaceId: string;
  targetWorkspaceLabel: string;
  targetWorkspaceRemoved: boolean;
  instructionsEnabled?: boolean;
  instructionsBusy: boolean;
  instructionsError?: string;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
  turn: TurnView;
  cleared: boolean;
}) {
  const view = turnContextView(turn, cleared, targetWorkspaceId);
  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="font-medium text-primary">
          Turn 上下文
          {targetWorkspaceLabel ? ` · ${targetWorkspaceLabel}${targetWorkspaceRemoved ? '（已移除）' : ''}` : ''}
        </p>
        {!targetWorkspaceRemoved && instructionsEnabled !== undefined && (
          <label className="flex items-center gap-1.5 text-body">
            <input
              type="checkbox"
              aria-label={`Trace 中切换 ${targetWorkspaceLabel} 说明文件加载`}
              checked={instructionsEnabled}
              disabled={instructionsBusy}
              onChange={(e) => onToggleInstructions(targetWorkspaceId, e.target.checked)}
            />
            下一 Run 加载该工作目录说明文件
          </label>
        )}
      </div>
      <ErrorLine error={instructionsError} />
      {view.breakdown.shown && <ContextBreakdownBar breakdown={view.breakdown} />}
      {view.notes.map((note) => (
        <p key={note} className="text-muted">
          {note}
        </p>
      ))}
      <ul className="mt-1 flex flex-col gap-2">
        {view.rows.map((row) => (
          <ContextRowView
            key={`${runId}:${row.ordinal}`}
            runId={runId}
            row={row}
            meta={view.rowMeta[row.ordinal]}
            cleared={cleared}
          />
        ))}
      </ul>
    </div>
  );
}

function ContextBreakdownBar({ breakdown }: { breakdown: ContextBreakdown }) {
  return (
    <div data-testid="context-breakdown" className="mt-2 rounded border border-line bg-raised px-2.5 py-2 text-[11px]">
      <p className="font-medium text-primary">{breakdown.summaryText}</p>
      {breakdown.buckets.length > 0 && (
        <ul className="mt-1.5 flex flex-wrap gap-1.5">
          {breakdown.buckets.map((bucket) => (
            <li
              key={bucket.role}
              data-role={bucket.role}
              className="rounded border border-line bg-subtle px-2 py-0.5 text-body"
            >
              <span className="font-medium text-primary">{bucket.label}</span>
              <span className="text-muted">
                {' '}
                · {bucket.bytes.toLocaleString('en-US')} 字节 · ≈ {bucket.estimatedTokens.toLocaleString('en-US')}{' '}
                tokens
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function ContextRowView({
  runId,
  row,
  meta,
  cleared,
}: {
  runId: string;
  row: ContextRow;
  meta?: ContextRowMeta;
  cleared: boolean;
}) {
  const content = useClearableContent<string>(cleared);
  const open = () =>
    content.load(() =>
      invoke<string | null>('turn_context_content', { runId, ordinal: row.ordinal }).then(contentText),
    );
  return (
    <li className="flex flex-col gap-1" data-role={meta?.role} data-trigger-path={meta?.triggerPath}>
      <p className="flex flex-wrap items-center gap-2">
        <span className={`size-2 shrink-0 rounded-full ${DOT[row.tone]}`} />
        <span className="font-mono break-all text-primary">{row.title}</span>
        {meta?.estimatedTokens !== undefined && (
          <span className="rounded border border-line bg-raised px-1.5 py-0.5 font-mono text-[11px] text-muted">
            ≈ {meta.estimatedTokens.toLocaleString('en-US')} tokens
          </span>
        )}
      </p>
      <p className="break-all text-muted">{row.detail}</p>
      <button hidden={!row.viewable} type="button" onClick={open} className="self-start text-brand underline">
        查看交给模型的内容
      </button>
      <ErrorLine error={content.error} />
      <pre
        hidden={content.value === undefined}
        className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body"
      >
        {content.value}
      </pre>
    </li>
  );
}

/** 选中 Run 的暂停与继续（票 58）：宿主记录的暂停两态、可用的控制、本次答复与全部控制请求。 */
function RunControls({ run, controls }: { run: RunSummary; controls: RunControlView[] }) {
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const press = (button: ControlButton) =>
    void sendControl(run.id, button).then((next) => {
      if (active.current) setReply(next);
    });
  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <PauseState run={run} />
      <div className="mt-2 flex gap-2 empty:hidden">
        {controlButtons(run).map((button) => (
          <button
            key={button.kind}
            type="button"
            onClick={() => press(button)}
            className="rounded border border-line px-2 py-1"
          >
            {button.label}
          </button>
        ))}
      </div>
      <p className={`mt-1 empty:hidden ${TEXT[reply.tone]}`}>{reply.text}</p>
      <ul className="mt-1 text-[11px]">
        {controlHistory(controls).map((line, i) => {
          const item = controls[i];
          const key = item ? `${item.requestedAt}:${item.kind}:${item.pauseId ?? ''}:${line.text}` : line.text;
          return (
            <li key={key} className={TEXT[line.tone]}>
              {line.text}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** 把控制请求交给宿主；返回宿主的处理结果或失败原因。 */
function sendControl(runId: string, button: ControlButton): Promise<ToneText> {
  const { command, args } = controlRequest(runId, button, () => crypto.randomUUID());
  return invoke<RunControlAnswer>(command, args).then(
    (answer) => controlAnswerLine(button.kind, answer),
    (e: unknown) => ({ tone: 'err', text: String(e) }),
  );
}

function PauseState({ run }: { run: RunSummary }) {
  const line = pauseLine(run);
  if (!line) return null;
  return (
    <>
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[line.tone]}`} />
        {line.label}
      </p>
      <p className="mt-1 text-body">{line.detail}</p>
    </>
  );
}

/** 批次区顶部的「最早可恢复到」（票 127）：Workspace 此刻的事实，按身份向宿主读取，不随 Run 记录保存。 */
function EarliestRestorable({ workspaceId, revision }: { workspaceId: string; revision: number }) {
  const [state, setState] = useState<EarliestRestorableState>({ workspaceId, line: '', error: undefined });
  const reader = useMemo(
    () => followEarliestRestorable((ws) => invoke<number | null>('earliest_restorable', { workspaceId: ws }), setState),
    [],
  );
  useEffect(() => {
    void reader.sync(workspaceId);
    return () => reader.cancel();
  }, [reader, workspaceId, revision]);
  const same = state.workspaceId === workspaceId;
  if (same && state.error) return <p className="text-xs text-err">{state.error}</p>;
  return <p className="text-xs text-muted empty:hidden">{same ? state.line : ''}</p>;
}

/** 一个 Change Batch：批次身份、写入前基线版本与保护状态，以及排除项与没能保护的路径（票 53）。 */
function ChangeBatchCard({ batch }: { batch: ChangeBatchView }) {
  const [pinned, setPinned] = useState(batch.pinned);
  const [problem, setProblem] = useState('');
  const shown = describeChangeBatch({ ...batch, pinned });
  const toggle = () =>
    void invoke('pin_change_batch', { batchId: batch.id, pinned: !pinned }).then(
      () => {
        setPinned(!pinned);
        setProblem('');
      },
      (e: unknown) => setProblem(String(e)),
    );
  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[shown.tone]}`} />
        {shown.label}
        <button
          type="button"
          role="switch"
          aria-checked={shown.pin.pinned}
          disabled={!shown.pin.available}
          onClick={toggle}
          className="ml-auto rounded border border-line px-2 py-1 font-normal"
        >
          {shown.pin.label}
        </button>
      </p>
      <p className="mt-1 text-err empty:hidden">{shown.retention}</p>
      <p className="mt-1 text-err empty:hidden">{problem}</p>
      <Facts facts={shown.facts} />
      <PathList title="按规则排除（不可恢复）" lines={shown.excluded} />
      <PathList title="未能保护" lines={shown.gaps} />
    </div>
  );
}

function PathList({ title, lines }: { title: string; lines: string[] }) {
  if (lines.length === 0) return null;
  return (
    <div className="mt-2">
      <p className="font-medium text-primary">{title}</p>
      <ul className="font-mono text-[11px] break-all text-body">
        {lines.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
    </div>
  );
}

/**
 * 一次越界审批（票 57）：实际资源、用途、Run、期限与规则版本；仍在等待时可批准或拒绝，批准时可显式选择保存为
 * Workspace 规则。答复由宿主核对它仍对应等待中的操作后才生效。
 */
function ApprovalCard({ approval, tools, run }: { approval: ApprovalView; tools: ToolCallView[]; run: RunSummary }) {
  const shown = describeApproval(approval, tools, run.contentClearedAt !== null);
  const [reply, setReply] = useState<ToneText>({ tone: 'ok', text: '' });
  const answer = (kind: 'approve' | 'deny', save: boolean) => void sendAnswer(approval.id, kind, save).then(setReply);
  const revoke = () =>
    void invoke<ApprovalAnswer>('revoke_approval', { approvalId: approval.id })
      .then(revokeLine, (e: unknown) => ({ tone: 'err' as const, text: String(e) }))
      .then(setReply);
  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[shown.tone]}`} />
        {shown.label}
      </p>
      <PathList title="需要批准的资源（实际路径）" lines={shown.resources} />
      <p className="mt-2 text-body">{shown.purpose}</p>
      <Facts facts={shown.facts} />
      <ApprovalActions open={shown.open} savable={shown.savable} onAnswer={answer} />
      {canRevoke(approval, run.status) ? (
        <button type="button" onClick={revoke} className="mt-2 rounded border border-line px-2 py-1 text-err">
          撤销批准（依赖它的在途命令会被停止）
        </button>
      ) : null}
      <p className={`mt-1 empty:hidden ${TEXT[reply.tone]}`}>{reply.text}</p>
    </div>
  );
}

/** 把答复交给宿主；返回宿主的处理结果或失败原因。 */
function sendAnswer(approvalId: string, kind: 'approve' | 'deny', save: boolean): Promise<ToneText> {
  return invoke<ApprovalAnswer>('answer_approval', { approvalId, decision: decision(kind, save) }).then(
    answerLine,
    (e: unknown) => ({ tone: 'err', text: String(e) }),
  );
}

/** 仍在等待的审批的答复入口；保存为 Workspace 规则需要显式勾选，默认不保存；保留为后台作业不能保存（票 66）。 */
function ApprovalActions(props: {
  open: boolean;
  savable: boolean;
  onAnswer: (kind: 'approve' | 'deny', save: boolean) => void;
}) {
  const [save, setSave] = useState(false);
  if (!props.open) return null;
  return (
    <div className="mt-2 flex flex-wrap items-center gap-3">
      <button
        type="button"
        onClick={() => props.onAnswer('approve', save)}
        className="rounded bg-brand px-2 py-1 text-white"
      >
        批准
      </button>
      <button
        type="button"
        onClick={() => props.onAnswer('deny', save)}
        className="rounded border border-line px-2 py-1"
      >
        拒绝
      </button>
      <SaveAsRule shown={props.savable} save={save} onSave={setSave} />
    </div>
  );
}

function SaveAsRule(props: { shown: boolean; save: boolean; onSave: (save: boolean) => void }) {
  if (!props.shown) return null;
  return (
    <label className="flex items-center gap-1 text-muted">
      <input type="checkbox" checked={props.save} onChange={(e) => props.onSave(e.target.checked)} />
      同时保存为 Workspace 规则（之后的 Run 按实际资源重验后复用）
    </label>
  );
}

/** 当前 Workspace 保存的权限规则与此刻的重验结果；Run 有变化时重新读取。 */
function RulesList({ workspaceId, revision }: { workspaceId?: string; revision: number }) {
  const [state, setState] = useState<WorkspaceRulesState>({ workspaceId, rules: undefined, error: undefined });
  const controller = useMemo(
    () =>
      followWorkspaceRules(
        {
          read: (ws) => invoke<WorkspaceRules>('workspace_rules', { workspaceId: ws }),
          remove: (ruleId) => invoke<WorkspaceRules>('remove_workspace_rule', { ruleId }),
          enable: (ruleId) => invoke<WorkspaceRules>('enable_workspace_rule', { ruleId }),
        },
        setState,
      ),
    [],
  );
  useEffect(() => {
    void controller.sync(workspaceId);
  }, [controller, workspaceId, revision]);
  useEffect(() => () => controller.cancel(), [controller]);
  const same = state.workspaceId === workspaceId;
  const shown = rulesView(same ? state.rules : undefined);
  const error = same ? state.error : undefined;
  return (
    <div className="mt-3 text-xs empty:hidden">
      <p className="font-medium text-primary">{shown.title}</p>
      <ul className="font-mono text-[11px] break-all">
        {shown.lines.map(({ text, tone, ruleId, reEnable }) => (
          <li key={ruleId ?? text} className={`flex items-center gap-2 ${TEXT[tone]}`}>
            <span>{text}</span>
            {ruleId !== null && reEnable ? (
              <button type="button" onClick={() => void controller.enable(ruleId)} className="text-primary underline">
                重新启用
              </button>
            ) : null}
            {ruleId === null ? null : (
              <button type="button" onClick={() => void controller.remove(ruleId)} className="text-err underline">
                删除
              </button>
            )}
          </li>
        ))}
      </ul>
      <ErrorLine error={error} />
    </div>
  );
}

/** 一次 ToolCall：宿主记录的执行事实；完整输出与交给模型的结果视图从宿主分别读取。 */
function ToolCallCard({
  tool,
  requests,
  restart,
  focused,
  cleared,
}: {
  tool: ToolCallView;
  requests: ModelRequestView[];
  restart: string;
  focused: boolean;
  cleared: boolean;
}) {
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => revealFocused(focused, card.current), [focused]);
  const records = useClearableContent<ToolCallRecords>(cleared);
  const shown = describeToolCall(tool, requests, cleared);
  const open = () => records.load(() => invoke<ToolCallRecords>('tool_call_records', { toolCallId: tool.id }));

  return (
    <div
      ref={card}
      data-focused={focused}
      className="rounded-md bg-subtle p-3 text-xs data-[focused=true]:ring-1 data-[focused=true]:ring-brand"
    >
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[shown.tone]}`} />
        {shown.label}
      </p>
      <ErrorLine error={shown.detail} />
      <p className="mt-1 text-active empty:hidden">{restart}</p>
      <Facts facts={shown.facts} />
      <button hidden={cleared} type="button" onClick={open} className="mt-2 text-brand underline">
        查看完整输出与交给模型的结果
      </button>
      <ErrorLine error={records.error} />
      <ToolRecordsView records={records.value} tool={tool} requests={requests} />
    </div>
  );
}

function ToolRecordsView({
  records,
  tool,
  requests,
}: {
  records?: ToolCallRecords;
  tool: ToolCallView;
  requests: ModelRequestView[];
}) {
  if (!records) return null;
  const text = toolRecordsText(records, tool, requests);
  return (
    <div className="mt-2 flex flex-col gap-2">
      <p className="font-medium text-primary">完整输出（宿主记录，stdout／stderr 合并，已脱敏）</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">{text.output}</pre>
      <p className="font-medium text-primary">{text.modelViewTitle}</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">{text.modelView}</pre>
    </div>
  );
}

export function Facts({ facts }: { facts: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
      {facts.map(([term, value]) => (
        <Fragment key={term}>
          <dt>{term}</dt>
          <dd className="break-keep [overflow-wrap:anywhere]">{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}

function AttemptCard({ attempt, cost, cleared }: { attempt: AttemptView; cost: string[]; cleared: boolean }) {
  const records = useClearableContent<AttemptRecords>(cleared);
  const usage = usageRows(attempt.usage, attempt.state);
  const open = () => records.load(() => invoke<AttemptRecords>('attempt_records', { attemptId: attempt.id }));

  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <p className="text-primary">
        Attempt {attempt.attemptNo} · {attempt.method} {attempt.path} · {attemptLabel(attempt)}
      </p>
      <ErrorLine error={attempt.error ?? undefined} />
      <p className="mt-1 break-all text-muted">{credentialVersionLine(attempt.credentialVersion)}</p>
      <p className="mt-1 text-muted">usage · {usage.source}</p>
      <Facts facts={usage.rows} />
      <p className="mt-1 break-all text-muted empty:hidden">{usage.late}</p>
      {cost.map((line) => (
        <p key={line} className="mt-1 break-all text-muted">
          {line}
        </p>
      ))}
      <p hidden={!cleared} className="mt-2 text-muted">
        请求与响应：{CLEARED}
      </p>
      <button hidden={cleared} type="button" onClick={open} className="mt-2 text-brand underline">
        查看已保存的请求原文与响应流
      </button>
      <ErrorLine error={records.error} />
      <RecordsView records={records.value} attempt={attempt} />
    </div>
  );
}

function RecordsView({ records, attempt }: { records?: AttemptRecords; attempt: AttemptView }) {
  if (!records) return null;
  const text = recordsText(records, attempt);
  return (
    <div className="mt-2 flex flex-col gap-2">
      <p className="font-medium text-primary">请求（中继收到的应用协议 payload，已脱敏）</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">{text.request}</pre>
      <p className="font-medium text-primary">响应（按收到顺序，相对发送时间）</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">{text.response}</pre>
    </div>
  );
}
