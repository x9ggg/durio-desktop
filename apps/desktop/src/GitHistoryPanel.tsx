import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { GitCommitMark, GitHistoryRead } from '@durio/protocol';
import { DiffView } from './DiffView.tsx';
import { emptyHistory, historyFlow, historyPresentation, historyRows, type HistoryView } from './gitHistoryView.ts';
import { historyMark, jumpToToolCall, type ToolCallTarget } from './gitOperationLogView.ts';
import { GIT_STATUS_LABEL } from './gitTreeView.ts';
import { splitFilePath } from './reviewView.ts';
import { Button, CheckpointList, Icon, IconButton, Notice, Tag, type CheckpointItem } from './ui/index.ts';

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
    <section className="du-rpanel-section border-t border-line pt-3" aria-label="提交历史">
      <div className="du-nav-h du-nav-h-row">
        <span className="truncate">{scopeTitle ? `提交历史 · ${scopeTitle}` : '提交历史'}</span>
        <IconButton icon="refresh" size="sm" label="刷新提交历史" onClick={() => void control.refresh()} />
      </div>
      <p className="text-xs text-muted">
        当前 HEAD 可达的提交 · 只读 · 仅显示当前 Workspace 内主仓库文件（不含嵌套仓库）
      </p>
      {shown.loading && (
        <p role="status" className="text-xs text-muted">
          {shown.loading}
        </p>
      )}
      {view.error && (
        <Notice tone="err" className="du-rpanel-notice">
          {view.error}
        </Notice>
      )}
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
  const items: CheckpointItem[] = historyRows(view.page).map((row) => {
    const mark = historyMark(row.sha, marks);
    return {
      id: row.sha,
      kind: 'commit',
      label: row.title,
      meta: (
        <span className="flex flex-wrap items-center gap-1">
          <span className="font-mono">{row.shortSha}</span>
          <span>
            · {row.author} · {row.time}
          </span>
          {row.badge && (
            <Tag tone="outline" className="du-rp-tag-active">
              {row.badge}
            </Tag>
          )}
        </span>
      ),
      actions: (
        <>
          <Button size="sm" variant="ghost" disabled={view.busy} onClick={() => void control.select(row.sha)}>
            查看
          </Button>
          {mark && <ToolCallLink target={mark.jump} label={mark.label} />}
        </>
      ),
    };
  });

  return (
    <>
      {shown.empty && <p className="text-xs text-muted">{shown.empty}</p>}
      {items.length > 0 && <CheckpointList items={items} label="提交历史" />}
      {shown.more && (
        <Button size="sm" variant="ghost" disabled={view.busy} onClick={() => void control.more()}>
          加载更多提交
        </Button>
      )}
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
    <section className="du-rpanel-card text-xs" aria-label="提交文件">
      <h4 className="font-medium text-primary">{details.commit.title}</h4>
      <p className="text-muted">{card.compared}</p>
      {card.badge && (
        <Tag tone="outline" className="self-start du-rp-tag-active">
          {card.badge}
        </Tag>
      )}
      {card.empty && <p className="text-muted">{card.empty}</p>}
      <ul className="flex flex-col gap-1 min-w-0">
        {details.files.map((file) => {
          const { dir, name } = splitFilePath(file.path);
          return (
            <li key={file.path} className="du-change-row">
              <button
                type="button"
                disabled={busy}
                className="du-change"
                title={`${file.path}（查看 Diff）`}
                onClick={() => void control.diff(details.commit.sha, file.path)}
              >
                <Icon name="file" size={14} />
                <span className="du-change-p">
                  {dir && <span className="du-change-dir">{dir}</span>}
                  <span className="du-change-name">{name}</span>
                </span>
                <span className="du-change-n">{GIT_STATUS_LABEL[file.status]}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function ToolCallLink({ target, label }: { target?: ToolCallTarget; label: string }) {
  if (!target) return null;
  return (
    <Button size="sm" variant="ghost" onClick={() => jumpToToolCall(target)}>
      {label}
    </Button>
  );
}
