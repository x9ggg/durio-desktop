import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { GitCommitMark, GitHistoryRead } from '@durio/protocol';
import { DiffView } from './DiffView.tsx';
import { GIT_STATUS_LABEL } from './gitTreeView.ts';
import { emptyHistory, historyFlow, historyRows, historyPresentation, type HistoryView } from './gitHistoryView.ts';
import { historyMark, jumpToToolCall, type ToolCallTarget } from './gitOperationLogView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';
type Control = ReturnType<typeof historyFlow>;

export function GitHistoryPanel({
  workspaceId,
  workspaceLabel,
  branchLabel,
  revision,
  marks,
}: {
  workspaceId: string;
  workspaceLabel?: string;
  branchLabel?: string;
  revision: unknown;
  marks: GitCommitMark[];
}) {
  const [view, setView] = useState<HistoryView>(emptyHistory);
  const control = useMemo(
    () => historyFlow((request) => invoke<GitHistoryRead>('git_history', { workspaceId, request }), setView),
    [workspaceId],
  );
  const shown = historyPresentation(view);
  const scopeTitle = [workspaceLabel, branchLabel].filter(Boolean).join(' · ');
  useEffect(() => {
    void control.reread();
    return control.dispose;
  }, [control, revision]);
  return (
    <section className="mt-4 border-t border-line pt-3" aria-label="提交历史">
      <div className="flex items-center gap-2">
        <h3 className="text-sm font-medium text-primary">{scopeTitle ? `提交历史 · ${scopeTitle}` : '提交历史'}</h3>
        <button type="button" className={`${BUTTON} ml-auto`} onClick={() => void control.refresh()}>
          刷新提交历史
        </button>
      </div>
      <p className="mt-1 text-xs text-muted">
        当前 HEAD 可达的提交 · 只读 · 仅显示当前 Workspace 内主仓库文件（不含嵌套仓库）
      </p>
      <p role="status" className="mt-2 text-xs text-muted empty:hidden">
        {shown.loading}
      </p>
      <p role="status" className="mt-2 text-xs text-err empty:hidden">
        {view.error}
      </p>
      <HistoryList view={view} control={control} marks={marks} />
      {shown.cards.map((card) => (
        <CommitFiles key={card.details.commit.sha} card={card} control={control} busy={view.busy} />
      ))}
      <DiffView pane={view.pane} accept={() => {}} />
    </section>
  );
}

function HistoryList({ view, control, marks }: { view: HistoryView; control: Control; marks: GitCommitMark[] }) {
  const shown = historyPresentation(view);
  return (
    <>
      <p className="mt-2 text-xs text-muted empty:hidden">{shown.empty}</p>
      <ol className="mt-2 flex flex-col gap-1">
        {historyRows(view.page).map((row) => (
          <li key={row.sha}>
            <button
              type="button"
              disabled={view.busy}
              className="flex w-full flex-wrap items-center gap-2 rounded bg-subtle px-2 py-2 text-left text-xs disabled:opacity-40"
              onClick={() => void control.select(row.sha)}
            >
              <span className="font-mono text-muted">{row.shortSha}</span>
              <span className="text-primary">{row.title}</span>
              <span className="text-active">{row.badge}</span>
              <span className="text-muted">
                {row.author} · {row.time}
              </span>
            </button>
            <DurioMark mark={historyMark(row.sha, marks)} />
          </li>
        ))}
      </ol>
      <span data-shown={shown.more} className="data-[shown=false]:hidden">
        <button type="button" disabled={view.busy} className={`${BUTTON} mt-2`} onClick={() => void control.more()}>
          加载更多提交
        </button>
      </span>
    </>
  );
}

function CommitFiles({
  card,
  control,
  busy,
}: {
  card: ReturnType<typeof historyPresentation>['cards'][number];
  control: Control;
  busy: boolean;
}) {
  const { details } = card;
  return (
    <section className="mt-3 rounded bg-subtle p-3 text-xs" aria-label="提交文件">
      <h4 className="font-medium text-primary">{details.commit.title}</h4>
      <p className="mt-1 text-body">{card.compared}</p>
      <p className="mt-1 text-active empty:hidden">{card.badge}</p>
      <p className="mt-1 text-muted empty:hidden">{card.empty}</p>
      <ul className="mt-2 flex flex-col gap-1">
        {details.files.map((file) => (
          <li key={file.path}>
            <button
              type="button"
              disabled={busy}
              className={BUTTON}
              onClick={() => void control.diff(details.commit.sha, file.path)}
            >
              {GIT_STATUS_LABEL[file.status]} · {file.path} · 查看 Diff
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Run 期间出现的提交：durio 标记，点击跳到对应的 Run 与 ToolCall。 */
function DurioMark({ mark }: { mark: ReturnType<typeof historyMark> }) {
  if (!mark) return null;
  return <ToolCallLink target={mark.jump} label={`${mark.label} · 跳到 Run 与 ToolCall`} />;
}

export function ToolCallLink({ target, label }: { target?: ToolCallTarget; label: string }) {
  if (!target) return null;
  return (
    <button type="button" className={`${BUTTON} mt-1 text-brand`} onClick={() => jumpToToolCall(target)}>
      {label}
    </button>
  );
}
