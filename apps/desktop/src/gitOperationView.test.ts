import assert from 'node:assert/strict';
import { test } from 'node:test';
import type {
  BatchReview,
  GitInProgress,
  GitPanelAction,
  GitPanelRecord,
  GitTreeStatus,
  OpenFile,
} from '@durio/protocol';
import { gitOperationView, markerConfirm, openedText } from './gitOperationView.ts';
import { followGitPanel, type GitPanelPort, type GitPanelState } from './gitPanelView.ts';
import { gitChangesView } from './gitChangesView.ts';

const rebasing: GitInProgress = {
  operation: 'rebase',
  mergeMessage: null,
  continueUnavailable: null,
  abortUnavailable: null,
};

function record(action: GitPanelAction): GitPanelRecord {
  return {
    id: 'operation',
    workspaceId: 'workspace',
    action,
    startedAt: 1,
    before: null,
    result: {
      endedAt: 2,
      execution: {
        state: 'finished',
        exit: { kind: 'code', code: 0 },
        collection: { state: 'collected', forced: false },
      },
      output: [],
      after: { state: 'known', position: null },
      switchBlockers: [],
      switchBlockersUnread: null,
      // 宿主的判定：继续与中止会换掉工作区文件，标记为已解决不会。
      movedFiles: action.kind === 'continue' || action.kind === 'abort',
    },
  };
}

function following(port: Partial<GitPanelPort>, order: string[]) {
  const states: GitPanelState[] = [];
  const panel = followGitPanel(
    {
      perform: async (_workspaceId, action) => {
        order.push(`perform:${JSON.stringify(action)}`);
        return record(action);
      },
      previewDiscard: async () => {
        throw Error('no discard preview expected');
      },
      refresh: async () => void order.push('refresh'),
      moved: async () => void order.push('moved'),
      ...port,
    },
    (state) => states.push(state),
  );
  panel.attach('workspace');
  return { panel, states };
}

test('an in-progress operation offers continue and abort and shows why either is unavailable', () => {
  const view = gitOperationView(rebasing, false);
  assert.equal(view.hidden, false);
  assert.equal(view.title, '变基进行中');
  assert.deepEqual(view.continueAction, { kind: 'continue' });
  assert.equal(view.continueReason, '');
  assert.deepEqual(view.abortConfirm?.action, { kind: 'abort' });
  assert.equal(view.abortReason, '');

  const unresolved = gitOperationView({ ...rebasing, continueUnavailable: '整个仓库仍有 2 个未解决的合并冲突' }, false);
  assert.equal(unresolved.continueAction, undefined, 'continuing waits for every conflict');
  assert.equal(unresolved.continueReason, '整个仓库仍有 2 个未解决的合并冲突');
  assert.deepEqual(unresolved.abortConfirm?.action, { kind: 'abort' }, 'aborting stays possible');

  const writing = gitOperationView(
    { ...rebasing, abortUnavailable: 'Agent 或恢复正在写入这个 Workspace，暂不能中止' },
    false,
  );
  assert.equal(writing.abortConfirm, undefined);
  assert.equal(writing.abortReason, 'Agent 或恢复正在写入这个 Workspace，暂不能中止');

  const busy = gitOperationView(rebasing, true);
  assert.equal(busy.continueAction, undefined);
  assert.equal(busy.abortConfirm, undefined);
  assert.equal(gitOperationView({ ...rebasing, operation: null }, false).hidden, true);
  assert.equal(gitOperationView(undefined, false).hidden, true);
  const merging = gitOperationView(
    { ...rebasing, operation: 'merge', continueUnavailable: '合并在 CommitBox 提交即完成' },
    false,
  );
  assert.equal(merging.title, '合并进行中');
  assert.equal(merging.continueAction, undefined);
  assert.match(merging.continueReason, /CommitBox/);
});

test('aborting names what will be lost, runs nothing when cancelled and aborts once after confirmation', async () => {
  const confirm = gitOperationView({ ...rebasing, operation: 'cherryPick' }, false).abortConfirm;
  assert.match(confirm?.text ?? '', /工作区与 index 将回到 Cherry-pick 开始前/);
  assert.match(confirm?.text ?? '', /解决结果.*丢失/);
  assert.match(confirm?.text ?? '', /不会自动建立检查点/);
  const order: string[] = [];
  const { panel, states } = following({}, order);
  panel.ask(confirm);
  assert.equal(states.at(-1)?.confirm, confirm, 'the confirmation is shown first');
  assert.deepEqual(order, []);
  panel.cancel();
  assert.equal(states.at(-1)?.confirm, undefined);
  assert.deepEqual(order, [], 'cancelling runs no Git operation');
  panel.ask(confirm);
  await panel.continue();
  assert.deepEqual(order, ['perform:{"kind":"abort"}', 'refresh', 'moved'], 'the moved files are rechecked');
  assert.equal(states.at(-1)?.confirm, undefined);
  await panel.continue();
  assert.equal(order.length, 3, 'one confirmation aborts once');
});

test('continuing runs at once and rechecks the files git changed', async () => {
  const order: string[] = [];
  const { panel } = following({}, order);
  await panel.request(gitOperationView(rebasing, false).continueAction);
  assert.deepEqual(order, ['perform:{"kind":"continue"}', 'refresh', 'moved']);
});

