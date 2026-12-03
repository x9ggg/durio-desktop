// 独立全页追踪视图（ShellRoute = 'trace'，票 165）：
// 聚焦工程审计、独立 Workspace 筛选、RunPickBar 多选（不依赖 revision）、ContentCleanupBar（key={runScopeId} + projectId/workspaceFilter）、
// TraceExportButton（JSON+CSV）、中间 Run 列表与右侧 440px 详情栏。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { RunSummary } from '@durio/protocol';
import { ErrorLine, StopButton } from '../chat/ChatTurnControls.tsx';
import { ContentCleanupBar } from '../ContentCleanupBar.tsx';
import { LITERAL } from '../literalInput.ts';
import { reconciledNote } from '../recoveryView.ts';
import {
  isPicked,
  nearBottom,
  NO_PICK,
  pickBefore,
  pickLine,
  runScopeArgs,
  runScopeKey,
  selectionOf,
  togglePick,
  type RunPick,
} from '../runListView.ts';
import type { RunHost } from '../runs/index.ts';
import { followSelectedRunCount, type SelectedRunCountState } from '../runsPanelView.ts';
import { runRow, turnText } from '../runView.ts';
import { TraceExportButton } from '../TraceExportButton.tsx';
import { Button, EmptyState, StatTile, StatTileGroup, Tag } from '../ui/index.ts';
import { TraceDetailPane } from './TraceDetailPane.tsx';
import { describeTraceCleanupScope, projectTraceOverview, reconcileTraceDetail } from './traceViewModel.ts';

export type TraceViewProps = {
  runHost: RunHost;
};

