// 票 157 接缝 ③ 测试：全局替换纯状态机与视图投影、范围受限诚实标注、脏缓冲单次原子事务双轨、
// busy 二次确认仅放行勾选子集、撤销替换默认整批暂缓／仅恢复干净项／重复撤销幂等与脏缓冲 ⌘Z 提示。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  ApplyReplaceOutcome,
  ApplyReplaceRequest,
  FileVersion,
  ProjectView,
  ReplaceFilePreview,
  ReplaceOperationSummary,
  ReplacePreviewOutcome,
  ReplacePreviewRequest,
  UndoReplaceOutcome,
  UndoReplaceRequest,
} from '@durio/protocol';
import { followEditor, type EditorState } from './editorView.ts';
import type { ApplyBufferEditsResult, ReplaceBufferEdit } from './monacoBinding.ts';
import {
  collectDirtyBuffers,
  followReplace,
  isFormSyncedWithPreview,
  replacePanelView,
  skipReasonText,
  undoConflictText,
  type ReplaceEditorPort,
  type ReplaceForm,
  type ReplaceHost,
  type ReplaceState,
} from './replaceView.ts';

const ver = (sha256: string, size = 10): FileVersion => ({ sha256, size });

const sampleProject = (multi = false): ProjectView => {
  const ws1 = {
    workspace: { id: 'w1', projectId: 'p1', rootPath: '/ws/one', registeredAt: 1 },
    directory: { state: 'available' as const, empty: false },
  };
  return {
    project: {
      id: 'p1',
      name: 'Demo',
      pinnedAt: null,
      archivedAt: null,
      activeWorkspaceId: 'w1',
      createdAt: 1,
      lastOpenedAt: 1,
    },
    activeWorkspace: ws1,
    workspaces: [
      ws1,
      ...(multi
        ? [
            {
              workspace: { id: 'w2', projectId: 'p1', rootPath: '/ws/two', registeredAt: 2 },
              directory: { state: 'available' as const, empty: false },
            },
          ]
        : []),
    ],
  };
};

const baseForm = (override: Partial<ReplaceForm> = {}): ReplaceForm => ({
  text: 'foo',
  replacement: 'bar',
  caseSensitive: false,
  wholeWord: false,
  regex: false,
  include: '',
  exclude: '',
  includeIgnored: false,
  scope: 'currentWorkspace',
  ...override,
});

const emptyStats = (override: Partial<Extract<ReplacePreviewOutcome, { outcome: 'previewed' }>['stats']> = {}) => ({
  searched: 2,
  matches: 2,
  limit: null,
  binary: 0,
  tooLarge: 0,
  restricted: 0,
  links: 0,
  unreadable: [],
  skippedWorkspaces: [],
  ...override,
});

function createHarness(overrides: {
  preview?: (req: ReplacePreviewRequest) => Promise<ReplacePreviewOutcome>;
  apply?: (req: ApplyReplaceRequest) => Promise<ApplyReplaceOutcome>;
  undo?: (req: UndoReplaceRequest) => Promise<UndoReplaceOutcome>;
  recent?: (projectId: string) => Promise<ReplaceOperationSummary[]>;
  applyBufferEdits?: ReplaceEditorPort['applyBufferEdits'];
  refreshReplaced?: ReplaceEditorPort['refreshReplaced'];
  dirtyBuffers?: ReplaceEditorPort['dirtyBuffers'];
}) {
  const calls = {
    preview: [] as ReplacePreviewRequest[],
    apply: [] as ApplyReplaceRequest[],
    undo: [] as UndoReplaceRequest[],
    bufferEdits: [] as Array<{
      target: string;
      generation: number;
      revision: number;
      edits: ReadonlyArray<ReplaceBufferEdit>;
    }>,
    refreshed: [] as Array<ReadonlyArray<{ target: string; version?: FileVersion }>>,
  };
  let state: ReplaceState = {
    previewing: false,
    refreshingPreview: false,
    applying: false,
    undoing: false,
    recent: [],
  };
  const host: ReplaceHost = {
    previewReplace: async (req) => {
      calls.preview.push(req);
      return overrides.preview
        ? overrides.preview(req)
        : {
            outcome: 'previewed',
            files: [],
            stats: emptyStats({ matches: 0 }),
            scopeLimited: false,
            scopeLimitReasons: [],
          };
    },
    applyReplace: async (req) => {
      calls.apply.push(req);
      return overrides.apply
        ? overrides.apply(req)
        : {
            outcome: 'completed',
            operationId: 'op-1',
            status: 'applied',
            applied: [],
            skipped: [],
            failed: [],
            dirtyBuffers: req.dirtyBuffers,
            canUndo: false,
          };
    },
    undoReplace: async (req) => {
      calls.undo.push(req);
      return overrides.undo
        ? overrides.undo(req)
        : {
            outcome: 'completed',
            attemptId: 'att-1',
            operationId: req.operationId,
            status: 'undone',
            restored: [],
            alreadyRestored: [],
            conflicts: [],
            cleanRemaining: 0,
            dirtyBufferReminders: [],
          };
    },
    recentReplaceOperations: async (projectId) => (overrides.recent ? overrides.recent(projectId) : []),
  };
  const editorPort: ReplaceEditorPort = {
    dirtyBuffers: overrides.dirtyBuffers ?? (() => []),
    applyBufferEdits: (target, generation, revision, edits): ApplyBufferEditsResult => {
      calls.bufferEdits.push({ target, generation, revision, edits });
      return overrides.applyBufferEdits
        ? overrides.applyBufferEdits(target, generation, revision, edits)
        : { applied: true, count: edits.length, revision: revision + 1 };
    },
    refreshReplaced: async (targets) => {
      calls.refreshed.push(targets);
      return overrides.refreshReplaced ? overrides.refreshReplaced(targets) : { refreshed: [], conflicted: [] };
    },
  };
  const controller = followReplace(host, editorPort, (next) => {
    state = next;
  });
  return { controller, calls, state: () => state };
}

