// 独立追踪视图的纯视图模型（票 165，纯 TS，无 DOM 依赖）：
// 如实反映已加载页统计、缺口与未决进程，绝不把缺失用量伪造为 0 或把单页统计宣称为全量。
import type { RunDetail, RunSummary } from '@durio/protocol';
import type { RunScope } from '../runListView.ts';
import type { RunFilterOption } from '../turnContextView.ts';

export type TraceOverviewStats = {
  loadedRuns: number;
  loadedRunsSub: string;
  modelRequests: number;
  modelRequestsSub: string;
  cleanedRuns: number;
  gapsAndUnsettled: number;
  gapsSub: string;
};

/** 清晰呈现当前追踪与清理／导出绑定的 `projectId + workspaceFilter` 作用域。 */
export function describeTraceCleanupScope(
  runScope: RunScope | undefined,
  filterOptions: readonly RunFilterOption[],
): string {
  if (!runScope) return '未选择项目或工作目录';
  if (runScope.workspaceId === null) {
    return '当前作用域：当前项目 · 全部工作目录';
  }
  const matched = filterOptions.find((opt) => opt.value === runScope.workspaceId);
  return `当前作用域：工作目录 ${matched?.label ?? runScope.workspaceId}`;
}

/** 仅按当前已加载页 RunSummary 汇总追踪概览；有下一页时显式注明「仅已加载页」。 */
export function projectTraceOverview(runs: readonly RunSummary[], traceHasMore: boolean): TraceOverviewStats {
  let modelRequests = 0;
  let cleanedRuns = 0;
  let gapCount = 0;
  let unsettledCount = 0;
  let gapsAndUnsettled = 0;

  for (const run of runs) {
    modelRequests += run.modelRequestCount;
    if (run.contentClearedAt !== null) cleanedRuns += 1;
    const hasGap = run.traceGap !== null;
    const hasUnsettled = run.unsettledProcesses > 0;
    if (hasGap) gapCount += 1;
    if (hasUnsettled) unsettledCount += 1;
    if (hasGap || hasUnsettled) gapsAndUnsettled += 1;
  }

  return {
    loadedRuns: runs.length,
    loadedRunsSub: traceHasMore ? '仅已加载页 · 还有更早记录' : '当前筛选已全部加载',
    modelRequests,
    modelRequestsSub: traceHasMore ? '仅已加载页 · 详细用量见右侧 440px 详情栏' : '各次调用详情见右侧 440px 详情栏',
    cleanedRuns,
    gapsAndUnsettled,
    gapsSub: `缺口 ${gapCount} · 未决进程 ${unsettledCount}`,
  };
}

/** 严守 Trace 详情与当前工作目录筛选的一致性：Run ID 不匹配或属于被排除工作目录时一律隐藏。 */
export function reconcileTraceDetail(
  detail: RunDetail | undefined,
  traceActiveDetailRunId: string | undefined,
  traceWorkspaceFilter: string | null,
): RunDetail | undefined {
  if (!detail || !traceActiveDetailRunId) return undefined;
  if (detail.run.id !== traceActiveDetailRunId) return undefined;
  if (traceWorkspaceFilter !== null && detail.run.workspaceId !== traceWorkspaceFilter) return undefined;
  return detail;
}
