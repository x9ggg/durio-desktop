// 票 51：外部修改／删除、监听缺口、脏缓冲三选、另存为、草稿与恢复、发送任务与宿主写入的未保存门控；
// 票 52：从文件树、快速打开与搜索结果导航，文件树中改名与删除后标签跟随。
// 宿主替身立即应答，磁盘状态与读取结果由测试设定；断言只看编辑器状态与发给宿主的请求。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { followQuit } from './quitController.ts';
import { delayDrafts } from './draftDelay.ts';
import type {
  BufferDraft,
  CheckFile,
  DiskState,
  FileContent,
  FileVersion,
  GateChoice,
  GateDecision,
  OpenedFile,
  QuitView,
  RecoveredDraft,
  SaveAs,
  SaveAsOutcome,
  SaveFile,
  SaveOutcome,
} from '@durio/protocol';
import {
  MAX_TABS,
  compareView,
  noticeView,
  externalView,
  followEditor,
  modelPlan,
  hostGateView,
  isDirty,
  recoveryView,
  revealTarget,
  sendGateView,
  statusItems,
  syncView,
  tabsView,
  unsavedUnder,
  workspaceKey,
  type EditorState,
  type Snapshot,
} from './editorView.ts';

const v = (sha256: string, size = 3): FileVersion => ({ sha256, size });
const text = (body: string): FileContent => ({
  kind: 'text',
  text: body,
  encoding: 'utf8',
  eol: 'lf',
  mixedEol: false,
  readOnly: null,
});
const file = (target: string, version = v('aaa'), body = 'a\n'): OpenedFile => ({
  path: target,
  target,
  inWorkspace: target.replace('/ws/', ''),
  version,
  content: text(body),
});
const present = (version: FileVersion): DiskState => ({ state: 'present', version });

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

/** 立即应答的宿主替身。`disk` 是核对看到的状态，`files` 是重新读取得到的文件。 */
function bench() {
  const disk = new Map<string, DiskState>();
  const files = new Map<string, OpenedFile>();
  const calls = {
    opens: [] as string[],
    asText: [] as boolean[],
    checks: [] as CheckFile[][],
    saves: [] as SaveFile[],
    saveAs: [] as SaveAs[],
    puts: [] as BufferDraft[],
    drops: [] as string[],
    dropOwners: [] as string[],
    decisions: [] as GateDecision[],
    answers: [] as Array<[string, GateChoice]>,
    recovers: [] as string[],
  };
  const results = {
    save: (request: SaveFile): SaveOutcome | Promise<SaveOutcome> => ({
      outcome: 'saved',
      version: v(`saved:${request.text}`),
    }),
    saveAs: (request: SaveAs): SaveAsOutcome | Promise<SaveAsOutcome> => ({
      outcome: 'saved',
      file: file(request.path.startsWith('/') ? request.path : `/ws/${request.path}`, v('new'), request.text),
    }),
    recover: async (_workspace: string): Promise<RecoveredDraft[]> => [],
    decision: async (): Promise<string> => `d${calls.decisions.length}`,
    put: async () => {},
    drop: async () => {},
    check: async (now: DiskState[]): Promise<DiskState[]> => now,
  };
  const states: EditorState[] = [];
  const editor = followEditor(
    {
      open: async (path, asText) => {
        calls.opens.push(path);
        calls.asText.push(asText);
        const found = files.get(path);
        return found
          ? { outcome: 'opened', file: found }
          : {
              outcome: 'notOpened',
              path,
              reason: { kind: 'unreadable', problem: { kind: 'missing', detail: 'gone' } },
            };
      },
      save: async (request) => {
        calls.saves.push(request);
        return results.save(request);
      },
      check: async (requested) => {
        calls.checks.push(requested);
        const now = requested.map((f) => disk.get(f.target) ?? present(files.get(f.target)!.version));
        return results.check(now);
      },
      saveAs: async (request) => {
        calls.saveAs.push(request);
        return results.saveAs(request);
      },
      putDraft: async (draft) => {
        calls.puts.push(draft);
        const revision = calls.puts.length;
        await results.put();
        return revision;
      },
      dropDraft: async (_workspace, target) => {
        calls.drops.push(target);
        calls.dropOwners.push(_workspace);
        await results.drop();
      },
      recover: async (workspace) => {
        calls.recovers.push(workspace);
        return results.recover(workspace);
      },
      recordDecision: async (decision) => {
        calls.decisions.push(decision);
        return results.decision();
      },
      answerProbe: async () => {},
      answerGate: async (id, choice) => {
        calls.answers.push([id, choice]);
      },
    },
    (s) => states.push(s),
  );
  const last = () => states.at(-1)!;
  const tab = (key: string) => {
    const t = last().tabs.find((x) => x.key === key);
    assert.ok(t, `tab ${key} is open`);
    return t;
  };
  /** 打开 f 并让模型报告已载入（修订号 1）。 */
  const load = async (f: OpenedFile) => {
    files.set(f.path, f);
    await editor.open(f.path);
    editor.loaded(f.target, tab(f.target).generation, { revision: 1, eol: 'lf' });
  };
  /** 在 f 的缓冲上编辑一次（修订号 2）。 */
  const edit = (key: string) => editor.edited(key, tab(key).generation, { revision: 2, eol: 'lf' });
  const snapshot = (key: string, text: string, revision = 2): Snapshot => ({
    generation: last().tabs.find((t) => t.key === key)?.generation ?? -1,
    text,
    revision,
    eol: 'lf',
  });
  return { snapshot, editor, disk, files, calls, results, last, tab, load, edit };
}

async function attached(b = bench()) {
  await b.editor.attach('w1');
  return b;
}

for (const owner of ['w1', 'w2']) {
  test(`coalesced same-path reopen replaces the previous model for ${owner}`, async () => {
    const b = await attached();
    await b.load(file('/shared/a.ts', v('old'), 'OLD_MODEL_TEXT\n'));
    const existing = new Map([[b.tab('/shared/a.ts').key, b.tab('/shared/a.ts').generation]]);
    b.editor.close('/shared/a.ts');
    await b.editor.attach(owner);
    b.files.set('/shared/a.ts', file('/shared/a.ts', v('fresh'), 'FRESH_OPEN_TEXT\n'));
    await b.editor.open('/shared/a.ts');
    const plan = modelPlan(b.last().tabs, existing, []);
    assert.deepEqual(
      plan.create.map((model) => model.text),
      ['FRESH_OPEN_TEXT\n'],
      'the reopened file must replace the prior model even if render skipped the closed state',
    );
    assert.deepEqual(plan.dispose, ['/shared/a.ts']);
  });
}

for (const pause of ['drop', 'check'] as const) {
  test(`a save waiting for ${pause} cannot approve a same-owner reopened buffer`, async () => {
    const b = await attached();
    await b.load(file('/ws/a.ts'));
    b.edit('/ws/a.ts');
    await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'earlier\n'));
    const entered = deferred<void>();
    const resume = deferred<void>();
    const wait = async () => {
      entered.resolve();
      await resume.promise;
    };
    if (pause === 'drop') b.results.drop = wait;
    else
      b.results.check = async (states) => {
        await wait();
        return states;
      };
    b.editor.askSend();
    const choosing = b.editor.resolveSend('save', (key) => b.snapshot(key, 'earlier\n'));
    const started = await Promise.race([entered.promise.then(() => true), choosing.then(() => false)]);
    assert.equal(started, true, 'the choice must reach the real saved-buffer wait before reopening');
    b.editor.close('/ws/a.ts');
    await b.load(file('/ws/a.ts', v('fresh'), 'fresh\n'));
    b.edit('/ws/a.ts');
    resume.resolve();
    assert.equal(await choosing, false, 'the pending save cannot authorize sending a newly reopened buffer');
    assert.equal(isDirty(b.tab('/ws/a.ts')), true, 'the new edit remains unsaved');
  });
}

test('restoring a draft after close replaces the old model and ignores its late loaded report', async () => {
  const b = await attached();
  await b.load(file('/shared/a.ts', v('old'), 'OLD_MODEL_TEXT\n'));
  const old = b.tab('/shared/a.ts');
  b.editor.close(old.key);
  await b.editor.attach('w2');
  b.results.recover = async () => [
    {
      path: old.key,
      target: old.key,
      savedAt: 1,
      content: { state: 'intact', file: file(old.key, v('restored'), 'RECOVERED_DRAFT\n') },
      disk: present(v('restored')),
    },
  ];
  await b.editor.attach('w1');
  const plan = modelPlan(b.last().tabs, new Map([[old.key, old.generation]]), []);
  assert.deepEqual(
    plan.create.map((model) => model.text),
    ['RECOVERED_DRAFT\n'],
  );
  b.editor.loaded(old.key, old.generation, { revision: 99, eol: 'crlf' });
  assert.equal(
    b.tab(old.key).current,
    undefined,
    'a late old-model loaded report cannot initialize the restored draft',
  );
  assert.equal(isDirty(b.tab(old.key)), true, 'recovery remains unsaved before the new model reports');
});

test('saving still succeeds when its own disk check reloads the saved buffer', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.files.set('/ws/a.ts', file('/ws/a.ts', v('after-save'), 'after save\r\n'));
  assert.equal(await b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n')), true);
  const { content } = b.tab('/ws/a.ts').file;
  assert.equal(content.kind === 'text' && content.text, 'after save\r\n');
});

test('renaming onto a recently closed path replaces the old destination model', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts', v('a'), 'RENAMED_TEXT\n'));
  await b.load(file('/ws/b.ts', v('b'), 'OLD_DESTINATION_TEXT\n'));
  const existing = new Map(b.last().tabs.map((tab) => [tab.key, tab.generation]));
  b.editor.close('/ws/b.ts');
  b.files.set('/ws/b.ts', file('/ws/b.ts', v('a'), 'RENAMED_TEXT\n'));
  await b.editor.moved({ from: '/ws/a.ts', to: '/ws/b.ts', fromPath: 'a.ts', toPath: 'b.ts' }, (key) =>
    b.snapshot(key, 'RENAMED_TEXT\n', 1),
  );
  const plan = modelPlan(b.last().tabs, existing, []);
  assert.deepEqual(
    plan.create.map((model) => model.text),
    ['RENAMED_TEXT\n'],
  );
  assert.deepEqual(plan.dispose, ['/ws/a.ts', '/ws/b.ts']);
});

test('switching Workspace keeps the original owner when persisting and discarding an existing buffer', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await b.editor.attach('w2');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.editor.close('/ws/a.ts');
  await b.editor.resolveClose('discard', b.snapshot(b.last().closing ?? '', 'mine\n'));
  assert.deepEqual(
    { putOwner: b.calls.puts.at(-1)?.workspaceId, dropOwners: b.calls.dropOwners, drops: b.calls.drops },
    { putOwner: 'w1', dropOwners: ['w1'], drops: ['/ws/a.ts'] },
    'the original open buffer must not be relabelled as the newly selected Workspace',
  );
});

test('a late draft acknowledgement cannot mark a new buffer at the same path as drafted', async () => {
  for (const workspaceId of ['w1', 'w2']) {
    const b = await attached();
    await b.load(file('/shared/a.ts'));
    b.edit('/shared/a.ts');
    const written = deferred<void>();
    b.results.put = () => written.promise;
    const persisting = b.editor.persist('/shared/a.ts', b.snapshot('/shared/a.ts', 'old owner\n'));
    await new Promise<void>((resolve) => setImmediate(resolve));
    b.editor.startSaveAs('/shared/a.ts');
    const moving = b.editor.saveAs('copy.ts', b.snapshot('/shared/a.ts', 'old owner\n'));
    await new Promise<void>((resolve) => setImmediate(resolve));
    await b.editor.attach(workspaceId);
    await b.load(file('/shared/a.ts'));
    written.resolve();
    await Promise.all([persisting, moving]);
    b.editor.close('/shared/a.ts');
    await new Promise<void>((resolve) => setImmediate(resolve));
    assert.deepEqual(
      b.calls.dropOwners,
      ['w1'],
      'only the moved old buffer loses its completed draft; the reopened buffer never owned it',
    );
    assert.equal(b.calls.puts[0]!.workspaceId, 'w1');
  }
});

