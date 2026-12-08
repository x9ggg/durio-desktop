// 右侧面板 Tab 3（票 168／184）：当前选中 Run 的过程摘要（.du-steps 步骤列表、工具调用与 Git 效果、
// 暂停/控制历史、任务级停止、遗留进程恢复与默认折叠的权限规则和执行器绑定）。
import { useEffect, useRef, useState } from 'react';
import type { RunSummary } from '@durio/protocol';
import { ErrorLine, RunControls, TaskStopControls } from '../chat/ChatTurnControls.tsx';
import { revealFocused } from '../gitOperationLogView.ts';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import type { RunHost } from '../runs/index.ts';
import { turnText } from '../runView.ts';
import { RulesList } from '../trace/TraceDetailPane.tsx';
import {
  Button,
  cx,
  EmptyState,
  Icon,
  KeyValueGrid,
  Notice,
  StatusDot,
  TONE_TO_DOT,
  Tag,
  type IconName,
  type StepKind,
} from '../ui/index.ts';
import {
  nextExpandedStepIdsOnFocus,
  projectProcessTab,
  shouldAutoExpandFocusedStep,
  type ProcessToolStep,
} from './rightPanelModel.ts';

export type ProcessTabProps = {
  readonly runHost: RunHost;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
  readonly onDetailExpandChange?: (expanded: boolean) => void;
};

const STEP_ICONS: Record<StepKind, IconName> = {
  think: 'sparkle',
  read: 'file',
  write: 'file',
  edit: 'pencil',
  bash: 'terminal',
  tool: 'braces',
};