test('scope-limited preview labels Replace All honestly as previewed range only', async () => {
  const file: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'a.ts',
    target: '/ws/one/a.ts',
    source: 'disk',
    version: ver('v1'),
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: ' bar',
        replacementPreview: 'bar',
      },
      {
        matchIndex: 1,
        line: 2,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: '',
        replacementPreview: 'bar',
      },
    ],
  };
  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [file],
      stats: emptyStats({ limit: 'matches', matches: 2 }),
      scopeLimited: true,
      scopeLimitReasons: ['已达到搜索上限（10,000 处匹配），仅替换当前已预览范围'],
    }),
  });
  h.controller.attachProject(sampleProject());
  await h.controller.preview(baseForm());

  const view = replacePanelView(h.state());
  assert.equal(view.scopeLimited, true);
  assert.equal(view.replaceAllLabel, '仅替换当前已预览范围（2 处，1 个文件）');
  assert.match(view.scopeLimitReasons[0]!, /仅替换当前已预览范围/);
  assert.equal(view.canReplaceAll, true);
});

test('dirty-only replace edits Monaco memory only with zero disk apply calls and explicit cmd+Z guidance', async () => {
  const dirtyFile: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'unsaved.ts',
    target: '/ws/one/unsaved.ts',
    source: 'dirtyBuffer',
    version: ver('base1'),
    revision: 4,
    generation: 2,
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: ' 1',
        replacementPreview: 'BAR',
        replacementText: 'BAR',
      },
      {
        matchIndex: 1,
        line: 3,
        column: 5,
        length: 3,
        before: 'abc ',
        text: 'foo',
        after: '',
        replacementPreview: 'BAR',
        replacementText: 'BAR',
      },
    ],
  };
  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [dirtyFile],
      stats: emptyStats({ searched: 1, matches: 2 }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
  });
  h.controller.attachProject(sampleProject());
  await h.controller.preview(baseForm({ replacement: 'BAR' }));
  await h.controller.replaceAll();

  assert.equal(
    h.calls.apply.length,
    0,
    'dirty-only replace must NEVER call host.applyReplace or create disk checkpoint',
  );
  assert.equal(h.calls.bufferEdits.length, 1);
  assert.equal(h.calls.bufferEdits[0]!.target, '/ws/one/unsaved.ts');
  assert.equal(h.calls.bufferEdits[0]!.generation, 2);
  assert.equal(h.calls.bufferEdits[0]!.revision, 4);
  assert.equal(h.calls.bufferEdits[0]!.edits.length, 2);
  assert.match(h.state().notice?.text ?? '', /按 ⌘Z 可单次撤销/);
  assert.equal(h.state().lastReport?.operationId, null);
  assert.equal(h.state().lastReport?.canUndo, false);
});

