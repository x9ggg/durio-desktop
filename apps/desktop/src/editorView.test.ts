import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  AttachmentRequest,
  BufferDraft,
  DiskState,
  FileContent,
  FileProblem,
  FileRefusal,
  FileVersion,
  GateDecision,
  OpenFile,
  OpenedFile,
  ProjectTabLayout,
  ProjectWatchState,
  ReadOnly,
  RecoveredDraft,
  SaveAs,
  SaveFile,
  SaveOutcome,
  SaveProjectTabs,
  WatchState,
} from '@durio/protocol';
import {
  MAX_TABS,
  activeView,
  aggregateSync,
  editorMode,
  fileProblemText,
  formatSize,
  headerView,
  modelPlan,
  nonTextView,
  projectTabLayoutOf,
  readOnlyText,
  refusalText,
  saveProblem,
  sendGateView,
  syncView,
  tabsView,
  unsavedForSendGate,
  followEditor,
  isDirty,
  languageFor,
  problemsView,
  statusItems,
  type EditorState,
  type Snapshot,
} from './editorView.ts';

const v = (sha256: string, size = 3): FileVersion => ({ sha256, size });

const textContent = (text: string, extra: Partial<Extract<FileContent, { kind: 'text' }>> = {}): FileContent => ({
  kind: 'text',
  text,
  encoding: 'utf8',
  eol: 'lf',
  mixedEol: false,
  readOnly: null,
  ...extra,
});

const file = (target: string, version = v('aaa'), content = textContent('a\n'), path = target): OpenedFile => ({
  path,
  target,
  inWorkspace: target.replace('/ws/', ''),
  version,
  content,
});

/** 宿主替身：每次调用交出一个由测试决定何时、以什么结果完成的 Promise，并记下请求。 */
function host() {
  const opens: Array<{ path: string; asText: boolean; resolve: (o: OpenFile) => void }> = [];
  const saves: Array<{
    request: SaveFile;
    resolve: (o: SaveOutcome) => void;
    reject: (e: unknown) => void;
  }> = [];
  const states: EditorState[] = [];
  const editor = followEditor(
    {
      open: (path, asText) => new Promise((resolve) => opens.push({ path, asText, resolve })),
      save: (request) => new Promise((resolve, reject) => saves.push({ request, resolve, reject })),
      check: async () => [],
      saveAs: () => new Promise(() => {}),
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd',
      answerProbe: async () => {},
      answerGate: async () => {},
    },
    (s) => states.push(s),
  );
  const last = () => {
    const s = states.at(-1);
    assert.ok(s, 'the editor rendered');
    return s;
  };
  const tab = (key: string) => {
    const t = last().tabs.find((x) => x.key === key);
    assert.ok(t, `tab ${key} is open`);
    return t;
  };
  const opened = (i: number) => {
    assert.ok(opens[i], `the host was asked to open ${i + 1} time(s)`);
    return opens[i];
  };
  const saved = (i: number) => {
    assert.ok(saves[i], `the host was asked to save ${i + 1} time(s)`);
    return saves[i];
  };
  /** 打开 f 并让模型以文件的行尾报告已载入（修订号 1）。 */
  const load = async (f: OpenedFile) => {
    const done = editor.open(f.path);
    opened(opens.length - 1).resolve({ outcome: 'opened', file: f });
    await done;
    const t = tab(f.target);
    editor.loaded(f.target, t.generation, { revision: 1, eol: f.content.kind === 'text' ? f.content.eol : 'lf' });
  };
  const snapshot = (key: string, text: string, revision: number, eol: Snapshot['eol'] = 'lf'): Snapshot => ({
    generation: last().tabs.find((t) => t.key === key)?.generation ?? -1,
    text,
    revision,
    eol,
  });
  return { snapshot, editor, opens, saves, states, last, tab, opened, saved, load };
}

test('an opened file becomes the active tab with the content the host read', async () => {
  const h = host();
  const f = file('/ws/src/a.ts');
  const opening = h.editor.open('src/a.ts');
  assert.equal(h.last().opening, true);
  assert.deepEqual([h.opened(0).path, h.opened(0).asText], ['src/a.ts', false]);
  h.opened(0).resolve({ outcome: 'opened', file: f });
  await opening;

  assert.equal(h.last().active, '/ws/src/a.ts');
  assert.equal(h.last().opening, false);
  assert.deepEqual(h.tab('/ws/src/a.ts').file, f);
  assert.deepEqual(h.tab('/ws/src/a.ts').base, f.version);
  assert.equal(isDirty(h.tab('/ws/src/a.ts')), false);
});

test('an open answered after leaving and returning to its Workspace does not replace the current selection', async () => {
  const h = host();
  await h.editor.attach('w1');
  const opening = h.editor.open('old.ts');
  await h.editor.attach('w2');
  await h.load(file('/other/current.ts'));
  await h.editor.attach('w1');
  h.opened(0).resolve({ outcome: 'opened', file: file('/ws/old.ts') });
  await opening;
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/other/current.ts'],
    'an obsolete open must not add a buffer',
  );
  assert.equal(h.last().active, '/other/current.ts', 'an obsolete open must not steal the active tab');
  assert.equal(h.last().opening, false);
});

test('opening the same file again, even through another path, switches to its tab and keeps the buffer', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  await h.load(file('/ws/b.ts'));

  const again = h.editor.open('link-to-a.ts');
  h.opened(2).resolve({
    outcome: 'opened',
    file: file('/ws/a.ts', v('changed'), textContent('other'), '/ws/link-to-a.ts'),
  });
  await again;

  assert.equal(h.last().active, '/ws/a.ts');
  assert.equal(h.last().tabs.length, 2);
  assert.deepEqual(h.tab('/ws/a.ts').base, v('aaa'), 'the buffer stays based on what was opened');
  assert.equal(isDirty(h.tab('/ws/a.ts')), true, 'the unsaved edit is kept');
});

test('a refused open leaves the tabs as they were and says why', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  const refused = h.editor.open('/data/core.db');
  h.opened(1).resolve({ outcome: 'notOpened', path: '/data/core.db', reason: { kind: 'controlData' } });
  await refused;

  assert.equal(h.last().tabs.length, 1);
  assert.equal(h.last().active, '/ws/a.ts');
  assert.equal(h.last().notice?.tone, 'err');
  assert.match(h.last().notice?.text ?? '', /\/data\/core\.db/);
  assert.match(h.last().notice?.text ?? '', /应用数据区或系统凭证库/);

  const big = h.editor.open('huge.bin');
  h.opened(2).resolve({
    outcome: 'notOpened',
    path: '/ws/huge.bin',
    reason: { kind: 'tooLarge', size: 200 * 1024 * 1024, limit: 100 * 1024 * 1024 },
  });
  await big;
  assert.match(h.last().notice?.text ?? '', /200(\.0)? MB.*100(\.0)? MB.*外部应用/);
});

test('an edit makes the tab unsaved, undoing back to the saved revision or line ending makes it clean again', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  assert.equal(isDirty(h.tab('/ws/a.ts')), true);
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 1, eol: 'lf' });
  assert.equal(isDirty(h.tab('/ws/a.ts')), false);
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 1, eol: 'crlf' });
  assert.equal(isDirty(h.tab('/ws/a.ts')), true, 'switching the line ending is an unsaved change');
});

test('a save sends the buffer with the version it is based on and then shows the disk version it wrote', async () => {
  const h = host();
  await h.load(file('/ws/a.ts', v('aaa'), textContent('a\n'), '/ws/link.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });

  const saving = h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'a\nb\n', 2));
  assert.equal(h.tab('/ws/a.ts').saving, true);
  assert.deepEqual(h.saved(0).request, {
    path: '/ws/link.ts',
    target: '/ws/a.ts',
    base: 'aaa',
    text: 'a\nb\n',
    eol: 'lf',
    decision: null,
  });
  // 保存进行中又有编辑。
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 3, eol: 'lf' });
  h.saved(0).resolve({ outcome: 'saved', version: v('bbb', 4) });
  await saving;

  const t = h.tab('/ws/a.ts');
  assert.equal(t.saving, false);
  assert.deepEqual(t.base, v('bbb', 4));
  assert.equal(isDirty(t), true, 'the edit made during the save is still unsaved');
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  assert.equal(isDirty(h.tab('/ws/a.ts')), false, 'the saved revision is the one that was sent');
  assert.ok(statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript').some((s) => s.includes('bbb')));
});

test('a conflict keeps the buffer unsaved on its old version and offers overwriting that disk version or reloading', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  const saving = h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'mine', 2));
  h.saved(0).resolve({ outcome: 'conflict', conflict: { kind: 'changed', current: v('theirs') } });
  await saving;

  const t = h.tab('/ws/a.ts');
  assert.equal(isDirty(t), true);
  assert.deepEqual(t.base, v('aaa'));
  assert.equal(t.problem?.tone, 'err');
  assert.match(t.problem?.text ?? '', /磁盘上的文件已改变/);
  assert.match(t.problem?.text ?? '', /仍在编辑器中/);
  assert.deepEqual(t.problem?.actions, ['overwrite', 'reload']);

  const overwriting = h.editor.overwrite('/ws/a.ts', h.snapshot('/ws/a.ts', 'mine', 2));
  assert.equal(h.saved(1).request.base, 'theirs', 'overwriting is bound to the version the conflict showed');
  h.saved(1).resolve({ outcome: 'saved', version: v('mine') });
  await overwriting;
  assert.equal(isDirty(h.tab('/ws/a.ts')), false);
  assert.equal(h.tab('/ws/a.ts').problem, undefined);
});

