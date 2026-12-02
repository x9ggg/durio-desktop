import type { RunDetail, RunSummary } from '@durio/protocol';
import { CLEARED } from '../contentCleanupView.ts';
import { workspaceDirName } from '../projectView.ts';
import type { StatusDotState } from '../ui/index.ts';

export type SessionStatusKind =
  'pendingApproval' | 'stopPending' | 'pausing' | 'paused' | 'running' | 'failed' | 'aborted' | 'completed';

export type SessionStatusBadge = {
  kind: SessionStatusKind;
  dotState: StatusDotState;
  /** 仅当已加载 RunDetail.approvals 存在 pending 时为 true（对应 .du-ring-dot 空心橙环）。 */
  hasPendingApproval: boolean;
  hasUnsettledStop: boolean;
  pauseState: 'pausing' | 'paused' | null;
  label: string;
  secondaryLabels: string[];
};

export type SessionWorkspaceBadge = {
  workspaceId: string;
  label: string;
  removed: boolean;
};

export type SessionSummary = {
  key: string;
  projectId: string;
  sessionId: string;
  title: string;
  titleCleared: boolean;
  hasStartTurn: boolean;
  titleHint?: string;
  preview: string;
  previewCleared: boolean;
  latestRun: RunSummary;
  runs: RunSummary[];
  loadedRunCount: number;
  latestAcceptedAt: number;
  status: SessionStatusBadge;
  workspaces: SessionWorkspaceBadge[];
  hasRemovedWorkspace: boolean;
  /** 刚受理、list_runs 尚未回读包含时的临时呈现标记。 */
  pendingListSync: boolean;
};

export type SessionTreeProjection = {
  projectId: string | undefined;
  sessions: SessionSummary[];
  loadedRunCount: number;
  hasMore: boolean;
  canLoadMore: boolean;
  loading: boolean;
  loadingMore: boolean;
  lastPageAddedSessions: number | undefined;
  lastPageYieldedZeroNewSessions: boolean;
  error: string | undefined;
};

export type ProjectSessionsInput = {
  projectId: string | undefined;
  runs: readonly RunSummary[];
  hasMore: boolean;
  loading?: boolean;
  loadingMore?: boolean;
  error?: string;
  loadedDetail?: RunDetail | null;
  pendingAccepted?: RunSummary | null;
  pinnedRun?: RunSummary | null;
  lastPageAddedSessions?: number;
};

const EMPTY_INPUT_LABEL = '（无输入内容）';
const UNREAD_START_HINT = '未读至起始轮（显示已读最早输入）';

export function sessionKey(projectId: string, sessionId: string): string {
  return `${projectId}\0${sessionId}`;
}

function isLiveRun(run: RunSummary): boolean {
  return run.status.state === 'accepted' || run.status.state === 'running';
}

export function compareRunsLatestFirst(a: RunSummary, b: RunSummary): number {
  if (a.acceptedAt !== b.acceptedAt) return b.acceptedAt - a.acceptedAt;
  if (a.turnSeq !== b.turnSeq) return b.turnSeq - a.turnSeq;
  return b.id.localeCompare(a.id);
}

function hasLoadedPendingApproval(detail: RunDetail | null | undefined, projectId: string, sessionId: string): boolean {
  if (!detail) return false;
  if (detail.run.projectId !== projectId || detail.run.sessionId !== sessionId) return false;
  return detail.approvals.some((approval) => approval.state.state === 'pending');
}

function findPauseState(runs: readonly RunSummary[]): 'paused' | 'pausing' | null {
  if (runs.some((run) => run.pause?.state === 'paused')) return 'paused';
  if (runs.some((run) => run.pause?.state === 'pausing')) return 'pausing';
  return null;
}

