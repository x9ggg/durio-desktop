// 工作台居中 760px 对话主流 + Welcome 空白态 + 底部 800px 悬浮 RunBar／Composer（票 165）。
// 严格遵守：Agent 回复仅渲染 React 纯文本节点 + whitespace-pre-wrap（零 Markdown 解析），
// 底部安全留白随悬浮 dock 实高自适应，右侧栏关闭时全部阻塞动作（审批、暂停/继续、停止、恢复、SendGate）原地 100% 可达。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type {
  GatewayStatus,
  ModelRequestView,
  ProjectView,
  RunAcceptance,
  RunSummary,
  ToolCallRecords,
  ToolCallView,
  TurnSubmission,
  VerificationView,
  WorkspaceView,
} from '@durio/protocol';
import { restartNote } from '../approvalView.ts';
import { describeGatewayObservation, type GatewayObservationBanner } from '../gatewayView.ts';
import { revealFocused } from '../gitOperationLogView.ts';
import type { EraseProjectProjection } from '../projectErasureView.ts';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import { Facts, type Buffers } from '../RunsPanel.tsx';
import { isLiveRun, newSessionDraftStatus, ToolRecordsList, type RunHost, type SessionSummary } from '../runs/index.ts';
import { acceptanceOutcome, describeToolCall, DOT } from '../runView.ts';
import { composerTask, type NextTurn } from '../turnContextView.ts';
import { Button, Icon, Mark, Notice, SelectChip, StatusDot, TONE_TO_DOT, Tag } from '../ui/index.ts';
import type { CurrentView } from '../workspaceView.ts';
import { ChatComposer } from './ChatComposer.tsx';
import {
  computeStreamBottomClearance,
  projectChatTurns,
  projectFloatingRunBar,
  projectVerificationStrip,
  type ChatChangeBatchSummary,
  type ChatTurnItem,
  type VerificationStripModel,
} from './chatStreamModel.ts';
import { ApprovalCard, ErrorLine, StopButton, useClearableContent } from './ChatTurnControls.tsx';
import { FloatingRunBar } from './FloatingRunBar.tsx';

export type ChatStreamViewProps = {
  project: ProjectView | null | undefined;
  workspace: WorkspaceView | null | undefined;
  workspaceSummary: CurrentView;
  openFolderLabel: string;
  openFolderDisabled: boolean;
  noticeText?: string;
  noticeClassName?: string;
  projectsError?: string;
  erasureBanner?: EraseProjectProjection;
  onDismissErasureBanner?: () => void;
  buffers: Buffers;
  next: NextTurn;
  runHost: RunHost;
  gatewayStatus?: GatewayStatus | null;
  verificationView?: VerificationView | null;
  onRefused: () => void;
  onOpenFolder: () => void;
  onCloneRepository: () => void;
  onQuickSwitchProject: () => void;
  onOpenChangesTab: (batchId?: string) => void;
  onOpenVerificationTab: () => void;
  onOpenModelSettings: () => void;
  onOpenTrace: (run: RunSummary) => void;
};

function useDockHeight(ref: React.RefObject<HTMLDivElement | null>): number {
  const [height, setHeight] = useState(0);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setHeight(el.getBoundingClientRect().height);
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return height;
}

function ErasureNotice({ banner, onDismiss }: { banner?: EraseProjectProjection; onDismiss?: () => void }) {
  if (!banner) return null;
  return (
    <Notice tone="info" aria-label="项目清除结果" title={banner.text} onClose={onDismiss} className="mb-3">
      {banner.details.length > 0 && (
        <ul className="mt-1.5 list-disc space-y-0.5 pl-4 text-muted">
          {banner.details.map((line) => (
            <li key={line} className="break-all">
              {line}
            </li>
          ))}
        </ul>
      )}
    </Notice>
  );
}

