import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AcceptChanges, FileDiff, GitDiff, GitTreeStatus } from '@durio/protocol';
import { useMonacoContainerLayout, useMonacoThemeSync } from './editor/monacoHost.ts';
import {
  checkpointDiffPane,
  chooseDiff,
  comparisonRequest,
  diffChoices,
  followComparison,
  gitDiffPane,
  selectedDiffError,
  selectedDiffPane,
  type ComparisonRequest,
  type ComparisonView,
  type DiffOptionGroup,
  type FileComparison,
} from './gitDiffView.ts';
import { mountInlineDiff, NO_DIFF, type InlineDiff } from './reviewDiff.ts';
import { diffPane, type DiffPane } from './reviewView.ts';
import { useTheme } from './theme/index.ts';
import { Button, Icon, IconButton, Notice } from './ui/index.ts';

async function readComparison(request: ComparisonRequest): Promise<DiffPane> {
  if (request.kind === 'git') return gitDiffPane(await invoke<GitDiff>('git_diff', request));
  return readSavedComparison(request);
}

async function readSavedComparison(request: Extract<ComparisonRequest, { batchId: string }>): Promise<DiffPane> {
  const command = { batch: 'review_diff', checkpoint: 'review_checkpoint_diff' }[request.kind];
  const diff = await invoke<FileDiff>(command, { batchId: request.batchId, path: request.path });
  return { batch: diffPane, checkpoint: checkpointDiffPane }[request.kind](diff, request.baselineId);
}

export function ComparisonPanel(props: {
  selection: FileComparison;
  git: boolean;
  gitReady: boolean;
  status: GitTreeStatus | undefined;
  visible?: boolean;
  accept: (request: AcceptChanges) => void;
  close: () => void;
}) {
  const { selection, gitReady, status, visible = true } = props;
  const [choice, setChoice] = useState(selection.choice);
  const [view, setView] = useState<ComparisonView>({ loading: false });
  const control = useMemo(() => followComparison(readComparison, setView), []);
  const choices = diffChoices(props.git, selection.batch);
  // 每个新读到的 Git 状态都重新打开这个比较（票 113）：提交、暂存、切换分支、合并开始或中止之后显示新的内容。
  const request = useMemo(() => comparisonRequest(selection, choice, gitReady), [selection, choice, gitReady, status]);
  useEffect(() => control.clear, [control]);
  useEffect(() => void control.open(request), [request, control]);
  const select = (value: string) => {
    control.clear();
    setChoice(chooseDiff(choices, value, choice));
  };
  const error = selectedDiffError(view, request, choice, status);
  return (
    <div className="du-dv">
      <div className="du-dv-h">
        <label className="flex items-center gap-2 min-w-0 text-xs text-muted">
          <span className="shrink-0">比较基线</span>
          <span className="du-select min-w-0">
            <select aria-label="比较基线" value={choice} onChange={(event) => select(event.target.value)}>
              {choices.map((group) => (
                <Options key={group.label} group={group} />
              ))}
            </select>
            <Icon name="chevron-down" size={14} className="du-select-ic" />
          </span>
        </label>
        <IconButton icon="x" size="sm" label="关闭 Diff" onClick={props.close} />
      </div>
      {view.loading && (
        <p role="status" className="text-xs text-muted">
          正在读取比较内容…
        </p>
      )}
      {error && (
        <Notice tone="err" className="du-rpanel-notice">
          {error}
        </Notice>
      )}
      <DiffView pane={selectedDiffPane(view, request)} visible={visible} accept={props.accept} />
    </div>
  );
}

function Options({ group }: { group: DiffOptionGroup }) {
  return (
    <optgroup label={group.label}>
      {group.options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </optgroup>
  );
}

export function DiffView(props: {
  pane: DiffPane | undefined;
  visible?: boolean;
  accept: (request: AcceptChanges) => void;
}) {
  const { pane, visible = true } = props;
  if (!pane) return null;
  return (
    <div className="flex flex-col gap-2 min-w-0 text-xs">
      <div className="min-w-0">
        <p className="font-mono font-medium break-all text-primary">{pane.title}</p>
        <p className="text-muted">{pane.compared}</p>
      </div>
      {pane.notes.length > 0 && (
        <ul className="font-mono break-all text-muted">
          {pane.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
      <InlineDiffView pane={pane} visible={visible} accept={props.accept} />
    </div>
  );
}

function InlineDiffView(props: { pane: DiffPane; visible: boolean; accept: (request: AcceptChanges) => void }) {
  const { pane, visible } = props;
  const theme = useTheme();
  useMonacoThemeSync(theme.effective);

  const container = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<InlineDiff>(NO_DIFF);
  useEffect(() => {
    const mounted = mountInlineDiff(container.current!, pane);
    setView(mounted);
    return mounted.dispose;
  }, [pane]);
  useMonacoContainerLayout(container, visible && view !== NO_DIFF);

  return (
    <>
      <div className="du-dv-bar">
        <Button size="sm" variant="ghost" disabled={view === NO_DIFF} onClick={view.previous}>
          上一处
        </Button>
        <Button size="sm" variant="ghost" disabled={view === NO_DIFF} onClick={view.next}>
          下一处
        </Button>
        <span className="flex-1" />
        {pane.accept && (
          <Button size="sm" variant="primary" onClick={() => props.accept(pane.accept!)}>
            接受此文件
          </Button>
        )}
      </div>
      <div ref={container} data-shown={view !== NO_DIFF} className="du-dv-body" />
    </>
  );
}