function primaryStatusDescriptor(
  latestRun: RunSummary,
  flags: {
    hasPendingApproval: boolean;
    hasUnsettledStop: boolean;
    isStoppingLive: boolean;
    pauseState: 'paused' | 'pausing' | null;
    hasLiveRun: boolean;
  },
): { kind: SessionStatusKind; dotState: StatusDotState; label: string } {
  if (flags.hasPendingApproval) return { kind: 'pendingApproval', dotState: 'waiting', label: '待审批' };
  if (flags.hasUnsettledStop) return { kind: 'stopPending', dotState: 'failed', label: '停止未决' };
  if (flags.isStoppingLive) return { kind: 'stopPending', dotState: 'running', label: '正在停止' };
  if (flags.pauseState === 'paused') return { kind: 'paused', dotState: 'idle', label: '已暂停' };
  if (flags.pauseState === 'pausing') return { kind: 'pausing', dotState: 'running', label: '正在暂停' };
  if (flags.hasLiveRun) return { kind: 'running', dotState: 'running', label: '运行中' };
  if (latestRun.status.state === 'failed') return { kind: 'failed', dotState: 'failed', label: '失败' };
  if (latestRun.status.state === 'aborted') return { kind: 'aborted', dotState: 'failed', label: '已中止' };
  return { kind: 'completed', dotState: 'ok', label: '已完成' };
}

function secondaryStatusLabels(
  primaryKind: SessionStatusKind,
  flags: { hasUnsettledStop: boolean; isStoppingLive: boolean; pauseState: 'paused' | 'pausing' | null },
): string[] {
  const extra: string[] = [];
  if (primaryKind !== 'stopPending') {
    if (flags.hasUnsettledStop) extra.push('停止未决');
    else if (flags.isStoppingLive) extra.push('正在停止');
  }
  if (primaryKind !== 'paused' && flags.pauseState === 'paused') extra.push('已暂停');
  if (primaryKind !== 'pausing' && flags.pauseState === 'pausing') extra.push('正在暂停');
  return extra;
}

function resolveSessionStatus(runs: readonly RunSummary[], hasPendingApproval: boolean): SessionStatusBadge {
  const latestRun = runs[0]!;
  const hasUnsettledStop = runs.some((run) => run.unsettledProcesses > 0);
  const isStoppingLive = runs.some((run) => run.stopRequest !== null && isLiveRun(run));
  const pauseState = findPauseState(runs);
  const hasLiveRun = runs.some(isLiveRun);
  const primary = primaryStatusDescriptor(latestRun, {
    hasPendingApproval,
    hasUnsettledStop,
    isStoppingLive,
    pauseState,
    hasLiveRun,
  });
  return {
    ...primary,
    hasPendingApproval,
    hasUnsettledStop: hasUnsettledStop || isStoppingLive,
    pauseState,
    secondaryLabels: secondaryStatusLabels(primary.kind, { hasUnsettledStop, isStoppingLive, pauseState }),
  };
}

function resolveSessionTitle(runsLatestFirst: readonly RunSummary[]): {
  title: string;
  titleCleared: boolean;
  hasStartTurn: boolean;
  titleHint?: string;
} {
  let startTurn: RunSummary | undefined;
  for (let i = runsLatestFirst.length - 1; i >= 0; i -= 1) {
    if (runsLatestFirst[i]!.turnSeq === 1) {
      startTurn = runsLatestFirst[i]!;
      break;
    }
  }
  const hasStartTurn = startTurn !== undefined;
  const source = startTurn ?? runsLatestFirst.at(-1)!;
  if (source.contentClearedAt !== null) {
    return {
      title: CLEARED,
      titleCleared: true,
      hasStartTurn,
      ...(hasStartTurn ? {} : { titleHint: UNREAD_START_HINT }),
    };
  }
  return {
    title: source.input.trim() || EMPTY_INPUT_LABEL,
    titleCleared: false,
    hasStartTurn,
    ...(hasStartTurn ? {} : { titleHint: UNREAD_START_HINT }),
  };
}

function resolveSessionPreview(latestRun: RunSummary): { preview: string; previewCleared: boolean } {
  if (latestRun.contentClearedAt !== null) {
    return { preview: CLEARED, previewCleared: true };
  }
  const raw = latestRun.output ?? latestRun.input;
  return { preview: raw.trim(), previewCleared: false };
}

function collectSessionWorkspaces(runsLatestFirst: readonly RunSummary[]): SessionWorkspaceBadge[] {
  const seen = new Set<string>();
  const out: SessionWorkspaceBadge[] = [];
  for (const run of runsLatestFirst) {
    if (seen.has(run.workspaceId)) continue;
    seen.add(run.workspaceId);
    out.push({
      workspaceId: run.workspaceId,
      label: run.workspaceLabel || workspaceDirName(run.workspaceRoot),
      removed: run.workspaceRemoved,
    });
  }
  return out;
}

