import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  BufferDraft,
  EditorProbeAnswer,
  OpenedFile,
  QuitView,
  RecoveredDraft,
  SaveAs,
  SaveFile,
  SaveOutcome,
} from '@durio/protocol';
import { followEditor, isDirty, type EditorState } from './editorView.ts';
import { conflictView, type ConflictBuffer } from './conflictView.ts';
import { pickSelection } from './turnContextView.ts';
import {
  made,
  cursorPosition,
  readOnlyChanges,
  textEdit,
  typeInComparison,
  typeInEditor,
  workspaceEdits,
} from './fixtures/monaco.fixture.ts';
import { followQuit } from './quitController.ts';

import { MonacoBinding } from './fixtures/monacoBinding.fixture.ts';

const file = (text: string, target = '/shared/a.ts'): OpenedFile => ({
  path: target,
  target,
  inWorkspace: target.slice('/shared/'.length),
  version: { sha256: text, size: text.length },
  content: { kind: 'text', text, eol: 'lf', encoding: 'utf8', mixedEol: false, readOnly: null },
});

async function bound(
  answerProbe = async () => {},
  options: {
    waitForWrites?: () => Promise<void>;
    recover?: (workspaceId: string) => Promise<RecoveredDraft[]>;
    saveReply?: Promise<SaveOutcome>;
    text?: string;
  } = {},
) {
  let state: EditorState = { tabs: [], opening: false };
  let opened = file(options.text ?? 'OLD_MODEL_TEXT\n');
  const saves: SaveFile[] = [];
  const puts: BufferDraft[] = [];
  const persisted = new Map<string, string>();
  const probes: Array<{ id: string; workspaceId: string; answer: EditorProbeAnswer }> = [];
  const saveAs: SaveAs[] = [];
  const editor = followEditor(
    {
      open: async (path) => ({ outcome: 'opened', file: path === opened.path ? opened : file('OTHER_FILE\n', path) }),
      save: async (request) => {
        saves.push(request);
        return options.saveReply ?? { outcome: 'saved', version: opened.version };
      },
      saveAs: async (request) => {
        saveAs.push(request);
        return { outcome: 'outsideWorkspace', path: '/outside' };
      },
      check: async () => [],
      putDraft: async (draft) => {
        puts.push(draft);
        persisted.set(draft.target, draft.text);
        return puts.length;
      },
      dropDraft: async (_owner, target) => {
        persisted.delete(target);
      },
      recover: options.recover ?? (async () => []),
      recordDecision: async () => 'd1',
      answerProbe: async (id, workspaceId, answer) => {
        probes.push({ id, workspaceId, answer });
        await answerProbe();
      },
      answerGate: async () => {},
      waitForWrites: options.waitForWrites,
    },
    (next) => {
      state = next;
    },
  );
  const binding = new MonacoBinding(editor);
  // font.ts 的浏览器边界；本测试不声称真实 DOM/WebView 行为。
  Reflect.set(globalThis, 'document', { documentElement: {} });
  Reflect.set(globalThis, 'getComputedStyle', () => ({
    getPropertyValue: () => 'monospace',
  }));
  let conflicts: ConflictBuffer | undefined;
  const unmount = binding.mount(
    {} as HTMLElement,
    () => {},
    (value) => {
      conflicts = value;
    },
  );
  await editor.attach('w1');
  await editor.open('/shared/a.ts');
  binding.follow(state);
  const old = made.at(-1)!;
  const reopen = async () => {
    editor.close('/shared/a.ts');
    opened = file('FRESH_OPEN_TEXT\n');
    await editor.open('/shared/a.ts');
  };
  const now = () => state;
  return {
    editor,
    binding,
    old,
    reopen,
    now,
    saves,
    saveAs,
    puts,
    persisted,
    probes,
    unmount,
    conflicts: () => conflicts,
  };
}

