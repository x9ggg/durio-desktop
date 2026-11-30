import type { FileWatchEvent, GitCapture, GitFileStatus, GitHead, GitTreeStatus } from '@durio/protocol';
import type { Row } from './fileTreeView.ts';
import { gitConflictSummary } from './gitConflictView.ts';
import { WATCH_COALESCE_MS } from './watchCoalesce.ts';

export function gitHeader(status: GitTreeStatus | undefined): { text: string; root?: string } {
  if (!status) return { text: '正在读取 Git 状态…' };
  if (status.state === 'failed') return { text: `Git 读取失败：${status.detail}` };
  if (status.state === 'notRepository') return { text: '不是 git 仓库' };
  const { repository } = status;
  const summary = gitConflictSummary(repository.operation, status.changes.conflicts.length);
  const name = [gitHeadText(repository.head), summary].filter(Boolean).join(' · ');
  const text = repository.linkedWorktree ? `${name} · linked worktree` : name;
  return repository.rootAboveWorkspace
    ? { text: `${text} · 仓库根在上级：${repository.root}`, root: repository.root }
    : { text };
}

/** 当前位置的唯一写法：分支名，或票 41 Q2 的「游离 HEAD @短 SHA」。 */
export function gitHeadText(head: GitHead): string {
  return head.kind === 'branch' ? head.name : detachedHeadText(head.sha);
}

export function detachedHeadText(sha: string): string {
  return `游离 HEAD @${shortSha(sha)}`;
}

/** 界面上短 SHA 的唯一长度（票 91 自主裁定：沿文件树的 8 位）；协议与核心库保存完整值。 */
export function shortSha(sha: string): string {
  return sha.slice(0, 8);
}

/** 捕获位置（批次捕获、面板操作前后）的唯一写法，与状态头同一格式：「分支 @短 SHA」「游离 HEAD @短 SHA」。 */
export function gitCaptureText(capture: GitCapture | null): string {
  if (!capture) return '不是 Git 仓库';
  if (capture.head === null) return `${capture.branch}（尚无提交）`;
  // 游离 HEAD 总有提交（GitCapture 的约定）；分支为空即游离。
  return capture.branch === null ? detachedHeadText(capture.head) : `${capture.branch} @${shortSha(capture.head)}`;
}

export const GIT_STATUS_LABEL: Record<GitFileStatus, string> = {
  modified: 'M',
  added: 'A',
  untracked: 'U',
  deleted: 'D',
  renamed: 'R',
  copied: 'C',
  conflict: 'X',
};

export function gitMark(status: GitTreeStatus | undefined, path: string): string {
  if (!status || status.state === 'failed') return '';
  if (status.nested.includes(path)) return '嵌套仓库';
  if (status.nested.some((root) => path.startsWith(`${root}/`))) return '';
  const entry = status.state === 'ready' ? status.entries.find((entry) => entry.path === path) : undefined;
  return entry ? GIT_STATUS_LABEL[entry.status] : '';
}

export function gitRows(rows: Row[], status: GitTreeStatus | undefined): Array<Row & { git: string }> {
  const shown = rows.map((row) => ({ ...row, git: row.kind === 'entry' ? gitMark(status, row.path) : '' }));
  if (status?.state !== 'ready') return shown;
  const existing = new Set(rows.filter((row) => row.kind === 'entry').map((row) => row.path));
  const missing = status.entries.filter(
    (entry) => ['deleted', 'conflict'].includes(entry.status) && !existing.has(entry.path),
  );
  return [...shown, ...missing.map((entry) => missingRow(entry.path, entry.status))];
}

function missingRow(path: string, status: GitFileStatus): Row & { git: string } {
  const description = status === 'conflict' ? '合并冲突' : '已删除';
  return {
    kind: 'note',
    key: `git-deleted:${path}`,
    depth: 0,
    text: `${path}（${description}）`,
    mark: '',
    git: GIT_STATUS_LABEL[status],
    tone: 'faint',
    selected: false,
    expanded: undefined,
    busy: false,
  };
}

export type GitTreeView = { workspaceId?: string; status?: GitTreeStatus; notice?: string };

