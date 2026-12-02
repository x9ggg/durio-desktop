// 对话主流、悬浮 RunBar、验证结果摘要条与 Composer 只读模型芯片的纯投影模型（票 165，纯 TS，无 DOM 依赖）。
// 所有业务结论单源取自 runView / pauseView / recoveryView / verificationView，视图层绝不重算判断。
import type {
  ApprovalView,
  ChangeBatchView,
  ModelRequestView,
  RunDetail,
  RunReadiness,
  RunSummary,
  ToolCallView,
  VerificationView,
} from '@durio/protocol';
import { CLEARED } from '../contentCleanupView.ts';
import { pauseLine } from '../pauseView.ts';
import { reconciledNote } from '../recoveryView.ts';
import { compareRunsLatestFirst } from '../runs/sessionTree.ts';
import { describeChangeBatch, describeRun, runOutput, stopView, turnText, type Tone } from '../runView.ts';
import type { NoticeTone, StatusDotState } from '../ui/index.ts';
import { REPORT_NOTE, reportView } from '../verificationView.ts';

export type ChatTurnNotice = {
  key: string;
  tone: NoticeTone;
  title: string;
  detail: string;
  canRebuildContinue?: boolean;
};

export type ChatChangeBatchSummary = {
  count: number;
  latestLabel: string;
  latestTone: Tone;
  pinnedCount: number;
  hasRetentionCleared: boolean;
  batches: ChangeBatchView[];
};

export type ChatTurnItem = {
  run: RunSummary;
  turnLabel: string;
  userText: string;
  userCleared: boolean;
  assistantText: string;
  assistantCleared: boolean;
  isSelectedRun: boolean;
  statusLabel: string;
  statusTone: Tone;
  canStop: boolean;
  workspaceBadge?: { label: string; removed: boolean };
  detail?: RunDetail;
  toolCalls: ToolCallView[];
  modelRequests: ModelRequestView[];
  approvals: ApprovalView[];
  changeBatches: ChatChangeBatchSummary | null;
  notices: ChatTurnNotice[];
};

export type FloatingRunBarModel =
  | { visible: false }
  | {
      visible: true;
      run: RunSummary;
      state: 'waiting' | 'stopPending' | 'pausing' | 'paused' | 'running';
      dotState: StatusDotState;
      label: string;
      detail: string;
      canStop: boolean;
      hasPendingApproval: boolean;
      hasUnsettledProcesses: boolean;
      matchedDetail?: RunDetail;
    };

export type VerificationStripModel = {
  shown: boolean;
  heading: string;
  tone: 'ok' | 'err' | 'active' | 'muted';
  gaps: string;
  unsaved: string;
  separationNote: string;
};

export type ComposerModelChipModel = {
  label: string;
  title: string;
  configured: boolean;
};

const MIN_CLEARANCE_NO_RUNBAR = 216;
const MIN_CLEARANCE_WITH_RUNBAR = 272;
const DOCK_EXTRA_PADDING = 32;

function isLiveRun(run: RunSummary): boolean {
  return run.status.state === 'accepted' || run.status.state === 'running';
}

function belongsToSession(run: RunSummary | null | undefined, projectId: string, sessionId: string): run is RunSummary {
  return Boolean(run && run.projectId === projectId && run.sessionId === sessionId);
}

function collectSessionRuns(input: {
  projectId: string | undefined;
  selectedSessionId: string | null;
  projectRuns: readonly RunSummary[];
  taskRuns: readonly RunSummary[];
  activeDetail: RunDetail | undefined;
  pendingAccepted?: RunSummary | null;
  pinnedRun?: RunSummary | null;
}): RunSummary[] {
  const { projectId, selectedSessionId } = input;
  if (!projectId || !selectedSessionId) return [];
  const byId = new Map<string, RunSummary>();
  const candidates: Array<RunSummary | null | undefined> = [
    input.activeDetail?.run,
    ...input.projectRuns,
    ...input.taskRuns,
    input.pendingAccepted,
    input.pinnedRun,
  ];
  for (const run of candidates) {
    if (belongsToSession(run, projectId, selectedSessionId) && !byId.has(run.id)) {
      byId.set(run.id, run);
    }
  }
  return [...byId.values()].sort((a, b) => compareRunsLatestFirst(b, a));
}

function workspaceBadgeForRun(
  run: RunSummary,
  showWorkspaceBadge: boolean,
): { label: string; removed: boolean } | undefined {
  if (!showWorkspaceBadge && !run.workspaceRemoved) return undefined;
  const label = run.workspaceLabel || run.workspaceRoot.split('/').filter(Boolean).at(-1) || run.workspaceRoot;
  return { label, removed: run.workspaceRemoved };
}

function summarizeChangeBatches(batches: ChangeBatchView[]): ChatChangeBatchSummary | null {
  if (batches.length === 0) return null;
  const latest = describeChangeBatch(batches.at(-1)!);
  return {
    count: batches.length,
    latestLabel: latest.label,
    latestTone: latest.tone,
    pinnedCount: batches.filter((b) => b.pinned).length,
    hasRetentionCleared: batches.some((b) => b.checkpointClearedAt !== null),
    batches,
  };
}