function ToolStepItem({
  step,
  focusSeq,
  expanded,
  onToggle,
  onOpenTrace,
}: {
  readonly step: ProcessToolStep;
  readonly focusSeq: number;
  readonly expanded: boolean;
  readonly onToggle: () => void;
  readonly onOpenTrace: () => void;
}) {
  const itemRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (step.focused && focusSeq > 0) {
      revealFocused(true, itemRef.current);
    }
  }, [step.focused, focusSeq]);

  return (
    <div ref={itemRef} data-tool-call-id={step.id} data-focused={step.focused} className="du-step-item">
      <button
        type="button"
        aria-expanded={expanded}
        className={cx('du-step du-step-btn', `du-step-${step.stepKind}`)}
        onClick={onToggle}
      >
        <Icon name={STEP_ICONS[step.stepKind]} size={14} />
        <span className="du-step-l">
          {step.verb}
          {step.target && (
            <>
              {' '}
              <span className="du-step-x" title={step.commandSummary}>
                {step.target}
              </span>
            </>
          )}
        </span>
        <span className="du-step-t">
          {step.stepState === 'running' ? (
            <span className="du-tool-run">
              <span className="du-dot" aria-hidden="true" />
              运行中
            </span>
          ) : step.stepState === 'failed' ? (
            <span className="du-fail">
              <Icon name="x" size={12} />
              {step.durationText ? (
                <>
                  <span className="du-vh">失败 </span>
                  {step.durationText}
                </>
              ) : (
                '失败'
              )}
            </span>
          ) : (
            step.durationText
          )}
        </span>
      </button>

      {step.gitEffectBadges.length > 0 && (
        <div className="du-change-meta">
          {step.gitEffectBadges.map((badge) => (
            <Tag key={badge} tone="outline" className="du-rp-tag-wrap">
              {badge}
            </Tag>
          ))}
        </div>
      )}

      {expanded && (
        <div className="du-step-detail text-xs">
          <p className="font-mono break-all text-muted">{step.commandSummary}</p>
          {step.detail && <p className="break-all text-err">{step.detail}</p>}
          {step.restart && <p className="break-all text-active">{step.restart}</p>}
          {step.facts.length > 0 && <KeyValueGrid entries={step.facts} />}
          <div className="flex justify-end">
            <Button size="sm" variant="ghost" icon="chart" onClick={onOpenTrace}>
              在追踪中查看
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}

function CollapsibleSection({
  title,
  open,
  onToggle,
  children,
}: {
  readonly title: string;
  readonly open: boolean;
  readonly onToggle: () => void;
  readonly children: React.ReactNode;
}) {
  return (
    <section aria-label={title} className="du-rpanel-card text-xs">
      <button type="button" className="du-nav-h du-nav-h-row w-full text-left" aria-expanded={open} onClick={onToggle}>
        <span>{title}</span>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
      </button>
      {open && children}
    </section>
  );
}

function ProcessEmptyView({
  loading,
  error,
  rulesWorkspaceId,
  revision,
  onOpenTrace,
}: {
  readonly loading: boolean;
  readonly error?: string;
  readonly rulesWorkspaceId?: string;
  readonly revision: number;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
}) {
  const [showRules, setShowRules] = useState(false);
  return (
    <div className="du-rpanel-section">
      <ErrorLine error={error} />
      <EmptyState
        icon="activity"
        title={loading ? '正在读取当前执行过程…' : '当前尚未选中执行'}
        description="选择会话中的任意执行或发送新指令后，这里将展示步骤、工具调用与 Git 效果、控制历史与工作目录权限规则。"
        action={
          <Button size="sm" icon="chart" onClick={() => onOpenTrace(null)}>
            在追踪中查看完整请求
          </Button>
        }
      />
      <CollapsibleSection title="工作目录权限规则" open={showRules} onToggle={() => setShowRules((v) => !v)}>
        <RulesList workspaceId={rulesWorkspaceId} revision={revision} />
      </CollapsibleSection>
    </div>
  );
}

function ProcessHeader({
  statusTone,
  statusLabel,
  run,
  pendingApprovalCount,
  onOpenTrace,
}: {
  readonly statusTone: 'ok' | 'err' | 'active';
  readonly statusLabel: string;
  readonly run: RunSummary;
  readonly pendingApprovalCount: number;
  readonly onOpenTrace: () => void;
}) {
  return (
    <div className="du-rpanel-card">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0">
          <StatusDot state={TONE_TO_DOT[statusTone]} label={statusLabel} className="text-xs font-medium text-primary" />
          <p className="mt-0.5 text-xs text-muted">
            {turnText(run.turnSeq)} · {run.workspaceLabel}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {pendingApprovalCount > 0 && <Tag tone="brand">待审批 {pendingApprovalCount}</Tag>}
          <Button size="sm" variant="ghost" icon="chart" onClick={onOpenTrace}>
            在追踪中查看完整请求
          </Button>
        </div>
      </div>
    </div>
  );
}

export function ProcessTab({ runHost, onOpenTrace, onDetailExpandChange }: ProcessTabProps) {
  const [expandedSteps, setExpandedSteps] = useState<ReadonlySet<string>>(() => new Set());
  const [showBinding, setShowBinding] = useState(false);
  const [showRules, setShowRules] = useState(false);
  const handledFocusSeqRef = useRef(0);

  const view = projectProcessTab({
    detail: runHost.activeDetail,
    loading: runHost.detailLoading,
    error: runHost.detailError,
    rulesWorkspaceId: runHost.targetWorkspace?.workspace.id,
    focusedToolCallId: runHost.focusedToolCallId,
  });

  const focusedStepPresent = view.toolSteps.some((s) => s.focused);
  const stepIdsRef = useRef<readonly string[]>([]);
  stepIdsRef.current = view.toolSteps.map((s) => s.id);

  useEffect(() => {
    setExpandedSteps(new Set());
    setShowBinding(false);
    handledFocusSeqRef.current = 0;
  }, [view.runId]);

  useEffect(() => {
    const targetId = shouldAutoExpandFocusedStep({
      focusedToolCallId: runHost.focusedToolCallId,
      focusToolCallSeq: runHost.focusToolCallSeq,
      handledFocusSeq: handledFocusSeqRef.current,
      stepIds: stepIdsRef.current,
    });
    if (!targetId) return;
    handledFocusSeqRef.current = runHost.focusToolCallSeq;
    setExpandedSteps((prev) => nextExpandedStepIdsOnFocus(prev, targetId));
  }, [runHost.focusedToolCallId, runHost.focusToolCallSeq, focusedStepPresent, view.runId]);

  const anyExpanded = expandedSteps.size > 0 || showBinding;
  useEffect(() => {
    onDetailExpandChange?.(anyExpanded);
  }, [anyExpanded, onDetailExpandChange]);

  useEffect(() => () => onDetailExpandChange?.(false), [onDetailExpandChange]);

  const toggleStep = (id: string) => {
    setExpandedSteps((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  if (view.status !== 'ready' || !view.run || !runHost.activeDetail) {
    return (
      <ProcessEmptyView
        loading={view.status === 'loading'}
        error={view.error}
        rulesWorkspaceId={view.rulesWorkspaceId}
        revision={runHost.revision}
        onOpenTrace={onOpenTrace}
      />
    );
  }

  const detail = runHost.activeDetail;
  const openTrace = () => onOpenTrace(view.traceTargetRun);
  const summaryLine = `${detail.modelRequests.length} 次模型请求 · ${detail.toolCalls.length} 次工具调用 · ${detail.changeBatches.length} 个改动批次`;

  return (
    <div className="du-rpanel-section">
      <ErrorLine error={view.error} />
      <ProcessHeader
        statusTone={view.statusTone}
        statusLabel={view.statusLabel}
        run={view.run}
        pendingApprovalCount={view.pendingApprovalCount}
        onOpenTrace={openTrace}
      />

      <section aria-label="工具调用与 Git 效果" className="du-rpanel-card">
        <div className="du-steps">
          <div className="du-sum">{summaryLine}</div>
          {view.toolSteps.length === 0 ? (
            <p className="py-1 text-xs text-muted">本 Run 暂无工具调用记录。</p>
          ) : (
            view.toolSteps.map((step) => (
              <ToolStepItem
                key={step.id}
                step={step}
                focusSeq={runHost.focusToolCallSeq}
                expanded={expandedSteps.has(step.id)}
                onToggle={() => toggleStep(step.id)}
                onOpenTrace={openTrace}
              />
            ))
          )}
          <button type="button" className="du-step-link" onClick={openTrace}>
            <Icon name="chart" size={14} />
            在追踪中查看完整请求
          </button>
        </div>
      </section>

      {view.unsettledNotice && (
        <Notice tone="warn" title="进程收束与停止状态" className="du-rpanel-notice">
          {view.unsettledNotice}
        </Notice>
      )}

      <Notice tone="info" title="运行控制与任务级停止" className="du-rpanel-notice">
        <div className="mt-1.5 flex flex-col gap-2">
          <RunControls key={view.run.id} run={view.run} controls={detail.controls} />
          <TaskStopControls key={view.run.taskId} taskId={view.run.taskId} />
        </div>
      </Notice>

      <RecoveryPanel runId={view.run.id} revision={runHost.revision} />

      <CollapsibleSection title="工作目录权限规则" open={showRules} onToggle={() => setShowRules((v) => !v)}>
        <RulesList workspaceId={view.rulesWorkspaceId} revision={runHost.revision} />
      </CollapsibleSection>

      <CollapsibleSection title="执行器绑定摘要" open={showBinding} onToggle={() => setShowBinding((v) => !v)}>
        <KeyValueGrid entries={view.bindingFacts} />
      </CollapsibleSection>
    </div>
  );
}
