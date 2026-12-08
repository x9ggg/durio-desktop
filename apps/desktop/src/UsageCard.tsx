// 票 75／184：请求与 Task 范围的 usage 汇总及参考费用。数值与未知的口径见 usageView.ts，绝不将缺失显示为 0。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { PriceBook, RunSummary } from '@durio/protocol';
import { followTaskUsage, type TaskUsageState } from './runsPanelView.ts';
import { Notice, StatList } from './ui/index.ts';
import { readTaskUsage, usageSummaryToStatItems, type UsageSummary } from './usageView.ts';

export function UsageCard({
  summary,
  extraCostVersionLines,
}: {
  summary: UsageSummary;
  extraCostVersionLines?: readonly string[];
}) {
  const items = usageSummaryToStatItems(summary, extraCostVersionLines);
  return (
    <div className="du-rpanel-card text-xs">
      <p className="font-medium text-primary">{summary.scope}</p>
      {summary.history && (
        <Notice tone="err" className="du-rpanel-notice">
          {summary.history}
        </Notice>
      )}
      <StatList items={items} />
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
  if (state.error) {
    return (
      <Notice tone="err" className="du-rpanel-notice">
        {state.error}
      </Notice>
    );
  }
  return state.summary ? <UsageCard summary={state.summary} /> : null;
}