function buildTurnNotices(run: RunSummary, isSelectedRun: boolean): ChatTurnNotice[] {
  const notices: ChatTurnNotice[] = [];
  const paused = pauseLine(run);
  if (paused) {
    notices.push({ key: 'pause', tone: 'warn', title: paused.label, detail: paused.detail });
  }
  const stop = stopView(run);
  if (run.unsettledProcesses > 0) {
    notices.push({ key: 'stop-pending', tone: 'err', title: '停止未决', detail: stop.note });
  } else if (stop.note) {
    notices.push({ key: 'stop-note', tone: 'info', title: '停止状态', detail: stop.note });
  }
  const rebuild = reconciledNote(run, isSelectedRun);
  if (rebuild) {
    notices.push({
      key: 'rebuild',
      tone: 'warn',
      title: '上次执行已中断（宿主重开）',
      detail: rebuild,
      canRebuildContinue: true,
    });
  }
  if (run.status.state === 'failed' || run.status.state === 'aborted') {
    const desc = describeRun(run.status, run.lastAttemptUnreachable);
    notices.push({ key: 'terminal-err', tone: 'err', title: desc.label, detail: desc.detail });
  }
  if (run.traceGap !== null) {
    notices.push({ key: 'trace-gap', tone: 'warn', title: '记录缺口', detail: run.traceGap });
  }
  return notices;
}

function detailFieldsForTurn(detail: RunDetail | undefined) {
  if (!detail) {
    return { detail: undefined, toolCalls: [], modelRequests: [], approvals: [], changeBatches: null };
  }
  return {
    detail,
    toolCalls: detail.toolCalls,
    modelRequests: detail.modelRequests,
    approvals: detail.approvals,
    changeBatches: summarizeChangeBatches(detail.changeBatches),
  };
}

function projectSingleTurn(
  run: RunSummary,
  activeDetail: RunDetail | undefined,
  live: Readonly<Record<string, string>>,
  showWorkspaceBadge: boolean,
): ChatTurnItem {
  const isSelectedRun = activeDetail?.run.id === run.id;
  const detail = isSelectedRun ? activeDetail : undefined;
  const cleared = run.contentClearedAt !== null;
  const status = pauseLine(run) ?? describeRun(run.status, run.lastAttemptUnreachable);
  return {
    run,
    turnLabel: turnText(run.turnSeq),
    userText: cleared ? CLEARED : run.input,
    userCleared: cleared,
    assistantText: cleared ? CLEARED : runOutput(run, live[run.id]),
    assistantCleared: cleared,
    isSelectedRun,
    statusLabel: status.label,
    statusTone: status.tone,
    canStop: stopView(run).canStop,
    workspaceBadge: workspaceBadgeForRun(run, showWorkspaceBadge),
    ...detailFieldsForTurn(detail),
    notices: buildTurnNotices(run, isSelectedRun),
  };
}

/** 将所选会话全部已加载 Turn 按时间正序投影为对话流条目；内容清理后绝不泄露旧输入或流式缓存。 */
export function projectChatTurns(input: {
  projectId: string | undefined;
  selectedSessionId: string | null;
  isNewSession: boolean;
  projectRuns: readonly RunSummary[];
  taskRuns: readonly RunSummary[];
  activeDetail: RunDetail | undefined;
  pendingAccepted?: RunSummary | null;
  pinnedRun?: RunSummary | null;
  live: Readonly<Record<string, string>>;
  showWorkspaceBadge: boolean;
}): ChatTurnItem[] {
  if (input.isNewSession) return [];
  const runs = collectSessionRuns(input);
  return runs.map((run) => projectSingleTurn(run, input.activeDetail, input.live, input.showWorkspaceBadge));
}

function hasPendingApprovalInDetail(detail: RunDetail | undefined, runId: string): boolean {
  if (!detail || detail.run.id !== runId) return false;
  return detail.approvals.some((approval) => approval.state.state === 'pending');
}

function isBlockingOrActiveRun(run: RunSummary, activeDetail: RunDetail | undefined): boolean {
  if (isLiveRun(run)) return true;
  if (run.pause?.state === 'pausing' || run.pause?.state === 'paused') return true;
  if (run.unsettledProcesses > 0) return true;
  return hasPendingApprovalInDetail(activeDetail, run.id);
}

function pickRunBarCandidate(
  sessionTurns: readonly ChatTurnItem[],
  projectRuns: readonly RunSummary[],
  targetWorkspaceId: string | undefined,
  activeDetail: RunDetail | undefined,
): RunSummary | undefined {
  if (activeDetail && sessionTurns.some((t) => t.run.id === activeDetail.run.id)) {
    if (isBlockingOrActiveRun(activeDetail.run, activeDetail)) return activeDetail.run;
  }
  for (let i = sessionTurns.length - 1; i >= 0; i -= 1) {
    const run = sessionTurns[i]!.run;
    if (isBlockingOrActiveRun(run, activeDetail)) return run;
  }
  if (!targetWorkspaceId) return undefined;
  return projectRuns.find((run) => run.workspaceId === targetWorkspaceId && isBlockingOrActiveRun(run, activeDetail));
}

