import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import type { GitDiscardPreview, GitPanelAction, GitPanelRecord, GitTreeStatus } from '@durio/protocol';
import { followGitTree, type GitTreeView } from './gitTreeView.ts';
import {
  followGitPanel,
  initialGitPanelState,
  type GitPanelPort,
  gitPanelView,
  gitPanelResultText,
  gitFileActions,
  gitStagingView,
  discardText,
  gitDiscardButtonView,
  gitDiscardDialogView,
  gitFileMenuView,
  gitFileContextMenu,
  gitPanelNotice,
  type GitPanelState,
} from './gitPanelView.ts';
import type { Row } from './fileTreeView.ts';
import { switchRefusalView } from './gitBranchView.ts';

async function noPreview(): Promise<GitDiscardPreview> {
  throw new Error('no discard preview expected');
}

test('a non-repository offers explicit Git initialization only for the current Workspace', () => {
  const notRepository = { workspaceId: 'workspace', status: { state: 'notRepository' as const, nested: [] } };
  assert.equal(gitPanelView(notRepository, 'workspace').initialize, '初始化 Git…');
  assert.equal(gitPanelView(notRepository, 'workspace').hidden, false);
  assert.equal(gitPanelView(notRepository, 'elsewhere').hidden, true);
  assert.equal(gitPanelView(notRepository, 'elsewhere').initialize, undefined);
  assert.equal(gitPanelView(notRepository, undefined).initialize, undefined);
  assert.equal(gitPanelView({ workspaceId: 'workspace' }, 'workspace').initialize, undefined);
  assert.equal(gitPanelView({ workspaceId: 'workspace', status: stagedAndUnstaged }, 'workspace').hidden, true);
  assert.equal(
    gitPanelView({ workspaceId: 'workspace', status: { state: 'failed', detail: 'unreadable index' } }, 'workspace')
      .initialize,
    undefined,
  );
});

test('Git failures and unknown outcomes retain the original output and never claim success', () => {
  assert.ok(initialized.result);
  const result = initialized.result;
  assert.match(gitPanelResultText({ ...initialized, result: null }), /结果尚未记下.*未确认/);
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: {
        ...result,
        execution: {
          state: 'finished',
          exit: null,
          collection: { state: 'collected', forced: false },
        },
      },
    }),
    /退出未确认/,
  );
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: {
        ...result,
        execution: {
          state: 'finished',
          exit: { kind: 'signal', signal: 15 },
          collection: { state: 'collected', forced: true },
        },
      },
    }),
    /失败.*信号 15/,
  );
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: {
        ...result,
        execution: {
          state: 'finished',
          exit: { kind: 'code', code: 0 },
          collection: { state: 'pending', running: [], detail: 'fixture child still present' },
        },
      },
    }),
    /收束未确认.*fixture child still present/,
  );
  const failed: GitPanelRecord = {
    ...initialized,
    result: {
      ...result,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 7 },
        collection: { state: 'collected', forced: false },
      },
      output: [{ stream: 'stderr', data: [...new TextEncoder().encode('fatal: fixture denied\n')] }],
    },
  };
  assert.match(gitPanelResultText(failed), /失败.*7/);
  assert.match(gitPanelResultText(failed), /fatal: fixture denied\n/);
  assert.doesNotMatch(gitPanelResultText(failed), /已完成/);
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: { ...result, execution: { state: 'notStarted', detail: 'isolation refused' } },
    }),
    /未启动.*isolation refused/,
  );
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: {
        ...result,
        execution: {
          state: 'uncertain',
          detail: 'control connection lost',
          collection: { state: 'pending', running: [], detail: 'unconfirmed process' },
        },
      },
    }),
    /未确认.*control connection lost/,
  );
  assert.match(
    gitPanelResultText({
      ...initialized,
      result: { ...result, after: { state: 'unavailable', detail: 'HEAD unreadable' } },
    }),
    /HEAD.*未采集.*HEAD unreadable/,
  );
});

