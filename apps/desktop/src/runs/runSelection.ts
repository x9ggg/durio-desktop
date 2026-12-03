import type { RunDetail, RunSummary } from '@durio/protocol';
import { NO_PICK, type RunPick } from '../runListView.ts';
import { traceFor } from '../runView.ts';
import { inProjectScope, inWorkspace, resetTaskSelection, type Picked, type TurnDraft } from '../turnContextView.ts';
import { sessionKey } from './sessionTree.ts';

export type BrowseSelection =
  | { mode: 'idle' }
  | { mode: 'newSession'; projectId: string }
  | { mode: 'session'; projectId: string; sessionKey: string; sessionId: string; runId: string; workspaceId: string };

export type RunSelectionState = {
  /** ① 会话浏览选择与空白新会话态。 */
  browse: BrowseSelection;
  /** ② 下轮续作绑定（沿用既有 turnContextView.Picked 契约）。 */
  picked: Picked | undefined;
  targetWorkspace: { projectId?: string; workspaceId?: string };
  /** ③ Trace 视图独立工作目录筛选与批量选定（不影响侧栏全项目会话树）。 */
  traceWorkspaceFilter: { projectId?: string; workspaceId: string | null };
  tracePick: { scopeId?: string; pick: RunPick };
  /** 刚经宿主受理、list_runs 尚未回读包含的 Run。 */
  pendingAccepted: RunSummary | null;
  /** 历史命中或 ToolCall 跳转锁定的非首页 Run。 */
  pinnedRun: RunSummary | null;
};

export type ResolvedRunSelection = {
  selectedSessionKey: string | null;
  selectedSessionId: string | null;
  isNewSession: boolean;
  /** 当前应展示详情的 Run；在 `+ 新会话` 空白态或跨项目隔离时必为 undefined。 */
  activeDetailRunId: string | undefined;
  /** 独立追踪视图按 `traceWorkspaceFilter` 协调后的活跃详情 Run；绝不指向被当前筛选排除的工作目录。 */
  traceActiveDetailRunId: string | undefined;
  /** 下一轮续作绑定的 Task（与会话浏览、Trace 多选严格分离）。 */
  selectedTaskId: string | null;
  targetWorkspaceId: string | undefined;
  traceWorkspaceFilter: string | null;
  tracePick: RunPick;
  pendingAccepted: RunSummary | null;
  pinnedRun: RunSummary | null;
};

export function initialRunSelectionState(): RunSelectionState {
  return {
    browse: { mode: 'idle' },
    picked: undefined,
    targetWorkspace: {},
    traceWorkspaceFilter: { workspaceId: null },
    tracePick: { pick: NO_PICK },
    pendingAccepted: null,
    pinnedRun: null,
  };
}

export function selectSessionInState(
  state: RunSelectionState,
  target: Pick<RunSummary, 'id' | 'projectId' | 'sessionId' | 'taskId' | 'workspaceId'>,
): RunSelectionState {
  return {
    ...state,
    browse: {
      mode: 'session',
      projectId: target.projectId,
      sessionKey: sessionKey(target.projectId, target.sessionId),
      sessionId: target.sessionId,
      runId: target.id,
      workspaceId: target.workspaceId,
    },
    picked: {
      workspaceId: target.workspaceId,
      projectId: target.projectId,
      task: target.taskId,
      run: target.id,
    },
  };
}

/** 切入 `+ 新会话` 空白撰写态：调用既有 resetTaskSelection 清空续作 Task，并显式隔离旧 Run 详情展示。 */
export function startNewSessionInState(state: RunSelectionState, projectId: string | undefined): RunSelectionState {
  return {
    ...state,
    browse: projectId ? { mode: 'newSession', projectId } : { mode: 'idle' },
    picked: resetTaskSelection(state.picked),
  };
}

/** 仅解除下轮续作绑定（Composer 内「新任务」），不改动 Trace 批量选定。 */
export function resetTaskInState(state: RunSelectionState): RunSelectionState {
  return {
    ...state,
    picked: resetTaskSelection(state.picked),
  };
}

function selectTransientRun(
  state: RunSelectionState,
  run: RunSummary,
  slot: 'pendingAccepted' | 'pinnedRun',
): RunSelectionState {
  return {
    ...selectSessionInState(state, run),
    [slot]: run,
  };
}

/** 宿主刚受理新 Run 时立即选中并记入待同步槽，列表尚未重读完也能在会话树顶部即时呈现。 */
export function recordAcceptedRunInState(state: RunSelectionState, run: RunSummary): RunSelectionState {
  return selectTransientRun(state, run, 'pendingAccepted');
}