type RunBarClassification = {
  state: 'waiting' | 'stopPending' | 'pausing' | 'paused' | 'running';
  dotState: StatusDotState;
  label: string;
  detail: string;
};

function classifyPauseOrStopState(run: RunSummary): RunBarClassification | null {
  const paused = pauseLine(run);
  if (run.pause?.state === 'paused' && paused) {
    return { state: 'paused', dotState: 'idle', label: paused.label, detail: paused.detail };
  }
  if (run.pause?.state === 'pausing' && paused) {
    return { state: 'pausing', dotState: 'running', label: paused.label, detail: paused.detail };
  }
  if (run.stopRequest !== null && isLiveRun(run)) {
    return { state: 'stopPending', dotState: 'running', label: '正在停止', detail: stopView(run).note };
  }
  return null;
}

function classifyRunBarState(run: RunSummary, hasPendingApproval: boolean): RunBarClassification {
  if (hasPendingApproval) {
    return {
      state: 'waiting',
      dotState: 'waiting',
      label: '待审批',
      detail: '存在越界审批待确认，请直接在对话流中处理',
    };
  }
  if (run.unsettledProcesses > 0) {
    return { state: 'stopPending', dotState: 'failed', label: '停止未决', detail: stopView(run).note };
  }
  const pauseOrStop = classifyPauseOrStopState(run);
  if (pauseOrStop) return pauseOrStop;
  const desc = describeRun(run.status, run.lastAttemptUnreachable);
  return { state: 'running', dotState: 'running', label: desc.label, detail: desc.detail || turnText(run.turnSeq) };
}

/** 仅在当前会话或目标工作目录存在运行中、暂停中、待审批或停止未决 Run 时浮现 RunBar（零虚构队列）。 */
export function projectFloatingRunBar(input: {
  sessionTurns: readonly ChatTurnItem[];
  projectRuns: readonly RunSummary[];
  targetWorkspaceId: string | undefined;
  activeDetail: RunDetail | undefined;
}): FloatingRunBarModel {
  const run = pickRunBarCandidate(input.sessionTurns, input.projectRuns, input.targetWorkspaceId, input.activeDetail);
  if (!run) return { visible: false };
  const hasPendingApproval = hasPendingApprovalInDetail(input.activeDetail, run.id);
  const classified = classifyRunBarState(run, hasPendingApproval);
  return {
    visible: true,
    run,
    ...classified,
    canStop: stopView(run).canStop,
    hasPendingApproval,
    hasUnsettledProcesses: run.unsettledProcesses > 0,
    matchedDetail: input.activeDetail?.run.id === run.id ? input.activeDetail : undefined,
  };
}

/** 对话主流验证结果摘要条：直接消费 verificationView.reportView，严守三类结论分离。 */
export function projectVerificationStrip(
  view: VerificationView | null,
  selectedTaskId: string | null,
): VerificationStripModel {
  if (!selectedTaskId || !view) {
    return { shown: false, heading: '', tone: 'muted', gaps: '', unsaved: '', separationNote: '' };
  }
  const report = reportView(view);
  return {
    shown: true,
    heading: report.heading,
    tone: report.tone,
    gaps: report.gaps,
    unsaved: report.unsaved,
    separationNote: REPORT_NOTE,
  };
}

/** Composer 当前模型服务只读状态芯片：仅呈现已配置的真实模型服务，绝不虚构多模型路由下拉。 */
export function projectComposerModelChip(readiness: RunReadiness | undefined): ComposerModelChipModel {
  if (!readiness) {
    return { label: '读取模型服务…', title: '前往设置 → 模型服务与价格表', configured: false };
  }
  const service = readiness.modelService;
  if (!service) {
    return {
      label: '未配置模型服务',
      title: readiness.blocked ?? '点击前往设置 → 模型服务与价格表',
      configured: false,
    };
  }
  return {
    label: `${service.label} · ${service.modelId}`,
    title: `${service.protocol}（凭证：${service.credentialSource}）· 点击前往设置 → 模型服务与价格表`,
    configured: true,
  };
}

/** 计算对话流底部安全留白：随悬浮 dock 实高适配，防止最后一条消息、审批卡或恢复按钮被遮挡。 */
export function computeStreamBottomClearance(dockHeightPx: number, hasRunBar: boolean): number {
  const floor = hasRunBar ? MIN_CLEARANCE_WITH_RUNBAR : MIN_CLEARANCE_NO_RUNBAR;
  const measured = Number.isFinite(dockHeightPx) && dockHeightPx > 0 ? Math.ceil(dockHeightPx) + DOCK_EXTRA_PADDING : 0;
  return Math.max(floor, measured);
}