test('rejected and late Git operations cannot leave a busy or obsolete Workspace notice', async () => {
  const states: GitPanelState[] = [];
  let refreshes = 0;
  const pending = Promise.withResolvers<GitPanelRecord>();
  const panel = followGitPanel(
    {
      perform: async () => pending.promise,
      previewDiscard: noPreview,
      refresh: async () => {
        refreshes++;
        return undefined;
      },
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  const running = panel.request({ kind: 'init' });
  assert.equal(states.at(-1)?.working, true);
  panel.attach('elsewhere');
  pending.resolve(initialized);
  await running;
  assert.deepEqual(
    states.at(-1),
    { workspaceId: 'elsewhere', working: false },
    'a late old operation must not replace the new Workspace state',
  );
  assert.equal(refreshes, 0, 'do not refresh a different Workspace for the old result');

  const denied = followGitPanel(
    {
      perform: async () => {
        throw new Error('record could not be saved');
      },
      previewDiscard: noPreview,
      refresh: async () => {
        refreshes++;
        return undefined;
      },
    },
    (state) => states.push(state),
  );
  denied.attach('workspace');
  await denied.request({ kind: 'init' });
  assert.equal(states.at(-1)?.working, false, 'a refusal clears the pending state');
  assert.match(states.at(-1)?.notice ?? '', /record could not be saved/);
});

const initialized: GitPanelRecord = {
  id: 'operation',
  workspaceId: 'workspace',
  action: { kind: 'init' },
  startedAt: 1,
  before: null,
  result: {
    endedAt: 2,
    execution: {
      state: 'finished',
      exit: { kind: 'code', code: 0 },
      collection: { state: 'collected', forced: false },
    },
    output: [{ stream: 'stdout', data: [...new TextEncoder().encode('Initialized empty Git repository\n')] }],
    after: { state: 'known', position: { branch: 'main', head: null } },
    switchBlockers: [],
    switchBlockersUnread: null,
    movedFiles: false,
  },
};

const stagedAndUnstaged: GitTreeStatus = {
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
  nested: ['nested'],
  changes: {
    conflicts: [],
    staged: [
      { path: 'partial.txt', status: 'modified', partiallyStaged: true },
      { path: 'staged.txt', status: 'added', partiallyStaged: false },
    ],
    unstaged: [
      { path: 'partial.txt', status: 'modified', partiallyStaged: true },
      { path: 'deleted.txt', status: 'deleted', partiallyStaged: false },
    ],
    untracked: [{ path: '-新 文件.txt', status: 'untracked', partiallyStaged: false }],
  },
};

test('file actions preserve partial staging and expose only the current file and Workspace operations', () => {
  const git = { workspaceId: 'workspace', status: stagedAndUnstaged };
  const before = JSON.stringify(git);
  assert.deepEqual(gitFileActions(git, 'workspace', 'partial.txt'), [
    { label: '暂存整个文件', kind: 'stage', path: 'partial.txt' },
    { label: '取消暂存整个文件', kind: 'unstage', path: 'partial.txt' },
    { label: '放弃更改…', kind: 'discard', path: 'partial.txt' },
  ]);
  assert.deepEqual(
    gitFileActions(git, 'workspace', 'staged.txt').map((action) => action.kind),
    ['unstage'],
  );
  assert.deepEqual(
    gitFileActions(git, 'workspace', 'deleted.txt').map((action) => action.kind),
    ['stage', 'discard'],
  );
  assert.deepEqual(
    gitFileActions(git, 'workspace', '-新 文件.txt').map((action) => action.kind),
    ['stage', 'discard'],
  );
  for (const path of ['clean.txt', 'nested', 'nested/file.txt'])
    assert.deepEqual(gitFileActions(git, 'workspace', path), []);
  assert.deepEqual(gitFileActions(git, 'elsewhere', 'partial.txt'), []);
  assert.deepEqual(gitFileActions({ status: stagedAndUnstaged }, undefined, 'partial.txt'), []);
  assert.deepEqual(gitFileActions({ workspaceId: 'workspace' }, 'workspace', 'partial.txt'), []);
  assert.equal(JSON.stringify(git), before, 'rendering controls must leave the partial index observation untouched');
  assert.equal(gitFileMenuView(git, 'workspace', undefined).hidden, true);
  assert.equal(gitFileMenuView(git, 'workspace', 'clean.txt').hidden, true);
  assert.equal(gitFileMenuView(git, 'workspace', 'partial.txt').hidden, false);
  assert.deepEqual(
    gitFileMenuView(git, 'workspace', 'partial.txt').actions,
    gitFileActions(git, 'workspace', 'partial.txt'),
  );
  assert.equal(gitDiscardButtonView(git, 'workspace', 'staged.txt').hidden, true);
  assert.deepEqual(gitDiscardButtonView(git, 'workspace', 'partial.txt'), {
    hidden: false,
    label: '放弃更改…',
    action: { label: '放弃更改…', kind: 'discard', path: 'partial.txt' },
  });
});

test('each change group checkbox explicitly stages or unstages the complete selected file', () => {
  const git = { workspaceId: 'workspace', status: stagedAndUnstaged };
  assert.deepEqual(gitStagingView(git, 'workspace', 'partial.txt', 'indexToHead'), {
    checked: true,
    disabled: false,
    label: '取消暂存整个文件 partial.txt',
    action: { kind: 'unstage', path: 'partial.txt' },
  });
  assert.deepEqual(gitStagingView(git, 'workspace', 'partial.txt', 'worktreeToIndex'), {
    checked: false,
    disabled: false,
    label: '暂存整个文件 partial.txt',
    action: { kind: 'stage', path: 'partial.txt' },
  });
  assert.equal(gitStagingView(git, 'elsewhere', 'partial.txt', 'indexToHead').action, undefined);
  assert.equal(gitStagingView(git, 'workspace', 'clean.txt', 'worktreeToIndex').action, undefined);
});

test('Git output keeps UTF-8 text intact when stdout fragments interleave with stderr', () => {
  assert.ok(initialized.result);
  const record: GitPanelRecord = {
    ...initialized,
    result: {
      ...initialized.result,
      output: [
        { stream: 'stdout', data: [0xe4] },
        { stream: 'stderr', data: [...new TextEncoder().encode('warning\n')] },
        { stream: 'stdout', data: [0xb8, 0xad, 0x0a] },
      ],
    },
  };
  const text = gitPanelResultText(record);
  assert.match(text, /中\n/);
  assert.match(text, /warning\n/);
  assert.doesNotMatch(text, /�/, 'separate output streams must not corrupt a split character');
});

test('explicit initialization shows the outcome and refreshes repository state after the command', async () => {
  const states: GitPanelState[] = [];
  const pending = Promise.withResolvers<GitPanelRecord>();
  const requests: string[] = [];
  let refreshes = 0;
  const panel = followGitPanel(
    {
      perform: async (workspaceId, action) => {
        requests.push(`${workspaceId}:${action.kind}`);
        return pending.promise;
      },
      previewDiscard: noPreview,
      refresh: async () => {
        refreshes++;
        return undefined;
      },
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  assert.deepEqual(requests, [], 'showing the panel must never change the repository');
  const running = panel.request({ kind: 'init' });
  assert.equal(states.at(-1)?.working, true, 'the user sees that the explicit action is running');
  assert.equal(refreshes, 0, 'do not claim a refreshed repository before the command ends');
  pending.resolve(initialized);
  await running;
  assert.deepEqual(requests, ['workspace:init']);
  assert.equal(states.at(-1)?.working, false);
  assert.match(states.at(-1)?.notice ?? '', /已完成/);
  assert.match(states.at(-1)?.notice ?? '', /Initialized empty Git repository/);
  assert.equal(refreshes, 1, 'completed commands trigger a fresh repository read');
});

test('discard confirmation names the lost content and preserves the staged version explicitly', () => {
  assert.match(
    discardText({ path: 'partial.txt', confirmation: 'version', effect: { kind: 'restoreIndex' } }),
    /partial\.txt.*暂存区.*尚未暂存.*丢失.*已暂存.*保留/,
  );
  assert.match(
    discardText({ path: 'new.txt', confirmation: 'version', effect: { kind: 'deleteFile', renamedFrom: null } }),
    /new\.txt.*永久删除.*不进入废纸篓/,
  );
  assert.match(
    discardText({
      path: 'renamed.txt',
      confirmation: 'version',
      effect: { kind: 'deleteFile', renamedFrom: 'old.txt' },
    }),
    /old\.txt.*仍.*删除.*单独恢复/,
  );
});

test('discard cancellation never writes and only explicit confirmation submits the previewed version once', async () => {
  const preview: GitDiscardPreview = {
    path: 'partial.txt',
    confirmation: 'version-from-host',
    effect: { kind: 'restoreIndex' },
  };
  const states: GitPanelState[] = [];
  const writes: GitPanelAction[] = [];
  const panel = followGitPanel(
    {
      previewDiscard: async () => preview,
      perform: async (_id, action) => {
        writes.push(action);
        return { ...initialized, action };
      },
      refresh: async () => undefined,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  await panel.request({ kind: 'discard', path: 'partial.txt' });
  assert.deepEqual(
    states.at(-1)?.confirmation,
    preview,
    'the user must receive the host preview before a destructive command',
  );
  assert.deepEqual(writes, []);
  const confirming = states.at(-1);
  assert.ok(confirming);
  assert.equal(gitDiscardDialogView(confirming).hidden, false);
  assert.match(gitDiscardDialogView(confirming).text, /partial.txt.*尚未暂存.*丢失/);
  panel.cancel();
  await panel.continue();
  assert.deepEqual(writes, [], 'cancelled confirmation must never submit a command');
  assert.equal(states.at(-1)?.confirmation, undefined);
  const cancelled = states.at(-1);
  assert.ok(cancelled);
  assert.deepEqual(gitDiscardDialogView(cancelled), { hidden: true, text: '' });
  await panel.request({ kind: 'discard', path: 'partial.txt' });
  await Promise.all([panel.continue(), panel.continue()]);
  assert.deepEqual(writes, [{ kind: 'discard', path: 'partial.txt', confirmation: 'version-from-host' }]);
  assert.equal(states.at(-1)?.confirmation, undefined);
  assert.equal(states.at(-1)?.working, false);
});

test('staging controls disable pending or unavailable actions and an empty selection does not submit', async () => {
  const git = { workspaceId: 'workspace', status: stagedAndUnstaged };
  assert.equal(gitStagingView(git, 'workspace', 'partial.txt', 'worktreeToIndex', true).disabled, true);
  assert.equal(gitStagingView(git, 'workspace', 'partial.txt', 'worktreeToIndex', false).disabled, false);
  assert.equal(gitStagingView(git, 'elsewhere', 'partial.txt', 'worktreeToIndex', false).disabled, true);
  const writes: GitPanelAction[] = [];
  const panel = followGitPanel(
    {
      previewDiscard: noPreview,
      perform: async (_id, action) => {
        writes.push(action);
        return { ...initialized, action };
      },
      refresh: async () => undefined,
    },
    () => {},
  );
  await panel.request({ kind: 'init' });
  assert.equal(writes.length, 0, 'a detached panel cannot execute any action');
  panel.attach('workspace');
  await panel.request(undefined);
  assert.deepEqual(writes, []);
});

test('the file context menu selects the actual file and leaves explanatory rows alone', () => {
  const base: Row = {
    kind: 'note',
    key: 'note',
    depth: 0,
    text: 'empty directory',
    mark: '',
    tone: 'faint',
    selected: false,
    expanded: undefined,
    busy: false,
  };
  const opened: string[] = [];
  let prevented = 0;
  const event = {
    preventDefault: () => {
      prevented++;
    },
  };
  gitFileContextMenu(event, base, (path) => opened.push(path));
  assert.equal(prevented, 0);
  assert.equal(opened.length, 0);
  gitFileContextMenu(
    event,
    {
      ...base,
      kind: 'entry',
      path: 'folder/新 file.txt',
      name: '新 file.txt',
      entry: { name: '新 file.txt', path: 'folder/新 file.txt', kind: 'file', ignored: false, object: 'identity' },
    },
    (path) => opened.push(path),
  );
  assert.equal(prevented, 1);
  assert.deepEqual(opened, ['folder/新 file.txt']);
});

test('switching passes the unsaved gate first, lists refused files, and rechecks moved files afterwards', async () => {
  const states: GitPanelState[] = [];
  const order: string[] = [];
  let allow = true;
  const refusedSwitch: GitPanelRecord = {
    ...initialized,
    action: { kind: 'switchBranch', name: 'topic' },
    result: {
      ...initialized.result!,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 1 },
        collection: { state: 'collected', forced: false },
      },
      switchBlockers: ['a.txt', 'new.txt'],
      movedFiles: true,
    },
  };
  const panel = followGitPanel(
    {
      perform: async (_workspaceId, action) => {
        order.push(`perform:${action.kind}`);
        return action.kind === 'switchBranch' ? refusedSwitch : initialized;
      },
      previewDiscard: noPreview,
      refresh: async () => void order.push('refresh'),
      gate: async (go) => {
        order.push('gate');
        if (allow) await go();
      },
      moved: async () => void order.push('moved'),
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');

  await panel.request({ kind: 'switchBranch', name: 'topic' });
  assert.deepEqual(order, ['gate', 'perform:switchBranch', 'refresh', 'moved']);
  assert.deepEqual(states.at(-1)?.blocked, ['a.txt', 'new.txt'], 'the refusal lists the blocking files');
  panel.cancel();
  assert.equal(states.at(-1)?.blocked, undefined, 'cancel closes the refusal without any Git action');

  order.length = 0;
  await panel.request({ kind: 'stage', path: 'a.txt' });
  assert.deepEqual(order, ['perform:stage', 'refresh'], 'index-only actions neither gate nor recheck buffers');

  order.length = 0;
  allow = false;
  await panel.request({ kind: 'trackBranch', remote: 'origin/feature' });
  assert.deepEqual(order, ['gate'], 'a cancelled unsaved gate switches nothing');
  assert.equal(states.at(-1)?.working, false);
  const plain: string[] = [];
  const ungatedStates: GitPanelState[] = [];
  const ungated = followGitPanel(
    {
      perform: async (_workspaceId, action) => {
        plain.push(action.kind);
        return refusedSwitch;
      },
      previewDiscard: noPreview,
      refresh: async () => undefined,
    },
    (state) => ungatedStates.push(state),
  );
  ungated.attach('workspace');
  await ungated.request({ kind: 'switchBranch', name: 'topic' });
  assert.deepEqual(plain, ['switchBranch'], 'without an editor gate the switch still runs once');
  assert.deepEqual(ungatedStates.at(-1)?.blocked, ['a.txt', 'new.txt'], 'and its refusal is still shown');
});

test('an operation whose result was not recorded shows that and lists no blocking files', async () => {
  const states: GitPanelState[] = [];
  const panel = followGitPanel(
    {
      perform: async () => ({ ...initialized, action: { kind: 'switchBranch', name: 'topic' }, result: null }),
      previewDiscard: noPreview,
      refresh: async () => undefined,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  await panel.request({ kind: 'switchBranch', name: 'topic' });
  assert.equal(states.at(-1)?.notice, 'Git 操作结果尚未记下，结局未确认');
  assert.equal(states.at(-1)?.blocked, undefined);
});

const TO_ROOT = '仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作';

test('when the host says panel writes need the repository root, no file write is offered', () => {
  const status = structuredClone(stagedAndUnstaged) as Extract<GitTreeStatus, { state: 'ready' }>;
  status.repository.writesUnavailable = TO_ROOT;
  const git = { workspaceId: 'workspace', status };
  assert.deepEqual(gitFileActions(git, 'workspace', 'partial.txt'), []);
  assert.equal(gitFileMenuView(git, 'workspace', 'partial.txt').hidden, true);
  assert.equal(gitDiscardButtonView(git, 'workspace', 'deleted.txt').hidden, true);
  const staging = gitStagingView(git, 'workspace', 'staged.txt', 'indexToHead');
  assert.equal(staging.disabled, true);
  assert.equal(staging.action, undefined);
});

test('a refused switch whose blocking files could not be read says so next to git’s own output', () => {
  const refused: GitPanelRecord = {
    ...initialized,
    action: { kind: 'switchBranch', name: 'main' },
    result: {
      ...initialized.result!,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 1 },
        collection: { state: 'collected', forced: false },
      },
      output: [{ stream: 'stderr', data: [...new TextEncoder().encode('error: a.txt would be overwritten\n')] }],
      switchBlockersUnread: '阻塞文件未读出：reference HEAD not found',
      movedFiles: true,
    },
  };
  const text = gitPanelResultText(refused);
  assert.match(text, /失败（退出码 1）/);
  assert.match(text, /a\.txt would be overwritten/, 'git’s raw output is kept');
  assert.match(text, /阻塞文件未读出：reference HEAD not found/);
  assert.doesNotMatch(gitPanelResultText(initialized), /阻塞文件/);
});

// 票 103 的情形在票 110 的规则下：分支名变化、游离 HEAD 移动、分支↔游离切换、读取失败之后，旧结果都不再显示；
// 同一状态再读一次仍显示。
test('the last panel result is not shown after a failed read or after HEAD moved elsewhere (tickets 103, 110)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const withHead = (head: ReadyStatus['repository']['head'], branchCommit: string | null) =>
    onMain('', (status) => Object.assign(status.repository, { head, branchCommit }));
  const main = withHead({ kind: 'branch', name: 'main' }, B);
  const detached = withHead({ kind: 'detached', sha: C }, null);
  const cases: Array<[GitTreeStatus, GitTreeStatus, string]> = [
    [main, { state: 'failed', detail: 'bad index' }, 'a failed Git read hides the previous result'],
    [main, withHead({ kind: 'branch', name: 'other' }, B), 'external branch switch'],
    [main, withHead({ kind: 'detached', sha: B }, null), 'external detach'],
    [detached, withHead({ kind: 'detached', sha: 'd'.repeat(40) }, null), 'detached HEAD moved'],
    [detached, main, 'a detached HEAD back on a branch'],
  ];
  for (const [after, moved, why] of cases) {
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) });
    await operate(view, { kind: 'stage', path: 'deleted.txt' }, after);
    await rereadOutside(view, after);
    assert.match(gitPanelNotice(view.shown.panel, 'changes') ?? '', /已完成/, `${why}: still current before`);
    await rereadOutside(view, moved);
    assert.equal(gitPanelNotice(view.shown.panel, 'changes'), undefined, why);
  }
});

test('a refusal is shown at the control that started it, not under the commit button', async () => {
  const shownAt = async (action: GitPanelAction) => {
    const states: GitPanelState[] = [];
    const panel = followGitPanel(
      {
        perform: async () => {
          throw new Error(`refused ${action.kind}`);
        },
        previewDiscard: async () => {
          throw new Error('refused discard');
        },
        refresh: async () => undefined,
      },
      (state) => states.push(state),
    );
    panel.attach('workspace');
    await panel.request(action.kind === 'discard' ? { kind: 'discard', path: action.path } : action);
    const state = states.at(-1)!;
    return (['branch', 'changes', 'panel'] as const).filter((place) => gitPanelNotice(state, place));
  };
  for (const action of [
    { kind: 'createBranch', name: 'x..y' },
    { kind: 'switchBranch', name: 'topic' },
    { kind: 'trackBranch', remote: 'origin/topic' },
  ] as const)
    assert.deepEqual(await shownAt(action), ['branch'], action.kind);
  for (const action of [
    { kind: 'stage', path: 'a.txt' },
    { kind: 'unstage', path: 'a.txt' },
    { kind: 'discard', path: 'a.txt', confirmation: 'c' },
    { kind: 'markResolved', path: 'a.txt' },
  ] as const)
    assert.deepEqual(await shownAt(action), ['changes'], action.kind);
  for (const action of [
    { kind: 'commit', message: 'm' },
    { kind: 'init' },
    { kind: 'continue' },
    { kind: 'abort' },
  ] as const)
    assert.deepEqual(await shownAt(action), ['panel'], `${action.kind} stays under CommitBox`);

  const states: GitPanelState[] = [];
  const preview: GitDiscardPreview = {
    path: 'a.txt',
    confirmation: 'c',
    effect: { kind: 'restoreIndex' },
  };
  const panel = followGitPanel(
    {
      perform: async () => {
        throw new Error('refused confirmed discard');
      },
      previewDiscard: async () => preview,
      refresh: async () => undefined,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  await panel.request({ kind: 'discard', path: 'a.txt' });
  await panel.continue();
  assert.match(gitPanelNotice(states.at(-1)!, 'changes') ?? '', /refused confirmed discard/);
  assert.equal(gitPanelNotice(states.at(-1)!, 'panel'), undefined, 'a confirmed discard refusal stays by the row');
});

test('a refusal given while the toolchain was unusable is gone once the toolchain is registered', async () => {
  const notStarted = (detail: string): GitPanelRecord => ({
    ...initialized,
    action: { kind: 'stage', path: 'a.txt' },
    result: { ...initialized.result!, execution: { state: 'notStarted', detail }, output: [] },
  });
  const unregistered = '项目工具链未登记或与登记不一致，未启动';
  // 宿主在派发前拒绝：当前以错误交回，票 102 起记为「未启动」记录；两种都要随登记消失。
  for (const refuse of [
    async (): Promise<GitPanelRecord> => {
      throw unregistered;
    },
    async () => notStarted(unregistered),
  ]) {
    const states: GitPanelState[] = [];
    const panel = followGitPanel(
      { perform: refuse, previewDiscard: noPreview, refresh: async () => undefined },
      (state) => states.push(state),
    );
    panel.attach('workspace');
    panel.toolchain(false);
    await panel.request({ kind: 'stage', path: 'a.txt' });
    assert.match(gitPanelNotice(states.at(-1)!, 'changes') ?? '', /工具链未登记/);
    panel.toolchain(false);
    assert.match(gitPanelNotice(states.at(-1)!, 'changes') ?? '', /工具链未登记/, 'still unusable');
    panel.toolchain(true);
    assert.equal(gitPanelNotice(states.at(-1)!, 'changes'), undefined, 'registered: refusal no longer shown');
  }

  const states: GitPanelState[] = [];
  const panel = followGitPanel(
    {
      perform: async () => {
        throw '分支「topic」已存在';
      },
      previewDiscard: noPreview,
      refresh: async () => undefined,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  panel.toolchain(true);
  await panel.request({ kind: 'createBranch', name: 'topic' });
  panel.toolchain(true);
  assert.match(
    gitPanelNotice(states.at(-1)!, 'branch') ?? '',
    /已存在/,
    'a refusal unrelated to the toolchain stays after a toolchain re-check',
  );
});

test('a refusal given before the toolchain was ever read is gone once the toolchain is registered', async () => {
  const unregistered = '项目工具链未登记或与登记不一致，未启动';
  const states: GitPanelState[] = [];
  const panel = followGitPanel(
    {
      perform: async () => ({
        ...initialized,
        action: { kind: 'stage', path: 'a.txt' },
        result: { ...initialized.result!, execution: { state: 'notStarted', detail: unregistered }, output: [] },
      }),
      previewDiscard: noPreview,
      refresh: async () => undefined,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  // 工具链状态尚未读到（首读未返回或读取失败）：未知按不可执行处理。
  await panel.request({ kind: 'stage', path: 'a.txt' });
  assert.match(gitPanelNotice(states.at(-1)!, 'changes') ?? '', /工具链未登记/);
  panel.toolchain(true);
  assert.equal(gitPanelNotice(states.at(-1)!, 'changes'), undefined, 'registered: refusal no longer shown');
});

// 票 112：按 FilesPanel／useGitPanel 的接线组合面板与 Git 状态，面板端口的 refresh 即 followGitTree 的 panelChanged。
// 票 110：显示出来的 Git 状态经 `statusShown` 交给面板（useGitPanel 的 layout effect）。React 交出新状态与
// `await port.refresh()` 的续延谁先谁后不确定：`with` 在 Git 状态渲染时同步交给面板，先于续延；`after` 把渲染过的
// 状态按顺序攒下，在续延之后才交。
type Arrival = 'with' | 'after';
async function panelOverTree(t: TestContext, port: Pick<GitPanelPort, 'perform' | 'moved'>, arrival: Arrival = 'with') {
  const reads: Array<PromiseWithResolvers<GitTreeStatus>> = [];
  const shown = { git: {} as GitTreeView, panel: initialGitPanelState() };
  const rendered: Array<GitTreeStatus | undefined> = [];
  const panel = followGitPanel({ ...port, previewDiscard: noPreview, refresh: () => tree.panelChanged() }, (next) => {
    shown.panel = next;
  });
  const tree = followGitTree(
    () => {
      reads.push(Promise.withResolvers<GitTreeStatus>());
      return reads.at(-1)!.promise;
    },
    (next) => {
      shown.git = next;
      if (arrival === 'with') panel.statusShown(next.status);
      else rendered.push(next.status);
    },
    async () => {},
  );
  /** 让合并窗口过去，再交回宿主读到的状态。 */
  const read = async (status: GitTreeStatus) => {
    t.mock.timers.tick(75);
    reads.at(-1)!.resolve(status);
    await setImmediate();
    for (const status of rendered.splice(0)) panel.statusShown(status);
  };
  panel.attach('workspace');
  const attached = tree.attach('workspace');
  await read(stagedAndUnstaged);
  await attached;
  return { shown, tree, panel, reads, read };
}

test('after a panel operation the rows stay, and no operation starts until the reread shows the new status (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const results: Array<GitPanelRecord['result']> = [
    initialized.result,
    { ...initialized.result!, execution: { state: 'notStarted', detail: '项目工具链未登记或与登记不一致，未启动' } },
    {
      ...initialized.result!,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 1 },
        collection: { state: 'collected', forced: false },
      },
    },
  ];
  for (const result of results) {
    const performed: string[] = [];
    const { shown, panel, read } = await panelOverTree(t, {
      perform: async (_workspaceId, action) => {
        performed.push(action.kind);
        return { ...initialized, action, result };
      },
    });
    const running = panel.request({ kind: 'stage', path: 'partial.txt' });
    await setImmediate();
    t.mock.timers.tick(75);
    assert.equal(shown.git.status, stagedAndUnstaged, 'the shown status stays while the panel rereads');
    assert.equal(shown.panel.working, true, 'the controls stay disabled while the shown status predates the operation');
    assert.equal(
      gitStagingView(shown.git, 'workspace', 'deleted.txt', 'worktreeToIndex', shown.panel.working).disabled,
      true,
    );
    await panel.request({ kind: 'stage', path: 'deleted.txt' });
    assert.deepEqual(performed, ['stage'], 'no operation is based on the status from before the operation');

    const after = structuredClone(stagedAndUnstaged) as Extract<GitTreeStatus, { state: 'ready' }>;
    after.changes.unstaged = after.changes.unstaged.filter((change) => change.path !== 'partial.txt');
    await read(after);
    await running;
    assert.equal(shown.git.status, after, 'the new status replaces the shown one');
    assert.equal(shown.panel.working, false, 'operations are offered again on the new status');
    assert.equal(
      gitPanelNotice(shown.panel, 'changes'),
      gitPanelResultText({ ...initialized, action: { kind: 'stage', path: 'partial.txt' }, result }),
      'the result stays at the control that started it',
    );
  }
});

test('a switch result appears at the branch control once the reread shows the new branch, and buffers are rechecked after it (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let moved = 0;
  const switched: GitPanelRecord = {
    ...initialized,
    action: { kind: 'switchBranch', name: 'topic' },
    result: {
      ...initialized.result!,
      after: { state: 'known', position: { branch: 'topic', head: 'a'.repeat(40) } },
      movedFiles: true,
    },
  };
  const { shown, panel, read } = await panelOverTree(t, {
    perform: async () => switched,
    moved: async () => {
      moved++;
    },
  });
  const running = panel.request({ kind: 'switchBranch', name: 'topic' });
  await setImmediate();
  assert.equal(moved, 0, 'buffers are rechecked after the reread');
  const topic = structuredClone(stagedAndUnstaged) as Extract<GitTreeStatus, { state: 'ready' }>;
  topic.repository.head = { kind: 'branch', name: 'topic' };
  await read(topic);
  await running;
  assert.equal(shown.git.status, topic);
  assert.match(gitPanelNotice(shown.panel, 'branch') ?? '', /已完成/, 'shown at the branch picker');
  assert.equal(gitPanelNotice(shown.panel, 'panel'), undefined);
  assert.equal(moved, 1);
});

test('a failed reread after a panel operation hides the previous status and its result (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { shown, panel, read } = await panelOverTree(t, {
    perform: async (_workspaceId, action) => ({ ...initialized, action }),
  });
  const running = panel.request({ kind: 'stage', path: 'partial.txt' });
  await setImmediate();
  await read({ state: 'failed', detail: 'index unreadable' });
  await running;
  assert.deepEqual(shown.git.status, { state: 'failed', detail: 'index unreadable' });
  assert.deepEqual(gitFileActions(shown.git, 'workspace', 'deleted.txt'), [], 'no action on the old status');
  assert.equal(gitPanelNotice(shown.panel, 'changes'), undefined);
  assert.equal(shown.panel.working, false);
});