test('queued draft operations keep their accepted owner and file instance after replacement at the same path', async () => {
  for (const workspaceId of ['w1', 'w2']) {
    const b = await attached();
    await b.load(file('/shared/a.ts'));
    b.edit('/shared/a.ts');
    const written = deferred<void>();
    b.results.put = () => written.promise;
    const first = b.editor.persist('/shared/a.ts', b.snapshot('/shared/a.ts', 'first old snapshot\n'));
    await new Promise<void>((resolve) => setImmediate(resolve));
    const queued = b.editor.persist('/shared/a.ts', b.snapshot('/shared/a.ts', 'queued old snapshot\n'));
    b.editor.startSaveAs('/shared/a.ts');
    const moving = b.editor.saveAs('copy.ts', b.snapshot('/shared/a.ts', 'first old snapshot\n'));
    await new Promise<void>((resolve) => setImmediate(resolve));
    await b.editor.attach(workspaceId);
    await b.load(file('/shared/a.ts', v('new-buffer-base')));
    b.edit('/shared/a.ts');
    written.resolve();
    await Promise.all([first, queued, moving]);

    assert.deepEqual(
      b.calls.puts.map((draft) => [draft.workspaceId, draft.base.sha256]),
      [
        ['w1', 'aaa'],
        ['w1', 'aaa'],
      ],
      'the queued request must not borrow the replacement buffer owner or disk base',
    );
    assert.deepEqual(b.calls.dropOwners, ['w1'], 'the old deletion must target the original recovery namespace');
    assert.equal(
      b.tab('/shared/a.ts').drafted,
      undefined,
      'old acknowledgements must not patch the replacement buffer',
    );
    assert.equal(b.tab('/shared/a.ts').workspaceId, workspaceId);
    assert.equal(isDirty(b.tab('/shared/a.ts')), true);
  }
});

test('an old close decision cannot remove a replacement buffer owned by another Workspace when model marks match', async () => {
  const b = await attached();
  const original = file('/shared/a.ts');
  await b.load(original);
  b.edit(original.target);
  await b.editor.persist(original.target, b.snapshot('/shared/a.ts', 'mine\n'));
  const started = deferred<void>();
  const dropped = deferred<void>();
  b.results.drop = () => {
    started.resolve();
    return dropped.promise;
  };
  b.editor.close(original.target);
  const closing = b.editor.resolveClose('discard', b.snapshot('/shared/a.ts', 'mine\n'));
  await started.promise;
  b.editor.startSaveAs(original.target);
  const moving = b.editor.saveAs('copy.ts', b.snapshot('/shared/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  await b.editor.attach('w2');
  await b.load(original);
  b.edit(original.target);
  dropped.resolve();
  await Promise.all([closing, moving]);

  assert.equal(
    b.last().tabs.some((tab) => tab.key === original.target && tab.workspaceId === 'w2'),
    true,
    'an old Workspace decision cannot close the new owner buffer even when its file object and revision are reused',
  );
});

test('a rename serializes old draft cleanup after the accepted put and before the new-path draft', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const written = deferred<void>();
  b.results.put = () => written.promise;
  const persisting = b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  const moving = b.editor.moved({ from: '/ws/a.ts', to: '/ws/b.ts', fromPath: 'a.ts', toPath: 'b.ts' }, () =>
    b.snapshot('/ws/a.ts', 'mine\n'),
  );
  await new Promise<void>((resolve) => setImmediate(resolve));
  const beforeRelease = b.calls.puts.length;
  written.resolve();
  await Promise.all([persisting, moving]);

  assert.equal(
    beforeRelease,
    1,
    'the old accepted write must complete before deleting its draft and persisting the rename',
  );
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
  assert.deepEqual(b.calls.dropOwners, ['w1']);
  assert.equal(b.calls.puts.at(-1)?.target, '/ws/b.ts');
});

test('prepareQuit waits for old-path draft work after save as has already replaced the visible tab', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const written = deferred<void>();
  b.results.put = () => written.promise;
  const persisting = b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.startSaveAs('/ws/a.ts');
  const moving = b.editor.saveAs('copy.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.loaded('/ws/copy.ts', b.tab('/ws/copy.ts').generation, { revision: 1, eol: 'lf' });
  b.editor.beginQuit('quit-1');
  let done = false;
  const preparing = b.editor
    .prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n', 1))
    .then((ready) => {
      done = true;
      return ready;
    });
  await new Promise<void>((resolve) => setImmediate(resolve));
  const returnedEarly = done;
  written.resolve();
  await Promise.all([persisting, moving]);

  assert.equal(await preparing, true);
  assert.equal(
    returnedEarly,
    false,
    'a visible clean replacement does not make the old recovery namespace work complete',
  );
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
});

test('a completed old-path draft deletion failure remains part of the final quit barrier until a real retry succeeds', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.results.drop = async () => {
    throw new Error('synthetic old-draft deletion refused');
  };
  b.editor.startSaveAs('/ws/a.ts');
  await b.editor.saveAs('copy.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.editor.loaded('/ws/copy.ts', b.tab('/ws/copy.ts').generation, { revision: 1, eol: 'lf' });
  b.editor.beginQuit('quit-1');

  assert.equal(
    await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n', 1)),
    false,
    'the previous namespace deletion is still a real unresolved draft operation after its tab moved',
  );
  b.results.drop = async () => {};
  assert.equal(await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n', 1)), true);
  assert.ok(b.calls.drops.length >= 2, 'a new real deletion must complete; dismissing the old error is not recovery');
  assert.ok(b.calls.dropOwners.every((owner) => owner === 'w1'));
});

test('quit keeps the original Workspace recovery owner and preserves the actual outside-Workspace save refusal', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.attach('w2');
  b.results.save = () => ({
    outcome: 'readOnly',
    reason: { kind: 'outsideWorkspace' },
  });
  b.editor.beginQuit('quit-1');

  assert.equal(await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'save', b.snapshot('/ws/a.ts', 'mine\n')), false);
  assert.equal(await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n')), false);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.match(b.tab('/ws/a.ts').problem!.text, /工作目录|Workspace/);
  b.editor.cancelQuit();
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, {
    revision: 3,
    eol: 'lf',
  });
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'latest retained\n', 3));
  assert.equal(b.calls.puts.at(-1)?.workspaceId, 'w1');
  assert.equal(b.calls.puts.at(-1)?.text, 'latest retained\n');
  b.editor.beginQuit('quit-2');
  assert.equal(
    await b.editor.chooseQuit('quit-2', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'latest retained\n', 3)),
    true,
  );
  assert.equal(await b.editor.prepareQuit('quit-2', (key) => b.snapshot(key, 'latest retained\n', 3)), true);
  assert.deepEqual(b.calls.dropOwners, []);
  assert.deepEqual(
    b.editor.quitDiscards('quit-2', (key) => b.snapshot(key, 'latest retained\n', 3)),
    [{ workspaceId: 'w1', target: '/ws/a.ts', revision: 1 }],
  );
  assert.equal(b.tab('/ws/a.ts').workspaceId, 'w1');
  assert.equal(b.calls.saves.length, 1, 'no automatic Workspace selection or cross-Workspace save retry is introduced');
});

test('a late save cannot change the base or delete the draft of a new Workspace buffer at the same path', async () => {
  const b = await attached();
  await b.load(file('/shared/a.ts'));
  b.edit('/shared/a.ts');
  await b.editor.persist('/shared/a.ts', b.snapshot('/shared/a.ts', 'old owner\n'));
  const written = deferred<SaveOutcome>();
  b.results.save = () => written.promise;
  const saving = b.editor.save('/shared/a.ts', b.snapshot('/shared/a.ts', 'old owner\n'));
  b.editor.close('/shared/a.ts');
  await b.editor.resolveClose('discard', b.snapshot(b.last().closing ?? '', 'old owner\n'));
  await b.editor.attach('w2');
  await b.load(file('/shared/a.ts', v('new-base')));
  b.edit('/shared/a.ts');
  await b.editor.persist('/shared/a.ts', b.snapshot('/shared/a.ts', 'new owner\n'));
  written.resolve({ outcome: 'saved', version: v('old-save-result') });
  await saving;
  assert.deepEqual(b.tab('/shared/a.ts').base, v('new-base'), 'a stale save must not replace the new buffer base');
  assert.equal(isDirty(b.tab('/shared/a.ts')), true);
  assert.deepEqual(b.calls.dropOwners, ['w1'], 'only the explicitly discarded old buffer loses its draft');
});

test('a save-as completion after changing Workspace keeps the original buffer and draft with a precise notice', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  const written = deferred<SaveAsOutcome>();
  b.results.saveAs = () => written.promise;
  b.editor.startSaveAs('/ws/a.ts');
  const saving = b.editor.saveAs('copy.ts', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));
  await b.editor.attach('w2');
  await b.editor.attach('w1');
  written.resolve({ outcome: 'saved', file: file('/ws/copy.ts', v('copy'), 'mine\n') });
  await saving;
  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/a.ts'],
    'a stale save-as must not relabel the original buffer',
  );
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.deepEqual(b.calls.dropOwners, [], 'the original recovery draft must remain');
  assert.match(b.last().notice!.text, /已另存.*copy\.ts.*工作目录.*变化.*原缓冲.*草稿.*保留/);
});

test('new edits made while save as is pending keep their original buffer and recovery draft', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'earlier contents\n'));
  const written = deferred<SaveAsOutcome>();
  b.results.saveAs = () => written.promise;
  b.editor.startSaveAs('/ws/a.ts');
  const saving = b.editor.saveAs('copy.ts', b.snapshot(b.last().savingAs?.key ?? '', 'earlier contents\n'));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'crlf' });
  await b.editor.persist('/ws/a.ts', { ...b.snapshot('/ws/a.ts', 'new contents\r\n', 3), eol: 'crlf' });
  written.resolve({ outcome: 'saved', file: file('/ws/copy.ts', v('copy'), 'earlier contents\n') });
  await saving;
  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/a.ts'],
    'save as must not replace a buffer edited after its snapshot',
  );
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.deepEqual(b.calls.puts.at(-1)?.text, 'new contents\r\n');
  assert.deepEqual(b.calls.dropOwners, [], 'the latest recovery draft must remain with the edited buffer');
  assert.match(b.last().notice!.text, /已另存.*较早.*缓冲.*草稿.*保留/);
});

test('save as into the selected Workspace captures its owner before deleting the old draft', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await b.editor.attach('w2');
  const started = deferred<void>();
  const dropped = deferred<void>();
  b.results.drop = () => {
    started.resolve();
    return dropped.promise;
  };
  b.editor.startSaveAs('/ws/a.ts');
  const saving = b.editor.saveAs('copy.ts', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));
  assert.equal(
    await Promise.race([started.promise.then(() => true), saving.then(() => false)]),
    true,
    'save as must reach the real old-draft deletion before changing selection',
  );
  await b.editor.attach('w3');
  dropped.resolve();
  await saving;
  b.editor.loaded('/ws/copy.ts', b.tab('/ws/copy.ts').generation, { revision: 1, eol: 'lf' });
  b.edit('/ws/copy.ts');
  await b.editor.persist('/ws/copy.ts', b.snapshot('/ws/copy.ts', 'new edit\n'));
  assert.deepEqual(b.calls.dropOwners, ['w1']);
  assert.equal(
    b.calls.puts.at(-1)?.workspaceId,
    'w2',
    'the new file belongs to the save-as selection, not the later one',
  );
});

// —— 外部修改与删除 ——

test('a clean tab changed on disk is read again quietly and says so briefly', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.files.set('/ws/a.ts', file('/ws/a.ts', v('bbb'), 'theirs\n'));

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });

  assert.deepEqual(b.tab('/ws/a.ts').base, v('bbb'));
  assert.equal(b.tab('/ws/a.ts').generation, 2, 'the model is rebuilt from the disk');
  assert.equal(isDirty(b.tab('/ws/a.ts')), false);
  assert.match(b.last().notice!.text, /已重新读取 a\.ts（外部修改）/);
  assert.equal(noticeView(b.last().notice).tone, 'ok', 'a quiet reload is not shown as an error');
  assert.deepEqual(noticeView(undefined), { tone: 'ok', text: '' });
});

test('a dirty tab changed on disk keeps the buffer and offers compare, replace or save as', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.disk.set('/ws/a.ts', present(v('bbb')));

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });

  const t = b.tab('/ws/a.ts');
  assert.deepEqual(b.calls.opens, ['/ws/a.ts'], 'the disk version is not loaded over the buffer');
  assert.equal(isDirty(t), true);
  assert.deepEqual(t.base, v('aaa'), 'the buffer stays based on what it was opened from');
  assert.deepEqual(t.external, { kind: 'changed', disk: v('bbb') });
  const view = externalView(t)!;
  assert.deepEqual(view.actions, ['compare', 'replace', 'saveAs']);
  assert.match(view.text, /bbb/);
  assert.doesNotMatch(view.text, /Agent 改|外部程序改|你改/, 'the event does not say who wrote');
  assert.match(view.text, /来源未知/);
});

test('only tabs at or under the changed paths are checked, and other workspaces are ignored', async () => {
  const b = await attached();
  await b.load(file('/ws/src/a.ts'));
  await b.load(file('/ws/b.ts'));

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/src'] });
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/srcx'] });
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'other', paths: ['/ws/b.ts'] });

  assert.deepEqual(
    b.calls.checks.map((c) => c.map((f) => f.target)),
    [['/ws/src/a.ts']],
  );
});