test('reloading replaces the buffer with what the disk holds now', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  const generation = h.tab('/ws/a.ts').generation;

  const reloading = h.editor.reload('/ws/a.ts');
  assert.deepEqual([h.opened(1).path, h.opened(1).asText], ['/ws/a.ts', false]);
  h.opened(1).resolve({ outcome: 'opened', file: file('/ws/a.ts', v('disk'), textContent('disk\n')) });
  await reloading;

  const t = h.tab('/ws/a.ts');
  assert.equal(t.generation, generation + 1, 'the component makes a new model from the new content');
  assert.deepEqual(t.base, v('disk'));
  assert.equal(isDirty(t), false);
  assert.deepEqual(t.file.content, textContent('disk\n'));
});

test('write failures, refusals and host errors are never shown as saved', async () => {
  const cases: Array<[SaveOutcome | Error, RegExp]> = [
    [
      {
        outcome: 'writeFailed',
        problem: { kind: 'permissionDenied', detail: 'Permission denied (os error 13)' },
        disk: v('aaa'),
      },
      /没有写入权限.*磁盘上仍是打开时的版本/,
    ],
    [
      { outcome: 'writeFailed', problem: { kind: 'other', detail: 'File too large (os error 27)' }, disk: v('zzz', 0) },
      /写入未完成.*可能只写入了一部分/,
    ],
    [{ outcome: 'conflict', conflict: { kind: 'deleted' } }, /已在磁盘上删除或移走/],
    [{ outcome: 'conflict', conflict: { kind: 'retargeted', now: '/ws/b.ts' } }, /现在指向 \/ws\/b\.ts/],
    [{ outcome: 'readOnly', reason: { kind: 'undecodable' } }, /只读/],
    [{ outcome: 'refused', reason: { kind: 'noWorkspace' } }, /没有保存/],
    [new Error('ipc closed'), /没有保存.*ipc closed/],
  ];
  for (const [outcome, message] of cases) {
    const h = host();
    await h.load(file('/ws/a.ts'));
    h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
    const saving = h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'mine', 2));
    if (outcome instanceof Error) h.saved(0).reject(outcome);
    else h.saved(0).resolve(outcome);
    await saving;
    const t = h.tab('/ws/a.ts');
    assert.equal(isDirty(t), true, `${message}: the buffer stays unsaved`);
    assert.deepEqual(t.base, v('aaa'));
    assert.equal(t.saving, false);
    assert.match(t.problem?.text ?? '', message);
    assert.ok(!statusItems(t, 'TypeScript', 'typescript').some((s) => s.startsWith('已保存')));
  }
});

test('read-only and binary tabs are never sent to the host to save', async () => {
  const h = host();
  await h.load(file('/ws/x.txt', v('x'), textContent('x', { encoding: null, readOnly: { kind: 'undecodable' } })));
  await h.load(file('/ws/x.bin', v('y'), { kind: 'binary' }));
  await h.editor.save('/ws/x.txt', h.snapshot('/ws/x.txt', 'x', 2));
  await h.editor.save('/ws/x.bin', h.snapshot('/ws/x.bin', '', 2));
  assert.equal(h.saves.length, 0);
});

test('closing an unsaved tab asks first: cancel keeps it, discard closes it, save closes it only once saved', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  await h.load(file('/ws/clean.ts'));
  h.editor.close('/ws/clean.ts');
  assert.equal(h.last().tabs.length, 1, 'a clean tab closes at once');
  assert.equal(h.last().active, '/ws/a.ts', 'the remaining tab becomes active');

  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  h.editor.close('/ws/a.ts');
  assert.equal(h.last().closing, '/ws/a.ts');
  const cancelling = h.editor.resolveClose('cancel', h.snapshot(h.last().closing ?? '', 'mine', 2));
  assert.equal(h.saves.length, 0, 'cancelling must not send a save request');
  await cancelling;
  assert.equal(h.last().closing, undefined);
  assert.equal(h.last().tabs.length, 1);

  h.editor.close('/ws/a.ts');
  const failing = h.editor.resolveClose('save', h.snapshot(h.last().closing ?? '', 'mine', 2));
  h.saved(0).resolve({ outcome: 'conflict', conflict: { kind: 'deleted' } });
  await failing;
  assert.equal(h.last().tabs.length, 1, 'a failed save keeps the tab and its buffer');
  assert.equal(h.last().closing, undefined);

  h.editor.close('/ws/a.ts');
  const saving = h.editor.resolveClose('save', h.snapshot(h.last().closing ?? '', 'mine', 2));
  h.saved(1).resolve({ outcome: 'saved', version: v('new') });
  await saving;
  assert.equal(h.last().tabs.length, 0);
  assert.equal(h.last().active, undefined);

  await h.load(file('/ws/b.ts'));
  h.editor.edited('/ws/b.ts', h.tab('/ws/b.ts').generation, { revision: 5, eol: 'lf' });
  h.editor.close('/ws/b.ts');
  const discarding = h.editor.resolveClose('discard', h.snapshot(h.last().closing ?? '', 'mine', 5));
  assert.equal(h.saves.length, 2, 'discarding must not send a save request');
  await discarding;
  assert.equal(h.last().tabs.length, 0);
});

test('a binary tab can be reopened as read-only text in place', async () => {
  const h = host();
  await h.load(file('/ws/x.bin', v('y'), { kind: 'binary' }));
  const generation = h.tab('/ws/x.bin').generation;
  const asText = h.editor.open('/ws/x.bin', true);
  assert.equal(h.opened(1).asText, true);
  h.opened(1).resolve({
    outcome: 'opened',
    file: file('/ws/x.bin', v('y'), textContent('\u0000ELF', { encoding: null, readOnly: { kind: 'binary' } })),
  });
  await asText;
  assert.equal(h.last().tabs.length, 1);
  assert.equal(h.tab('/ws/x.bin').file.content.kind, 'text');
  assert.equal(h.tab('/ws/x.bin').generation, generation + 1);
});

test('no more than the tab limit are open; the next one is refused with a notice', async () => {
  const h = host();
  for (let i = 0; i < MAX_TABS; i++) await h.load(file(`/ws/f${i}.ts`));
  const extra = h.editor.open('/ws/extra.ts');
  h.opened(MAX_TABS).resolve({ outcome: 'opened', file: file('/ws/extra.ts') });
  await extra;
  assert.equal(h.last().tabs.length, MAX_TABS);
  assert.match(h.last().notice?.text ?? '', new RegExp(`${MAX_TABS} 个标签`));
});

test('the language comes from the file name, and only local language features are claimed', () => {
  const languages = [
    { id: 'typescript', extensions: ['.ts', '.tsx'], aliases: ['TypeScript'] },
    { id: 'python', extensions: ['.py'], aliases: ['Python'] },
    { id: 'dockerfile', filenames: ['Dockerfile'], aliases: ['Dockerfile'] },
  ];
  assert.deepEqual(languageFor('/ws/src/App.TSX', languages), { id: 'typescript', name: 'TypeScript' });
  assert.deepEqual(languageFor('/ws/main.py', languages), { id: 'python', name: 'Python' });
  assert.deepEqual(languageFor('/ws/Dockerfile', languages), { id: 'dockerfile', name: 'Dockerfile' });
  assert.deepEqual(languageFor('/ws/notes', languages), { id: 'plaintext', name: '纯文本' });
  assert.deepEqual(languageFor('/ws/data.unknown', languages), { id: 'plaintext', name: '纯文本' });

  const editable = file('/ws/a.ts');
  assert.deepEqual(editorMode(editable.content, 'typescript'), {
    language: 'typescript',
    readOnly: false,
    capability: '编辑器本地补全与诊断',
  });
  assert.equal(editorMode(editable.content, 'python').capability, '仅高亮');
  const large = textContent('x', { readOnly: { kind: 'large', limit: 'lines' } });
  assert.deepEqual(editorMode(large, 'typescript'), {
    language: 'plaintext',
    readOnly: true,
    capability: '只读纯文本，不高亮、不补全',
  });
  const outside = textContent('x', { readOnly: { kind: 'outsideWorkspace' } });
  assert.deepEqual(editorMode(outside, 'typescript'), {
    language: 'typescript',
    readOnly: true,
    capability: '编辑器本地补全与诊断',
  });
});

