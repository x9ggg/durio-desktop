// 独立追踪视图右侧 440px .du-rd 三分段详情栏（票 165／票 185）：
// 承载请求与尝试（TaskUsageCard、AttemptWaterfall、ModelRequest/Attempt、KeyValueGrid、CodeBlock）、
// 上下文与工具（ContextBreakdownView、可折叠 .du-pm ContextRowView、ApprovalCard、ChangeBatch、ToolCall）、
// 绑定与规则（ProviderBinding KeyValueGrid 与 Workspace 权限规则 RulesList，零静默吞错）。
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
import type { CostScope } from '../costView.ts';
import { revealFocused } from '../gitOperationLogView.ts';
import { RecoveryPanel } from '../RecoveryPanel.tsx';
import { ContextBreakdownView, ToolRecordsList } from '../runs/index.ts';
import {
  followEarliestRestorable,
  followWorkspaceRules,
  type EarliestRestorableState,
  type WorkspaceRulesState,
} from '../runsPanelView.ts';
import {
  attemptLabel,
  bindingFacts,
  describeChangeBatch,
  describeToolCall,
  recordsText,
  requestSources,
} from '../runView.ts';
import { contentText, turnContextView, type ContextRow, type ContextRowMeta } from '../turnContextView.ts';
import {
  Button,
  CodeBlock,
  EmptyState,
  Icon,
  KeyValueGrid,
  Segmented,
  StatusDot,
  Switch,
  Tag,
  TONE_TO_DOT,
} from '../ui/index.ts';
import { TaskUsageCard, UsageCard } from '../UsageCard.tsx';
import { requestUsage } from '../usageView.ts';
import {
  isAttemptFailed,
  projectAttemptFacts,
  projectAttemptWaterfall,
  projectRunDetailMeta,
  shouldShowRunControls,
  shouldSwitchToContextForToolFocus,
  type TraceDetailTab,
} from './traceViewModel.ts';
import './trace.css';

