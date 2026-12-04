// 票 60：下一 Turn 的附件、继续的任务，以及 Trace 中 Turn 上下文记录的展示。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  AttachmentRequest,
  ContextItem,
  ProjectWorkspaceView,
  RunSummary,
  TurnView,
  WorkspaceView,
} from '@durio/protocol';
import type { Tab } from './editorView.ts';
import {
  addAttachment,
  attachmentLabel,
  composerTask,
  composerWorkspaceSelector,
  contentText,
  inProjectScope,
  inWorkspace,
  instructionsToggleView,
  resetTaskSelection,
  removeAttachment,
  runWorkspaceFilterOptions,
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
  projectId: 'p1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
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
  followupCount: 0,
  pendingFollowupCount: 0,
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

// —— 票 148：Composer 目标 Workspace 选择器、跨根附件、NotLoaded 渲染与 Run 列表筛选 ——

const wsView = (id: string, projectId: string, rootPath: string, available = true): WorkspaceView => ({
  workspace: { id, projectId, rootPath, registeredAt: 1 },
  directory: available
    ? { state: 'available', empty: false }
    : { state: 'unavailable', problem: { kind: 'missing', detail: 'ENOENT' } },
});

const projectRun = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  projectId: 'p1',
  workspaceId: 'wA',
  workspaceRoot: '/repos/repo-a',
  workspaceLabel: 'repo-a',
  workspaceRemoved: false,
  input: 'first turn',
  status: { state: 'running' },
  output: null,
  traceGap: null,
  acceptedAt: 1,
  endedAt: null,
  modelRequestCount: 0,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: null,
  lastAttemptUnreachable: false,
  contentClearedAt: null,
  followupCount: 0,
  pendingFollowupCount: 0,
  pause: null,
  ...over,
});

test('票 148: composer target Workspace selector hides for 1 root, shows for multi-root, and switching only changes the next Run target', () => {
  const wA = wsView('wA', 'p1', '/repos/repo-a');
  const wB = wsView('wB', 'p1', '/repos/repo-b');

  const single = composerWorkspaceSelector([wA], undefined, wA);
  assert.equal(single.visible, false);
  assert.equal(single.target?.workspace.id, 'wA');

  // Multi-root project: switching target to wB affects only the selector target, never mutating an in-flight Run on wA.
  const inFlight = projectRun({ id: 'r-live', workspaceId: 'wA', workspaceRoot: '/repos/repo-a' });
  const multi = composerWorkspaceSelector([wA, wB], 'wB', wA);
  assert.equal(multi.visible, true);
  assert.equal(multi.target?.workspace.id, 'wB');
  assert.deepEqual(
    multi.options.map((o) => [o.id, o.label, o.available]),
    [
      ['wA', 'repo-a', true],
      ['wB', 'repo-b', true],
    ],
  );
  assert.equal(inFlight.workspaceId, 'wA');
  assert.equal(inFlight.workspaceRoot, '/repos/repo-a');

  // If the previously selected Workspace is no longer in the project, fall back to the fallback/available root.
  const afterRemove = composerWorkspaceSelector([wA], 'wB', wA);
  assert.equal(afterRemove.visible, false);
  assert.equal(afterRemove.target?.workspace.id, 'wA');
});