type Following = {
  read: (workspaceId: string) => Promise<GitTreeStatus>;
  render: (state: GitTreeView) => void;
  state: GitTreeView;
  timer?: ReturnType<typeof setTimeout>;
  pending?: PromiseWithResolvers<GitTreeStatus | undefined>;
  flight?: ReadWork;
  /** 仅在切换 Workspace 或 detach（cancelGit）时递增，防止跨 Workspace 串数据。 */
  session: symbol;
  /** 仅在清空当前展示（attach 或手动 refresh）时递增；保留态重读（keep = true）不递增，以免后续事件丢弃已完成的在途结果。 */
  cleared: symbol;
};

/** 读取交回这次读到的状态（未显示时也一样）；被切换 Workspace 取消时为空。 */
type ReadWork = {
  pending: PromiseWithResolvers<GitTreeStatus | undefined>;
  workspaceId: string;
  session: symbol;
  cleared: symbol;
};

export function followGitTree(
  read: (workspaceId: string) => Promise<GitTreeStatus>,
  render: (state: GitTreeView) => void,
  openRoot: (workspaceId: string) => Promise<void>,
) {
  const s: Following = { read, render, state: {}, session: Symbol(), cleared: Symbol() };
  render(s.state);
  return {
    attach: (workspaceId?: string) => {
      cancelGit(s);
      showGit(s, { workspaceId });
      return requestGit(s);
    },
    refresh: () => requestGit(s),
    // 窗口聚焦（票 105）、Run 变化与文件事件（票 108）、面板 Git 操作之后（票 112）的重读：读取期间保留当前状态，
    // 新结果（含读取失败）到达后替换。手动刷新（`refresh`）与切换 Workspace（`attach`）仍先清空。
    // 面板以 `panelChanged` 交回的那次状态作为结果文字的基准（票 110）。
    reread: () => requestGit(s, true),
    runChanged: () => requestGit(s, true),
    panelChanged: () => requestGit(s, true),
    fileEvent: (event: FileWatchEvent) =>
      event.workspaceId === s.state.workspaceId ? requestGit(s, true) : Promise.resolve(undefined),
    openRoot: () => openGitRoot(s, openRoot),
  };
}

/** 窗口重新获得焦点时重读文件监听看不到的宿主状态（票 105）：账户 Git 配置（~/.gitconfig）不在文件监听范围内，
 * CommitBox 的缺作者身份原因随这次重读更新。窗口只有 `useGitPanel` 这一个聚焦监听，它决定重读哪些状态。 */
export function followWindowFocus(events: EventTarget, refresh: () => Promise<unknown>): () => void {
  const reread = () => void refresh();
  events.addEventListener('focus', reread);
  return () => events.removeEventListener('focus', reread);
}

async function openGitRoot(s: Following, open: (id: string) => Promise<void>) {
  const id = s.state.workspaceId;
  if (!id) return;
  try {
    await open(id);
  } catch (error) {
    if (id === s.state.workspaceId) showGit(s, { ...s.state, notice: `无法打开仓库根：${String(error)}` });
  }
}

function cancelGit(s: Following) {
  s.session = Symbol();
  s.cleared = Symbol();
  clearTimeout(s.timer);
  s.pending?.resolve(undefined);
  s.pending = undefined;
  s.flight = undefined;
}

function showGit(s: Following, state: GitTreeView) {
  s.state = state;
  s.render(state);
}

function requestGit(s: Following, keep = false): Promise<GitTreeStatus | undefined> {
  if (!s.state.workspaceId) return Promise.resolve(undefined);
  if (!keep) {
    s.cleared = Symbol();
    showGit(s, { workspaceId: s.state.workspaceId });
  }
  s.pending ??= Promise.withResolvers<GitTreeStatus | undefined>();
  scheduleGit(s);
  return s.pending.promise;
}

function scheduleGit(s: Following) {
  clearTimeout(s.timer);
  const { pending, session, cleared } = s;
  const workspaceId = s.state.workspaceId;
  if (s.flight || !pending || !workspaceId) return;
  s.timer = setTimeout(() => void readGit(s, { pending, workspaceId, session, cleared }), WATCH_COALESCE_MS);
}

async function readGit(s: Following, work: ReadWork) {
  s.pending = undefined;
  s.flight = work;
  const status = await s
    .read(work.workspaceId)
    .catch((error): GitTreeStatus => ({ state: 'failed', detail: String(error) }));
  if (s.session === work.session && s.cleared === work.cleared && s.state.workspaceId === work.workspaceId) {
    showGit(s, { ...s.state, status });
  }
  if (s.flight === work) s.flight = undefined;
  work.pending.resolve(status);
  if (s.session === work.session) scheduleGit(s);
}
