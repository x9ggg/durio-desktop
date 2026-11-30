import type { BatchReview, GitInProgress, GitPanelRecord, GitTreeStatus } from '@durio/protocol';
import { isDirty, type Tab } from './editorView.ts';
import { gitHeadText, type GitTreeView } from './gitTreeView.ts';
import { gitPanelSucceeded } from './gitPanelView.ts';
import { workspaceLabelFromPath } from './reviewView.ts';

export type CommitInput = {
  git: GitTreeView;
  workspaceId: string | undefined;
  workspace: { workspace: { rootPath: string } } | null | undefined;
  /** 用户写的提交信息；未动过时为 undefined。 */
  message: string | undefined;
  /** 进行中的 Git 操作；merge 时带 git 准备好的合并信息。 */
  progress?: GitInProgress;
  working: boolean;
  batches: BatchReview[];
  tabs: Tab[];
};

export function gitCommitView(given: CommitInput) {
  const mergeMessage = given.progress?.mergeMessage ?? null;
  const input = { ...given, message: given.message ?? mergeMessage ?? '' };
  const workspaceRoot = input.workspace?.workspace.rootPath;
  const workspaceLabel = workspaceLabelFromPath(workspaceRoot);
  const status = currentStatus(input);
  const branch = status ? gitHeadText(status.repository.head) : undefined;
  const scopeLabel = [workspaceLabel, branch].filter(Boolean).join(' · ') || workspaceRoot;
  const files = status ? status.changes.staged.map((file) => file.path) : [];
  const reason = commitUnavailable(input, status);
  const unsaved = unsavedFiles(input);
  return {
    workspaceRoot,
    workspaceLabel,
    branch,
    scopeLabel,
    hidden: status === undefined,
    files,
    pending: pendingNotice(input.batches, input.workspaceId, workspaceRoot, files),
    unsaved,
    noUnsaved: unsaved.length === 0,
    note: '只提交已暂存的磁盘版本；未保存的缓冲内容不会进入提交。',
    reason,
    disabled: reason !== '',
    message: input.message,
    action: reason ? undefined : { kind: 'commit' as const, message: input.message },
  };
}

type Ready = Extract<GitTreeStatus, { state: 'ready' }>;

function currentStatus(input: Pick<CommitInput, 'workspaceId' | 'git'>): Ready | undefined {
  if (!input.workspaceId || input.git.workspaceId !== input.workspaceId) return undefined;
  return input.git.status?.state === 'ready' ? input.git.status : undefined;
}

function unsavedFiles(input: CommitInput): string[] {
  return input.tabs.filter((tab) => tab.workspaceId === input.workspaceId && isDirty(tab)).map((tab) => tab.file.path);
}

function pendingNotice(
  batches: BatchReview[],
  workspaceId: string | undefined,
  workspaceRoot: string | undefined,
  files: string[],
): string {
  const pending = new Set(
    batches
      .filter(
        (batch) =>
          (!workspaceId || !batch.workspaceId || batch.workspaceId === workspaceId) && batch.rootPath === workspaceRoot,
      )
      .flatMap((batch) => batch.files.filter((file) => file.review.state === 'pending').map((file) => file.path)),
  );
  const count = files.filter((file) => pending.has(file)).length;
  return count ? `${count} 个将提交的文件仍待审阅；提交不会接受这些改动。` : '';
}

/** 仓库状态决定的原因只取宿主下发的 `commitUnavailable`；状态未到、操作进行中与提交信息为空是本地的输入状态。 */
function commitUnavailable(input: CommitInput & { message: string }, status: Ready | undefined): string {
  if (!status) return 'Git 状态尚不可用';
  if (input.working) return 'Git 操作正在进行';
  if (status.repository.commitUnavailable) return status.repository.commitUnavailable;
  return input.message.trim() ? '' : '请填写提交信息';
}

/** 提交确认成功后清空输入框（回到未动过，合并中仍预填 git 准备的信息）；失败、未启动或结局未确认时保留用户写的信息。
 * 成功与否与面板结局文字同一判定（`gitPanelSucceeded`）。 */
export function messageAfterCommit(
  record: GitPanelRecord | undefined,
  message: string | undefined,
): string | undefined {
  return gitPanelSucceeded(record?.result?.execution) ? undefined : message;
}

/** CommitBox 的输入框状态更新：直接给值，或按此刻的值给出新值。 */
export type SetMessage = (next: string | undefined | ((current: string | undefined) => string | undefined)) => void;

/** 提交请求结束后按结局更新输入框：按此刻的输入判定，不回写点击时的旧值——结果呈现后输入框即可编辑。 */
export function afterCommit(request: Promise<GitPanelRecord | undefined>, setMessage: SetMessage): Promise<void> {
  return request.then((record) => setMessage((current) => messageAfterCommit(record, current)));
}
