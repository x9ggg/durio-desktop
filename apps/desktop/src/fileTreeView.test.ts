// 票 52：文件树的懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。宿主替身立即应答，列出结果与操作
// 结果由测试设定；断言只看树的状态、发给宿主的请求与对编辑器的影响。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  BatchDeleteOutcome,
  BatchDeleteRequest,
  BatchMoveOutcome,
  BatchMoveRequest,
  BusyFiles,
  DirectoryState,
  EntryKind,
  FileOperation,
  FileOperationOutcome,
  GitTreeStatus,
  ListDirectory,
  ProjectView,
  TreeEntry,
  WorkspaceView,
} from '@durio/protocol';
import {
  buildFileTreeMenuItems,
  crossesGitRepositoryBoundary,
  defaultMoveCandidateIndex,
  dialogView,
  directoryBoundary,
  dragItemsForRow,
  dropTargetOf,
  filesPanelView,
  foldSelectedItems,
  followTree,
  gitRowsForTree,
  isMultiRootTree,
  moveTargetCandidates,
  nextTreeMenuState,
  resolveContextMenuRow,
  normalizeTargetDir,
  noticeText,
  outcomeText,
  resolveMoveDialogSubmission,
  rootHeaderText,
  sameGitRepository,
  selectedEntries,
  selectedItemKeys,
  selectedTarget,
  treeNodeKey,
  treeRows,
  workspaceRootLabels,
  workspaceTarget,
  type Row,
  type TreeState,
} from './fileTreeView.ts';
import { foldBatchFileItems } from './fileTreeBatch.ts';
import { followEditor, tabsView, unsavedUnder, type EditorState, type Move, type Snapshot } from './editorView.ts';

const entry = (path: string, kind: EntryKind = 'file', ignored = false): TreeEntry => ({
  name: path.slice(path.lastIndexOf('/') + 1),
  path,
  kind,
  ignored,
  object: `obj:${path}`,
});
const listed = (path: string, entries: TreeEntry[], total = entries.length, unnamed = 0): ListDirectory => ({
  outcome: 'listed',
  path,
  entries,
  total,
  unnamed,
});

/** 立即应答的宿主替身。`dirs` 是各目录此刻的列出结果，`outcome` 决定操作结果。 */
function bench() {
  const dirs = new Map<string, ListDirectory>();
  const calls = {
    lists: [] as string[],
    operations: [] as FileOperation[],
    opened: [] as string[],
    moved: [] as Move[],
    removed: [] as string[],
  };
  const results = {
    outcome: (op: FileOperation): FileOperationOutcome | Promise<FileOperationOutcome> => done(op),
    unsaved: [] as string[],
    /** durio 此刻正在修改的文件（票 61）。 */
    busy: [] as string[],
  };
  const states: TreeState[] = [];
  const tree = followTree(
    {
      list: async (path) => {
        calls.lists.push(path);
        return dirs.get(path) ?? listed(path, []);
      },
      perform: async (operation) => {
        calls.operations.push(operation);
        return results.outcome(operation);
      },
      busy: async (workspaceId): Promise<BusyFiles> => ({ workspaceId, paths: results.busy }),
    },
    {
      open: async (path) => void calls.opened.push(path),
      moved: async (move) => void calls.moved.push(move),
      removed: async (absolute) => void calls.removed.push(absolute),
      unsaved: () => results.unsaved,
    },
    (s) => states.push(s),
  );
  const last = () => states.at(-1)!;
  const rows = () => treeRows(last());
  const shown = () =>
    rows().map((r) => (r.kind === 'entry' ? `${'  '.repeat(r.depth)}${r.name}` : `${'  '.repeat(r.depth)}! ${r.text}`));
  return { tree, dirs, calls, results, last, rows, shown, states };
}

/** 新建、改名的完成结果：新位置（相对与绝对）；改名带原绝对路径。 */
function done(op: FileOperation): FileOperationOutcome {
  switch (op.kind) {
    case 'createFile':
    case 'createDirectory': {
      const path = op.parent ? `${op.parent}/${op.name}` : op.name;
      return { outcome: 'done', path, absolute: `/ws/${path}`, previous: null };
    }
    case 'rename': {
      const parent = op.path.includes('/') ? op.path.slice(0, op.path.lastIndexOf('/') + 1) : '';
      const path = `${parent}${op.name}`;
      return { outcome: 'done', path, absolute: `/ws/${path}`, previous: `/ws/${op.path}` };
    }
    case 'move': {
      const name = op.path.slice(op.path.lastIndexOf('/') + 1);
      const path = op.targetDir ? `${op.targetDir}/${name}` : name;
      return { outcome: 'done', path, absolute: `/ws/${path}`, previous: `/ws/${op.path}` };
    }
    case 'delete':
      return { outcome: 'done', path: op.path, absolute: `/ws/${op.path}`, previous: null };
  }
}

async function attached() {
  const b = bench();
  b.dirs.set('', listed('', [entry('dir', 'directory'), entry('src', 'directory'), entry('a.txt')]));
  b.dirs.set('src', listed('src', [entry('src/app.ts'), entry('src/util.ts')]));
  b.dirs.set('dir', listed('dir', [entry('dir/sub', 'directory'), entry('dir/x.ts')]));
  b.dirs.set('dir/sub', listed('dir/sub', [entry('dir/sub/y.ts')]));
  await b.tree.attach('w1', '/ws');
  return b;
}

const entryRow = (rows: Row[], path: string) => {
  const row = rows.find((r) => r.kind === 'entry' && r.path === path);
  assert.ok(row && row.kind === 'entry', `${path} is shown`);
  return row;
};

// —— 列出 ——

test('attaching lists the root, and folders are listed only when expanded', async () => {
  const b = await attached();
  assert.deepEqual(b.calls.lists, ['']);
  assert.deepEqual(b.shown(), ['dir', 'src', 'a.txt']);

  await b.tree.toggle('src');
  assert.deepEqual(b.shown(), ['dir', 'src', '  app.ts', '  util.ts', 'a.txt']);
  assert.equal(entryRow(b.rows(), 'src').expanded, true);

  await b.tree.toggle('src');
  assert.deepEqual(b.shown(), ['dir', 'src', 'a.txt'], 'collapsing hides the children');
  await b.tree.toggle('src');
  assert.deepEqual(b.calls.lists, ['', 'src', 'src'], 'expanding again reads the folder again');
});

test('ignored entries are marked and folders, ignored or not, start collapsed', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('node_modules', 'directory', true), entry('debug.log', 'file', true)]));
  await b.tree.attach('w1', '/ws');

  const rows = b.rows();
  assert.equal(entryRow(rows, 'node_modules').entry.ignored, true);
  assert.equal(entryRow(rows, 'node_modules').expanded, false);
  assert.deepEqual(b.calls.lists, ['']);
});

test('a folder that shows only part of its entries says how many there are, and unnamed entries are counted', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('a.txt')], 2_005, 2));
  await b.tree.attach('w1', '/ws');

  assert.deepEqual(b.shown(), ['a.txt', '! 只显示前 1 项，共 2005 项', '! 2 项的名称不是 UTF-8，未显示']);
});

test('a folder that cannot be listed says why in place', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('locked', 'directory')]));
  b.dirs.set('locked', {
    outcome: 'notListed',
    path: 'locked',
    reason: { kind: 'unreadable', problem: { kind: 'permissionDenied', detail: 'EACCES' } },
  });
  await b.tree.attach('w1', '/ws');
  await b.tree.toggle('locked');

  assert.deepEqual(b.shown(), ['locked', '  ! 没有文件权限（EACCES）。']);
  const note = b.rows()[1]!;
  assert.equal(note.kind === 'note' && note.tone, 'err');
});

test('without a workspace nothing is listed', async () => {
  const b = bench();
  await b.tree.attach(undefined, undefined);
  assert.deepEqual(b.calls.lists, []);
  assert.deepEqual(b.rows(), []);
});

test('activating a file opens it in the editor and activating a folder toggles it', async () => {
  const b = await attached();
  await b.tree.activate(entry('a.txt'));
  await b.tree.activate(entry('src', 'directory'));

  assert.deepEqual(b.calls.opened, ['a.txt']);
  assert.equal(b.last().selected, 'src');
  assert.equal(entryRow(b.rows(), 'src').expanded, true);
});

// —— 新建、重命名与删除 ——

test('creating a file in the selected folder lists it again, then selects and opens the new file', async () => {
  const b = await attached();
  await b.tree.toggle('src');
  b.tree.select('src/app.ts');
  b.tree.startCreate('createFile');
  assert.deepEqual(b.last().dialog, { kind: 'createFile', parent: 'src' }, 'a file selected means its folder');
  assert.deepEqual(dialogView(b.last()), {
    title: '在 src 中新建文件',
    text: '',
    confirm: '新建',
    cancel: '取消',
    value: '',
    role: 'dialog',
    input: true,
    problem: '',
  });
  b.dirs.set('src', listed('src', [entry('src/app.ts'), entry('src/new.ts'), entry('src/util.ts')]));

  await b.tree.submit('new.ts');

  assert.deepEqual(b.calls.operations, [{ kind: 'createFile', parent: 'src', name: 'new.ts' }]);
  assert.deepEqual(b.calls.lists.slice(-1), ['src']);
  assert.equal(b.last().dialog, undefined);
  assert.equal(b.last().selected, 'src/new.ts');
  assert.deepEqual(b.calls.opened, ['src/new.ts']);
  assert.deepEqual(b.last().notice, { tone: 'ok', text: '已新建 src/new.ts' });
});

test('creating at the root without a selection, and a new folder is expanded', async () => {
  const b = await attached();
  b.tree.startCreate('createDirectory');
  assert.deepEqual(dialogView(b.last())?.title, '在根目录中新建文件夹');

  await b.tree.submit('docs');

  assert.deepEqual(b.calls.operations, [{ kind: 'createDirectory', parent: '', name: 'docs' }]);
  assert.ok(b.last().expanded.includes('docs'));
  assert.deepEqual(b.calls.lists.slice(-2), ['', 'docs']);
  assert.deepEqual(b.calls.opened, []);
});

test('an existing name keeps the dialog open with the reason and nothing is claimed as done', async () => {
  const b = await attached();
  b.results.outcome = () => ({ outcome: 'exists', path: 'a.txt' });
  b.tree.startCreate('createFile');
  const before = b.calls.lists.length;

  await b.tree.submit('a.txt');

  assert.equal(b.last().dialog?.problem, 'a.txt 已存在，没有覆盖。请换一个名称。');
  assert.equal(b.last().notice, undefined);
  assert.deepEqual(b.calls.opened, []);
  assert.deepEqual(b.calls.lists.slice(before), [''], 'the folder is listed again to show what is on disk');
});

test('renaming sends the listed object, then open tabs and expanded folders follow the new name', async () => {
  const b = await attached();
  await b.tree.toggle('dir');
  await b.tree.toggle('dir/sub');
  b.tree.select('dir');
  b.tree.startRename();
  assert.deepEqual(dialogView(b.last()), {
    title: '重命名 dir',
    text: '',
    confirm: '重命名',
    cancel: '取消',
    value: 'dir',
    role: 'dialog',
    input: true,
    problem: '',
  });
  b.dirs.set('', listed('', [entry('lib', 'directory'), entry('src', 'directory'), entry('a.txt')]));
  b.dirs.set('lib', listed('lib', [entry('lib/sub', 'directory'), entry('lib/x.ts')]));
  b.dirs.set('lib/sub', listed('lib/sub', [entry('lib/sub/y.ts')]));

  await b.tree.submit('lib');

  assert.deepEqual(b.calls.operations, [{ kind: 'rename', path: 'dir', object: 'obj:dir', name: 'lib' }]);
  assert.deepEqual(b.calls.moved, [{ from: '/ws/dir', to: '/ws/lib', fromPath: 'dir', toPath: 'lib' }]);
  assert.equal(b.last().selected, 'lib');
  assert.deepEqual(b.shown(), ['lib', '  sub', '    y.ts', '  x.ts', 'src', 'a.txt']);
  assert.deepEqual(b.last().notice, { tone: 'ok', text: '已将 dir 重命名为 lib' });
});

