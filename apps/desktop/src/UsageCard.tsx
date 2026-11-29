// 票 75：请求与 Task 范围的 usage 汇总及参考费用。数值与未知的口径见 usageView.ts。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { PriceBook, RunSummary } from '@durio/protocol';
import { Facts } from './RunsPanel.tsx';
import { followTaskUsage, type TaskUsageState } from './runsPanelView.ts';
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
  const [state, setState] = useState<TaskUsageState>({ taskId: undefined, summary: undefined, error: undefined });
  const reader = useMemo(
    () => followTaskUsage((taskId, currentBook) => readTaskUsage(taskId, invoke, currentBook), setState),
    [],
  );

  useEffect(() => {
    void reader.load(run.taskId, book);
    return () => reader.cancel();
  }, [run.taskId, revision, reader, book]);

  if (state.taskId !== run.taskId) return null;
  if (state.error) return <p className="text-xs text-err">{state.error}</p>;
  return state.summary ? <UsageCard summary={state.summary} /> : null;
}