test('mixed replace splits dirty vs disk, refreshes clean open tabs, and force-busy releases only confirmed subset', async () => {
  const dirtyFile: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'dirty.ts',
    target: '/ws/one/dirty.ts',
    source: 'dirtyBuffer',
    version: ver('base-d'),
    revision: 3,
    generation: 1,
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: '',
        replacementPreview: 'bar',
        replacementText: 'bar',
      },
    ],
  };
  const cleanDisk: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'clean.ts',
    target: '/ws/one/clean.ts',
    source: 'disk',
    version: ver('v-clean'),
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: '',
        replacementPreview: 'bar',
      },
    ],
  };
  const busyA: ReplaceFilePreview = {
    ...cleanDisk,
    path: 'busyA.ts',
    target: '/ws/one/busyA.ts',
    version: ver('v-busyA'),
    busy: true,
  };
  const busyB: ReplaceFilePreview = {
    ...cleanDisk,
    path: 'busyB.ts',
    target: '/ws/one/busyB.ts',
    version: ver('v-busyB'),
    busy: true,
  };

  let applyCount = 0;
  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [dirtyFile, cleanDisk, busyA, busyB],
      stats: emptyStats({ searched: 4, matches: 4 }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
    apply: async (req) => {
      applyCount += 1;
      if (applyCount === 1) {
        return {
          outcome: 'completed',
          operationId: 'op-main',
          status: 'partiallyApplied',
          applied: [
            {
              workspaceId: 'w1',
              path: 'clean.ts',
              absolute: '/ws/one/clean.ts',
              beforeVersion: ver('v-clean'),
              afterVersion: ver('v-clean-after'),
              replacedCount: 1,
            },
          ],
          skipped: [
            {
              workspaceId: 'w1',
              path: 'busyA.ts',
              expectedVersion: ver('v-busyA'),
              reason: { kind: 'busy' },
              detail: '活跃执行正在写入',
            },
            {
              workspaceId: 'w1',
              path: 'busyB.ts',
              expectedVersion: ver('v-busyB'),
              reason: { kind: 'busy' },
              detail: '活跃执行正在写入',
            },
          ],
          failed: [],
          dirtyBuffers: req.dirtyBuffers,
          canUndo: true,
        };
      }
      return {
        outcome: 'completed',
        operationId: 'op-force',
        status: 'applied',
        applied: [
          {
            workspaceId: 'w1',
            path: 'busyA.ts',
            absolute: '/ws/one/busyA.ts',
            beforeVersion: ver('v-busyA'),
            afterVersion: ver('v-busyA-after'),
            replacedCount: 1,
          },
        ],
        skipped: [],
        failed: [],
        dirtyBuffers: [],
        canUndo: true,
      };
    },
  });

  h.controller.attachProject(sampleProject());
  await h.controller.preview(baseForm());
  await h.controller.replaceAll();

  assert.equal(h.calls.apply.length, 1);
  assert.equal(h.calls.apply[0]!.dirtyBuffers.length, 1);
  assert.equal(h.calls.apply[0]!.dirtyBuffers[0]!.path, 'dirty.ts');
  assert.equal(h.calls.refreshed.length, 1);
  assert.deepEqual(h.calls.refreshed[0], [{ target: '/ws/one/clean.ts', version: ver('v-clean-after') }]);

  // 取消勾选 busyB，二次确认只放行 busyA，且保留原预览 FileVersion。
  assert.equal(h.state().pendingBusy?.items.length, 2);
  h.controller.toggleBusySelection('w1', 'busyB.ts', false);
  await h.controller.confirmForceBusy();

  assert.equal(h.calls.apply.length, 2);
  assert.deepEqual(h.calls.apply[1]!.forceBusyTargets, [{ workspaceId: 'w1', path: 'busyA.ts' }]);
  assert.deepEqual(h.calls.apply[1]!.targets, [
    { workspaceId: 'w1', path: 'busyA.ts', expectedVersion: ver('v-busyA') },
  ]);
  assert.equal(h.state().pendingBusy, undefined);
});

test('undo replace handles Held -> CleanOnly -> AlreadyUndone and surfaces cmd+Z reminder for dirty tabs', async () => {
  let step = 0;
  const h = createHarness({
    undo: async (req) => {
      step += 1;
      if (step === 1) {
        assert.equal(req.mode, 'holdAll');
        return {
          outcome: 'completed',
          attemptId: 'att-1',
          operationId: req.operationId,
          status: 'held',
          restored: [],
          alreadyRestored: [],
          conflicts: [
            {
              workspaceId: 'w1',
              path: 'relocated.ts',
              reason: { kind: 'workspaceRelocatedDifferentObject' },
              detail: '异对象拷贝目录',
            },
          ],
          cleanRemaining: 1,
          dirtyBufferReminders: [{ workspaceId: 'w1', path: 'dirty.ts', target: '/ws/one/dirty.ts', replacedCount: 2 }],
        };
      }
      if (step === 2) {
        assert.equal(req.mode, 'cleanOnly');
        return {
          outcome: 'completed',
          attemptId: 'att-2',
          operationId: req.operationId,
          status: 'partiallyUndone',
          restored: [
            {
              workspaceId: 'w1',
              path: 'clean.ts',
              absolute: '/ws/one/clean.ts',
              restoredVersion: ver('v-orig'),
            },
          ],
          alreadyRestored: [],
          conflicts: [
            {
              workspaceId: 'w1',
              path: 'relocated.ts',
              reason: { kind: 'workspaceRelocatedDifferentObject' },
              detail: '异对象拷贝目录',
            },
          ],
          cleanRemaining: 0,
          dirtyBufferReminders: [{ workspaceId: 'w1', path: 'dirty.ts', target: '/ws/one/dirty.ts', replacedCount: 2 }],
        };
      }
      return {
        outcome: 'completed',
        operationId: req.operationId,
        status: 'alreadyUndone',
        restored: [],
        alreadyRestored: [
          { workspaceId: 'w1', path: 'clean.ts', absolute: '/ws/one/clean.ts', restoredVersion: ver('v-orig') },
        ],
        conflicts: [],
        cleanRemaining: 0,
        dirtyBufferReminders: [],
      };
    },
  });
  h.controller.attachProject(sampleProject());

  await h.controller.undo('op-1', 'holdAll');
  assert.equal(h.state().lastUndo?.status, 'held');
  assert.equal(h.state().lastUndo?.cleanRemaining, 1);
  assert.match(h.state().notice?.text ?? '', /默认整批暂缓/);
  assert.match(h.state().notice?.text ?? '', /按 ⌘Z 单次撤销/);
  assert.equal(h.calls.refreshed.length, 0);

  await h.controller.undo('op-1', 'cleanOnly');
  assert.equal(h.state().lastUndo?.status, 'partiallyUndone');
  assert.equal(h.calls.refreshed.length, 1);
  assert.deepEqual(h.calls.refreshed[0], [{ target: '/ws/one/clean.ts', version: ver('v-orig') }]);

  await h.controller.undo('op-1', 'holdAll');
  assert.equal(h.state().lastUndo?.status, 'alreadyUndone');
  assert.match(h.state().notice?.text ?? '', /已全部撤销/);
});