test('conflict choices edit the live buffer without saving and undo restores the saved conflict', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const text = 'before\n<<<<<<< HEAD\nlocal\n=======\nremote\n>>>>>>> topic\nafter';
  const b = await bound(undefined, { text });
  t.after(b.unmount);
  const tab = b.now().tabs[0]!;
  const buffer: ConflictBuffer = {
    key: tab.key,
    generation: tab.generation,
    revision: 1,
    editable: true,
    view: conflictView(text),
  };
  for (const [choice, kept] of [
    ['current', 'local\n'],
    ['incoming', 'remote\n'],
    ['both', 'local\nremote\n'],
  ] as const) {
    b.binding.resolveConflict(buffer, buffer.view.blocks[0]!, choice);
    assert.equal(
      b.binding.snapshot(tab.key).text,
      `before\n${kept}after`,
      'the block action must edit the live buffer',
    );
    assert.equal(isDirty(b.now().tabs[0]!), true);
    assert.equal(b.saves.length, 0, 'choosing sides does not write the file');
    assert.equal(b.conflicts()?.view.count, '0 处冲突');
    b.old.undo();
    assert.equal(b.binding.snapshot(tab.key).text, text);
    assert.equal(isDirty(b.now().tabs[0]!), false, 'undo returns to the saved model revision');
    assert.equal(b.conflicts()?.view.count, '1 处冲突');
  }
});

test('conflict navigation and counts follow the displayed buffer as text and tabs change', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const text = 'prefix\n<<<<<<< a\na\n=======\nb\n>>>>>>> b\n';
  const b = await bound(undefined, { text: text + text });
  t.after(b.unmount);
  assert.equal(b.conflicts()?.view.count, '2 处冲突');
  b.binding.revealConflict(b.conflicts()!.view.blocks[0]!);
  b.binding.navigateConflict('next');
  assert.deepEqual(cursorPosition(), { lineNumber: 8, column: 1 });
  b.binding.navigateConflict('previous');
  assert.deepEqual(cursorPosition(), { lineNumber: 2, column: 1 });
  b.old.edit('ordinary text', 2);
  assert.equal(b.conflicts()?.view.hasMarkers, false);
  b.binding.navigateConflict('next');
  assert.deepEqual(cursorPosition(), { lineNumber: 2, column: 1 });
  await b.editor.open('/shared/other.txt');
  b.binding.follow(b.now());
  assert.equal(b.conflicts()?.view.count, '0 处冲突');
  b.editor.close('/shared/other.txt');
  await b.editor.resolveClose('discard', b.binding.snapshot('/shared/a.ts'));
  b.editor.close('/shared/a.ts');
  await b.editor.resolveClose('discard', b.binding.snapshot('/shared/a.ts'));
  b.binding.follow(b.now());
  assert.equal(b.conflicts(), undefined);
  assert.doesNotThrow(() => b.binding.navigateConflict('next'));
});

test('obsolete conflict choices cannot affect a different tab generation revision or damaged block', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const text = '<<<<<<< a\na\n=======\nb\n>>>>>>> b\n';
  const b = await bound(undefined, { text });
  t.after(b.unmount);
  const buffer = b.conflicts()!;
  const block = buffer.view.blocks[0]!;
  b.old.edit(text, 2);
  b.binding.resolveConflict(buffer, block, 'both');
  assert.equal(b.old.getValue(), text, 'an obsolete revision must not edit');
  b.binding.resolveConflict({ ...buffer, revision: 2, generation: -1 }, block, 'both');
  assert.equal(b.old.getValue(), text, 'an obsolete generation must not edit');
  b.binding.resolveConflict({ ...buffer, revision: 2 }, { ...block, source: 'obsolete source' }, 'both');
  assert.equal(b.old.getValue(), text, 'a damaged block must not edit');
  await b.editor.open('/shared/other.txt');
  b.binding.follow(b.now());
  b.binding.resolveConflict(buffer, block, 'both');
  assert.equal(b.binding.snapshot('/shared/other.txt').text, 'OTHER_FILE\n', 'a different displayed tab must not edit');
});

