import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AcceptChanges, FileDiff, GitDiff, GitTreeStatus } from '@durio/protocol';
import { useMonacoContainerLayout, useMonacoThemeSync } from './editor/monacoHost.ts';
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
import { useTheme } from './theme/index.ts';
import { Button } from './ui/index.ts';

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
  return (
    <div className="mt-3 rounded-md border border-line bg-raised p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <label className="flex items-center gap-2 text-body">
          比较基线
          <select
            value={choice}
            onChange={(event) => select(event.target.value)}
            className="rounded border border-line bg-base px-2 py-1 text-primary"
          >
            {choices.map((group) => (
              <Options key={group.label} group={group} />
            ))}
          </select>
        </label>
        <Button size="sm" variant="ghost" icon="x" onClick={props.close}>
          关闭 Diff
        </Button>
      </div>
      <p role="status" hidden={!view.loading} className="mt-2 text-muted">
        正在读取比较内容…
      </p>
      <p role="status" className="mt-2 text-err empty:hidden">
        {selectedDiffError(view, request, choice, status)}
      </p>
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
    <div className="mt-3 flex flex-col gap-2 text-xs">
      <p className="font-mono font-medium break-all text-primary">{pane.title}</p>
      <p className="text-body">{pane.compared}</p>
      <ul className="font-mono break-all text-muted">
        {pane.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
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
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" disabled={view === NO_DIFF} onClick={view.previous}>
          上一处
        </Button>
        <Button size="sm" disabled={view === NO_DIFF} onClick={view.next}>
          下一处
        </Button>
        <span className="flex-1" />
        {pane.accept && (
          <Button size="sm" variant="primary" onClick={() => props.accept(pane.accept!)}>
            接受此文件（磁盘现在的版本）
          </Button>
        )}
      </div>
      <div
        ref={container}
        data-shown={view !== NO_DIFF}
        className="h-72 overflow-hidden rounded-md border border-line data-[shown=false]:hidden"
      />
    </>
  );
}
