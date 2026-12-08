// 工作台居中 760px 对话主流 + Welcome 空白态 + 底部 800px 悬浮 RunBar／Composer（票 181）。
// 结构化工具步三级折叠 + 自动豁免展开、离线受控轻量 Markdown RichText、内联卡片对齐 .du-perm/.du-cc/.du-vr/.du-notice。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type {
  GatewayStatus,
  ModelRequestView,
  ProjectView,
  RunAcceptance,
  RunSummary,
  ToolCallRecords,
  TurnSubmission,
  VerificationView,
  WorkspaceView,
} from '@durio/protocol';
import { CLEARED } from '../contentCleanupView.ts';
import { describeGatewayObservation, type GatewayObservationBanner } from '../gatewayView.ts';
import { jumpToToolCall, revealFocused } from '../gitOperationLogView.ts';
import type { EraseProjectProjection } from '../projectErasureView.ts';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import type { Buffers } from '../RunsPanel.tsx';
import { isLiveRun, newSessionDraftStatus, ToolRecordsList, type RunHost, type SessionSummary } from '../runs/index.ts';
import { acceptanceOutcome, type ChatToolStep as ChatToolStepModel } from '../runView.ts';
import { composerTask, type NextTurn } from '../turnContextView.ts';
import { useCopyFeedback } from '../ui/CodeBlock.tsx';
import {
  Button,
  cx,
  Icon,
  IconButton,
  Mark,
  Notice,
  RichText,
  SelectChip,
  StatusDot,
  TONE_TO_DOT,
  Tag,
} from '../ui/index.ts';
import type { CurrentView } from '../workspaceView.ts';
import { ChatComposer } from './ChatComposer.tsx';
import './chat.css';
import {
  computeStreamBottomClearance,
  nextAttemptedKeyOnCleanup,
  projectChatTurns,
  projectFloatingRunBar,
  projectTurnTools,
  projectVerificationStrip,
  shouldFetchToolRecord,
  toolRecordFetchKey,
  type ChatChangeBatchSummary,
  type ChatToolGroupEntry,
  type ChatTurnItem,
  type VerificationStripModel,
} from './chatStreamModel.ts';
import { ApprovalCard, ErrorLine, useClearableContent } from './ChatTurnControls.tsx';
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

