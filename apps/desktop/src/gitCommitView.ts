import type { BatchReview, GitTreeStatus } from '@durio/protocol';
import { isDirty, type Tab } from './editorView.ts';
import type { GitTreeView } from './gitTreeView.ts';

export type CommitInput = {
  git: GitTreeView;
  workspaceId: string | undefined;
  workspace: { workspace: { rootPath: string } } | null | undefined;
  message: string;
  working: boolean;
  batches: BatchReview[];
  tabs: Tab[];
};

export function gitCommitView(input: CommitInput) {
  const workspaceRoot = input.workspace?.workspace.rootPath;
  const status = currentStatus(input);
  const files = status ? status.changes.staged.map((file) => file.path) : [];
  const reason = commitUnavailable(input, status);
  const unsaved = unsavedFiles(input);
  return {
    workspaceRoot,
    hidden: status === undefined,
    files,
    pending: pendingNotice(input.batches, workspaceRoot, files),
    unsaved,
    noUnsaved: unsaved.length === 0,
    note: '只提交已暂存的磁盘版本；未保存的缓冲内容不会进入提交。',
    reason,
    disabled: reason !== '',
    action: reason ? undefined : { kind: 'commit' as const, message: input.message },
  };
}

type Ready = Extract<GitTreeStatus, { state: 'ready' }>;

function currentStatus(input: CommitInput): Ready | undefined {
  if (!input.workspaceId || input.git.workspaceId !== input.workspaceId) return undefined;
  return input.git.status?.state === 'ready' ? input.git.status : undefined;
}

function unsavedFiles(input: CommitInput): string[] {
  return input.tabs.filter((tab) => tab.workspaceId === input.workspaceId && isDirty(tab)).map((tab) => tab.file.path);
}

function pendingNotice(batches: BatchReview[], workspaceRoot: string | undefined, files: string[]): string {
  const pending = new Set(
    batches
      .filter((batch) => batch.rootPath === workspaceRoot)
      .flatMap((batch) => batch.files.filter((file) => file.review.state === 'pending').map((file) => file.path)),
  );
  const count = files.filter((file) => pending.has(file)).length;
  return count ? `${count} 个将提交的文件仍待审阅；提交不会接受这些改动。` : '';
}

function commitUnavailable(input: CommitInput, status: Ready | undefined): string {
  if (!status) return 'Git 状态尚不可用';
  if (input.working) return 'Git 操作正在进行';
  if (status.changes.conflicts.length) return '请先处理并标记合并冲突为已解决';
  if (status.changes.staged.length === 0) return '没有已暂存的改动';
  return input.message.trim() ? '' : '请填写提交信息';
}