function ChatToolStep({
  tool,
  requests,
  restart,
  focused,
  focusSeq,
  cleared,
}: {
  tool: ToolCallView;
  requests: ModelRequestView[];
  restart: string;
  focused: boolean;
  focusSeq: number;
  cleared: boolean;
}) {
  const [open, setOpen] = useState(focused);
  const stepRef = useRef<HTMLDivElement>(null);
  const records = useClearableContent<ToolCallRecords>(cleared);
  const shown = describeToolCall(tool, requests, cleared);

  useEffect(() => {
    if (focused) {
      setOpen(true);
      revealFocused(true, stepRef.current);
    }
  }, [focused, focusSeq]);

  const loadRecords = () => records.load(() => invoke<ToolCallRecords>('tool_call_records', { toolCallId: tool.id }));

  return (
    <div
      ref={stepRef}
      data-focused={focused}
      data-tool-call-id={tool.id}
      className="rounded-lg border border-line bg-subtle text-xs data-[focused=true]:ring-2 data-[focused=true]:ring-focus-ring"
    >
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center gap-2 px-3 py-2 text-left hover:bg-hover"
      >
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={13} className="shrink-0 text-muted" />
        <span className={`size-2 shrink-0 rounded-full ${DOT[shown.tone]}`} />
        <span className="min-w-0 flex-1 truncate font-medium text-primary">{shown.label}</span>
        {tool.gitEffects != null && <Tag tone="outline">Git 效果</Tag>}
      </button>
      {open && (
        <div className="border-t border-line px-3 py-2.5">
          <ErrorLine error={shown.detail} />
          {restart && <p className="mb-1.5 text-active">{restart}</p>}
          <Facts facts={shown.facts} />
          {!cleared && (
            <button type="button" onClick={loadRecords} className="mt-2 text-brand underline">
              查看完整输出与交给模型的结果
            </button>
          )}
          <ErrorLine error={records.error} />
          <ToolRecordsList records={records.value} tool={tool} requests={requests} maxHeightClass="max-h-60" />
        </div>
      )}
    </div>
  );
}

function ChangeBatchSummaryCard({
  summary,
  onOpenChangesTab,
}: {
  summary: ChatChangeBatchSummary;
  onOpenChangesTab: (batchId?: string) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onOpenChangesTab(summary.batches.at(-1)?.id)}
      className="flex w-full items-center justify-between gap-3 rounded-lg border border-line bg-raised px-3.5 py-2.5 text-left text-xs hover:bg-hover"
    >
      <div className="flex min-w-0 items-center gap-2">
        <Icon name="file-diff" size={15} className="shrink-0 text-muted" />
        <div className="min-w-0">
          <p className="truncate font-medium text-primary">
            改动批次（{summary.count} 批）· {summary.latestLabel}
          </p>
          <p className="text-[11px] text-muted">
            点击展开右侧栏「改动」审阅与恢复
            {summary.pinnedCount > 0 ? ` · 已固定 ${summary.pinnedCount} 批` : ''}
            {summary.hasRetentionCleared ? ' · 含已清理检查点' : ''}
          </p>
        </div>
      </div>
      <Icon name="chevron-right" size={14} className="shrink-0 text-muted" />
    </button>
  );
}

function VerificationSummaryStrip({
  strip,
  onOpenVerificationTab,
}: {
  strip: VerificationStripModel;
  onOpenVerificationTab: () => void;
}) {
  if (!strip.shown) return null;
  return (
    <button
      type="button"
      onClick={onOpenVerificationTab}
      aria-label={`项目验证摘要：${strip.heading}，点击展开右侧栏验证标签页`}
      className="flex w-full items-start justify-between gap-3 rounded-lg border border-line bg-raised px-3.5 py-2.5 text-left text-xs hover:bg-hover"
    >
      <div className="flex min-w-0 flex-col gap-1">
        <span className="flex items-center gap-2 font-medium text-primary">
          <StatusDot state={TONE_TO_DOT[strip.tone]} label={strip.heading} showLabel={false} />
          {strip.heading}
        </span>
        {strip.gaps && <span className="text-err">{strip.gaps}</span>}
        {strip.unsaved && <span className="text-active">{strip.unsaved}</span>}
        <span className="text-[11px] text-muted">{strip.separationNote}</span>
      </div>
      <span className="flex shrink-0 items-center gap-1 pt-0.5 text-muted">
        验证
        <Icon name="chevron-right" size={14} />
      </span>
    </button>
  );
}

