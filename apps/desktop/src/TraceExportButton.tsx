// 票 131／票 185：Run 列表选择栏里的「导出…」。
import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import type { RunSelection } from '@durio/protocol';
import { runScopeKey } from './runListView.ts';
import { exportLine, exportPicked, type ExportOutcome } from './traceExportView.ts';
import { Button } from './ui/index.ts';

export function TraceExportButton(props: {
  projectId?: string | null;
  workspaceId?: string | null;
  selection: RunSelection | null;
}) {
  const { projectId = null, workspaceId = null, selection } = props;
  const scope = { projectId, workspaceId };
  const [outcome, setOutcome] = useState<ExportOutcome>();
  const line = exportLine(outcome);
  if (runScopeKey(scope) === undefined || selection === null) return line ? <span>{line}</span> : null;
  return (
    <>
      <Button
        size="sm"
        icon="download"
        disabled={outcome?.kind === 'running'}
        onClick={() => {
          setOutcome({ kind: 'running' });
          void exportPicked(invoke, scope, selection).then(setOutcome);
        }}
      >
        导出…
      </Button>
      {line && <span className="break-all">{line}</span>}
    </>
  );
}