const TRACE_DETAIL_TAB_LABELS: Readonly<Record<TraceDetailTab, string>> = {
  requests: '请求与尝试',
  context: '上下文与工具',
  binding: '绑定与规则',
};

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

  const [activeTab, setActiveTab] = useState<TraceDetailTab>('requests');
  const handledFocusSeqRef = useRef(0);

  useEffect(() => {
    if (shouldSwitchToContextForToolFocus(detail, focusedToolCallId, focusToolCallSeq, handledFocusSeqRef.current)) {
      handledFocusSeqRef.current = focusToolCallSeq;
      setActiveTab('context');
    }
  }, [detail, focusedToolCallId, focusToolCallSeq]);

  if (!detail) {
    return (
      <aside aria-label="追踪详情" className="du-rd du-trace-rd">
        <div className="du-trace-rd-empty">
          <ErrorLine error={error ?? bookError} />
          <EmptyState
            icon="activity"
            title={loading ? '正在读取追踪详情…' : '选择一条 Run 查看完整追踪'}
            description="右侧 440px 详情栏展示请求与尝试时间线、Turn 上下文与工具协议事实，以及 Provider 绑定与权限规则。"
          />
          <RulesList workspaceId={rulesWorkspaceId} revision={revision} />
        </div>
      </aside>
    );
  }

  const meta = projectRunDetailMeta(detail);
  const scope = detail.binding;
  const cleared = detail.run.contentClearedAt !== null;
  const runWorkspace = projectWorkspaces.find((w) => w.workspace.id === detail.run.workspaceId);

  return (
    <aside aria-label="追踪详情" className="du-rd du-trace-rd">
      <div className="du-rd-h">
        <div className="du-rd-ht">
          <div className="du-rd-t">{meta.title}</div>
          <div className="du-rd-sub" title={meta.subtitle}>
            {meta.subtitle}
          </div>
        </div>
      </div>

      <div className="du-rd-meta">
        <StatusDot state={meta.dotState} label={meta.statusLabel} />
        <span>
          目录 <b>{meta.workspaceLabel}</b>
        </span>
        <span>
          开始 <b>{meta.startedLabel}</b>
        </span>
        <span>
          耗时 <b>{meta.durationLabel}</b>
        </span>
        <span>
          调用 <b>{meta.requestCount}</b>
        </span>
        <span>
          工具 <b>{meta.toolCallCount}</b>
        </span>
      </div>

      <div className="du-trace-rd-controls">
        <ErrorLine error={error ?? bookError} />
        {shouldShowRunControls(detail) && (
          <RunControls key={detail.run.id} run={detail.run} controls={detail.controls} />
        )}
        <RecoveryPanel key={`recovery:${detail.run.id}`} runId={detail.run.id} revision={revision} />
      </div>

      <div className="du-rd-tabs">
        <Segmented
          role="tablist"
          stretch
          label="追踪详情分组"
          value={activeTab}
          onChange={setActiveTab}
          options={[
            { value: 'requests', label: TRACE_DETAIL_TAB_LABELS.requests, count: detail.modelRequests.length },
            { value: 'context', label: TRACE_DETAIL_TAB_LABELS.context, count: detail.toolCalls.length },
            { value: 'binding', label: TRACE_DETAIL_TAB_LABELS.binding },
          ]}
        />
      </div>

      <div className="du-rd-b" role="tabpanel" aria-label={TRACE_DETAIL_TAB_LABELS[activeTab]}>
        <div className="du-rd-stack">
          {activeTab === 'requests' && (
            <>
              <TaskUsageCard run={detail.run} revision={revision} book={book} />
              <AttemptWaterfall requests={detail.modelRequests} />
              {detail.modelRequests.length === 0 ? (
                <EmptyState
                  icon="activity"
                  title="本次 Run 暂无模型调用记录"
                  description="若 Run 在派发前失败或中止，不会产生上游模型请求。"
                />
              ) : (
                detail.modelRequests.map((request) => (
                  <div key={request.id} className="du-rd-stack">
                    <div className="du-obs-sec-h">
                      <h4>模型调用 #{request.seq}</h4>
                      <span>{requestSources(request, detail.toolCalls)}</span>
                    </div>
                    <UsageCard summary={requestUsage(request, scope, book)} />
                    {request.attempts.map((attempt) => (
                      <AttemptCard key={attempt.id} attempt={attempt} scope={scope} book={book} cleared={cleared} />
                    ))}
                  </div>
                ))
              )}
            </>
          )}

          {activeTab === 'context' && (
            <>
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
            </>
          )}

          {activeTab === 'binding' && (
            <>
              <div className="du-trace-card">
                <div className="du-trace-card-title">Provider 绑定</div>
                <KeyValueGrid entries={bindingFacts(detail.binding)} />
              </div>
              <RulesList workspaceId={rulesWorkspaceId ?? detail.run.workspaceId} revision={revision} />
            </>
          )}
        </div>
      </div>
    </aside>
  );
}