test('deleting asks first, naming unsaved tabs, then moves to the trash and checks the open tabs', async () => {
  const b = await attached();
  await b.tree.toggle('dir');
  b.tree.select('dir');
  b.results.unsaved = ['dir/x.ts'];
  b.tree.startDelete();

  const view = dialogView(b.last())!;
  assert.equal(view.title, '删除 dir？');
  assert.match(view.text, /移到废纸篓.*可在访达中恢复/);
  assert.match(view.text, /dir\/x\.ts 有未保存的修改.*保留在标签中/);
  assert.equal(view.confirm, '移到废纸篓');
  assert.deepEqual([view.role, view.input], ['alertdialog', false], 'a confirmation, not a name input');
  assert.deepEqual(b.calls.operations, [], 'nothing happens before the confirmation');
  b.dirs.set('', listed('', [entry('src', 'directory'), entry('a.txt')]));

  await b.tree.confirmDelete();

  assert.deepEqual(b.calls.operations, [{ kind: 'delete', path: 'dir', object: 'obj:dir' }]);
  assert.deepEqual(b.calls.removed, ['/ws/dir']);
  assert.deepEqual(b.shown(), ['src', 'a.txt']);
  assert.ok(!b.last().expanded.includes('dir'));
  assert.equal(b.last().selected, undefined);
  assert.deepEqual(b.last().notice, { tone: 'ok', text: '已将 dir 移到废纸篓（可在访达中恢复）' });
});

test('a changed object, an outside target, a refusal or a failure is reported and the folder is listed again', async () => {
  const outcomes: Array<[FileOperationOutcome, RegExp]> = [
    [{ outcome: 'changed', path: 'a.txt' }, /a\.txt 在列出后已变化，没有操作/],
    [{ outcome: 'outsideWorkspace', path: '/elsewhere/x' }, /\/elsewhere\/x 不在当前工作目录内，没有操作/],
    [{ outcome: 'refused', reason: { kind: 'controlData' } }, /没有操作：这是 durio 应用数据区/],
    [
      { outcome: 'refused', reason: { kind: 'notRecorded', detail: 'disk full' } },
      /没有操作：没能先登记这次写入，所以没有写入（disk full）/,
    ],
    [
      { outcome: 'failed', problem: { kind: 'permissionDenied', detail: 'EACCES' } },
      /操作失败：没有文件权限（EACCES）/,
    ],
  ];
  for (const [outcome, text] of outcomes) {
    const b = await attached();
    b.results.outcome = () => outcome;
    b.tree.select('a.txt');
    b.tree.startDelete();
    const before = b.calls.lists.length;

    await b.tree.confirmDelete();

    assert.match(b.last().dialog?.problem ?? '', text);
    assert.deepEqual(b.calls.removed, []);
    assert.equal(b.calls.lists.length, before + 1);
  }
});

test('a host error is reported and not shown as done', async () => {
  const b = await attached();
  b.results.outcome = () => Promise.reject(new Error('ipc down'));
  b.tree.startCreate('createFile');

  await b.tree.submit('x.ts');

  assert.match(b.last().dialog?.problem ?? '', /无法联系宿主.*ipc down/);
  assert.equal(b.last().working, false);
});

test('cancel closes the dialog, and rename or delete without a selection does nothing', async () => {
  const b = await attached();
  b.tree.startRename();
  b.tree.startDelete();
  assert.equal(b.last().dialog, undefined);
  b.tree.startCreate('createFile');
  b.tree.cancel();
  assert.equal(b.last().dialog, undefined);
  await b.tree.submit('x');
  await b.tree.confirmDelete();
  assert.deepEqual(b.calls.operations, []);
});

// —— 磁盘事件 ——

test('a file event lists again the shown folders it touches, and a resync lists every shown folder', async () => {
  const b = await attached();
  await b.tree.toggle('src');
  const since = () => b.calls.lists.splice(0);
  since();

  await b.tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/src/app.ts'] });
  assert.deepEqual(since(), ['src']);

  await b.tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/src'] });
  assert.deepEqual(since().sort(), ['', 'src']);

  await b.tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/dir/x.ts', '/elsewhere/a'] });
  assert.deepEqual(since(), [], 'folders that are not shown and paths outside are not listed');

  await b.tree.fileEvent({ kind: 'changed', workspaceId: 'w2', paths: ['/ws/src/app.ts'] });
  assert.deepEqual(since(), [], 'another workspace is ignored');

  await b.tree.fileEvent({ kind: 'resync', workspaceId: 'w1', cause: { kind: 'started' } });
  assert.deepEqual(since().sort(), ['', 'src']);
});

test('switching workspaces starts the tree afresh', async () => {
  const b = await attached();
  await b.tree.toggle('src');
  b.tree.select('src');

  await b.tree.attach('w2', '/other');

  assert.deepEqual(b.last().expanded, ['']);
  assert.equal(b.last().selected, undefined);
  assert.deepEqual(b.calls.lists.slice(-1), ['']);
});

// —— 组件只按这些结果渲染 ——

test('the dialog confirms by its kind, Escape cancels, and only entries respond to a click', async () => {
  const b = await attached();
  b.tree.startCreate('createFile');
  await b.tree.confirm('  spaced.ts  ');
  assert.deepEqual(b.calls.operations.at(-1), { kind: 'createFile', parent: '', name: 'spaced.ts' });

  b.tree.select('a.txt');
  b.tree.startDelete();
  b.tree.key('Enter');
  assert.equal(b.last().dialog?.kind, 'delete', 'other keys leave the dialog open');
  await b.tree.confirm('ignored');
  assert.deepEqual(b.calls.operations.at(-1), { kind: 'delete', path: 'a.txt', object: 'obj:a.txt' });

  b.tree.startCreate('createFile');
  b.tree.key('Escape');
  assert.equal(b.last().dialog, undefined);

  const rows = b.rows();
  await b.tree.activateRow(rows.find((r) => r.kind === 'entry' && r.path === 'src')!);
  assert.equal(entryRow(b.rows(), 'src').expanded, true);
  const before = b.calls.lists.length;
  await b.tree.activateRow({
    kind: 'note',
    key: 'x',
    depth: 0,
    text: 'note',
    mark: '',
    tone: 'active',
    selected: false,
    expanded: undefined,
    busy: false,
  });
  assert.equal(b.calls.lists.length, before, 'a note row does nothing');
});

test('rows carry what the component shows: marks, tones and expansion only for folders', async () => {
  const b = bench();
  b.dirs.set(
    '',
    listed('', [
      entry('lib', 'directory'),
      entry('dist', 'directory', true),
      entry('a.ts'),
      entry('link', 'link'),
      entry('pipe', 'other'),
    ]),
  );
  await b.tree.attach('w1', '/ws');
  await b.tree.toggle('lib');

  const view = b.rows().map((r) => [r.text, r.mark, r.tone, r.expanded]);
  assert.deepEqual(view, [
    ['lib', '▾', 'primary', true],
    ['dist', '▸', 'faint', false],
    ['a.ts', ' ', 'primary', undefined],
    ['link', '↪', 'primary', undefined],
    ['pipe', '·', 'primary', undefined],
  ]);
  assert.equal(noticeText(b.last()), '');
});

test('the panel shows a page only for a usable workspace, and follows only an available folder', async () => {
  const b = await attached();
  assert.deepEqual(filesPanelView(b.last(), 'tree'), { enabled: true, tree: true, search: false });
  assert.deepEqual(filesPanelView(b.last(), 'search'), { enabled: true, tree: false, search: true });
  assert.deepEqual(filesPanelView(bench().last(), 'tree'), { enabled: false, tree: false, search: false });

  const view = (state: string) => ({ workspace: { id: 'w1', rootPath: '/ws' }, directory: { state } });
  assert.deepEqual(workspaceTarget(view('available')), { id: 'w1', root: '/ws' });
  assert.deepEqual(workspaceTarget(view('unavailable')), { id: undefined, root: undefined });
  assert.deepEqual(workspaceTarget(null), { id: undefined, root: undefined });
});

// —— 变异引出的边界 ——

test('confirming without a dialog and renaming a selection whose folder is not shown do nothing', async () => {
  const b = await attached();
  await b.tree.confirm('x');
  b.tree.select('dir/x.ts');
  b.tree.startRename();
  assert.equal(b.last().dialog, undefined, 'dir is not expanded, so dir/x.ts is not a listed entry');
  assert.deepEqual(b.calls.operations, []);
});

test('the tree is marked working while the host performs an operation, and only the selected row is selected', async () => {
  const b = await attached();
  let during: TreeState | undefined;
  b.results.outcome = (op) => {
    during = b.last();
    return done(op);
  };
  b.tree.select('a.txt');
  b.tree.startCreate('createFile');
  await b.tree.submit('n.ts');
  assert.equal(during?.working, true);
  assert.equal(b.last().working, false);

  b.tree.select('src');
  assert.deepEqual(
    b.rows().map((r) => [r.key, r.selected]),
    [
      ['dir', false],
      ['src', true],
      ['a.txt', false],
    ],
  );
});

test('one unnamed entry is reported too, and note rows are never selected', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('a.txt')], 1, 1));
  await b.tree.attach('w1', '/ws');
  assert.deepEqual(b.shown(), ['a.txt', '! 1 项的名称不是 UTF-8，未显示']);
  assert.equal(b.rows()[1]!.selected, false);
});

// —— durio 正在修改的文件（票 52 交接、票 61）——

test('a file durio is writing carries a busy mark that follows the host, and only for the current workspace', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('src', 'directory'), entry('a.txt')]));
  b.dirs.set('src', listed('src', [entry('src/app.ts'), entry('src/util.ts')]));
  b.results.busy = ['src/app.ts'];
  await b.tree.attach('w1', '/ws');
  await b.tree.toggle('src');
  const busy = () => b.rows().flatMap((r) => (r.kind === 'entry' && r.busy ? [r.path] : []));

  assert.deepEqual(busy(), ['src/app.ts'], 'what the host reports when the tree attaches');
  b.tree.busyChanged({ workspaceId: 'w2', paths: ['a.txt'] });
  assert.deepEqual(busy(), ['src/app.ts'], 'another workspace changes nothing here');
  b.tree.busyChanged({ workspaceId: 'w1', paths: ['a.txt'] });
  assert.deepEqual(busy(), ['a.txt']);
  b.tree.busyChanged({ workspaceId: 'w1', paths: [] });
  assert.deepEqual(busy(), []);
});

test('renaming, deleting or creating over a file durio is writing warns first; waiting does nothing, going ahead performs it', async () => {
  const b = await attached();
  await b.tree.toggle('src');
  b.tree.busyChanged({ workspaceId: 'w1', paths: ['src/app.ts', 'src/new.ts'] });

  b.tree.select('src/app.ts');
  b.tree.startRename();
  await b.tree.confirm('main.ts');
  assert.deepEqual(b.calls.operations, [], 'nothing is renamed before the user decides');
  const warned = dialogView(b.last())!;
  assert.match(warned.text, /durio 正在修改此文件（src\/app\.ts）/);
  assert.match(warned.text, /执行后 Agent 的下一步会重新核对/);
  assert.equal(warned.confirm, '仍执行');
  assert.equal(warned.cancel, '等待');
  await b.tree.confirm('main.ts');
  assert.deepEqual(b.calls.operations, [
    { kind: 'rename', path: 'src/app.ts', object: 'obj:src/app.ts', name: 'main.ts' },
  ]);

  b.tree.select('src');
  b.tree.startDelete();
  await b.tree.confirm('');
  assert.equal(b.calls.operations.length, 1, 'a folder holding a busy file warns too');
  assert.match(dialogView(b.last())!.text, /^durio 正在修改此文件（src\/app\.ts）.*会移到废纸篓/);
  b.tree.cancel();
  assert.equal(dialogView(b.last()), undefined, 'waiting closes the dialog');
  assert.equal(b.calls.operations.length, 1, 'and performs nothing');

  b.tree.select('src/util.ts');
  b.tree.startCreate('createFile');
  await b.tree.confirm('new.ts');
  assert.equal(b.calls.operations.length, 1, 'creating where durio is writing warns');
  await b.tree.confirm('new.ts');
  assert.deepEqual(b.calls.operations.at(-1), { kind: 'createFile', parent: 'src', name: 'new.ts' });

  b.tree.select('a.txt');
  b.tree.startRename();
  await b.tree.confirm('b.txt');
  assert.equal(b.calls.operations.length, 3, 'a file durio is not writing is renamed at once');
  assert.equal(dialogView({ ...b.last(), dialog: { kind: 'rename', entry: entry('a.txt') } })!.cancel, '取消');
});

