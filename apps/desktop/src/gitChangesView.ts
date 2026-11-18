import type { BatchReview, GitChange, GitPanelAction, GitRepository, GitTreeStatus, RunSummary } from '@durio/protocol';
import { GIT_STATUS_LABEL, gitHeadText, type GitTreeView } from './gitTreeView.ts';
import { GIT_COMPARISONS } from './gitDiffView.ts';
import { conflictRow, gitConflictSummary } from './gitConflictView.ts';
import type { TurnDraft } from './turnContextView.ts';
import type { Notice } from './workspaceView.ts';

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
  | { state: 'selected'; workspaceId: string; sessionId: string; runIds: string[] };

type SessionRun = Pick<RunSummary, 'id' | 'taskId' | 'sessionId' | 'workspaceId'>;

export function selectedReviewSession(
  runs: SessionRun[],
  workspaceId: string | undefined,
  taskId: string | null,
): ReviewSession {
  const selected = runs.find((run) => run.workspaceId === workspaceId && run.taskId === taskId);
  if (!selected) return { state: 'none', workspaceId };
  const runIds = runs
    .filter((run) => run.workspaceId === selected.workspaceId && run.sessionId === selected.sessionId)
    .map((run) => run.id);
  return { state: 'selected', workspaceId: selected.workspaceId, sessionId: selected.sessionId, runIds };
}

export function sessionBatches(
  batches: BatchReview[],
  workspaceId: string | undefined,
  session: ReviewSession,
): BatchReview[] {
  if (session.state === 'none' || session.workspaceId !== workspaceId) return [];
  return batches.filter((batch) => session.runIds.includes(batch.runId));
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
) {
  const status = scopedStatus(git, workspaceId);
  const view = gitChangesView(status, batches);
  return {
    ...view,
    scope: view.scopes.includes(scope) ? scope : view.scopes[0],
    git: view.scopes.includes('仓库未提交改动'),
    gitReady: status?.state === 'ready',
  };
}

function scopedStatus(git: GitTreeView, workspaceId: string | undefined): GitTreeStatus | undefined {
  if (!workspaceId) return { state: 'notRepository', nested: [] };
  return git.workspaceId === workspaceId ? git.status : undefined;
}

export function gitChangesView(status: GitTreeStatus | undefined, batches: BatchReview[]) {
  if (status?.state !== 'ready')
    return {
      scopes: status?.state === 'notRepository' ? ['本会话批次改动'] : ['本会话批次改动', '仓库未提交改动'],
      header: unavailableHeader(status),
      groups: [],
    };
  const { changes } = status;
  const pending = new Set(
    batches.flatMap((batch) => batch.files.filter((file) => file.review.state === 'pending').map((file) => file.path)),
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
  const header = [changesHeader(status.repository), summary, status.repository.writesUnavailable]
    .filter(Boolean)
    .join(' · ');
  return { scopes: ['本会话批次改动', '仓库未提交改动'], header, groups };
}

function unavailableHeader(status: GitTreeStatus | undefined): string {
  if (!status) return '正在读取 Git 状态…';
  return status.state === 'failed' ? `Git 读取失败：${status.detail}` : '';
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

/** 「让 durio 解决」把草稿填入当前会话输入框后的提示。 */
export const PREFILLED: Notice = { tone: 'ok', text: '已填入当前会话的输入框，可编辑后发送，或清空草稿取消。' };

/** 草稿变化后仍应显示的提示：预填的草稿已发送或清空，就不再提示「已填入」。 */
export function afterDraft(notice: Notice | undefined, draft: TurnDraft): Notice | undefined {
  const empty = draft.input === '' && draft.attachments.length === 0;
  return notice === PREFILLED && empty ? undefined : notice;
}