test('票 148: inProjectScope keeps continuing Task across sibling Workspaces, isolates other Projects, and filters runs', () => {
  const rA = projectRun({ id: 'r1', taskId: 't1', turnSeq: 1, projectId: 'p1', workspaceId: 'wA' });
  const rB = projectRun({
    id: 'r2',
    taskId: 't1',
    turnSeq: 2,
    projectId: 'p1',
    workspaceId: 'wB',
    workspaceRoot: '/repos/repo-b',
    workspaceLabel: 'repo-b',
  });
  const rGone = projectRun({
    id: 'r0',
    taskId: 't0',
    turnSeq: 1,
    projectId: 'p1',
    workspaceId: 'wGone',
    workspaceRoot: '/repos/repo-gone',
    workspaceLabel: 'repo-gone',
    workspaceRemoved: true,
  });
  const rOtherProject = projectRun({ id: 'r9', taskId: 't9', projectId: 'p2', workspaceId: 'wOther' });

  const pickedInP1 = { workspaceId: 'wA', projectId: 'p1', task: 't1', run: 'r1' };
  const allP1 = inProjectScope([rB, rA, rGone, rOtherProject], 'p1', null, pickedInP1, new Set(['wA', 'wB']));
  assert.deepEqual(
    allP1.runs.map((r) => r.id),
    ['r2', 'r1', 'r0'],
  );
  assert.equal(allP1.task, 't1', 'same-project Task continuation survives across sibling Workspaces');

  const onlyB = inProjectScope([rB, rA, rGone, rOtherProject], 'p1', 'wB', pickedInP1, new Set(['wA', 'wB']));
  assert.deepEqual(
    onlyB.runs.map((r) => r.id),
    ['r2'],
  );
  assert.equal(onlyB.task, 't1');

  const inP2 = inProjectScope([rB, rA, rOtherProject], 'p2', null, pickedInP1, new Set(['wOther']));
  assert.deepEqual(
    inP2.runs.map((r) => r.id),
    ['r9'],
  );
  assert.equal(inP2.task, null, 'other Project must never inherit p1 Task continuation');
  assert.equal(inP2.run, undefined);

  const filter = runWorkspaceFilterOptions(
    [wsView('wA', 'p1', '/repos/repo-a'), wsView('wB', 'p1', '/repos/repo-b')],
    [rB, rA, rGone],
  );
  assert.equal(filter.shown, true);
  assert.deepEqual(filter.options, [
    { value: '', label: '全部工作目录', removed: false },
    { value: 'wA', label: 'repo-a', removed: false },
    { value: 'wB', label: 'repo-b', removed: false },
    { value: 'wGone', label: 'repo-gone（已移除）', removed: true },
  ]);
});

test('票 148: multi-root tree/selection attachments record source workspaceId and format with workspace labels', () => {
  const multiTree: TreeState = {
    listings: {
      'wB:': {
        kind: 'listed',
        entries: [{ name: 'api.ts', path: 'api.ts', kind: 'file', ignored: false, object: 'o1' }],
        total: 1,
        unnamed: 0,
      },
    },
    expanded: ['wB:'],
    working: false,
    busy: [],
    selected: 'api.ts',
    selectedWorkspaceId: 'wB',
    roots: [
      { workspaceId: 'wA', label: 'repo-a', rootPath: '/repos/repo-a', available: true },
      { workspaceId: 'wB', label: 'repo-b', rootPath: '/repos/repo-b', available: true },
    ],
  };
  const attachedFile = treeAttachment(multiTree);
  assert.deepEqual(attachedFile, { kind: 'file', path: 'api.ts', workspaceId: 'wB' });

  const labels = new Map([
    ['wA', 'repo-a'],
    ['wB', 'repo-b'],
  ]);
  assert.equal(attachmentLabel(attachedFile!, labels), '[repo-b] api.ts');

  const tabB: Tab = { ...tab(), key: '/repos/repo-b/src/a.ts', workspaceId: 'wB' };
  const picked = pickSelection(
    { tabs: [tabB], active: tabB.key, workspaceId: 'wA' },
    { generation: 0, startLine: 2, endLine: 3, endColumn: 2, text: 'b\nc' },
    true,
  );
  assert.deepEqual(picked.attachment, {
    kind: 'selection',
    path: 'src/a.ts',
    workspaceId: 'wB',
    startLine: 2,
    endLine: 3,
    text: 'b\nc',
    base: 'disk-sha',
  });
  assert.equal(attachmentLabel(picked.attachment!, labels), '[repo-b] src/a.ts 第 2–3 行');
});