/** 供 ToolCall 跳转或历史命中复用：仅根据 Picked 更新选中态，退出空白新会话态。 */
export function applyPickedInState(state: RunSelectionState, picked: Picked): RunSelectionState {
  return {
    ...state,
    browse: { mode: 'idle' },
    picked,
  };
}

export function selectPinnedRunInState(state: RunSelectionState, run: RunSummary): RunSelectionState {
  return selectTransientRun(state, run, 'pinnedRun');
}

export function clearTransientRunsInState(state: RunSelectionState): RunSelectionState {
  return {
    ...state,
    pendingAccepted: null,
    pinnedRun: null,
  };
}

export type WorkspaceChoiceSlot = 'targetWorkspace' | 'traceWorkspaceFilter';

export function setWorkspaceChoiceInState(
  state: RunSelectionState,
  slot: 'targetWorkspace',
  projectId: string | undefined,
  workspaceId: string | undefined,
): RunSelectionState;
export function setWorkspaceChoiceInState(
  state: RunSelectionState,
  slot: 'traceWorkspaceFilter',
  projectId: string | undefined,
  workspaceId: string | null,
): RunSelectionState;
export function setWorkspaceChoiceInState(
  state: RunSelectionState,
  slot: WorkspaceChoiceSlot,
  projectId: string | undefined,
  workspaceId: string | null | undefined,
): RunSelectionState {
  if (slot === 'targetWorkspace') {
    return { ...state, targetWorkspace: { projectId, workspaceId: workspaceId || undefined } };
  }
  return { ...state, traceWorkspaceFilter: { projectId, workspaceId: workspaceId || null } };
}

export function setTracePickInState(
  state: RunSelectionState,
  scopeId: string | undefined,
  next: RunPick | ((current: RunPick) => RunPick),
): RunSelectionState {
  const current = state.tracePick.scopeId === scopeId ? state.tracePick.pick : NO_PICK;
  const updated = typeof next === 'function' ? next(current) : next;
  return { ...state, tracePick: { scopeId, pick: updated } };
}

type BrowseFields = Pick<
  ResolvedRunSelection,
  'selectedSessionKey' | 'selectedSessionId' | 'isNewSession' | 'activeDetailRunId'
>;

function inferIdleBrowse(
  projectId: string | undefined,
  scopedRunId: string | undefined,
  loadedRuns: readonly RunSummary[],
): BrowseFields {
  const matched = scopedRunId ? loadedRuns.find((run) => run.id === scopedRunId) : undefined;
  const ownerProject = matched?.projectId ?? projectId;
  return {
    selectedSessionKey: matched && ownerProject ? sessionKey(ownerProject, matched.sessionId) : null,
    selectedSessionId: matched?.sessionId ?? null,
    isNewSession: false,
    activeDetailRunId: scopedRunId,
  };
}

function resolveBrowseFields(
  browse: BrowseSelection,
  projectId: string | undefined,
  scopedRunId: string | undefined,
  loadedRuns: readonly RunSummary[],
): BrowseFields {
  if (browse.mode === 'newSession' && browse.projectId === projectId) {
    return { selectedSessionKey: null, selectedSessionId: null, isNewSession: true, activeDetailRunId: undefined };
  }
  if (browse.mode === 'session' && browse.projectId === projectId) {
    return {
      selectedSessionKey: browse.sessionKey,
      selectedSessionId: browse.sessionId,
      isNewSession: false,
      activeDetailRunId: browse.runId,
    };
  }
  return inferIdleBrowse(projectId, scopedRunId, loadedRuns);
}

function resolveTransientRun(
  transient: RunSummary | null,
  projectId: string | undefined,
  loadedRuns: readonly RunSummary[],
): RunSummary | null {
  if (!transient || transient.projectId !== projectId) return null;
  return loadedRuns.some((run) => run.id === transient.id) ? null : transient;
}

function findRunWorkspaceId(
  runId: string,
  knownRuns: readonly (RunSummary | null | undefined)[],
  browse: BrowseSelection,
  picked: Picked | undefined,
): string | undefined {
  for (const run of knownRuns) {
    if (run && run.id === runId) return run.workspaceId;
  }
  if (browse.mode === 'session' && browse.runId === runId) return browse.workspaceId;
  if (picked?.run === runId) return picked.workspaceId;
  return undefined;
}