test('a file deleted on disk keeps its tab and content, and can be recreated or saved as', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.disk.set('/ws/a.ts', { state: 'deleted' });

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });

  assert.deepEqual(b.tab('/ws/a.ts').external, { kind: 'deleted' });
  assert.equal(tabsView(b.last())[0]!.mark, '已在磁盘删除');
  assert.deepEqual(externalView(b.tab('/ws/a.ts'))!.actions, ['recreate', 'saveAs']);

  await b.editor.recreate('/ws/a.ts', b.snapshot('/ws/a.ts', 'a\n', 1));

  assert.deepEqual(b.calls.saveAs[0], {
    path: '/ws/a.ts',
    text: 'a\n',
    encoding: 'utf8',
    eol: 'lf',
    decision: null,
  });
  assert.equal(b.tab('/ws/a.ts').external, undefined);
  assert.deepEqual(b.tab('/ws/a.ts').base, v('new'));
  assert.equal(b.tab('/ws/a.ts').generation, 2, 'the model is rebuilt from the recreated file');
});

test('a resync checks every open tab: no event is not proof that nothing changed', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  b.edit('/ws/b.ts');
  b.disk.set('/ws/b.ts', present(v('ccc')));

  const resync = b.editor.fileEvent({
    kind: 'resync',
    workspaceId: 'w1',
    cause: { kind: 'dropped', detail: 'rescan: kernel dropped' },
  });
  assert.equal(b.last().sync?.kind, 'resyncing');
  assert.match(syncView(b.last().sync).text, /正在重新同步/);
  await resync;

  assert.deepEqual(
    b.calls.checks.at(-1)!.map((f) => f.target),
    ['/ws/a.ts', '/ws/b.ts'],
  );
  assert.deepEqual(b.tab('/ws/b.ts').external, { kind: 'changed', disk: v('ccc') });
  assert.equal(b.last().sync?.kind, 'watching');
  assert.match(b.last().notice!.text, /已重新同步/);
});

test('when the disk is back at the base version the external mark goes away', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.disk.set('/ws/a.ts', present(v('bbb')));
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });
  b.disk.set('/ws/a.ts', present(v('aaa')));

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });

  assert.equal(b.tab('/ws/a.ts').external, undefined);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('a check answered while the tab is saving is not applied, and the tab is checked again after the save', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  let finish!: (o: SaveOutcome) => void;
  b.results.save = () => new Promise<SaveOutcome>((resolve) => (finish = resolve));
  const pending = b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.disk.set('/ws/a.ts', present(v('mine')));

  const before = b.calls.checks.length;
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });
  assert.equal(b.tab('/ws/a.ts').external, undefined, 'our own write is not taken as an outside change');
  assert.equal(b.calls.checks.length, before, 'a saving tab is not checked');
  const checked = b.calls.checks.length;
  finish({ outcome: 'saved', version: v('mine') });
  await pending;

  assert.deepEqual(b.tab('/ws/a.ts').base, v('mine'));
  assert.ok(b.calls.checks.length > checked, 'the saved tab is checked once more');
  assert.equal(b.tab('/ws/a.ts').external, undefined);
});

test('compare reads the disk version for a side-by-side view; overwriting uses the version that was compared', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.disk.set('/ws/a.ts', present(v('bbb')));
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });
  const theirs = file('/ws/a.ts', v('bbb'), 'theirs\n');
  b.files.set('/ws/a.ts', theirs);

  await b.editor.compare('/ws/a.ts');
  assert.deepEqual(b.last().comparing, { key: '/ws/a.ts', disk: theirs });
  assert.equal(isDirty(b.tab('/ws/a.ts')), true, 'comparing keeps the buffer');

  assert.deepEqual(b.calls.asText, [false, false], 'the disk version is read as it is, not forced to text');
  assert.equal(b.last().opening, false);
  b.disk.set('/ws/a.ts', present(v('saved:mine\n')));
  await b.editor.overwrite('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));

  assert.equal(b.calls.saves[0]!.base, 'bbb', 'the overwrite is based on the compared disk version');
  assert.equal(b.tab('/ws/a.ts').external, undefined);
  assert.equal(b.last().comparing, undefined);
});

test('replacing with the disk version reloads the tab and forgets its draft', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.files.set('/ws/a.ts', file('/ws/a.ts', v('bbb'), 'theirs\n'));

  await b.editor.reload('/ws/a.ts');

  assert.deepEqual(b.tab('/ws/a.ts').base, v('bbb'));
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
});

test('save as never overwrites: an existing target is reported and the tab is unchanged', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.results.saveAs = () => ({ outcome: 'exists', path: '/ws/b.ts' });

  b.editor.startSaveAs('/ws/a.ts');
  await b.editor.saveAs('b.ts', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));

  assert.match(b.last().savingAs!.problem!, /已存在.*没有覆盖/);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('save as moves the buffer to the new file and leaves the original on disk alone', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));

  b.editor.startSaveAs('/ws/a.ts');
  await b.editor.saveAs('copy.ts', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));

  assert.equal(b.calls.saveAs[0]!.path, 'copy.ts');
  assert.equal(b.calls.saves.length, 0, 'the original file is not written');
  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/copy.ts'],
  );
  assert.equal(b.last().active, '/ws/copy.ts');
  assert.equal(b.last().savingAs, undefined);
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
});

// —— 草稿与强制退出后的恢复 ——

test('quit confirmation protects real buffers before stopping and again before the final host exit', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const calls: string[] = [];
  let submitted: import('@durio/protocol').QuitDiscard[] | undefined;
  const view = {
    revision: 1,
    id: 'quit-1',
    phase: 'review' as const,
    resources: [],
    problems: [],
  };
  const client = followQuit(
    {
      read: async () => view,
      confirm: async () => {
        calls.push('confirm');
        return { ...view, revision: 2, phase: 'ready' };
      },
      finish: async (_id, discards) => {
        calls.push('finish');
        submitted = discards;
        return { ...view, revision: 3, phase: 'exiting' };
      },
      force: async () => {
        throw new Error('no force was chosen');
      },
      cancel: async () => {
        throw new Error('no cancellation was chosen');
      },
    },
    {
      begin: b.editor.beginQuit,
      cancel: b.editor.cancelQuit,
      choose: (id, key, choice) => b.editor.chooseQuit(id, key, choice, b.snapshot(key, 'mine\n')),
      protect: async (id) => {
        calls.push('protect');
        return b.editor.prepareQuit(id, (key) => b.snapshot(key, 'mine\n'));
      },
      discards: (id) => b.editor.quitDiscards(id, (key) => b.snapshot(key, 'mine\n')),
      resume: () => {},
    },
    () => {},
  );
  client.show(view);
  await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));

  await client.confirm();

  assert.deepEqual(
    calls,
    ['protect', 'confirm', 'protect', 'finish'],
    'resource stop and host exit each follow a current completed buffer barrier',
  );
  assert.deepEqual(
    submitted,
    [{ workspaceId: 'w1', target: '/ws/a.ts', revision: null }],
    'Host receives the explicit discard',
  );
  assert.deepEqual(b.calls.drops, [], 'only the Host may apply this discard');
  assert.equal(b.last().tabs.length, 1);
});

async function quitting() {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  let snapshot = b.snapshot('/ws/a.ts', 'mine\n');
  const calls: string[] = [];
  const states: Array<{ view: QuitView; busy: boolean; problem?: string }> = [];
  const view: QuitView = {
    revision: 1,
    id: 'quit-1',
    phase: 'review',
    resources: [],
    problems: [],
  };
  const results = {
    confirm: async (): Promise<QuitView> => ({
      ...view,
      revision: 2,
      phase: 'pending',
    }),
    finish: async (): Promise<QuitView> => ({
      ...view,
      revision: 3,
      phase: 'exiting',
    }),
    force: async (): Promise<QuitView> => ({
      ...view,
      revision: 4,
      phase: 'exiting',
    }),
    cancel: async (): Promise<QuitView> => ({
      ...view,
      revision: 5,
      id: null,
      phase: 'idle',
    }),
  };
  const client = followQuit(
    {
      read: async () => view,
      confirm: async () => {
        calls.push('confirm');
        return results.confirm();
      },
      finish: async () => {
        calls.push('finish');
        return results.finish();
      },
      force: async () => {
        calls.push('force');
        return results.force();
      },
      cancel: async () => {
        calls.push('cancel');
        return results.cancel();
      },
    },
    {
      begin: b.editor.beginQuit,
      cancel: b.editor.cancelQuit,
      choose: (id, key, choice) => b.editor.chooseQuit(id, key, choice, snapshot),
      protect: async (id) => {
        calls.push('protect');
        return b.editor.prepareQuit(id, () => snapshot);
      },
      discards: (id) => b.editor.quitDiscards(id, () => snapshot),
      resume: () => {
        calls.push('resume');
      },
    },
    (state) => states.push(state),
  );
  client.show(view);
  return {
    b,
    calls,
    states,
    results,
    client,
    view,
    edit: () => {
      snapshot = b.snapshot('/ws/a.ts', 'latest\n', 3);
      b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, {
        revision: 3,
        eol: 'lf',
      });
    },
    last: () => states.at(-1)!,
  };
}

test('the final quit barrier cancels a delayed draft and suppresses new debounce writes until returning', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const timers = new Set<() => void>();
  const drafts = delayDrafts(
    (key) => {
      void b.editor.persist(key, b.snapshot(key, 'mine\n'));
    },
    (work) => {
      timers.add(work);
      return () => {
        timers.delete(work);
      };
    },
  );
  drafts.queue('/ws/a.ts');
  b.editor.beginQuit('quit-1');
  await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));

  drafts.pause();
  assert.equal(timers.size, 0, 'the final quit barrier must cancel an already scheduled debounce');
  assert.equal(await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n')), true);
  drafts.queue('/ws/a.ts');
  for (const work of [...timers]) work();
  await new Promise<void>((resolve) => setImmediate(resolve));

  assert.equal(
    b.calls.puts.length,
    0,
    'a late debounce must not resurrect explicitly discarded content after the final barrier',
  );
  drafts.resume(['/ws/a.ts']);
  for (const work of [...timers]) work();
  await new Promise<void>((resolve) => setImmediate(resolve));
  assert.equal(b.calls.puts.length, 1, 'returning keeps the existing dirty buffer eligible for normal recovery drafts');
});

test('pending quit leaves the real buffer usable and requires a second explicit force choice', async () => {
  const q = await quitting();
  await q.b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', q.b.snapshot('/ws/a.ts', 'mine\n'));

  await q.client.confirm();

  assert.equal(q.last().view.phase, 'pending');
  assert.deepEqual(q.calls, ['protect', 'confirm', 'resume'], 'a stop timeout cannot itself force the host exit');
  q.edit();
  await q.client.force();
  assert.equal(q.calls.includes('force'), false, 'new edits require their own decision before a forced exit');
  await q.client.choose('/ws/a.ts', 'discard');
  await q.client.force();
  assert.equal(q.calls.filter((call) => call === 'force').length, 1);
  assert.equal(q.b.last().tabs.length, 1);
});

test('force is only a second choice after unresolved stop', async () => {
  const q = await quitting();
  await q.client.choose('/ws/a.ts', 'discard');
  await q.client.force();
  assert.equal(q.calls.includes('force'), false, 'force is only a second choice after unresolved stop');
  assert.equal(q.last().view.phase, 'review');
});

test('committing or exiting cannot be canceled through a stale UI action', async () => {
  for (const phase of ['committing', 'exiting'] as const) {
    const q = await quitting();
    q.client.show({ ...q.view, revision: 2, phase });
    await q.client.cancel();
    assert.equal(
      q.calls.includes('cancel'),
      false,
      'committing or exiting cannot be canceled through a stale UI action',
    );
    assert.equal(q.last().view.phase, phase);
  }
});

test('a pending cancellation invalidates the earlier confirm before its acknowledgement', async () => {
  const q = await quitting();
  await q.client.choose('/ws/a.ts', 'discard');
  const confirmed = deferred<QuitView>();
  const canceled = deferred<QuitView>();
  q.results.confirm = () => confirmed.promise;
  q.results.cancel = () => canceled.promise;
  const stopping = q.client.confirm();
  while (!q.calls.includes('confirm')) await new Promise<void>((resolve) => setImmediate(resolve));
  const canceling = q.client.cancel();
  while (!q.calls.includes('cancel')) await new Promise<void>((resolve) => setImmediate(resolve));
  confirmed.resolve({ ...q.view, revision: 2, phase: 'ready' });
  await stopping;
  const finishedBeforeAck = q.calls.includes('finish');
  canceled.resolve({ ...q.view, revision: 5, id: null, phase: 'idle' });
  await canceling;

  assert.equal(
    finishedBeforeAck,
    false,
    'a pending cancellation invalidates the earlier confirm before its acknowledgement',
  );
  assert.equal(q.b.last().tabs.length, 1);
  assert.equal(q.last().view.phase, 'idle');
});