test('a busy list that cannot be read or answers for another workspace leaves the tree unmarked, and notes are never busy', async () => {
  const b = bench();
  b.dirs.set('', listed('', [entry('a.txt')], 3, 1));
  const calls: string[] = [];
  const failing = followTree(
    {
      list: async (path) => b.dirs.get(path) ?? listed(path, []),
      perform: async (op) => done(op),
      busy: async (workspaceId) => {
        calls.push(workspaceId);
        if (workspaceId === 'w1') throw new Error('host gone');
        return { workspaceId: 'w-other', paths: ['a.txt'] };
      },
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (state) => b.states.push(state),
  );

  await failing.attach('w1', '/ws');
  assert.deepEqual(b.states.at(-1)!.busy, [], 'a failed read marks nothing and the tree stays usable');
  assert.equal(b.states.at(-1)!.listings['']?.kind, 'listed');
  await failing.attach('w2', '/ws2');
  assert.deepEqual(b.states.at(-1)!.busy, [], 'an answer for another workspace is not taken');
  assert.deepEqual(calls, ['w1', 'w2']);

  failing.busyChanged({ workspaceId: 'w2', paths: ['a.txt'] });
  const notes = treeRows(b.states.at(-1)!).filter((r) => r.kind === 'note');
  assert.equal(notes.length, 2);
  assert.ok(
    notes.every((r) => !r.busy),
    'a note row never carries the busy mark',
  );
});

// —— F-H4: Workspace epoch 与列出请求保序 ——

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('F-H4: slow list and busy responses from Workspace A never overwrite Workspace B', async () => {
  const w1List = deferred<ListDirectory>();
  const w2List = deferred<ListDirectory>();
  const busyCalls: string[] = [];
  const states: TreeState[] = [];
  let listCount = 0;

  const tree = followTree(
    {
      list: () => {
        listCount += 1;
        return listCount === 1 ? w1List.promise : w2List.promise;
      },
      perform: async (op) => done(op),
      busy: async (workspaceId) => {
        busyCalls.push(workspaceId);
        return { workspaceId, paths: ['from-busy.ts'] };
      },
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (s) => states.push(s),
  );

  const attach1 = tree.attach('w1', '/ws1');
  const attach2 = tree.attach('w2', '/ws2');
  w2List.resolve(listed('', [entry('b-only.ts')]));
  await attach2;
  assert.deepEqual(
    treeRows(states.at(-1)!).map((r) => r.text),
    ['b-only.ts'],
  );

  w1List.resolve(listed('', [entry('a-stale.ts')]));
  await attach1;
  assert.equal(states.at(-1)!.workspaceId, 'w2');
  assert.deepEqual(
    treeRows(states.at(-1)!).map((r) => r.text),
    ['b-only.ts'],
    'Workspace A listing must not overwrite Workspace B',
  );
  assert.deepEqual(busyCalls, ['w2'], 'stale attach for w1 must not even fetch busy after switching to w2');
});

test('F-H4: slow file operations from Workspace A never mutate Workspace B dialog, notice, tree or editor', async () => {
  const opDone = deferred<FileOperationOutcome>();
  const opFail = deferred<FileOperationOutcome>();
  let opTurn = 0;
  const opened: string[] = [];
  const listedPaths: string[] = [];
  const states: TreeState[] = [];

  const tree = followTree(
    {
      list: async (path) => {
        listedPaths.push(path);
        return listed(path, [entry('file.txt')]);
      },
      perform: () => {
        opTurn += 1;
        return opTurn === 1 ? opDone.promise : opFail.promise;
      },
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    {
      open: async (path) => void opened.push(path),
      moved: async () => {},
      removed: async () => {},
      unsaved: () => [],
    },
    (s) => states.push(s),
  );

  // 1. Successful create in w1 finishes after switching to w2 (where another dialog is open).
  await tree.attach('w1', '/ws1');
  tree.startCreate('createFile');
  const submit1 = tree.submit('created-in-a.ts');
  await tree.attach('w2', '/ws2');
  tree.startCreate('createDirectory');
  const listsAfterW2 = listedPaths.length;

  opDone.resolve({ outcome: 'done', path: 'created-in-a.ts', absolute: '/ws1/created-in-a.ts', previous: null });
  await submit1;
  assert.equal(states.at(-1)!.dialog?.kind, 'createDirectory', 'w2 dialog must stay intact');
  assert.equal(states.at(-1)!.notice, undefined, 'w1 notice must not appear in w2');
  assert.deepEqual(opened, [], 'must not open w1 path in w2 editor');
  assert.equal(listedPaths.length, listsAfterW2, 'must not re-list w1 folder in w2');

  // 2. Failed operation in w2 finishes after switching to w3 (where a new dialog is open).
  const submit2 = tree.submit('dir-in-b');
  await tree.attach('w3', '/ws3');
  tree.startCreate('createFile');
  opFail.resolve({ outcome: 'exists', path: 'dir-in-b' });
  await submit2;
  assert.equal(states.at(-1)!.dialog?.kind, 'createFile');
  assert.equal(states.at(-1)!.dialog?.problem, undefined, 'w2 error must not stamp onto w3 dialog');
});

test('F-H4: overlapping list() calls for the same folder keep only the newest response', async () => {
  const firstSrc = deferred<ListDirectory>();
  const secondSrc = deferred<ListDirectory>();
  let srcCalls = 0;
  const states: TreeState[] = [];

  const tree = followTree(
    {
      list: async (path) => {
        if (path === '') return listed('', [entry('src', 'directory')]);
        srcCalls += 1;
        return srcCalls === 1 ? firstSrc.promise : secondSrc.promise;
      },
      perform: async (op) => done(op),
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (s) => states.push(s),
  );

  await tree.attach('w1', '/ws1');
  const expand = tree.toggle('src');
  const refresh = tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws1/src/new.ts'] });

  secondSrc.resolve(listed('src', [entry('src/new.ts')]));
  await refresh;
  assert.deepEqual(
    treeRows(states.at(-1)!).map((r) => r.text),
    ['src', 'new.ts'],
  );

  firstSrc.resolve(listed('src', [entry('src/old.ts')]));
  await expand;
  assert.deepEqual(
    treeRows(states.at(-1)!).map((r) => r.text),
    ['src', 'new.ts'],
    'older list() must not overwrite newer listing for the same folder',
  );
});

test('F-H4: resync fileEvent stops listing remaining directories once workspace switches', async () => {
  const rootResync = deferred<ListDirectory>();
  const listedPaths: string[] = [];
  let resyncing = false;
  const states: TreeState[] = [];

  const tree = followTree(
    {
      list: async (path) => {
        listedPaths.push(path);
        if (resyncing && path === '') return rootResync.promise;
        return path === '' ? listed('', [entry('src', 'directory')]) : listed('src', [entry('src/a.ts')]);
      },
      perform: async (op) => done(op),
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (s) => states.push(s),
  );

  await tree.attach('w1', '/ws1');
  await tree.toggle('src');
  listedPaths.length = 0;
  resyncing = true;
  const resync = tree.fileEvent({ kind: 'resync', workspaceId: 'w1', cause: { kind: 'started' } });
  resyncing = false;
  await tree.attach('w2', '/ws2');
  rootResync.resolve(listed('', [entry('w1-only.ts')]));
  await resync;
  assert.deepEqual(listedPaths, ['', ''], 'must not continue listing w1 subdirs after attach(w2)');
  assert.equal(states.at(-1)!.workspaceId, 'w2');
});

// —— 票 146：多根文件树（单根扁平，多根按 (workspaceId, relativePath) 独立） ——

function makeWs(
  id: string,
  rootPath: string,
  directory: DirectoryState = { state: 'available', empty: false },
): WorkspaceView {
  return { workspace: { id, projectId: 'p1', rootPath, registeredAt: 10 }, directory };
}

function makeProjectView(workspaces: WorkspaceView[], activeWorkspaceId?: string): ProjectView {
  const activeId = activeWorkspaceId ?? workspaces[0]?.workspace.id ?? null;
  return {
    project: {
      id: 'p1',
      name: 'Multi',
      createdAt: 10,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 20,
      activeWorkspaceId: activeId,
    },
    workspaces,
    activeWorkspace: workspaces.find((w) => w.workspace.id === activeId) ?? null,
  };
}

function readyGit(
  root: string,
  branch: string,
  entries: Array<{ path: string; status: 'modified' | 'added' | 'untracked' | 'deleted' | 'conflict' }> = [],
  nested: string[] = [],
): Extract<GitTreeStatus, { state: 'ready' }> {
  return {
    state: 'ready',
    repository: {
      root,
      rootAboveWorkspace: false,
      writesUnavailable: null,
      commitUnavailable: null,
      linkedWorktree: false,
      head: { kind: 'branch', name: branch },
      branchCommit: '1234567890abcdef',
      upstream: null,
      operation: null,
      indexLocked: false,
    },
    entries,
    changes: { staged: [], unstaged: [], untracked: [], conflicts: [] },
    nested,
  };
}

function multiBench(
  dirsByWs: Record<string, Record<string, ListDirectory>>,
  gitByWs: Record<string, GitTreeStatus> = {},
  busyByWs: Record<string, string[]> = {},
) {
  const calls = {
    lists: [] as Array<{ workspaceId: string | undefined; path: string }>,
    operations: [] as Array<{ workspaceId: string | undefined; op: FileOperation }>,
    opened: [] as Array<{ workspaceId: string | undefined; path: string }>,
    moved: [] as Move[],
    removed: [] as string[],
  };
  const states: TreeState[] = [];
  const rootPaths = new Map<string, string>();
  const tree = followTree(
    {
      list: async (path, workspaceId) => {
        calls.lists.push({ workspaceId, path });
        return (workspaceId ? dirsByWs[workspaceId]?.[path] : undefined) ?? listed(path, []);
      },
      perform: async (op, workspaceId) => {
        calls.operations.push({ workspaceId, op });
        const root = (workspaceId ? rootPaths.get(workspaceId) : undefined) ?? '/ws';
        switch (op.kind) {
          case 'createFile':
          case 'createDirectory': {
            const path = op.parent ? `${op.parent}/${op.name}` : op.name;
            return { outcome: 'done', path, absolute: `${root}/${path}`, previous: null };
          }
          case 'rename': {
            const parent = op.path.includes('/') ? op.path.slice(0, op.path.lastIndexOf('/') + 1) : '';
            const path = `${parent}${op.name}`;
            return { outcome: 'done', path, absolute: `${root}/${path}`, previous: `${root}/${op.path}` };
          }
          case 'move': {
            const name = op.path.slice(op.path.lastIndexOf('/') + 1);
            const path = op.targetDir ? `${op.targetDir}/${name}` : name;
            return { outcome: 'done', path, absolute: `${root}/${path}`, previous: `${root}/${op.path}` };
          }
          case 'delete':
            return { outcome: 'done', path: op.path, absolute: `${root}/${op.path}`, previous: null };
        }
      },
      busy: async (workspaceId) => ({ workspaceId, paths: busyByWs[workspaceId] ?? [] }),
      gitStatus: async (workspaceId) => gitByWs[workspaceId] ?? { state: 'notRepository', nested: [] },
    },
    {
      open: async (path, workspaceId) => void calls.opened.push({ workspaceId, path }),
      moved: async (move) => void calls.moved.push(move),
      removed: async (absolute) => void calls.removed.push(absolute),
      unsaved: () => [],
    },
    (s) => states.push(s),
  );
  const attach = async (project: ProjectView) => {
    rootPaths.clear();
    for (const w of project.workspaces) rootPaths.set(w.workspace.id, w.workspace.rootPath);
    await tree.attachProject(project);
  };
  return { tree, attach, calls, states, last: () => states.at(-1)! };
}

test('ticket 146: single-workspace project keeps flat tree with zero extra root hierarchy', async () => {
  const b = multiBench({
    w1: { '': listed('', [entry('src', 'directory'), entry('README.md')]) },
  });
  await b.attach(makeProjectView([makeWs('w1', '/work/app')]));

  assert.equal(isMultiRootTree(b.last()), false);
  const rows = treeRows(b.last());
  assert.ok(rows.every((r) => r.kind === 'entry' && r.depth === 0));
  assert.deepEqual(
    rows.map((r) => r.text),
    ['src', 'README.md'],
  );
});

test('ticket 146: multi-workspace tree renders root headers with git branch or non-git text and unavailable badges', async () => {
  const labels = workspaceRootLabels([
    { id: 'w1', rootPath: '/team/a/api' },
    { id: 'w2', rootPath: '/team/b/api' },
    { id: 'w3', rootPath: '/team/web' },
  ]);
  assert.equal(labels.get('w1'), 'a/api');
  assert.equal(labels.get('w2'), 'b/api');
  assert.equal(labels.get('w3'), 'web');

  const b = multiBench(
    {
      w1: { '': listed('', [entry('src', 'directory')]) },
      w2: { '': listed('', [entry('notes.md')]) },
    },
    {
      w1: readyGit('/work/frontend', 'main', [{ path: 'src', status: 'modified' }]),
      w2: { state: 'notRepository', nested: [] },
    },
  );
  await b.attach(
    makeProjectView([
      makeWs('w1', '/work/frontend'),
      makeWs('w2', '/work/docs'),
      makeWs('w3', '/work/missing', { state: 'unavailable', problem: { kind: 'missing', detail: 'ENOENT' } }),
      makeWs('w4', '/work/denied', { state: 'unavailable', problem: { kind: 'osDenied', detail: 'EPERM' } }),
    ]),
  );

  assert.equal(isMultiRootTree(b.last()), true);
  assert.deepEqual(
    b.calls.lists.map((c) => c.workspaceId),
    ['w1', 'w2'],
    'unavailable workspaces are not listed',
  );
  const rows = treeRows(b.last());
  const roots = rows.filter((r) => r.kind === 'root');
  assert.deepEqual(
    roots.map((r) => [r.workspaceId, r.text, r.available, r.unavailableLabel]),
    [
      ['w1', 'frontend · main', true, undefined],
      ['w2', 'docs · 不是 git 仓库', true, undefined],
      ['w3', 'missing · 目录不可用', false, '目录不可用'],
      ['w4', 'denied · 权限不足', false, '权限不足'],
    ],
  );
  assert.equal(
    rootHeaderText({ workspaceId: 'w1', rootPath: '/a', label: 'a', available: true }, undefined),
    'a · 正在读取 Git…',
  );
});

test('ticket 146: duplicate relative paths across roots stay isolated for listings, expansion, busy, git, events and file ops', async () => {
  const dirs: Record<string, Record<string, ListDirectory>> = {
    w1: {
      '': listed('', [entry('src', 'directory')]),
      src: listed('src', [entry('src/index.ts')]),
    },
    w2: {
      '': listed('', [entry('src', 'directory')]),
      src: listed('src', [entry('src/index.ts')]),
    },
  };
  const b = multiBench(
    dirs,
    {
      w1: readyGit('/work/fe', 'feat/fe', [{ path: 'src/index.ts', status: 'modified' }]),
      w2: { state: 'notRepository', nested: [] },
    },
    { w1: ['src/index.ts'], w2: [] },
  );
  await b.attach(makeProjectView([makeWs('w1', '/work/fe'), makeWs('w2', '/work/be')]));

  // Expanding src in w1 does NOT expand src in w2.
  await b.tree.toggle('src', 'w1');
  assert.ok(b.last().expanded.includes(treeNodeKey('w1', 'src')));
  assert.ok(!b.last().expanded.includes(treeNodeKey('w2', 'src')));

  // Expand src in w2 as well; both src/index.ts rows exist with distinct keys and isolated busy/git badges.
  await b.tree.toggle('src', 'w2');
  const decorated = gitRowsForTree(treeRows(b.last()), b.last());
  const indexRows = decorated.filter((r) => r.kind === 'entry' && r.path === 'src/index.ts');
  assert.equal(indexRows.length, 2);
  assert.deepEqual(
    indexRows.map((r) => [r.key, r.workspaceId, r.busy, r.git]),
    [
      ['w1:src/index.ts', 'w1', true, 'M'],
      ['w2:src/index.ts', 'w2', false, ''],
    ],
  );

  // Activating w2's src/index.ts opens it with workspaceId 'w2', and creating a file in w2 targets w2.
  const w2Index = indexRows[1]!;
  await b.tree.activateRow(w2Index);
  assert.deepEqual(b.calls.opened, [{ workspaceId: 'w2', path: 'src/index.ts' }]);
  assert.deepEqual(selectedTarget(b.last()), {
    workspaceId: 'w2',
    root: '/work/be',
    path: 'src/index.ts',
    absolute: '/work/be/src/index.ts',
  });

  b.tree.startCreate('createFile');
  assert.equal(dialogView(b.last())?.title, '在 [be] src 中新建文件');
  dirs.w2!.src = listed('src', [entry('src/index.ts'), entry('src/extra.ts')]);
  await b.tree.submit('extra.ts');
  assert.deepEqual(b.calls.operations, [
    { workspaceId: 'w2', op: { kind: 'createFile', parent: 'src', name: 'extra.ts' } },
  ]);
  assert.deepEqual(b.calls.opened.at(-1), { workspaceId: 'w2', path: 'src/extra.ts' });

  // File watch event on w1 only refreshes w1's directory, never w2.
  b.calls.lists.length = 0;
  await b.tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/src/index.ts'] });
  assert.deepEqual(b.calls.lists, [{ workspaceId: 'w1', path: 'src' }]);

  // Deleting src/extra.ts in w2 does not disturb w1's expanded state.
  b.tree.select('src/extra.ts', 'w2');
  b.tree.startDelete();
  assert.equal(dialogView(b.last())?.title, '删除 [be] src/extra.ts？');
  await b.tree.confirmDelete();
  assert.deepEqual(b.calls.operations.at(-1), {
    workspaceId: 'w2',
    op: { kind: 'delete', path: 'src/extra.ts', object: 'obj:src/extra.ts' },
  });
  assert.deepEqual(b.calls.removed, ['/work/be/src/extra.ts']);
  assert.ok(b.last().expanded.includes(treeNodeKey('w1', 'src')), 'w1 stays expanded');
});

test('ticket 146: multi-root fileEvent coalesces gitStatus per workspace and cancels pending reads on project switch', async () => {
  const gitCalls: string[] = [];
  let inFlight = 0;
  let maxConcurrent = 0;
  let gate: ReturnType<typeof deferred<GitTreeStatus>> | undefined;
  const states: TreeState[] = [];

  const tree = followTree(
    {
      list: async (path) => listed(path, [entry('a.ts')]),
      perform: async (op) => done(op),
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
      gitStatus: async (workspaceId) => {
        gitCalls.push(workspaceId);
        inFlight += 1;
        maxConcurrent = Math.max(maxConcurrent, inFlight);
        try {
          if (gate && workspaceId === 'w1') return await gate.promise;
          return readyGit(workspaceId === 'w1' ? '/work/fe' : '/work/be', `branch-${gitCalls.length}`);
        } finally {
          inFlight -= 1;
        }
      },
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (s) => states.push(s),
    { gitCoalesceDelayMs: 10 },
  );

  await tree.attachProject(makeProjectView([makeWs('w1', '/work/fe'), makeWs('w2', '/work/be')]));
  assert.deepEqual(gitCalls, ['w1', 'w2']);
  gitCalls.length = 0;
  maxConcurrent = 0;

  // Rapid burst of 5 file events on w1 coalesces into 1 debounced single-flight scan (and never scans w2).
  gate = deferred<GitTreeStatus>();
  await Promise.all([
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] }),
    tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] }),
  ]);
  await new Promise((r) => setTimeout(r, 25));
  assert.deepEqual(gitCalls, ['w1'], '5 burst events coalesce into 1 single-flight gitStatus call');
  assert.equal(maxConcurrent, 1, 'burst must never run concurrent gitStatus scans for the same root');

  // Another event arriving while w1 is in flight queues at most 1 follow-up; switching projects cancels it.
  await tree.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/work/fe/a.ts'] });
  const staleGate = gate;
  gate = undefined;
  await tree.attachProject(makeProjectView([makeWs('w3', '/work/other')]));
  staleGate.resolve(readyGit('/work/fe', 'stale-branch'));
  await new Promise((r) => setTimeout(r, 25));
  assert.equal(states.at(-1)!.workspaceId, 'w3');
  assert.equal(
    states.at(-1)!.gitByWorkspace,
    undefined,
    'cancelled old-project gitStatus must never pollute new project',
  );
  assert.deepEqual(gitCalls, ['w1'], 'queued follow-up timer was cancelled on project switch');
});

