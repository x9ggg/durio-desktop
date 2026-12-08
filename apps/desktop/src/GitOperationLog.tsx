import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useState } from 'react';
import { EVENT_RUN_CHANGED, type GitOperationLog } from '@durio/protocol';
import { GitHistoryPanel, ToolCallLink } from './GitHistoryPanel.tsx';
import {
  emptyLogView,
  OPERATION_LOG_SCOPE,
  operationLogFlow,
  operationLogRows,
  type LogRow,
  type LogView,
} from './gitOperationLogView.ts';
import { KeyValueGrid, Notice } from './ui/index.ts';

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
      <section className="du-rpanel-section border-t border-line pt-3" aria-label="操作记录">
        <div className="du-nav-h">
          <span>{scopeTitle ? `操作记录 · ${scopeTitle}` : '操作记录'}</span>
        </div>
        <p className="text-xs text-muted">{OPERATION_LOG_SCOPE}</p>
        {view.error && (
          <Notice tone="err" className="du-rpanel-notice">
            {view.error}
          </Notice>
        )}
        <ol className="flex flex-col gap-2 min-w-0">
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
    <li className="du-rpanel-card text-xs">
      <div className="flex flex-wrap items-center justify-between gap-1">
        <span className="font-medium text-primary">{row.title}</span>
        <span className="font-mono text-muted">{row.time}</span>
      </div>
      {row.facts.length > 0 && <KeyValueGrid entries={row.facts} />}
      {row.jump && (
        <div className="flex justify-start">
          <ToolCallLink target={row.jump} label="跳到该 ToolCall" />
        </div>
      )}
    </li>
  );
}