test('the status bar names the encoding, line ending, disk version and whether the buffer is saved', async () => {
  const h = host();
  await h.load(
    file(
      '/ws/a.ts',
      v('0123456789abcdef', 2048),
      textContent('a', { encoding: 'utf8Bom', eol: 'crlf', mixedEol: true }),
    ),
  );
  const items = statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript');
  assert.deepEqual(items, [
    'TypeScript · 编辑器本地补全与诊断',
    'UTF-8 BOM',
    'CRLF（原文件混用行尾，保存时统一）',
    '磁盘版本 01234567 · 2.0 KB',
  ]);
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'crlf' });
  assert.equal(statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript').at(-1), '未保存 · 依据磁盘版本 01234567');
  const outside = file('/ws/x', v('x'), textContent('a', { encoding: null, readOnly: { kind: 'undecodable' } }));
  outside.inWorkspace = null;
  await h.load(outside);
  assert.deepEqual(statusItems(h.tab('/ws/x'), '纯文本', 'plaintext').slice(0, 3), [
    '纯文本 · 只读纯文本',
    '无法可靠解码（只读，可用外部应用打开）',
    'LF',
  ]);
});

test('problems are labelled as local editor diagnostics without project type checking', () => {
  const view = problemsView([
    {
      severity: 8,
      message: "Type 'string' is not assignable to type 'number'.",
      startLineNumber: 3,
      startColumn: 7,
      source: 'ts',
      code: '2322',
    },
    { severity: 4, message: 'Unused', startLineNumber: 1, startColumn: 1, source: undefined, code: undefined },
  ]);
  assert.match(view.heading, /编辑器本地/);
  assert.match(view.note, /不含项目类型检查/);
  assert.match(view.note, /验证命令/);
  assert.deepEqual(view.items, [
    {
      key: '0',
      severity: '错误',
      where: '3:7',
      message: "Type 'string' is not assignable to type 'number'.",
      source: '编辑器本地 · ts 2322',
    },
    { key: '1', severity: '警告', where: '1:1', message: 'Unused', source: '编辑器本地' },
  ]);
});

const LANGUAGES = [
  { id: 'typescript', extensions: ['.ts'], aliases: ['TypeScript'] },
  { id: 'python', extensions: ['.py'], aliases: ['Python'] },
];

test('the tab strip names each file, marks the active and the unsaved ones and labels the close button', async () => {
  const h = host();
  await h.load(file('/ws/src/a.ts'));
  await h.load(file('/ws/b.py'));
  h.editor.edited('/ws/src/a.ts', h.tab('/ws/src/a.ts').generation, { revision: 2, eol: 'lf' });
  assert.deepEqual(tabsView(h.last()), [
    { key: '/ws/src/a.ts', name: 'a.ts', selected: false, dirty: true, mark: '', closeLabel: '关闭 a.ts' },
    { key: '/ws/b.py', name: 'b.py', selected: true, dirty: false, mark: '', closeLabel: '关闭 b.py' },
  ]);
});

test('the file header says where the file is, how it was reached, what can be done and what went wrong', async () => {
  const h = host();
  await h.load(file('/ws/a.ts', v('aaa'), textContent('a'), '/ws/link.ts'));
  const editable = headerView(h.tab('/ws/a.ts'), LANGUAGES);
  assert.equal(editable.title, 'a.ts');
  assert.equal(editable.via, '（经链接 /ws/link.ts 打开）');
  assert.equal(editable.outside, false);
  assert.equal(editable.editable, true);
  assert.equal(editable.nextEol, 'crlf');
  assert.equal(editable.external, false);
  assert.deepEqual(editable.status, statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript'));
  assert.equal(editable.problem, undefined);

  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'crlf' });
  assert.equal(headerView(h.tab('/ws/a.ts'), LANGUAGES).nextEol, 'lf');

  const outside = file('/elsewhere/x.txt', v('x'), textContent('x', { readOnly: { kind: 'outsideWorkspace' } }));
  outside.inWorkspace = null;
  await h.load(outside);
  const view = headerView(h.tab('/elsewhere/x.txt'), LANGUAGES);
  assert.deepEqual(
    [view.title, view.via, view.outside, view.editable, view.external, view.canAddWorkspace],
    ['/elsewhere/x.txt', '', true, false, true, true],
  );

  await h.load(file('/ws/odd.txt', v('o'), textContent('o', { encoding: null, readOnly: { kind: 'undecodable' } })));
  assert.equal(headerView(h.tab('/ws/odd.txt'), LANGUAGES).external, true, 'undecodable text offers the default app');
  await h.load(file('/ws/x.bin', v('b'), { kind: 'binary' }));
  assert.deepEqual(headerView(h.tab('/ws/x.bin'), LANGUAGES).status, [], 'binary files have the card instead');
});

test('the card for an image previews it and the card for other binary files offers read-only text', () => {
  const image = file('/ws/logo.png', v('0123456789', 2048), { kind: 'image', mime: 'image/png', data: 'AAAA' });
  assert.deepEqual(nonTextView(image), {
    preview: 'data:image/png;base64,AAAA',
    message: undefined,
    facts: 'image/png · 2.0 KB · 磁盘版本 01234567',
    asText: false,
  });
  const binary = file('/ws/tool.bin', v('fedcba9876', 13), { kind: 'binary' });
  assert.deepEqual(nonTextView(binary), {
    preview: undefined,
    message: '二进制文件，不在编辑器中打开。',
    facts: '二进制 · 13 B · 磁盘版本 fedcba98',
    asText: true,
  });
});

test('models are made for each new text tab or new content and released for closed or non-text tabs', async () => {
  const h = host();
  await h.load(file('/ws/a.ts', v('a'), textContent('a\r\n', { eol: 'crlf' })));
  await h.load(file('/ws/b.py', v('b'), textContent('b', { readOnly: { kind: 'large', limit: 'bytes' } })));
  await h.load(file('/ws/x.bin', v('x'), { kind: 'binary' }));
  const existing = new Map([
    ['/ws/a.ts', 1],
    ['/ws/gone.ts', 1],
    ['/ws/x.bin', 1],
  ]);
  assert.deepEqual(modelPlan(h.last().tabs, existing, LANGUAGES), {
    dispose: ['/ws/gone.ts', '/ws/x.bin'],
    create: [
      { key: '/ws/b.py', generation: h.tab('/ws/b.py').generation, text: 'b', eol: 'lf', language: 'plaintext' },
    ],
  });
  assert.deepEqual(modelPlan(h.last().tabs, new Map([['/ws/a.ts', 0]]), LANGUAGES).create[0], {
    key: '/ws/a.ts',
    generation: 1,
    text: 'a\r\n',
    eol: 'crlf',
    language: 'typescript',
  });
});

test('the editor shows the active text tab, read-only when the host said so, and hides for other tabs', async () => {
  const h = host();
  assert.deepEqual(activeView({ tabs: [], opening: false }, LANGUAGES), {
    key: '',
    shown: false,
    readOnly: true,
    ariaLabel: '编辑器',
  });
  await h.load(file('/ws/a.ts'));
  assert.deepEqual(activeView(h.last(), LANGUAGES), {
    key: '/ws/a.ts',
    shown: true,
    readOnly: false,
    ariaLabel: '编辑器：/ws/a.ts',
  });
  await h.load(file('/ws/x.txt', v('x'), textContent('x', { readOnly: { kind: 'outsideWorkspace' } })));
  assert.equal(activeView(h.last(), LANGUAGES).readOnly, true);
  await h.load(file('/ws/x.bin', v('y'), { kind: 'binary' }));
  assert.equal(activeView(h.last(), LANGUAGES).shown, false);
});

test('every refusal, file problem and read-only reason has its own message', () => {
  const problems: FileProblem[] = [
    { kind: 'missing', detail: 'd1' },
    { kind: 'osDenied', detail: 'd2' },
    { kind: 'permissionDenied', detail: 'd3' },
    { kind: 'other', detail: 'd4' },
  ];
  const texts = problems.map(fileProblemText);
  assert.equal(new Set(texts).size, 4);
  for (const [i, t] of texts.entries()) assert.ok(t.includes(`d${i + 1}`), t);
  const refusals: FileRefusal[] = [
    { kind: 'noWorkspace' },
    { kind: 'workspaceUnavailable', problem: { kind: 'missing', detail: 'gone' } },
    { kind: 'invalidPath' },
    { kind: 'controlData' },
    { kind: 'notAFile' },
    { kind: 'tooLarge', size: 1, limit: 2 },
    { kind: 'unreadable', problem: { kind: 'other', detail: 'boom' } },
  ];
  const refused = refusals.map(refusalText);
  assert.equal(new Set(refused).size, refusals.length);
  assert.match(refused[1] ?? '', /目录不可用.*gone/);
  assert.match(refused[6] ?? '', /boom/);
  const reasons: ReadOnly[] = [
    { kind: 'outsideWorkspace' },
    { kind: 'undecodable' },
    { kind: 'large', limit: 'bytes' },
    { kind: 'large', limit: 'lines' },
    { kind: 'large', limit: 'lineLength' },
    { kind: 'binary' },
  ];
  assert.equal(new Set(reasons.map(readOnlyText)).size, reasons.length);
  assert.equal(formatSize(5 * 1024 * 1024), '5.0 MB');
});