test('conflict choices respect read only host write protection and quit freeze', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const text = '<<<<<<< a\na\n=======\nb\n>>>>>>> b\n';
  const pending = Promise.withResolvers<void>();
  const b = await bound(() => pending.promise, { text });
  t.after(b.unmount);
  const buffer = b.conflicts()!;
  const block = buffer.view.blocks[0]!;
  const state = b.now();
  const tab = state.tabs[0]!;
  b.binding.follow({
    ...state,
    tabs: [
      {
        ...tab,
        file: {
          ...tab.file,
          content: {
            kind: 'text',
            text,
            encoding: 'utf8',
            eol: 'lf',
            mixedEol: false,
            readOnly: { kind: 'outsideWorkspace' },
          },
        },
      },
    ],
  });
  assert.equal(b.conflicts()?.editable, false);
  b.binding.resolveConflict(buffer, block, 'both');
  assert.equal(b.old.getValue(), text);
  b.binding.follow(state);
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'conflict-write', workspaceId: 'w1', targets: [tab.key] },
  });
  assert.equal(b.conflicts()?.editable, false);
  b.binding.resolveConflict(buffer, block, 'both');
  assert.equal(b.old.getValue(), text);
  pending.resolve();
  await checking;
  assert.equal(b.conflicts()?.editable, true);
  b.editor.beginQuit('conflict-quit');
  assert.equal(await b.binding.protectQuit('conflict-quit'), true);
  assert.equal(b.conflicts()?.editable, false);
  b.binding.resolveConflict(buffer, block, 'both');
  assert.equal(b.old.getValue(), text);
  b.binding.resume();
  b.binding.resolveConflict(b.conflicts()!, block, 'both');
  assert.equal(b.old.getValue(), 'a\nb\n');
});

test('late host write completion after editor unmount releases protection without reviving conflict controls', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const pending = Promise.withResolvers<void>();
  const b = await bound(() => pending.promise, { text: '<<<<<<< a\na\n=======\nb\n>>>>>>> b\n' });
  t.after(() => {
    pending.resolve();
    b.unmount();
  });
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'unmounted-conflict', workspaceId: 'w1', targets: ['/shared/a.ts'] },
  });
  assert.equal(b.conflicts()?.editable, false);
  b.unmount();
  assert.doesNotThrow(
    () => b.binding.navigateConflict('next'),
    'an obsolete navigation action is harmless after unmount',
  );
  pending.resolve();
  await assert.doesNotReject(async () => {
    await checking;
  }, 'late host completion must not depend on mounted decorations');
  assert.equal(b.editor.writeProtected('/shared/a.ts'), false);
  assert.equal(b.conflicts()?.editable, false, 'unmounted presentation is no longer refreshed');
});

test('a delayed old model edit cannot initialize or dirty the same-path reopened buffer', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  b.old.edit('LATE_OLD_EDIT\r\n', 9);
  assert.equal(b.now().tabs[0]!.current, undefined, 'an old model must not report edits for the reopened buffer');
});

test('a snapshot taken before model synchronization cannot save old bytes through the reopened tab', async (t) => {
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  await b.editor.save('/shared/a.ts', b.binding.snapshot('/shared/a.ts'));
  assert.equal(b.saves.length, 0, 'the old model snapshot must not be sent using the fresh file base');
  b.binding.follow(b.now());
  await b.editor.save('/shared/a.ts', b.binding.snapshot('/shared/a.ts'));
  assert.equal(b.saves.at(-1)?.text, 'FRESH_OPEN_TEXT\n');
  assert.equal(b.old.disposed, true);
});

test('an old displayed model selection cannot be attached with the reopened file version', async (t) => {
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  const picked = pickSelection(b.now(), b.binding.selection());
  assert.equal(picked.attachment, undefined, 'the old model text must not become a fresh-version selection');
  b.binding.follow(b.now());
  assert.equal(pickSelection(b.now(), b.binding.selection()).attachment?.kind, 'selection');
});

test('an old model snapshot cannot discard a new dirty buffer through the close dialog', async (t) => {
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  const tab = b.now().tabs[0]!;
  b.editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
  b.editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
  b.editor.close(tab.key);
  await b.editor.resolveClose('discard', b.binding.snapshot(tab.key));
  assert.equal(b.now().tabs.length, 1, 'an old snapshot cannot authorize discarding the reopened buffer');
  b.binding.follow(b.now());
  made.at(-1)!.edit('FRESH_EDITED\n', 2);
  await b.editor.resolveClose('discard', b.binding.snapshot(tab.key));
  assert.equal(b.now().tabs.length, 0, 'a snapshot from the current model can authorize the choice');
});

