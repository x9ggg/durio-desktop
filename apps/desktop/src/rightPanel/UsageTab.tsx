// 右侧面板 Tab 4：模型用量与参考费用概览（消费共享 RunHost 与 UsageCard/TaskUsageCard/ContextBreakdown，严守「缺失 ≠ 0」）。
import type { RunSummary } from '@durio/protocol';
import { ErrorLine } from '../chat/ChatTurnControls.tsx';
import type { RunHost } from '../runs/index.ts';
import type { ContextBreakdown } from '../turnContextView.ts';
import { Button, EmptyState } from '../ui/index.ts';
import { TaskUsageCard, UsageCard } from '../UsageCard.tsx';
import { projectUsageTab } from './rightPanelModel.ts';

export type UsageTabProps = {
  readonly runHost: RunHost;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
};

function ContextBreakdownCard({ breakdown }: { readonly breakdown: ContextBreakdown }) {
  return (
    <section
      aria-label="Turn 上下文构成"
      data-testid="right-panel-context-breakdown"
      className="rounded-lg border border-line bg-raised p-3 text-xs"
    >
      <h3 className="font-semibold text-primary">上下文构成（ContextBreakdown）</h3>
      <p className="mt-1 text-muted">{breakdown.summaryText}</p>
      {breakdown.buckets.length > 0 && (
        <ul className="mt-2 flex flex-wrap gap-1.5">
          {breakdown.buckets.map((bucket) => (
            <li
              key={bucket.role}
              data-role={bucket.role}
              className="rounded border border-line bg-subtle px-2 py-0.5 text-[11px] text-body"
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
    </section>
  );
}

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
      <div className="flex flex-col gap-3">
        <ErrorLine error={view.error} />
        <EmptyState
          icon="chart"
          title={view.status === 'loading' ? '正在读取用量与参考费用…' : '当前尚未选中执行'}
          description="选择会话中的任意执行后，这里将按 Task 与单次请求口径展示模型用量、缺失项与本地参考费用估算。"
          action={
            <Button size="sm" icon="chart" onClick={() => onOpenTrace(null)}>
              在追踪中查看明细
            </Button>
          }
        />
        <p className="rounded-lg border border-line bg-raised px-3 py-2 text-xs text-muted">{view.priceBookNote}</p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <ErrorLine error={view.error} />
      <div className="flex items-center justify-between gap-2 rounded-lg border border-line bg-raised p-2.5">
        <div className="min-w-0">
          <h3 className="text-xs font-semibold text-primary">用量与参考费用</h3>
          <p className="mt-0.5 text-[11px] text-muted">缺失与未返回单列，绝不计为 0</p>
        </div>
        <Button size="sm" icon="chart" onClick={() => onOpenTrace(view.traceTargetRun)}>
          在追踪中查看明细
        </Button>
      </div>

      <p className="text-xs text-muted">{view.priceBookNote}</p>

      <section aria-label="Task 范围用量" className="flex flex-col gap-1.5">
        <h3 className="text-xs font-semibold text-primary">Task 范围汇总</h3>
        <p className="text-[11px] text-muted">{view.taskScopeNote}</p>
        <TaskUsageCard run={view.run} revision={runHost.revision} book={runHost.priceBookState.book} />
      </section>

      {view.contextBreakdown && <ContextBreakdownCard breakdown={view.contextBreakdown} />}

      <section aria-label="单次请求用量" className="flex flex-col gap-2">
        <h3 className="text-xs font-semibold text-primary">单次模型请求（{view.requests.length}）</h3>
        <p className="text-[11px] text-muted">{view.requestScopeNote}</p>
        {view.requests.length === 0 ? (
          <p className="rounded-lg border border-line bg-raised px-3 py-2 text-xs text-muted">
            本 Run 暂无模型请求记录。
          </p>
        ) : (
          view.requests.map((item) => (
            <div key={item.id} className="flex flex-col gap-1.5">
              <p className="text-xs font-medium text-primary">
                模型调用 #{item.seq}
                {item.sources && <span className="ml-1.5 font-normal text-muted">{item.sources}</span>}
              </p>
              <UsageCard summary={item.summary} />
              {item.costVersionLines.map((line) => (
                <p key={line} className="break-all text-[11px] text-muted">
                  {line}
                </p>
              ))}
            </div>
          ))
        )}
      </section>
    </div>
  );
}