test('duplicate quit confirmation during an ongoing stop does not issue a second host stop', async () => {
  const q = await quitting();
  await q.client.choose('/ws/a.ts', 'discard');
  const confirmed = deferred<QuitView>();
  q.results.confirm = () => confirmed.promise;
  const first = q.client.confirm();
  while (!q.calls.includes('confirm')) await new Promise<void>((resolve) => setImmediate(resolve));
  const second = q.client.confirm();
  confirmed.resolve({ ...q.view, revision: 2, phase: 'pending' });
  await Promise.all([first, second]);
  assert.equal(
    q.calls.filter((call) => call === 'confirm').length,
    1,
    'a duplicate confirmation must not issue a second host stop',
  );
});

test('cancel during resource stop ignores its late ready result and never commits the host exit', async () => {
  const q = await quitting();
  const pending = Promise.withResolvers<QuitView>();
  q.results.confirm = () => pending.promise;
  await q.b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', q.b.snapshot('/ws/a.ts', 'mine\n'));
  const stopping = q.client.confirm();
  while (!q.calls.includes('confirm')) await new Promise<void>((resolve) => setImmediate(resolve));

  await q.client.cancel();
  pending.resolve({ ...q.view, revision: 6, phase: 'ready' });
  await stopping;

  assert.equal(q.last().view.phase, 'idle');
  assert.equal(q.b.last().quit, undefined);
  assert.equal(q.calls.includes('finish'), false, 'returning to the app wins over an earlier stop completion');
  assert.equal(q.b.last().tabs.length, 1);
});

test('quit snapshots and late actions cannot move a newer authoritative attempt backwards', async () => {
  const q = await quitting();
  q.client.show({ ...q.view, revision: 3, phase: 'pending' });
  await q.client.refresh();
  assert.equal(q.last().view.phase, 'pending', 'a late initial snapshot must not overwrite a newer event');
  const pending = Promise.withResolvers<QuitView>();
  q.results.force = () => pending.promise;
  await q.client.choose('/ws/a.ts', 'discard');
  const forcing = q.client.force();
  while (!q.calls.includes('force')) await new Promise<void>((resolve) => setImmediate(resolve));
  q.client.show({ ...q.view, revision: 4, phase: 'idle', id: null });
  q.client.show({ ...q.view, revision: 5, id: 'quit-2' });
  pending.resolve({ ...q.view, revision: 6, phase: 'exiting' });
  await forcing;

  assert.equal(q.last().view.id, 'quit-2');
  assert.equal(q.last().busy, false, 'an old operation cannot leave the next attempt blocked');
  assert.equal(q.b.last().quit?.id, 'quit-2');
});

test('a refused quit command restores editing and a pending attempt cannot be confirmed twice', async () => {
  const q = await quitting();
  await q.client.choose('/ws/a.ts', 'discard');
  q.results.confirm = async () => {
    throw new Error('synthetic host refusal');
  };

  await q.client.confirm();

  assert.match(q.last().problem!, /synthetic host refusal/);
  assert.equal(q.calls.at(-1), 'resume', 'a failed host command must not leave the editor frozen');
  q.client.show({ ...q.view, revision: 2, phase: 'pending' });
  const confirmations = q.calls.filter((call) => call === 'confirm').length;
  await q.client.confirm();
  assert.equal(
    q.calls.filter((call) => call === 'confirm').length,
    confirmations,
    'the pending state requires return or the explicit second force action',
  );
});

test('a refused quit cancellation stays visible without an unhandled rejection or a stale acknowledgement', async () => {
  const q = await quitting();
  q.results.cancel = async () => {
    throw new Error('synthetic cancellation record failure');
  };
  await assert.doesNotReject(q.client.cancel());
  assert.equal(q.last().view.phase, 'review');
  assert.match(q.last().problem!, /synthetic cancellation record failure/);
  assert.equal(q.last().busy, false);

  const pending = Promise.withResolvers<QuitView>();
  q.results.cancel = () => pending.promise;
  const canceling = q.client.cancel();
  q.client.show({ ...q.view, revision: 2, id: null, phase: 'idle' });
  q.client.show({ ...q.view, revision: 3, id: 'quit-2' });
  pending.resolve({ ...q.view, revision: 4, id: null, phase: 'idle' });
  await canceling;
  assert.equal(q.last().view.id, 'quit-2', 'the old cancellation response belongs only to its original attempt');
});

test('a quit save handles the current snapshot without closing the buffer before the app exits', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.results.save = () => {
    b.disk.set('/ws/a.ts', present(v('latest')));
    return { outcome: 'saved', version: v('latest') };
  };
  b.editor.beginQuit('quit-1');

  const handled = await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'save', b.snapshot('/ws/a.ts', 'latest\n'));

  assert.equal(b.calls.saves[0]?.text, 'latest\n', 'the explicit quit choice must save the current snapshot');
  assert.equal(handled, true);
  assert.equal(b.last().tabs.length, 1, 'canceling the later quit confirmation keeps the real buffer available');
  assert.equal(isDirty(b.tab('/ws/a.ts')), false);
});

test('final quit waits for an earlier draft write without deleting it while quit can still be canceled', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<void>();
  b.results.put = () => pending.promise;
  const writing = b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.beginQuit('quit-1');
  assert.equal(await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n')), true);
  let finished = false;
  const preparing = b.editor
    .prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n'))
    .then((result) => {
      finished = true;
      return result;
    });
  await new Promise<void>((resolve) => setImmediate(resolve));
  const returnedEarly = finished;
  pending.resolve();
  await writing;

  assert.equal(returnedEarly, false, 'final quit cannot proceed while the earlier write is still pending');
  assert.equal(await preparing, true);
  assert.deepEqual(b.calls.drops, [], 'the already durable draft is still available when a later quit can be canceled');
  assert.equal(b.tab('/ws/a.ts').drafted !== undefined, true);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true, 'discard is a quit choice, not a fabricated disk save');
});

test('a newer edit makes an in-flight quit save require another decision', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'first\n'));
  const pending = Promise.withResolvers<void>();
  b.results.save = async () => {
    await pending.promise;
    return { outcome: 'saved', version: v('first') };
  };
  b.editor.beginQuit('quit-1');
  const choosing = b.editor.chooseQuit('quit-1', '/ws/a.ts', 'save', b.snapshot('/ws/a.ts', 'first\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, {
    revision: 3,
    eol: 'lf',
  });
  pending.resolve();

  assert.equal(await choosing, false, 'the old choice does not handle the new content');
  assert.equal(b.last().quit?.choices['/ws/a.ts'], undefined);
  assert.equal(b.tab('/ws/a.ts').current?.revision, 3);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('an explicit quit discard does not require writing the discarded content as a new draft', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.beginQuit('quit-1');
  await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));
  b.results.put = async () => {
    throw new Error('synthetic disk full');
  };

  assert.equal(
    await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n')),
    true,
    'discard does not depend on an unnecessary new draft write',
  );
  assert.equal(b.calls.puts.length, 0);
  assert.equal(b.calls.saves.length, 0);
});

test('quit buffer approvals expire on new content, model generations, attempts, and cancellation', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.beginQuit('quit-1');
  await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));
  b.editor.beginQuit('quit-1');
  assert.equal(
    await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n')),
    true,
    'a repeated request keeps its choices',
  );
  assert.equal(
    await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n', -1)),
    false,
    'a missing model is not current',
  );
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'crlf' });
  assert.equal(await b.editor.prepareQuit('quit-1', (key) => ({ ...b.snapshot(key, 'new\n', 3), eol: 'crlf' })), false);
  await b.editor.reload('/ws/a.ts');
  b.editor.loaded('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 1, eol: 'lf' });
  b.edit('/ws/a.ts');
  assert.equal(
    await b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n')),
    false,
    'the same revision in a new model is another buffer',
  );
  b.editor.beginQuit('quit-2');
  assert.equal(await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n')), false);
  assert.equal(await b.editor.prepareQuit('quit-2', (key) => b.snapshot(key, 'mine\n')), false);
  b.editor.cancelQuit();
  assert.equal(await b.editor.prepareQuit('quit-2', (key) => b.snapshot(key, 'mine\n')), false);
  assert.equal(b.last().tabs.length, 1);
});

test('cancelled quit buffer work cannot approve a later attempt', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<void>();
  b.results.put = () => pending.promise;
  const writing = b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.editor.beginQuit('quit-1');
  await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));
  const preparing = b.editor.prepareQuit('quit-1', (key) => b.snapshot(key, 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.cancelQuit();
  b.editor.beginQuit('quit-2');
  pending.resolve();
  await writing;

  assert.equal(await preparing, false);
  assert.deepEqual(b.last().quit?.choices, {});
  assert.equal(
    b.editor.quitDiscards('quit-2', (key) => b.snapshot(key, 'mine\n')),
    undefined,
  );
  assert.equal(b.last().tabs.length, 1);
});

test('the final quit buffer barrier refuses to proceed after an in-flight draft fails or the buffer changes', async () => {
  for (const change of ['failure', 'edit'] as const) {
    const b = await attached();
    await b.load(file('/ws/a.ts'));
    b.edit('/ws/a.ts');
    await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'durable\n'));
    b.editor.beginQuit('quit-1');
    await b.editor.chooseQuit('quit-1', '/ws/a.ts', 'discard', b.snapshot('/ws/a.ts', 'mine\n'));
    const pending = Promise.withResolvers<void>();
    b.results.put = async () => {
      await pending.promise;
      if (change === 'failure') throw new Error('synthetic pending draft failure');
    };
    let current = b.snapshot('/ws/a.ts', 'mine\n');
    const writing = b.editor.persist('/ws/a.ts', current);
    const preparing = b.editor.prepareQuit('quit-1', () => current);
    await new Promise<void>((resolve) => setImmediate(resolve));
    if (change === 'edit') {
      current = b.snapshot('/ws/a.ts', 'newer\n', 3);
      b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, {
        revision: 3,
        eol: 'lf',
      });
    }
    pending.resolve();
    await writing;

    assert.equal(await preparing, false);
    assert.equal(b.last().tabs.length, 1);
    assert.equal(isDirty(b.tab('/ws/a.ts')), true);
    assert.deepEqual(b.calls.drops, []);
    if (change === 'failure') assert.equal(b.tab('/ws/a.ts').drafted !== undefined, true);
    else assert.equal(b.tab('/ws/a.ts').current?.revision, 3);
  }
});

test('a draft already being written cannot return after the buffer has been saved', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<void>();
  b.results.put = () => pending.promise;
  const writing = b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));

  const saving = b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  pending.resolve();
  await Promise.all([writing, saving]);

  assert.deepEqual(b.calls.drops, ['/ws/a.ts'], 'the earlier draft must be deleted after its write completes');
  assert.equal(b.tab('/ws/a.ts').drafted, undefined, 'saved content must not return as a recovered draft');
});

test('an edit made while the close choice is saving remains open for another decision', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<SaveOutcome>();
  b.results.save = () => pending.promise;
  b.editor.close('/ws/a.ts');
  const closing = b.editor.resolveClose('save', b.snapshot('/ws/a.ts', 'first\n'));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'lf' });
  pending.resolve({ outcome: 'saved', version: v('first') });
  await closing;

  assert.equal(b.last().tabs.length, 1, 'the later edit must not be discarded by the earlier save choice');
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.equal(b.last().closing, '/ws/a.ts', 'the current content needs a new choice');
});

test('saving an older revision keeps the newer draft already committed during the save', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<SaveOutcome>();
  b.results.save = () => pending.promise;
  const saving = b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'first\n'));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'lf' });
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'latest\n', 3));
  pending.resolve({ outcome: 'saved', version: v('first') });
  await saving;

  assert.deepEqual(b.calls.drops, [], 'saving an earlier version must not delete the current draft');
  assert.equal(b.tab('/ws/a.ts').drafted !== undefined, true);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('a draft deletion failure keeps the buffer open for either explicit close choice', async () => {
  for (const choice of ['save', 'discard'] as const) {
    const b = await attached();
    await b.load(file('/ws/a.ts'));
    b.edit('/ws/a.ts');
    await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
    b.results.drop = async () => {
      throw new Error('synthetic draft deletion failure');
    };
    b.editor.close('/ws/a.ts');

    await b.editor.resolveClose(choice, b.snapshot('/ws/a.ts', 'mine\n'));

    assert.equal(b.last().tabs.length, 1, 'a failed deletion must keep the content available');
    assert.equal(b.tab('/ws/a.ts').drafted !== undefined, true, 'the draft has not actually been deleted');
    assert.match(b.last().notice!.text, /synthetic draft deletion failure/);
  }
});

