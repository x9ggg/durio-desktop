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
  let state: ReplaceState = { previewing: false, applying: false, undoing: false, recent: [] };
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