test('collectDirtyBuffers gathers only editable dirty tabs in allowed workspaces and reason formatters cover all variants', async () => {
  let state: EditorState = { tabs: [], opening: false };
  const editor = followEditor(
    {
      open: async (path) => ({
        outcome: 'opened',
        file: {
          path,
          target: path,
          inWorkspace: path.replace('/ws/one/', ''),
          version: ver('v0'),
          content: { kind: 'text', text: 'orig\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
        },
      }),
      save: async () => ({ outcome: 'saved', version: ver('v1') }),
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
  await editor.open('/ws/one/a.ts');
  await editor.open('/ws/one/b.ts');
  const genA = state.tabs.find((t) => t.key === '/ws/one/a.ts')!.generation;
  const genB = state.tabs.find((t) => t.key === '/ws/one/b.ts')!.generation;
  editor.loaded('/ws/one/a.ts', genA, { revision: 1, eol: 'lf' });
  editor.loaded('/ws/one/b.ts', genB, { revision: 1, eol: 'lf' });
  editor.edited('/ws/one/a.ts', genA, { revision: 2, eol: 'lf' });

  const dirty = collectDirtyBuffers(
    state,
    (key) => ({ generation: key.endsWith('a.ts') ? genA : genB, text: 'unsaved foo\n', eol: 'lf', revision: 2 }),
    new Set(['w1']),
  );
  assert.equal(dirty.length, 1);
  assert.equal(dirty[0]!.path, 'a.ts');
  assert.equal(dirty[0]!.text, 'unsaved foo\n');
  assert.equal(dirty[0]!.revision, 2);

  assert.match(skipReasonText({ kind: 'becameDirty' }), /已变为未保存缓冲，已跳过写盘/);
  assert.match(undoConflictText({ kind: 'workspaceRelocatedDifferentObject' }), /不同目录对象/);
  assert.match(undoConflictText({ kind: 'dirtyBuffer' }), /未保存修改/);
});

test('form divergence from preview blocks replace actions until re-previewed', async () => {
  const diskFile: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'a.ts',
    target: '/ws/one/a.ts',
    source: 'disk',
    version: ver('v1'),
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: '',
        replacementPreview: 'bar',
      },
    ],
  };
  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [diskFile],
      stats: emptyStats({ searched: 1, matches: 1 }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
  });
  h.controller.attachProject(sampleProject(true));
  const initialForm = baseForm({ text: 'foo', replacement: 'bar', scope: 'currentWorkspace' });
  await h.controller.preview(initialForm);

  assert.equal(isFormSyncedWithPreview(initialForm, h.state()), true);
  const syncedView = replacePanelView(h.state(), initialForm);
  assert.equal(syncedView.formDiverged, false);
  assert.equal(syncedView.canReplaceAll, true);
  assert.equal(syncedView.groups[0]!.canReplace, true);
  assert.equal(syncedView.groups[0]!.matches[0]!.canReplace, true);

  // 修改替换文本、搜索开关或范围但未重新预览 -> 必须禁用全部替换入口并拒绝执行。
  const driftedVariants: ReplaceForm[] = [
    { ...initialForm, replacement: 'BAZ' },
    { ...initialForm, text: 'other' },
    { ...initialForm, caseSensitive: true },
    { ...initialForm, regex: true },
    { ...initialForm, scope: 'wholeProject' },
    { ...initialForm, include: '*.ts' },
  ];
  for (const drifted of driftedVariants) {
    assert.equal(isFormSyncedWithPreview(drifted, h.state()), false);
    const view = replacePanelView(h.state(), drifted);
    assert.equal(view.formDiverged, true);
    assert.match(view.formDivergedHint ?? '', /请先点击「预览替换」/);
    assert.equal(view.canReplaceAll, false);
    assert.equal(view.groups[0]!.canReplace, false);
    assert.equal(view.groups[0]!.matches[0]!.canReplace, false);
  }

  const driftedForm = { ...initialForm, replacement: 'BAZ' };
  await h.controller.replaceAll(driftedForm);
  await h.controller.replaceFile(diskFile, driftedForm);
  await h.controller.replaceMatch(diskFile, diskFile.matches[0]!, driftedForm);
  assert.equal(h.calls.apply.length, 0, 'drifted form must never invoke host.applyReplace');
  assert.equal(h.state().notice?.tone, 'active');
  assert.match(h.state().notice?.text ?? '', /请先点击「预览替换」/);

  // 重新预览后恢复同步，替换入口重新启用。
  await h.controller.preview(driftedForm);
  assert.equal(isFormSyncedWithPreview(driftedForm, h.state()), true);
  assert.equal(replacePanelView(h.state(), driftedForm).formDiverged, false);
  assert.equal(replacePanelView(h.state(), driftedForm).canReplaceAll, true);
});