test('ticket 146: single-root attachProject guards post-await metadata update with epoch', async () => {
  const firstList = deferred<ListDirectory>();
  let listCount = 0;
  const states: TreeState[] = [];
  const tree = followTree(
    {
      list: () => {
        listCount += 1;
        return listCount === 1 ? firstList.promise : Promise.resolve(listed('', [entry('new.ts')]));
      },
      perform: async (op) => done(op),
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (s) => states.push(s),
  );

  const projOld: ProjectView = {
    project: {
      id: 'p-old',
      name: 'Old',
      createdAt: 1,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 1,
      activeWorkspaceId: 'w1',
    },
    workspaces: [makeWs('w1', '/work/same')],
    activeWorkspace: makeWs('w1', '/work/same'),
  };
  const projNew: ProjectView = {
    project: {
      id: 'p-new',
      name: 'New',
      createdAt: 2,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 2,
      activeWorkspaceId: 'w1',
    },
    workspaces: [makeWs('w1', '/work/same')],
    activeWorkspace: makeWs('w1', '/work/same'),
  };

  const pOld = tree.attachProject(projOld);
  const pNew = tree.attachProject(projNew);
  await pNew;
  assert.equal(states.at(-1)!.projectId, 'p-new');

  firstList.resolve(listed('', [entry('old.ts')]));
  await pOld;
  assert.equal(states.at(-1)!.projectId, 'p-new', 'stale single-root attachProject must not overwrite newer projectId');
});

// —— 票 158：同根拖放移动、无鼠标「移动到…」、多选批量操作、目录边界区分与集中确认 ——

function batchBench(options?: {
  dirsByWs?: Record<string, Record<string, ListDirectory>>;
  gitByWs?: Record<string, GitTreeStatus>;
  busyByWs?: Record<string, string[]>;
  unsavedByPrefix?: Record<string, string[]>;
  onBatchMove?: (req: BatchMoveRequest) => BatchMoveOutcome | Promise<BatchMoveOutcome>;
  onBatchDelete?: (req: BatchDeleteRequest) => BatchDeleteOutcome | Promise<BatchDeleteOutcome>;
}) {
  const dirsByWs = options?.dirsByWs ?? {
    w1: {
      '': listed('', [
        entry('dir', 'directory'),
        entry('dir-2', 'directory'),
        entry('dst', 'directory'),
        entry('src', 'directory'),
        entry('a.txt'),
        entry('b.txt'),
      ]),
      dir: listed('dir', [entry('dir/sub', 'directory'), entry('dir/x.ts')]),
      'dir/sub': listed('dir/sub', [entry('dir/sub/y.ts')]),
      'dir-2': listed('dir-2', [entry('dir-2/z.ts')]),
      dst: listed('dst', []),
      src: listed('src', [entry('src/app.ts'), entry('src/util.ts')]),
    },
  };
  const rootPaths = new Map<string, string>([['w1', '/ws']]);
  const calls = {
    lists: [] as Array<{ workspaceId: string | undefined; path: string }>,
    batchMoves: [] as BatchMoveRequest[],
    batchDeletes: [] as BatchDeleteRequest[],
    opened: [] as Array<{ workspaceId: string | undefined; path: string }>,
    moved: [] as Move[],
    removed: [] as string[],
  };
  const states: TreeState[] = [];
  const tree = followTree(
    {
      list: async (path, workspaceId) => {
        calls.lists.push({ workspaceId, path });
        return (workspaceId ? dirsByWs[workspaceId]?.[path] : dirsByWs.w1?.[path]) ?? listed(path, []);
      },
      perform: async (op) => done(op),
      batchMove: async (request) => {
        calls.batchMoves.push(request);
        if (options?.onBatchMove) return options.onBatchMove(request);
        if (request.sourceWorkspaceId !== request.targetWorkspaceId) {
          return {
            outcome: 'crossWorkspace',
            sourceWorkspaceId: request.sourceWorkspaceId,
            targetWorkspaceId: request.targetWorkspaceId,
          };
        }
        const root = rootPaths.get(request.targetWorkspaceId) ?? '/ws';
        const { active, folded: foldedSpecs } = foldBatchFileItems(request.items);
        const succeeded = active.map(({ item }) => {
          const name = item.path.slice(item.path.lastIndexOf('/') + 1);
          const toPath = request.targetDir ? `${request.targetDir}/${name}` : name;
          return {
            workspaceId: item.workspaceId,
            fromPath: item.path,
            toPath,
            fromAbsolute: `${root}/${item.path}`,
            toAbsolute: `${root}/${toPath}`,
          };
        });
        const okKeys = new Set(active.map(({ item, keyPath }) => `${item.workspaceId}\0${keyPath}`));
        return {
          outcome: 'completed',
          workspaceId: request.targetWorkspaceId,
          targetDir: request.targetDir,
          succeeded,
          failed: [],
          folded: foldedSpecs.map((spec) => ({
            workspaceId: spec.workspaceId,
            path: spec.path,
            coveredBy: spec.coveredBy,
            ancestorSucceeded: okKeys.has(`${spec.workspaceId}\0${spec.coveredByKey}`),
          })),
        };
      },
      batchDelete: async (request) => {
        calls.batchDeletes.push(request);
        if (options?.onBatchDelete) return options.onBatchDelete(request);
        const { active, folded: foldedSpecs } = foldBatchFileItems(request.items);
        const okKeys = new Set(active.map(({ item, keyPath }) => `${item.workspaceId}\0${keyPath}`));
        return {
          succeeded: active.map(({ item }) => {
            const root = rootPaths.get(item.workspaceId) ?? '/ws';
            return {
              workspaceId: item.workspaceId,
              path: item.path,
              absolute: `${root}/${item.path}`,
            };
          }),
          failed: [],
          folded: foldedSpecs.map((spec) => ({
            workspaceId: spec.workspaceId,
            path: spec.path,
            coveredBy: spec.coveredBy,
            ancestorSucceeded: okKeys.has(`${spec.workspaceId}\0${spec.coveredByKey}`),
          })),
        };
      },
      busy: async (workspaceId) => ({ workspaceId, paths: options?.busyByWs?.[workspaceId] ?? [] }),
      gitStatus: async (workspaceId) => options?.gitByWs?.[workspaceId] ?? { state: 'notRepository', nested: [] },
    },
    {
      open: async (path, workspaceId) => void calls.opened.push({ workspaceId, path }),
      moved: async (move) => void calls.moved.push(move),
      removed: async (absolute) => void calls.removed.push(absolute),
      unsaved: (absolute) => {
        const matched: string[] = [];
        for (const [prefix, tabs] of Object.entries(options?.unsavedByPrefix ?? {})) {
          if (prefix === absolute || prefix.startsWith(`${absolute}/`)) matched.push(...tabs);
        }
        return matched;
      },
    },
    (s) => states.push(s),
  );
  const attachMulti = async (project: ProjectView) => {
    rootPaths.clear();
    for (const w of project.workspaces) rootPaths.set(w.workspace.id, w.workspace.rootPath);
    await tree.attachProject(project);
  };
  return { tree, calls, states, last: () => states.at(-1)!, dirsByWs, attachMulti };
}

test('ticket 158: multi-select supports Cmd toggle, Shift range, context menu preservation and keyboard equivalents', async () => {
  const b = batchBench();
  await b.tree.attach('w1', '/ws');
  await b.tree.toggle('src');

  // ⌘+点击切换选中，不打开文件也不折叠目录。
  const srcAppRow = entryRow(treeRows(b.last()), 'src/app.ts');
  const aRow = entryRow(treeRows(b.last()), 'a.txt');
  const bRow = entryRow(treeRows(b.last()), 'b.txt');
  await b.tree.clickRow(srcAppRow, { metaKey: true });
  await b.tree.clickRow(bRow, { metaKey: true });
  assert.deepEqual(selectedItemKeys(b.last()), ['src/app.ts', 'b.txt']);
  assert.deepEqual(b.calls.opened, [], 'Cmd+click toggles selection without opening files');

  // 右键命中已多选条目时保留多选集合；右键命中未选中条目时切为单选。
  b.tree.contextSelectRow(srcAppRow);
  assert.deepEqual(selectedItemKeys(b.last()), ['src/app.ts', 'b.txt']);
  b.tree.contextSelectRow(aRow);
  assert.deepEqual(selectedItemKeys(b.last()), ['a.txt']);

  // ⇧+点击连续多选从锚点到目标条目，并保持锚点稳定。
  b.tree.select('src/app.ts');
  await b.tree.clickRow(bRow, { shiftKey: true });
  assert.deepEqual(selectedItemKeys(b.last()), ['src/app.ts', 'src/util.ts', 'a.txt', 'b.txt']);
  await b.tree.clickRow(aRow, { shiftKey: true });
  assert.deepEqual(selectedItemKeys(b.last()), ['src/app.ts', 'src/util.ts', 'a.txt']);

  // 键盘等价：同步返回 handled 供 onKeyDown 立即 preventDefault()，再等待异步动作完成。
  b.tree.select('dir');
  const moveFocus = b.tree.treeKey({ key: 'ArrowDown', metaKey: true });
  assert.equal(moveFocus.handled, true, 'ArrowDown must report handled synchronously');
  await moveFocus.done;
  assert.equal(b.last().focusedKey, 'dir-2');
  assert.deepEqual(selectedItemKeys(b.last()), ['dir']);

  const toggleSpace = b.tree.treeKey({ key: ' ' });
  assert.equal(toggleSpace.handled, true, 'Space must report handled synchronously');
  await toggleSpace.done;
  assert.deepEqual(selectedItemKeys(b.last()), ['dir', 'dir-2']);

  // ⌘+A 同步消费并全选当前工作目录可见条目；无关按键返回 handled === false。
  assert.equal(b.tree.treeKey({ key: 'x' }).handled, false);
  const selectAll = b.tree.treeKey({ key: 'a', metaKey: true });
  assert.equal(selectAll.handled, true);
  assert.ok(selectedItemKeys(b.last()).length >= 4);

  // ⌘⇧M 无鼠标触发「移动到…」，Escape 取消对话，再 Escape 收起多选。
  assert.equal(b.tree.treeKey({ key: 'M', metaKey: true, shiftKey: true }).handled, true);
  assert.equal(b.last().dialog?.kind, 'move');
  assert.equal(b.tree.treeKey({ key: 'Escape' }).handled, true);
  assert.equal(b.last().dialog, undefined);
  assert.equal(b.tree.treeKey({ key: 'Escape' }).handled, true);
  assert.equal(selectedItemKeys(b.last()).length, 1);

  // ArrowRight 同步报告 handled 且通过 done 完成懒加载展开；Enter 同步报告 handled 且打开文件。
  b.tree.select('dir');
  const expandDir = b.tree.treeKey({ key: 'ArrowRight' });
  assert.equal(expandDir.handled, true);
  await expandDir.done;
  assert.ok(b.last().expanded.includes('dir'));
  b.tree.select('a.txt');
  const openEnter = b.tree.treeKey({ key: 'Enter' });
  assert.equal(openEnter.handled, true);
  await openEnter.done;
  assert.deepEqual(b.calls.opened, [{ workspaceId: 'w1', path: 'a.txt' }]);

  // Backspace 键盘触发删除确认框。
  assert.equal(b.tree.treeKey({ key: 'Backspace' }).handled, true);
  assert.equal(b.last().dialog?.kind, 'delete');
});

test('ticket 158: same-workspace drag-and-drop and mouseless Move-to dialog migrate tabs and refresh both source and target dirs; cross-workspace drops are rejected immediately', async () => {
  const b = batchBench({
    dirsByWs: {
      w1: {
        '': listed('', [entry('src', 'directory'), entry('dst', 'directory'), entry('a.txt')]),
        src: listed('src', [entry('src/app.ts')]),
        dst: listed('dst', [entry('dst/keep.ts')]),
      },
      w2: {
        '': listed('', [entry('dst', 'directory'), entry('other.txt')]),
        dst: listed('dst', []),
      },
    },
  });
  await b.attachMulti(makeProjectView([makeWs('w1', '/work/fe'), makeWs('w2', '/work/be')]));
  await b.tree.toggle('src', 'w1');

  // 1. 跨 Workspace 拖放立即被前端拒绝并提示「不支持跨工作目录移动」，绝不调用宿主。
  const w1SrcApp = treeRows(b.last()).find(
    (r): r is Extract<Row, { kind: 'entry' }> =>
      r.kind === 'entry' && r.workspaceId === 'w1' && r.path === 'src/app.ts',
  )!;
  const w2Dst = treeRows(b.last()).find(
    (r): r is Extract<Row, { kind: 'entry' }> => r.kind === 'entry' && r.workspaceId === 'w2' && r.path === 'dst',
  )!;
  const crossTarget = dropTargetOf(b.last(), w2Dst)!;
  await b.tree.dropItems(
    dragItemsForRow(b.last(), w1SrcApp),
    crossTarget.workspaceId,
    crossTarget.targetDir,
    crossTarget.targetDirObject,
  );
  assert.equal(noticeText(b.last()), '不支持跨工作目录移动。');
  assert.equal(b.last().notice?.tone, 'err');
  assert.equal(b.calls.batchMoves.length, 0);

  // 2. 跨 Workspace 多选后点「移动到…」同样立即拒绝。
  b.tree.select('src/app.ts', 'w1');
  b.tree.toggleSelect('other.txt', 'w2');
  b.tree.startMove();
  assert.equal(noticeText(b.last()), '不支持跨工作目录移动。');
  assert.equal(b.last().dialog, undefined);

  // 3. 同 Workspace 拖放：同步迁移标签路径与草稿键，并刷新源父目录与目标目录。
  const w1Dst = treeRows(b.last()).find(
    (r): r is Extract<Row, { kind: 'entry' }> => r.kind === 'entry' && r.workspaceId === 'w1' && r.path === 'dst',
  )!;
  const sameTarget = dropTargetOf(b.last(), w1Dst)!;
  b.calls.lists.length = 0;
  await b.tree.dropItems(
    [{ key: w1SrcApp.key, workspaceId: 'w1', path: 'src/app.ts', entry: w1SrcApp.entry }],
    sameTarget.workspaceId,
    sameTarget.targetDir,
    sameTarget.targetDirObject,
  );
  assert.equal(b.calls.batchMoves.length, 1);
  assert.deepEqual(b.calls.batchMoves[0], {
    sourceWorkspaceId: 'w1',
    targetWorkspaceId: 'w1',
    targetDir: 'dst',
    targetDirObject: 'obj:dst',
    items: [{ workspaceId: 'w1', path: 'src/app.ts', object: 'obj:src/app.ts' }],
  });
  assert.deepEqual(b.calls.moved, [
    { from: '/work/fe/src/app.ts', to: '/work/fe/dst/app.ts', fromPath: 'src/app.ts', toPath: 'dst/app.ts' },
  ]);
  const refreshedDirs = b.calls.lists.filter((c) => c.workspaceId === 'w1').map((c) => c.path);
  assert.ok(refreshedDirs.includes('src'), 'source parent directory refreshed');
  assert.ok(refreshedDirs.includes('dst'), 'target directory refreshed');

  // 4. 无鼠标「移动到…」目录选择框：支持筛选、懒加载展开子目录与提交移动。
  b.tree.select('a.txt', 'w1');
  b.tree.startMove();
  assert.equal(b.last().dialog?.kind, 'move');
  const candidates = moveTargetCandidates(b.last(), 'dst');
  assert.equal(candidates.length, 1);
  assert.equal(candidates[0]!.path, 'dst');
  await b.tree.expandMoveTarget('dst');
  await b.tree.submitMove('dst', 'obj:dst');
  assert.equal(b.calls.batchMoves.length, 2);
  assert.deepEqual(b.calls.moved.at(-1), {
    from: '/work/fe/a.txt',
    to: '/work/fe/dst/a.txt',
    fromPath: 'a.txt',
    toPath: 'dst/a.txt',
  });
});

test('ticket 158: distinguishes nested repo markers, registered sub-workspaces and regular subdirectories without assuming same Git repo', async () => {
  const subWsEntry: TreeEntry = { ...entry('packages/sub-ws', 'directory'), subWorkspaceId: 'w-sub' };
  const nestedRepoEntry = entry('vendor/nested-repo', 'directory');
  const regularDirEntry = entry('src', 'directory');

  const gitStatus: GitTreeStatus = {
    ...readyGit('/work/mono', 'main'),
    nested: ['vendor/nested-repo'],
  };
  const b = batchBench({
    dirsByWs: {
      w1: {
        '': listed('', [
          entry('packages', 'directory'),
          regularDirEntry,
          entry('vendor', 'directory'),
          entry('root.ts'),
        ]),
        packages: listed('packages', [subWsEntry]),
        vendor: listed('vendor', [nestedRepoEntry]),
      },
    },
    gitByWs: { w1: gitStatus },
  });
  await b.tree.attach('w1', '/work/mono');
  await b.tree.toggle('packages');
  await b.tree.toggle('vendor');

  const decorated = gitRowsForTree(treeRows(b.last()), b.last(), gitStatus);
  const subRow = decorated.find((r) => r.kind === 'entry' && r.path === 'packages/sub-ws')!;
  const nestedRow = decorated.find((r) => r.kind === 'entry' && r.path === 'vendor/nested-repo')!;
  const regularRow = decorated.find((r) => r.kind === 'entry' && r.path === 'src')!;

  assert.equal(subRow.boundary?.kind, 'subWorkspace');
  assert.equal(subRow.boundary?.badge, '已登记子工作目录');
  assert.equal(nestedRow.boundary?.kind, 'nestedRepo');
  assert.equal(nestedRow.boundary?.badge, '嵌套仓库');
  assert.equal(nestedRow.git, '嵌套仓库');
  assert.equal(regularRow.boundary?.kind, 'directory');
  assert.equal(regularRow.boundary?.badge, '');

  // 不凭同一树根断言属于同一 Git 仓库。
  assert.equal(sameGitRepository(gitStatus, 'root.ts', 'src'), true);
  assert.equal(sameGitRepository(gitStatus, 'root.ts', 'vendor/nested-repo'), false);
  assert.equal(sameGitRepository(gitStatus, 'vendor/nested-repo/a.ts', 'vendor/nested-repo/b'), true);
  assert.equal(sameGitRepository(undefined, 'root.ts', 'src'), 'unknown');

  // 移动到对话框候选列表同样区分三种边界，并禁选循环与原父目录。
  b.tree.select('src');
  b.tree.startMove();
  const cands = moveTargetCandidates(b.last(), '', gitStatus);
  const byPath = new Map(cands.map((c) => [c.path, c]));
  assert.equal(byPath.get('')?.disabledReason, '已在当前目录');
  assert.equal(byPath.get('src')?.disabledReason, '不能移入自身或子目录');
  assert.equal(byPath.get('packages/sub-ws')?.boundary.kind, 'subWorkspace');
  assert.equal(byPath.get('vendor/nested-repo')?.boundary.kind, 'nestedRepo');
  assert.equal(byPath.get('vendor/nested-repo')?.crossesGitRepo, true);

  // 独立纯函数也支持通过 sibling roots 识别子 Workspace。
  const inferred = directoryBoundary(
    entry('packages/sub-ws', 'directory'),
    'w1',
    '/work/mono',
    [
      { workspaceId: 'w1', rootPath: '/work/mono' },
      { workspaceId: 'w2', rootPath: '/work/mono/packages/sub-ws' },
    ],
    gitStatus,
  );
  assert.equal(inferred.kind, 'subWorkspace');
  assert.equal(inferred.subWorkspaceId, 'w2');
});

test('ticket 158: centralized busy and dirty-tab confirmation on drop/move/delete releases ONLY the confirmed subset on re-submission', async () => {
  const b = batchBench({
    busyByWs: { w1: ['dir/sub/y.ts'] },
    unsavedByPrefix: { '/ws/dir/x.ts': ['dir/x.ts'] },
  });
  await b.tree.attach('w1', '/ws');

  // 1. 拖放涉及 busy 后代与关联脏标签：先停在集中确认框，不调用宿主。
  const dirRow = entryRow(treeRows(b.last()), 'dir');
  const bRow = entryRow(treeRows(b.last()), 'b.txt');
  await b.tree.dropItems(
    [
      { key: 'dir', workspaceId: 'w1', path: 'dir', entry: dirRow.entry },
      { key: 'b.txt', workspaceId: 'w1', path: 'b.txt', entry: bRow.entry },
    ],
    'w1',
    'dst',
    'obj:dst',
  );
  assert.equal(b.calls.batchMoves.length, 0, 'must not call host before centralized confirmation');
  const confirmView = dialogView(b.last())!;
  assert.equal(confirmView.role, 'alertdialog');
  assert.equal(confirmView.confirm, '仍执行');
  assert.equal(confirmView.cancel, '等待');
  assert.match(confirmView.text, /dir\/sub\/y\.ts/);
  assert.match(confirmView.text, /dir\/x\.ts 有未保存的修改/);

  // 2. 在用户点「仍执行」之前，b.txt 突然变为 busy（未在已确认集合内）：
  //    二次提交仅放行已确认的 dir，扣留未经确认的 b.txt 并在 batchReport 中列明原因。
  b.tree.busyChanged({ workspaceId: 'w1', paths: ['dir/sub/y.ts', 'b.txt'] });
  await b.tree.confirm('');
  assert.equal(b.calls.batchMoves.length, 1);
  assert.deepEqual(
    b.calls.batchMoves[0]!.items.map((i) => i.path),
    ['dir'],
    'ONLY the confirmed subset is released to host',
  );
  assert.equal(b.last().batchReport?.succeededCount, 1);
  assert.equal(b.last().batchReport?.failed.length, 1);
  assert.equal(b.last().batchReport?.failed[0]?.path, 'b.txt');
  assert.match(b.last().batchReport?.failed[0]?.reason ?? '', /未经确认已跳过/);

  // 3. 批量删除：按路径分量同根折叠后弹出单一废纸篓确认框，写明项数、摘要、可恢复且不永久删除，并仅放行已确认集合。
  await b.tree.toggle('dir');
  b.tree.busyChanged({ workspaceId: 'w1', paths: ['dir/sub/y.ts'] });
  b.tree.select('dir');
  b.tree.toggleSelect('dir/x.ts');
  b.tree.toggleSelect('dir-2');
  b.tree.toggleSelect('a.txt');
  b.tree.startDelete();
  const delView = dialogView(b.last())!;
  assert.equal(delView.role, 'alertdialog');
  assert.equal(delView.input, false);
  assert.match(delView.title, /删除所选的 3 项（含已折叠的 1 个子项）/);
  assert.match(delView.text, /移到废纸篓，可在访达中恢复；不会永久删除/);
  assert.match(delView.text, /dir\/sub\/y\.ts/);
  assert.match(delView.text, /dir\/x\.ts 有未保存的修改/);
  assert.equal(b.calls.batchDeletes.length, 0);

  // 确认前 a.txt 突发 busy：放行已确认的 dir（连同其被折叠子项 dir/x.ts 交由宿主折叠）与 dir-2，扣留 a.txt。
  b.tree.busyChanged({ workspaceId: 'w1', paths: ['dir/sub/y.ts', 'a.txt'] });
  await b.tree.confirmDelete();
  assert.equal(b.calls.batchDeletes.length, 1);
  assert.deepEqual(
    b.calls.batchDeletes[0]!.items.map((i) => i.path),
    ['dir', 'dir-2', 'dir/x.ts'],
  );
  assert.equal(b.last().batchReport?.failed[0]?.path, 'a.txt');
  assert.deepEqual(b.last().batchReport?.foldedSkipped, []);
});

test('ticket 158: partial-success sync updates ONLY succeeded items and reports per-item reasons and failed-ancestor skips', async () => {
  // 1. 批量移动部分成功：同时选中 dir、dir/x.ts 与 a.txt；前端把 dir/x.ts 随 dir 一并送交宿主，
  //    宿主折叠后因 dir 冲突失败而返回 ancestorSucceeded=false，前端如实列入 foldedSkipped 且绝不同步。
  const moveBench = batchBench({
    onBatchMove: (req) => {
      const { active, folded } = foldBatchFileItems(req.items);
      assert.deepEqual(
        active.map((a) => a.item.path),
        ['dir', 'a.txt'],
      );
      assert.deepEqual(
        folded.map((f) => [f.path, f.coveredBy]),
        [['dir/x.ts', 'dir']],
      );
      return {
        outcome: 'completed',
        workspaceId: 'w1',
        targetDir: 'dst',
        succeeded: [
          {
            workspaceId: 'w1',
            fromPath: 'a.txt',
            toPath: 'dst/a.txt',
            fromAbsolute: '/ws/a.txt',
            toAbsolute: '/ws/dst/a.txt',
          },
        ],
        failed: [{ workspaceId: 'w1', path: 'dir', outcome: { outcome: 'exists', path: 'dst/dir' } }],
        folded: folded.map((f) => ({
          workspaceId: f.workspaceId,
          path: f.path,
          coveredBy: f.coveredBy,
          ancestorSucceeded: false,
        })),
      };
    },
  });
  await moveBench.tree.attach('w1', '/ws');
  await moveBench.tree.toggle('dir');
  moveBench.tree.select('dir');
  moveBench.tree.toggleSelect('dir/x.ts');
  moveBench.tree.toggleSelect('a.txt');
  await moveBench.tree.dropItems(selectedEntries(moveBench.last()), 'w1', 'dst', 'obj:dst');

  assert.deepEqual(moveBench.calls.moved, [
    { from: '/ws/a.txt', to: '/ws/dst/a.txt', fromPath: 'a.txt', toPath: 'dst/a.txt' },
  ]);
  assert.ok(moveBench.last().expanded.includes('dir'), 'failed dir stays expanded and untouched');
  assert.equal(moveBench.last().batchReport?.succeededCount, 1);
  assert.equal(moveBench.last().batchReport?.failed[0]?.path, 'dir');
  assert.match(moveBench.last().batchReport?.failed[0]?.reason ?? '', /dst\/dir 已存在/);
  assert.deepEqual(moveBench.last().batchReport?.foldedSkipped, [
    { workspaceId: 'w1', path: 'dir/x.ts', coveredBy: 'dir' },
  ]);

  // 2. 批量删除部分成功：同时选中 dir、dir/x.ts 与 a.txt；dir 失败时仅同步 a.txt，并如实列出 dir/x.ts 被跳过。
  const delBench = batchBench({
    onBatchDelete: (req) => {
      const { folded } = foldBatchFileItems(req.items);
      return {
        succeeded: [{ workspaceId: 'w1', path: 'a.txt', absolute: '/ws/a.txt' }],
        failed: [{ workspaceId: 'w1', path: 'dir', outcome: { outcome: 'changed', path: 'dir' } }],
        folded: folded.map((f) => ({
          workspaceId: f.workspaceId,
          path: f.path,
          coveredBy: f.coveredBy,
          ancestorSucceeded: false,
        })),
      };
    },
  });
  await delBench.tree.attach('w1', '/ws');
  await delBench.tree.toggle('dir');
  delBench.tree.select('dir');
  delBench.tree.toggleSelect('dir/x.ts');
  delBench.tree.toggleSelect('a.txt');
  delBench.tree.startDelete();
  await delBench.tree.confirmDelete();

  assert.deepEqual(delBench.calls.removed, ['/ws/a.txt']);
  assert.ok(delBench.last().expanded.includes('dir'), 'failed dir stays expanded');
  assert.equal(delBench.last().batchReport?.succeededCount, 1);
  assert.equal(delBench.last().batchReport?.failed[0]?.path, 'dir');
  assert.match(delBench.last().batchReport?.failed[0]?.reason ?? '', /在列出后已变化/);
  assert.deepEqual(delBench.last().batchReport?.foldedSkipped, [
    { workspaceId: 'w1', path: 'dir/x.ts', coveredBy: 'dir' },
  ]);

  // 3. 当已选父目录在前端因新增未确认 busy 被扣留时，其折叠子项不送交宿主，并直接记入 foldedSkipped。
  const withheldBench = batchBench({ busyByWs: { w1: ['dir/sub/y.ts'] } });
  await withheldBench.tree.attach('w1', '/ws');
  await withheldBench.tree.toggle('dir');
  withheldBench.tree.select('dir');
  withheldBench.tree.toggleSelect('dir/x.ts');
  withheldBench.tree.toggleSelect('a.txt');
  withheldBench.tree.startDelete();
  withheldBench.tree.busyChanged({ workspaceId: 'w1', paths: ['dir/sub/y.ts', 'dir/new-busy.ts'] });
  await withheldBench.tree.confirmDelete();
  assert.deepEqual(
    withheldBench.calls.batchDeletes[0]!.items.map((i) => i.path),
    ['a.txt'],
    'folded child of withheld ancestor must NOT be sent to host',
  );
  assert.equal(withheldBench.last().batchReport?.succeededCount, 1);
  assert.equal(withheldBench.last().batchReport?.failed[0]?.path, 'dir');
  assert.deepEqual(withheldBench.last().batchReport?.foldedSkipped, [
    { workspaceId: 'w1', path: 'dir/x.ts', coveredBy: 'dir' },
  ]);

  // 4. 退化到 host.perform（无 batchMove / batchDelete）时同样按祖先优先折叠并报告父失败跳过。
  const fallbackOps: FileOperation[] = [];
  let fallbackState: TreeState = { listings: {}, expanded: [''], working: false, busy: [] };
  const fallbackTree = followTree(
    {
      list: async (path) =>
        path === ''
          ? listed('', [entry('dir', 'directory'), entry('dst', 'directory'), entry('a.txt')])
          : path === 'dir'
            ? listed('dir', [entry('dir/x.ts')])
            : listed(path, []),
      perform: async (op) => {
        fallbackOps.push(op);
        if (op.kind === 'move' && op.path === 'dir') {
          return { outcome: 'exists', path: 'dst/dir' };
        }
        return done(op);
      },
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    { open: async () => {}, moved: async () => {}, removed: async () => {}, unsaved: () => [] },
    (next) => {
      fallbackState = next;
    },
  );
  await fallbackTree.attach('w1', '/ws');
  await fallbackTree.toggle('dir');
  fallbackTree.select('dir');
  fallbackTree.toggleSelect('dir/x.ts');
  fallbackTree.toggleSelect('a.txt');
  await fallbackTree.dropItems(selectedEntries(fallbackState), 'w1', 'dst', 'obj:dst');
  assert.deepEqual(
    fallbackOps.map((o) => ('path' in o ? o.path : '')),
    ['dir', 'a.txt'],
    'fallback host folds dir/x.ts under dir before calling perform',
  );
  assert.deepEqual(fallbackState.batchReport?.foldedSkipped, [
    { workspaceId: 'w1', path: 'dir/x.ts', coveredBy: 'dir' },
  ]);

  // 5. 验证组件折叠纯函数（含重复子项绑定最浅层祖先、跨 Workspace 隔离）与全部新 FileOperationOutcome 文案。
  const folded = foldSelectedItems([
    { key: 'w1:dir', workspaceId: 'w1', path: 'dir', entry: entry('dir', 'directory') },
    { key: 'w1:dir/x.ts', workspaceId: 'w1', path: 'dir/x.ts', entry: entry('dir/x.ts') },
    { key: 'w1:dir/x.ts', workspaceId: 'w1', path: 'dir/x.ts', entry: entry('dir/x.ts') },
    { key: 'w1:dir-2/z.ts', workspaceId: 'w1', path: 'dir-2/z.ts', entry: entry('dir-2/z.ts') },
    { key: 'w2:dir/x.ts', workspaceId: 'w2', path: 'dir/x.ts', entry: entry('dir/x.ts') },
  ]);
  assert.deepEqual(
    folded.effective.map((i) => i.key),
    ['w1:dir', 'w1:dir-2/z.ts', 'w2:dir/x.ts'],
  );
  assert.deepEqual(
    folded.folded.map((f) => [f.item.key, f.coveredBy]),
    [
      ['w1:dir/x.ts', 'dir'],
      ['w1:dir/x.ts', 'dir'],
    ],
  );

  assert.match(
    outcomeText({ outcome: 'crossWorkspace', sourceWorkspaceId: 'w1', targetWorkspaceId: 'w2' }),
    /不支持跨工作目录移动/,
  );
  assert.match(outcomeText({ outcome: 'intoSelfOrDescendant', path: 'dir', targetDir: 'dir/sub' }), /自身或其子目录/);
  assert.match(outcomeText({ outcome: 'sameParent', path: 'a.txt', targetDir: '' }), /无需移动/);
  assert.match(outcomeText({ outcome: 'subWorkspaceRoot', path: 'sub', workspaceId: 'w2' }), /已登记的子工作目录/);
  assert.match(outcomeText({ outcome: 'targetNotDirectory', targetDir: 'a.txt' }), /不是目录/);
});

test('ticket 158: end-to-end tree + editor sync migrates dirty tab paths and draft keys on move and marks trashed tabs deleted while leaving failed items untouched', async () => {
  const droppedDrafts: Array<{ workspaceId: string; target: string }> = [];
  const savedDrafts: Array<{ workspaceId: string; target: string; text: string }> = [];
  const diskExists = new Set<string>(['/ws/src/a.ts', '/ws/src/keep.ts']);
  let editorState: EditorState = { tabs: [], opening: false };

  const editor = followEditor(
    {
      open: async (path) => {
        const target = path.startsWith('/') ? path : `/ws/${path}`;
        return {
          outcome: 'opened',
          file: {
            path: target,
            target,
            inWorkspace: target.replace('/ws/', ''),
            version: { sha256: 'v1', size: 5 },
            content: { kind: 'text', text: 'orig\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
          },
        };
      },
      save: async () => {
        throw new Error('unused');
      },
      check: async (files) =>
        files.map((f) =>
          diskExists.has(f.target) ? { state: 'present', version: { sha256: 'v1', size: 5 } } : { state: 'deleted' },
        ),
      saveAs: async () => {
        throw new Error('unused');
      },
      putDraft: async (draft) => {
        savedDrafts.push({ workspaceId: draft.workspaceId, target: draft.target, text: draft.text });
        return savedDrafts.length;
      },
      dropDraft: async (workspaceId, target) => {
        droppedDrafts.push({ workspaceId, target });
      },
      recover: async () => [],
      recordDecision: async () => 'd',
      answerGate: async () => {},
      answerProbe: async () => {},
    },
    (next) => {
      editorState = next;
    },
  );

  await editor.attach('w1');
  await editor.open('src/a.ts');
  await editor.open('src/keep.ts');
  const snapshots = new Map<string, Snapshot>();
  for (const tab of editorState.tabs) {
    editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
    editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
    const snap: Snapshot = { generation: tab.generation, text: `dirty:${tab.key}`, eol: 'lf', revision: 2 };
    snapshots.set(tab.key, snap);
    await editor.persist(tab.key, snap);
  }

  let treeState: TreeState = { listings: {}, expanded: [''], working: false, busy: [] };
  const tree = followTree(
    {
      list: async (path) =>
        path === ''
          ? listed('', [entry('dst', 'directory'), entry('src', 'directory')])
          : path === 'src'
            ? listed('src', [
                ...(diskExists.has('/ws/src/a.ts') ? [entry('src/a.ts')] : []),
                ...(diskExists.has('/ws/src/keep.ts') ? [entry('src/keep.ts')] : []),
              ])
            : path === 'dst'
              ? listed('dst', diskExists.has('/ws/dst/a.ts') ? [entry('dst/a.ts')] : [])
              : listed(path, []),
      perform: async (op) => done(op),
      batchMove: async () => {
        diskExists.delete('/ws/src/a.ts');
        diskExists.add('/ws/dst/a.ts');
        return {
          outcome: 'completed',
          workspaceId: 'w1',
          targetDir: 'dst',
          succeeded: [
            {
              workspaceId: 'w1',
              fromPath: 'src/a.ts',
              toPath: 'dst/a.ts',
              fromAbsolute: '/ws/src/a.ts',
              toAbsolute: '/ws/dst/a.ts',
            },
          ],
          failed: [{ workspaceId: 'w1', path: 'src/keep.ts', outcome: { outcome: 'exists', path: 'dst/keep.ts' } }],
          folded: [],
        };
      },
      batchDelete: async () => {
        diskExists.delete('/ws/dst/a.ts');
        return {
          succeeded: [{ workspaceId: 'w1', path: 'dst/a.ts', absolute: '/ws/dst/a.ts' }],
          failed: [{ workspaceId: 'w1', path: 'src/keep.ts', outcome: { outcome: 'changed', path: 'src/keep.ts' } }],
          folded: [],
        };
      },
      busy: async (workspaceId) => ({ workspaceId, paths: [] }),
    },
    {
      open: async (path, workspaceId) => void (await editor.navigate(path, undefined, workspaceId)),
      moved: (move) => editor.moved(move, (key) => snapshots.get(key)!),
      removed: (absolute) => editor.removed(absolute),
      unsaved: (absolute) => unsavedUnder(editorState, absolute),
    },
    (next) => {
      treeState = next;
    },
  );

  await tree.attach('w1', '/ws');
  await tree.toggle('src');
  tree.select('src/a.ts');
  tree.toggleSelect('src/keep.ts');

  // 1. 拖放移动命中两个未保存脏标签 -> 先集中确认，再放行；仅成功的 src/a.ts 迁移标签与草稿键，失败的 src/keep.ts 保持原位。
  await tree.dropItems(selectedEntries(treeState), 'w1', 'dst', 'obj:dst');
  assert.equal(treeState.dialog?.kind, 'move');
  assert.equal(treeState.dialog?.confirmOnly, true);
  await tree.confirm('');

  assert.deepEqual(
    editorState.tabs.map((t) => [t.key, t.file.inWorkspace]),
    [
      ['/ws/dst/a.ts', 'dst/a.ts'],
      ['/ws/src/keep.ts', 'src/keep.ts'],
    ],
  );
  assert.ok(
    droppedDrafts.some((d) => d.workspaceId === 'w1' && d.target === '/ws/src/a.ts'),
    'old draft key is dropped on move',
  );
  assert.ok(
    savedDrafts.some((d) => d.workspaceId === 'w1' && d.target === '/ws/dst/a.ts' && d.text === 'dirty:/ws/src/a.ts'),
    'dirty content draft is persisted under migrated target path',
  );

  // 2. 批量移到废纸篓部分成功：仅成功的 dst/a.ts 标签标为「已在磁盘删除」且保留内容，失败的 src/keep.ts 不受影响。
  await tree.toggle('dst');
  tree.select('src/keep.ts');
  tree.toggleSelect('dst/a.ts');
  tree.startDelete();
  await tree.confirmDelete();

  const tabViews = tabsView(editorState);
  const movedTabView = tabViews.find((t) => t.key === '/ws/dst/a.ts')!;
  const keptTabView = tabViews.find((t) => t.key === '/ws/src/keep.ts')!;
  assert.equal(movedTabView.mark, '已在磁盘删除');
  assert.equal(movedTabView.dirty, true);
  assert.equal(keptTabView.mark, '');
  assert.equal(keptTabView.dirty, true);
});

test('ticket 158: MoveTargetDialog blocks disabled candidates without root fallback, non-Git workspaces avoid false Git warnings, and target path / refresh / anchor invariants hold', async () => {
  // 1. 非 Git 工作目录（notRepository）中，普通子目录与根目录绝不误标「不同 Git 仓库」，仅跨越嵌套仓库边界时才标。
  const nonGitStatus: GitTreeStatus = { state: 'notRepository', nested: ['vendor/nested-repo'] };
  assert.equal(crossesGitRepositoryBoundary(nonGitStatus, 'root.ts', 'src'), false);
  assert.equal(crossesGitRepositoryBoundary(nonGitStatus, 'src/a.ts', ''), false);
  assert.equal(crossesGitRepositoryBoundary(nonGitStatus, 'root.ts', 'vendor/nested-repo'), true);
  assert.equal(crossesGitRepositoryBoundary(nonGitStatus, 'vendor/nested-repo/a.ts', 'src'), true);
  assert.equal(crossesGitRepositoryBoundary(nonGitStatus, 'vendor/nested-repo/a.ts', 'vendor/nested-repo/sub'), false);
  assert.equal(crossesGitRepositoryBoundary(undefined, 'root.ts', 'src'), 'unknown');

  const b = batchBench({
    dirsByWs: {
      w1: {
        '': listed('', [
          entry('dir', 'directory'),
          entry('dst', 'directory'),
          entry('vendor', 'directory'),
          entry('root.ts'),
        ]),
        dir: listed('dir', [entry('dir/sub', 'directory')]),
        vendor: listed('vendor', [entry('vendor/nested-repo', 'directory')]),
      },
    },
    gitByWs: { w1: nonGitStatus },
  });
  await b.tree.attach('w1', '/ws');
  await b.tree.toggle('dir');
  await b.tree.toggle('vendor');

  b.tree.select('root.ts');
  b.tree.startMove();
  const rootFileCands = moveTargetCandidates(b.last(), '', nonGitStatus);
  const byPath = new Map(rootFileCands.map((c) => [c.path, c]));
  assert.equal(byPath.get('')?.crossesGitRepo, false, 'non-Git root must not be flagged as different Git repo');
  assert.equal(byPath.get('dst')?.crossesGitRepo, false, 'regular dir in non-Git workspace must not be flagged');
  assert.equal(byPath.get('vendor/nested-repo')?.crossesGitRepo, true, 'crossing into nested repo must be flagged');
  // 顶层文件默认高亮应跳过禁用的根目录（index 0），选中首个可用目录（dir）。
  assert.equal(defaultMoveCandidateIndex(rootFileCands), 1);

  // 2. 选中 dir/sub 打开「移动到…」后，高亮禁用的 dir 或 dir/sub 时提交被阻断，绝不回退到 query='' 误移入根目录。
  b.tree.cancel();
  b.tree.select('dir/sub');
  b.tree.startMove();
  const subCands = moveTargetCandidates(b.last(), '', nonGitStatus);
  const dirIdx = subCands.findIndex((c) => c.path === 'dir');
  const selfIdx = subCands.findIndex((c) => c.path === 'dir/sub');
  const dstIdx = subCands.findIndex((c) => c.path === 'dst');
  assert.deepEqual(resolveMoveDialogSubmission(subCands, dirIdx, ''), {
    kind: 'blocked',
    reason: '已在当前目录',
  });
  assert.deepEqual(resolveMoveDialogSubmission(subCands, selfIdx, ''), {
    kind: 'blocked',
    reason: '不能移入自身或子目录',
  });
  assert.deepEqual(resolveMoveDialogSubmission(subCands, dstIdx, ''), {
    kind: 'submit',
    targetDir: 'dst',
    targetDirObject: 'obj:dst',
  });
  // 仅当无匹配候选时，才提交手输原始 query。
  assert.deepEqual(resolveMoveDialogSubmission([], -1, 'custom/unloaded'), {
    kind: 'submit',
    targetDir: 'custom/unloaded',
  });

  // 3. normalizeTargetDir 仅把空串、'.'、单独 '/' 规范化为根目录，保留任意以 '/' 开头的绝对路径交由宿主拒绝。
  assert.equal(normalizeTargetDir(''), '');
  assert.equal(normalizeTargetDir(' . '), '');
  assert.equal(normalizeTargetDir('/'), '');
  assert.equal(normalizeTargetDir('dst///'), 'dst');
  assert.equal(normalizeTargetDir('/etc'), '/etc');
  assert.equal(normalizeTargetDir('/etc/passwd'), '/etc/passwd');

  // 4. 移动目标若通过工作区内 symlink 别名落盘到规范父目录，同时刷新规范目标父目录；全失败 DnD 保留 selectionAnchorKey。
  const aliasBench = batchBench({
    onBatchMove: () => ({
      outcome: 'completed',
      workspaceId: 'w1',
      targetDir: 'alias_dst',
      succeeded: [
        {
          workspaceId: 'w1',
          fromPath: 'a.txt',
          toPath: 'real_dst/a.txt',
          fromAbsolute: '/ws/a.txt',
          toAbsolute: '/ws/real_dst/a.txt',
        },
      ],
      failed: [],
      folded: [],
    }),
  });
  await aliasBench.tree.attach('w1', '/ws');
  aliasBench.calls.lists.length = 0;
  aliasBench.tree.select('a.txt');
  await aliasBench.tree.dropItems(selectedEntries(aliasBench.last()), 'w1', 'alias_dst');
  const refreshed = aliasBench.calls.lists.map((c) => c.path);
  assert.ok(refreshed.includes('alias_dst'));
  assert.ok(refreshed.includes('real_dst'), 'canonical parentOf(moved.toPath) must also refresh');

  const failBench = batchBench({
    onBatchMove: () => ({
      outcome: 'completed',
      workspaceId: 'w1',
      targetDir: 'dst',
      succeeded: [],
      failed: [{ workspaceId: 'w1', path: 'a.txt', outcome: { outcome: 'exists', path: 'dst/a.txt' } }],
      folded: [],
    }),
  });
  await failBench.tree.attach('w1', '/ws');
  failBench.tree.select('a.txt');
  assert.equal(failBench.last().selectionAnchorKey, 'a.txt');
  await failBench.tree.dropItems(selectedEntries(failBench.last()), 'w1', 'dst');
  assert.equal(failBench.last().selectionAnchorKey, 'a.txt', 'total-failure DnD preserves selectionAnchorKey');
});

test('票 182: buildFileTreeMenuItems and nextTreeMenuState project file tree action menu cleanly', () => {
  const entryTarget = {
    kind: 'entry' as const,
    key: 'w1:src/app.ts',
    workspaceId: 'w1',
    path: 'src/app.ts',
    absolute: '/repo/src/app.ts',
  };
  const singleItems = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: true,
  });
  assert.deepEqual(
    singleItems.map((item) => item.id),
    ['createFile', 'createDirectory', 'rename', 'move', 'delete', 'sep-aux', 'reveal', 'copyPath', 'attach'],
  );
  const deleteItem = singleItems.find((item) => item.id === 'delete');
  assert.ok(deleteItem && deleteItem.kind === 'item' && deleteItem.danger === true);
  assert.equal(deleteItem.label, '删除');
  const attachItem = singleItems.find((item) => item.id === 'attach');
  assert.ok(attachItem && attachItem.kind === 'item' && attachItem.label === '添加到上下文');

  // Non-primary root includes 设为当前工作目录 and omits entry-only rename/move/delete
  const rootItems = buildFileTreeMenuItems({
    target: { kind: 'root', key: 'w2:', workspaceId: 'w2', rootPath: '/repo-b', label: 'repo-b' },
    selectionCount: 0,
    canSetActiveWorkspace: true,
    canAttach: false,
  });
  assert.deepEqual(
    rootItems.map((item) => item.id),
    ['setActiveWorkspace', 'sep-workspace', 'createFile', 'createDirectory', 'sep-aux', 'reveal', 'copyPath'],
  );
  assert.equal(rootItems[0]?.kind === 'item' ? rootItems[0].label : '', '设为当前工作目录');

  // Entry without absolute path and without attach omits sep-aux; with attach only includes sep-aux + attach
  const bareEntryItems = buildFileTreeMenuItems({
    target: { kind: 'entry', key: 'a.ts', path: 'a.ts' },
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: false,
  });
  assert.deepEqual(
    bareEntryItems.map((item) => item.id),
    ['createFile', 'createDirectory', 'rename', 'move', 'delete'],
  );
  const attachOnlyEntryItems = buildFileTreeMenuItems({
    target: { kind: 'entry', key: 'a.ts', path: 'a.ts' },
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: true,
  });
  assert.deepEqual(
    attachOnlyEntryItems.map((item) => item.id),
    ['createFile', 'createDirectory', 'rename', 'move', 'delete', 'sep-aux', 'attach'],
  );

  // Batch multi-selection folds to move + batch delete
  const batchItems = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 3,
    canSetActiveWorkspace: true,
    canAttach: true,
  });
  assert.deepEqual(batchItems, [
    { kind: 'item', id: 'move', label: '移动到…' },
    { kind: 'item', id: 'delete', label: '移到废纸篓（3）', danger: true },
  ]);

  // nextTreeMenuState clamps to viewport, toggles on repeated more-button click, and blocks when disabled
  const opened = nextTreeMenuState(null, {
    target: entryTarget,
    source: 'more',
    x: 1260,
    y: 780,
    menuWidth: 200,
    menuHeight: 220,
    viewport: { width: 1280, height: 800 },
    disabled: false,
  });
  assert.deepEqual(opened, { target: entryTarget, source: 'more', left: 1072, top: 572 });
  assert.equal(
    nextTreeMenuState(opened, {
      target: entryTarget,
      source: 'more',
      x: 100,
      y: 100,
      menuWidth: 200,
      menuHeight: 220,
      viewport: { width: 1280, height: 800 },
      disabled: false,
    }),
    null,
  );
  const switched = nextTreeMenuState(opened, {
    target: { ...entryTarget, key: 'w1:src/other.ts', path: 'src/other.ts' },
    source: 'more',
    x: 100,
    y: 120,
    menuWidth: 200,
    menuHeight: 220,
    viewport: { width: 1280, height: 800 },
    disabled: false,
  });
  assert.equal(switched?.target.key, 'w1:src/other.ts');
  assert.equal(
    nextTreeMenuState(opened, {
      target: entryTarget,
      source: 'context',
      x: 100,
      y: 100,
      menuWidth: 200,
      menuHeight: 220,
      viewport: { width: 1280, height: 800 },
      disabled: true,
    }),
    null,
  );
});

