import type { BatchReview, GitChange, GitPanelAction, GitRepository, GitTreeStatus, RunSummary } from '@durio/protocol';
import { GIT_STATUS_LABEL, gitHeadText, type GitTreeView } from './gitTreeView.ts';
import { GIT_COMPARISONS } from './gitDiffView.ts';
import { conflictRow, gitConflictSummary } from './gitConflictView.ts';
import type { TurnDraft } from './turnContextView.ts';

export type GitChangeRow = {
  path: string;
  status: string;
  badges: string[];
  /** 合并冲突行：「标记为已解决」及仍待审阅时的提示（不阻塞）。 */
  resolve?: { action: GitPanelAction; hint: string };
};
export type GitChangeGroup = {
  label: string;
  comparison: 'indexToHead' | 'worktreeToIndex' | null;
  compared: string;
  rows: GitChangeRow[];
  resolve?: TurnDraft;
};

export type ReviewSession =
  | { state: 'none'; workspaceId?: string }
  | { state: 'selected'; workspaceId: string; sessionId: string; runs: Pick<RunSummary, 'id' | 'turnSeq'>[] };

type SessionRun = Pick<RunSummary, 'id' | 'taskId' | 'sessionId' | 'workspaceId' | 'turnSeq'>;

/** 本会话的批次，带上所属 Run 在 Run 列表里的轮次（若可得）：seq 只在 Run 内编号（票 109／147）。 */
export type SessionBatch = BatchReview & Partial<Pick<RunSummary, 'turnSeq'>>;

export function selectedReviewSession(
  runs: SessionRun[],
  workspaceId: string | undefined,
  taskId: string | null,
  projectWorkspaceIds?: ReadonlySet<string>,
): ReviewSession {
  const matchesScope = (run: SessionRun) =>
    projectWorkspaceIds && projectWorkspaceIds.size > 0
      ? projectWorkspaceIds.has(run.workspaceId)
      : run.workspaceId === workspaceId;
  const selected = runs.find((run) => matchesScope(run) && run.taskId === taskId);
  if (!selected) return { state: 'none', workspaceId };
  const sessionRuns = runs
    .filter((run) => matchesScope(run) && run.sessionId === selected.sessionId)
    .map(({ id, turnSeq }) => ({ id, turnSeq }));
  return { state: 'selected', workspaceId: selected.workspaceId, sessionId: selected.sessionId, runs: sessionRuns };
}

export function sessionBatches(
  batches: BatchReview[],
  workspaceId: string | undefined,
  session: ReviewSession,
): SessionBatch[] {
  if (session.state === 'none' || session.workspaceId !== workspaceId) return [];
  return batches.flatMap((batch) => {
    const run = session.runs.find((run) => run.id === batch.runId);
    return run ? [{ ...batch, turnSeq: run.turnSeq }] : [];
  });
}

/** 宿主按 Session 聚合返回的跨 Workspace 批次（票 147）：尽量关联轮次号，但不丢弃同项目兄弟 Workspace 的批次。 */
export function projectSessionBatches(hostBatches: BatchReview[], session: ReviewSession): SessionBatch[] {
  if (session.state === 'none') return [];
  const turnByRun = new Map(session.runs.map((run) => [run.id, run.turnSeq]));
  return hostBatches.map((batch) => {
    const turnSeq = turnByRun.get(batch.runId);
    return turnSeq === undefined ? batch : { ...batch, turnSeq };
  });
}

export function sessionEmptyLine(session: ReviewSession, batches: BatchReview[]): string {
  if (session.state === 'none') return '请选择一个 Run，或发送新任务，查看本会话批次改动。';
  return batches.length === 0 ? '本会话还没有可审阅的 Change Batch。' : '';
}

export function reviewSessionKey(session: ReviewSession): string | undefined {
  return session.state === 'selected' ? session.sessionId : undefined;
}

