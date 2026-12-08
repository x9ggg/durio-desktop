// 右侧面板 Tab 4（票 168／184）：模型用量与参考费用概览（消费共享 RunHost 与 UsageCard/TaskUsageCard/ContextBreakdown，
// 升级为 .du-stats StatList + .du-ctx，严守「缺失 ≠ 0」口径）。
import type { RunSummary } from '@durio/protocol';
import { ErrorLine } from '../chat/ChatTurnControls.tsx';
import { ContextBreakdownView, type RunHost } from '../runs/index.ts';
import { Button, EmptyState, Icon } from '../ui/index.ts';
import { TaskUsageCard, UsageCard } from '../UsageCard.tsx';
import { projectUsageTab } from './rightPanelModel.ts';

export type UsageTabProps = {
  readonly runHost: RunHost;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
};

export function UsageTab({ runHost, onOpenTrace }: UsageTabProps) {
  const view = projectUsageTab({
    detail: runHost.activeDetail,
    loading: runHost.detailLoading,
    error: runHost.detailError,
    book: runHost.priceBookState.book,
    bookError: runHost.priceBookState.error,
  });

  if (view.status !== 'ready' || !view.run) {
    return (
      <div className="du-rpanel-section">
        <ErrorLine error={view.error} />
        <EmptyState
          icon="chart"
          title={view.status === 'loading' ? '正在读取用量与参考费用…' : '当前尚未选中执行'}
          description="选择会话中的任意执行后，这里将按 Task 与单次请求口径展示模型用量、缺失项与本地参考费用估算。"
          action={
            <Button size="sm" icon="chart" onClick={() => onOpenTrace(null)}>
              在追踪中查看每个请求
            </Button>
          }
        />
        <p className="du-rpanel-card text-xs text-muted">{view.priceBookNote}</p>
      </div>
    );
  }

  return (
    <div className="du-rpanel-section">
      <ErrorLine error={view.error} />
      <div className="du-rpanel-card text-xs">
        <div className="du-nav-h">
          <span>用量与参考费用</span>
        </div>
        <p className="text-muted">缺失与未返回单列，绝不计为 0 · {view.priceBookNote}</p>
      </div>

      <section aria-label="Task 范围用量" className="du-rpanel-section">
        <div className="du-nav-h">
          <span>Task 范围汇总</span>
        </div>
        <p className="text-xs text-muted">{view.taskScopeNote}</p>
        <TaskUsageCard run={view.run} revision={runHost.revision} book={runHost.priceBookState.book} />
      </section>

      {view.contextBreakdown && (
        <ContextBreakdownView
          breakdown={view.contextBreakdown}
          testId="right-panel-context-breakdown"
          variant="card"
          ariaLabel="Turn 上下文构成"
          heading="上下文构成（ContextBreakdown）"
        />
      )}

      <section aria-label="单次请求用量" className="du-rpanel-section">
        <div className="du-nav-h">
          <span>单次模型请求（{view.requests.length}）</span>
        </div>
        <p className="text-xs text-muted">{view.requestScopeNote}</p>
        {view.requests.length === 0 ? (
          <p className="du-rpanel-card text-xs text-muted">本 Run 暂无模型请求记录。</p>
        ) : (
          view.requests.map((item) => (
            <div key={item.id} className="flex flex-col gap-1 min-w-0">
              <p className="text-xs font-medium text-primary">
                模型调用 #{item.seq}
                {item.sources && <span className="ml-1.5 font-normal text-muted">{item.sources}</span>}
              </p>
              <UsageCard summary={item.summary} extraCostVersionLines={item.costVersionLines} />
            </div>
          ))
        )}
      </section>

      <button type="button" className="du-step-link" onClick={() => onOpenTrace(view.traceTargetRun)}>
        <Icon name="chart" size={14} />
        在追踪中查看每个请求
      </button>
    </div>
  );
}
