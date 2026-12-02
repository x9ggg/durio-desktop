// 独立追踪视图右侧 440px 详情栏（票 165）：
// 承载 RunControls（key={detail.run.id}）、RecoveryPanel、Binding、TaskUsageCard、TurnContextCard／ContextBreakdown
// （ContextRowView 严格 key={`${runId}:${row.ordinal}`}）、ApprovalCard、ChangeBatch、ToolCall／GitEffect、
// 逐次 ModelRequest／Attempt（UsageCard 严守「缺失 ≠ 0」）与 Workspace 权限规则列表（零吞错）。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type {
  AttemptRecords,
  AttemptView,
  ChangeBatchView,
  ModelRequestView,
  PriceBook,
  ProjectWorkspaceView,
  RunDetail,
  ToolCallRecords,
  ToolCallView,
  TurnView,
  WorkspaceRules,
} from '@durio/protocol';
import { restartNote, rulesView, TEXT } from '../approvalView.ts';
import { ApprovalCard, ErrorLine, PathList, RunControls, useClearableContent } from '../chat/ChatTurnControls.tsx';
import { CLEARED } from '../contentCleanupView.ts';
import { attemptCost, attemptCostLines } from '../costView.ts';
import { revealFocused } from '../gitOperationLogView.ts';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import { Facts } from '../RunsPanel.tsx';
import {
  followEarliestRestorable,
  followWorkspaceRules,
  type EarliestRestorableState,
  type WorkspaceRulesState,
} from '../runsPanelView.ts';
import {
  attemptLabel,
  bindingFacts,
  credentialVersionLine,
  describeChangeBatch,
  describeToolCall,
  DOT,
  recordsText,
  requestSources,
  toolRecordsText,
  traceState,
  usageRows,
} from '../runView.ts';
import {
  contentText,
  turnContextView,
  type ContextBreakdown,
  type ContextRow,
  type ContextRowMeta,
} from '../turnContextView.ts';
import { Button, EmptyState } from '../ui/index.ts';
import { TaskUsageCard, UsageCard } from '../UsageCard.tsx';
import { requestUsage } from '../usageView.ts';

export type TraceDetailPaneProps = {
  detail?: RunDetail;
  loading: boolean;
  error?: string;
  revision: number;
  book: PriceBook;
  bookError?: string;
  focusedToolCallId?: string;
  focusToolCallSeq: number;
  projectWorkspaces: ProjectWorkspaceView[];
  instructionsBusy: boolean;
  instructionsError?: string;
  onToggleInstructions: (workspaceId: string, enabled: boolean) => void;
  rulesWorkspaceId?: string;
};

export function TraceDetailPane(props: TraceDetailPaneProps) {
  const {
    detail,
    loading,
    error,
    revision,
    book,
    bookError,
    focusedToolCallId,
    focusToolCallSeq,
    projectWorkspaces,
    instructionsBusy,
    instructionsError,
    onToggleInstructions,
    rulesWorkspaceId,
  } = props;

  if (!detail) {
    return (
      <aside aria-label="追踪详情" className="du-trace-detail">
        <ErrorLine error={error ?? bookError} />
        <EmptyState
          icon="activity"
          title={loading ? '正在读取追踪详情…' : '选择一条 Run 查看完整追踪'}
          description="右侧 440px 详情栏展示 Turn 上下文分解、逐次 ModelRequest 与 Attempt、ToolCall 与 Git 效果，以及按「缺失 ≠ 0」口径统计的用量与参考费用。"
        />
        <RulesList workspaceId={rulesWorkspaceId} revision={revision} />
      </aside>
    );
  }

  const attempts = detail.modelRequests.flatMap((r) => r.attempts);
  const scope = detail.binding;
  const cleared = detail.run.contentClearedAt !== null;
  const runWorkspace = projectWorkspaces.find((w) => w.workspace.id === detail.run.workspaceId);

  return (
    <aside aria-label="追踪详情" className="du-trace-detail">
      <div className="flex flex-col gap-3">
        <ErrorLine error={error ?? bookError} />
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
            focused={tool.id === focusedToolCallId}
            focusSeq={focusToolCallSeq}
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
        <RulesList workspaceId={rulesWorkspaceId ?? detail.run.workspaceId} revision={revision} />
      </div>
    </aside>
  );
}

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
    <div className="rounded-lg border border-line bg-subtle p-3 text-xs">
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
      <ul className="mt-1.5 flex flex-col gap-2">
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
    <div className="rounded-lg border border-line bg-subtle p-3 text-xs">
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 rounded-full ${DOT[shown.tone]}`} />
        {shown.label}
        <Button
          size="sm"
          role="switch"
          aria-checked={shown.pin.pinned}
          disabled={!shown.pin.available}
          onClick={toggle}
          className="ml-auto"
        >
          {shown.pin.label}
        </Button>
      </p>
      <p className="mt-1 text-err empty:hidden">{shown.retention}</p>
      <p className="mt-1 text-err empty:hidden">{problem}</p>
      <Facts facts={shown.facts} />
      <PathList title="按规则排除（不可恢复）" lines={shown.excluded} />
      <PathList title="未能保护" lines={shown.gaps} />
    </div>
  );
}

function ToolCallCard({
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
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => revealFocused(focused, card.current), [focused, focusSeq]);
  const records = useClearableContent<ToolCallRecords>(cleared);
  const shown = describeToolCall(tool, requests, cleared);
  const open = () => records.load(() => invoke<ToolCallRecords>('tool_call_records', { toolCallId: tool.id }));

  return (
    <div
      ref={card}
      data-focused={focused}
      data-tool-call-id={tool.id}
      className="rounded-lg border border-line bg-subtle p-3 text-xs data-[focused=true]:ring-2 data-[focused=true]:ring-focus-ring"
    >
      <p className="flex items-center gap-2 font-medium text-primary">
        <span className={`size-2 shrink-0 rounded-full ${DOT[shown.tone]}`} />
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

function AttemptCard({ attempt, cost, cleared }: { attempt: AttemptView; cost: string[]; cleared: boolean }) {
  const records = useClearableContent<AttemptRecords>(cleared);
  const usage = usageRows(attempt.usage, attempt.state);
  const open = () => records.load(() => invoke<AttemptRecords>('attempt_records', { attemptId: attempt.id }));

  return (
    <div className="rounded-lg border border-line bg-subtle p-3 text-xs">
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

/** 当前 Workspace 保存的权限规则与此刻的重验结果；Run 有变化时重新读取，绝不吞掉读取错误。 */
export function RulesList({ workspaceId, revision }: { workspaceId?: string; revision: number }) {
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
    <div className="mt-2 rounded-lg border border-line bg-subtle p-3 text-xs empty:hidden">
      <p className="font-medium text-primary">{shown.title}</p>
      <ul className="mt-1 font-mono text-[11px] break-all">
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