export function changesPresentation(
  git: GitTreeView,
  workspaceId: string | undefined,
  batches: BatchReview[],
  scope: string,
  workspaceLabel?: string,
) {
  const status = scopedStatus(git, workspaceId);
  const view = gitChangesView(status, batches, { workspaceId, workspaceLabel });
  return {
    ...view,
    scope: view.scopes.includes(scope) ? scope : view.scopes[0],
    git: view.scopes.includes('仓库未提交改动'),
    gitReady: status?.state === 'ready',
    branchLabel: status?.state === 'ready' ? gitHeadText(status.repository.head) : undefined,
    status,
  };
}

function scopedStatus(git: GitTreeView, workspaceId: string | undefined): GitTreeStatus | undefined {
  if (!workspaceId) return { state: 'notRepository', nested: [] };
  return git.workspaceId === workspaceId ? git.status : undefined;
}

export function gitChangesView(
  status: GitTreeStatus | undefined,
  batches: BatchReview[],
  options?: { workspaceId?: string; workspaceLabel?: string },
) {
  if (status?.state !== 'ready')
    return {
      scopes: status?.state === 'notRepository' ? ['本会话批次改动'] : ['本会话批次改动', '仓库未提交改动'],
      header: unavailableHeader(status, options?.workspaceLabel),
      groups: [],
    };
  const { changes } = status;
  const scopedBatches = options?.workspaceId
    ? batches.filter((batch) => !batch.workspaceId || batch.workspaceId === options.workspaceId)
    : batches;
  const pending = new Set(
    scopedBatches.flatMap((batch) =>
      batch.files.filter((file) => file.review.state === 'pending').map((file) => file.path),
    ),
  );
  const rows = (changes: GitChange[]) => changes.map((change) => row(change, pending));
  const groups: GitChangeGroup[] = [
    {
      label: '已暂存',
      comparison: 'indexToHead',
      compared: GIT_COMPARISONS.indexToHead.label,
      rows: rows(changes.staged),
    },
    {
      label: '未暂存',
      comparison: 'worktreeToIndex',
      compared: GIT_COMPARISONS.worktreeToIndex.label,
      rows: rows(changes.unstaged),
    },
    {
      label: '未跟踪',
      comparison: 'worktreeToIndex',
      compared: GIT_COMPARISONS.worktreeToIndex.label,
      rows: rows(changes.untracked),
    },
  ];
  if (changes.conflicts.length)
    groups.unshift({
      label: '合并冲突',
      comparison: null,
      compared: '未合并条目；无冲突标记的文件需在终端或由 Agent 处理。',
      rows: changes.conflicts.map((conflict) => conflictRow(conflict, pending, status.repository.writesUnavailable)),
      resolve: {
        input: '请解决附件所列的合并冲突，只修改工作文件，结果交给我审阅。不要暂存、继续、提交或中止 Git 操作。',
        attachments: [{ kind: 'gitConflicts' }],
      },
    });
  const summary = gitConflictSummary(status.repository.operation, changes.conflicts.length);
  const header = [
    options?.workspaceLabel,
    changesHeader(status.repository),
    summary,
    status.repository.writesUnavailable,
  ]
    .filter(Boolean)
    .join(' · ');
  return { scopes: ['本会话批次改动', '仓库未提交改动'], header, groups };
}

function unavailableHeader(status: GitTreeStatus | undefined, workspaceLabel?: string): string {
  if (!status) return workspaceLabel ? `${workspaceLabel} · 正在读取 Git 状态…` : '正在读取 Git 状态…';
  if (status.state === 'failed')
    return workspaceLabel ? `${workspaceLabel} · Git 读取失败：${status.detail}` : `Git 读取失败：${status.detail}`;
  return workspaceLabel ? `${workspaceLabel} · 不是 git 仓库` : '';
}

function row(change: GitChange, pending: Set<string>): GitChangeRow {
  const badges = change.partiallyStaged ? ['部分暂存'] : [];
  if (pending.has(change.path)) badges.push('待审阅');
  return {
    path: change.path,
    status: GIT_STATUS_LABEL[change.status],
    badges,
  };
}

function changesHeader(repository: GitRepository): string {
  const { head, upstream } = repository;
  const name = gitHeadText(head);
  return upstream
    ? `${name} · ${upstream.name} · 领先 ${upstream.ahead}／落后 ${upstream.behind}（相对上次获取）`
    : name;
}