test('scope-limited preview binds explicit previewed matchIndices on replaceFile, replaceAll, and confirmForceBusy', async () => {
  const limitedDisk: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'big.ts',
    target: '/ws/one/big.ts',
    source: 'disk',
    version: ver('v-big'),
    busy: false,
    readOnlyPermission: false,
    matches: [
      { matchIndex: 0, line: 1, column: 1, length: 3, before: '', text: 'foo', after: '', replacementPreview: 'bar' },
      { matchIndex: 2, line: 2, column: 1, length: 3, before: '', text: 'foo', after: '', replacementPreview: 'bar' },
    ],
  };
  const limitedBusy: ReplaceFilePreview = {
    ...limitedDisk,
    path: 'busy.ts',
    target: '/ws/one/busy.ts',
    version: ver('v-busy'),
    busy: true,
    matches: [
      { matchIndex: 1, line: 1, column: 1, length: 3, before: '', text: 'foo', after: '', replacementPreview: 'bar' },
    ],
  };
  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [limitedDisk, limitedBusy],
      stats: emptyStats({ limit: 'matches', searched: 2, matches: 3 }),
      scopeLimited: true,
      scopeLimitReasons: ['已达到搜索上限（10,000 处匹配），仅替换当前已预览范围'],
    }),
    apply: async (req) => ({
      outcome: 'completed',
      operationId: `op-${h.calls.apply.length}`,
      status: 'partiallyApplied',
      applied: [],
      skipped: req.targets
        .filter((t) => t.path === 'busy.ts' && req.forceBusyTargets.length === 0)
        .map((t) => ({
          workspaceId: t.workspaceId,
          path: t.path,
          expectedVersion: t.expectedVersion,
          reason: { kind: 'busy' as const },
          detail: '活跃执行写入中',
        })),
      failed: [],
      dirtyBuffers: [],
      canUndo: false,
    }),
  });
  h.controller.attachProject(sampleProject());
  const form = baseForm();
  await h.controller.preview(form);

  await h.controller.replaceFile(limitedDisk, form);
  assert.deepEqual(h.calls.apply[0]!.targets[0]!.matchIndices, [0, 2]);

  await h.controller.replaceAll(form);
  assert.deepEqual(h.calls.apply[1]!.targets, [
    { workspaceId: 'w1', path: 'big.ts', expectedVersion: ver('v-big'), matchIndices: [0, 2] },
    { workspaceId: 'w1', path: 'busy.ts', expectedVersion: ver('v-busy'), matchIndices: [1] },
  ]);
  assert.deepEqual(h.state().pendingBusy?.items[0]?.matchIndices, [1]);

  await h.controller.confirmForceBusy();
  assert.deepEqual(h.calls.apply[2]!.targets, [
    { workspaceId: 'w1', path: 'busy.ts', expectedVersion: ver('v-busy'), matchIndices: [1] },
  ]);
});

