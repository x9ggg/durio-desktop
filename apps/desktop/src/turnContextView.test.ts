// 票 60：下一 Turn 的附件、继续的任务，以及 Trace 中 Turn 上下文记录的展示。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { AttachmentRequest, ContextItem, RunSummary, TurnView } from '@durio/protocol';
import type { Tab } from './editorView.ts';
import {
  addAttachment,
  attachmentLabel,
  composerTask,
  contentText,
  inWorkspace,
  resetTaskSelection,
  removeAttachment,
  pickSelection,
  selectionAttachment,
  selectionFrom,
  treeAttachment,
  turnContextView,
} from './turnContextView.ts';
import type { TreeState } from './fileTreeView.ts';

const file = (path: string): AttachmentRequest => ({ kind: 'file', path });
const sel = (path: string, startLine: number, endLine: number, text = 'x'): AttachmentRequest => ({
  kind: 'selection',
  path,
  startLine,
  endLine,
  text,
  base: 'b',
});

test('attachments keep the order they were added in and the same file or selection is added once', () => {
  let list: AttachmentRequest[] = [];
  list = addAttachment(list, file('a.md'));
  list = addAttachment(list, sel('src/a.ts', 2, 3));
  list = addAttachment(list, file('a.md'));
  list = addAttachment(list, sel('src/a.ts', 2, 3));
  list = addAttachment(list, sel('src/a.ts', 4, 4));
  assert.deepEqual(list, [file('a.md'), sel('src/a.ts', 2, 3), sel('src/a.ts', 4, 4)]);

  assert.deepEqual(removeAttachment(list, 1), [file('a.md'), sel('src/a.ts', 4, 4)]);
  assert.equal(attachmentLabel(file('a.md')), 'a.md');
  assert.equal(attachmentLabel(sel('src/a.ts', 2, 3)), 'src/a.ts 第 2–3 行');
  assert.equal(attachmentLabel(sel('src/a.ts', 4, 4)), 'src/a.ts 第 4 行');
});

const tab = (over: { inWorkspace?: string | null; dirty?: boolean } = {}): Tab => {
  const version = { sha256: 'disk-sha', size: 10 };
  return {
    key: '/ws/src/a.ts',
    workspaceId: 'w1',
    file: {
      path: '/ws/src/a.ts',
      target: '/ws/src/a.ts',
      inWorkspace: over.inWorkspace === undefined ? 'src/a.ts' : over.inWorkspace,
      version,
      content: { kind: 'text', text: 'a\nb\nc\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
    },
    generation: 0,
    base: version,
    saved: { revision: 1, eol: 'lf' },
    current: { revision: over.dirty ? 2 : 1, eol: 'lf' },
    saving: false,
    savedHere: false,
  };
};

test('a selection in a saved buffer becomes an attachment bound to the disk version the buffer shows', () => {
  assert.deepEqual(
    selectionAttachment(tab(), { generation: 0, startLine: 2, endLine: 3, endColumn: 2, text: 'b\nc' }),
    {
      attachment: { kind: 'selection', path: 'src/a.ts', startLine: 2, endLine: 3, text: 'b\nc', base: 'disk-sha' },
    },
  );
  // 选到下一行行首：那一行没有选中任何字符，不算在范围里。
  assert.deepEqual(
    selectionAttachment(tab(), { generation: 0, startLine: 1, endLine: 3, endColumn: 1, text: 'a\nb\n' }),
    {
      attachment: { kind: 'selection', path: 'src/a.ts', startLine: 1, endLine: 2, text: 'a\nb', base: 'disk-sha' },
    },
  );
});

test('a selection that the host could not match to a disk version is not added, with the reason', () => {
  const problem = (t: Tab, s?: Parameters<typeof selectionAttachment>[1]) => selectionAttachment(t, s).problem ?? '';
  const some = { generation: 0, startLine: 1, endLine: 1, endColumn: 2, text: 'a' };
  assert.match(problem(tab({ dirty: true }), some), /未保存/);
  assert.match(problem(tab({ inWorkspace: null }), some), /Workspace/);
  assert.match(problem(tab(), undefined), /选中/);
  assert.match(problem(tab(), { ...some, text: '' }), /选中/);
  assert.equal(selectionAttachment(tab({ dirty: true }), some).attachment, undefined);
});

const run = (over: Partial<RunSummary>): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  input: 'build a todo app',
  status: { state: 'completed' },
  output: null,
  traceGap: null,
  acceptedAt: 1,
  endedAt: 2,
  modelRequestCount: 1,
  pause: null,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: null,
  lastAttemptUnreachable: false,
  contentClearedAt: null,
  ...over,
});

