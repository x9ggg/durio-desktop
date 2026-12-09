// 独立全页追踪视图（ShellRoute = 'trace'，票 165／票 185）：
// 中栏采用 .du-obs 观测台布局（顶部面包屑与 #179 Select 筛选、StatTileGroup、紧凑 RunPickBar/ContentCleanupBar/TraceExportButton、
// Run 级高密度 DataTable + 100-Run 滚动分页），右侧挂载 440px .du-rd 三分段详情栏。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import { ErrorLine, StopButton } from '../chat/ChatTurnControls.tsx';
import { ContentCleanupBar } from '../ContentCleanupBar.tsx';
import { LITERAL } from '../literalInput.ts';
import {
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
import { TraceExportButton } from '../TraceExportButton.tsx';
import {
  Button,
  DataTable,
  EmptyState,
  Select,
  StatTile,
  StatTileGroup,
  StatusDot,
  Tag,
  type DataTableColumn,
  type DataTableRow,
} from '../ui/index.ts';
import { TraceDetailPane } from './TraceDetailPane.tsx';
import {
  describeTraceCleanupScope,
  projectTraceOverview,
  projectTraceTableRows,
  type TraceTableRow,
} from './traceViewModel.ts';
import './trace.css';

export type TraceViewProps = {
  runHost: RunHost;
};

type TraceDataRow = TraceTableRow & DataTableRow;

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
    <div className="du-trace-filter">
      <span>工作目录</span>
      <Select
        label="按工作目录筛选 Run"
        value={value ?? ''}
        options={options}
        onChange={(next) => onChange(next || null)}
      />
    </div>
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
    <div className="du-trace-pick-bar">
      <label className="du-trace-pick-date">
        <span>选择此日期之前的全部</span>
        <span className="du-field-box">
          <input
            type="date"
            {...LITERAL}
            aria-label="选择此日期之前的全部 Run"
            value={date}
            onChange={(e) => props.onPick(pickBefore(e.target.value))}
          />
        </span>
      </label>
      {line && <span>{line}</span>}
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
    <div className="du-trace-actions">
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
    <div className="du-trace-toolbar du-obs-toolbar">
      <header className="du-obs-h du-trace-obs-h">
        <div className="du-obs-ht">
          <div className="du-crumb">调用追踪</div>
          <h1 className="du-obs-t">运行与模型调用观测</h1>
          <div className="du-obs-sub">{scopeSummary}</div>
        </div>
        <RunFilterSelect
          shown={runHost.filterView.shown}
          options={runHost.filterView.options}
          value={runHost.traceWorkspaceFilter}
          onChange={runHost.setTraceWorkspaceFilter}
        />
      </header>
      <StatTileGroup columns={4} className="du-trace-tiles">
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

function handleNearBottomScroll(target: HTMLElement, runHost: RunHost) {
  if (nearBottom(target)) {
    void runHost.loadMoreTraceRuns();
  }
}

function TraceRunTable({ runHost }: { runHost: RunHost }) {
  const rows: TraceDataRow[] = useMemo(() => {
    const projected = projectTraceTableRows(runHost.traceRuns, {
      live: runHost.live,
      pick: runHost.tracePick,
      activeDetailRunId: runHost.traceActiveDetailRunId,
      showWorkspaceBadge: runHost.showWorkspaceBadge,
    });
    return projected.map((item) => ({
      ...item,
      snippet:
        item.snippetLines.length > 0 ? (
          <div className="du-trace-snip">
            {item.snippetLines.map((line) => (
              <span key={line} className="du-trace-snip-line">
                {line}
              </span>
            ))}
          </div>
        ) : undefined,
    }));
  }, [runHost.traceRuns, runHost.live, runHost.tracePick, runHost.traceActiveDetailRunId, runHost.showWorkspaceBadge]);

  const columns: DataTableColumn<TraceDataRow>[] = useMemo(() => {
    const base: DataTableColumn<TraceDataRow>[] = [
      {
        key: 'pick',
        label: '',
        width: '34px',
        render: (item) => (
          <input
            type="checkbox"
            aria-label="选中此 Run"
            checked={item.picked}
            onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => e.stopPropagation()}
            onChange={() => runHost.setTracePick((current) => togglePick(current, item.run.id))}
          />
        ),
      },
      {
        key: 'time',
        label: '时间／轮次',
        width: '108px',
        render: (item) => (
          <>
            <div className="du-dt-code">{item.timeLabel}</div>
            <div className="du-dt-sub">{item.turnLabel}</div>
          </>
        ),
      },
      {
        key: 'input',
        label: '输入摘要',
        render: (item) => (
          <div className="du-trace-cell-input">
            <span className="du-trace-cell-input-text" title={item.input}>
              {item.input}
            </span>
            {item.followupBadge && <Tag tone="outline">{item.followupBadge}</Tag>}
          </div>
        ),
      },
    ];
    if (runHost.showWorkspaceBadge) {
      base.push({
        key: 'workspace',
        label: '工作目录',
        width: '116px',
        render: (item) =>
          item.workspaceBadge ? (
            <Tag mono>
              {item.workspaceBadge.label}
              {item.workspaceBadge.removed ? ' · 已移除' : ''}
            </Tag>
          ) : (
            '—'
          ),
      });
    }
    base.push(
      {
        key: 'requests',
        label: '调用',
        width: '56px',
        num: true,
        render: (item) => item.modelRequestCount,
      },
      {
        key: 'status',
        label: '状态／缺口',
        width: '156px',
        render: (item) => (
          <div className="du-trace-cell-status">
            <StatusDot state={item.dotState} label={item.statusLabel} />
            {item.canStop && <StopButton key={item.run.id} runId={item.run.id} canStop />}
          </div>
        ),
      },
    );
    return base;
  }, [runHost.setTracePick, runHost.showWorkspaceBadge]);

  return (
    <div className="du-trace-list-scroll" onScroll={(e) => handleNearBottomScroll(e.currentTarget, runHost)}>
      <DataTable
        label="Run 列表"
        className="du-trace-dt-wrap"
        columns={columns}
        rows={rows}
        selectedId={runHost.traceActiveDetailRunId ?? null}
        onSelect={(item) => runHost.selectRun(item.run)}
        empty={
          <EmptyState
            icon="activity"
            title="当前作用域还没有 Run 记录"
            description="发送对话后，每次 Run、模型调用、用量与参考费用都会出现在这里。"
          />
        }
      />
      {runHost.traceHasMore && (
        <div className="du-trace-more">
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

  return (
    <section className="du-trace-root" aria-label="独立追踪视图">
      <div className="du-trace-main" onScroll={(e) => handleNearBottomScroll(e.currentTarget, runHost)}>
        <TraceToolbar runHost={runHost} />
        <TraceRunTable runHost={runHost} />
      </div>

      <TraceDetailPane
        detail={runHost.traceActiveDetail}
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
