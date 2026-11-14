import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { GitHistoryRead } from '@durio/protocol';
import { DiffView } from './DiffView.tsx';
import { GIT_STATUS_LABEL } from './gitTreeView.ts';
import { emptyHistory, historyFlow, historyRows, historyPresentation, type HistoryView } from './gitHistoryView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';
type Control = ReturnType<typeof historyFlow>;

export function GitHistoryPanel({ workspaceId, revision }: { workspaceId: string; revision: unknown }) {
  const [view, setView] = useState<HistoryView>(emptyHistory);
  const control = useMemo(
    () => historyFlow((request) => invoke<GitHistoryRead>('git_history', { workspaceId, request }), setView),
    [workspaceId],
  );
  const shown = historyPresentation(view);
  useEffect(() => {
    void control.refresh();
    return control.dispose;
  }, [control, revision]);
  return (
    <section className="mt-4 border-t border-line pt-3" aria-label="提交历史">
      <div className="flex items-center gap-2">
        <h3 className="text-sm font-medium text-primary">提交历史</h3>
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
      <HistoryList view={view} control={control} />
      {shown.cards.map((card) => (
        <CommitFiles key={card.details.commit.sha} card={card} control={control} busy={view.busy} />
      ))}
      <DiffView pane={view.pane} accept={() => {}} />
    </section>
  );
}

function HistoryList({ view, control }: { view: HistoryView; control: Control }) {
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