function RunFilterSelect({
  shown,
  options,
  value,
  onChange,
}: {
  shown: boolean;
  options: Array<{ value: string; label: string }>;
  value: string | null;
  onChange: (next: string | null) => void;
}) {
  if (!shown) return null;
  return (
    <label className="flex items-center gap-2 text-xs text-body">
      <span>工作目录筛选</span>
      <select
        aria-label="按工作目录筛选 Run"
        value={value ?? ''}
        onChange={(e) => onChange(e.target.value || null)}
        className="rounded-md border border-line bg-base px-2 py-1 text-xs text-primary"
      >
        {options.map((opt) => (
          <option key={opt.value || '__all__'} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>
    </label>
  );
}

/**
 * Run 列表的选法（票 132／134）：逐个勾选，或某日期之前的全部；后者的个数只在选择条件变化时由宿主求出，
 * 不随每次 `EVENT_RUN_CHANGED`（`revision`）或翻页重算。
 */
export function RunPickBar(props: {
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
    <div className="flex flex-wrap items-center gap-2 text-xs text-body">
      <label className="flex items-center gap-1.5">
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
        <Button size="sm" variant="ghost" onClick={() => props.onPick(NO_PICK)}>
          取消选择
        </Button>
      )}
      <TraceExportButton projectId={projectId} workspaceId={workspaceId} selection={selectionOf(pick)} />
    </div>
  );
}

function TraceRunRow(props: {
  row: ReturnType<typeof runRow>;
  run: RunSummary;
  picked: boolean;
  onPick: () => void;
  onSelect: () => void;
}) {
  const { row, run } = props;
  const rebuild = reconciledNote(run, row.selected);
  return (
    <li
      data-selected={row.selected}
      className="flex items-start gap-2 rounded-lg border border-line bg-raised px-3.5 py-2.5 hover:bg-hover data-[selected=true]:border-line-strong data-[selected=true]:bg-selected"
    >
      <input
        type="checkbox"
        aria-label="选中此 Run"
        checked={props.picked}
        onChange={props.onPick}
        className="mt-1 shrink-0"
      />
      <button
        type="button"
        onClick={props.onSelect}
        className="min-w-0 flex-1 rounded text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
      >
        <span className="flex items-start gap-2 text-sm">
          <span className={`mt-1.5 size-2 shrink-0 rounded-full ${row.dot}`} />
          <span className="shrink-0 font-medium text-primary">{row.label}</span>
          <span className="shrink-0 text-xs text-muted">{turnText(run.turnSeq)}</span>
          {row.workspaceBadge && (
            <Tag mono>
              {row.workspaceBadge.label}
              {row.workspaceBadge.removed ? ' · 已移除' : ''}
            </Tag>
          )}
          <span className="min-w-0 flex-1 truncate text-muted">{row.input}</span>
        </span>
        {row.output && (
          <span className="mt-1 block line-clamp-2 whitespace-pre-wrap text-xs text-body">{row.output}</span>
        )}
        {row.note && <span className="mt-1 block text-xs text-muted">{row.note}</span>}
        {rebuild && <span className="mt-1 block text-xs text-active">{rebuild}</span>}
      </button>
      <StopButton key={run.id} runId={run.id} canStop={row.canStop} />
    </li>
  );
}

function TracePickSection({ runHost }: { runHost: RunHost }) {
  const { runScope } = runHost;
  return (
    <RunPickBar
      projectId={runScope?.projectId ?? null}
      workspaceId={runScope?.workspaceId ?? null}
      pick={runHost.tracePick}
      onPick={runHost.setTracePick}
    />
  );
}

function TraceCleanupSection({ runHost }: { runHost: RunHost }) {
  const { runScope, runScopeId } = runHost;
  return (
    <ContentCleanupBar
      key={runScopeId ?? ''}
      projectId={runScope?.projectId ?? null}
      workspaceId={runScope?.workspaceId ?? null}
      pick={runHost.tracePick}
      onCleaned={runHost.handleCleaned}
    />
  );
}

function TraceScopeActions({ runHost }: { runHost: RunHost }) {
  return (
    <div className="flex flex-col gap-1.5 rounded-lg border border-line bg-subtle px-3 py-2.5">
      <TracePickSection runHost={runHost} />
      <TraceCleanupSection runHost={runHost} />
    </div>
  );
}

function TraceToolbar({ runHost }: { runHost: RunHost }) {
  const overview = useMemo(
    () => projectTraceOverview(runHost.traceRuns, runHost.traceHasMore),
    [runHost.traceRuns, runHost.traceHasMore],
  );
  const scopeSummary = useMemo(
    () => describeTraceCleanupScope(runHost.runScope, runHost.filterView.options),
    [runHost.runScope, runHost.filterView.options],
  );
  return (
    <div className="du-trace-toolbar">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <RunFilterSelect
          shown={runHost.filterView.shown}
          options={runHost.filterView.options}
          value={runHost.traceWorkspaceFilter}
          onChange={runHost.setTraceWorkspaceFilter}
        />
        <span className="text-xs text-muted">{scopeSummary}</span>
      </div>
      <StatTileGroup columns={4}>
        <StatTile label="已加载 Run" value={String(overview.loadedRuns)} detail={overview.loadedRunsSub} />
        <StatTile label="模型调用" value={String(overview.modelRequests)} detail={overview.modelRequestsSub} />
        <StatTile label="已清理内容" value={String(overview.cleanedRuns)} detail="保留骨架、用量与参考费用" />
        <StatTile label="缺口／未决" value={String(overview.gapsAndUnsettled)} detail={overview.gapsSub} />
      </StatTileGroup>
      <TraceScopeActions runHost={runHost} />
      <ErrorLine error={runHost.hostError ?? runHost.traceError} />
    </div>
  );
}

function TraceRunList({ runHost }: { runHost: RunHost }) {
  return (
    <div
      className="du-trace-list-scroll"
      onScroll={(e) => nearBottom(e.currentTarget) && void runHost.loadMoreTraceRuns()}
    >
      {runHost.traceRuns.length === 0 ? (
        <EmptyState
          icon="activity"
          title="当前作用域还没有 Run 记录"
          description="发送对话后，每次 Run、模型调用、用量与参考费用都会出现在这里。"
        />
      ) : (
        <ul aria-label="Run 列表" className="flex flex-col gap-2">
          {runHost.traceRuns.map((run) => (
            <TraceRunRow
              key={run.id}
              row={runRow(
                run,
                runHost.live[run.id],
                run.id === runHost.traceActiveDetailRunId,
                runHost.showWorkspaceBadge,
              )}
              run={run}
              picked={isPicked(runHost.tracePick, run)}
              onPick={() => runHost.setTracePick((current) => togglePick(current, run.id))}
              onSelect={() => runHost.selectRun(run)}
            />
          ))}
        </ul>
      )}
      {runHost.traceHasMore && (
        <div className="mt-3 flex justify-center">
          <Button size="sm" disabled={runHost.traceLoadingMore} onClick={() => void runHost.loadMoreTraceRuns()}>
            {runHost.traceLoadingMore ? '正在加载更早记录…' : '加载更早记录'}
          </Button>
        </div>
      )}
    </div>
  );
}

export function TraceView({ runHost }: TraceViewProps) {
  const rulesWorkspaceId = runHost.traceWorkspaceFilter ?? runHost.targetWorkspace?.workspace.id;
  const traceDetail = reconcileTraceDetail(
    runHost.traceActiveDetail,
    runHost.traceActiveDetailRunId,
    runHost.traceWorkspaceFilter,
  );

  return (
    <section className="du-trace-root" aria-label="独立追踪视图">
      <div className="du-trace-main">
        <TraceToolbar runHost={runHost} />
        <TraceRunList runHost={runHost} />
      </div>

      <TraceDetailPane
        detail={traceDetail}
        loading={runHost.traceDetailLoading}
        error={runHost.traceDetailError}
        revision={runHost.revision}
        book={runHost.priceBookState.book}
        bookError={runHost.priceBookState.error}
        focusedToolCallId={runHost.focusedToolCallId}
        focusToolCallSeq={runHost.focusToolCallSeq}
        projectWorkspaces={runHost.projectWorkspaces}
        instructionsBusy={runHost.instructionsBusy}
        instructionsError={runHost.instructionsError}
        onToggleInstructions={(wsId, enabled) => void runHost.toggleWorkspaceInstructions(wsId, enabled)}
        rulesWorkspaceId={rulesWorkspaceId}
      />
    </section>
  );
}
