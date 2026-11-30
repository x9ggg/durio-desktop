import assert from 'node:assert/strict';
import test from 'node:test';
import type { BatchReview, GitPanelAction, GitPanelRecord, GitTreeStatus, ReviewFile } from '@durio/protocol';
import type { Tab } from './editorView.ts';
import { afterCommit, gitCommitView, messageAfterCommit, type CommitInput, type SetMessage } from './gitCommitView.ts';
import { followGitPanel, type GitPanelState } from './gitPanelView.ts';

const ready = (): Extract<GitTreeStatus, { state: 'ready' }> => ({
  state: 'ready',
  repository: {
    root: '/repo',
    rootAboveWorkspace: false,
    writesUnavailable: null,
    commitUnavailable: null,
    linkedWorktree: false,
    head: { kind: 'branch', name: 'main' },
    branchCommit: '1111111111111111111111111111111111111111',
    upstream: null,
    operation: null,
    indexLocked: false,
  },
  entries: [],
  nested: [],
  changes: {
    staged: [{ path: 'partial.txt', status: 'modified', partiallyStaged: true }],
    unstaged: [{ path: 'partial.txt', status: 'modified', partiallyStaged: true }],
    untracked: [],
    conflicts: [],
  },
});

function reviewFile(path: string, pending: boolean): ReviewFile {
  const version = { kind: 'absent' as const };
  const acceptance = { version, scope: 'file' as const, acceptedAt: 1 };
  return {
    path,
    change: { kind: 'deleted' },
    baseline: version,
    result: version,
    current: { state: 'read', version },
    currentObjectIdentity: null,
    sources: [],
    review: pending ? { state: 'pending', superseded: null } : { state: 'accepted', acceptance },
  };
}