function ChatTurnUserBubble({
  turn,
  onSelectRun,
  onOpenTrace,
}: {
  turn: ChatTurnItem;
  onSelectRun: () => void;
  onOpenTrace: (run: RunSummary) => void;
}) {
  return (
    <div className="du-msg du-msg-user">
      <div className="du-msg-col">
        <div className="du-bubble whitespace-pre-wrap">{turn.userText}</div>
        <div className="flex flex-wrap items-center justify-end gap-2 text-[11px] text-muted">
          <span>{turn.turnLabel}</span>
          {turn.workspaceBadge && (
            <Tag mono>
              {turn.workspaceBadge.label}
              {turn.workspaceBadge.removed ? ' · 已移除' : ''}
            </Tag>
          )}
          <button type="button" onClick={onSelectRun} className="underline hover:text-primary">
            {turn.isSelectedRun ? '当前选中' : '查看本轮明细'}
          </button>
          <button type="button" onClick={() => onOpenTrace(turn.run)} className="underline hover:text-primary">
            追踪
          </button>
        </div>
      </div>
    </div>
  );
}

function ChatTurnNoticesAndRecovery({
  turn,
  revision,
  onContinueRebuild,
  blockingAnchorRef,
}: {
  turn: ChatTurnItem;
  revision: number;
  onContinueRebuild: () => void;
  blockingAnchorRef?: React.RefObject<HTMLDivElement | null>;
}) {
  const anchorRecovery = turn.run.unsettledProcesses > 0 && turn.approvals.length === 0;
  return (
    <>
      {turn.notices.map((notice) => (
        <Notice
          key={notice.key}
          tone={notice.tone}
          title={notice.title}
          actions={
            notice.canRebuildContinue ? (
              <Button size="sm" variant="primary" icon="play" onClick={onContinueRebuild}>
                继续（新 Run）
              </Button>
            ) : undefined
          }
        >
          {notice.detail}
        </Notice>
      ))}
      {turn.isSelectedRun && (
        <div ref={anchorRecovery ? blockingAnchorRef : undefined}>
          <RecoveryPanel runId={turn.run.id} revision={revision} />
        </div>
      )}
    </>
  );
}

