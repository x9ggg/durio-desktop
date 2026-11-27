// 票 131：Run 列表选择栏里的「导出…」。
import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import type { RunSelection } from '@durio/protocol';
import { exportLine, exportPicked, type ExportOutcome } from './traceExportView.ts';

export function TraceExportButton(props: { workspaceId: string | undefined; selection: RunSelection | null }) {
  const { workspaceId, selection } = props;
  const [outcome, setOutcome] = useState<ExportOutcome>();
  const line = exportLine(outcome);
  if (workspaceId === undefined || selection === null) return line ? <span>{line}</span> : null;
  return (
    <>
      <button
        type="button"
        disabled={outcome?.kind === 'running'}
        onClick={() => {
          setOutcome({ kind: 'running' });
          void exportPicked(invoke, workspaceId, selection).then(setOutcome);
        }}
        className="rounded-md border border-line px-2 py-0.5"
      >
        导出…
      </button>
      {line && <span className="break-all">{line}</span>}
    </>
  );
}
