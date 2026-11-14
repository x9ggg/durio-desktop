import type { BatchReview, FileDiff, GitComparison, GitDiff } from '@durio/protocol';
import { comparedContents, diffPane, type DiffPane } from './reviewView.ts';

export const GIT_COMPARISONS: Record<GitComparison, { label: string; sides: [string, string] }> = {
  indexToHead: { label: 'index 对 HEAD', sides: ['HEAD', 'index'] },
  worktreeToIndex: { label: '工作区对 index', sides: ['index', '工作区'] },
  worktreeToHead: { label: '工作区对 HEAD', sides: ['HEAD', '工作区'] },
};

export function gitDiffPane(diff: GitDiff): DiffPane {
  const comparison = GIT_COMPARISONS[diff.comparison];
  return {
    title: diff.path,
    compared: comparison.label,
    ...comparedContents(diff.baseline, diff.current, comparison.sides),
    accept: undefined,
  };
}

export function checkpointDiffPane(diff: FileDiff, checkpointId: string): DiffPane {
  return { ...diffPane(diff, checkpointId), compared: `代码检查点（${checkpointId}）→ 磁盘现在`, accept: undefined };
}

export type DiffChoice = GitComparison | 'batch' | 'checkpoint';
export type DiffOptionGroup = { label: string; options: Array<{ value: DiffChoice; label: string }> };

export function diffChoices(git: boolean, batch?: BatchReview): DiffOptionGroup[] {
  const groups: DiffOptionGroup[] = [];
  if (batch) groups.push({ label: '改动批次', options: [{ value: 'batch', label: `批次基线 · ${batch.baselineId}` }] });
  if (batch?.result)
    groups.push({
      label: '代码检查点',
      options: [{ value: 'checkpoint', label: `批次结果检查点 · ${batch.result.checkpointId}` }],
    });
  if (git)
    groups.push({
      label: 'Git',
      options: [
        { value: 'worktreeToHead', label: `HEAD · ${GIT_COMPARISONS.worktreeToHead.label}` },
        { value: 'worktreeToIndex', label: `index · ${GIT_COMPARISONS.worktreeToIndex.label}` },
        { value: 'indexToHead', label: `HEAD · ${GIT_COMPARISONS.indexToHead.label}（已暂存）` },
      ],
    });
  return groups;
}

export type ComparisonRequest =
  | { kind: 'git'; workspaceId: string; path: string; comparison: GitComparison }
  | { kind: 'batch' | 'checkpoint'; batchId: string; path: string; baselineId: string };

export type FileComparison = { workspaceId: string; path: string; batch?: BatchReview; choice: DiffChoice };

export function activeComparison(
  selection: FileComparison | undefined,
  workspaceId: string | undefined,
  batches?: BatchReview[],
) {
  if (selection?.workspaceId !== workspaceId) return undefined;
  const batch = selection?.batch;
  if (batch && batches && !batches.some((current) => current.batchId === batch.batchId)) return undefined;
  return selection;
}

export function fileComparison(
  workspaceId: string | undefined,
  path: string,
  choice: DiffChoice,
  batch?: BatchReview,
): FileComparison | undefined {
  return workspaceId ? { workspaceId, path, choice, batch } : undefined;
}

export function comparisonRequest(
  selection: FileComparison,
  choice: DiffChoice,
  gitReady = true,
): ComparisonRequest | undefined {
  if (choice === 'batch' || choice === 'checkpoint') {
    return savedComparison(selection, choice);
  }
  const { workspaceId, path } = selection;
  return gitReady ? { kind: 'git', workspaceId, path, comparison: choice } : undefined;
}

function savedComparison(selection: FileComparison, choice: 'batch' | 'checkpoint'): ComparisonRequest | undefined {
  const { path, batch } = selection;
  if (!batch) return undefined;
  const baselineId = choice === 'batch' ? batch.baselineId : batch.result?.checkpointId;
  return baselineId ? { kind: choice, batchId: batch.batchId, path, baselineId } : undefined;
}

export function selectedDiffPane(view: ComparisonView, request: ComparisonRequest | undefined) {
  return request ? view.pane : undefined;
}

export function chooseDiff(groups: DiffOptionGroup[], value: string, current: DiffChoice): DiffChoice {
  return groups.flatMap((group) => group.options).find((option) => option.value === value)?.value ?? current;
}

export type ComparisonView = { loading: boolean; pane?: DiffPane; error?: string };

export function followComparison(
  read: (request: ComparisonRequest) => Promise<DiffPane>,
  render: (view: ComparisonView) => void,
) {
  let revision = Symbol();
  function clear() {
    revision = Symbol();
    render({ loading: false });
  }
  async function open(request: ComparisonRequest | undefined) {
    if (!request) return clear();
    const mine = (revision = Symbol());
    render({ loading: true });
    let view: ComparisonView;
    try {
      view = { loading: false, pane: await read(request) };
    } catch (error) {
      view = { loading: false, error: String(error) };
    }
    if (mine === revision) render(view);
  }
  return { open, clear };
}