test('sequential replace and undo silently refresh preview while preserving notice and report', async () => {
  let diskVersion = 'v1';
  let dirtyRev = 4;
  let dirtyRemaining = 2;
  let diskRemaining = 2;
  const makeDiskPreview = (): ReplaceFilePreview => ({
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'seq.ts',
    target: '/ws/one/seq.ts',
    source: 'disk',
    version: ver(diskVersion),
    busy: false,
    readOnlyPermission: false,
    matches: Array.from({ length: diskRemaining }, (_, idx) => ({
      matchIndex: idx,
      line: idx + 1,
      column: 1,
      length: 3,
      before: '',
      text: 'foo',
      after: '',
      replacementPreview: 'bar',
    })),
  });
  const makeDirtyPreview = (): ReplaceFilePreview => ({
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'dirty.ts',
    target: '/ws/one/dirty.ts',
    source: 'dirtyBuffer',
    version: ver('base-d'),
    revision: dirtyRev,
    generation: 1,
    busy: false,
    readOnlyPermission: false,
    matches: Array.from({ length: dirtyRemaining }, (_, idx) => ({
      matchIndex: idx,
      line: idx + 1,
      column: 1,
      length: 3,
      before: '',
      text: 'foo',
      after: '',
      replacementPreview: 'bar',
      replacementText: 'bar',
    })),
  });

  const h = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [...(diskRemaining > 0 ? [makeDiskPreview()] : []), ...(dirtyRemaining > 0 ? [makeDirtyPreview()] : [])],
      stats: emptyStats({ searched: 2, matches: diskRemaining + dirtyRemaining }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
    apply: async (req) => {
      diskVersion = 'v2';
      diskRemaining = 1;
      return {
        outcome: 'completed',
        operationId: 'op-seq',
        status: 'applied',
        applied: [
          {
            workspaceId: 'w1',
            path: 'seq.ts',
            absolute: '/ws/one/seq.ts',
            beforeVersion: req.targets[0]!.expectedVersion,
            afterVersion: ver('v2'),
            replacedCount: 1,
          },
        ],
        skipped: [],
        failed: [],
        dirtyBuffers: [],
        canUndo: true,
      };
    },
    applyBufferEdits: (_target, _gen, rev, edits) => {
      dirtyRev = rev + 1;
      dirtyRemaining -= edits.length;
      return { applied: true, count: edits.length, revision: dirtyRev };
    },
    undo: async (req) => {
      diskVersion = 'v1';
      diskRemaining = 2;
      return {
        outcome: 'completed',
        attemptId: 'att-seq',
        operationId: req.operationId,
        status: 'undone',
        restored: [{ workspaceId: 'w1', path: 'seq.ts', absolute: '/ws/one/seq.ts', restoredVersion: ver('v1') }],
        alreadyRestored: [],
        conflicts: [],
        cleanRemaining: 0,
        dirtyBufferReminders: [],
      };
    },
  });

  h.controller.attachProject(sampleProject());
  const form = baseForm();
  await h.controller.preview(form);
  assert.equal(h.calls.preview.length, 1);

  // 1. 磁盘逐条替换后自动静默刷新预览，保留 notice 与 lastReport，下一次替换拿到新版本 v2。
  const firstPreview = h.state().preview;
  assert.equal(firstPreview?.outcome, 'previewed');
  const firstDisk = firstPreview.files.find((f) => f.source === 'disk')!;
  await h.controller.replaceMatch(firstDisk, firstDisk.matches[0]!, form);

  assert.equal(h.calls.preview.length, 2, 'mutating disk replace must trigger silent preview refresh');
  assert.equal(h.state().refreshingPreview, false);
  assert.match(h.state().notice?.text ?? '', /已写入 1 个磁盘文件/);
  assert.equal(h.state().lastReport?.operationId, 'op-seq');
  const secondPreview = h.state().preview;
  assert.equal(secondPreview?.outcome, 'previewed');
  const refreshedDisk = secondPreview.files.find((f) => f.source === 'disk')!;
  assert.deepEqual(refreshedDisk.version, ver('v2'));
  assert.equal(refreshedDisk.matches.length, 1);

  // 2. 脏缓冲逐条替换后自动静默刷新预览，保留 ⌘Z 提示且下一次替换拿到新 revision 5。
  const firstDirty = secondPreview.files.find((f) => f.source === 'dirtyBuffer')!;
  await h.controller.replaceMatch(firstDirty, firstDirty.matches[0]!, form);
  assert.equal(h.calls.preview.length, 3, 'mutating dirty-buffer replace must trigger silent preview refresh');
  assert.match(h.state().notice?.text ?? '', /按 ⌘Z 可单次撤销/);
  const thirdPreview = h.state().preview;
  assert.equal(thirdPreview?.outcome, 'previewed');
  const refreshedDirty = thirdPreview.files.find((f) => f.source === 'dirtyBuffer')!;
  assert.equal(refreshedDirty.revision, 5);
  assert.equal(refreshedDirty.matches.length, 1);

  // 3. 撤销替换写盘恢复后也自动静默刷新预览，同时保留 lastUndo 与 notice。
  await h.controller.undo('op-seq', 'holdAll');
  assert.equal(h.calls.preview.length, 4, 'mutating undo must trigger silent preview refresh');
  assert.equal(h.state().lastUndo?.status, 'undone');
  assert.match(h.state().notice?.text ?? '', /已撤销替换并恢复 1 个磁盘文件/);
  const fourthPreview = h.state().preview;
  assert.equal(fourthPreview?.outcome, 'previewed');
  assert.equal(fourthPreview.files.find((f) => f.source === 'disk')?.matches.length, 2);
});

