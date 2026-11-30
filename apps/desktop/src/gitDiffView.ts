import type { BatchReview, FileDiff, GitComparison, GitDiff, GitTreeStatus } from '@durio/protocol';
import { gitHeader } from './gitTreeView.ts';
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

// 这个比较是否读 Git，只在这里判定：comparisonRequest 与 selectedDiffError 共用。
function isGitComparison(choice: DiffChoice): choice is GitComparison {
  return choice in GIT_COMPARISONS;
}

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
  if (!isGitComparison(choice)) {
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

/** diff 区的原因：读取失败的原因；Git 比较因 Git 读取失败而没有读取时，说明这次失败，与状态头同一文字（票 113）。 */
export function selectedDiffError(
  view: ComparisonView,
  request: ComparisonRequest | undefined,
  choice: DiffChoice,
  status: GitTreeStatus | undefined,
) {
  if (request) return view.error;
  return isGitComparison(choice) && status?.state === 'failed' ? gitHeader(status).text : undefined;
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
  let opened: string | undefined;
  let shown: ComparisonView = { loading: false };
  function show(view: ComparisonView) {
    shown = view;
    render(view);
  }
  function clear() {
    revision = Symbol();
    opened = undefined;
    show({ loading: false });
  }
  // 再次打开同一比较是仓库状态变化后的重读（票 113）：读取期间保留当前内容；内容没变时保留原对象，Inline Diff 不重新挂载。
  async function open(request: ComparisonRequest | undefined) {
    if (!request) return clear();
    const mine = Symbol();
    revision = mine;
    const key = JSON.stringify(request);
    if (key !== opened) show({ loading: true });
    opened = key;
    let view: ComparisonView;
    try {
      const pane = await read(request);
      view = { loading: false, pane: JSON.stringify(pane) === JSON.stringify(shown.pane) ? shown.pane : pane };
    } catch (error) {
      view = { loading: false, error: String(error) };
    }
    if (mine === revision) show(view);
  }
  return { open, clear };
}