test('the composer says whether the next input continues a task or starts a new goal', () => {
  const runs = [
    run({ id: 'r3', taskId: 't2', turnSeq: 1, input: 'other goal' }),
    run({ id: 'r2', taskId: 't1', turnSeq: 2, input: 'add delete' }),
    run({ id: 'r1', taskId: 't1', turnSeq: 1, input: 'build a todo app' }),
  ];
  const continuing = composerTask(runs, 't1');
  assert.equal(continuing.continuing, true);
  assert.match(continuing.line, /build a todo app/);
  assert.match(continuing.line, /第 3 轮/);
  assert.match(composerTask(runs, 't2').line, /「other goal」· 这次是第 2 轮/, 'a task with one turn so far');
  const fresh = composerTask(runs, null);
  assert.equal(fresh.continuing, false);
  assert.match(fresh.line, /新任务/);
});

test('a task just accepted but not yet in the run list is what the composer continues', () => {
  const runs = [run({ id: 'r1', taskId: 't1', turnSeq: 1, input: 'build a todo app' })];
  const accepted = composerTask(runs, 't2');
  assert.equal(accepted.continuing, true, 'the next send uses taskId t2, so it is not a new task');
  assert.doesNotMatch(accepted.line, /新任务/);
  assert.match(accepted.line, /继续刚受理的任务/);
});

test('starting a new Task keeps the selected trace but clears the Session continuation target', () => {
  const picked = { workspaceId: 'w', task: 'task', run: 'run' };
  assert.deepEqual(resetTaskSelection(picked), { workspaceId: 'w', task: null, run: 'run' });
  assert.equal(picked.task, 'task', 'the prior selection is not mutated');
  assert.equal(resetTaskSelection(undefined), undefined);
});

test('switching workspace shows only its runs and does not continue a task from another workspace', () => {
  const runs = [
    run({ id: 'r2', taskId: 't2', workspaceId: 'w2', input: 'card goal' }),
    run({ id: 'r1', taskId: 't1', workspaceId: 'w1', input: 'build a todo app' }),
  ];
  const picked = { workspaceId: 'w1', task: 't1', run: 'r1' };
  const away = inWorkspace(runs, 'w2', picked);
  assert.deepEqual(
    away.runs.map((r) => r.id),
    ['r2'],
  );
  assert.equal(away.task, null, 'the task of w1 is not the default target in w2');
  assert.equal(away.run, undefined, 'the run of w1 is not shown as selected in w2');
  assert.match(composerTask(away.runs, away.task).line, /新任务/);
  const back = inWorkspace(runs, 'w1', picked);
  assert.deepEqual(back, { runs: [runs[1]], task: 't1', run: 'r1' }, 'switching back continues the task');
  assert.deepEqual(inWorkspace(runs, undefined, picked), { runs: [], task: null, run: undefined });
});

test('a run just accepted keeps the next input on its task before the run list is read again', () => {
  const listed = [run({ id: 'r1', taskId: 't1', workspaceId: 'w1' })];
  const accepted = { workspaceId: 'w1', task: 't9', run: 'r9' };
  assert.deepEqual(
    inWorkspace(listed, 'w1', accepted),
    { runs: listed, task: 't9', run: 'r9' },
    'the accepted task and run belong to w1 although the list does not show them yet',
  );
  assert.deepEqual(inWorkspace(listed, 'w2', accepted), { runs: [], task: null, run: undefined });
  assert.deepEqual(inWorkspace(listed, 'w1', undefined), { runs: listed, task: null, run: undefined });
});

const item = (over: Partial<ContextItem>): ContextItem => ({
  ordinal: 1,
  role: 'instructionFile',
  path: 'AGENTS.md',
  lines: null,
  version: { sha256: 'abcdef0123456789', size: 40 },
  state: { state: 'sent', snapshot: 'blob', bytes: 40, truncated: false },
  ...over,
});