test('a reread that ends after switching Workspace leaves the new Workspace’s operation running (ticket 112)', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const elsewhere = Promise.withResolvers<GitPanelRecord>();
  const { shown, tree, panel, reads } = await panelOverTree(t, {
    perform: async (workspaceId, action) =>
      workspaceId === 'workspace' ? { ...initialized, action } : elsewhere.promise,
  });
  const running = panel.request({ kind: 'stage', path: 'partial.txt' });
  await setImmediate();
  t.mock.timers.tick(75);
  const reread = reads.at(-1)!;
  panel.attach('elsewhere');
  void tree.attach('elsewhere');
  void panel.request({ kind: 'init' });
  assert.deepEqual(shown.panel, { workspaceId: 'elsewhere', working: true });
  reread.resolve(stagedAndUnstaged);
  await running;
  assert.deepEqual(shown.panel, { workspaceId: 'elsewhere', working: true }, 'the old reread does not end it');
});

type ReadyStatus = Extract<GitTreeStatus, { state: 'ready' }>;
/** 与 `stagedAndUnstaged` 同一分支，分支指向 `commit`；`edit` 再改别的事实。 */
const onMain = (commit: string, edit: (status: ReadyStatus) => void = () => {}): GitTreeStatus => {
  const status = structuredClone(stagedAndUnstaged) as ReadyStatus;
  status.repository.branchCommit = commit;
  edit(status);
  return status;
};
const B = 'b'.repeat(40);
const C = 'c'.repeat(40);