test('mixed replace refusal or IPC error preserves dirty-buffer memory edit report and cmd+Z notice', async () => {
  const dirtyOk: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'dirty-ok.ts',
    target: '/ws/one/dirty-ok.ts',
    source: 'dirtyBuffer',
    version: ver('b1'),
    revision: 2,
    generation: 1,
    busy: false,
    readOnlyPermission: false,
    matches: [
      {
        matchIndex: 0,
        line: 1,
        column: 1,
        length: 3,
        before: '',
        text: 'foo',
        after: '',
        replacementPreview: 'bar',
        replacementText: 'bar',
      },
    ],
  };
  const dirtyStale: ReplaceFilePreview = {
    ...dirtyOk,
    path: 'dirty-stale.ts',
    target: '/ws/one/dirty-stale.ts',
    revision: 99,
  };
  const diskTarget: ReplaceFilePreview = {
    workspaceId: 'w1',
    workspaceLabel: 'one',
    path: 'disk.ts',
    target: '/ws/one/disk.ts',
    source: 'disk',
    version: ver('d1'),
    busy: false,
    readOnlyPermission: false,
    matches: [
      { matchIndex: 0, line: 1, column: 1, length: 3, before: '', text: 'foo', after: '', replacementPreview: 'bar' },
    ],
  };

  // A. host.applyReplace 返回 refused：仍保留脏缓冲内存替换证据、跳过项与 ⌘Z 提示，不置顶层 error。
  const hRefused = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [dirtyOk, dirtyStale, diskTarget],
      stats: emptyStats({ searched: 3, matches: 3 }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
    applyBufferEdits: (target, _gen, rev, edits) =>
      target.endsWith('dirty-stale.ts')
        ? { applied: false, reason: 'stale' }
        : { applied: true, count: edits.length, revision: rev + 1 },
    apply: async () => ({
      outcome: 'refused',
      reason: { kind: 'unavailable' },
      detail: '核心库只读',
    }),
  });
  hRefused.controller.attachProject(sampleProject());
  const form = baseForm();
  await hRefused.controller.preview(form);
  await hRefused.controller.replaceAll(form);

  assert.equal(hRefused.state().error, undefined, 'mixed partial failure must keep panel visible without wiping state');
  assert.equal(hRefused.state().notice?.tone, 'err');
  assert.match(hRefused.state().notice?.text ?? '', /核心库只读/);
  assert.match(hRefused.state().notice?.text ?? '', /按 ⌘Z 单次撤销/);
  assert.equal(hRefused.state().lastReport?.dirtyBuffers.length, 1);
  assert.equal(hRefused.state().lastReport?.dirtyBuffers[0]?.path, 'dirty-ok.ts');
  assert.equal(hRefused.state().lastReport?.dirtySkipped.length, 1);
  assert.match(hRefused.state().lastReport?.dirtySkipped[0]?.detail ?? '', /未保存缓冲内容已变化/);
  assert.equal(hRefused.calls.preview.length, 2, 'successful memory edits should still refresh preview');

  // B. host.applyReplace 抛 IPC 异常：同样保留脏缓冲内存替换报告与 ⌘Z 提示，不置顶层 error 遮盖面板。
  const hThrows = createHarness({
    preview: async () => ({
      outcome: 'previewed',
      files: [dirtyOk, diskTarget],
      stats: emptyStats({ searched: 2, matches: 2 }),
      scopeLimited: false,
      scopeLimitReasons: [],
    }),
    apply: async () => {
      throw new Error('IPC channel closed');
    },
  });
  hThrows.controller.attachProject(sampleProject());
  await hThrows.controller.preview(form);
  await hThrows.controller.replaceAll(form);

  assert.equal(hThrows.state().error, undefined);
  assert.equal(hThrows.state().notice?.tone, 'err');
  assert.match(hThrows.state().notice?.text ?? '', /IPC channel closed/);
  assert.match(hThrows.state().notice?.text ?? '', /按 ⌘Z 单次撤销/);
  assert.equal(hThrows.state().lastReport?.dirtyBuffers.length, 1);
  assert.equal(hThrows.state().lastReport?.dirtyBuffers[0]?.path, 'dirty-ok.ts');
});