test('a reload that cannot read the file, or finds the path now leads elsewhere, keeps the buffer and says why', async () => {
  const h = host();
  await h.load(file('/ws/a.ts', v('aaa'), textContent('a\n'), '/ws/link.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });

  const elsewhere = h.editor.reload('/ws/a.ts');
  h.opened(1).resolve({ outcome: 'opened', file: file('/ws/b.ts', v('b')) });
  await elsewhere;
  assert.match(h.last().notice?.text ?? '', /\/ws\/link\.ts 现在指向 \/ws\/b\.ts/);
  assert.deepEqual(h.tab('/ws/a.ts').base, v('aaa'));
  assert.equal(isDirty(h.tab('/ws/a.ts')), true);

  const refused = h.editor.reload('/ws/a.ts');
  h.opened(2).resolve({ outcome: 'notOpened', path: '/ws/link.ts', reason: { kind: 'notAFile' } });
  await refused;
  assert.match(h.last().notice?.text ?? '', /不是普通文件/);
  assert.equal(isDirty(h.tab('/ws/a.ts')), true);

  await h.editor.reload('/ws/never-opened.ts');
  assert.equal(h.opens.length, 3, 'a tab that is not open is not read');
});

test('the status bar says when a save is in flight and when binary content is shown as text', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  void h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'x', 2));
  assert.equal(statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript').at(-1), '保存中… · 依据磁盘版本 aaa');
  await h.load(file('/ws/x.bin', v('b'), textContent('\u0000', { encoding: null, readOnly: { kind: 'binary' } })));
  assert.deepEqual(statusItems(h.tab('/ws/x.bin'), '纯文本', 'plaintext').slice(1, 2), ['二进制内容（只读）']);
  await h.load(file('/ws/y.bin', v('y'), { kind: 'binary' }));
  assert.deepEqual(statusItems(h.tab('/ws/y.bin'), '纯文本', 'plaintext'), ['磁盘版本 y · 3 B']);
});

test('sizes switch units exactly at a kibibyte and a mebibyte', () => {
  assert.deepEqual([1023, 1024, 1024 * 1024 - 1, 1024 * 1024].map(formatSize), [
    '1023 B',
    '1.0 KB',
    '1024.0 KB',
    '1.0 MB',
  ]);
});

test('only a permission failure suggests checking permissions in Finder', () => {
  const base = v('aaa');
  const hint = /访达/;
  assert.match(
    saveProblem({ outcome: 'writeFailed', problem: { kind: 'permissionDenied', detail: 'x' }, disk: base }, base).text,
    hint,
  );
  for (const kind of ['missing', 'osDenied', 'other'] as const) {
    const text = saveProblem({ outcome: 'writeFailed', problem: { kind, detail: 'x' }, disk: null }, base).text;
    assert.doesNotMatch(text, hint, kind);
    assert.match(text, /之后也读不到磁盘上的文件/);
  }
});

test('dotfiles and languages without a display name are still recognised', () => {
  const languages = [{ id: 'ignore', extensions: ['.gitignore'] }];
  assert.deepEqual(languageFor('/ws/.gitignore', languages), { id: 'ignore', name: 'ignore' });
});

test('before the model reports in, the status bar and header use the line ending the host read', async () => {
  const h = host();
  const opening = h.editor.open('/ws/w.txt');
  h.opened(0).resolve({ outcome: 'opened', file: file('/ws/w.txt', v('w'), textContent('w', { eol: 'crlf' })) });
  await opening;
  assert.equal(statusItems(h.tab('/ws/w.txt'), 'Plain Text', 'plaintext')[2], 'CRLF');
  assert.equal(headerView(h.tab('/ws/w.txt'), LANGUAGES).nextEol, 'crlf');
  h.editor.loaded('/ws/w.txt', 99, { revision: 7, eol: 'crlf' });
  assert.equal(h.tab('/ws/w.txt').saved, undefined, 'a report for another generation is ignored');
  h.editor.loaded('/ws/not-open.txt', 1, { revision: 1, eol: 'lf' });
  h.editor.loaded('/ws/w.txt', 1, { revision: 1, eol: 'crlf' });
  h.editor.loaded('/ws/w.txt', 1, { revision: 5, eol: 'lf' });
  assert.deepEqual(
    h.tab('/ws/w.txt').saved,
    { revision: 1, eol: 'crlf' },
    'only the first report sets the saved state',
  );
});

test('opening is never left in progress, whatever the outcome', async () => {
  const h = host();
  h.editor.activate('/ws/none');
  assert.equal(h.last().opening, false);
  const refused = h.editor.open('nope');
  h.opened(0).resolve({ outcome: 'notOpened', path: null, reason: { kind: 'noWorkspace' } });
  await refused;
  assert.equal(h.last().opening, false);
  assert.match(h.last().notice?.text ?? '', /没有打开 nope：还没有打开文件夹/);
  await h.load(file('/ws/a.ts'));
  const again = h.editor.open('/ws/a.ts');
  h.opened(2).resolve({ outcome: 'opened', file: file('/ws/a.ts') });
  await again;
  assert.equal(h.last().opening, false);
  const reloading = h.editor.reload('/ws/a.ts');
  h.opened(3).resolve({ outcome: 'opened', file: file('/ws/a.ts', v('new')) });
  await reloading;
  assert.equal(h.last().opening, false);
});

test('a save that is not possible reports false, and a successful one says it was saved', async () => {
  const h = host();
  await h.load(file('/ws/r.txt', v('r'), textContent('r', { readOnly: { kind: 'outsideWorkspace' } })));
  assert.equal(await h.editor.save('/ws/r.txt', h.snapshot('/ws/r.txt', 'r', 2)), false);
  assert.equal(await h.editor.save('/ws/unknown', h.snapshot('/ws/unknown', 'r', 2)), false);
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  const saving = h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'a', 2));
  assert.equal(
    await h.editor.save('/ws/a.ts', h.snapshot('/ws/a.ts', 'a', 2)),
    false,
    'a second save waits for the first',
  );
  h.saved(0).resolve({ outcome: 'saved', version: v('ok', 1) });
  assert.equal(await saving, true);
  assert.equal(statusItems(h.tab('/ws/a.ts'), 'TypeScript', 'typescript').at(-1), '已保存 · 磁盘版本 ok · 1 B');
});

test('closing the active tab in the middle makes the next one active, closing another keeps the active one', async () => {
  const h = host();
  for (const name of ['a', 'b', 'c']) await h.load(file(`/ws/${name}.ts`));
  h.editor.activate('/ws/b.ts');
  h.editor.close('/ws/b.ts');
  assert.equal(h.last().active, '/ws/c.ts');
  h.editor.close('/ws/a.ts');
  assert.equal(h.last().active, '/ws/c.ts');
});

test('overwriting is only possible after a conflict that named the disk version', async () => {
  const h = host();
  await h.load(file('/ws/a.ts'));
  h.editor.edited('/ws/a.ts', h.tab('/ws/a.ts').generation, { revision: 2, eol: 'lf' });
  await h.editor.overwrite('/ws/a.ts', h.snapshot('/ws/a.ts', 'a', 2));
  await h.editor.overwrite('/ws/unknown', h.snapshot('/ws/unknown', 'a', 2));
  assert.equal(h.saves.length, 0);
});

// —— 票 143：按 project_id 隔离并持久化编辑器标签与草稿恢复 ——