function AttemptWaterfall({ requests }: { requests: ModelRequestView[] }) {
  const wf = useMemo(() => projectAttemptWaterfall(requests), [requests]);
  if (wf.rows.length === 0) return null;

  return (
    <section className="du-trace-wf-card" aria-label="尝试时间线瀑布">
      <div className="du-wf">
        <div className="du-wf-row du-wf-axis">
          <span>尝试时间线</span>
          <div className="du-wf-ax">
            <span>0</span>
            <span>{wf.totalDurationLabel}</span>
          </div>
          <span className="du-wf-t">耗时</span>
        </div>
        {wf.rows.map((row) => (
          <div key={row.id} className={`du-wf-row${row.failed ? ' du-wf-failed' : ''}`}>
            <div className="du-wf-l">
              <Icon name="cpu" size={12} />
              <span className="du-wf-n" title={row.label}>
                {row.label}
              </span>
            </div>
            <div className="du-wf-track">
              <div className="du-wf-bar" style={{ left: `${row.leftPct}%`, width: `${row.widthPct}%` }} />
            </div>
            <span className="du-wf-t">{row.durationLabel}</span>
          </div>
        ))}
        <div className="du-wf-legend">
          <div className="du-legend">
            <span>
              <i className="du-sw du-sw-llm" />
              模型调用
            </span>
            <span>
              <i className="du-sw du-sw-fail" />
              失败／中断／缺口
            </span>
          </div>
        </div>
      </div>
    </section>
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
    <div className="du-trace-card">
      <div className="du-trace-card-h">
        <span className="du-trace-card-title">
          Turn 上下文
          {targetWorkspaceLabel ? ` · ${targetWorkspaceLabel}${targetWorkspaceRemoved ? '（已移除）' : ''}` : ''}
        </span>
        {!targetWorkspaceRemoved && instructionsEnabled !== undefined && (
          <span className="du-trace-switch-row">
            <Switch
              checked={instructionsEnabled}
              disabled={instructionsBusy}
              label={`Trace 中切换 ${targetWorkspaceLabel} 说明文件加载`}
              onChange={(enabled) => onToggleInstructions(targetWorkspaceId, enabled)}
            />
            <span>下轮加载说明文件</span>
          </span>
        )}
      </div>
      <ErrorLine error={instructionsError} />
      {view.breakdown.shown && <ContextBreakdownView breakdown={view.breakdown} testId="context-breakdown" />}
      {view.notes.map((note) => (
        <p key={note} className="du-trace-card-sub">
          {note}
        </p>
      ))}
      <ul className="du-pm">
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
  const [expanded, setExpanded] = useState(false);
  const content = useClearableContent<string>(cleared);
  const open = () =>
    content.load(() =>
      invoke<string | null>('turn_context_content', { runId, ordinal: row.ordinal }).then(contentText),
    );
  const roleLabel = meta?.roleLabel ?? '上下文';
  return (
    <li className="du-pm-row" data-role={meta?.role} data-trigger-path={meta?.triggerPath}>
      <button
        type="button"
        className="du-pm-head"
        aria-expanded={expanded}
        onClick={() => setExpanded((prev) => !prev)}
      >
        <Icon name={expanded ? 'chevron-down' : 'chevron-right'} size={14} />
        <StatusDot state={TONE_TO_DOT[row.tone]} showLabel={false} />
        <span className="du-pm-role">{roleLabel}</span>
        <span className="du-pm-prev" title={row.title}>
          {row.title}
        </span>
        {meta?.estimatedTokens !== undefined && (
          <span className="du-pm-tok">≈ {meta.estimatedTokens.toLocaleString('en-US')} tokens</span>
        )}
      </button>
      {expanded && (
        <div className="du-trace-pm-body">
          <p className="du-trace-card-sub">{row.detail}</p>
          {row.viewable && (
            <div>
              <Button size="sm" variant="ghost" onClick={open}>
                查看交给模型的内容
              </Button>
            </div>
          )}
          <ErrorLine error={content.error} />
          {content.value !== undefined && <CodeBlock label="交给模型的内容" code={content.value} maxHeight={220} />}
        </div>
      )}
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
    <div className="du-trace-card">
      <div className="du-trace-card-h">
        <StatusDot state={TONE_TO_DOT[shown.tone]} label={shown.label} />
        <span className="du-trace-switch-row">
          <Switch
            checked={shown.pin.pinned}
            disabled={!shown.pin.available}
            label={shown.pin.label}
            onChange={toggle}
          />
          <span>{shown.pin.label}</span>
        </span>
      </div>
      <p className="text-err empty:hidden">{shown.retention}</p>
      <p className="text-err empty:hidden">{problem}</p>
      <KeyValueGrid entries={shown.facts} />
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
  useEffect(() => revealFocused(focused, card.current), [focused, focusSeq, tool.id]);
  const records = useClearableContent<ToolCallRecords>(cleared);
  const shown = describeToolCall(tool, requests, cleared);
  const open = () => records.load(() => invoke<ToolCallRecords>('tool_call_records', { toolCallId: tool.id }));

  return (
    <div ref={card} data-focused={focused} data-tool-call-id={tool.id} className="du-trace-card">
      <div className="du-trace-card-h">
        <StatusDot state={TONE_TO_DOT[shown.tone]} label={shown.label} />
        <Tag mono>#{tool.seq}</Tag>
      </div>
      <ErrorLine error={shown.detail} />
      <p className="text-active empty:hidden">{restart}</p>
      <KeyValueGrid entries={shown.facts} />
      {!cleared && (
        <div>
          <Button size="sm" variant="ghost" onClick={open}>
            查看完整输出与交给模型的结果
          </Button>
        </div>
      )}
      <ErrorLine error={records.error} />
      <ToolRecordsList records={records.value} tool={tool} requests={requests} />
    </div>
  );
}

function AttemptCard({
  attempt,
  scope,
  book,
  cleared,
}: {
  attempt: AttemptView;
  scope: CostScope;
  book: PriceBook;
  cleared: boolean;
}) {
  const records = useClearableContent<AttemptRecords>(cleared);
  const facts = useMemo(() => projectAttemptFacts(attempt, scope, book), [attempt, scope, book]);
  const open = () => records.load(() => invoke<AttemptRecords>('attempt_records', { attemptId: attempt.id }));
  const isError = isAttemptFailed(attempt.state);

  return (
    <div className="du-trace-card">
      <div className="du-trace-card-h">
        <span className="du-trace-card-title">
          Attempt {attempt.attemptNo} · {attempt.method} {attempt.path}
        </span>
        <Tag tone="outline" className={isError ? 'du-trace-tag-err' : undefined}>
          {attemptLabel(attempt)}
        </Tag>
      </div>
      <ErrorLine error={attempt.error ?? undefined} />
      <KeyValueGrid entries={facts} />
      {cleared ? (
        <p className="du-trace-card-sub">请求与响应：{CLEARED}（保留骨架、用量与参考费用）</p>
      ) : (
        <div>
          <Button size="sm" variant="ghost" onClick={open}>
            查看已保存的请求原文与响应流
          </Button>
        </div>
      )}
      <ErrorLine error={records.error} />
      <RecordsView records={records.value} attempt={attempt} />
    </div>
  );
}

function RecordsView({ records, attempt }: { records?: AttemptRecords; attempt: AttemptView }) {
  if (!records) return null;
  const text = recordsText(records, attempt);
  return (
    <div className="du-rd-stack">
      <CodeBlock label="请求（中继收到的应用协议 payload，已脱敏）" code={text.request} maxHeight={240} />
      <CodeBlock label="响应（按收到顺序，相对发送时间）" code={text.response} maxHeight={240} />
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
  if (!shown.title && shown.lines.length === 0 && !error) return null;
  return (
    <div className="du-trace-card">
      {shown.title && <div className="du-trace-card-title">{shown.title}</div>}
      {shown.lines.length > 0 && (
        <ul className="du-trace-rules-list">
          {shown.lines.map(({ text, tone, ruleId, reEnable }) => (
            <li key={ruleId ?? text} className={`du-trace-rules-item ${TEXT[tone]}`}>
              <span>{text}</span>
              {ruleId !== null && reEnable ? (
                <Button size="sm" variant="ghost" onClick={() => void controller.enable(ruleId)}>
                  重新启用
                </Button>
              ) : null}
              {ruleId === null ? null : (
                <Button size="sm" variant="ghost" onClick={() => void controller.remove(ruleId)}>
                  删除
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      <ErrorLine error={error} />
    </div>
  );
}