test('an edit made while a close discard waits for draft deletion needs another decision', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'first\n'));
  const pending = Promise.withResolvers<void>();
  b.results.drop = () => pending.promise;
  b.editor.close('/ws/a.ts');
  const closing = b.editor.resolveClose('discard', b.snapshot('/ws/a.ts', 'first\n'));
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'lf' });
  pending.resolve();
  await closing;

  assert.equal(b.last().tabs.length, 1, 'the earlier discard must not delete edits made while it was waiting');
  assert.equal(b.tab('/ws/a.ts').current?.revision, 3);
  assert.equal(b.last().closing, '/ws/a.ts', 'the latest content needs another explicit choice');
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('an older close save cannot remove a different model created while it was waiting', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const pending = Promise.withResolvers<SaveOutcome>();
  b.results.save = () => pending.promise;
  b.editor.close('/ws/a.ts');
  const closing = b.editor.resolveClose('save', b.snapshot('/ws/a.ts', 'first\n'));
  await b.editor.reload('/ws/a.ts');
  const generation = b.tab('/ws/a.ts').generation;
  b.editor.loaded('/ws/a.ts', generation, { revision: 2, eol: 'lf' });
  b.disk.set('/ws/a.ts', present(v('first')));
  pending.resolve({ outcome: 'saved', version: v('first') });
  await closing;

  assert.equal(b.last().tabs.length, 1, 'the old close decision does not apply to a newly created model');
  assert.equal(b.tab('/ws/a.ts').generation, generation);
});

test('an unsaved buffer is kept as a draft with its base version, and the draft goes once it is saved', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');

  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  assert.deepEqual(b.calls.puts[0], {
    workspaceId: 'w1',
    path: '/ws/a.ts',
    target: '/ws/a.ts',
    base: v('aaa'),
    encoding: 'utf8',
    eol: 'lf',
    text: 'mine\n',
  });

  await b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
});

test('undoing back to the saved text drops the draft; a clean tab never writes one', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'a\n', 1));
  assert.deepEqual(b.calls.puts, []);
  assert.deepEqual(b.calls.drops, [], 'nothing to drop yet');

  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 1, eol: 'lf' });
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'a\n', 1));

  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
});

test('a draft that cannot be kept is reported: the buffer would not survive a forced exit', async () => {
  const b = await attached();
  b.results.put = async () => {
    throw new Error('disk full');
  };
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');

  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));

  assert.match(b.last().notice!.text, /没能保存为草稿.*disk full/);
});

const draft = (target: string, disk: DiskState, body = 'mine\n'): RecoveredDraft => ({
  path: target,
  target,
  savedAt: 1,
  content: { state: 'intact', file: file(target, v('aaa'), body) },
  disk,
});

const damagedDraft = (target: string, detail: string): RecoveredDraft => ({
  path: target,
  target,
  savedAt: 1,
  content: { state: 'damaged', detail },
  disk: present(v('aaa')),
});

test('a recovery answered after switching Workspace cannot import old buffers or replace the current recovery material', async () => {
  const b = bench();
  const old = deferred<RecoveredDraft[]>();
  b.results.recover = async (workspace) =>
    workspace === 'w1' ? old.promise : [damagedDraft('/other/b.ts', 'current damage')];
  const recovering = b.editor.attach('w1');
  await b.editor.attach('w2');
  old.resolve([draft('/ws/old.ts', present(v('aaa'))), damagedDraft('/ws/bad.ts', 'old damage')]);
  await recovering;
  assert.deepEqual(b.last().tabs, [], 'a late recovery must not import another Workspace buffer');
  assert.deepEqual(
    recoveryView(b.last()).items.map((i) => i.target),
    ['/other/b.ts'],
  );

  const failed = deferred<RecoveredDraft[]>();
  b.results.recover = async (workspace) => (workspace === 'w1' ? failed.promise : []);
  const failing = b.editor.attach('w1');
  await b.editor.attach('w2');
  failed.reject(new Error('old store failure'));
  await failing;
  assert.equal(recoveryView(b.last()).shown, false, 'an obsolete recovery error must not replace the current view');
});

test('discarding damaged recovery material keeps its owner and cannot remove a newer Workspace question', async () => {
  const b = bench();
  b.results.recover = async () => [damagedDraft('/shared/a.ts', 'damage')];
  await b.editor.attach('w1');
  const dropped = deferred<void>();
  b.results.drop = () => dropped.promise;
  const discarding = b.editor.discardDraft('/shared/a.ts');
  await b.editor.attach('w2');
  dropped.resolve();
  await discarding;
  assert.deepEqual(b.calls.dropOwners, ['w1']);
  assert.deepEqual(
    recoveryView(b.last()).items.map((i) => i.target),
    ['/shared/a.ts'],
    'the late deletion of old material must not dismiss another Workspace recovery item',
  );
});

test('after a forced exit, drafts come back as unsaved recovered tabs without writing the disk', async () => {
  const b = bench();
  b.results.recover = async () => [
    draft('/ws/same.ts', present(v('aaa'))),
    draft('/ws/newer.ts', present(v('bbb'))),
    draft('/ws/gone.ts', { state: 'deleted' }),
  ];

  await b.editor.attach('w1');

  assert.deepEqual(b.calls.recovers, ['w1']);
  for (const key of ['/ws/same.ts', '/ws/newer.ts', '/ws/gone.ts']) {
    assert.equal(b.tab(key).recovered, true);
    assert.equal(isDirty(b.tab(key)), true, 'recovered content is unsaved');
  }
  assert.equal(b.tab('/ws/same.ts').external, undefined);
  assert.deepEqual(b.tab('/ws/newer.ts').external, { kind: 'changed', disk: v('bbb') });
  assert.deepEqual(b.tab('/ws/gone.ts').external, { kind: 'deleted' });
  assert.equal(tabsView(b.last())[0]!.mark, '未保存的恢复内容');
  assert.deepEqual([b.calls.saves, b.calls.saveAs], [[], []], 'nothing is written');
  await b.editor.attach('w2');
  await b.editor.persist('/ws/same.ts', b.snapshot('/ws/same.ts', 'edited after recovery\n'));
  assert.equal(
    b.calls.puts.at(-1)?.workspaceId,
    'w1',
    'a recovered buffer keeps the Workspace that supplied its draft',
  );
});

test('damaged or unreadable recovery material is shown, not silently skipped', async () => {
  const b = bench();
  b.results.recover = async () => [
    {
      path: '/ws/a.ts',
      target: '/ws/a.ts',
      savedAt: 1,
      content: { state: 'damaged', detail: '摘要不符' },
      disk: present(v('aaa')),
    },
  ];
  await b.editor.attach('w1');

  assert.deepEqual(b.last().tabs, []);
  const view = recoveryView(b.last());
  assert.match(view.items[0]!.text, /a\.ts.*已损坏.*摘要不符/);
  await b.editor.discardDraft('/ws/a.ts');
  assert.deepEqual(b.calls.drops, ['/ws/a.ts']);
  assert.deepEqual(recoveryView(b.last()).items, []);

  const failing = bench();
  failing.results.recover = async () => {
    throw new Error('no such table: buffer_draft');
  };
  await failing.editor.attach('w1');
  assert.match(recoveryView(failing.last()).error!, /无法读取恢复内容.*no such table/);
});

// —— 发送任务的未保存门控 ——

test('without unsaved buffers a task is sent without asking', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));

  assert.equal(b.editor.askSend(), true);
  assert.equal(b.last().sendGate, undefined);
  assert.deepEqual(b.calls.decisions, []);
});

test('with unsaved buffers sending waits for a choice; cancelling records the decision and sends nothing', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');

  assert.equal(b.editor.askSend(), false);
  assert.deepEqual(sendGateView(b.last())!.files, [{ key: '/ws/a.ts', name: 'a.ts' }]);

  assert.equal(await b.editor.resolveSend('cancel', (key) => b.snapshot(key, 'mine\n')), false);
  assert.deepEqual(b.calls.decisions[0], {
    workspaceId: 'w1',
    choice: 'cancel',
    files: [{ target: '/ws/a.ts', base: 'aaa' }],
  });
  assert.deepEqual(b.calls.saves, []);
  assert.equal(b.last().sendGate, undefined);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true, 'nothing is saved or discarded');
});

test('using only the disk version sends, keeps the buffer and keeps saying the task did not include it', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.askSend();

  assert.equal(await b.editor.resolveSend('diskOnly', (key) => b.snapshot(key, 'mine\n')), true);

  assert.equal(b.calls.decisions[0]!.choice, 'diskOnly');
  assert.deepEqual(b.calls.saves, []);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.match(statusItems(b.tab('/ws/a.ts'), 'TypeScript', 'typescript').join(' '), /任务只用了磁盘版本/);
});

test('saving before sending saves every unsaved buffer under the recorded decision', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  b.edit('/ws/a.ts');
  b.edit('/ws/b.ts');
  b.editor.askSend();

  assert.equal(await b.editor.resolveSend('save', (key) => b.snapshot(key, `mine ${key}\n`)), true);

  assert.deepEqual(
    b.calls.saves.map((s) => [s.target, s.decision]),
    [
      ['/ws/a.ts', 'd1'],
      ['/ws/b.ts', 'd1'],
    ],
  );
  assert.equal(b.last().sendGate, undefined);
});

test('a save that fails before sending does not send and keeps the gate open with the reason', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.results.save = () => ({ outcome: 'conflict', conflict: { kind: 'changed', current: v('bbb') } });
  b.editor.askSend();

  assert.equal(await b.editor.resolveSend('save', (key) => b.snapshot(key, 'mine\n')), false);

  assert.match(b.last().sendGate!.problem!, /没有发送/);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('a decision that cannot be recorded sends nothing and saves nothing', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.results.decision = async () => {
    throw new Error('store locked');
  };
  b.editor.askSend();

  assert.equal(await b.editor.resolveSend('save', (key) => b.snapshot(key, 'mine\n')), false);

  assert.deepEqual(b.calls.saves, []);
  assert.match(b.last().sendGate!.problem!, /store locked/);
});

test('sending in a Workspace gates only its own buffers and records no other Workspace files', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.attach('w2');
  assert.equal(b.editor.askSend(), true, 'an old Workspace buffer must not gate a new Workspace task');
  await b.load(file('/other/b.ts'));
  b.edit('/other/b.ts');
  assert.equal(b.editor.askSend(), false);
  assert.deepEqual(
    sendGateView(b.last())!.files.map((f) => f.key),
    ['/other/b.ts'],
  );
  await b.editor.resolveSend('diskOnly', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(b.calls.decisions[0], {
    workspaceId: 'w2',
    choice: 'diskOnly',
    files: [{ target: '/other/b.ts', base: 'aaa' }],
  });
  assert.equal(b.tab('/ws/a.ts').diskOnly, undefined, 'the old buffer must keep its independent send status');
});

test('a send decision answered after changing Workspace neither saves old files nor sends into the new selection', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const decision = deferred<string>();
  b.results.decision = () => decision.promise;
  const sent: string[] = [];
  await b.editor.send(async () => {
    sent.push('old task');
  });
  const choosing = b.editor.resolveSend('save', (key) => b.snapshot(key, 'mine\n'));
  await b.editor.attach('w2');
  decision.resolve('old-decision');
  assert.equal(await choosing, false);
  assert.deepEqual(b.calls.saves, [], 'an obsolete decision must not save or attach its id to new Workspace work');
  assert.deepEqual(sent, []);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('a send choice cannot approve a newly reopened buffer while an earlier file is being saved', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  b.edit('/ws/a.ts');
  b.edit('/ws/b.ts');
  const written = deferred<SaveOutcome>();
  b.results.save = () => written.promise;
  const sent: string[] = [];
  await b.editor.send(async () => {
    sent.push('task');
  });
  const choosing = b.editor.resolveSend('save', (key) => b.snapshot(key, 'mine\n'));
  // 决定登记完成且第一份保存已经交出，再替换其后的缓冲。
  await new Promise<void>((resolve) => setImmediate(resolve));
  b.editor.close('/ws/b.ts');
  await b.editor.resolveClose('discard', b.snapshot(b.last().closing ?? '', 'mine\n'));
  await b.load(file('/ws/b.ts'));
  b.edit('/ws/b.ts');
  written.resolve({ outcome: 'saved', version: v('saved') });
  assert.equal(await choosing, false, 'the recorded choice must not approve a different buffer instance');
  assert.deepEqual(sent, []);
  assert.equal(isDirty(b.tab('/ws/b.ts')), true);
});

test('save-as from a send gate cannot record another Workspace buffer as a current-Workspace decision', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.attach('w2');
  await b.editor.gateSaveAs('/ws/a.ts');
  assert.deepEqual(b.calls.decisions, [], 'a send choice must not relabel another Workspace buffer');
  assert.equal(b.last().savingAs, undefined);
});

// —— 宿主写入前的未保存门控 ——

const asked = (files = [{ target: '/ws/a.ts', base: 'aaa' }]) => ({
  kind: 'asked' as const,
  request: { id: 'g1', workspaceId: 'w1', runId: 'r1', files },
});