test('undo surfaces refresh conflicts, clears stale undo target on checkpointCleared, guards recentSeq, and counts heldFiles', async () => {
  const firstRecent = Promise.withResolvers<ReplaceOperationSummary[]>();
  const secondRecent = Promise.withResolvers<ReplaceOperationSummary[]>();
  const thirdRecent = Promise.withResolvers<ReplaceOperationSummary[]>();
  let recentCall = 0;

  const heldOp: ReplaceOperationSummary = {
    id: 'op-held',
    projectId: 'p1',
    queryText: 'foo',
    replacement: 'bar',
    status: 'applied',
    appliedFiles: 0,
    restoredFiles: 0,
    heldFiles: 2,
    skippedFiles: 0,
    failedFiles: 0,
    unknownFiles: 0,
    dirtyBuffers: [],
    createdAt: 100,
    endedAt: 101,
    clearedAt: null,
    canUndo: true,
  };
  const freshOp: ReplaceOperationSummary = {
    ...heldOp,
    id: 'op-cleared',
    appliedFiles: 1,
    heldFiles: 1,
  };

  let undoStep = 0;
  const h = createHarness({
    recent: async () => {
      recentCall += 1;
      if (recentCall === 1) return firstRecent.promise;
      if (recentCall === 2) return secondRecent.promise;
      return thirdRecent.promise;
    },
    refreshReplaced: async () => ({ refreshed: [], conflicted: ['/ws/one/open.ts'] }),
    undo: async (req) => {
      undoStep += 1;
      if (undoStep === 1) {
        return {
          outcome: 'completed',
          attemptId: 'att-1',
          operationId: req.operationId,
          status: 'undone',
          restored: [{ workspaceId: 'w1', path: 'open.ts', absolute: '/ws/one/open.ts', restoredVersion: ver('v0') }],
          alreadyRestored: [],
          conflicts: [],
          cleanRemaining: 0,
          dirtyBufferReminders: [],
        };
      }
      return {
        outcome: 'refused',
        reason: { kind: 'checkpointCleared' },
        detail: '已清理',
      };
    },
  });

  const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

  h.controller.attachProject(sampleProject());
  // 1. Undo 刷新窗口冲突：升级 tone 为 active、写入 notice 与 refreshedConflictPaths。
  await h.controller.undo('op-refresh', 'holdAll');
  assert.equal(h.state().notice?.tone, 'active');
  assert.match(h.state().notice?.text ?? '', /1 个打开标签存在未保存编辑，已保留内存修改并标出磁盘版本冲突/);
  assert.deepEqual(h.state().lastUndo?.refreshedConflictPaths, ['/ws/one/open.ts']);

  // 2. 乱序 loadRecent：后发起的第 2 次先返回，先发起的第 1 次后返回时必须被 recentSeq 丢弃。
  secondRecent.resolve([freshOp]);
  await flush();
  assert.equal(h.state().recent[0]?.id, 'op-cleared');
  // Held 条目计数 = appliedFiles + heldFiles = 2（不是仅算 appliedFiles）。
  assert.match(replacePanelView(h.state()).undoTarget?.label ?? '', /2 个磁盘文件/);

  firstRecent.resolve([heldOp]);
  await flush();
  assert.equal(h.state().recent[0]?.id, 'op-cleared', 'stale older loadRecent must not overwrite newer recent list');

  // 3. Undo 被 checkpointCleared 拒绝时（即便后续 loadRecent 尚未返回），立刻同步清除 canUndo 使 undoTarget 消失。
  await h.controller.undo('op-cleared', 'holdAll');
  assert.equal(h.state().lastUndo?.status, 'refused');
  assert.equal(h.state().recent.find((op) => op.id === 'op-cleared')?.canUndo, false);
  assert.equal(replacePanelView(h.state()).undoTarget, undefined);
  thirdRecent.resolve([]);
  await flush();
});

test('undo Unknown or persistenceError refreshes already-written files, never treats outcome as Held, and reports DB/disk divergence', async () => {
  const existingOp: ReplaceOperationSummary = {
    id: 'op-diverge',
    projectId: 'p1',
    queryText: 'foo',
    replacement: 'bar',
    status: 'applied',
    appliedFiles: 2,
    restoredFiles: 0,
    heldFiles: 0,
    skippedFiles: 0,
    failedFiles: 0,
    unknownFiles: 0,
    dirtyBuffers: [],
    createdAt: 100,
    endedAt: 101,
    clearedAt: null,
    canUndo: true,
  };
  let recentCalls = 0;
  const h = createHarness({
    recent: async () => {
      recentCalls += 1;
      return recentCalls === 1 ? [existingOp] : [{ ...existingOp, status: 'unknown', canUndo: false }];
    },
    undo: async (req) => ({
      outcome: 'completed',
      attemptId: 'att-diverge',
      operationId: req.operationId,
      status: 'unknown',
      restored: [
        {
          workspaceId: 'w1',
          path: 'a.ts',
          absolute: '/ws/one/a.ts',
          restoredVersion: ver('v-orig-a'),
        },
      ],
      alreadyRestored: [],
      conflicts: [
        {
          workspaceId: 'w1',
          path: 'b.ts',
          reason: { kind: 'outcomeUnknown', detail: '后续未落库' },
          detail: '后续未落库',
        },
      ],
      cleanRemaining: 1,
      dirtyBufferReminders: [],
      persistenceError: '持久化 a.ts 的撤销结果失败，已立即中止后续恢复写入',
    }),
  });

  h.controller.attachProject(sampleProject());
  await new Promise<void>((resolve) => setTimeout(resolve, 0));
  assert.equal(replacePanelView(h.state()).undoTarget?.operationId, 'op-diverge');

  await h.controller.undo('op-diverge', 'holdAll');

  // 1. 即使发生持久化异常，已写回磁盘的文件仍必须调用 editorPort.refreshReplaced 刷新打开的干净标签。
  assert.equal(h.calls.refreshed.length, 1);
  assert.deepEqual(h.calls.refreshed[0], [{ target: '/ws/one/a.ts', version: ver('v-orig-a') }]);

  // 2. 绝不按 Held 展示，而是以 err 提示磁盘与核心库可能不一致，并禁止「仅恢复干净项」与继续乐观撤回。
  assert.equal(h.state().lastUndo?.status, 'unknown');
  assert.equal(h.state().lastUndo?.cleanRemaining, 0);
  assert.equal(h.state().notice?.tone, 'err');
  assert.match(h.state().notice?.text ?? '', /持久化异常/);
  assert.match(h.state().notice?.text ?? '', /核心库状态可能与磁盘不一致/);
  assert.doesNotMatch(h.state().notice?.text ?? '', /整批暂缓|零磁盘写入/);
  assert.equal(h.state().recent.find((op) => op.id === 'op-diverge')?.canUndo, false);
  assert.equal(replacePanelView(h.state()).undoTarget, undefined);
});
