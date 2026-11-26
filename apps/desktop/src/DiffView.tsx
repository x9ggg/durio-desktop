import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AcceptChanges, FileDiff, GitDiff, GitTreeStatus } from '@durio/protocol';
import { mountInlineDiff, NO_DIFF, type InlineDiff } from './reviewDiff.ts';
import { diffPane, type DiffPane } from './reviewView.ts';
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

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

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
  accept: (request: AcceptChanges) => void;
  close: () => void;
}) {
  const { selection, gitReady, status } = props;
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
  return (
    <div className="mt-3 rounded-md border border-line p-3 text-xs">
      <label className="flex items-center gap-2 text-body">
        比较基线
        <select
          value={choice}
          onChange={(event) => select(event.target.value)}
          className="rounded border border-line bg-base px-2 py-1"
        >
          {choices.map((group) => (
            <Options key={group.label} group={group} />
          ))}
        </select>
      </label>
      <p role="status" hidden={!view.loading} className="mt-2 text-muted">
        正在读取比较内容…
      </p>
      <p role="status" className="mt-2 text-err empty:hidden">
        {selectedDiffError(view, request, choice, status)}
      </p>
      <DiffView pane={selectedDiffPane(view, request)} accept={props.accept} />
      <button type="button" onClick={props.close} className={`${BUTTON} mt-2`}>
        关闭 Diff
      </button>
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

export function DiffView(props: { pane: DiffPane | undefined; accept: (request: AcceptChanges) => void }) {
  const { pane } = props;
  if (!pane) return null;
  return (
    <div className="mt-3 flex flex-col gap-2 text-xs">
      <p className="font-mono font-medium break-all text-primary">{pane.title}</p>
      <p className="text-body">{pane.compared}</p>
      <ul className="font-mono break-all text-muted">
        {pane.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      <InlineDiffView pane={pane} accept={props.accept} />
    </div>
  );
}

function InlineDiffView(props: { pane: DiffPane; accept: (request: AcceptChanges) => void }) {
  const { pane } = props;
  const container = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<InlineDiff>(NO_DIFF);
  useEffect(() => {
    const mounted = mountInlineDiff(container.current!, pane);
    setView(mounted);
    return mounted.dispose;
  }, [pane]);
  return (
    <>
      <div className="flex gap-2">
        <button type="button" disabled={view === NO_DIFF} onClick={view.previous} className={BUTTON}>
          上一处
        </button>
        <button type="button" disabled={view === NO_DIFF} onClick={view.next} className={BUTTON}>
          下一处
        </button>
        <span className="flex-1" />
        <button
          type="button"
          hidden={!pane.accept}
          disabled={!pane.accept}
          onClick={() => props.accept(pane.accept!)}
          className={BUTTON}
        >
          接受此文件（磁盘现在的版本）
        </button>
      </div>
      <div ref={container} data-shown={view !== NO_DIFF} className="h-72 data-[shown=false]:hidden" />
    </>
  );
}