test('a host write over an unsaved buffer waits for the user and never chooses on its own', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');

  b.editor.gateEvent(asked());

  assert.deepEqual(hostGateView(b.last())!.files, ['a.ts']);
  assert.equal(hostGateView(b.last())!.run, 'Run r1');
  assert.deepEqual(b.calls.answers, [], 'no answer without a choice');
  b.editor.gateEvent({ kind: 'asked', request: { id: 'g2', workspaceId: 'other', runId: null, files: [] } });
  assert.equal(b.last().hostGate!.request.id, 'g1', 'other workspaces are ignored');
});

test('save and continue saves under the request before answering; a failed save does not answer', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.gateEvent(asked());
  b.results.save = () => ({ outcome: 'conflict', conflict: { kind: 'deleted' } });

  await b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(b.calls.answers, []);
  assert.match(b.last().hostGate!.problem!, /没有保存/);

  b.results.save = (request) => ({ outcome: 'saved', version: v(`saved:${request.text}`) });
  await b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'mine\n'));
  assert.equal(b.calls.saves.at(-1)!.decision, 'g1');
  assert.deepEqual(b.calls.answers, [['g1', 'save']]);
  assert.equal(b.last().hostGate, undefined);
});

test('discarding reloads the buffer from disk before answering; writing first keeps the buffer', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.gateEvent(asked());

  await b.editor.resolveHostGate('discard', (key) => b.snapshot(key, 'mine\n'));
  assert.equal(isDirty(b.tab('/ws/a.ts')), false);
  assert.deepEqual(b.calls.answers, [['g1', 'discard']]);

  // 重新读取后模型重建并报告载入，再编辑一次。
  b.editor.loaded('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 1, eol: 'lf' });
  b.edit('/ws/a.ts');
  b.editor.gateEvent(asked());
  await b.editor.resolveHostGate('writeFirst', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(b.calls.answers.at(-1), ['g1', 'writeFirst']);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
});

test('a host gate for one Workspace cannot save or discard a buffer owned by another Workspace', async () => {
  const b = await attached();
  await b.load(file('/shared/a.ts'));
  b.edit('/shared/a.ts');
  await b.editor.attach('w2');
  b.editor.gateEvent({
    kind: 'asked',
    request: { id: 'g2', workspaceId: 'w2', runId: null, files: [{ target: '/shared/a.ts', base: 'aaa' }] },
  });
  await b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'mine\n'));
  await b.editor.resolveHostGate('discard', (key) => b.snapshot(key, 'mine\n'));
  b.editor.gateEvent({
    kind: 'asked',
    request: { id: 'g3', workspaceId: 'w2', runId: null, files: [{ target: '/other/missing.ts', base: 'aaa' }] },
  });
  await b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(b.calls.answers, [], 'without its owned buffer the host request must keep waiting');
  assert.deepEqual(b.calls.saves, []);
  assert.equal(isDirty(b.tab('/shared/a.ts')), true, 'another Workspace buffer must not be discarded');
});

test('changing Workspace during a host-gate save stops before saving another buffer or answering the old request', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  b.edit('/ws/a.ts');
  b.edit('/ws/b.ts');
  const written = deferred<SaveOutcome>();
  b.results.save = () => written.promise;
  b.editor.gateEvent(
    asked([
      { target: '/ws/a.ts', base: 'aaa' },
      { target: '/ws/b.ts', base: 'aaa' },
    ]),
  );
  const choosing = b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'mine\n'));
  await b.editor.attach('w2');
  written.resolve({ outcome: 'saved', version: v('saved') });
  await choosing;
  assert.deepEqual(
    b.calls.saves.map((r) => r.target),
    ['/ws/a.ts'],
    'a decision from an old selection must not begin saving another buffer after the selection changed',
  );
  assert.deepEqual(b.calls.answers, []);
  assert.equal(isDirty(b.tab('/ws/b.ts')), true);
  await b.editor.resolveHostGate('discard', (key) => b.snapshot(key, 'mine\n'));
  assert.equal(isDirty(b.tab('/ws/b.ts')), true, 'the old request cannot discard while another Workspace is selected');
});

test('a disk check from an old Workspace cannot reload a new owner buffer at the same path and base', async () => {
  const b = await attached();
  await b.load(file('/shared/a.ts'));
  const checked = deferred<DiskState[]>();
  b.results.check = () => checked.promise;
  const checking = b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/shared/a.ts'] });
  b.editor.close('/shared/a.ts');
  await b.editor.attach('w2');
  await b.load(file('/shared/a.ts'));
  const freshGeneration = b.tab('/shared/a.ts').generation;
  checked.resolve([present(v('old-workspace-change'))]);
  await checking;
  assert.equal(
    b.tab('/shared/a.ts').generation,
    freshGeneration,
    'an obsolete check must not replace the new owner model',
  );
  assert.equal(b.calls.opens.length, 2);
});

test('a withdrawn host write closes its question', async () => {
  const b = await attached();
  b.editor.gateEvent({ kind: 'withdrawn', id: 'nothing-open' });
  await b.editor.resolveHostGate('save', (key) => b.snapshot(key, 'x'));
  assert.deepEqual(b.calls.answers, [], 'nothing to answer without a question');
  b.editor.gateEvent(asked());
  b.editor.gateEvent({ kind: 'withdrawn', id: 'another' });
  assert.equal(b.last().hostGate!.request.id, 'g1', 'only its own withdrawal closes it');

  b.editor.gateEvent({ kind: 'withdrawn', id: 'g1' });

  assert.equal(b.last().hostGate, undefined);
});

// —— 监听状态 ——

test('the watch state says when external changes are only found on save and resync', async () => {
  const b = await attached();

  b.editor.watchState({ state: 'unavailable', workspaceId: 'w1', detail: 'path not found' });
  assert.match(syncView(b.last().sync).text, /监听不可用.*path not found.*保存.*重新同步/);
  b.editor.watchState({ state: 'watching', workspaceId: 'w1' });
  assert.match(syncView(b.last().sync).text, /监听中/);
});

// —— 补测：门控接线、另存为的每种结果、其余外部状态 ——

test('a task waiting at the gate is sent only after a choice that allows it', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const sent: string[] = [];

  await b.editor.send(async () => void sent.push('task'));
  assert.equal(sent.length, 0, 'nothing is sent while the gate is open');
  await b.editor.resolveSend('cancel', (key) => b.snapshot(key, 'mine\n'));
  assert.equal(sent.length, 0);

  await b.editor.send(async () => void sent.push('task'));
  await b.editor.resolveSend('diskOnly', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(sent, ['task']);

  const clean = await attached();
  await clean.load(file('/ws/a.ts'));
  const direct: string[] = [];
  await clean.editor.send(async () => void direct.push('task'));
  assert.deepEqual(direct, ['task'], 'without unsaved buffers it is sent at once');
});

test('the gate decision that let a task through is handed to the send, and none without a gate', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const sent: (string | undefined)[] = [];

  await b.editor.send(async (decision) => void sent.push(decision));
  await b.editor.resolveSend('diskOnly', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(sent, ['d1'], 'the recorded decision goes with the turn it let through');

  const clean = await attached();
  await clean.load(file('/ws/a.ts'));
  const direct: (string | undefined)[] = [];
  await clean.editor.send(async (decision) => void direct.push(decision));
  assert.deepEqual(direct, [undefined]);
});

test('a workspace change restores its drafts and then follows the watch state, or says the watch failed', async () => {
  const b = bench();
  await b.editor.workspaceChanged('w1', async () => ({ state: 'watching', workspaceId: 'w1' }));
  assert.deepEqual(b.calls.recovers, ['w1']);
  assert.deepEqual(b.last().sync, { kind: 'watching' });

  await b.editor.workspaceChanged(undefined, async () => {
    throw new Error('host gone');
  });
  assert.deepEqual(b.last().sync, { kind: 'unavailable', detail: 'Error: host gone' });
  assert.deepEqual(b.calls.recovers, ['w1'], 'no workspace, nothing to restore');

  await b.editor.workspaceChanged(undefined, async () => ({ state: 'notWatching' }));
  assert.deepEqual(b.last().sync, { kind: 'idle' });
  assert.equal(syncView(b.last().sync).text, '');
  assert.equal(syncView(undefined).text, '');
});

test('save as from the send gate is recorded as that choice for that file', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.editor.askSend();

  await b.editor.gateSaveAs('/ws/a.ts');
  await b.editor.saveAs('copy.ts', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));

  assert.deepEqual(b.calls.decisions[0], {
    workspaceId: 'w1',
    choice: 'saveAs',
    files: [{ target: '/ws/a.ts', base: 'aaa' }],
  });
  assert.equal(b.calls.saveAs[0]!.decision, 'd1');
});

test('every save-as outcome other than saved has its own message and keeps the buffer', async () => {
  const outcomes: Array<[SaveAsOutcome, RegExp]> = [
    [{ outcome: 'outsideWorkspace', path: '/elsewhere/x' }, /\/elsewhere\/x 不在当前工作目录内/],
    [{ outcome: 'refused', reason: { kind: 'controlData' } }, /应用数据区/],
    [{ outcome: 'writeFailed', problem: { kind: 'other', detail: 'EFBIG' } }, /写入失败.*EFBIG.*可能不完整/],
  ];
  for (const [outcome, message] of outcomes) {
    const b = await attached();
    await b.load(file('/ws/a.ts'));
    b.edit('/ws/a.ts');
    b.results.saveAs = () => outcome;
    b.editor.startSaveAs('/ws/a.ts');
    await b.editor.saveAs('x', b.snapshot(b.last().savingAs?.key ?? '', 'mine\n'));
    assert.match(b.last().savingAs!.problem!, message);
    assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  }
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.results.saveAs = () => {
    throw new Error('ipc closed');
  };
  b.editor.startSaveAs('/ws/a.ts');
  await b.editor.saveAs('x', b.snapshot(b.last().savingAs?.key ?? '', 'a\n'));
  assert.match(b.last().savingAs!.problem!, /无法联系宿主.*ipc closed/);
  b.editor.cancelSaveAs();
  assert.equal(b.last().savingAs, undefined);
});

test('a path now leading elsewhere or a file that cannot be read is marked, and only save as is offered', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  b.disk.set('/ws/a.ts', { state: 'retargeted', now: '/ws/other.ts' });
  b.disk.set('/ws/b.ts', {
    state: 'unreadable',
    reason: { kind: 'unreadable', problem: { kind: 'permissionDenied', detail: 'EACCES' } },
  });

  await b.editor.fileEvent({ kind: 'resync', workspaceId: 'w1', cause: { kind: 'started' } });

  const retargeted = externalView(b.tab('/ws/a.ts'))!;
  assert.match(retargeted.text, /现在指向 \/ws\/other\.ts/);
  assert.deepEqual(retargeted.actions, ['saveAs']);
  const unreadable = externalView(b.tab('/ws/b.ts'))!;
  assert.match(unreadable.text, /读不到.*EACCES/);
  assert.deepEqual(unreadable.actions, ['saveAs']);
  assert.equal(tabsView(b.last())[0]!.mark, '磁盘已改变');
});

test('compare and workspace keys give the components only what they render', () => {
  const state: EditorState = {
    tabs: [],
    opening: false,
    comparing: { key: '/ws/a.ts', disk: file('/ws/a.ts', v('bbb'), 'theirs\n') },
  };
  assert.deepEqual(compareView(state), { key: '/ws/a.ts', text: 'theirs\n' });
  assert.equal(compareView({ tabs: [], opening: false }), undefined);
  assert.deepEqual(workspaceKey(undefined), { id: undefined, directory: '' });
  assert.deepEqual(workspaceKey({ workspace: { id: 'w1' }, directory: { state: 'available' } }), {
    id: 'w1',
    directory: 'available',
  });
  assert.equal(recoveryView({ tabs: [], opening: false }).shown, false);
  assert.equal(
    recoveryView({ tabs: [], opening: false, recovery: { damaged: [{ target: '/ws/a', detail: 'x' }] } }).shown,
    true,
  );
  const binary: EditorState = {
    tabs: [],
    opening: false,
    comparing: { key: '/ws/a.bin', disk: { ...file('/ws/a.bin'), content: { kind: 'binary' } } },
  };
  assert.deepEqual(compareView(binary), { key: '/ws/a.bin', text: '' });
  assert.equal(recoveryView({ tabs: [], opening: false, recovery: { damaged: [], error: 'x' } }).shown, true);
});

test('a recovered tab that is saved forgets its draft; duplicate and excess drafts do not add tabs', async () => {
  const b = bench();
  const many = Array.from({ length: 52 }, (_, i) => draft(`/ws/f${i}.ts`, present(v('aaa'))));
  b.results.recover = async () => [draft('/ws/f0.ts', present(v('aaa'))), ...many];
  await b.editor.attach('w1');
  assert.equal(b.last().tabs.length, 50, 'the tab limit holds for recovered tabs too');
  assert.equal(b.last().active, '/ws/f0.ts');

  await b.editor.save('/ws/f0.ts', b.snapshot('/ws/f0.ts', 'mine\n'));
  assert.deepEqual(b.calls.drops, ['/ws/f0.ts']);
  assert.equal(b.tab('/ws/f0.ts').recovered, undefined);
});