function resolveTraceDetailRunId(params: {
  activeDetailRunId: string | undefined;
  traceWorkspaceFilter: string | null;
  traceRuns: readonly RunSummary[];
  knownRuns: readonly (RunSummary | null | undefined)[];
  browse: BrowseSelection;
  picked: Picked | undefined;
}): string | undefined {
  const { activeDetailRunId, traceWorkspaceFilter, traceRuns, knownRuns, browse, picked } = params;
  if (traceWorkspaceFilter === null) return activeDetailRunId;
  if (activeDetailRunId === undefined) return undefined;
  if (traceRuns.some((run) => run.id === activeDetailRunId && run.workspaceId === traceWorkspaceFilter)) {
    return activeDetailRunId;
  }
  const selectedWorkspaceId = findRunWorkspaceId(activeDetailRunId, knownRuns, browse, picked);
  if (selectedWorkspaceId === traceWorkspaceFilter) return activeDetailRunId;
  return traceRuns.find((run) => run.workspaceId === traceWorkspaceFilter)?.id;
}

/** 严守 Trace 详情与当前工作目录筛选的一致性：Run ID 不匹配或属于被排除工作目录时一律隐藏。 */
export function reconcileTraceDetail(
  detail: RunDetail | null | undefined,
  traceActiveDetailRunId: string | undefined,
  traceWorkspaceFilter: string | null,
): RunDetail | undefined {
  const matched = traceFor(detail, traceActiveDetailRunId);
  if (!matched) return undefined;
  if (traceWorkspaceFilter !== null && matched.run.workspaceId !== traceWorkspaceFilter) return undefined;
  return matched;
}

export function resolveRunSelection(
  state: RunSelectionState,
  params: {
    projectId: string | undefined;
    workspaceId: string | undefined;
    projectWorkspaceIds?: ReadonlySet<string>;
    traceScopeId: string | undefined;
    loadedRuns: readonly RunSummary[];
    traceRuns?: readonly RunSummary[];
  },
): ResolvedRunSelection {
  const { projectId, workspaceId, projectWorkspaceIds, traceScopeId, loadedRuns, traceRuns } = params;
  const scoped =
    projectId !== undefined
      ? inProjectScope([...loadedRuns], projectId, null, state.picked, projectWorkspaceIds)
      : inWorkspace([...loadedRuns], workspaceId, state.picked);

  const browseFields = resolveBrowseFields(state.browse, projectId, scoped.run, loadedRuns);
  const traceWorkspaceFilter =
    state.traceWorkspaceFilter.projectId === projectId ? state.traceWorkspaceFilter.workspaceId : null;
  const pendingAccepted = resolveTransientRun(state.pendingAccepted, projectId, loadedRuns);
  const pinnedRun = resolveTransientRun(state.pinnedRun, projectId, loadedRuns);
  const effectiveTraceRuns =
    traceRuns ??
    (traceWorkspaceFilter === null ? loadedRuns : loadedRuns.filter((run) => run.workspaceId === traceWorkspaceFilter));
  const traceActiveDetailRunId = resolveTraceDetailRunId({
    activeDetailRunId: browseFields.activeDetailRunId,
    traceWorkspaceFilter,
    traceRuns: effectiveTraceRuns,
    knownRuns: [...loadedRuns, pendingAccepted, pinnedRun],
    browse: state.browse,
    picked: state.picked,
  });

  return {
    ...browseFields,
    traceActiveDetailRunId,
    selectedTaskId: browseFields.isNewSession ? null : scoped.task,
    targetWorkspaceId: state.targetWorkspace.projectId === projectId ? state.targetWorkspace.workspaceId : undefined,
    traceWorkspaceFilter,
    tracePick: state.tracePick.scopeId === traceScopeId ? state.tracePick.pick : NO_PICK,
    pendingAccepted,
    pinnedRun,
  };
}

/** 空白新会话态下的待发草稿与附件提示：明确保留并可见，绝不静默丢弃。 */
export function newSessionDraftStatus(draft: TurnDraft): {
  hasDraft: boolean;
  attachmentCount: number;
  summary: string;
} {
  const hasText = draft.input.trim().length > 0;
  const attachmentCount = draft.attachments.length;
  const hasDraft = hasText || attachmentCount > 0;
  if (!hasDraft) {
    return {
      hasDraft: false,
      attachmentCount: 0,
      summary: '空白新会话：输入内容并发送后，新会话将立即出现在左侧会话树顶部。',
    };
  }
  const parts: string[] = [];
  if (hasText) parts.push('待发草稿');
  if (attachmentCount > 0) parts.push(`${attachmentCount} 个附件`);
  return {
    hasDraft: true,
    attachmentCount,
    summary: `空白新会话：已保留当前${parts.join('与')}，发送后将作为新会话首轮提交。`,
  };
}
