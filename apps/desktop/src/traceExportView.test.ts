import assert from 'node:assert/strict';
import test from 'node:test';
import type { RunSelection } from '@durio/protocol';
import { exportLine, exportPicked } from './traceExportView.ts';

const selection: RunSelection = { kind: 'before', before: 1_700_000_000_000 };

test('exporting asks the host with the workspace and the selection, and reports where the package went', async () => {
  const asked: unknown[] = [];
  const call = async <T>(command: string, args?: Record<string, unknown>) => {
    asked.push([command, args]);
    return { directory: '/Users/me/Exports/durio-trace-export-1', runs: 3, gaps: 2 } as T;
  };
  const outcome = await exportPicked(call, 'ws-1', selection);
  assert.deepEqual(asked, [['export_runs', { workspaceId: 'ws-1', selection }]]);
  assert.equal(
    exportLine(outcome),
    '已导出 3 个 Run 到 /Users/me/Exports/durio-trace-export-1；2 项缺口见 manifest.json',
  );
  const complete = { kind: 'done', result: { directory: '/x', runs: 1, gaps: 0 } } as const;
  assert.equal(exportLine(complete), '已导出 1 个 Run 到 /x');
});

test('a cancelled folder choice says nothing, and a refused export says why', async () => {
  const cancelled = await exportPicked(async <T>() => null as T, 'ws-1', selection);
  assert.equal(exportLine(cancelled), '');
  const refusal = '导出内容含已知凭证（turns.jsonl），已取消导出，没有留下导出目录';
  const failed = await exportPicked(
    async () => {
      throw refusal;
    },
    'ws-1',
    selection,
  );
  assert.equal(exportLine(failed), `导出失败：${refusal}`);
  assert.equal(exportLine({ kind: 'running' }), '正在导出…');
  assert.equal(exportLine(undefined), '');
});

test('Fix 2: exportPicked passes projectId with workspaceId: null under 全部工作目录 scope', async () => {
  const asked: unknown[] = [];
  const call = async <T>(command: string, args?: Record<string, unknown>) => {
    asked.push([command, args]);
    return { directory: '/Users/me/Exports/durio-trace-export-2', runs: 4, gaps: 0 } as T;
  };
  const outcome = await exportPicked(call, { projectId: 'proj-1', workspaceId: null }, selection);
  assert.deepEqual(asked, [['export_runs', { projectId: 'proj-1', workspaceId: null, selection }]]);
  assert.equal(exportLine(outcome), '已导出 4 个 Run 到 /Users/me/Exports/durio-trace-export-2');
});