function projectEditorHarness(initialFiles: OpenedFile[] = []) {
  const diskFiles = new Map(initialFiles.map((f) => [f.path, f]));
  const savedLayouts = new Map<string, ProjectTabLayout>();
  const savedLayoutCalls: SaveProjectTabs[] = [];
  const drafts = new Map<string, Map<string, { draft: BufferDraft; revision: number }>>();
  const damagedDrafts = new Map<string, Array<{ target: string; detail: string }>>();
  const dropCalls: Array<{ workspaceId: string; target: string }> = [];
  let nextDraftRevision = 10;
  let putGate: Promise<void> | undefined;
  let loadLayoutGate: Promise<void> | undefined;
  let openRefusal: FileRefusal | undefined;

  const states: EditorState[] = [];
  const liveTexts = new Map<string, { text: string; revision: number; eol: 'lf' | 'crlf' }>();

  const watch = async (): Promise<WatchState> => ({ state: 'watching', workspaceId: states.at(-1)?.workspaceId ?? '' });

  const makeEditor = () => {
    const editor = followEditor(
      {
        open: async (path) => {
          if (openRefusal) return { outcome: 'notOpened', path, reason: openRefusal };
          const found = diskFiles.get(path);
          return found
            ? { outcome: 'opened', file: structuredClone(found) }
            : {
                outcome: 'notOpened',
                path,
                reason: { kind: 'unreadable', problem: { kind: 'missing', detail: 'ENOENT' } },
              };
        },
        save: async () => ({ outcome: 'saved', version: v('saved') }),
        check: async (files) =>
          files.map((item): DiskState => {
            const found = diskFiles.get(item.path);
            return found ? { state: 'present', version: found.version } : { state: 'deleted' };
          }),
        saveAs: async () => ({ outcome: 'outsideWorkspace', path: '/outside' }),
        putDraft: async (draft) => {
          if (putGate) await putGate;
          const revision = ++nextDraftRevision;
          let wsMap = drafts.get(draft.workspaceId);
          if (!wsMap) {
            wsMap = new Map();
            drafts.set(draft.workspaceId, wsMap);
          }
          wsMap.set(draft.target, { draft: structuredClone(draft), revision });
          return revision;
        },
        dropDraft: async (workspaceId, target) => {
          dropCalls.push({ workspaceId, target });
          drafts.get(workspaceId)?.delete(target);
        },
        recover: async (workspaceId): Promise<RecoveredDraft[]> => {
          const wsMap = drafts.get(workspaceId);
          const intact: RecoveredDraft[] = wsMap
            ? [...wsMap.values()].map(({ draft, revision }) => {
                const diskFile = diskFiles.get(draft.path);
                const disk: DiskState = diskFile
                  ? { state: 'present', version: diskFile.version }
                  : { state: 'deleted' };
                return {
                  path: draft.path,
                  target: draft.target,
                  savedAt: revision,
                  content: {
                    state: 'intact',
                    file: {
                      path: draft.path,
                      target: draft.target,
                      inWorkspace: diskFile?.inWorkspace ?? draft.target,
                      version: draft.base,
                      content: {
                        kind: 'text',
                        text: draft.text,
                        encoding: draft.encoding,
                        eol: draft.eol,
                        mixedEol: false,
                        readOnly: null,
                      },
                    },
                  },
                  disk,
                };
              })
            : [];
          const damaged: RecoveredDraft[] = (damagedDrafts.get(workspaceId) ?? []).map((item) => ({
            path: item.target,
            target: item.target,
            savedAt: 1,
            content: { state: 'damaged', detail: item.detail },
            disk: { state: 'deleted' },
          }));
          return [...intact, ...damaged];
        },
        recordDecision: async () => 'd1',
        answerGate: async () => {},
        answerProbe: async () => {},
        saveProjectTabs: async (layout) => {
          savedLayoutCalls.push(structuredClone(layout));
          const stored: ProjectTabLayout = { ...structuredClone(layout), updatedAt: Date.now() };
          savedLayouts.set(layout.projectId, stored);
          return stored;
        },
        loadProjectTabs: async (projectId) => {
          if (loadLayoutGate) {
            const gate = loadLayoutGate;
            loadLayoutGate = undefined;
            await gate;
          }
          return structuredClone(savedLayouts.get(projectId) ?? null);
        },
      },
      (s) => states.push(s),
    );
    return editor;
  };

  let editor = makeEditor();
  const last = () => states.at(-1)!;
  const tab = (key: string) => {
    const found = last().tabs.find((t) => t.key === key);
    assert.ok(found, `tab ${key} is open`);
    return found;
  };
  const snapshot = (key: string): Snapshot => {
    const current = last().tabs.find((t) => t.key === key);
    const live = liveTexts.get(key);
    return {
      generation: current?.generation ?? -1,
      text: live?.text ?? (current?.file.content.kind === 'text' ? current.file.content.text : ''),
      eol: live?.eol ?? (current?.file.content.kind === 'text' ? current.file.content.eol : 'lf'),
      revision: live?.revision ?? current?.current?.revision ?? 1,
    };
  };
  const openAndLoad = async (path: string) => {
    await editor.open(path);
    const opened = tab(path);
    const eol = opened.file.content.kind === 'text' ? opened.file.content.eol : 'lf';
    const text = opened.file.content.kind === 'text' ? opened.file.content.text : '';
    liveTexts.set(path, { text, revision: 1, eol });
    editor.loaded(path, opened.generation, { revision: 1, eol });
  };
  const editLive = (key: string, text: string, revision = 2, eol: 'lf' | 'crlf' = 'lf') => {
    liveTexts.set(key, { text, revision, eol });
    editor.edited(key, tab(key).generation, { revision, eol });
  };

  const tabText = (key: string) => {
    const content = tab(key).file.content;
    return content.kind === 'text' ? content.text : '';
  };
  return {
    get editor() {
      return editor;
    },
    restart: () => {
      editor = makeEditor();
      return editor;
    },
    watch,
    last,
    tab,
    tabText,
    snapshot,
    openAndLoad,
    editLive,
    diskFiles,
    savedLayouts,
    savedLayoutCalls,
    drafts,
    damagedDrafts,
    dropCalls,
    setPutGate: (gate: Promise<void> | undefined) => {
      putGate = gate;
    },
    setLoadLayoutGate: (gate: Promise<void> | undefined) => {
      loadLayoutGate = gate;
    },
    setOpenRefusal: (refusal: FileRefusal | undefined) => {
      openRefusal = refusal;
    },
  };
}

test('ticket 143: switching A -> B -> A isolates tabs per project without blocking dialog and restores order, active tab, dirty text, and draft revision', async () => {
  const a1 = file('/projA/one.ts', v('a1'), textContent('one\n'));
  const a2 = file('/projA/two.ts', v('a2'), textContent('two-disk\n'));
  const a3 = file('/projA/three.ts', v('a3'), textContent('three\n'));
  const b1 = file('/projB/app.ts', v('b1'), textContent('b-disk\n'));
  const h = projectEditorHarness([a1, a2, a3, b1]);

  const projA = { projectId: 'pA', workspaceId: 'wA', workspaceIds: ['wA'] };
  const projB = { projectId: 'pB', workspaceId: 'wB', workspaceIds: ['wB'] };

  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  await h.openAndLoad('/projA/one.ts');
  await h.openAndLoad('/projA/two.ts');
  await h.openAndLoad('/projA/three.ts');
  h.editor.activate('/projA/two.ts');
  // Dirty edit on a2 without prior debounce write; switch must flush draft immediately without popping close/send gate.
  h.editLive('/projA/two.ts', 'two-unsaved-edit\n', 2);
  assert.equal(isDirty(h.tab('/projA/two.ts')), true);

  // Switch to Project B -> NO save-blocking dialog, tabs isolated.
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  assert.equal(h.last().closing, undefined, 'project switch must never open a close-save blocking dialog');
  assert.equal(h.last().sendGate, undefined, 'project switch must never open a send gate dialog');
  assert.deepEqual(h.last().tabs, [], 'Project B starts isolated from Project A tabs');

  const expectedDraftRev = h.drafts.get('wA')?.get('/projA/two.ts')?.revision;
  assert.ok(expectedDraftRev !== undefined, 'Project A dirty buffer flushed to buffer_draft on leave');

  // Edit in Project B.
  await h.openAndLoad('/projB/app.ts');
  h.editLive('/projB/app.ts', 'b-unsaved\n', 2);
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projB/app.ts'],
  );

  // Switch back to Project A -> exact order, active tab, dirty state, unsaved content, and buffer_draft revision restored.
  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  assert.equal(h.last().closing, undefined);
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projA/one.ts', '/projA/two.ts', '/projA/three.ts'],
  );
  assert.equal(h.last().active, '/projA/two.ts');
  assert.equal(isDirty(h.tab('/projA/one.ts')), false);
  assert.equal(isDirty(h.tab('/projA/two.ts')), true);
  assert.equal(isDirty(h.tab('/projA/three.ts')), false);
  assert.equal(h.tab('/projA/two.ts').drafted, expectedDraftRev);
  assert.equal(h.tabText('/projA/two.ts'), 'two-unsaved-edit\n');
  assert.deepEqual(h.tab('/projA/two.ts').base, v('a2'));

  // Project B's dirty tab is also preserved when returning to B.
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projB/app.ts'],
  );
  assert.equal(isDirty(h.tab('/projB/app.ts')), true);
  assert.equal(h.tabText('/projB/app.ts'), 'b-unsaved\n');
});

test('ticket 143: crash recovery restores saved tab layout plus unlayouted buffer_drafts across workspaces', async () => {
  const a1 = file('/projA/one.ts', v('a1'), textContent('one\n'));
  const a2 = file('/projA/two.ts', v('a2'), textContent('two\n'));
  const extra = file('/projA2/crash.ts', v('c1'), textContent('disk\n'));
  const h = projectEditorHarness([a1, a2, extra]);

  const projA = { projectId: 'pA', workspaceId: 'wA1', workspaceIds: ['wA1', 'wA2'] };
  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  await h.openAndLoad('/projA/one.ts');
  await h.openAndLoad('/projA/two.ts');
  h.editor.activate('/projA/two.ts');
  h.editLive('/projA/two.ts', 'unsaved-before-crash\n', 2);
  await h.editor.persist('/projA/two.ts', h.snapshot('/projA/two.ts'));

  // Simulate a draft in second workspace persisted right before crash before layout update.
  h.drafts.set(
    'wA2',
    new Map([
      [
        '/projA2/crash.ts',
        {
          draft: {
            workspaceId: 'wA2',
            path: '/projA2/crash.ts',
            target: '/projA2/crash.ts',
            base: v('c1'),
            encoding: 'utf8',
            eol: 'lf',
            text: 'recovered-from-second-ws\n',
          },
          revision: 99,
        },
      ],
    ]),
  );

  // Cold restart with brand new editor instance.
  const freshEditor = h.restart();
  await freshEditor.projectChanged(projA, h.watch);
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projA/one.ts', '/projA/two.ts', '/projA2/crash.ts'],
  );
  assert.equal(h.last().active, '/projA/two.ts');
  assert.equal(isDirty(h.tab('/projA/two.ts')), true);
  assert.equal(isDirty(h.tab('/projA2/crash.ts')), true);
  assert.equal(h.tab('/projA2/crash.ts').drafted, 99);
  assert.equal(h.tab('/projA2/crash.ts').workspaceId, 'wA2');
});