/** 一次面板操作，它之后的重读读到 `after`。 */
async function operate(view: Awaited<ReturnType<typeof panelOverTree>>, action: GitPanelAction, after: GitTreeStatus) {
  const running = view.panel.request(action.kind === 'discard' ? { kind: 'discard', path: action.path } : action);
  await setImmediate();
  await view.read(after);
  await running;
}

/** 面板之外的一次重读（回到窗口、文件事件、Run 变化）读到 `status`。 */
async function rereadOutside(view: Awaited<ReturnType<typeof panelOverTree>>, status: GitTreeStatus) {
  const done = view.tree.reread();
  await view.read(status);
  await done;
}

const done = (action: GitPanelAction): GitPanelRecord => ({ ...initialized, action });

for (const arrival of ['with', 'after'] as const) {
  test(`a commit or reset on the same branch outside the panel removes the last result for good (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) }, arrival);
    await operate(view, { kind: 'commit', message: 'm' }, onMain(B));
    assert.match(gitPanelNotice(view.shown.panel, 'panel') ?? '', /已完成/, 'current on the status read after it');
    await rereadOutside(view, onMain(B));
    assert.match(gitPanelNotice(view.shown.panel, 'panel') ?? '', /已完成/, 'the same state read again');
    await rereadOutside(view, onMain(C));
    assert.equal(gitPanelNotice(view.shown.panel, 'panel'), undefined, 'an outside commit on the same branch');
    await rereadOutside(view, onMain(B));
    assert.equal(
      gitPanelNotice(view.shown.panel, 'panel'),
      undefined,
      'a reset back to where the result was does not bring it back',
    );
  });

  test(`a result removed by a failed Git read does not come back when the read recovers (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) }, arrival);
    await operate(view, { kind: 'stage', path: 'deleted.txt' }, onMain(B));
    assert.match(gitPanelNotice(view.shown.panel, 'changes') ?? '', /已完成/);
    await rereadOutside(view, { state: 'failed', detail: 'index unreadable' });
    assert.equal(gitPanelNotice(view.shown.panel, 'changes'), undefined, 'not shown while Git is unreadable');
    await rereadOutside(view, onMain(B));
    assert.equal(
      gitPanelNotice(view.shown.panel, 'changes'),
      undefined,
      'the read recovered on the same state, the earlier result stays gone',
    );
  });

  test(`a refusal caused by an index lock is removed once the lock is gone, not while only files change (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const lockedOut: GitPanelRecord['result'] = {
      ...initialized.result!,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 128 },
        collection: { state: 'collected', forced: false },
      },
      output: [
        {
          stream: 'stderr',
          data: [...new TextEncoder().encode("fatal: Unable to create '/repo/.git/index.lock': File exists.\n")],
        },
      ],
    };
    const view = await panelOverTree(
      t,
      {
        perform: async (_workspaceId, action) => ({
          ...done(action),
          result: action.kind === 'stage' ? lockedOut : initialized.result,
        }),
      },
      arrival,
    );
    const locked = (status: ReadyStatus) => {
      status.repository.indexLocked = true;
    };
    await operate(view, { kind: 'stage', path: 'deleted.txt' }, onMain(B, locked));
    assert.match(gitPanelNotice(view.shown.panel, 'changes') ?? '', /index\.lock': File exists/);
    await rereadOutside(
      view,
      onMain(B, (status) => {
        locked(status);
        status.changes.unstaged = [];
      }),
    );
    assert.match(
      gitPanelNotice(view.shown.panel, 'changes') ?? '',
      /File exists/,
      'only the files changed: the result is still current',
    );
    await rereadOutside(view, onMain(B));
    assert.equal(gitPanelNotice(view.shown.panel, 'changes'), undefined, 'the index lock is gone');
  });

  test(`a commit result is removed once a merge starts outside the panel (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) }, arrival);
    await operate(view, { kind: 'commit', message: 'm' }, onMain(B));
    assert.match(gitPanelNotice(view.shown.panel, 'panel') ?? '', /已完成/);
    await rereadOutside(
      view,
      onMain(B, (status) => {
        status.repository.operation = 'merge';
      }),
    );
    assert.equal(gitPanelNotice(view.shown.panel, 'panel'), undefined, 'a merge started');
  });

  test(`a result read in a directory that is not a repository stays while it is still not one (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const notRepository: GitTreeStatus = { state: 'notRepository', nested: [] };
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) }, arrival);
    await operate(view, { kind: 'init' }, notRepository);
    await rereadOutside(view, notRepository);
    assert.match(gitPanelNotice(view.shown.panel, 'panel') ?? '', /已完成/, 'still not a repository');
    await rereadOutside(view, onMain(B));
    assert.equal(gitPanelNotice(view.shown.panel, 'panel'), undefined, 'it became a repository outside the panel');

    await operate(view, { kind: 'commit', message: 'm' }, onMain(B));
    await rereadOutside(view, notRepository);
    assert.equal(gitPanelNotice(view.shown.panel, 'panel'), undefined, 'the repository went away outside the panel');
  });

  test(`a manual refresh removes the last result, and the read after it does not bring it back (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const view = await panelOverTree(t, { perform: async (_workspaceId, action) => done(action) }, arrival);
    await operate(view, { kind: 'createBranch', name: 'topic' }, onMain(B));
    assert.match(gitPanelNotice(view.shown.panel, 'branch') ?? '', /已完成/);
    const refreshed = view.tree.refresh();
    await view.read(onMain(B));
    await refreshed;
    assert.equal(gitPanelNotice(view.shown.panel, 'branch'), undefined, 'gone after the manual refresh');
  });

  test(`the blocking files of a refused switch go with its result (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const refused: GitPanelRecord['result'] = {
      ...initialized.result!,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 1 },
        collection: { state: 'collected', forced: false },
      },
      switchBlockers: ['a.txt'],
    };
    const view = await panelOverTree(
      t,
      { perform: async (_workspaceId, action) => ({ ...done(action), result: refused }) },
      arrival,
    );
    await operate(view, { kind: 'switchBranch', name: 'topic' }, onMain(B));
    assert.deepEqual(switchRefusalView(view.shown.panel).files, ['a.txt']);
    await rereadOutside(view, onMain(C));
    assert.equal(gitPanelNotice(view.shown.panel, 'branch'), undefined);
    assert.equal(switchRefusalView(view.shown.panel).hidden, true, 'the blocking files are part of the removed result');
  });

  test(`a refused call and a result without an end position are removed once HEAD moves too (ticket 110, status ${arrival} the reread)`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const thrown = await panelOverTree(
      t,
      {
        perform: async () => {
          throw new Error('record could not be saved');
        },
      },
      arrival,
    );
    await thrown.panel.request({ kind: 'commit', message: 'm' });
    assert.match(gitPanelNotice(thrown.shown.panel, 'panel') ?? '', /could not be saved/);
    await rereadOutside(thrown, stagedAndUnstaged);
    assert.match(
      gitPanelNotice(thrown.shown.panel, 'panel') ?? '',
      /could not be saved/,
      'without a reread the status shown at the time is the basis',
    );
    await rereadOutside(thrown, onMain(C));
    assert.equal(gitPanelNotice(thrown.shown.panel, 'panel'), undefined, 'HEAD moved after the refusal');

    const uncollected = await panelOverTree(
      t,
      {
        perform: async (_workspaceId, action) => ({
          ...done(action),
          result: { ...initialized.result!, after: { state: 'unavailable', detail: 'HEAD unreadable' } },
        }),
      },
      arrival,
    );
    await operate(uncollected, { kind: 'commit', message: 'm' }, onMain(B));
    assert.match(gitPanelNotice(uncollected.shown.panel, 'panel') ?? '', /HEAD 未采集/);
    await rereadOutside(uncollected, onMain(C));
    assert.equal(
      gitPanelNotice(uncollected.shown.panel, 'panel'),
      undefined,
      'a result whose end position was not collected goes once HEAD moves',
    );
  });
}
