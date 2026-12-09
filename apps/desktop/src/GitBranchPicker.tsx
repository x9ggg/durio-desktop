// BranchPicker（票 97／184）：本地与远端跟踪分支、创建分支；切换先过未保存门控，被 Git 拒绝时列出阻塞文件。
// 分组、标签、可用性与文案都来自 gitBranchView 的纯函数；设计系统 Popover（.du-pop.du-bp）承载列表与搜索。
import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { GitBranches } from '@durio/protocol';
import {
  branchFlow,
  branchPickerView,
  createBranchAction,
  switchRefusalView,
  type BranchRead,
} from './gitBranchView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';
import { gitPanelNotice, gitPanelSucceeded } from './gitPanelView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import { LITERAL } from './literalInput.ts';
import { filterBranchRows } from './rightPanel/rightPanelModel.ts';
import { SendGate, type Buffers } from './RunsPanel.tsx';
import { Button, cx, Icon, Notice, Popover, SearchField } from './ui/index.ts';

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
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const sectionRef = useRef<HTMLElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const handledFocusSeqRef = useRef(0);
  const read = useBranches(workspaceId, git.status, panel.state.working);
  const view = branchPickerView(read.branches, panel.state.working);
  const title = workspaceLabel ? `${workspaceLabel} · ${view.title}` : view.title;
  const filteredRows = useMemo(() => filterBranchRows(view.rows, query), [view.rows, query]);
  const closePopover = useCallback(() => setOpen(false), []);
  const choose = (choice: 'save' | 'diskOnly' | 'cancel') =>
    void buffers.editor.resolveSend(choice, (key) => buffers.binding.snapshot(key));

  useEffect(() => {
    if (!focusSeq || handledFocusSeqRef.current === focusSeq) return;
    handledFocusSeqRef.current = focusSeq;
    setOpen(true);
    const section = sectionRef.current;
    if (!section) return;
    section.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    triggerRef.current?.focus();
  }, [focusSeq]);

  const branchNotice = gitPanelNotice(panel.state, 'branch');

  return (
    <section
      ref={sectionRef}
      tabIndex={-1}
      className="du-rpanel-section border-t border-line pt-3 outline-none focus:ring-2 focus:ring-brand/40"
      aria-label="分支"
    >
      <div className="du-bp-wrap">
        <button
          ref={triggerRef}
          type="button"
          className="du-chip w-full justify-between"
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => setOpen((v) => !v)}
        >
          <span className="flex items-center gap-1.5 min-w-0">
            <Icon name="branch" size={14} />
            <span className="du-chip-l">分支</span>
            <span className="du-chip-v truncate font-mono">{title}</span>
          </span>
          <Icon name="chevron-down" size={14} />
        </button>

        <Popover open={open} onClose={closePopover} label="切换分支" anchorRef={triggerRef} className="du-bp">
          <div className="du-pop-search">
            <SearchField value={query} onChange={setQuery} placeholder="搜索分支…" label="搜索分支" />
          </div>
          {read.error && (
            <div className="px-2 pt-2">
              <Notice tone="err" className="du-rpanel-notice">
                {read.error}
              </Notice>
            </div>
          )}
          {view.reason && (
            <div className="px-2 pt-2">
              <Notice tone="warn" className="du-rpanel-notice">
                {view.reason}
              </Notice>
            </div>
          )}
          <div className="du-pop-b">
            {filteredRows.length === 0 ? (
              <p className="px-2 py-2 text-xs text-muted">没有匹配的分支</p>
            ) : (
              filteredRows.map((row) => {
                const meta = row.branch.occupiedAt
                  ? `已占用：${row.branch.occupiedAt}`
                  : row.branch.unavailable
                    ? row.branch.unavailable
                    : row.branch.kind === 'remote'
                      ? '远端'
                      : '';
                return (
                  <button
                    key={`${row.branch.kind}:${row.branch.name}`}
                    type="button"
                    disabled={row.disabled}
                    className={cx('du-mp-row', row.branch.current && 'du-mp-on')}
                    onClick={() => {
                      closePopover();
                      void panel.control.request(row.action);
                    }}
                  >
                    <Icon name="branch" size={14} />
                    <span className="du-mp-n font-mono truncate">{row.branch.name}</span>
                    {meta && (
                      <span className="du-mp-m truncate" title={meta}>
                        {meta}
                      </span>
                    )}
                    <span className="du-mp-ck">{row.branch.current && <Icon name="check" size={14} />}</span>
                  </button>
                );
              })
            )}
          </div>
          <div className="du-pop-sec">
            <CreateBranch panel={panel} disabled={view.disabled} label={view.createLabel} onCreated={closePopover} />
          </div>
          {branchNotice && (
            <div className="px-2 pb-2">
              <Notice tone="info" className="du-rpanel-notice">
                <pre className="whitespace-pre-wrap break-all font-sans text-xs">{branchNotice}</pre>
              </Notice>
            </div>
          )}
        </Popover>
      </div>

      {!open && read.error && (
        <Notice tone="err" className="du-rpanel-notice">
          {read.error}
        </Notice>
      )}
      {!open && branchNotice && (
        <Notice tone="info" className="du-rpanel-notice">
          <pre className="whitespace-pre-wrap break-all font-sans text-xs">{branchNotice}</pre>
        </Notice>
      )}
      <SendGate buffers={buffers} choose={choose} purpose="switch" />
      <SwitchRefusal panel={panel} goCommit={goCommit} />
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

function CreateBranch({
  panel,
  disabled,
  label,
  onCreated,
}: {
  panel: GitPanelControls;
  disabled: boolean;
  label: string;
  onCreated: () => void;
}) {
  const [name, setName] = useState('');
  const create = createBranchAction(name);
  return (
    <form
      className="du-bp-create"
      onSubmit={(e) => {
        e.preventDefault();
        if (!create) return;
        void panel.control.request(create).then((record) => {
          if (!gitPanelSucceeded(record?.result?.execution)) return;
          setName('');
          onCreated();
        });
      }}
    >
      <div className="du-field-box flex-1 min-w-0">
        <input
          {...LITERAL}
          value={name}
          onChange={(e) => setName(e.target.value)}
          aria-label="新分支名"
          placeholder="新分支名"
          className="du-field-mono"
        />
      </div>
      <Button type="submit" size="sm" variant="primary" disabled={disabled || !create}>
        {label}
      </Button>
    </form>
  );
}

function SwitchRefusal({ panel, goCommit }: { panel: GitPanelControls; goCommit: () => void }) {
  const view = switchRefusalView(panel.state);
  if (view.hidden) return null;
  const [cancel, commit] = view.actions;
  return (
    <Notice tone="warn" title="切换被拒绝" className="du-rpanel-notice">
      <p>{view.text}</p>
      <ul className="mt-1 font-mono text-xs">
        {view.files.map((file) => (
          <li key={file} className="break-all">
            {file}
          </li>
        ))}
      </ul>
      <div className="du-notice-actions">
        <Button size="sm" variant="ghost" onClick={panel.control.cancel}>
          {cancel}
        </Button>
        <Button
          size="sm"
          variant="primary"
          onClick={() => {
            panel.control.cancel();
            goCommit();
          }}
        >
          {commit}
        </Button>
      </div>
    </Notice>
  );
}