function tab(path: string, workspaceId: string, dirty: boolean): Tab {
  const version = { sha256: 'disk-version', size: 5 };
  return {
    key: `/repo/${path}`,
    workspaceId,
    file: {
      path,
      target: `/repo/${path}`,
      inWorkspace: path,
      version,
      content: { kind: 'text', text: 'disk\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
    },
    generation: 1,
    base: version,
    saved: { revision: 1, eol: 'lf' },
    current: { revision: dirty ? 2 : 1, eol: 'lf' },
    saving: false,
    savedHere: false,
  };
}

test('CommitBox warns about pending review and unsaved buffers without treating commit as acceptance or saving', () => {
  const given = input();
  const batch: BatchReview = {
    batchId: 'batch',
    runId: 'run',
    workspaceId: 'workspace',
    workspaceLabel: 'repo',
    workspaceRemoved: false,
    relocationReadOnly: false,
    relocationReadOnlyReason: null,
    seq: 1,
    state: 'released',
    openedAt: 1,
    baselineId: 'before',
    rootPath: '/repo',
    result: { checkpointId: 'after', capturedAt: 2 },
    restores: [],
    checkpointClearedAt: null,
    files: [reviewFile('partial.txt', true), reviewFile('other.txt', true)],
  };
  given.batches = [batch, { ...batch, batchId: 'another', files: [reviewFile('partial.txt', true)] }];
  given.tabs = [
    tab('partial.txt', 'workspace', true),
    tab('clean.txt', 'workspace', false),
    tab('foreign.txt', 'elsewhere', true),
  ];
  const before = structuredClone(given);
  const view = gitCommitView(given);
  assert.equal(view.scopeLabel, 'repo · main');
  assert.match(view.pending, /1 个.*待审阅.*不会.*接受/);
  assert.deepEqual(view.unsaved, ['partial.txt']);
  assert.ok(view.action, 'review and unsaved warnings do not block a valid commit');
  assert.deepEqual(given, before, 'previewing cannot accept changes or save editor buffers');
  assert.equal(gitCommitView({ ...given, batches: [] }).pending, '');
  assert.equal(
    gitCommitView({ ...given, batches: [{ ...batch, files: [reviewFile('partial.txt', false)] }] }).pending,
    '',
  );
  assert.equal(gitCommitView({ ...given, batches: [{ ...batch, rootPath: '/foreign' }] }).pending, '');
  assert.equal(gitCommitView({ ...given, batches: [{ ...batch, workspaceId: 'sibling-ws' }] }).pending, '');
});
const input = (): CommitInput => ({
  git: { workspaceId: 'workspace', status: ready() },
  workspaceId: 'workspace',
  workspace: { workspace: { rootPath: '/repo' } },
  message: '多行\n\n"原文"\n',
  working: false,
  batches: [],
  tabs: [],
});

test('CommitBox lists only staged files and submits the untouched required message', () => {
  const given = input();
  const view = gitCommitView(given);
  assert.equal(view.hidden, false);
  assert.equal(view.workspaceRoot, '/repo');
  assert.equal(gitCommitView({ ...given, workspace: null }).workspaceRoot, undefined);
  assert.equal(view.disabled, false);
  assert.equal(view.noUnsaved, true);
  assert.deepEqual(view.files, ['partial.txt']);
  assert.deepEqual(view.action, { kind: 'commit', message: given.message });
  assert.match(view.note, /暂存.*磁盘.*未保存/);
  assert.deepEqual(gitCommitView({ ...given, message: ' \n\t' }).action, undefined);
  assert.equal(gitCommitView({ ...given, message: ' \n\t' }).disabled, true);
  assert.match(gitCommitView({ ...given, message: '' }).reason, /填写提交信息/);
  const empty = ready();
  empty.changes.staged = [];
  empty.repository.commitUnavailable = '没有已暂存的改动';
  assert.match(gitCommitView({ ...given, git: { workspaceId: 'workspace', status: empty } }).reason, /没有已暂存/);
  assert.equal(gitCommitView({ ...given, working: true }).action, undefined);
  for (const git of [
    { workspaceId: 'elsewhere', status: ready() },
    { workspaceId: 'workspace' },
    { workspaceId: 'workspace', status: { state: 'failed' as const, detail: 'damaged index' } },
    { workspaceId: 'workspace', status: { state: 'notRepository' as const, nested: [] } },
  ]) {
    assert.equal(gitCommitView({ ...given, git }).hidden, true);
    assert.equal(gitCommitView({ ...given, git }).action, undefined);
  }
});

test('CommitBox waits for unresolved files to be marked resolved before offering a commit', () => {
  const given = input();
  const status = ready();
  status.changes.conflicts = [{ path: 'conflict.txt', kind: 'bothModified', binary: false }];
  status.repository.commitUnavailable = '请先处理并标记合并冲突为已解决';
  const view = gitCommitView({ ...given, git: { workspaceId: 'workspace', status } });
  assert.equal(view.action, undefined, 'an unmerged index cannot be committed');
  assert.match(view.reason, /合并冲突/);
});

test('a CommitBox request uses the existing recorded operation flow and refreshes state and history after failure too', async () => {
  const states: GitPanelState[] = [];
  const writes: { workspaceId: string; action: GitPanelAction }[] = [];
  let refreshes = 0;
  const panel = followGitPanel(
    {
      perform: async (workspaceId, action): Promise<GitPanelRecord> => {
        writes.push({ workspaceId, action });
        return {
          id: 'operation',
          workspaceId,
          action,
          startedAt: 1,
          before: null,
          result: {
            endedAt: 2,
            execution: {
              state: 'finished',
              exit: { kind: 'code', code: 1 },
              collection: { state: 'collected', forced: false },
            },
            output: [{ stream: 'stderr', data: [...new TextEncoder().encode('hook 原始输出\n')] }],
            after: { state: 'known', position: { branch: 'main', head: 'before-sha' } },
            switchBlockers: [],
            switchBlockersUnread: null,
            movedFiles: false,
          },
        };
      },
      previewDiscard: async () => {
        throw Error('a commit does not ask to discard files');
      },
      refresh: async () => {
        refreshes++;
        return undefined;
      },
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  const given = input();
  await panel.request(gitCommitView(given).action);
  assert.deepEqual(writes, [{ workspaceId: 'workspace', action: { kind: 'commit', message: given.message } }]);
  assert.equal(refreshes, 1, 'the common Git refresh also invalidates the commit-history revision');
  assert.match(states.at(-1)?.notice ?? '', /失败.*\n.*hook 原始输出\n/s);
});

test('during a merge CommitBox offers git’s prepared message until the user edits it and completes even an empty resolution', () => {
  const prepared = "Merge branch 'topic'\n";
  const progress = {
    operation: 'merge' as const,
    mergeMessage: prepared,
    continueUnavailable: 'CommitBox',
    abortUnavailable: null,
  };
  const given = { ...input(), message: undefined, progress };
  const view = gitCommitView(given);
  assert.equal(view.message, prepared, 'the message box is prefilled');
  assert.deepEqual(view.action, { kind: 'commit', message: prepared });
  assert.match(gitCommitView({ ...given, message: '' }).reason, /填写提交信息/, 'a cleared message is not refilled');
  assert.equal(gitCommitView({ ...given, message: 'mine\n' }).message, 'mine\n');
  const empty = ready();
  empty.changes.staged = [];
  assert.deepEqual(
    gitCommitView({ ...given, git: { workspaceId: 'workspace', status: empty } }).action,
    { kind: 'commit', message: prepared },
    'a resolution equal to HEAD still completes the merge',
  );
  assert.equal(gitCommitView({ ...input(), message: undefined }).message, '', 'outside a merge the box starts empty');
  assert.match(
    gitCommitView({
      ...given,
      progress: { ...progress, mergeMessage: '' },
      git: { workspaceId: 'workspace', status: empty },
    }).reason,
    /填写提交信息/,
    'an empty prepared message still marks a merge in progress; only the message is missing',
  );
});

test('CommitBox shows the host reason when panel writes need the repository root', () => {
  const status = ready();
  status.repository.writesUnavailable = '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作';
  status.repository.commitUnavailable = status.repository.writesUnavailable;
  const view = gitCommitView({ ...input(), git: { workspaceId: 'workspace', status } });
  assert.equal(view.hidden, false, 'the files that would be committed stay visible');
  assert.equal(view.disabled, true);
  assert.equal(view.action, undefined);
  assert.match(view.reason, /打开仓库根/);
});

test('CommitBox shows only the host’s commit reason and never derives one from the groups it lists', () => {
  const given = input();
  const status = ready();
  status.changes.staged = [];
  status.changes.conflicts = [{ path: 'conflict.txt', kind: 'bothModified', binary: false }];
  status.repository.writesUnavailable = '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作';
  const offered = gitCommitView({ ...given, git: { workspaceId: 'workspace', status } });
  assert.equal(offered.reason, '', 'with no host reason the view adds none of its own');
  assert.deepEqual(offered.action, { kind: 'commit', message: given.message });
  status.repository.commitUnavailable = 'Index 含当前 Workspace 以外的已暂存内容或冲突；请改为打开仓库根后提交';
  const refused = gitCommitView({ ...given, message: '', git: { workspaceId: 'workspace', status } });
  assert.equal(refused.reason, status.repository.commitUnavailable, 'the host reason comes before the missing message');
  assert.equal(refused.action, undefined);
  assert.equal(refused.disabled, true);
});

test('CommitBox clears the message only after a commit succeeds, so a later merge still offers git’s prepared message', async () => {
  const finished = (code: number): GitPanelRecord['result'] => ({
    endedAt: 2,
    execution: { state: 'finished', exit: { kind: 'code', code }, collection: { state: 'collected', forced: false } },
    output: [],
    after: { state: 'known', position: { branch: 'main', head: 'after-sha' } },
    switchBlockers: [],
    switchBlockersUnread: null,
    movedFiles: false,
  });
  const notStarted: GitPanelRecord['result'] = {
    ...finished(0)!,
    execution: { state: 'notStarted', detail: '缺少提交身份' },
  };
  const commit = async (result: GitPanelRecord['result'] | Error) => {
    const panel = followGitPanel(
      {
        perform: async (workspaceId, action) => {
          if (result instanceof Error) throw result;
          return { id: 'operation', workspaceId, action, startedAt: 1, before: null, result };
        },
        previewDiscard: async () => {
          throw Error('a commit does not ask to discard files');
        },
        refresh: async () => undefined,
      },
      () => {},
    );
    panel.attach('workspace');
    return panel.request(gitCommitView(input()).action);
  };
  const typed = input().message;
  assert.equal(messageAfterCommit(await commit(finished(0)), typed), undefined, 'a successful commit empties the box');
  assert.equal(gitCommitView({ ...input(), message: undefined }).message, '');
  const progress = {
    operation: 'merge' as const,
    mergeMessage: "Merge branch 'topic'\n",
    continueUnavailable: 'CommitBox',
    abortUnavailable: null,
  };
  assert.equal(
    gitCommitView({ ...input(), message: messageAfterCommit(await commit(finished(0)), typed), progress }).message,
    progress.mergeMessage,
    'after clearing, a merge in progress still prefills git’s prepared message',
  );
  assert.equal(messageAfterCommit(await commit(finished(1)), typed), typed, 'a failed commit keeps the message');
  assert.equal(messageAfterCommit(await commit(notStarted), typed), typed, 'a commit that never started keeps it');
  const uncertain: GitPanelRecord['result'] = {
    ...finished(0)!,
    execution: { state: 'uncertain', detail: '监督器失联', collection: { state: 'collected', forced: false } },
  };
  assert.equal(messageAfterCommit(await commit(uncertain), typed), typed, 'an unconfirmed outcome keeps it');
  const exitUnknown: GitPanelRecord['result'] = {
    ...finished(0)!,
    execution: { state: 'finished', exit: null, collection: { state: 'collected', forced: false } },
  };
  assert.equal(messageAfterCommit(await commit(exitUnknown), typed), typed, 'an unconfirmed exit keeps it');
  const collectionPending: GitPanelRecord['result'] = {
    ...finished(0)!,
    execution: {
      state: 'finished',
      exit: { kind: 'code', code: 0 },
      collection: { state: 'pending', running: [], detail: 'fixture child still present' },
    },
  };
  assert.equal(
    messageAfterCommit(await commit(collectionPending), typed),
    undefined,
    'git exited 0 with its process collection unconfirmed: the commit took effect, the box empties',
  );
  assert.equal(messageAfterCommit(await commit(null), typed), typed, 'an unrecorded outcome keeps it');
  assert.equal(messageAfterCommit(await commit(Error('invoke failed')), typed), typed, 'a rejected request keeps it');
});

test('a message edited while a commit is finishing is kept when the commit fails, and cleared when it succeeds', async () => {
  const typed = '最初的提交信息';
  const edited = '提交期间改过的信息';
  const finish = async (code: number) => {
    let current: string | undefined = typed;
    const setMessage: SetMessage = (next) => {
      current = typeof next === 'function' ? next(current) : next;
    };
    const panel = followGitPanel(
      {
        perform: async (workspaceId, action) => ({
          id: 'operation',
          workspaceId,
          action,
          startedAt: 1,
          before: null,
          result: {
            endedAt: 2,
            execution: {
              state: 'finished',
              exit: { kind: 'code', code },
              collection: { state: 'collected', forced: false },
            },
            output: [],
            after: { state: 'known', position: { branch: 'main', head: 'after-sha' } },
            switchBlockers: [],
            switchBlockersUnread: null,
            movedFiles: false,
          },
        }),
        previewDiscard: async () => {
          throw Error('a commit does not ask to discard files');
        },
        // 结果呈现后、刷新 Git 状态期间输入框已可编辑：用户在此改了信息。
        refresh: async () => void setMessage(edited),
      },
      () => {},
    );
    panel.attach('workspace');
    await afterCommit(panel.request({ kind: 'commit', message: typed }), setMessage);
    return current;
  };
  assert.equal(await finish(1), edited, 'a failed commit keeps what the user typed meanwhile');
  assert.equal(await finish(0), undefined, 'a successful commit empties the box');
});