test('marking resolved warns about remaining conflict markers and needs an explicit confirmation', async () => {
  const marked = '<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> topic\n';
  const disk: Record<string, string | null> = { 'marked.txt': marked, 'clean.txt': 'resolved\n', 'gone.txt': null };
  const order: string[] = [];
  const { panel, states } = following(
    {
      inspect: async (path) => {
        order.push(`inspect:${path}`);
        return disk[path] ?? null;
      },
    },
    order,
  );
  await panel.request({ kind: 'markResolved', path: 'marked.txt' });
  assert.deepEqual(order, ['inspect:marked.txt'], 'a file that still has markers is not staged yet');
  assert.match(states.at(-1)?.confirm?.text ?? '', /「marked.txt」仍含冲突标记/);
  assert.equal(states.at(-1)?.working, false);
  await panel.continue();
  assert.deepEqual(order, ['inspect:marked.txt', 'perform:{"kind":"markResolved","path":"marked.txt"}', 'refresh']);

  order.length = 0;
  await panel.request({ kind: 'markResolved', path: 'clean.txt' });
  await panel.request({ kind: 'markResolved', path: 'gone.txt' });
  assert.deepEqual(
    order,
    [
      'inspect:clean.txt',
      'perform:{"kind":"markResolved","path":"clean.txt"}',
      'refresh',
      'inspect:gone.txt',
      'perform:{"kind":"markResolved","path":"gone.txt"}',
      'refresh',
    ],
    'resolved and deleted files are marked without a warning and without rechecking buffers',
  );
  order.length = 0;
  await panel.request({ kind: 'continue' });
  assert.deepEqual(
    order,
    ['perform:{"kind":"continue"}', 'refresh', 'moved'],
    'only marking resolved reads the file first',
  );
  assert.equal(markerConfirm('clean.txt', 'resolved\n'), undefined);
  assert.equal(markerConfirm('gone.txt', null), undefined);
  assert.deepEqual(markerConfirm('marked.txt', marked)?.action, { kind: 'markResolved', path: 'marked.txt' });
});

test('the marker check reads the text on disk and treats deleted or non-text files as having no markers', () => {
  const opened = (content: Extract<OpenFile, { outcome: 'opened' }>['file']['content']): OpenFile => ({
    outcome: 'opened',
    file: {
      path: '/repo/a.txt',
      target: '/repo/a.txt',
      inWorkspace: 'a.txt',
      version: { sha256: 'v', size: 1 },
      content,
    },
  });
  assert.equal(
    openedText(opened({ kind: 'text', text: 'disk\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null })),
    'disk\n',
  );
  assert.equal(openedText(opened({ kind: 'binary' })), null);
  assert.equal(
    openedText({
      outcome: 'notOpened',
      path: '/repo/gone.txt',
      reason: { kind: 'unreadable', problem: { kind: 'missing', detail: 'gone' } },
    }),
    null,
  );
});

test('conflict rows offer marking resolved and only hint when the file still awaits review', () => {
  const status: GitTreeStatus = {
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
      operation: 'merge',
      indexLocked: false,
    },
    entries: [],
    nested: [],
    changes: {
      staged: [],
      unstaged: [],
      untracked: [],
      conflicts: [
        { path: 'pending.txt', kind: 'bothModified', binary: false },
        { path: 'gone.txt', kind: 'deletedByThem', binary: false },
      ],
    },
  };
  const batch = {
    files: [{ path: 'pending.txt', review: { state: 'pending', superseded: null } }],
  } as unknown as BatchReview;
  const rows = gitChangesView(status, [batch]).groups[0]?.rows ?? [];
  const [pending, gone] = rows;
  assert.deepEqual(pending?.resolve?.action, { kind: 'markResolved', path: 'pending.txt' });
  assert.match(pending?.resolve?.hint ?? '', /待审阅.*不会接受/);
  assert.deepEqual(
    gone?.resolve?.action,
    { kind: 'markResolved', path: 'gone.txt' },
    'deleted files can be marked too',
  );
  assert.equal(gone?.resolve?.hint, '');
});

test('a confirmation opens only for an action in the attached Workspace while no Git operation runs', async () => {
  const confirm = gitOperationView(rebasing, false).abortConfirm;
  const order: string[] = [];
  let finish: (record: GitPanelRecord) => void = () => {};
  const { panel, states } = following(
    {
      perform: (_workspaceId, action) => {
        order.push(`perform:${action.kind}`);
        return new Promise((resolve) => (finish = resolve));
      },
    },
    order,
  );
  const shown = states.length;
  panel.ask(undefined);
  assert.equal(states.length, shown, 'nothing to confirm changes nothing');
  const running = panel.request({ kind: 'continue' });
  assert.equal(states.at(-1)?.working, true);
  panel.ask(confirm);
  assert.equal(states.at(-1)?.confirm, undefined, 'no confirmation while an operation runs');
  assert.equal(states.at(-1)?.working, true);
  finish(record({ kind: 'continue' }));
  await running;
  panel.attach(undefined);
  panel.ask(confirm);
  assert.equal(states.at(-1)?.confirm, undefined, 'no confirmation without a Workspace');
});