test('票 182 R1: buildFileTreeMenuItems merges Git file actions with separator and working disabled state, and resolveContextMenuRow prefers DOM row key', () => {
  const entryTarget = {
    kind: 'entry' as const,
    key: 'w1:src/app.ts',
    workspaceId: 'w1',
    path: 'src/app.ts',
    absolute: '/repo/src/app.ts',
  };
  const withGit = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: false,
    gitActions: [
      { kind: 'stage', label: '暂存整个文件' },
      { kind: 'unstage', label: '取消暂存整个文件' },
      { kind: 'discard', label: '放弃更改…' },
    ],
    gitWorking: false,
  });
  assert.deepEqual(
    withGit.map((item) => item.id),
    [
      'createFile',
      'createDirectory',
      'rename',
      'move',
      'delete',
      'sep-aux',
      'reveal',
      'copyPath',
      'sep-git',
      'gitStage',
      'gitUnstage',
      'gitDiscard',
    ],
  );
  const gitDiscard = withGit.find((item) => item.id === 'gitDiscard');
  assert.ok(gitDiscard && gitDiscard.kind === 'item');
  assert.equal(gitDiscard.danger, true);
  assert.equal(gitDiscard.disabled, undefined);

  const gitWorking = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: false,
    gitActions: [{ kind: 'stage', label: '暂存整个文件' }],
    gitWorking: true,
  });
  const stageWorking = gitWorking.find((item) => item.id === 'gitStage');
  assert.ok(stageWorking && stageWorking.kind === 'item');
  assert.equal(stageWorking.disabled, true);
  assert.equal(stageWorking.danger, undefined);

  // Empty gitActions omits sep-git
  const noGit = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 1,
    canSetActiveWorkspace: false,
    canAttach: false,
    gitActions: [],
    gitWorking: false,
  });
  assert.equal(
    noGit.some((item) => item.id === 'sep-git'),
    false,
  );

  // Multi-selection omits Git actions even if passed
  const batchWithGit = buildFileTreeMenuItems({
    target: entryTarget,
    selectionCount: 2,
    canSetActiveWorkspace: false,
    canAttach: false,
    gitActions: [{ kind: 'stage', label: '暂存整个文件' }],
    gitWorking: false,
  });
  assert.deepEqual(
    batchWithGit.map((item) => item.id),
    ['move', 'delete'],
  );

  // resolveContextMenuRow prefers DOM-focused row key (e.g. after Tab navigation), falling back to isRowFocused
  const rows: Row[] = [
    {
      kind: 'note',
      key: 'note-1',
      depth: 0,
      text: 'note',
      mark: '',
      tone: 'faint',
      selected: false,
      expanded: undefined,
      busy: false,
    },
    {
      kind: 'entry',
      key: 'a.ts',
      path: 'a.ts',
      name: 'a.ts',
      entry: entry('a.ts'),
      depth: 0,
      text: 'a.ts',
      mark: '',
      tone: 'primary',
      selected: true,
      expanded: undefined,
      busy: false,
    },
    {
      kind: 'entry',
      key: 'b.ts',
      path: 'b.ts',
      name: 'b.ts',
      entry: entry('b.ts'),
      depth: 0,
      text: 'b.ts',
      mark: '',
      tone: 'primary',
      selected: false,
      expanded: undefined,
      busy: false,
    },
  ];
  const state: TreeState = { listings: {}, expanded: [''], working: false, busy: [], focusedKey: 'b.ts' };
  assert.equal(resolveContextMenuRow(rows, state, 'a.ts')?.key, 'a.ts');
  assert.equal(resolveContextMenuRow(rows, state, 'note-1')?.key, 'b.ts');
  assert.equal(resolveContextMenuRow(rows, state, undefined)?.key, 'b.ts');
  const noteFocused: TreeState = { listings: {}, expanded: [''], working: false, busy: [], focusedKey: 'note-1' };
  assert.equal(resolveContextMenuRow(rows, noteFocused, undefined), undefined);
});