test('each context record shows its source, version and whether its content reached the model', () => {
  const turn: TurnView = {
    id: 'u1',
    gateChoice: 'diskOnly',
    context: [
      item({ state: { state: 'sent', snapshot: 'blob', bytes: 32768, truncated: true } }),
      item({ ordinal: 2, path: 'CLAUDE.md', state: { state: 'notLoaded', reason: '已有 AGENTS.md' } }),
      item({ ordinal: 3, role: 'projectManifest', path: 'package.json', state: { state: 'read' } }),
      item({
        ordinal: 4,
        role: 'projectManifest',
        path: 'pnpm-lock.yaml',
        version: null,
        state: { state: 'missing', reason: 'denied' },
      }),
      item({ ordinal: 5, role: 'projectFacts', path: null, version: null }),
      item({ ordinal: 6, role: 'attachment', path: 'src/a.ts', lines: { start: 2, end: 3 } }),
      item({ ordinal: 7, path: 'AGENTS.md', version: null, state: { state: 'absent' } }),
    ],
  };

  const view = turnContextView(turn);

  assert.ok(
    view.notes.some((n) => n.includes('只用磁盘版')),
    view.notes.join('|'),
  );
  const rows = view.rows;
  assert.equal(rows.length, 7);
  assert.match(rows[0]!.title, /说明文件.*AGENTS\.md/);
  assert.match(rows[0]!.detail, /32768 字节/);
  assert.match(rows[0]!.detail, /截断/);
  assert.match(rows[0]!.detail, /abcdef01/);
  assert.deepEqual([rows[0]!.tone, rows[0]!.viewable], ['ok', true]);
  assert.match(rows[1]!.detail, /未加载.*已有 AGENTS\.md/);
  assert.equal(rows[1]!.viewable, false);
  assert.match(rows[2]!.detail, /已读取/);
  assert.match(rows[2]!.detail, /未交给模型/);
  assert.match(rows[3]!.detail, /缺口.*denied/);
  assert.equal(rows[3]!.tone, 'err');
  assert.match(rows[4]!.title, /项目事实/);
  assert.match(rows[5]!.title, /附件.*src\/a\.ts 第 2–3 行/);
  assert.match(rows[6]!.detail, /没有这个文件/);
});

test('a turn accepted before context was recorded says so instead of showing an empty context', () => {
  const view = turnContextView({ id: 'u0', gateChoice: null, context: null });
  assert.deepEqual(view.rows, []);
  assert.ok(
    view.notes.some((n) => n.includes('未记录上下文')),
    view.notes.join('|'),
  );
  assert.ok(!turnContextView({ id: 'u1', gateChoice: null, context: [] }).notes.some((n) => n.includes('未记录')));
});

test('a snapshot that is gone reads as missing, not as empty content', () => {
  assert.match(contentText(null), /缺失/);
  assert.equal(contentText(''), '');
  assert.equal(contentText('SYNTHETIC'), 'SYNTHETIC');
});

test('the file selected in the tree can be added to the next turn; a folder or nothing cannot', () => {
  const state = (selected?: string): TreeState => ({
    listings: {
      '': {
        kind: 'listed',
        entries: [
          { name: 'src', path: 'src', kind: 'directory', ignored: false, object: 'o1' },
          { name: 'a.md', path: 'a.md', kind: 'file', ignored: false, object: 'o2' },
        ],
        total: 2,
        unnamed: 0,
      },
    },
    expanded: [''],
    working: false,
    busy: [],
    selected,
  });
  assert.deepEqual(treeAttachment(state('a.md')), { kind: 'file', path: 'a.md' });
  assert.equal(treeAttachment(state('src')), undefined);
  assert.equal(treeAttachment(state()), undefined);
});

test('an editor selection reads its range and text; no range or an empty one is no selection', () => {
  const range = (empty: boolean) => ({
    startLineNumber: 2,
    endLineNumber: 3,
    endColumn: 4,
    isEmpty: () => empty,
  });
  assert.deepEqual(
    selectionFrom(range(false), () => 'b\nc'),
    { startLine: 2, endLine: 3, endColumn: 4, text: 'b\nc' },
  );
  assert.equal(
    selectionFrom(range(true), () => 'x'),
    undefined,
  );
  assert.equal(
    selectionFrom(null, () => 'x'),
    undefined,
  );
});

test('adding the editor selection uses the active tab, and without one says there is nothing to add', () => {
  const state = { tabs: [tab()], active: '/ws/src/a.ts', opening: false };
  const picked = pickSelection(state, { generation: 0, startLine: 1, endLine: 1, endColumn: 2, text: 'a' });
  assert.equal(picked.attachment?.kind, 'selection');
  assert.match(pickSelection({ ...state, active: undefined }, undefined).problem ?? '', /没有打开/);
  assert.deepEqual(addAttachment([file('a.md')], undefined), [file('a.md')], 'nothing picked, nothing added');
});