test('ticket 143: undoing back to clean before switching drops stale draft and rapid A -> B -> A awaits outgoing flush', async () => {
  const a1 = file('/projA/one.ts', v('a1'), textContent('one\n'));
  const a2 = file('/projA/two.ts', v('a2'), textContent('two\n'));
  const h = projectEditorHarness([a1, a2]);
  const projA = { projectId: 'pA', workspaceId: 'wA', workspaceIds: ['wA'] };
  const projB = { projectId: 'pB', workspaceId: 'wB', workspaceIds: ['wB'] };

  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  await h.openAndLoad('/projA/one.ts');
  h.editLive('/projA/one.ts', 'temp\n', 2);
  await h.editor.persist('/projA/one.ts', h.snapshot('/projA/one.ts'));
  assert.ok(h.drafts.get('wA')?.has('/projA/one.ts'));

  // Undo back to saved revision 1 -> clean, switch immediately before debounce drops draft.
  h.editLive('/projA/one.ts', 'one\n', 1);
  assert.equal(isDirty(h.tab('/projA/one.ts')), false);
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  assert.equal(isDirty(h.tab('/projA/one.ts')), false, 'reverted file must not resurrect as dirty');

  // Rapid A -> B -> A while A's putDraft is still slow -> returning to A awaits flush and sees latest text.
  await h.openAndLoad('/projA/two.ts');
  h.editLive('/projA/two.ts', 'slow-flush-edit\n', 2);
  const gate = Promise.withResolvers<void>();
  h.setPutGate(gate.promise);
  const leavingA = h.editor.projectChanged(projB, h.watch, h.snapshot);
  const returningA = h.editor.projectChanged(projA, h.watch, h.snapshot);
  gate.resolve();
  await Promise.all([leavingA, returningA]);
  assert.equal(isDirty(h.tab('/projA/two.ts')), true);
  assert.equal(h.tabText('/projA/two.ts'), 'slow-flush-edit\n');
});

test('ticket 143: unavailable workspace does not wipe saved tab layout and outside-workspace tabs save workspaceId as null', async () => {
  const inside = file('/projA/in.ts', v('i1'), textContent('in\n'));
  const outside: OpenedFile = {
    path: '/elsewhere/ext.ts',
    target: '/elsewhere/ext.ts',
    inWorkspace: null,
    version: v('e1'),
    content: textContent('ext\n', { readOnly: { kind: 'outsideWorkspace' } }),
  };
  const h = projectEditorHarness([inside, outside]);
  const projA = { projectId: 'pA', workspaceId: 'wA', workspaceIds: ['wA'] };
  const projB = { projectId: 'pB', workspaceId: 'wB', workspaceIds: ['wB'] };

  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  await h.openAndLoad('/projA/in.ts');
  await h.openAndLoad('/elsewhere/ext.ts');

  const layout = projectTabLayoutOf('pA', h.last().tabs, h.last().active);
  assert.deepEqual(layout, {
    projectId: 'pA',
    tabs: [
      { key: '/projA/in.ts', path: '/projA/in.ts', workspaceId: 'wA' },
      { key: '/elsewhere/ext.ts', path: '/elsewhere/ext.ts', workspaceId: null },
    ],
    activeKey: '/elsewhere/ext.ts',
  });

  // Switch away to B, then simulate Project A directory becoming unavailable when visiting A and leaving again.
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  h.setOpenRefusal({ kind: 'workspaceUnavailable', problem: { kind: 'missing', detail: 'ENOENT' } });
  const savesBefore = h.savedLayoutCalls.filter((c) => c.projectId === 'pA').length;
  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  assert.deepEqual(h.last().tabs, []);
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  const savesAfter = h.savedLayoutCalls.filter((c) => c.projectId === 'pA').length;
  assert.equal(
    savesAfter,
    savesBefore,
    'temporarily unavailable workspace must not overwrite saved tab layout with empty',
  );
});

test('ticket 143: partial unavailable visit (draft recovers while clean tab fails) does not clobber saved layout on leave', async () => {
  const clean = file('/projA/clean.ts', v('c1'), textContent('clean\n'));
  const dirty = file('/projA/dirty.ts', v('d1'), textContent('dirty\n'));
  const h = projectEditorHarness([clean, dirty]);
  const projA = { projectId: 'pA', workspaceId: 'wA', workspaceIds: ['wA'] };
  const projB = { projectId: 'pB', workspaceId: 'wB', workspaceIds: ['wB'] };

  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  await h.openAndLoad('/projA/clean.ts');
  await h.openAndLoad('/projA/dirty.ts');
  h.editLive('/projA/dirty.ts', 'unsaved\n', 2);
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  assert.deepEqual(
    h.savedLayouts.get('pA')?.tabs.map((t) => t.key),
    ['/projA/clean.ts', '/projA/dirty.ts'],
  );

  // Visit A while directory is unavailable: clean.ts fails to open, dirty.ts still recovers from buffer_draft.
  h.setOpenRefusal({ kind: 'workspaceUnavailable', problem: { kind: 'missing', detail: 'ENOENT' } });
  await h.editor.projectChanged(projA, h.watch, h.snapshot);
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projA/dirty.ts'],
  );

  // Leaving A without mutating tabs must preserve clean.ts in saved layout!
  await h.editor.projectChanged(projB, h.watch, h.snapshot);
  assert.deepEqual(
    h.savedLayouts.get('pA')?.tabs.map((t) => t.key),
    ['/projA/clean.ts', '/projA/dirty.ts'],
    'clean.ts must not be dropped from saved layout after a partial unavailable visit',
  );
});

test('ticket 143: same-project retry and active-workspace change while empty supersede prior restore and restore full layout', async () => {
  const a1 = file('/projA/one.ts', v('a1'), textContent('one\n'));
  const h = projectEditorHarness([a1]);
  h.savedLayouts.set('pA', {
    projectId: 'pA',
    tabs: [{ key: '/projA/one.ts', path: '/projA/one.ts', workspaceId: 'wA2' }],
    activeKey: '/projA/one.ts',
    updatedAt: 1,
  });

  // First attempt starts with slow layout load while unavailable; second same-project call updates workspaceId & succeeds.
  const slowFirst = Promise.withResolvers<void>();
  h.setLoadLayoutGate(slowFirst.promise);
  h.setOpenRefusal({ kind: 'workspaceUnavailable', problem: { kind: 'missing', detail: 'ENOENT' } });
  const first = h.editor.projectChanged({ projectId: 'pA', workspaceId: 'wA1', workspaceIds: ['wA1', 'wA2'] }, h.watch);

  h.setOpenRefusal(undefined);
  const second = h.editor.projectChanged(
    { projectId: 'pA', workspaceId: 'wA2', workspaceIds: ['wA1', 'wA2'] },
    h.watch,
  );
  await second;
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projA/one.ts'],
    'same-project switch while empty must restore saved tab layout',
  );

  slowFirst.resolve();
  await first;
  assert.deepEqual(
    h.last().tabs.map((t) => t.key),
    ['/projA/one.ts'],
    'superseded first restore must not race or duplicate tabs',
  );
  assert.equal(h.last().workspaceId, 'wA2');
});

test('ticket 143: discarding a damaged draft from a non-primary workspace targets that exact workspace', async () => {
  const h = projectEditorHarness();
  h.damagedDrafts.set('wM2', [{ target: '/projM2/bad.ts', detail: '摘要不符' }]);
  await h.editor.projectChanged({ projectId: 'pM', workspaceId: 'wM1', workspaceIds: ['wM1', 'wM2'] }, h.watch);

  assert.equal(h.last().recovery?.damaged.length, 1);
  assert.equal(h.last().recovery?.damaged[0]?.workspaceId, 'wM2');
  await h.editor.discardDraft('/projM2/bad.ts');
  assert.deepEqual(h.dropCalls, [{ workspaceId: 'wM2', target: '/projM2/bad.ts' }]);
  assert.deepEqual(h.last().recovery?.damaged, []);
});

// —— 票 146：多根打开／保存／另存为显式 workspaceId、多根监听隔离与 OutsideWorkspace 闭环 ——