test('model replacement cancels the old draft timer and ignores edits from the disposed model', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const b = await bound();
  t.after(b.unmount);
  b.old.edit('OLD_MODEL_TEXT\n', 1);
  await b.reopen();
  b.binding.follow(b.now());
  b.old.edit('DISPOSED_MODEL_EDIT\n', 9);
  t.mock.timers.tick(401);
  assert.equal(b.puts.length, 0, 'the old timer and disposed-model callback must not persist a replacement');
  const current = made.at(-1)!;
  current.edit('fresh edited\r\n');
  b.binding.switchEol('/shared/a.ts', 'crlf');
  b.old.edit('LATE_DISPOSED_EDIT\n', 10);
  t.mock.timers.tick(401);
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.deepEqual(
    b.puts.map(({ text, eol, workspaceId }) => ({ text, eol, workspaceId })),
    [{ text: 'fresh edited\r\n', eol: 'crlf', workspaceId: 'w1' }],
    'the replacement model still persists its actual text and line ending to its owner',
  );
  b.editor.close('/shared/a.ts');
  await b.editor.resolveClose('discard', b.binding.snapshot('/shared/a.ts'));
  b.binding.follow(b.now());
  assert.doesNotThrow(() => b.old.edit('CLOSED_MODEL_EDIT\n', 11));
  assert.equal(b.binding.selection(), undefined);
});

test('an obsolete snapshot cannot persist a draft or start save as for the fresh dirty buffer', async (t) => {
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  const tab = b.now().tabs[0]!;
  b.editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
  b.editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
  const obsolete = b.binding.snapshot(tab.key);
  await b.editor.persist(tab.key, obsolete);
  await b.editor.recreate(tab.key, obsolete);
  b.editor.startSaveAs(tab.key);
  await b.editor.saveAs('copy.ts', obsolete);
  assert.equal(b.puts.length, 0, 'an obsolete snapshot cannot replace the new buffer recovery draft');
  assert.equal(b.saveAs.length, 0, 'an obsolete snapshot cannot create a file using the new buffer identity');
});

test('a tree move cannot carry text from an obsolete model into the fresh buffer', async (t) => {
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  const tab = b.now().tabs[0]!;
  b.editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
  b.editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
  await b.editor.moved({ from: tab.key, to: '/shared/b.ts', fromPath: 'a.ts', toPath: 'b.ts' }, (key) =>
    b.binding.snapshot(key),
  );
  assert.deepEqual(
    b.now().tabs.map((tab) => tab.key),
    ['/shared/a.ts'],
    'a rename must keep the fresh buffer when its model snapshot is obsolete',
  );
  assert.equal(b.puts.length, 0);
});

test('quit decisions and the final barrier reject snapshots from a replaced Monaco model', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const b = await bound();
  t.after(b.unmount);
  await b.reopen();
  const tab = b.now().tabs[0]!;
  b.editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
  b.editor.edited(tab.key, tab.generation, { revision: 2, eol: 'lf' });
  b.old.edit('LATE_OLD_TEXT\n', 2);
  const stale = b.binding.snapshot(tab.key);
  b.editor.beginQuit('quit-current-model');
  assert.equal(
    await b.editor.chooseQuit('quit-current-model', tab.key, 'discard', stale),
    false,
    'an obsolete Monaco model must not authorize discarding the current buffer during quit',
  );
  b.binding.follow(b.now());
  made.at(-1)!.edit('FRESH_EDITED\n', 2);
  assert.equal(await b.editor.chooseQuit('quit-current-model', tab.key, 'discard', b.binding.snapshot(tab.key)), true);
  assert.equal(
    await b.editor.prepareQuit('quit-current-model', () => stale),
    false,
    'the final quit barrier must validate the actual model identity even when revision and EOL match',
  );
  assert.equal(await b.binding.protectQuit('quit-current-model'), true);
  assert.equal(b.now().tabs.length, 1, 'a discard decision leaves the same real buffer available until host exit');
});

