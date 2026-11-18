import type { GitCommitSummary, GitHistoryPage } from '@durio/protocol';
import type { GitHistoryRead, GitHistoryRequest, GitCommitDetails, GitCommitDiff } from '@durio/protocol';
import { comparedContents, type DiffPane } from './reviewView.ts';
import { shortSha } from './gitTreeView.ts';

export type HistoryView = {
  page: GitHistoryPage;
  busy: boolean;
  error?: string;
  details?: GitCommitDetails;
  pane?: DiffPane;
};

export function historyFlow(
  read: (request: GitHistoryRequest) => Promise<GitHistoryRead>,
  render: (view: HistoryView) => void,
) {
  let revision = Symbol();
  let view: HistoryView = emptyHistory();
  function emit(next: HistoryView) {
    view = next;
    render(view);
  }
  async function load(request: GitHistoryRequest, previous: Omit<HistoryView, 'busy'>) {
    const mine = (revision = Symbol());
    emit({ ...previous, busy: true });
    let next: HistoryView;
    try {
      const result = await read(request);
      if (result.kind !== request.kind) throw new Error('提交历史返回了错误的结果类型');
      next = historyResult(result, previous);
    } catch (error) {
      next = { ...emptyHistory(), error: String(error) };
    }
    if (mine === revision) emit(next);
  }
  async function refresh() {
    await load({ kind: 'page', cursor: null }, emptyHistory());
  }
  async function more() {
    if (view.busy || !view.page.next) return;
    await load({ kind: 'page', cursor: view.page.next }, view);
  }
  async function select(sha: string) {
    await load({ kind: 'commit', sha }, { page: view.page });
  }
  async function diff(sha: string, path: string) {
    await load({ kind: 'diff', sha, path }, { page: view.page, details: view.details });
  }
  function dispose() {
    revision = Symbol();
  }
  return { refresh, more, select, diff, dispose };
}

function historyResult(result: GitHistoryRead, previous: Omit<HistoryView, 'busy'>): HistoryView {
  switch (result.kind) {
    case 'page':
      return {
        ...previous,
        page: { commits: [...previous.page.commits, ...result.page.commits], next: result.page.next },
        busy: false,
      };
    case 'commit':
      return { ...previous, details: result.details, busy: false };
    case 'diff':
      return { ...previous, pane: commitDiffPane(result.diff), busy: false };
  }
}

export function emptyHistory(): HistoryView {
  return { page: { commits: [], next: null }, busy: false };
}

export function historyRows(page: GitHistoryPage) {
  return page.commits.map(historyRow);
}

export function historyWorkspaces(workspaceId: string | undefined, ready: boolean): string[] {
  return ready && workspaceId ? [workspaceId] : [];
}

function historyRow(commit: GitCommitSummary) {
  return {
    sha: commit.sha,
    shortSha: shortSha(commit.sha),
    title: commit.title,
    author: commit.author,
    time: commitTime(commit.time),
    badge: commit.merge ? '合并提交' : '',
  };
}

function commitTime(seconds: number): string {
  const date = new Date(seconds * 1000);
  return Number.isNaN(date.getTime())
    ? `${seconds}（Unix 秒，超出日期显示范围）`
    : date.toISOString().replace('T', ' ').replace('.000Z', ' UTC');
}

export function historyEmpty(page: GitHistoryPage): string {
  return page.commits.length === 0 ? '还没有提交' : '';
}

export function commitComparison(sha: string, parent: string | null): string {
  return parent
    ? `提交 ${shortSha(sha)} 对第一父提交 ${shortSha(parent)}`
    : `根提交 ${shortSha(sha)}（全新增，对空树）`;
}

export function commitDiffPane(diff: GitCommitDiff): DiffPane {
  return {
    title: diff.path,
    compared: commitComparison(diff.sha, diff.firstParent),
    ...comparedContents(diff.baseline, diff.current, ['第一父提交（根提交为空）', '该提交']),
    accept: undefined,
  };
}

export function historyPresentation(view: HistoryView) {
  return {
    loading: view.busy ? '正在读取提交历史…' : '',
    empty: view.busy || view.error ? '' : historyEmpty(view.page),
    more: Boolean(view.page.next),
    cards: view.details ? [historyCard(view.details)] : [],
  };
}

function historyCard(details: GitCommitDetails) {
  return {
    details,
    compared: commitComparison(details.commit.sha, details.firstParent),
    badge: historyRow(details.commit).badge,
    empty: details.files.length === 0 ? '此提交没有当前 Workspace 内的文件改动' : '',
  };
}
