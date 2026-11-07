import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { BufferDraft, EditorProbeAnswer, OpenedFile, QuitView, SaveAs, SaveFile } from '@durio/protocol';
import { followEditor, type EditorState } from './editorView.ts';
import { pickSelection } from './turnContextView.ts';
import { made, readOnlyChanges } from './fixtures/monaco.fixture.ts';
import { followQuit } from './quitController.ts';

import { MonacoBinding } from './fixtures/monacoBinding.fixture.ts';

const file = (text: string): OpenedFile => ({
  path: '/shared/a.ts',
  target: '/shared/a.ts',
  inWorkspace: 'a.ts',
  version: { sha256: text, size: text.length },
  content: { kind: 'text', text, eol: 'lf', encoding: 'utf8', mixedEol: false, readOnly: null },
});

async function bound() {
  let state: EditorState = { tabs: [], opening: false };
  let opened = file('OLD_MODEL_TEXT\n');
  const saves: SaveFile[] = [];
  const puts: BufferDraft[] = [];
  const persisted = new Map<string, string>();
  const probes: Array<{ id: string; workspaceId: string; answer: EditorProbeAnswer }> = [];
  const saveAs: SaveAs[] = [];
  const editor = followEditor(
    {
      open: async () => ({ outcome: 'opened', file: opened }),
      save: async (request) => {
        saves.push(request);
        return { outcome: 'saved', version: opened.version };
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
      recover: async () => [],
      recordDecision: async () => 'd1',
      answerProbe: async (id, workspaceId, answer) => {
        probes.push({ id, workspaceId, answer });
      },
      answerGate: async () => {},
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
  const unmount = binding.mount({} as HTMLElement, () => {});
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
  };
}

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