test('ticket 146: opening, saving and saving-as a file in a sibling workspace carries explicit workspaceId', async () => {
  const opens: Array<{ path: string; asText: boolean; workspaceId?: string }> = [];
  const saves: SaveFile[] = [];
  const saveAsCalls: SaveAs[] = [];
  const states: EditorState[] = [];

  const fileW2: OpenedFile = {
    workspaceId: 'w2',
    path: '/ws2/src/app.ts',
    target: '/ws2/src/app.ts',
    inWorkspace: 'src/app.ts',
    version: v('aaa'),
    content: textContent('hello\n'),
  };
  const copyW2: OpenedFile = {
    workspaceId: 'w2',
    path: '/ws2/src/copy.ts',
    target: '/ws2/src/copy.ts',
    inWorkspace: 'src/copy.ts',
    version: v('ccc'),
    content: textContent('updated\n'),
  };

  const editor = followEditor(
    {
      open: async (path, asText, workspaceId) => {
        opens.push({ path, asText, workspaceId });
        return { outcome: 'opened', file: structuredClone(fileW2) };
      },
      save: async (request) => {
        saves.push(request);
        return { outcome: 'saved', version: v('bbb') };
      },
      check: async () => [{ state: 'present', version: v('bbb') }],
      saveAs: async (request) => {
        saveAsCalls.push(request);
        return { outcome: 'saved', file: structuredClone(copyW2) };
      },
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd',
      answerProbe: async () => {},
      answerGate: async () => {},
    },
    (s) => states.push(s),
  );

  await editor.projectChanged(
    { projectId: 'p1', workspaceId: 'w1', workspaceIds: ['w1', 'w2'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p1',
      workspaces: [
        { workspaceId: 'w1', state: { state: 'watching', workspaceId: 'w1' } },
        { workspaceId: 'w2', state: { state: 'watching', workspaceId: 'w2' } },
      ],
    }),
  );

  await editor.navigate('src/app.ts', undefined, 'w2');
  assert.deepEqual(opens.at(-1), { path: 'src/app.ts', asText: false, workspaceId: 'w2' });
  const tab = states.at(-1)!.tabs.find((t) => t.key === '/ws2/src/app.ts')!;
  assert.equal(tab.workspaceId, 'w2');

  editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
  editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
  await editor.save(tab.key, { generation: tab.generation, text: 'updated\n', revision: 2, eol: 'lf' });
  assert.equal(saves.at(-1)?.workspaceId, 'w2');

  editor.startSaveAs(tab.key);
  await editor.saveAs('src/copy.ts', { generation: tab.generation, text: 'updated\n', revision: 2, eol: 'lf' });
  assert.equal(saveAsCalls.at(-1)?.workspaceId, 'w2');
  assert.equal(states.at(-1)!.tabs.find((t) => t.key === '/ws2/src/copy.ts')?.workspaceId, 'w2');
});

test('ticket 146: ProjectWatchState partial failure and per-root resync stay isolated across sibling workspaces', async () => {
  const checked: string[][] = [];
  const states: EditorState[] = [];
  const filesByPath = new Map<string, OpenedFile>([
    [
      '/ws1/a.ts',
      {
        workspaceId: 'w1',
        path: '/ws1/a.ts',
        target: '/ws1/a.ts',
        inWorkspace: 'a.ts',
        version: v('v1'),
        content: textContent('1\n'),
      },
    ],
    [
      '/ws2/b.ts',
      {
        workspaceId: 'w2',
        path: '/ws2/b.ts',
        target: '/ws2/b.ts',
        inWorkspace: 'b.ts',
        version: v('v2'),
        content: textContent('2\n'),
      },
    ],
  ]);

  const editor = followEditor(
    {
      open: async (path) => ({ outcome: 'opened', file: structuredClone(filesByPath.get(path)!) }),
      save: async () => ({ outcome: 'saved', version: v('saved') }),
      check: async (files) => {
        checked.push(files.map((f) => f.target));
        return files.map((f) => ({ state: 'present', version: filesByPath.get(f.target)!.version }));
      },
      saveAs: async () => ({ outcome: 'exists', path: '' }),
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd',
      answerProbe: async () => {},
      answerGate: async () => {},
    },
    (s) => states.push(s),
  );

  await editor.projectChanged(
    { projectId: 'p1', workspaceId: 'w1', workspaceIds: ['w1', 'w2'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p1',
      workspaces: [
        { workspaceId: 'w1', state: { state: 'watching', workspaceId: 'w1' } },
        { workspaceId: 'w2', state: { state: 'unavailable', workspaceId: 'w2', detail: 'ENOENT' } },
      ],
    }),
  );

  assert.deepEqual(states.at(-1)!.syncByWorkspace, {
    w1: { kind: 'watching' },
    w2: { kind: 'unavailable', detail: 'ENOENT' },
  });
  assert.equal(states.at(-1)!.sync?.kind, 'partial');
  assert.match(syncView(states.at(-1)!.sync).text, /1 个工作目录监听中，1 个不可用：ENOENT/);

  // Both roots recover to watching.
  editor.watchState({
    projectId: 'p1',
    workspaces: [
      { workspaceId: 'w1', state: { state: 'watching', workspaceId: 'w1' } },
      { workspaceId: 'w2', state: { state: 'watching', workspaceId: 'w2' } },
    ],
  });
  assert.equal(states.at(-1)!.sync?.kind, 'watching');

  await editor.open('/ws1/a.ts', false, 'w1');
  await editor.open('/ws2/b.ts', false, 'w2');
  checked.length = 0;

  // Dropped event (MustScanSubDirs) on w1 re-checks ONLY w1 tabs and leaves w2 untouched.
  await editor.fileEvent({
    kind: 'resync',
    workspaceId: 'w1',
    cause: { kind: 'dropped', detail: 'MustScanSubDirs' },
  });
  assert.deepEqual(checked, [['/ws1/a.ts']]);
  assert.equal(states.at(-1)!.syncByWorkspace?.w1?.kind, 'watching');
  assert.equal(states.at(-1)!.syncByWorkspace?.w2?.kind, 'watching');

  // Failure on w1 degrades ONLY w1 while w2 stays watching.
  await editor.fileEvent({
    kind: 'resync',
    workspaceId: 'w1',
    cause: { kind: 'failed', detail: 'stream died' },
  });
  assert.deepEqual(states.at(-1)!.syncByWorkspace?.w1, { kind: 'unavailable', detail: 'stream died' });
  assert.deepEqual(states.at(-1)!.syncByWorkspace?.w2, { kind: 'watching' });
  assert.deepEqual(aggregateSync(states.at(-1)!.syncByWorkspace!), {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'stream died',
  });
});

test('ticket 146: outside-workspace file never persists drafts and becomes writable when reloaded after adding workspace', async () => {
  const putDrafts: BufferDraft[] = [];
  const savedLayouts: SaveProjectTabs[] = [];
  const states: EditorState[] = [];
  let added = false;

  const editor = followEditor(
    {
      open: async () => ({
        outcome: 'opened',
        file: added
          ? {
              workspaceId: 'w-added',
              path: '/external/notes.md',
              target: '/external/notes.md',
              inWorkspace: 'notes.md',
              version: v('ext1'),
              content: textContent('outside\n'),
            }
          : {
              path: '/external/notes.md',
              target: '/external/notes.md',
              inWorkspace: null,
              version: v('ext1'),
              content: textContent('outside\n', { readOnly: { kind: 'outsideWorkspace' } }),
            },
      }),
      save: async () => ({ outcome: 'saved', version: v('ext2') }),
      check: async () => [],
      saveAs: async () => ({ outcome: 'exists', path: '' }),
      putDraft: async (draft) => {
        putDrafts.push(draft);
        return 1;
      },
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd',
      answerProbe: async () => {},
      answerGate: async () => {},
      saveProjectTabs: async (layout) => {
        savedLayouts.push(layout);
        return { ...layout, updatedAt: savedLayouts.length };
      },
    },
    (s) => states.push(s),
  );

  await editor.projectChanged(
    { projectId: 'p1', workspaceId: 'w1', workspaceIds: ['w1'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p1',
      workspaces: [{ workspaceId: 'w1', state: { state: 'watching', workspaceId: 'w1' } }],
    }),
  );
  await editor.open('/external/notes.md');
  const outsideTab = states.at(-1)!.tabs[0]!;
  assert.equal(outsideTab.workspaceId, undefined, 'outside-workspace file must not attach a workspace owner');
  assert.equal(savedLayouts.at(-1)?.tabs[0]?.workspaceId, null);
  const hv = headerView(outsideTab, LANGUAGES);
  assert.equal(hv.outside, true);
  assert.equal(hv.editable, false);
  assert.equal(hv.external, true);
  assert.equal(hv.canAddWorkspace, true);

  editor.loaded(outsideTab.key, outsideTab.generation, { revision: 1, eol: 'lf' });
  await editor.persist(outsideTab.key, {
    generation: outsideTab.generation,
    text: 'outside\n',
    revision: 2,
    eol: 'lf',
  });
  assert.deepEqual(putDrafts, [], 'outside-workspace file must never persist drafts');

  // After adding /external as a Workspace of the Project, reloading turns the tab writable and persists updated ownership.
  added = true;
  await editor.reload(outsideTab.key);
  const reloadedTab = states.at(-1)!.tabs[0]!;
  assert.equal(reloadedTab.workspaceId, 'w-added');
  assert.equal(headerView(reloadedTab, LANGUAGES).editable, true);
  assert.equal(headerView(reloadedTab, LANGUAGES).outside, false);
  assert.equal(
    savedLayouts.at(-1)?.tabs[0]?.workspaceId,
    'w-added',
    'reloading an outside tab after adding its workspace must persist updated workspaceId in project tab layout',
  );
});

