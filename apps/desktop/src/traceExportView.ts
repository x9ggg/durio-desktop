// 票 131：Run 列表的「导出…」。目标目录由宿主每次弹出系统面板让用户选择；选择沿用 Run 列表的选法（票 132）。
import type { RunSelection, TraceExport } from '@durio/protocol';
import type { RunScope } from './runListView.ts';
import type { Call } from './usageView.ts';

export type ExportOutcome =
  | { kind: 'running' }
  | { kind: 'cancelled' }
  | { kind: 'done'; result: TraceExport }
  | { kind: 'failed'; reason: string };

/** 请宿主导出所选 Run；支持单 Workspace 或按整个 Project 跨工作目录作用域；用户在系统面板里取消时为 cancelled。 */
export async function exportPicked(
  call: Call,
  target: string | RunScope,
  selection: RunSelection,
): Promise<ExportOutcome> {
  try {
    const args = typeof target === 'string' ? { workspaceId: target, selection } : { ...target, selection };
    const result = await call<TraceExport | null>('export_runs', args);
    return result === null ? { kind: 'cancelled' } : { kind: 'done', result };
  } catch (err) {
    return { kind: 'failed', reason: String(err) };
  }
}

/** 导出状态的一行说明；取消时不显示。 */
export function exportLine(outcome: ExportOutcome | undefined): string {
  switch (outcome?.kind) {
    case undefined:
    case 'cancelled':
      return '';
    case 'running':
      return '正在导出…';
    case 'failed':
      return `导出失败：${outcome.reason}`;
    case 'done': {
      const { directory, runs, gaps } = outcome.result;
      const gapNote = gaps === 0 ? '' : `；${gaps} 项缺口见 manifest.json`;
      return `已导出 ${runs} 个 Run 到 ${directory}${gapNote}`;
    }
  }
}
