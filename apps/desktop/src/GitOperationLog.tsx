import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useState } from 'react';
import { EVENT_RUN_CHANGED, type GitOperationLog } from '@durio/protocol';
import { Facts } from './RunsPanel.tsx';
import { GitHistoryPanel, ToolCallLink } from './GitHistoryPanel.tsx';
import {
  OPERATION_LOG_SCOPE,
  emptyLogView,
  operationLogFlow,
  operationLogRows,
  type LogRow,
  type LogView,
} from './gitOperationLogView.ts';

/** 提交历史与「操作记录」共用一次宿主读取：Git 状态变化或 Run 有变化时重新读取。 */
export function GitRecords({
  workspaceId,
  workspaceLabel,
  branchLabel,
  revision,
}: {
  workspaceId: string;
  workspaceLabel?: string;
  branchLabel?: string;
  revision: unknown;
}) {
  const [view, setView] = useState<LogView>(emptyLogView);
  const scopeTitle = [workspaceLabel, branchLabel].filter(Boolean).join(' · ');
  const control = useMemo(
    () => operationLogFlow(() => invoke<GitOperationLog>('git_operation_log', { workspaceId }), setView),
    [workspaceId],
  );
  useEffect(() => {
    void control.refresh();
    return control.dispose;
  }, [control, revision]);
  useEffect(() => {
    const subscription = listen(EVENT_RUN_CHANGED, () => void control.refresh());
    return () => void subscription.then((unlisten) => unlisten());
  }, [control]);
  return (
    <>
      <GitHistoryPanel
        workspaceId={workspaceId}
        workspaceLabel={workspaceLabel}
        branchLabel={branchLabel}
        revision={revision}
        marks={view.log.marks}
      />
      <section className="mt-4 border-t border-line pt-3" aria-label="操作记录">
        <h3 className="text-sm font-medium text-primary">{scopeTitle ? `操作记录 · ${scopeTitle}` : '操作记录'}</h3>
        <p className="mt-1 text-xs text-muted">{OPERATION_LOG_SCOPE}</p>
        <p role="status" className="mt-2 text-xs text-err empty:hidden">
          {view.error}
        </p>
        <ol className="mt-2 flex flex-col gap-1">
          {operationLogRows(view.log).map((row) => (
            <LogItem key={row.key} row={row} />
          ))}
        </ol>
      </section>
    </>
  );
}

function LogItem({ row }: { row: LogRow }) {
  return (
    <li className="rounded bg-subtle px-2 py-2 text-xs">
      <p className="text-primary">
        {row.title} <span className="text-muted">· {row.time}</span>
      </p>
      <Facts facts={row.facts} />
      <ToolCallLink target={row.jump} label="跳到该 ToolCall" />
    </li>
  );
}
