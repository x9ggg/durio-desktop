// 跨工作台对话流、独立追踪详情与右侧面板复用的 Run 详情展示原语。
import type { ModelRequestView, ToolCallRecords, ToolCallView } from '@durio/protocol';
import { toolRecordsText } from '../runView.ts';
import type { ContextBreakdown } from '../turnContextView.ts';

function ContextBreakdownBuckets({
  buckets,
  listClassName,
  itemClassName,
}: {
  readonly buckets: ContextBreakdown['buckets'];
  readonly listClassName: string;
  readonly itemClassName: string;
}) {
  if (buckets.length === 0) return null;
  return (
    <ul className={listClassName}>
      {buckets.map((bucket) => (
        <li key={bucket.role} data-role={bucket.role} className={itemClassName}>
          <span className="font-medium text-primary">{bucket.label}</span>
          <span className="text-muted">
            {' '}
            · {bucket.bytes.toLocaleString('en-US')} 字节 · ≈ {bucket.estimatedTokens.toLocaleString('en-US')} tokens
          </span>
        </li>
      ))}
    </ul>
  );
}

/** 共享 Turn 上下文构成展示：在 Trace 详情内渲染紧凑条，在右侧面板用量页渲染带标题卡片。 */
export function ContextBreakdownView({
  breakdown,
  testId,
  variant = 'compact',
  ariaLabel,
  heading,
}: {
  readonly breakdown: ContextBreakdown;
  readonly testId: string;
  readonly variant?: 'compact' | 'card';
  readonly ariaLabel?: string;
  readonly heading?: string;
}) {
  if (variant === 'card') {
    return (
      <section
        aria-label={ariaLabel}
        data-testid={testId}
        className="rounded-lg border border-line bg-raised p-3 text-xs"
      >
        {heading && <h3 className="font-semibold text-primary">{heading}</h3>}
        <p className="mt-1 text-muted">{breakdown.summaryText}</p>
        <ContextBreakdownBuckets
          buckets={breakdown.buckets}
          listClassName="mt-2 flex flex-wrap gap-1.5"
          itemClassName="rounded border border-line bg-subtle px-2 py-0.5 text-[11px] text-body"
        />
      </section>
    );
  }
  return (
    <div data-testid={testId} className="mt-2 rounded border border-line bg-raised px-2.5 py-2 text-[11px]">
      <p className="font-medium text-primary">{breakdown.summaryText}</p>
      <ContextBreakdownBuckets
        buckets={breakdown.buckets}
        listClassName="mt-1.5 flex flex-wrap gap-1.5"
        itemClassName="rounded border border-line bg-subtle px-2 py-0.5 text-body"
      />
    </div>
  );
}

/** 共享 ToolCall 完整输出与交给模型结果展示（供对话流步骤与独立追踪详情共用）。 */
export function ToolRecordsList({
  records,
  tool,
  requests,
  maxHeightClass = 'max-h-64',
}: {
  readonly records?: ToolCallRecords;
  readonly tool: ToolCallView;
  readonly requests: ModelRequestView[];
  readonly maxHeightClass?: string;
}) {
  if (!records) return null;
  const text = toolRecordsText(records, tool, requests);
  const preClass = `${maxHeightClass} overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body`;
  return (
    <div className="mt-2 flex flex-col gap-2">
      <p className="font-medium text-primary">完整输出（宿主记录，stdout／stderr 合并，已脱敏）</p>
      <pre className={preClass}>{text.output}</pre>
      <p className="font-medium text-primary">{text.modelViewTitle}</p>
      <pre className={preClass}>{text.modelView}</pre>
    </div>
  );
}