test('a rejected final command keeps the actual Monaco barrier while the Host remains committing', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const b = await bound();
  t.after(b.unmount);
  b.old.edit('LATEST_UNSAVED_CONTENT\n', 2);
  const view: QuitView = { revision: 1, id: 'quit-owned-commit', phase: 'review', resources: [], problems: [] };
  const entered = Promise.withResolvers<void>();
  const finishing = Promise.withResolvers<QuitView>();
  const client = followQuit(
    {
      read: async () => view,
      confirm: async () => ({ ...view, revision: 2, phase: 'ready' }),
      finish: () => {
        entered.resolve();
        return finishing.promise;
      },
      force: async () => {
        throw new Error('force was not chosen');
      },
      cancel: async () => ({ ...view, revision: 5, id: null, phase: 'idle' }),
    },
    {
      begin: b.editor.beginQuit,
      cancel: b.editor.cancelQuit,
      choose: (id, key, choice) => b.editor.chooseQuit(id, key, choice, b.binding.snapshot(key)),
      protect: (id) => b.binding.protectQuit(id),
      discards: (id) => b.binding.quitDiscards(id),
      resume: () => b.binding.resume(),
    },
    () => {},
  );
  client.show(view);
  await client.choose('/shared/a.ts', 'discard');
  const confirmed = client.confirm();
  await entered.promise;
  assert.equal(readOnlyChanges.at(-1), true, 'the real Binding has protected the current model');
  client.show({ ...view, revision: 3, phase: 'committing' });
  finishing.reject(new Error('synthetic command response disconnected after commit'));
  await confirmed;
  assert.equal(
    readOnlyChanges.at(-1),
    true,
    'a failed response cannot reopen Monaco while the actual Host still owns irreversible commit',
  );
  assert.equal(b.old.getValue(), 'LATEST_UNSAVED_CONTENT\n');
  client.show({ ...view, revision: 4, phase: 'pending', problems: ['actual late failure'] });
  assert.equal(readOnlyChanges.at(-1), false, 'actual Pending returns editing with the same content');
});

for (const phase of ['review', 'pending'] as const) {
  test(`canceling quit from ${phase} preserves the existing draft before another debounce can run`, async (t) => {
    t.mock.timers.enable({ apis: ['setTimeout'] });
    const b = await bound();
    t.after(b.unmount);
    const target = '/shared/a.ts';
    b.old.edit('ALREADY_PERSISTED\n');
    t.mock.timers.tick(401);
    await new Promise<void>((resolve) => setImmediate(resolve));
    assert.equal(b.persisted.get(target), 'ALREADY_PERSISTED\n', 'fixture has a completed draft');
    b.old.edit('MORE_RECENT_EDIT\n', 3);
    const view: QuitView = {
      revision: 1,
      id: 'cancelable-quit',
      phase: 'review',
      resources: [],
      problems: [],
    };
    const client = followQuit(
      {
        read: async () => view,
        confirm: async () => ({ ...view, revision: 2, phase: 'pending' }),
        finish: async () => assert.fail('pending quit did not settle'),
        force: async () => assert.fail('force was not chosen'),
        cancel: async () => ({ ...view, revision: 3, id: null, phase: 'idle' }),
      },
      {
        begin: b.editor.beginQuit,
        cancel: b.editor.cancelQuit,
        choose: (id, key, choice) => b.editor.chooseQuit(id, key, choice, b.binding.snapshot(key)),
        protect: (id) => b.binding.protectQuit(id),
        discards: (id) => b.binding.quitDiscards(id),
        resume: () => b.binding.resume(),
      },
      () => {},
    );
    client.show(view);
    await client.choose(target, 'discard');
    if (phase === 'pending') await client.confirm();
    await client.cancel();

    assert.equal(b.old.getValue(), 'MORE_RECENT_EDIT\n', 'the current model is still editable');
    assert.equal(
      b.persisted.get(target),
      'ALREADY_PERSISTED\n',
      'canceling quit must preserve the already durable draft even if the app is killed before another debounce',
    );
  });
}

test('a host probe follows the dirty model owner across Workspace switches without waiting for a draft', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const b = await bound();
  t.after(b.unmount);
  const target = '/shared/a.ts';
  b.old.edit('LIVE ONLY\n');
  await b.editor.attach('w2');

  await b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'check-original-owner', workspaceId: 'w1', targets: [target] },
  });
  await b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'check-nested-owner', workspaceId: 'w2', targets: [target] },
  });
  assert.deepEqual(
    b.probes.map(({ answer, ...probe }) => ({
      ...probe,
      answer:
        answer.kind === 'checked'
          ? { ...answer, files: answer.files.map(({ target, base }) => ({ target, base })) }
          : answer,
    })),
    [
      {
        id: 'check-original-owner',
        workspaceId: 'w1',
        answer: { kind: 'checked', files: [{ target, base: 'OLD_MODEL_TEXT\n' }] },
      },
      { id: 'check-nested-owner', workspaceId: 'w2', answer: { kind: 'otherOwner', target } },
    ],
  );
  const first = b.probes[0]?.answer;
  assert.ok(first?.kind === 'checked');
  assert.match(first.files[0]?.model ?? '', /^[0-9-]+:\d+:\d+:lf$/);
  b.old.edit('SECOND LIVE EDIT\n', 3);
  await b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'new-revision-same-model', workspaceId: 'w1', targets: [target] },
  });
  const latest = b.probes[2]?.answer;
  assert.ok(latest?.kind === 'checked');
  assert.notEqual(
    latest.files[0]?.model,
    first.files[0]?.model,
    'the previous edit approval cannot cover a newer revision',
  );
  assert.equal(b.puts.length, 0, 'the check must work before any debounce write');

  const request = {
    id: 'ask-original-owner',
    workspaceId: 'w1',
    runId: 'in-flight',
    files: [{ target, base: 'OLD_MODEL_TEXT\n' }],
  };
  b.editor.gateEvent({ kind: 'asked', request });
  assert.equal(b.now().hostGate, undefined, 'the other Workspace cannot act on this choice');
  await b.editor.attach('w1');
  assert.deepEqual(b.now().hostGate?.request, request, 'the original Workspace can answer the same request');
});