function ChatToolStepRow({
  step,
  run,
  requests,
  focusSeq,
  onOpenTrace,
}: {
  step: ChatToolStepModel;
  run: RunSummary;
  requests: ModelRequestView[];
  focusSeq: number;
  onOpenTrace: (run: RunSummary) => void;
}) {
  const [open, setOpen] = useState(step.focused);
  const [loading, setLoading] = useState(false);
  const [retrySeq, setRetrySeq] = useState(0);
  const stepRef = useRef<HTMLDivElement>(null);
  const loadingRef = useRef(false);
  const lastAttemptedKeyRef = useRef<string | null>(null);
  const records = useClearableContent<ToolCallRecords>(step.cleared);
  const loadRecordsRef = useRef(records.load);
  loadRecordsRef.current = records.load;
  const fetchKey = toolRecordFetchKey(step.id, step.tool.outputBytes);

  useEffect(() => {
    if (step.focused) {
      setOpen(true);
      revealFocused(true, stepRef.current);
    }
  }, [step.focused, focusSeq]);

  useEffect(() => {
    if (step.cleared) {
      lastAttemptedKeyRef.current = null;
      loadingRef.current = false;
      setLoading(false);
      return;
    }
    if (
      !shouldFetchToolRecord({
        open,
        cleared: step.cleared,
        loading: loadingRef.current,
        fetchKey,
        lastAttemptedKey: lastAttemptedKeyRef.current,
      })
    ) {
      return;
    }
    let cancelled = false;
    let settled = false;
    lastAttemptedKeyRef.current = fetchKey;
    loadingRef.current = true;
    setLoading(true);
    loadRecordsRef.current(() =>
      invoke<ToolCallRecords>('tool_call_records', { toolCallId: step.id }).finally(() => {
        settled = true;
        if (cancelled) return;
        loadingRef.current = false;
        setLoading(false);
      }),
    );
    return () => {
      cancelled = true;
      loadingRef.current = false;
      setLoading(false);
      lastAttemptedKeyRef.current = nextAttemptedKeyOnCleanup(lastAttemptedKeyRef.current, fetchKey, settled);
    };
  }, [open, step.cleared, step.id, fetchKey, retrySeq]);

  const toggle = () => setOpen((v) => !v);
  const retryLoad = () => {
    lastAttemptedKeyRef.current = null;
    setRetrySeq((n) => n + 1);
  };

  const openProtocolTrace = () => {
    onOpenTrace(run);
    requestAnimationFrame(() => jumpToToolCall({ runId: run.id, toolCallId: step.id }));
  };

  return (
    <div
      ref={stepRef}
      data-focused={step.focused}
      data-tool-call-id={step.id}
      className="du-tool rounded-sm data-[focused=true]:ring-2 data-[focused=true]:ring-focus-ring"
    >
      <button type="button" aria-expanded={open} onClick={toggle} className="du-tool-head">
        <Icon name={step.icon} size={14} className="shrink-0" />
        <span className="du-tool-verb">{step.verb}</span>
        <span className="du-tool-target">{step.target}</span>
        {step.state === 'running' && (
          <span className="du-tool-run">
            <StatusDot state="running" label="执行中" showLabel={false} />
            <span>运行中</span>
          </span>
        )}
        {step.state === 'failed' && step.statusMeta && <span className="du-tool-meta du-del">{step.statusMeta}</span>}
        {step.state === 'ok' && step.durationText && <span className="du-tool-meta">{step.durationText}</span>}
        {step.hasGitEffect && <Tag tone="outline">Git 效果</Tag>}
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={13} className="du-tool-chev shrink-0" />
      </button>
      {step.warningText && (
        <div role="alert" className="du-tool-warn">
          {step.warningText}
        </div>
      )}
      {open && (
        <div className="du-tool-body">
          {step.cleared ? (
            <div className="du-tool-note">{CLEARED}</div>
          ) : loading && !records.value ? (
            <div className="du-tool-note">正在加载输出…</div>
          ) : (
            <ToolRecordsList
              records={records.value}
              tool={step.tool}
              requests={requests}
              maxHeightClass="max-h-60"
              variant="stream"
            />
          )}
          {records.error && (
            <div className="du-tool-err">
              <span>{records.error}</span>
              <Button size="sm" variant="ghost" onClick={retryLoad}>
                重试加载
              </Button>
            </div>
          )}
          <div className="flex items-center justify-end border-t border-line px-3 py-1.5 font-sans text-xs">
            <button type="button" onClick={openProtocolTrace} className="du-link">
              在追踪中查看协议记录
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

function ChatToolGroupRow({
  entry,
  run,
  requests,
  focusSeq,
  onOpenTrace,
}: {
  entry: Extract<ChatToolGroupEntry, { kind: 'group' }>;
  run: RunSummary;
  requests: ModelRequestView[];
  focusSeq: number;
  onOpenTrace: (run: RunSummary) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className="du-group">
      <button type="button" aria-expanded={open} onClick={() => setOpen((v) => !v)} className="du-tool-head">
        <Icon name={entry.icon} size={14} className="shrink-0" />
        <span className="du-group-t">{entry.summary}</span>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={13} className="du-tool-chev shrink-0" />
      </button>
      {open && (
        <div className="du-group-b">
          {entry.steps.map((step) => (
            <ChatToolStepRow
              key={step.id}
              step={step}
              run={run}
              requests={requests}
              focusSeq={focusSeq}
              onOpenTrace={onOpenTrace}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function ChatToolEntries({
  entries,
  run,
  requests,
  focusSeq,
  onOpenTrace,
}: {
  entries: readonly ChatToolGroupEntry[];
  run: RunSummary;
  requests: ModelRequestView[];
  focusSeq: number;
  onOpenTrace: (run: RunSummary) => void;
}) {
  return (
    <>
      {entries.map((entry) =>
        entry.kind === 'group' ? (
          <ChatToolGroupRow
            key={entry.key}
            entry={entry}
            run={run}
            requests={requests}
            focusSeq={focusSeq}
            onOpenTrace={onOpenTrace}
          />
        ) : (
          <ChatToolStepRow
            key={entry.step.id}
            step={entry.step}
            run={run}
            requests={requests}
            focusSeq={focusSeq}
            onOpenTrace={onOpenTrace}
          />
        ),
      )}
    </>
  );
}

function TurnToolSection({
  turn,
  cleared,
  focusedToolCallId,
  focusSeq,
  onOpenTrace,
}: {
  turn: ChatTurnItem;
  cleared: boolean;
  focusedToolCallId?: string;
  focusSeq: number;
  onOpenTrace: (run: RunSummary) => void;
}) {
  const [foldOpen, setFoldOpen] = useState(false);
  const projection = useMemo(
    () =>
      projectTurnTools({
        run: turn.run,
        toolCalls: turn.toolCalls,
        approvals: turn.approvals,
        cleared,
        focusedToolCallId,
      }),
    [turn.run, turn.toolCalls, turn.approvals, cleared, focusedToolCallId],
  );

  if (turn.toolCalls.length === 0) return null;

  return (
    <section className="flex flex-col gap-1" aria-label="工具调用步骤">
      {projection.folded && (
        <div className="du-fold">
          <button
            type="button"
            aria-expanded={foldOpen}
            onClick={() => setFoldOpen((v) => !v)}
            className="du-fold-head"
          >
            <Icon name={foldOpen ? 'chevron-down' : 'chevron-right'} size={13} />
            <span>{projection.foldTitle}</span>
          </button>
          {foldOpen && (
            <div className="du-fold-b">
              <ChatToolEntries
                entries={projection.foldedEntries}
                run={turn.run}
                requests={turn.modelRequests}
                focusSeq={focusSeq}
                onOpenTrace={onOpenTrace}
              />
            </div>
          )}
        </div>
      )}
      <ChatToolEntries
        entries={projection.exposedEntries}
        run={turn.run}
        requests={turn.modelRequests}
        focusSeq={focusSeq}
        onOpenTrace={onOpenTrace}
      />
    </section>
  );
}

function ChangeBatchSummaryCard({
  summary,
  onOpenChangesTab,
}: {
  summary: ChatChangeBatchSummary;
  onOpenChangesTab: (batchId?: string) => void;
}) {
  const subParts = [
    summary.latestLabel,
    summary.pinnedCount > 0 ? `已固定 ${summary.pinnedCount} 批` : '',
    summary.hasRetentionCleared ? '含已清理检查点' : '',
  ].filter(Boolean);

  return (
    <section aria-label="改动批次摘要" className="du-cc">
      <div className="du-cc-h">
        <div className="du-cc-ic">
          <Icon name="file-diff" size={18} />
        </div>
        <div className="du-cc-t">
          <div className="du-cc-title">改动批次（{summary.count} 批）</div>
          <div className="du-cc-n">{subParts.join(' · ')}</div>
        </div>
        <div className="du-cc-a">
          <Button size="sm" onClick={() => onOpenChangesTab(summary.batches.at(-1)?.id)}>
            查看变更
          </Button>
        </div>
      </div>
    </section>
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
  const countLabels: string[] = [];
  if (strip.counts.passed > 0) countLabels.push(`${strip.counts.passed} 项通过`);
  if (strip.counts.failed > 0) countLabels.push(`${strip.counts.failed} 项失败`);
  if (strip.counts.unverified > 0) countLabels.push(`${strip.counts.unverified} 项未验证`);

  return (
    <section aria-label={`项目验证摘要：${strip.heading}`} className="du-vr">
      <div className="du-vr-h">
        <span className="du-vr-t">验证</span>
        <StatusDot state={TONE_TO_DOT[strip.tone]} label={strip.heading} showLabel={false} />
        <span className="du-vr-sum">{countLabels.length > 0 ? countLabels.join(' · ') : strip.heading}</span>
        <Button size="sm" variant="ghost" onClick={onOpenVerificationTab}>
          查看验证
        </Button>
      </div>
      {(strip.gaps || strip.unsaved || strip.separationNote) && (
        <div className="du-vr-foot flex-col items-start gap-0.5">
          {strip.gaps && <span className="text-err">{strip.gaps}</span>}
          {strip.unsaved && <span className="text-active">{strip.unsaved}</span>}
          <span className="text-[11px] text-muted">{strip.separationNote}</span>
        </div>
      )}
    </section>
  );
}

function ChatTurnUserBubble({ turn }: { turn: ChatTurnItem }) {
  return (
    <div className="du-msg du-msg-user">
      <div className="du-msg-col">
        <div className="du-bubble whitespace-pre-wrap">{turn.userText}</div>
        {turn.workspaceBadge && (
          <div className="du-meta justify-end">
            <Tag mono>
              {turn.workspaceBadge.label}
              {turn.workspaceBadge.removed ? ' · 已移除' : ''}
            </Tag>
          </div>
        )}
      </div>
    </div>
  );
}

function AssistantReplyMessage({ turn }: { turn: ChatTurnItem }) {
  const { copied, copy } = useCopyFeedback();
  if (!turn.assistantText && !turn.assistantCleared) return null;
  const binding = turn.detail?.binding;
  const modelMeta = binding ? [binding.modelService, binding.modelId].filter(Boolean).join(' · ') : '';

  return (
    <div className="du-msg du-msg-ai flex flex-col gap-1.5">
      {turn.assistantCleared ? <p className="du-muted">{CLEARED}</p> : <RichText text={turn.assistantText} />}
      <div className="flex items-center justify-between gap-2">
        {modelMeta ? <span className="du-meta">{modelMeta}</span> : <span />}
        {!turn.assistantCleared && turn.assistantText && (
          <div className={cx('du-msg-acts', copied && 'du-msg-acts-on')}>
            <IconButton
              icon={copied ? 'check' : 'copy'}
              label={copied ? '已复制' : '复制原文'}
              size="sm"
              onClick={() => copy(turn.assistantText)}
            />
          </div>
        )}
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
      <ChatTurnUserBubble turn={turn} />
      <div className="flex flex-col gap-2.5">
        <TurnToolSection
          turn={turn}
          cleared={cleared}
          focusedToolCallId={focusedToolCallId}
          focusSeq={focusToolCallSeq}
          onOpenTrace={onOpenTrace}
        />
        <AssistantReplyMessage turn={turn} />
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
                  <div className="du-meta du-meta-wrap justify-end">
                    <StatusDot state={TONE_TO_DOT[item.tone]} label={item.label} showLabel={false} />
                    <span>{item.label}</span>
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