test('an event naming the link a tab was opened through checks that tab', async () => {
  const b = await attached();
  await b.load({ ...file('/ws/real.ts'), path: '/ws/link.ts' });

  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/link.ts'] });

  assert.deepEqual(b.calls.checks.at(-1), [{ path: '/ws/link.ts', target: '/ws/real.ts' }]);
});

test('a check answer that arrives after the tab started saving or moved to a new base is not applied', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  let answer!: (states: DiskState[]) => void;
  b.results.check = () => new Promise((resolve) => (answer = resolve));
  const checking = b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });
  b.results.check = async (now) => now;
  b.disk.set('/ws/a.ts', present(v('saved:mine\n')));
  await b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'mine\n'));
  answer([present(v('stale'))]);
  await checking;
  assert.equal(b.tab('/ws/a.ts').external, undefined, 'the answer was about the old base');

  b.editor.edited('/ws/a.ts', b.tab('/ws/a.ts').generation, { revision: 3, eol: 'lf' });
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  b.results.check = () => new Promise((resolve) => (answer = resolve));
  const again = b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/a.ts'] });
  let finish!: (o: SaveOutcome) => void;
  b.results.save = () => new Promise<SaveOutcome>((resolve) => (finish = resolve));
  const saving = b.editor.save('/ws/a.ts', b.snapshot('/ws/a.ts', 'more\n'));
  answer([present(v('stale'))]);
  await again;
  assert.equal(b.tab('/ws/a.ts').external, undefined, 'a tab being saved is not marked from an old check');
  b.results.check = async (now) => now;
  b.disk.set('/ws/a.ts', present(v('done')));
  finish({ outcome: 'saved', version: v('done') });
  await saving;
});

test('drafts are only kept for editable tabs of the current workspace', async () => {
  const before = bench();
  await before.load(file('/ws/a.ts'));
  before.edit('/ws/a.ts');
  await before.editor.persist('/ws/a.ts', before.snapshot('/ws/a.ts', 'mine\n'));
  assert.deepEqual(before.calls.puts, [], 'no workspace yet');

  const b = await attached();
  await b.load({
    ...file('/ws/ro.txt'),
    content: { kind: 'text', text: 'x', encoding: null, eol: 'lf', mixedEol: false, readOnly: { kind: 'undecodable' } },
  });
  b.edit('/ws/ro.txt');
  await b.editor.persist('/ws/ro.txt', b.snapshot('/ws/ro.txt', 'mine\n'));
  assert.deepEqual(b.calls.puts, [], 'a read-only tab has no draft');

  b.editor.startSaveAs('/ws/ro.txt');
  await b.editor.saveAs('copy.txt', b.snapshot(b.last().savingAs?.key ?? '', 'x'));
  assert.deepEqual(b.calls.saveAs, [], 'content without a reliable encoding is not saved as a new file');
  await b.editor.recreate('/ws/missing.ts', b.snapshot('/ws/missing.ts', 'x'));
  assert.deepEqual(b.calls.saveAs, []);
});

test('saving as the path of another open tab replaces that tab, and closes a comparison of the moved tab', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  await b.load(file('/ws/b.ts'));
  await b.load(file('/ws/c.ts'));
  b.disk.set('/ws/b.ts', { state: 'deleted' });
  await b.editor.fileEvent({ kind: 'changed', workspaceId: 'w1', paths: ['/ws/b.ts'] });
  b.files.set('/ws/a.ts', file('/ws/a.ts', v('aaa'), 'a\n'));
  await b.editor.compare('/ws/a.ts');

  b.editor.startSaveAs('/ws/a.ts');
  await b.editor.saveAs('b.ts', b.snapshot(b.last().savingAs?.key ?? '', 'a\n', 1));

  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/b.ts', '/ws/c.ts'],
  );
  assert.equal(b.last().comparing, undefined);

  await b.editor.compare('/ws/c.ts');
  b.files.set('/ws/b.ts', file('/ws/b.ts', v('x')));
  await b.editor.reload('/ws/b.ts');
  assert.equal(b.last().comparing?.key, '/ws/c.ts', 'reloading another tab keeps the comparison');
  await b.editor.reload('/ws/c.ts');
  assert.equal(b.last().comparing, undefined, 'reloading the compared tab ends the comparison');
});

// —— 票 52：导航、文件树中的改名与删除 ——

test('navigating opens the file and moves the cursor to the position, again on each navigation', async () => {
  const b = await attached();
  b.files.set('src/a.ts', file('/ws/src/a.ts'));

  await b.editor.navigate('src/a.ts', { line: 3, column: 5 });
  assert.equal(b.last().active, '/ws/src/a.ts');
  assert.deepEqual(b.last().reveal, { key: '/ws/src/a.ts', line: 3, column: 5, seq: 1 });

  await b.editor.navigate('src/a.ts', { line: 3, column: 5 });
  assert.equal(b.last().reveal?.seq, 2, 'the same place can be revealed again');
  assert.equal(b.last().tabs.length, 1, 'one tab per real file');
});

test('navigating to an open tab checks the disk again first', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.files.set('/ws/a.ts', file('/ws/a.ts', v('bbb'), 'theirs\n'));

  await b.editor.navigate('/ws/a.ts', { line: 1, column: 1 });

  assert.deepEqual(b.calls.checks.at(-1), [{ path: '/ws/a.ts', target: '/ws/a.ts' }]);
  assert.deepEqual(b.tab('/ws/a.ts').base, v('bbb'), 'a clean tab changed on disk is read again before moving');
  assert.equal(b.last().reveal?.key, '/ws/a.ts');
});

test('opening from the tree without a position checks an open tab again and leaves the cursor where it was', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  b.disk.set('/ws/a.ts', present(v('bbb')));

  await b.editor.navigate('/ws/a.ts');

  assert.deepEqual(b.calls.checks.at(-1), [{ path: '/ws/a.ts', target: '/ws/a.ts' }]);
  assert.deepEqual(b.tab('/ws/a.ts').external, { kind: 'changed', disk: v('bbb') });
  assert.equal(b.last().reveal, undefined);
});

test('a search result whose file changed since the search says the position may be off', async () => {
  const b = await attached();
  b.files.set('a.ts', file('/ws/a.ts', v('aaa')));
  b.files.set('b.ts', file('/ws/b.ts', v('bbb')));
  b.files.set('c.ts', file('/ws/c.ts', v('ccc')));

  await b.editor.navigate('a.ts', { line: 1, column: 1, version: v('aaa') });
  assert.equal(b.last().notice, undefined, 'a result from the version on disk needs no warning');

  await b.editor.navigate('b.ts', { line: 2, column: 1, version: v('old') });
  assert.equal(noticeView(b.last().notice).tone, 'active');
  assert.match(b.last().notice!.text, /b\.ts 在搜索后已改变.*位置可能不准确/);

  await b.load(file('/ws/c.ts', v('ccc')));
  b.edit('/ws/c.ts');
  await b.editor.navigate('c.ts', { line: 1, column: 1, version: v('ccc') });
  assert.match(b.last().notice!.text, /c\.ts 有未保存的修改.*位置可能不准确/);
});

test('a file that cannot be opened is explained and nothing is revealed', async () => {
  const b = await attached();

  await b.editor.navigate('gone.ts', { line: 1, column: 1 });

  assert.equal(b.last().reveal, undefined);
  assert.match(b.last().notice!.text, /没有打开 gone\.ts/);
});

test('renaming in the tree moves open tabs to the new path and keeps unsaved buffers unsaved', async () => {
  const b = await attached();
  await b.load(file('/ws/dir/a.ts'));
  await b.load(file('/ws/dir/b.ts', v('bbb'), 'b\n'));
  await b.load(file('/ws/other.ts'));
  const previousGeneration = b.tab('/ws/dir/b.ts').generation;
  b.edit('/ws/dir/b.ts');
  await b.editor.persist('/ws/dir/b.ts', b.snapshot('/ws/dir/b.ts', 'mine\n'));
  b.editor.activate('/ws/dir/b.ts');
  b.files.set('/ws/lib/a.ts', file('/ws/lib/a.ts'));
  b.files.set('/ws/lib/b.ts', file('/ws/lib/b.ts', v('bbb'), 'b\n'));
  await b.editor.attach('w2');

  await b.editor.moved({ from: '/ws/dir', to: '/ws/lib', fromPath: 'dir', toPath: 'lib' }, (key) =>
    key === '/ws/dir/b.ts' ? b.snapshot(key, 'mine\n') : b.snapshot(key, 'not the disk text', 1),
  );

  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/lib/a.ts', '/ws/lib/b.ts', '/ws/other.ts'],
  );
  assert.equal(b.last().active, '/ws/lib/b.ts', 'the active tab follows');
  const a = b.tab('/ws/lib/a.ts');
  assert.deepEqual([a.file.path, a.file.target, a.file.inWorkspace], ['/ws/lib/a.ts', '/ws/lib/a.ts', 'lib/a.ts']);
  assert.equal(
    a.file.content.kind === 'text' && a.file.content.text,
    'a\n',
    'a clean tab keeps the disk content, not whatever the model holds',
  );
  b.editor.loaded('/ws/lib/a.ts', a.generation, { revision: 1, eol: 'lf' });
  assert.equal(isDirty(b.tab('/ws/lib/a.ts')), false);
  const moved = b.tab('/ws/lib/b.ts');
  assert.notEqual(moved.generation, previousGeneration, 'the model is rebuilt under the new name');
  assert.equal(moved.file.content.kind === 'text' && moved.file.content.text, 'mine\n');
  b.editor.loaded('/ws/lib/b.ts', moved.generation, { revision: 1, eol: 'lf' });
  assert.equal(isDirty(b.tab('/ws/lib/b.ts')), true, 'the carried buffer is still unsaved');
  assert.deepEqual(moved.base, v('bbb'), 'it stays based on the disk version it was opened from');
  assert.deepEqual(b.calls.drops, ['/ws/dir/b.ts'], 'the draft under the old path is dropped');
  assert.equal(b.calls.puts.at(-1)?.target, '/ws/lib/b.ts', 'and kept under the new one');
  assert.deepEqual(
    b.calls.dropOwners,
    ['w1'],
    'a rename completing after selection changes must drop from the old owner',
  );
  assert.equal(b.calls.puts.at(-1)!.workspaceId, 'w1');
  assert.deepEqual(
    b.calls.checks.at(-1)?.map((c) => c.target),
    ['/ws/lib/a.ts', '/ws/lib/b.ts'],
    'moved tabs are checked against the disk',
  );

  await b.editor.attach('w1');
  await b.editor.save('/ws/lib/b.ts', b.snapshot('/ws/lib/b.ts', 'mine\n', 1));
  assert.equal(isDirty(b.tab('/ws/lib/b.ts')), false, 'saving ends the carried state');
});

test('a delayed rename redraft cannot persist an old snapshot into a new Workspace buffer at the destination', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'old buffer\n'));
  const started = deferred<void>();
  const dropped = deferred<void>();
  b.results.drop = () => {
    started.resolve();
    return dropped.promise;
  };
  const moving = b.editor.moved({ from: '/ws/a.ts', to: '/ws/new.ts', fromPath: 'a.ts', toPath: 'new.ts' }, (key) =>
    b.snapshot(key, 'old buffer\n'),
  );
  assert.equal(
    await Promise.race([started.promise.then(() => true), moving.then(() => false)]),
    true,
    'rename must reach the real old-draft deletion before replacing the destination buffer',
  );
  await started.promise;
  b.editor.loaded('/ws/new.ts', b.tab('/ws/new.ts').generation, { revision: 1, eol: 'lf' });
  // 另存已成功时标签同步换名，原 namespace 的异步清理仍在真实队列中等待。
  b.editor.startSaveAs('/ws/new.ts');
  const replacing = b.editor.saveAs('copy.ts', b.snapshot('/ws/new.ts', 'old buffer\n', 1));
  await new Promise<void>((resolve) => setImmediate(resolve));
  await b.editor.attach('w2');
  await b.load(file('/ws/new.ts'));
  b.edit('/ws/new.ts');
  const persisting = b.editor.persist('/ws/new.ts', b.snapshot('/ws/new.ts', 'new buffer\n'));
  dropped.resolve();
  await Promise.all([moving, replacing, persisting]);
  assert.deepEqual(
    b.calls.puts.filter((p) => p.workspaceId === 'w2').map((p) => p.text),
    ['new buffer\n'],
    'the old rename must not overwrite the new owner draft after waiting for its own deletion',
  );
  assert.deepEqual(b.calls.dropOwners, ['w1', 'w1'], 'both old namespaces stay owned by w1; no w2 draft is deleted');
});

