// 票 52：文件树的懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。宿主替身立即应答，列出结果与操作
// 结果由测试设定；断言只看树的状态、发给宿主的请求与对编辑器的影响。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  BusyFiles,
  EntryKind,
  FileOperation,
  FileOperationOutcome,
  ListDirectory,
  TreeEntry,
} from '@durio/protocol';
import {
  dialogView,
  filesPanelView,
  followTree,
  noticeText,
  treeRows,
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
