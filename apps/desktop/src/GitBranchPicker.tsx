// BranchPicker（票 97）：本地与远端跟踪分支、创建分支；切换先过未保存门控，被 Git 拒绝时列出阻塞文件。
// 分组、标签、可用性与文案都来自 gitBranchView 的纯函数。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { GitBranches } from '@durio/protocol';
import {
  branchFlow,
  branchPickerView,
  createBranchAction,
  switchRefusalView,
  type BranchRead,
} from './gitBranchView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';
import { gitPanelNotice } from './gitPanelView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import { LITERAL } from './literalInput.ts';
import { SendGate, type Buffers } from './RunsPanel.tsx';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

export function GitBranchPicker({
  workspaceId,
  workspaceLabel,
  git,
  panel,
  buffers,
  goCommit,
  focusSeq = 0,
}: {
  workspaceId: string;
  workspaceLabel?: string;
  git: GitTreeView;
  panel: GitPanelControls;
  buffers: Buffers;
  goCommit: () => void;
  focusSeq?: number;
}) {
  const sectionRef = useRef<HTMLElement>(null);
  const handledFocusSeqRef = useRef(0);
  const read = useBranches(workspaceId, git.status, panel.state.working);
  const view = branchPickerView(read.branches, panel.state.working);
  const title = workspaceLabel ? `${workspaceLabel} · ${view.title}` : view.title;
  const choose = (choice: 'save' | 'diskOnly' | 'cancel') =>
    void buffers.editor.resolveSend(choice, (key) => buffers.binding.snapshot(key));

  useEffect(() => {
    if (!focusSeq || handledFocusSeqRef.current === focusSeq) return;
    handledFocusSeqRef.current = focusSeq;
    const section = sectionRef.current;
    if (!section) return;
    section.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    const firstControl = section.querySelector<HTMLElement>('button:not(:disabled), input:not(:disabled)');
    (firstControl ?? section).focus();
  }, [focusSeq]);

  return (
    <section
      ref={sectionRef}
      tabIndex={-1}
      className="mt-4 rounded-md border-t border-line pt-3 outline-none focus:ring-2 focus:ring-brand/40"
      aria-label="分支"
    >
      <h3 className="text-sm font-medium text-primary">分支 · {title}</h3>
      <p role="status" className="mt-1 text-xs text-muted empty:hidden">
        {view.reason}
      </p>
      <p role="status" className="mt-1 text-xs text-err empty:hidden">
        {read.error}
      </p>
      <pre role="status" className="mt-1 whitespace-pre-wrap break-all text-xs text-body empty:hidden">
        {gitPanelNotice(panel.state, 'branch')}
      </pre>
      <SendGate buffers={buffers} choose={choose} purpose="switch" />
      <SwitchRefusal panel={panel} goCommit={goCommit} />
      <ul className="mt-2 flex flex-col gap-1 text-xs">
        {view.rows.map((row) => (
          <li key={`${row.branch.kind}:${row.branch.name}`}>
            <button
              type="button"
              className={`${BUTTON} break-all text-left`}
              disabled={row.disabled}
              onClick={() => void panel.control.request(row.action)}
            >
              {row.label}
            </button>
          </li>
        ))}
      </ul>
      <CreateBranch panel={panel} disabled={view.disabled} label={view.createLabel} />
    </section>
  );
}

/** 当前 Workspace 的分支选择（`branchFlow`）；切换 Workspace 时 ReviewPanel 以 `key` 重新挂载，从空开始。 */
function useBranches(workspaceId: string, revision: unknown, working: boolean) {
  const [read, setRead] = useState<BranchRead>({});
  const control = useMemo(
    () => branchFlow(() => invoke<GitBranches>('git_branches', { workspaceId }), setRead),
    [workspaceId],
  );
  useEffect(() => {
    void control.refresh();
    return control.dispose;
  }, [control, revision, working]);
  return read;
}

function CreateBranch({ panel, disabled, label }: { panel: GitPanelControls; disabled: boolean; label: string }) {
  const [name, setName] = useState('');
  const create = createBranchAction(name);
  return (
    <form
      className="mt-2 flex gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        void panel.control.request(create).then(() => setName(''));
      }}
    >
      <input
        {...LITERAL}
        value={name}
        onChange={(e) => setName(e.target.value)}
        aria-label="新分支名"
        placeholder="新分支名"
        className="min-w-0 flex-1 rounded-md border border-line bg-base px-2 py-1 font-mono text-xs"
      />
      <button type="submit" className={BUTTON} disabled={disabled || !create}>
        {label}
      </button>
    </form>
  );
}

function SwitchRefusal({ panel, goCommit }: { panel: GitPanelControls; goCommit: () => void }) {
  const view = switchRefusalView(panel.state);
  if (view.hidden) return null;
  const [cancel, commit] = view.actions;
  return (
    <div role="alertdialog" aria-label="切换被拒绝" className="mt-2 flex flex-col gap-2 rounded-md bg-subtle px-3 py-2">
      <p className="text-sm text-primary">{view.text}</p>
      <ul className="font-mono text-xs">
        {view.files.map((file) => (
          <li key={file} className="break-all">
            {file}
          </li>
        ))}
      </ul>
      <div className="flex justify-end gap-2">
        <button type="button" className={BUTTON} onClick={panel.control.cancel}>
          {cancel}
        </button>
        <button
          type="button"
          className={BUTTON}
          onClick={() => {
            panel.control.cancel();
            goCommit();
          }}
        >
          {commit}
        </button>
      </div>
    </div>
  );
}