test('票 148: turnContextView renders workspace attribution, disabled instructions, and sibling NotLoaded rows', () => {
  const items: ContextItem[] = [
    {
      ordinal: 1,
      role: 'instructionFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: 'AGENTS.md',
      lines: null,
      version: null,
      state: { state: 'notLoaded', reason: '已按 Workspace 关闭说明文件加载' },
    },
    {
      ordinal: 2,
      role: 'instructionFile',
      workspaceId: 'wB',
      workspaceLabel: 'repo-b',
      path: 'AGENTS.md',
      lines: null,
      version: null,
      state: { state: 'notLoaded', reason: '非本次目标工作目录，需要时读取' },
    },
    {
      ordinal: 3,
      role: 'attachment',
      workspaceId: 'wB',
      workspaceLabel: 'repo-b',
      path: 'src/schema.ts',
      lines: { start: 1, end: 5 },
      version: { sha256: '1234567890abcdef', size: 80 },
      state: { state: 'sent', snapshot: 'blob-1', bytes: 80, truncated: false },
    },
  ];
  const turn: TurnView = { id: 'u1', gateChoice: null, context: items };
  const view = turnContextView(turn, false, 'wA');
  assert.deepEqual(view.rows, [
    {
      ordinal: 1,
      title: '说明文件 · [repo-a] AGENTS.md',
      detail: '未加载：已按 Workspace 关闭说明文件加载',
      tone: 'active',
      viewable: false,
    },
    {
      ordinal: 2,
      title: '说明文件 · [repo-b] AGENTS.md',
      detail: '未加载：非本次目标工作目录，需要时读取',
      tone: 'active',
      viewable: false,
    },
    {
      ordinal: 3,
      title: '附件 · [repo-b] src/schema.ts 第 1–5 行',
      detail: '已交给模型 · 80 字节 · 版本 12345678（80 字节）',
      tone: 'ok',
      viewable: true,
    },
  ]);

  const wA = wsView('wA', 'p1', '/repos/repo-a');
  const wB = wsView('wB', 'p1', '/repos/repo-b');
  const projectWorkspaces: ProjectWorkspaceView[] = [
    {
      workspace: wA.workspace,
      directory: wA.directory,
      active: true,
      instructionsDisabled: true,
      relocation: null,
    },
    {
      workspace: wB.workspace,
      directory: wB.directory,
      active: false,
      instructionsDisabled: false,
      relocation: null,
    },
  ];
  const toggleA = instructionsToggleView(wA, projectWorkspaces, false);
  const toggleB = instructionsToggleView(wB, projectWorkspaces, false);
  assert.equal(toggleA.shown, true);
  assert.equal(toggleA.enabled, false);
  assert.match(toggleA.statusText, /已关闭/);
  assert.equal(toggleB.enabled, true);
  assert.match(toggleB.statusText, /已开启/);
});

test('票 155: turnContextView distinguishes globalInstructions, instructionFile, ruleFile, triggerPath, and ContextBreakdown tokens', () => {
  const items: ContextItem[] = [
    {
      ordinal: 1,
      role: 'globalInstructions',
      path: null,
      lines: null,
      version: null,
      state: { state: 'sent', snapshot: 'blob-g', bytes: 40, truncated: false },
    },
    {
      ordinal: 2,
      role: 'instructionFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: 'AGENTS.md',
      lines: null,
      version: { sha256: '1111111122222222', size: 120 },
      state: { state: 'sent', snapshot: 'blob-a', bytes: 120, truncated: false },
    },
    {
      ordinal: 3,
      role: 'ruleFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: '.durio/rules/api.md',
      lines: null,
      version: { sha256: '3333333344444444', size: 60 },
      state: { state: 'sent', snapshot: 'blob-r', bytes: 60, truncated: false },
      triggerPath: 'src/api/users.ts',
    },
    {
      ordinal: 4,
      role: 'instructionFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: 'CLAUDE.md',
      lines: null,
      version: null,
      state: { state: 'notLoaded', reason: 'Workspace 根目录已有 AGENTS.md，按优先级不加载' },
    },
  ];
  const turn: TurnView = { id: 'u155', gateChoice: null, context: items };
  const view = turnContextView(turn, false, 'wA');

  assert.equal(view.rows[0]?.title, '全局指令');
  assert.equal(view.rows[1]?.title, '说明文件 · [repo-a] AGENTS.md');
  assert.equal(view.rows[2]?.title, '规则文件 · [repo-a] .durio/rules/api.md');
  assert.match(view.rows[2]?.detail ?? '', /触发路径 src\/api\/users\.ts/);

  assert.equal(view.rowMeta[1]?.estimatedTokens, 10);
  assert.equal(view.rowMeta[2]?.estimatedTokens, 30);
  assert.equal(view.rowMeta[3]?.estimatedTokens, 15);
  assert.equal(view.rowMeta[3]?.triggerPath, 'src/api/users.ts');
  assert.equal(view.rowMeta[4]?.estimatedTokens, undefined);

  assert.equal(view.breakdown.shown, true);
  assert.equal(view.breakdown.cleared, false);
  assert.equal(view.breakdown.totalBytes, 220);
  assert.equal(view.breakdown.totalEstimatedTokens, 55);
  assert.deepEqual(
    view.breakdown.buckets.map((b) => [b.role, b.label, b.bytes, b.estimatedTokens]),
    [
      ['globalInstructions', '全局指令', 40, 10],
      ['instructionFile', '说明文件', 120, 30],
      ['ruleFile', '规则文件', 60, 15],
    ],
  );
  assert.match(view.breakdown.summaryText, /220 字节.*≈ 55 tokens（实际注入估算）/);

  // 追踪内容清理后不再展示实际注入字节与 token 估算，也不暴露 triggerPath。
  const clearedView = turnContextView(turn, true, 'wA');
  assert.equal(clearedView.breakdown.cleared, true);
  assert.equal(clearedView.breakdown.buckets.length, 0);
  assert.match(clearedView.breakdown.summaryText, /内容已清理/);
  assert.equal(clearedView.rowMeta[3]?.triggerPath, undefined);
  assert.equal(clearedView.rowMeta[1]?.estimatedTokens, undefined);
});

