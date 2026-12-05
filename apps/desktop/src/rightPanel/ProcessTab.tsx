// 右侧面板 Tab 3：当前选中 Run 的过程摘要（步骤、工具调用与 Git 效果、暂停/控制历史、遗留进程恢复与权限规则）。
import { useEffect, useState } from 'react';
import type { RunSummary } from '@durio/protocol';
import { ErrorLine, RunControls, TaskStopControls } from '../chat/ChatTurnControls.tsx';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import { Facts } from '../RunsPanel.tsx';
import type { RunHost } from '../runs/index.ts';
import { turnText } from '../runView.ts';
import { RulesList } from '../trace/TraceDetailPane.tsx';
import { Button, EmptyState, Notice, StatTile, StatTileGroup, StatusDot, TONE_TO_DOT, Tag } from '../ui/index.ts';
import { projectProcessTab, type ProcessToolStep } from './rightPanelModel.ts';

export type ProcessTabProps = {
  readonly runHost: RunHost;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
  readonly onDetailExpandChange?: (expanded: boolean) => void;
};

function ToolStepItem({
  step,
  expanded,
  onToggle,
}: {
  readonly step: ProcessToolStep;
  readonly expanded: boolean;
  readonly onToggle: () => void;
}) {
  return (
    <li
      data-tool-call-id={step.id}
      data-focused={step.focused}
      className="rounded-lg border border-line bg-raised p-2.5 text-xs data-[focused=true]:ring-2 data-[focused=true]:ring-focus-ring"
    >
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0 flex-1">
          <StatusDot state={TONE_TO_DOT[step.tone]} label={step.label} className="font-medium text-primary" />
          <p className="mt-1 truncate font-mono text-[11px] text-muted" title={step.commandSummary}>
            {step.commandSummary}
          </p>
        </div>
        <Button
          size="sm"
          variant="ghost"
          icon={expanded ? 'chevron-down' : 'chevron-right'}
          aria-expanded={expanded}
          onClick={onToggle}
        >
          {expanded ? '收起' : '详情'}
        </Button>
      </div>
      {step.detail && <p className="mt-1 break-all text-err">{step.detail}</p>}
      {step.restart && <p className="mt-1 break-all text-active">{step.restart}</p>}
      {step.gitEffectBadges.length > 0 && (
        <div className="mt-1.5 flex flex-wrap gap-1">
          {step.gitEffectBadges.map((badge) => (
            <Tag key={badge} tone="outline" className="max-w-full whitespace-normal break-all">
              {badge}
            </Tag>
          ))}
        </div>
      )}
      {expanded && (
        <div className="mt-2 border-t border-line pt-2">
          <Facts facts={[...step.facts]} />
        </div>
      )}
    </li>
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
  return (
    <div className="flex flex-col gap-3">
      <ErrorLine error={error} />
      <EmptyState
        icon="activity"
        title={loading ? '正在读取当前执行过程…' : '当前尚未选中执行'}
        description="选择会话中的任意执行或发送新指令后，这里将展示步骤、工具调用与 Git 效果、控制历史与工作目录权限规则。"
        action={
          <Button size="sm" icon="activity" onClick={() => onOpenTrace(null)}>
            在追踪中查看完整请求
          </Button>
        }
      />
      <RulesList workspaceId={rulesWorkspaceId} revision={revision} />
    </div>
  );
}

function ProcessToolStepsSection({
  toolSteps,
  expandedSteps,
  onToggleStep,
}: {
  readonly toolSteps: readonly ProcessToolStep[];
  readonly expandedSteps: ReadonlySet<string>;
  readonly onToggleStep: (id: string) => void;
}) {
  return (
    <section aria-label="工具调用与 Git 效果" className="flex flex-col gap-2">
      <h3 className="text-xs font-semibold text-primary">工具调用与 Git 效果（{toolSteps.length}）</h3>
      {toolSteps.length === 0 ? (
        <p className="rounded-lg border border-line bg-raised px-3 py-2 text-xs text-muted">
          本 Run 暂无工具调用记录。
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {toolSteps.map((step) => (
            <ToolStepItem
              key={step.id}
              step={step}
              expanded={expandedSteps.has(step.id)}
              onToggle={() => onToggleStep(step.id)}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

function ProcessBindingSection({
  facts,
  open,
  onToggle,
}: {
  readonly facts: readonly [string, string][];
  readonly open: boolean;
  readonly onToggle: () => void;
}) {
  return (
    <section aria-label="执行器绑定" className="rounded-lg border border-line bg-raised p-2.5 text-xs">
      <div className="flex items-center justify-between gap-2">
        <h3 className="font-semibold text-primary">执行器绑定</h3>
        <Button
          size="sm"
          variant="ghost"
          icon={open ? 'chevron-down' : 'chevron-right'}
          aria-expanded={open}
          onClick={onToggle}
        >
          {open ? '收起' : '展开'}
        </Button>
      </div>
      {open && <Facts facts={[...facts]} />}
    </section>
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
    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-raised p-2.5">
      <div className="min-w-0">
        <StatusDot state={TONE_TO_DOT[statusTone]} label={statusLabel} className="text-xs font-medium text-primary" />
        <p className="mt-0.5 text-[11px] text-muted">
          {turnText(run.turnSeq)} · {run.workspaceLabel}
        </p>
      </div>
      <div className="flex items-center gap-1.5">
        {pendingApprovalCount > 0 && (
          <Tag tone="brand" className="text-active">
            待审批 {pendingApprovalCount}
          </Tag>
        )}
        <Button size="sm" icon="activity" onClick={onOpenTrace}>
          在追踪中查看完整请求
        </Button>
      </div>
    </div>
  );
}

export function ProcessTab({ runHost, onOpenTrace, onDetailExpandChange }: ProcessTabProps) {
  const [expandedSteps, setExpandedSteps] = useState<ReadonlySet<string>>(() => new Set());
  const [showBinding, setShowBinding] = useState(false);

  const view = projectProcessTab({
    detail: runHost.activeDetail,
    loading: runHost.detailLoading,
    error: runHost.detailError,
    rulesWorkspaceId: runHost.targetWorkspace?.workspace.id,
    focusedToolCallId: runHost.focusedToolCallId,
  });

  useEffect(() => {
    setExpandedSteps(new Set());
    setShowBinding(false);
  }, [view.runId]);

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

  return (
    <div className="flex flex-col gap-3">
      <ErrorLine error={view.error} />
      <ProcessHeader
        statusTone={view.statusTone}
        statusLabel={view.statusLabel}
        run={view.run}
        pendingApprovalCount={view.pendingApprovalCount}
        onOpenTrace={() => onOpenTrace(view.traceTargetRun)}
      />

      <StatTileGroup columns={2}>
        {view.metrics.map((metric) => (
          <StatTile key={metric.label} label={metric.label} value={metric.value} />
        ))}
      </StatTileGroup>

      {view.unsettledNotice && (
        <Notice tone="warn" title="进程收束与停止状态">
          {view.unsettledNotice}
        </Notice>
      )}

      <RecoveryPanel runId={view.run.id} revision={runHost.revision} />

      <section aria-label="暂停与控制历史" className="flex flex-col gap-1.5">
        <h3 className="text-xs font-semibold text-primary">暂停与控制历史</h3>
        <RunControls key={view.run.id} run={view.run} controls={detail.controls} />
      </section>

      <section aria-label="任务级停止" className="flex flex-col gap-1.5">
        <h3 className="text-xs font-semibold text-primary">任务级停止</h3>
        <TaskStopControls key={view.run.taskId} taskId={view.run.taskId} />
      </section>

      <ProcessToolStepsSection toolSteps={view.toolSteps} expandedSteps={expandedSteps} onToggleStep={toggleStep} />

      <ProcessBindingSection
        facts={view.bindingFacts}
        open={showBinding}
        onToggle={() => setShowBinding((open) => !open)}
      />

      <RulesList workspaceId={view.rulesWorkspaceId} revision={runHost.revision} />
    </div>
  );
}