function mergeProjectRuns(
  projectId: string,
  runs: readonly RunSummary[],
  pendingAccepted: RunSummary | null | undefined,
  pinnedRun: RunSummary | null | undefined,
): { merged: RunSummary[]; pendingRunId: string | undefined } {
  const merged = runs.filter((run) => run.projectId === projectId);
  let pendingRunId: string | undefined;
  if (pendingAccepted && pendingAccepted.projectId === projectId && !merged.some((r) => r.id === pendingAccepted.id)) {
    merged.unshift(pendingAccepted);
    pendingRunId = pendingAccepted.id;
  }
  if (pinnedRun && pinnedRun.projectId === projectId && !merged.some((r) => r.id === pinnedRun.id)) {
    merged.push(pinnedRun);
  }
  return { merged, pendingRunId };
}

function buildSessionSummary(
  projectId: string,
  sessionId: string,
  groupRuns: RunSummary[],
  loadedDetail: RunDetail | null | undefined,
  pendingRunId: string | undefined,
): SessionSummary {
  const sorted = groupRuns.slice().sort(compareRunsLatestFirst);
  const latestRun = sorted[0]!;
  const title = resolveSessionTitle(sorted);
  const preview = resolveSessionPreview(latestRun);
  const workspaces = collectSessionWorkspaces(sorted);
  const pendingApproval = hasLoadedPendingApproval(loadedDetail, projectId, sessionId);
  return {
    key: sessionKey(projectId, sessionId),
    projectId,
    sessionId,
    ...title,
    ...preview,
    latestRun,
    runs: sorted,
    loadedRunCount: sorted.length,
    latestAcceptedAt: latestRun.acceptedAt,
    status: resolveSessionStatus(sorted, pendingApproval),
    workspaces,
    hasRemovedWorkspace: workspaces.some((w) => w.removed),
    pendingListSync: pendingRunId !== undefined && sorted.some((r) => r.id === pendingRunId),
  };
}

/**
 * 将当前项目已读 `RunSummary[]` 按 `(projectId, sessionId)` 归并为会话树投影（零 N+1 请求）。
 * 排序按各会话最新一条 Run 的 `acceptedAt` 降序；`hasMore` 严格由分页游标决定，不因本页新增会话数为 0 而失效。
 */
export function projectSessionTree(input: ProjectSessionsInput): SessionTreeProjection {
  const loading = input.loading ?? false;
  const loadingMore = input.loadingMore ?? false;
  if (!input.projectId) {
    return {
      projectId: undefined,
      sessions: [],
      loadedRunCount: 0,
      hasMore: false,
      canLoadMore: false,
      loading,
      loadingMore,
      lastPageAddedSessions: input.lastPageAddedSessions,
      lastPageYieldedZeroNewSessions: false,
      error: input.error,
    };
  }
  const { merged, pendingRunId } = mergeProjectRuns(
    input.projectId,
    input.runs,
    input.pendingAccepted,
    input.pinnedRun,
  );
  const groups = new Map<string, RunSummary[]>();
  for (const run of merged) {
    const existing = groups.get(run.sessionId);
    if (existing) existing.push(run);
    else groups.set(run.sessionId, [run]);
  }
  const sessions = [...groups.entries()]
    .map(([sessionId, groupRuns]) =>
      buildSessionSummary(input.projectId!, sessionId, groupRuns, input.loadedDetail, pendingRunId),
    )
    .sort((a, b) => compareRunsLatestFirst(a.latestRun, b.latestRun));

  return {
    projectId: input.projectId,
    sessions,
    loadedRunCount: merged.length,
    hasMore: input.hasMore,
    canLoadMore: input.hasMore && !loadingMore,
    loading,
    loadingMore,
    lastPageAddedSessions: input.lastPageAddedSessions,
    lastPageYieldedZeroNewSessions: input.hasMore && input.lastPageAddedSessions === 0,
    error: input.error,
  };
}