test('票 156: turnContextView projects sent, truncated, budget-exhausted, invalid, and secret-blocked ruleFile items', () => {
  const items: ContextItem[] = [
    {
      ordinal: 1,
      role: 'ruleFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: '.durio/rules/01-api.md',
      lines: null,
      version: { sha256: 'aaaaaaaa11111111', size: 40000 },
      state: { state: 'sent', snapshot: 'blob-r1', bytes: 32768, truncated: true },
      triggerPath: 'src/api/users.ts',
    },
    {
      ordinal: 2,
      role: 'ruleFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: '.durio/rules/02-dto.md',
      lines: null,
      version: { sha256: 'bbbbbbbb22222222', size: 1200 },
      state: { state: 'notLoaded', reason: '剩余规则注入预算不足' },
      triggerPath: 'src/api/users.ts',
    },
    {
      ordinal: 3,
      role: 'ruleFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: '.durio/rules/03-bad.md',
      lines: null,
      version: { sha256: 'cccccccc33333333', size: 48 },
      state: { state: 'notLoaded', reason: '缺少有效的 YAML frontmatter' },
    },
    {
      ordinal: 4,
      role: 'ruleFile',
      workspaceId: 'wA',
      workspaceLabel: 'repo-a',
      path: '.durio/rules/04-secret.md',
      lines: null,
      version: { sha256: 'dddddddd44444444', size: 60 },
      state: { state: 'missing', reason: '规则文件命中当前已知的秘密，已拒绝自动注入' },
    },
  ];
  const view = turnContextView({ id: 'u156', gateChoice: null, context: items }, false, 'wA');

  assert.equal(view.rows.length, 4);
  assert.equal(view.rows[0]?.title, '规则文件 · [repo-a] .durio/rules/01-api.md');
  assert.equal(view.rows[0]?.viewable, true);
  assert.match(view.rows[0]?.detail ?? '', /32768 字节 · 已按注入上限截断 · 触发路径 src\/api\/users\.ts/);
  assert.equal(view.rowMeta[1]?.estimatedTokens, 8192);
  assert.equal(view.rowMeta[1]?.triggerPath, 'src/api/users.ts');

  assert.equal(view.rows[1]?.viewable, false);
  assert.equal(view.rows[1]?.tone, 'active');
  assert.match(view.rows[1]?.detail ?? '', /未加载：剩余规则注入预算不足 · 触发路径 src\/api\/users\.ts/);
  assert.equal(view.rowMeta[2]?.triggerPath, 'src/api/users.ts');
  assert.equal(view.rowMeta[2]?.estimatedTokens, undefined);

  assert.equal(view.rows[2]?.tone, 'active');
  assert.match(view.rows[2]?.detail ?? '', /未加载：缺少有效的 YAML frontmatter/);
  assert.equal(view.rowMeta[3]?.triggerPath, undefined);

  assert.equal(view.rows[3]?.tone, 'err');
  assert.match(view.rows[3]?.detail ?? '', /缺口：规则文件命中当前已知的秘密/);

  assert.equal(view.breakdown.shown, true);
  assert.deepEqual(
    view.breakdown.buckets.map((b) => [b.role, b.count, b.bytes, b.estimatedTokens]),
    [['ruleFile', 1, 32768, 8192]],
  );
});