function ChatTurnBlock({
  turn,
  revision,
  focusedToolCallId,
  focusToolCallSeq,
  onSelectRun,
  onOpenChangesTab,
  onOpenTrace,
  onContinueRebuild,
  onResendFollowUp,
  onResolveFollowUpChoice,
  blockingAnchorRef,
}: {
  turn: ChatTurnItem;
  revision: number;
  focusedToolCallId?: string;
  focusToolCallSeq: number;
  onSelectRun: () => void;
  onOpenChangesTab: (batchId?: string) => void;
  onOpenTrace: (run: RunSummary) => void;
  onContinueRebuild: () => void;
  onResendFollowUp?: (input: string) => void;
  onResolveFollowUpChoice?: (mode: 'queueNext' | 'stopAndStart', run: RunSummary, input: string) => void;
  blockingAnchorRef?: React.RefObject<HTMLDivElement | null>;
}) {
  const cleared = turn.run.contentClearedAt !== null;
  const hasBlocking = turn.approvals.some((a) => a.state.state === 'pending') || turn.run.unsettledProcesses > 0;

  return (
    <article data-run-id={turn.run.id} data-selected-run={turn.isSelectedRun} className="flex flex-col gap-3">
      <ChatTurnUserBubble turn={turn} onSelectRun={onSelectRun} onOpenTrace={onOpenTrace} />
      <div className="flex flex-col gap-2.5">
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
          <span className={`size-2 shrink-0 rounded-full ${DOT[turn.statusTone]}`} />
          <span className="font-medium text-primary">{turn.statusLabel}</span>
          <StopButton runId={turn.run.id} canStop={turn.canStop} />
        </div>
        {turn.toolCalls.length > 0 && (
          <section className="flex flex-col gap-1.5" aria-label="工具调用步骤">
            {turn.toolCalls.map((tool) => (
              <ChatToolStep
                key={tool.id}
                tool={tool}
                requests={turn.modelRequests}
                restart={restartNote(tool, turn.approvals)}
                focused={tool.id === focusedToolCallId}
                focusSeq={focusToolCallSeq}
                cleared={cleared}
              />
            ))}
          </section>
        )}
        {/* 严格纯文本 React 文本节点 + whitespace-pre-wrap（绝不做 Markdown 解析，保持原样字面量复制语义）。 */}
        {turn.assistantText && <div className="du-msg du-msg-ai whitespace-pre-wrap">{turn.assistantText}</div>}
        {turn.followups.length > 0 && (
          <section className="flex flex-col gap-2" aria-label="运行中追问">
            {turn.followups.map((item) => (
              <div
                key={item.followup.id}
                data-followup-id={item.followup.id}
                data-followup-state={item.followup.state}
                className="du-msg du-msg-user"
              >
                <div className="du-msg-col">
                  <div className="du-bubble whitespace-pre-wrap">{item.text}</div>
                  <div className="flex flex-wrap items-center justify-end gap-2 text-[11px] text-muted">
                    <StatusDot state={TONE_TO_DOT[item.tone]} label={item.label} showLabel={false} />
                    <span>追问 #{item.followup.seqInRun}</span>
                    <Tag tone="outline">{item.label}</Tag>
                    {item.reason && <span className="text-err">{item.reason}</span>}
                    {item.requiresTwoChoice && !item.cleared && onResolveFollowUpChoice && (
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Button
                          size="sm"
                          variant="primary"
                          onClick={() => onResolveFollowUpChoice('queueNext', turn.run, item.text)}
                        >
                          排作下一条 Run
                        </Button>
                        <Button
                          size="sm"
                          variant="danger"
                          onClick={() => onResolveFollowUpChoice('stopAndStart', turn.run, item.text)}
                        >
                          先停再启新 Run
                        </Button>
                      </div>
                    )}
                    {item.canResend && !item.cleared && onResendFollowUp && (
                      <Button size="sm" variant="ghost" onClick={() => onResendFollowUp(item.text)}>
                        作为新 Run 重发
                      </Button>
                    )}
                  </div>
                </div>
              </div>
            ))}
          </section>
        )}
        {turn.approvals.length > 0 && (
          <div ref={hasBlocking ? blockingAnchorRef : undefined} className="flex flex-col gap-2">
            {turn.approvals.map((approval) => (
              <ApprovalCard key={approval.id} approval={approval} tools={turn.toolCalls} run={turn.run} />
            ))}
          </div>
        )}
        {turn.changeBatches && (
          <ChangeBatchSummaryCard summary={turn.changeBatches} onOpenChangesTab={onOpenChangesTab} />
        )}
        <ChatTurnNoticesAndRecovery
          turn={turn}
          revision={revision}
          onContinueRebuild={onContinueRebuild}
          blockingAnchorRef={blockingAnchorRef}
        />
      </div>
    </article>
  );
}

