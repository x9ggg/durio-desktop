// 票 52：文件树的懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。宿主替身立即应答，列出结果与操作
// 结果由测试设定；断言只看树的状态、发给宿主的请求与对编辑器的影响。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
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
  dialogView,
  filesPanelView,
  followTree,
  gitRowsForTree,
  isMultiRootTree,
  noticeText,
  rootHeaderText,
  selectedTarget,
  treeNodeKey,
  treeRows,
  workspaceRootLabels,
  workspaceTarget,
  type Row,
  type TreeState,
} from './fileTreeView.ts';
import type { Move } from './editorView.ts';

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
): GitTreeStatus {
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
    nested: [],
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