test('a rename elsewhere or of a sibling with a common prefix leaves tabs alone', async () => {
  const b = await attached();
  await b.load(file('/ws/dx/a.ts'));

  await b.editor.moved({ from: '/ws/d', to: '/ws/e', fromPath: 'd', toPath: 'e' }, (key) => b.snapshot(key, 'a\n', 1));

  assert.deepEqual(
    b.last().tabs.map((t) => t.key),
    ['/ws/dx/a.ts'],
  );
  assert.equal(b.tab('/ws/dx/a.ts').generation, 1);
});

test('deleting in the tree marks open tabs at or under it as deleted and keeps their content', async () => {
  const b = await attached();
  await b.load(file('/ws/dir/a.ts'));
  await b.load(file('/ws/other.ts'));
  b.edit('/ws/dir/a.ts');
  b.disk.set('/ws/dir/a.ts', { state: 'deleted' });

  await b.editor.removed('/ws/dir');

  assert.deepEqual(b.calls.checks.at(-1), [{ path: '/ws/dir/a.ts', target: '/ws/dir/a.ts' }]);
  assert.deepEqual(b.tab('/ws/dir/a.ts').external, { kind: 'deleted' });
  assert.equal(isDirty(b.tab('/ws/dir/a.ts')), true);
  assert.deepEqual(tabsView(b.last())[0]!.mark, '已在磁盘删除');
});

test('the tabs with unsaved changes at or under a path are named before deleting it', async () => {
  const b = await attached();
  await b.load(file('/ws/dir/a.ts'));
  await b.load(file('/ws/dir/b.ts'));
  await b.load(file('/ws/dirt.ts'));
  b.edit('/ws/dir/a.ts');
  b.edit('/ws/dirt.ts');

  assert.deepEqual(unsavedUnder(b.last(), '/ws/dir'), ['dir/a.ts']);
  assert.deepEqual(unsavedUnder(b.last(), '/ws/dirt.ts'), ['dirt.ts']);
  assert.deepEqual(unsavedUnder(b.last(), '/ws/dir/b.ts'), []);
});

test('the editor reveals a navigation once, and only while its tab is shown', () => {
  const reveal = { key: '/ws/a.ts', line: 3, column: 2, seq: 4 };
  assert.deepEqual(revealTarget(reveal, 3, '/ws/a.ts'), reveal);
  assert.equal(revealTarget(reveal, 4, '/ws/a.ts'), undefined, 'already revealed');
  assert.equal(revealTarget(reveal, 3, '/ws/b.ts'), undefined, 'another tab is shown');
  assert.equal(revealTarget(undefined, 0, '/ws/a.ts'), undefined);
});

test('navigation opens as text only when asked, and reveals nothing when the tab limit refuses the file', async () => {
  const b = await attached();
  b.files.set('a.ts', file('/ws/a.ts'));
  await b.editor.navigate('a.ts', { line: 1, column: 1 });
  assert.deepEqual(b.calls.asText, [false]);

  for (let i = 1; i < MAX_TABS; i += 1) await b.load(file(`/ws/f${i}.ts`));
  b.files.set('extra.ts', file('/ws/extra.ts'));
  const before = b.last().reveal;
  await b.editor.navigate('extra.ts', { line: 2, column: 1 });
  assert.equal(b.last().reveal, before, 'no tab, nothing to reveal');
  assert.match(b.last().notice!.text, /最多同时打开 50 个标签/);
});

for (const choice of ['edit', 'discard'] as const) {
  test(`a pending rename redraft stays before a later ${choice} at its destination`, async () => {
    const b = await attached();
    await b.load(file('/ws/a.ts'));
    b.edit('/ws/a.ts');
    const drafts = new Map<string, string>();
    b.results.put = async () => {
      const draft = b.calls.puts.at(-1)!;
      drafts.set(draft.target, draft.text);
    };
    await b.editor.persist('/ws/a.ts', b.snapshot('/ws/a.ts', 'old text\n'));
    const started = deferred<void>();
    const dropped = deferred<void>();
    b.results.drop = async () => {
      const target = b.calls.drops.at(-1)!;
      if (target === '/ws/a.ts') {
        started.resolve();
        await dropped.promise;
      }
      drafts.delete(target);
    };
    const moving = b.editor.moved({ from: '/ws/a.ts', to: '/ws/new.ts', fromPath: 'a.ts', toPath: 'new.ts' }, (key) =>
      b.snapshot(key, 'old text\n'),
    );
    await started.promise;
    const tab = b.tab('/ws/new.ts');
    b.editor.loaded(tab.key, tab.generation, { revision: 1, eol: 'lf' });
    let later: Promise<boolean>;
    if (choice === 'edit') {
      b.edit(tab.key);
      later = b.editor.persist(tab.key, b.snapshot(tab.key, 'latest text\n'));
    } else {
      b.editor.beginQuit('quit-renamed');
      later = b.editor
        .chooseQuit('quit-renamed', tab.key, 'discard', b.snapshot(tab.key, 'old text\n', 1))
        .then((handled) => handled && b.editor.prepareQuit('quit-renamed', (key) => b.snapshot(key, 'old text\n', 1)));
    }
    await new Promise<void>((resolve) => setImmediate(resolve));
    dropped.resolve();
    await moving;
    assert.equal(await later, true, 'the later operation must finish through the real editor draft barrier');
    assert.equal(
      drafts.get(tab.key),
      choice === 'edit' ? 'latest text\n' : 'old text\n',
      choice === 'edit'
        ? 'a delayed rename must not overwrite the newer recovery content'
        : 'a delayed rename stays recoverable until Host applies the discard',
    );
    if (choice === 'discard') {
      assert.deepEqual(
        b.editor.quitDiscards('quit-renamed', (key) => b.snapshot(key, 'old text\n', 1)),
        [{ workspaceId: 'w1', target: tab.key, revision: 2 }],
      );
    }
    assert.equal(drafts.has('/ws/a.ts'), false);
  });
}

// —— 票 97：切换分支 ——

test('after a branch switch every open tab is checked: clean ones reload, unsaved ones become conflicts', async () => {
  const b = await attached();
  await b.load(file('/ws/clean.ts'));
  await b.load(file('/ws/dirty.ts'));
  b.edit('/ws/dirty.ts');
  b.files.set('/ws/clean.ts', file('/ws/clean.ts', v('switched'), 'other branch\n'));
  b.disk.set('/ws/dirty.ts', present(v('switched')));

  await b.editor.recheck();

  assert.deepEqual(b.tab('/ws/clean.ts').base, v('switched'), 'the clean buffer shows the new disk content');
  assert.equal(isDirty(b.tab('/ws/clean.ts')), false);
  assert.equal(isDirty(b.tab('/ws/dirty.ts')), true, 'unsaved edits are never replaced');
  assert.deepEqual(b.tab('/ws/dirty.ts').external, { kind: 'changed', disk: v('switched') });
  assert.doesNotMatch(b.last().notice?.text ?? '', /监听可能漏掉/, 'an explicit check is not a watch failure');
});

test('the unsaved gate before switching explains the switch and keeping edits is not a task send', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const switched: string[] = [];

  await b.editor.send(async () => void switched.push('switch'), 'switch');
  const gate = sendGateView(b.last(), 'switch')!;
  assert.deepEqual(gate.files, [{ key: '/ws/a.ts', name: 'a.ts' }]);
  assert.match(gate.text, /切换分支/);
  assert.deepEqual(gate.choices, { cancel: '取消', diskOnly: '保留未保存修改并切换', save: '全部保存后切换' });
  assert.equal(sendGateView(b.last()), undefined, 'the task composer does not show a switch gate');
  assert.equal(switched.length, 0, 'nothing is switched while the gate is open');

  await b.editor.resolveSend('diskOnly', (key) => b.snapshot(key, 'mine\n'));
  assert.deepEqual(switched, ['switch']);
  assert.equal(isDirty(b.tab('/ws/a.ts')), true);
  assert.doesNotMatch(
    statusItems(b.tab('/ws/a.ts'), 'TypeScript', 'typescript').join(' '),
    /任务/,
    'keeping edits for a switch does not claim a task used the disk version',
  );
});

test('a late second gate choice after the gate closed is harmless and switches nothing', async () => {
  const b = await attached();
  await b.load(file('/ws/a.ts'));
  b.edit('/ws/a.ts');
  const switched: string[] = [];
  await b.editor.send(async () => void switched.push('switch'), 'switch');
  assert.equal(await b.editor.resolveSend('cancel', (key) => b.snapshot(key, 'mine\n')), false);
  assert.equal(await b.editor.resolveSend('cancel', (key) => b.snapshot(key, 'mine\n')), false);
  assert.deepEqual(switched, []);
  assert.equal(b.last().sendGate, undefined);
});

test('refreshReplaced updates clean open tab and preserves memory edits if dirtied during async refresh window', async () => {
  // 1. 干净标签刷新成功：同步更新内容与基线版本。
  const cleanBench = await attached();
  await cleanBench.load(file('/ws/a.ts', v('before'), 'old text\n'));
  cleanBench.files.set('/ws/a.ts', file('/ws/a.ts', v('after'), 'new text\n'));

  const ok = await cleanBench.editor.refreshReplaced([{ target: '/ws/a.ts', version: v('after') }]);
  assert.deepEqual(ok, { refreshed: ['/ws/a.ts'], conflicted: [] });
  assert.deepEqual(cleanBench.tab('/ws/a.ts').base, v('after'));
  assert.equal(isDirty(cleanBench.tab('/ws/a.ts')), false);

  // 2. 刷新窗口期间用户键入变脏：绝不覆写内存编辑，保留脏状态并标出磁盘版本冲突。
  const gate = deferred<OpenedFile>();
  let state: EditorState = { tabs: [], opening: false };
  const editor = followEditor(
    {
      open: async (path) => {
        if (state.tabs.length === 0) return { outcome: 'opened', file: file(path, v('before'), 'old text\n') };
        return { outcome: 'opened', file: await gate.promise };
      },
      save: async () => ({ outcome: 'saved', version: v('saved') }),
      saveAs: async () => ({ outcome: 'outsideWorkspace', path: '/out' }),
      check: async () => [],
      putDraft: async () => 1,
      dropDraft: async () => {},
      recover: async () => [],
      recordDecision: async () => 'd1',
      answerProbe: async () => {},
      answerGate: async () => {},
    },
    (next) => {
      state = next;
    },
  );
  await editor.attach('w1');
  await editor.open('/ws/race.ts');
  const gen = state.tabs[0]!.generation;
  editor.loaded('/ws/race.ts', gen, { revision: 1, eol: 'lf' });

  const refreshing = editor.refreshReplaced([{ target: '/ws/race.ts', version: v('after') }]);
  // 用户在读取返回前键入，使标签变为未保存脏状态！
  editor.edited('/ws/race.ts', gen, { revision: 2, eol: 'lf' });
  gate.resolve(file('/ws/race.ts', v('after'), 'replaced on disk\n'));

  const raceRes = await refreshing;
  assert.deepEqual(raceRes, { refreshed: [], conflicted: ['/ws/race.ts'] });
  const tab = state.tabs[0]!;
  assert.equal(isDirty(tab), true, 'memory edits made during refresh window must NEVER be overwritten');
  assert.deepEqual(tab.base, v('before'), 'base version stays at pre-edit version');
  assert.deepEqual(tab.external, { kind: 'changed', disk: v('after') });
  assert.match(state.notice?.text ?? '', /刷新期间已产生未保存编辑/);

  // 3. 调用 refreshReplaced 前就已经脏的标签：不发磁盘读取、保留内存编辑、同时标出 external 变化与 editor notice。
  const preDirtyBench = await attached();
  await preDirtyBench.load(file('/ws/pre-dirty.ts', v('before'), 'old text\n'));
  preDirtyBench.edit('/ws/pre-dirty.ts');
  const opensBefore = preDirtyBench.calls.asText.length;
  const preDirtyRes = await preDirtyBench.editor.refreshReplaced([{ target: '/ws/pre-dirty.ts', version: v('after') }]);
  assert.deepEqual(preDirtyRes, { refreshed: [], conflicted: ['/ws/pre-dirty.ts'] });
  assert.equal(preDirtyBench.calls.asText.length, opensBefore, 'pre-dirty tab must not trigger disk read');
  assert.equal(isDirty(preDirtyBench.tab('/ws/pre-dirty.ts')), true);
  assert.deepEqual(preDirtyBench.tab('/ws/pre-dirty.ts').external, { kind: 'changed', disk: v('after') });
  assert.equal(preDirtyBench.last().notice?.tone, 'active');
  assert.match(preDirtyBench.last().notice?.text ?? '', /存在未保存编辑，已保留内存修改并标出磁盘版本冲突/);
});