test('a live host write protects a target even when its tab is opened after the reply', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const completed = Promise.withResolvers<void>();
  const b = await bound(() => completed.promise);
  t.after(b.unmount);
  const target = '/shared/a.ts';
  b.editor.close(target);
  b.binding.follow(b.now());
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'write-without-a-tab', workspaceId: 'w1', targets: [target] },
  });
  assert.deepEqual(b.probes[0]?.answer, { kind: 'checked', files: [] });

  await b.editor.attach('w2');
  await b.editor.open(target);
  b.binding.follow(b.now());
  assert.equal(b.now().tabs[0]?.workspaceId, 'w2');
  typeInEditor('EDITED_DURING_THE_WRITE\n', 2);
  b.binding.switchEol(target, 'crlf');
  await b.editor.save(target, b.binding.snapshot(target));
  const held = b.binding.snapshot(target);
  const savesDuringWrite = b.saves.length;

  completed.resolve();
  await checking;
  typeInEditor('EDITED_AFTER_THE_WRITE\n', 3);
  assert.equal(b.binding.snapshot(target).text, 'EDITED_AFTER_THE_WRITE\n');
  assert.equal(held.text, 'OLD_MODEL_TEXT\n', 'newly opened target accepted typing before the host released it');
  assert.equal(held.eol, 'lf', 'changing EOL must respect the same write protection');
  assert.equal(savesDuringWrite, 0, 'Ctrl-S must respect the same write protection');
});

test('a lost probe response keeps both editor surfaces protected until the host confirms completion', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const response = Promise.withResolvers<void>();
  const fallback = Promise.withResolvers<void>();
  let syncs = 0;
  const b = await bound(() => response.promise, {
    waitForWrites: () => (syncs++ === 0 ? Promise.resolve() : fallback.promise),
  });
  t.after(b.unmount);
  await b.editor.synchronizeWrites();
  const target = '/shared/a.ts';
  t.after(b.binding.compare({} as HTMLElement, target, 'DISK\n'));
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'lost-response', workspaceId: 'w1', targets: [target] },
  });
  assert.deepEqual(b.probes[0]?.answer, { kind: 'checked', files: [] });
  typeInComparison('FIRST_COMPARE_EDIT\n', 2);
  assert.equal(b.binding.snapshot(target).text, 'OLD_MODEL_TEXT\n');
  const other = '/shared/unrelated.ts';
  await b.editor.open(other);
  b.binding.follow(b.now());
  typeInEditor('UNRELATED_EDIT\n', 2);
  assert.equal(b.binding.snapshot(other).text, 'UNRELATED_EDIT\n');

  response.reject(new Error('synthetic IPC disconnect after receipt'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(syncs, 2);
  b.editor.activate(target);
  b.binding.follow(b.now());
  typeInEditor('UNCERTAIN_MAIN_EDIT\n', 3);
  typeInComparison('UNCERTAIN_COMPARE_EDIT\n', 3);
  assert.equal(b.binding.snapshot(target).text, 'OLD_MODEL_TEXT\n', 'IPC rejection did not release editing');
  fallback.resolve();
  await checking;
  typeInComparison('AFTER_CONFIRMATION\n', 4);
  assert.equal(b.binding.snapshot(target).text, 'AFTER_CONFIRMATION\n');
});