test('ticket 146: switching projects clears syncByWorkspace immediately so stale events from previous project are ignored while restoring', async () => {
  const checked: string[][] = [];
  const states: EditorState[] = [];
  const slowLoadLayout = Promise.withResolvers<ProjectTabLayout | null>();

  const editor = followEditor(
    {
      open: async (path) => ({
        outcome: 'opened',
        file: {
          workspaceId: path.startsWith('/p1') ? 'w1' : 'w2',
          path,
          target: path,
          inWorkspace: 'a.ts',
          version: v('v1'),
          content: textContent('x\n'),
        },
      }),
      save: async () => ({ outcome: 'saved', version: v('s') }),
      check: async (files) => {
        checked.push(files.map((f) => f.target));
        return files.map(() => ({ state: 'present', version: v('v1') }));
      },
      saveAs: async () => ({ outcome: 'exists', path: '' }),
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd',
      answerProbe: async () => {},
      answerGate: async () => {},
      loadProjectTabs: async (projectId) => (projectId === 'p2' ? slowLoadLayout.promise : null),
    },
    (s) => states.push(s),
  );

  await editor.projectChanged(
    { projectId: 'p1', workspaceId: 'w1', workspaceIds: ['w1', 'w1b'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p1',
      workspaces: [
        { workspaceId: 'w1', state: { state: 'watching', workspaceId: 'w1' } },
        { workspaceId: 'w1b', state: { state: 'watching', workspaceId: 'w1b' } },
      ],
    }),
  );
  assert.ok(states.at(-1)!.syncByWorkspace?.w1b);

  // Switch to p2 while loadProjectTabs / watch_project is still in flight.
  const switching = editor.projectChanged(
    { projectId: 'p2', workspaceId: 'w2', workspaceIds: ['w2'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p2',
      workspaces: [{ workspaceId: 'w2', state: { state: 'watching', workspaceId: 'w2' } }],
    }),
  );
  assert.equal(states.at(-1)!.syncByWorkspace, undefined, 'syncByWorkspace must clear immediately on project switch');
  assert.equal(states.at(-1)!.sync, undefined, 'sync must clear immediately on project switch');

  // Stale FileWatchEvent from previous project workspace w1b must be ignored cleanly.
  await editor.fileEvent({ kind: 'resync', workspaceId: 'w1b', cause: { kind: 'dropped', detail: 'stale' } });
  assert.deepEqual(checked, []);
  assert.equal(states.at(-1)!.sync, undefined, 'stale resync from old project must not mutate new project sync');

  slowLoadLayout.resolve(null);
  await switching;
  assert.deepEqual(states.at(-1)!.syncByWorkspace, { w2: { kind: 'watching' } });
});

// —— 票 148 Q5：定向未保存缓冲门控（仅拦截目标 Workspace 与显式附带文件的脏缓冲） ——

test('ticket 148 Q5: unrelated sibling dirty buffer does not block send; target Workspace or explicitly attached dirty buffer triggers targeted gate', async () => {
  const decisions: GateDecision[] = [];
  const saves: SaveFile[] = [];
  const states: EditorState[] = [];
  const filesByPath = new Map<string, OpenedFile>([
    [
      '/repo-a/main.ts',
      {
        workspaceId: 'wA',
        path: '/repo-a/main.ts',
        target: '/repo-a/main.ts',
        inWorkspace: 'main.ts',
        version: v('a1'),
        content: textContent('a\n'),
      },
    ],
    [
      '/repo-b/lib.ts',
      {
        workspaceId: 'wB',
        path: '/repo-b/lib.ts',
        target: '/repo-b/lib.ts',
        inWorkspace: 'lib.ts',
        version: v('b1'),
        content: textContent('b\n'),
      },
    ],
    [
      '/repo-b/draft.ts',
      {
        workspaceId: 'wB',
        path: '/repo-b/draft.ts',
        target: '/repo-b/draft.ts',
        inWorkspace: 'draft.ts',
        version: v('b2'),
        content: textContent('draft\n'),
      },
    ],
  ]);

  const editor = followEditor(
    {
      open: async (path) => ({ outcome: 'opened', file: structuredClone(filesByPath.get(path)!) }),
      save: async (request) => {
        saves.push(request);
        const current = filesByPath.get(request.target)!;
        const nextVersion = v(`saved-${saves.length}`);
        filesByPath.set(request.target, { ...current, version: nextVersion });
        return { outcome: 'saved', version: nextVersion };
      },
      check: async (files) => files.map((f) => ({ state: 'present', version: filesByPath.get(f.target)!.version })),
      saveAs: async () => ({ outcome: 'exists', path: '' }),
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async (decision) => {
        decisions.push(decision);
        return `dec-${decisions.length}`;
      },
      answerProbe: async () => {},
      answerGate: async () => {},
    },
    (s) => states.push(s),
  );

  await editor.projectChanged(
    { projectId: 'p1', workspaceId: 'wA', workspaceIds: ['wA', 'wB'] },
    async (): Promise<ProjectWatchState> => ({
      projectId: 'p1',
      workspaces: [
        { workspaceId: 'wA', state: { state: 'watching', workspaceId: 'wA' } },
        { workspaceId: 'wB', state: { state: 'watching', workspaceId: 'wB' } },
      ],
    }),
  );

  const openAndEdit = async (path: string, workspaceId: string, dirty: boolean) => {
    await editor.open(path, false, workspaceId);
    const tab = states.at(-1)!.tabs.find((t) => t.key === path)!;
    editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
    if (dirty) editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
    return tab;
  };
  await openAndEdit('/repo-a/main.ts', 'wA', false);
  await openAndEdit('/repo-b/lib.ts', 'wB', true);
  await openAndEdit('/repo-b/draft.ts', 'wB', true);

  // 1) Sending to wA with NO attachments when ONLY sibling wB has dirty buffers -> MUST NOT block!
  const sentDecisions: Array<string | undefined> = [];
  const recordSent = async (decision: string | undefined) => {
    sentDecisions.push(decision);
  };
  await editor.send(recordSent, undefined, { targetWorkspaceId: 'wA', attachments: [] });
  assert.deepEqual([...sentDecisions], [undefined], 'unrelated sibling dirty buffers must never block sending');
  assert.equal(states.at(-1)!.sendGate, undefined);
  assert.equal(decisions.length, 0);

  // 2) Explicitly attaching dirty sibling file wB/lib.ts -> gate lists ONLY lib.ts (NOT wB/draft.ts), saves wB/lib.ts with workspaceId='wB', records GateDecision on targetWorkspaceId='wA'.
  const siblingAttachment: AttachmentRequest[] = [{ kind: 'file', path: 'lib.ts', workspaceId: 'wB' }];
  assert.deepEqual(
    unsavedForSendGate(states.at(-1)!, { targetWorkspaceId: 'wA', attachments: siblingAttachment }).map((t) => t.key),
    ['/repo-b/lib.ts'],
  );
  await editor.send(recordSent, undefined, { targetWorkspaceId: 'wA', attachments: siblingAttachment });
  assert.deepEqual(sendGateView(states.at(-1)!)?.files, [{ key: '/repo-b/lib.ts', name: 'lib.ts' }]);

  const snapshot = (key: string): Snapshot => {
    const tab = states.at(-1)!.tabs.find((t) => t.key === key)!;
    return { generation: tab.generation, text: 'updated\n', eol: 'lf', revision: tab.current?.revision ?? 2 };
  };
  assert.equal(await editor.resolveSend('save', snapshot), true);
  assert.equal(decisions.length, 1);
  assert.equal(decisions[0]!.workspaceId, 'wA');
  assert.deepEqual(
    decisions[0]!.files.map((f) => f.target),
    ['/repo-b/lib.ts'],
  );
  assert.equal(saves.length, 1);
  assert.equal(saves[0]!.workspaceId, 'wB', 'saving an attached sibling file uses its own workspaceId');
  assert.equal(saves[0]!.target, '/repo-b/lib.ts');
  assert.deepEqual([...sentDecisions], [undefined, 'dec-1']);
  assert.equal(
    isDirty(states.at(-1)!.tabs.find((t) => t.key === '/repo-b/draft.ts')!),
    true,
    'unrelated sibling draft.ts stays untouched and dirty',
  );

  // 3) Dirtying wA/main.ts and sending to wA -> gate lists ONLY wA/main.ts (still excludes wB/draft.ts).
  const tabA = states.at(-1)!.tabs.find((t) => t.key === '/repo-a/main.ts')!;
  editor.edited(tabA.key, tabA.generation, { revision: 2, eol: 'lf' });
  await editor.send(recordSent, undefined, { targetWorkspaceId: 'wA', attachments: [] });
  assert.deepEqual(sendGateView(states.at(-1)!)?.files, [{ key: '/repo-a/main.ts', name: 'main.ts' }]);
  assert.equal(await editor.resolveSend('diskOnly', snapshot), true);
  assert.equal(decisions.at(-1)!.workspaceId, 'wA');
  assert.deepEqual(
    decisions.at(-1)!.files.map((f) => f.target),
    ['/repo-a/main.ts'],
  );
  assert.deepEqual([...sentDecisions], [undefined, 'dec-1', 'dec-2']);
});
