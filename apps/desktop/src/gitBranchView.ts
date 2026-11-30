import type { GitBranch, GitBranches, GitPanelAction } from '@durio/protocol';
import type { GitPanelState } from './gitPanelView.ts';
import { gitHeadText } from './gitTreeView.ts';

const LOADING = { title: '分支读取中…', createLabel: '创建分支', disabled: true, reason: '', rows: [] };

/** 分支选择未成功读取前不显示旧的选择；切换不可用时说明原因，全部行与创建一起禁用。 */
export function branchPickerView(branches: GitBranches | undefined, working = false) {
  if (!branches) return LOADING;
  const { head, unavailable } = branches;
  const disabled = working || unavailable !== null;
  return {
    title: gitHeadText(head),
    createLabel: head.kind === 'detached' ? '从这里创建分支' : '创建分支',
    disabled,
    reason: unavailable ?? '',
    rows: branches.branches.map((branch) => branchRow(branch, disabled)),
  };
}

function branchRow(branch: GitBranch, disabled: boolean) {
  const action: GitPanelAction =
    branch.kind === 'local'
      ? { kind: 'switchBranch', name: branch.name }
      : { kind: 'trackBranch', remote: branch.name };
  return {
    branch,
    action,
    label: `${branch.name}${branchSuffix(branch)}`,
    disabled: disabled || branch.unavailable !== null,
  };
}

/** 行能否选由宿主给出（`unavailable`）；当前分支与被占用的 worktree 用各自的短说明，其余不可选的行给出宿主原因。 */
function branchSuffix(branch: GitBranch): string {
  if (branch.current) return ' · 当前分支';
  if (branch.occupiedAt !== null) return ` · 已在其他 worktree 打开：${branch.occupiedAt}`;
  if (branch.unavailable !== null) return ` · ${branch.unavailable}`;
  return branch.kind === 'remote' ? ' · 远端跟踪分支' : '';
}

export function createBranchAction(name: string): GitPanelAction | undefined {
  const trimmed = name.trim();
  return trimmed ? { kind: 'createBranch', name: trimmed } : undefined;
}

/** Git 拒绝切换后：列出会被覆盖的未提交文件，只提供「取消」与「先去提交」。 */
export function switchRefusalView(state: GitPanelState) {
  const files = state.blocked ?? [];
  return {
    hidden: files.length === 0,
    files,
    actions: ['取消', '先去提交'],
    text: '切换会覆盖这些未提交的文件，Git 已拒绝切换；工作区与暂存区未改动。',
  };
}

export type BranchRead = { branches?: GitBranches; error?: string };

/**
 * 当前 Workspace 的分支读取；仓库状态或面板操作变化后重读，读取期间保留已显示的分支，新结果到达后替换；
 * 读取失败时显示原因，不保留旧的选择。
 */
export function branchFlow(read: () => Promise<GitBranches>, render: (read: BranchRead) => void) {
  let latest = latestOnly(render);
  function refresh() {
    latest.cancel();
    const mine = latestOnly(render);
    latest = mine;
    return read().then(
      (branches) => mine.show({ branches }),
      (e) => mine.show({ error: `分支读取失败：${String(e)}` }),
    );
  }
  return { refresh, dispose: () => latest.cancel() };
}

/** 只采用仍有效的读取结果：Workspace 或仓库状态变化后，迟到的旧分支列表被丢弃。 */
export function latestOnly<T>(show: (value: T) => void) {
  let live = true;
  return {
    show: (value: T) => {
      if (live) show(value);
    },
    cancel: () => {
      live = false;
    },
  };
}
