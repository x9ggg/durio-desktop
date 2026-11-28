// 票 75：请求与 Task 范围的 usage 汇总及参考费用。数值与未知的口径见 usageView.ts。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { PriceBook, RunSummary } from '@durio/protocol';
import { Facts } from './RunsPanel.tsx';
import { latestOnly } from './runView.ts';
import { readTaskUsage, type UsageSummary } from './usageView.ts';

export function UsageCard({ summary }: { summary: UsageSummary }) {
  return (
    <div className="rounded-md border border-line p-3 text-xs">
      <p className="text-primary">usage 汇总 · {summary.scope}</p>
      <p className="mt-1 text-muted">{summary.coverage}</p>
      {summary.history && <p className="mt-1 text-err">{summary.history}</p>}
      <Facts facts={summary.rows} />
      <p className="mt-1 text-muted empty:hidden">{summary.late}</p>
      {summary.cost.map((line) => (
        <p key={line} className="mt-1 text-muted">
          {line}
        </p>
      ))}
    </div>
  );
}

/** 选中 Run 所属 Task 的全部 Run：逐个从宿主读取 Trace 后汇总。 */
export function TaskUsageCard({ run, revision, book }: { run: RunSummary; revision: number; book: PriceBook }) {
  const [summary, setSummary] = useState<UsageSummary>();
  const read = useMemo(() => latestOnly<UsageSummary>(), []);

  useEffect(() => {
    void read(() => readTaskUsage(run.taskId, invoke, book), setSummary);
  }, [run.taskId, revision, read, book]);

  return summary ? <UsageCard summary={summary} /> : null;
}