test('a reloaded editor waits for existing host writes before accepting input or a recovered draft', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const drained = Promise.withResolvers<void>();
  const draft = file('RECOVERED_DRAFT\n', '/shared/b.ts');
  const b = await bound(undefined, {
    waitForWrites: () => drained.promise,
    recover: async (owner) =>
      owner === 'w2'
        ? [
            {
              path: draft.path,
              target: draft.target,
              savedAt: 10,
              content: { state: 'intact', file: draft },
              disk: { state: 'present', version: draft.version },
            },
          ]
        : [],
  });
  t.after(b.unmount);
  const connecting = b.editor.synchronizeWrites();
  const key = '/shared/a.ts';
  await b.editor.attach('w2');
  typeInEditor('EARLY_EDIT\n', 2);
  assert.equal(b.binding.snapshot(key).text, 'OLD_MODEL_TEXT\n');
  assert.equal(
    b.now().tabs.some((tab) => tab.key === draft.target),
    false,
  );
  drained.resolve();
  await connecting;
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.binding.follow(b.now());
  typeInEditor('AFTER_RECONNECT\n', 3);
  assert.equal(b.binding.snapshot(key).text, 'AFTER_RECONNECT\n');
  assert.equal(b.binding.snapshot(draft.target).text, 'RECOVERED_DRAFT\n');
  assert.equal(b.now().tabs.find((tab) => tab.key === draft.target)?.workspaceId, 'w2');
});

test('a handoff waits for an already submitted save before reporting the target', async (t) => {
  const saved = Promise.withResolvers<SaveOutcome>();
  const b = await bound(undefined, { saveReply: saved.promise });
  t.after(b.unmount);
  const target = '/shared/a.ts';
  const saving = b.editor.save(target, b.binding.snapshot(target));
  assert.equal(b.saves.length, 1);
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'after-existing-save', workspaceId: 'w1', targets: [target] },
  });
  assert.equal(b.probes.length, 0, 'no permission is handed over while the prior save is in flight');
  saved.resolve({ outcome: 'saved', version: file('OLD_MODEL_TEXT\n').version });
  await saving;
  await checking;
  assert.deepEqual(b.probes[0]?.answer, { kind: 'checked', files: [] });
});

test('a multi-file Monaco edit waits as a unit if one target is protected', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const completed = Promise.withResolvers<void>();
  const b = await bound(() => completed.promise);
  t.after(b.unmount);
  const a = '/shared/a.ts';
  const other = '/shared/other.ts';
  await b.editor.open(other);
  b.binding.follow(b.now());
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'protect-rename-target', workspaceId: 'w1', targets: [other] },
  });
  const renaming = workspaceEdits().apply({ edits: [textEdit(a, 'RENAMED_A'), textEdit(other, 'RENAMED_OTHER')] }, {});
  assert.equal(b.binding.snapshot(a).text, 'OLD_MODEL_TEXT\n');
  assert.equal(b.binding.snapshot(other).text, 'OTHER_FILE\n');
  completed.resolve();
  await checking;
  assert.equal((await renaming).isApplied, true);
  assert.equal(b.binding.snapshot(a).text, 'RENAMED_A');
  assert.equal(b.binding.snapshot(other).text, 'RENAMED_OTHER');
});

test('a delayed multi-file edit refuses to apply to a replacement model', async (t) => {
  const completed = Promise.withResolvers<void>();
  const b = await bound(() => completed.promise);
  t.after(b.unmount);
  const target = '/shared/a.ts';
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'model-replaced-during-rename', workspaceId: 'w1', targets: [target] },
  });
  const renaming = workspaceEdits().apply({ edits: [textEdit(target, 'OLD_RENAME')] });
  await b.reopen();
  b.binding.follow(b.now());
  completed.resolve();
  await checking;
  await assert.rejects(renaming, /模型已变化/);
  assert.equal(b.binding.snapshot(target).text, 'FRESH_OPEN_TEXT\n');
});

test('a canceled Monaco edit leaves its model unchanged when host protection ends', async (t) => {
  const completed = Promise.withResolvers<void>();
  const b = await bound(() => completed.promise);
  t.after(b.unmount);
  const target = '/shared/a.ts';
  const checking = b.editor.gateEvent({
    kind: 'probe',
    request: { id: 'cancel-delayed-edit', workspaceId: 'w1', targets: [target] },
  });
  const token = { isCancellationRequested: false, onCancellationRequested: () => ({ dispose() {} }) };
  const renaming = workspaceEdits().apply({ edits: [textEdit(target, 'CANCELED_EDIT')] }, { token });
  token.isCancellationRequested = true;
  completed.resolve();
  await checking;
  assert.equal((await renaming).isApplied, false);
  assert.equal(b.binding.snapshot(target).text, 'OLD_MODEL_TEXT\n');
});