function WelcomeEmptyView({
  project,
  workspaceSummary,
  openFolderLabel,
  openFolderDisabled,
  recentSessions,
  draftNoticeSummary,
  onOpenFolder,
  onCloneRepository,
  onQuickSwitchProject,
  onSelectSession,
  composerSlot,
}: {
  project: ProjectView | null | undefined;
  workspaceSummary: CurrentView;
  openFolderLabel: string;
  openFolderDisabled: boolean;
  recentSessions: readonly SessionSummary[];
  draftNoticeSummary?: string;
  onOpenFolder: () => void;
  onCloneRepository: () => void;
  onQuickSwitchProject: () => void;
  onSelectSession: (session: SessionSummary) => void;
  composerSlot: React.ReactNode;
}) {
  const projectName = project?.project.name;
  const workspaceRoot = workspaceSummary.shown ? workspaceSummary.root : undefined;

  return (
    <div className="du-welcome">
      <Mark size={44} />
      <h1 className="du-welcome-t">说说你想做什么</h1>

      <div className="du-welcome-chips">
        {projectName && <SelectChip icon="folder" label={projectName} onClick={onQuickSwitchProject} />}
        {workspaceRoot && (
          <Tag mono title={workspaceRoot}>
            {workspaceRoot}
          </Tag>
        )}
      </div>

      {!workspaceSummary.shown && <p className="text-center text-sm text-muted">{workspaceSummary.message}</p>}

      <div className="flex flex-wrap items-center justify-center gap-2">
        <Button size="sm" variant="primary" icon="folder" disabled={openFolderDisabled} onClick={onOpenFolder}>
          {openFolderLabel}
        </Button>
        <Button size="sm" icon="branch" onClick={onCloneRepository}>
          克隆仓库…
        </Button>
        <Button size="sm" variant="ghost" icon="search" onClick={onQuickSwitchProject}>
          切换项目（⌘P #）
        </Button>
      </div>

      {draftNoticeSummary && (
        <Notice tone="info" className="w-full">
          {draftNoticeSummary}
        </Notice>
      )}

      <div className="du-welcome-box">{composerSlot}</div>

      {recentSessions.length > 0 && (
        <div className="du-welcome-recent">
          <div className="du-welcome-h">继续最近的会话</div>
          {recentSessions.slice(0, 5).map((session) => (
            <button key={session.key} type="button" className="du-welcome-row" onClick={() => onSelectSession(session)}>
              <StatusDot state={session.status.dotState} label={session.status.label} showLabel={false} />
              <span className="min-w-0 flex-1 truncate">{session.title}</span>
              <span className="text-xs text-muted">{session.status.label}</span>
              <Icon name="chevron-right" size={14} className="shrink-0 text-faint" />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function useChatStreamModel(
  runHost: RunHost,
  verificationView?: VerificationView | null,
  gatewayStatus?: GatewayStatus | null,
) {
  const turns = useMemo(
    () =>
      projectChatTurns({
        projectId: runHost.projectId,
        selectedSessionId: runHost.selectedSessionId,
        isNewSession: runHost.isNewSession,
        projectRuns: runHost.projectRuns,
        taskRuns: runHost.taskRuns,
        activeDetail: runHost.activeDetail,
        pendingAccepted: runHost.pendingAccepted,
        pinnedRun: runHost.pinnedRun,
        live: runHost.live,
        showWorkspaceBadge: runHost.showWorkspaceBadge,
      }),
    [
      runHost.projectId,
      runHost.selectedSessionId,
      runHost.isNewSession,
      runHost.projectRuns,
      runHost.taskRuns,
      runHost.activeDetail,
      runHost.pendingAccepted,
      runHost.pinnedRun,
      runHost.live,
      runHost.showWorkspaceBadge,
    ],
  );
  const runBar = useMemo(
    () =>
      projectFloatingRunBar({
        sessionTurns: turns,
        projectRuns: runHost.projectRuns,
        targetWorkspaceId: runHost.targetWorkspace?.workspace.id,
        activeDetail: runHost.activeDetail,
        queuedRuns: runHost.queuedRuns,
        occupancy: runHost.executionOccupancy,
        gatewayStatus,
      }),
    [
      turns,
      runHost.projectRuns,
      runHost.targetWorkspace?.workspace.id,
      runHost.activeDetail,
      runHost.queuedRuns,
      runHost.executionOccupancy,
      gatewayStatus,
    ],
  );
  const verificationStrip = useMemo(
    () => projectVerificationStrip(verificationView ?? null, runHost.selectedTaskId),
    [verificationView, runHost.selectedTaskId],
  );
  return { turns, runBar, verificationStrip };
}

function StreamFeedbackHeader({
  erasureBanner,
  onDismissErasureBanner,
  observation,
  noticeText,
  noticeClassName,
  error,
}: {
  erasureBanner?: EraseProjectProjection;
  onDismissErasureBanner?: () => void;
  observation?: GatewayObservationBanner | null;
  noticeText?: string;
  noticeClassName?: string;
  error?: string;
}) {
  return (
    <>
      {observation && (
        <Notice
          tone={observation.tone}
          aria-label={observation.ariaLabel}
          title={`${observation.badge} · ${observation.title}`}
          className="mb-3"
        >
          <p>{observation.summary}</p>
          <p className="mt-0.5 text-muted">{observation.detail}</p>
        </Notice>
      )}
      <ErasureNotice banner={erasureBanner} onDismiss={onDismissErasureBanner} />
      {noticeText && <p className={`text-xs break-all ${noticeClassName ?? 'text-muted'}`}>{noticeText}</p>}
      <ErrorLine error={error} />
    </>
  );
}

function ChatComposerDock({
  runHost,
  runBar,
  buffers,
  next,
  onRefused,
  onOpenModelSettings,
  textareaRef,
  onFocusBlocking,
  onSelectBarRun,
}: {
  runHost: RunHost;
  runBar: ReturnType<typeof projectFloatingRunBar>;
  buffers: Buffers;
  next: NextTurn;
  onRefused: () => void;
  onOpenModelSettings: () => void;
  textareaRef: React.RefObject<HTMLTextAreaElement | null>;
  onFocusBlocking: () => void;
  onSelectBarRun: () => void;
}) {
  const activeRun =
    !runHost.isNewSession && runHost.selectedTaskId
      ? (runHost.taskRuns.find((r) => isLiveRun(r)) ??
        (runHost.activeDetail &&
        runHost.activeDetail.run.taskId === runHost.selectedTaskId &&
        isLiveRun(runHost.activeDetail.run)
          ? runHost.activeDetail.run
          : undefined))
      : undefined;

  const activeRunUnsupportedFollowUp = Boolean(
    activeRun &&
    runHost.activeDetail?.run.id === activeRun.id &&
    runHost.activeDetail.followups.some((f) => f.state === 'unsupported'),
  );

  return (
    <>
      <FloatingRunBar
        model={runBar}
        onFocusBlocking={onFocusBlocking}
        onSelectRun={onSelectBarRun}
        onReorderQueued={(id, dir) => void runHost.reorderQueuedRun(id, dir)}
        onCancelQueued={(id) => void runHost.cancelQueuedRun(id)}
        onConfirmQueued={(id) => void runHost.confirmQueuedRun(id)}
      />
      <ChatComposer
        readiness={runHost.readiness}
        workspace={runHost.targetWorkspace}
        selector={runHost.selector}
        onSelectWorkspace={runHost.selectTargetWorkspace}
        instructionsToggle={runHost.instructionsToggle}
        onToggleInstructions={(wsId, enabled) => void runHost.toggleWorkspaceInstructions(wsId, enabled)}
        buffers={buffers}
        next={next}
        task={{
          id: runHost.selectedTaskId,
          line: composerTask(runHost.taskRuns, runHost.selectedTaskId),
          reset: runHost.resetTask,
        }}
        activeRun={activeRun}
        activeRunUnsupportedFollowUp={activeRunUnsupportedFollowUp}
        onAccepted={runHost.recordAcceptedRun}
        onQueued={() => runHost.refreshQueue()}
        onFollowUpAccepted={() => runHost.refresh()}
        onRefused={onRefused}
        onOpenModelSettings={onOpenModelSettings}
        textareaRef={textareaRef}
      />
    </>
  );
}

function ActiveChatStream({
  turns,
  runHost,
  verificationStrip,
  hasRunBar,
  feedback,
  composerElement,
  blockingAnchorRef,
  onOpenChangesTab,
  onOpenVerificationTab,
  onOpenTrace,
  onContinueRebuild,
  onResendFollowUp,
  onResolveFollowUpChoice,
}: {
  turns: ChatTurnItem[];
  runHost: RunHost;
  verificationStrip: VerificationStripModel;
  hasRunBar: boolean;
  feedback: React.ReactNode;
  composerElement: React.ReactNode;
  blockingAnchorRef: React.RefObject<HTMLDivElement | null>;
  onOpenChangesTab: (batchId?: string) => void;
  onOpenVerificationTab: () => void;
  onOpenTrace: (run: RunSummary) => void;
  onContinueRebuild: () => void;
  onResendFollowUp: (input: string) => void;
  onResolveFollowUpChoice: (mode: 'queueNext' | 'stopAndStart', run: RunSummary, input: string) => void;
}) {
  const dockRef = useRef<HTMLDivElement>(null);
  const dockHeight = useDockHeight(dockRef);
  const bottomClearance = computeStreamBottomClearance(dockHeight, hasRunBar);

  return (
    <div className="du-chat-root">
      <section className="du-chat-scroll" aria-label="对话主流">
        <div className="du-stream" style={{ paddingBottom: `${bottomClearance}px` }}>
          {feedback}
          {turns.map((turn) => (
            <ChatTurnBlock
              key={turn.run.id}
              turn={turn}
              revision={runHost.revision}
              focusedToolCallId={runHost.focusedToolCallId}
              focusToolCallSeq={runHost.focusToolCallSeq}
              onSelectRun={() => runHost.selectRun(turn.run)}
              onOpenChangesTab={onOpenChangesTab}
              onOpenTrace={onOpenTrace}
              onContinueRebuild={onContinueRebuild}
              onResendFollowUp={onResendFollowUp}
              onResolveFollowUpChoice={onResolveFollowUpChoice}
              blockingAnchorRef={blockingAnchorRef}
            />
          ))}
          <VerificationSummaryStrip strip={verificationStrip} onOpenVerificationTab={onOpenVerificationTab} />
        </div>
      </section>
      <div ref={dockRef} className="du-dock">
        {composerElement}
      </div>
    </div>
  );
}

function resolveStreamError(
  projectsError: string | undefined,
  runHost: RunHost,
  showWelcome: boolean,
): string | undefined {
  return projectsError ?? runHost.hostError ?? (showWelcome ? undefined : runHost.detailError);
}

function focusElement(el: HTMLElement | null, block: ScrollLogicalPosition) {
  if (!el) return;
  el.focus();
  el.scrollIntoView({ behavior: 'smooth', block });
}

export function ChatStreamView(props: ChatStreamViewProps) {
  const {
    project,
    workspaceSummary,
    openFolderLabel,
    openFolderDisabled,
    noticeText,
    noticeClassName,
    projectsError,
    erasureBanner,
    onDismissErasureBanner,
    buffers,
    next,
    runHost,
    gatewayStatus,
    verificationView,
    onRefused,
    onOpenFolder,
    onCloneRepository,
    onQuickSwitchProject,
    onOpenChangesTab,
    onOpenVerificationTab,
    onOpenModelSettings,
    onOpenTrace,
  } = props;

  const composerTextareaRef = useRef<HTMLTextAreaElement>(null);
  const blockingAnchorRef = useRef<HTMLDivElement>(null);
  const { turns, runBar, verificationStrip } = useChatStreamModel(runHost, verificationView, gatewayStatus);
  const observation = useMemo(() => describeGatewayObservation(gatewayStatus), [gatewayStatus]);
  const draftNotice = runHost.isNewSession ? newSessionDraftStatus(next) : null;
  const showWelcome = runHost.isNewSession || turns.length === 0;

  const focusComposer = () => focusElement(composerTextareaRef.current, 'nearest');
  const resendFollowUp = (text: string) => {
    next.edit(text);
    focusComposer();
  };
  const resolveFollowUpChoice = (mode: 'queueNext' | 'stopAndStart', run: RunSummary, input: string) => {
    const dispatch = async (decision: string | undefined) => {
      if (mode === 'stopAndStart') {
        try {
          await invoke('stop_run', { runId: run.id });
        } catch (err) {
          runHost.setHostError(String(err));
          return;
        }
      }
      const submissionPayload: TurnSubmission = {
        workspaceId: run.workspaceId,
        input,
        taskId: null,
        attachments: [],
        gateDecision: decision ?? null,
        idempotencyKey: crypto.randomUUID(),
      };
      try {
        const reply = await invoke<RunAcceptance>('start_run', { submission: submissionPayload });
        const outcome = acceptanceOutcome(reply);
        if (reply.kind === 'accepted') {
          runHost.setHostError(undefined);
          runHost.recordAcceptedRun(reply.run);
        } else if (reply.kind === 'queued') {
          runHost.setHostError(undefined);
          runHost.refreshQueue();
        } else if (outcome.error) {
          runHost.setHostError(outcome.error);
          onRefused();
        }
      } catch (err) {
        runHost.setHostError(String(err));
        onRefused();
      }
    };
    void buffers.editor.send(dispatch, undefined, { targetWorkspaceId: run.workspaceId, attachments: [] });
  };
  const selectBarRun = () => {
    if (runBar.visible && runBar.run) runHost.selectRun(runBar.run);
  };
  const focusBlocking = () => {
    selectBarRun();
    blockingAnchorRef.current?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  };

  const composerElement = (
    <ChatComposerDock
      runHost={runHost}
      runBar={runBar}
      buffers={buffers}
      next={next}
      onRefused={onRefused}
      onOpenModelSettings={onOpenModelSettings}
      textareaRef={composerTextareaRef}
      onFocusBlocking={focusBlocking}
      onSelectBarRun={selectBarRun}
    />
  );

  const feedback = (
    <StreamFeedbackHeader
      erasureBanner={erasureBanner}
      onDismissErasureBanner={onDismissErasureBanner}
      observation={observation}
      noticeText={noticeText}
      noticeClassName={noticeClassName}
      error={resolveStreamError(projectsError, runHost, showWelcome)}
    />
  );

  if (showWelcome) {
    return (
      <div className="du-chat-root">
        <div className="du-chat-scroll">
          <div className="mx-auto w-full max-w-[var(--layout-composer)] px-5 pt-4">{feedback}</div>
          <WelcomeEmptyView
            project={project}
            workspaceSummary={workspaceSummary}
            openFolderLabel={openFolderLabel}
            openFolderDisabled={openFolderDisabled}
            recentSessions={runHost.sessionTree.sessions}
            draftNoticeSummary={draftNotice?.summary}
            onOpenFolder={onOpenFolder}
            onCloneRepository={onCloneRepository}
            onQuickSwitchProject={onQuickSwitchProject}
            onSelectSession={runHost.selectSession}
            composerSlot={composerElement}
          />
        </div>
      </div>
    );
  }

  return (
    <ActiveChatStream
      turns={turns}
      runHost={runHost}
      verificationStrip={verificationStrip}
      hasRunBar={runBar.visible}
      feedback={feedback}
      composerElement={composerElement}
      blockingAnchorRef={blockingAnchorRef}
      onOpenChangesTab={onOpenChangesTab}
      onOpenVerificationTab={onOpenVerificationTab}
      onOpenTrace={onOpenTrace}
      onContinueRebuild={focusComposer}
      onResendFollowUp={resendFollowUp}
      onResolveFollowUpChoice={resolveFollowUpChoice}
    />
  );
}