test('applyReplaceEdits replaces multiple matches in a dirty buffer as a single atomic undo transaction with zero saves', async (t) => {
  const b = await bound(undefined, { text: 'alpha foo\nmid foo end\n' });
  t.after(b.unmount);
  const target = '/shared/a.ts';

  // 先把缓冲编辑为未保存脏状态，包含仅存在于未保存编辑中的第 3 处匹配。
  typeInEditor('alpha foo\nmid foo end\nunsaved foo tail\n', 2);
  const snapBefore = b.binding.snapshot(target);
  assert.equal(isDirty(b.now().tabs[0]!), true);

  const result = b.binding.applyReplaceEdits(target, snapBefore.generation, snapBefore.revision, [
    { line: 1, column: 7, length: 3, text: 'BAR' },
    { line: 2, column: 5, length: 3, text: 'BAR' },
    { line: 3, column: 9, length: 3, text: 'BAR' },
  ]);
  assert.equal(result.applied, true);
  assert.equal(b.binding.snapshot(target).text, 'alpha BAR\nmid BAR end\nunsaved BAR tail\n');
  assert.equal(isDirty(b.now().tabs[0]!), true, 'dirty buffer must remain unsaved');
  assert.equal(b.saves.length, 0, 'in-memory replace must NEVER trigger disk save');

  // 单次 ⌘Z（model.undo()）一次撤销整批 3 处替换，回到替换前的未保存内容。
  b.old.undo();
  assert.equal(b.binding.snapshot(target).text, 'alpha foo\nmid foo end\nunsaved foo tail\n');
  assert.equal(isDirty(b.now().tabs[0]!), true);
  assert.equal(b.saves.length, 0);

  // 修订号过期时拒绝写入，避免覆盖新键入。
  const stale = b.binding.applyReplaceEdits(target, snapBefore.generation, 999, [
    { line: 1, column: 7, length: 3, text: 'NO' },
  ]);
  assert.deepEqual(stale, { applied: false, reason: 'stale' });
});

test('applyReplaceEdits handles non-BMP UTF-16 columns, CRLF line endings, and multiple matches on the same line atomically', async (t) => {
  const initial = '🚀 foo 𠮷 foo\r\n第二行 foo\r\n';
  const b = await bound(undefined, { text: initial });
  t.after(b.unmount);
  const target = '/shared/a.ts';

  // 编辑为脏缓冲，保留 CRLF 与非 BMP 字符（🚀 与 𠮷 各占 2 个 UTF-16 code units）。
  const dirtyText = '🚀 foo 𠮷 foo\r\n第二行 foo 末尾 foo\r\n';
  typeInEditor(dirtyText, 2);
  const snap = b.binding.snapshot(target);

  // 第 1 行："🚀 " 占 3 个 UTF-16 units -> 第 1 个 foo 在 col 4；"🚀 foo 𠮷 " 占 10 个 UTF-16 units -> 第 2 个 foo 在 col 11。
  // 第 2 行："第二行 " 占 4 个 UTF-16 units -> 第 1 个 foo 在 col 5；"第二行 foo 末尾 " 占 11 个 UTF-16 units -> 第 2 个 foo 在 col 12。
  // 故意以乱序传入，验证 applyReplaceEdits 倒序应用不会造成同行偏移错位。
  const res = b.binding.applyReplaceEdits(target, snap.generation, snap.revision, [
    { line: 1, column: 4, length: 3, text: 'LONGER' },
    { line: 2, column: 5, length: 3, text: 'X' },
    { line: 1, column: 11, length: 3, text: 'Y' },
    { line: 2, column: 12, length: 3, text: 'Z' },
  ]);
  assert.equal(res.applied, true);
  assert.equal(res.count, 4);
  assert.equal(b.binding.snapshot(target).text, '🚀 LONGER 𠮷 Y\r\n第二行 X 末尾 Z\r\n');
  assert.equal(b.saves.length, 0);

  // 单次 undo 恢复整批 4 处同／跨行非 BMP 替换。
  b.old.undo();
  assert.equal(b.binding.snapshot(target).text, dirtyText);
  assert.equal(isDirty(b.now().tabs[0]!), true);
});
