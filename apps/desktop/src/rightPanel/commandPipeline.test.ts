import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GitTreeStatus, LineEnding, OpenedFile, Project, ProjectView, WorkspaceView } from '@durio/protocol';
import type { EditorState, Tab } from '../editorView.ts';
import type { TreeState } from '../fileTreeView.ts';
import {
  SETTINGS_SECTIONS,
  SHELL_ROUTES,
  createInitialShellState,
  reduceShellState,
  resolveShellVisibility,
  toCompatCommandViewMode,
  type SettingsSectionId,
  type ShellRoute,
  type ShellState,
} from '../shell/shellState.ts';
import {
  WORKBENCH_COMMAND_IDS,
  buildWorkbenchCommandContext,
  createQuickOpenFocusTracker,
  evaluateWorkbenchCommands,
  executeWorkbenchCommand,
  type FocusableTarget,
  type WorkbenchCommandId,
} from '../workbenchCommandView.ts';
import {
  activeEditorSnapshot,
  createWorkbenchCommandHandlers,
  dispatchShellFocusRequest,
  resolveReviewFocusScope,
  type FilesFocusTarget,
  type ReviewFocusTarget,
} from './commandPipeline.ts';

function makeFixtures(
  options: {
    gitState?: GitTreeStatus['state'];
    editable?: boolean;
    hasFile?: boolean;
    hasProject?: boolean;
    archived?: boolean;
    eol?: LineEnding;
  } = {},
) {
  const {
    gitState = 'ready',
    editable = true,
    hasFile = true,
    hasProject = true,
    archived = false,
    eol = 'lf',
  } = options;
  const ws: WorkspaceView = {
    workspace: { id: 'ws-1', projectId: 'proj-1', rootPath: '/work/demo', registeredAt: 1 },
    directory: { state: 'available', empty: false },
  };
  const project: Project = {
    id: 'proj-1',
    name: 'Demo',
    createdAt: 1,
    pinnedAt: null,
    archivedAt: archived ? 200 : null,
    lastOpenedAt: 100,
    activeWorkspaceId: 'ws-1',
  };
  const currentProject: ProjectView | null = hasProject ? { project, workspaces: [ws], activeWorkspace: ws } : null;
  const openedFile: OpenedFile = {
    workspaceId: 'ws-1',
    path: 'src/app.ts',
    target: '/work/demo/src/app.ts',
    inWorkspace: 'src/app.ts',
    version: { sha256: 'abc', size: 10 },
    content: {
      kind: 'text',
      text: 'const a = 1;\n',
      encoding: 'utf8',
      eol,
      mixedEol: false,
      readOnly: editable ? null : { kind: 'outsideWorkspace' },
    },
  };
  const tab: Tab = {
    key: openedFile.target,
    workspaceId: 'ws-1',
    file: openedFile,
    generation: 1,
    base: openedFile.version,
    current: { revision: 2, eol },
    saving: false,
    savedHere: false,
  };
  const editorState: EditorState = hasFile
    ? { tabs: [tab], active: tab.key, opening: false }
    : { tabs: [], opening: false };
  const treeState: TreeState = hasProject
    ? { workspaceId: 'ws-1', listings: {}, expanded: [''], working: false, busy: [] }
    : { listings: {}, expanded: [], working: false, busy: [] };
  const gitStatus: GitTreeStatus =
    gitState === 'ready'
      ? {
          state: 'ready',
          repository: {
            root: '/work/demo',
            rootAboveWorkspace: false,
            writesUnavailable: null,
            commitUnavailable: null,
            linkedWorktree: false,
            head: { kind: 'branch', name: 'main' },
            branchCommit: '1234567',
            upstream: null,
            operation: null,
            indexLocked: false,
          },
          entries: [],
          changes: { staged: [], unstaged: [], untracked: [], conflicts: [] },
          nested: [],
        }
      : gitState === 'notRepository'
        ? { state: 'notRepository', nested: [] }
        : { state: 'failed', detail: 'git failed' };

  return {
    currentProject,
    allProjects: currentProject ? [currentProject] : [],
    editorState,
    treeState,
    git: hasProject ? { workspaceId: 'ws-1', status: gitStatus } : {},
  };
}

function createHarness(startRoute: ShellRoute, viewportWidth = 1280, fixtureOpts?: Parameters<typeof makeFixtures>[0]) {
  const fixtures = makeFixtures(fixtureOpts);
  let state: ShellState = createInitialShellState(viewportWidth);
  if (startRoute === 'settings') {
    state = reduceShellState(state, { type: 'openSettings', section: 'appearance' });
  } else if (startRoute !== 'workbench') {
    state = reduceShellState(state, {
      type: 'setRoute',
      route: startRoute,
      hasCurrentProject: Boolean(fixtures.currentProject),
    });
  }

  const events: string[] = [];
  const filesFocus: Array<{ target: FilesFocusTarget; seq: number }> = [];
  const reviewFocus: Array<{ target: ReviewFocusTarget; seq: number }> = [];
  const archivedFocus: number[] = [];
  const historyFocus: number[] = [];
  const focusedSettings: SettingsSectionId[] = [];
  let consumedSeq = 0;

  const shell = {
    setRoute: (route: ShellRoute, hasCurrentProject?: boolean) => {
      state = reduceShellState(state, { type: 'setRoute', route, hasCurrentProject });
    },
    setEditor: (open: boolean) => {
      state = reduceShellState(state, { type: 'setEditor', open });
    },
    requestFocus: (
      target: Parameters<typeof reduceShellState>[1] extends infer A
        ? A extends { type: 'requestFocus'; target: infer T }
          ? T
          : never
        : never,
    ) => {
      state = reduceShellState(state, { type: 'requestFocus', target });
    },
  };

  const handlers = createWorkbenchCommandHandlers({
    currentProject: fixtures.currentProject
      ? { id: fixtures.currentProject.project.id, archived: fixtures.currentProject.project.archivedAt !== null }
      : null,
    activeEditor: activeEditorSnapshot(fixtures.editorState),
    shell,
    setQuickOpenQuery: (query) => events.push(`quickOpen:${query}`),
    openFolder: () => events.push('project:openFolder'),
    openCloneDialog: () => events.push('project:cloneRepository'),
    requestAddWorkspace: (projectId) => events.push(`project:addWorkspace:${projectId}`),
    saveEditor: (key) => events.push(`editor:save:${key}`),
    closeEditorTab: (key) => events.push(`editor:closeTab:${key}`),
    switchEditorEol: (key, next) => events.push(`editor:toggleEol:${key}:${next}`),
    refreshGit: () => events.push('git:refresh'),
    initGit: () => events.push('git:init'),
  });

  const evaluate = () =>
    evaluateWorkbenchCommands(
      buildWorkbenchCommandContext({
        viewMode: toCompatCommandViewMode(state.route),
        currentProject: fixtures.currentProject,
        allProjects: fixtures.allProjects,
        openingFolder: false,
        treeState: fixtures.treeState,
        editorState: fixtures.editorState,
        git: fixtures.git,
        gitWorking: false,
        topPanels: {
          modelService: true,
          toolchain: true,
          dataManagement: true,
          globalInstructions: true,
        },
      }),
    );

  const flushFocus = (mountedSettings: ReadonlySet<SettingsSectionId> | 'all' = 'all') => {
    consumedSeq = dispatchShellFocusRequest(
      state,
      consumedSeq,
      (seq) => {
        state = reduceShellState(state, { type: 'consumeFocus', seq });
      },
      {
        onFilesFocus: (req) => filesFocus.push(req),
        onReviewFocus: (req) => reviewFocus.push(req),
        onArchivedFocus: (seq) => archivedFocus.push(seq),
        onHistoryFocus: (seq) => historyFocus.push(seq),
        getSettingsElement: (section) =>
          mountedSettings === 'all' || mountedSettings.has(section)
            ? { focus: () => focusedSettings.push(section) }
            : null,
      },
    );
  };

  return {
    getState: () => state,
    evaluate,
    run: (id: WorkbenchCommandId) => {
      const cmd = evaluate().find((item) => item.id === id);
      return executeWorkbenchCommand(cmd, handlers);
    },
    flushFocus,
    events,
    filesFocus,
    reviewFocus,
    archivedFocus,
    historyFocus,
    focusedSettings,
  };
}

test('all 23 WORKBENCH_COMMAND_IDS execute deterministically from all 5 routes with full route/pane/tab/focus pipeline', () => {
  assert.equal(WORKBENCH_COMMAND_IDS.length, 23);

  for (const route of SHELL_ROUTES) {
    // 1. view.workbench
    {
      const h = createHarness(route);
      const res = h.run('view.workbench');
      assert.deepEqual(res, { executed: true, id: 'view.workbench', afterExecute: 'close' }, route);
      assert.equal(h.getState().route, 'workbench', route);
    }

    // 2. view.project
    {
      const h = createHarness(route);
      const res = h.run('view.project');
      assert.deepEqual(res, { executed: true, id: 'view.project', afterExecute: 'close' }, route);
      assert.equal(h.getState().route, 'project', route);
    }

    // 3. view.history
    {
      const h = createHarness(route);
      const res = h.run('view.history');
      assert.deepEqual(res, { executed: true, id: 'view.history', afterExecute: 'close' }, route);
      assert.equal(h.getState().route, 'history', route);
      h.flushFocus();
      assert.deepEqual(h.historyFocus, [1], `${route}: history search focus seq`);
    }

    // 4-6. panel.focusFileTree / focusSearch / focusReplace (also verified at compact 900px viewport!)
    for (const [id, expectedTarget] of [
      ['panel.focusFileTree', 'tree'],
      ['panel.focusSearch', 'search'],
      ['panel.focusReplace', 'replace'],
    ] as const) {
      const h = createHarness(route, 900);
      const res = h.run(id);
      assert.deepEqual(res, { executed: true, id, afterExecute: 'close' }, `${route}:${id}`);
      const vis = resolveShellVisibility(h.getState());
      assert.equal(h.getState().route, 'workbench', `${route}:${id}`);
      assert.equal(vis.editorVisible, true, `${route}:${id} opens editor split`);
      assert.equal(vis.fileTreeVisible, true, `${route}:${id} expands file tree even at 900px`);
      h.flushFocus();
      assert.deepEqual(h.filesFocus, [{ target: expectedTarget, seq: 1 }], `${route}:${id}`);
      assert.equal(h.getState().focusRequest, null, `${route}:${id} single-consume clears request`);
      h.flushFocus();
      assert.equal(h.filesFocus.length, 1, `${route}:${id} must not re-fire after consume`);
    }

    // 7-10. panel.modelService / toolchain / dataManagement / globalInstructions -> settings + exact section + DOM focus
    for (const [id, section] of [
      ['panel.modelService', 'model'],
      ['panel.toolchain', 'toolchain'],
      ['panel.dataManagement', 'data'],
      ['panel.globalInstructions', 'instructions'],
    ] as const) {
      const h = createHarness(route);
      const res = h.run(id);
      assert.deepEqual(res, { executed: true, id, afterExecute: 'close' }, `${route}:${id}`);
      assert.equal(h.getState().route, 'settings', `${route}:${id}`);
      assert.equal(h.getState().settingsSection, section, `${route}:${id}`);
      // Before section DOM mounts, focusRequest stays unconsumed and retries once mounted.
      h.flushFocus(new Set());
      assert.deepEqual(h.focusedSettings, [], `${route}:${id} waits for DOM element`);
      assert.ok(h.getState().focusRequest !== null, `${route}:${id} keeps pending request until DOM ready`);
      h.flushFocus(new Set([section]));
      assert.deepEqual(h.focusedSettings, [section], `${route}:${id} focuses exact settings section`);
      assert.equal(h.getState().focusRequest, null, `${route}:${id} consumes seq once`);
    }

    // 11-12. quickOpen.files / quickOpen.projects -> keepOpen mode switch
    for (const [id, expectedQuery] of [
      ['quickOpen.files', ''],
      ['quickOpen.projects', '#'],
    ] as const) {
      const h = createHarness(route);
      const res = h.run(id);
      assert.deepEqual(res, { executed: true, id, afterExecute: 'keepOpen' }, `${route}:${id}`);
      assert.deepEqual(h.events, [`quickOpen:${expectedQuery}`], `${route}:${id}`);
    }

    // 13-16. project.openFolder / cloneRepository / addWorkspace / viewArchived
    {
      const h = createHarness(route);
      assert.equal(h.run('project.openFolder').executed, true);
      assert.equal(h.run('project.cloneRepository').executed, true);
      assert.equal(h.run('project.addWorkspace').executed, true);
      assert.equal(h.getState().route, 'project');
      assert.deepEqual(h.events, ['project:openFolder', 'project:cloneRepository', 'project:addWorkspace:proj-1']);
    }
    {
      const h = createHarness(route, 900);
      const res = h.run('project.viewArchived');
      assert.equal(res.executed, true, `${route}:project.viewArchived`);
      assert.equal(resolveShellVisibility(h.getState()).sidebarVisible, true, `${route}: expands sidebar`);
      h.flushFocus();
      assert.deepEqual(h.archivedFocus, [1], `${route}: focuses archived section`);
      assert.equal(h.getState().focusRequest, null);
    }

    // 17-19. editor.save / editor.closeTab / editor.toggleEol
    {
      const h = createHarness(route, 1280, { eol: 'lf' });
      assert.equal(h.run('editor.save').executed, true);
      assert.equal(resolveShellVisibility(h.getState()).editorVisible, true, `${route}:editor.save reveals editor`);
      const h2 = createHarness(route, 1280, { eol: 'lf' });
      assert.equal(h2.run('editor.toggleEol').executed, true);
      assert.equal(
        resolveShellVisibility(h2.getState()).editorVisible,
        true,
        `${route}:editor.toggleEol reveals editor`,
      );
      assert.equal(h2.run('editor.closeTab').executed, true);
      assert.deepEqual(h.events, ['editor:save:/work/demo/src/app.ts']);
      assert.deepEqual(h2.events, [
        'editor:toggleEol:/work/demo/src/app.ts:crlf',
        'editor:closeTab:/work/demo/src/app.ts',
      ]);
    }

    // 20-23. git.refresh / git.init / git.focusCommitBox / git.openBranchPicker
    {
      const h = createHarness(route, 1280, { gitState: 'notRepository' });
      assert.equal(h.run('git.refresh').executed, true);
      assert.equal(h.run('git.init').executed, true);
      assert.equal(h.getState().route, 'workbench');
      assert.equal(resolveShellVisibility(h.getState()).rightPanelVisible, true);
      assert.equal(h.getState().rightPanelTab, 'changes');
      h.flushFocus();
      assert.deepEqual(h.reviewFocus, [{ target: 'gitPanel', seq: 1 }]);
      assert.deepEqual(h.events, ['git:refresh', 'git:init']);
    }
    for (const [id, expectedTarget] of [
      ['git.focusCommitBox', 'commitBox'],
      ['git.openBranchPicker', 'branchPicker'],
    ] as const) {
      const h = createHarness(route, 1280, { gitState: 'ready' });
      const res = h.run(id);
      assert.deepEqual(res, { executed: true, id, afterExecute: 'close' }, `${route}:${id}`);
      assert.equal(h.getState().route, 'workbench', `${route}:${id}`);
      assert.equal(resolveShellVisibility(h.getState()).rightPanelVisible, true, `${route}:${id}`);
      assert.equal(h.getState().rightPanelTab, 'changes', `${route}:${id}`);
      h.flushFocus();
      assert.deepEqual(h.reviewFocus, [{ target: expectedTarget, seq: 1 }], `${route}:${id}`);
      assert.equal(resolveReviewFocusScope(expectedTarget, true), '仓库未提交改动', `${route}:${id} repo scope`);
      assert.equal(h.getState().focusRequest, null);
    }
  }
});

test('unavailability reasons pass through honestly across all 5 routes without firing handlers', () => {
  for (const route of SHELL_ROUTES) {
    const noProject = createHarness(route, 1280, { hasProject: false, hasFile: false });
    const res1 = noProject.run('panel.focusFileTree');
    assert.deepEqual(res1, { executed: false, reason: 'disabled', disabledReason: '当前没有活动项目' }, route);

    const nonGit = createHarness(route, 1280, { gitState: 'notRepository' });
    const res2 = nonGit.run('git.focusCommitBox');
    assert.deepEqual(res2, { executed: false, reason: 'disabled', disabledReason: '当前工作目录不是 Git 仓库' }, route);

    const readOnly = createHarness(route, 1280, { editable: false });
    const res3 = readOnly.run('editor.save');
    assert.equal(res3.executed, false);
    if (!res3.executed) assert.match(res3.disabledReason ?? '', /只读/);
  }
});

test('QuickOpen Esc returns focus to triggering element across keepOpen switches, while execute never steals target focus', () => {
  let triggerFocused = 0;
  const trigger: FocusableTarget = {
    isConnected: true,
    focus: () => {
      triggerFocused += 1;
    },
  };
  const tracker = createQuickOpenFocusTracker<FocusableTarget>();
  const h = createHarness('settings');

  // Open QuickOpen from trigger, execute keepOpen mode switch (quickOpen.projects), then Esc cancel -> restores trigger!
  tracker.onOpen(trigger);
  const keepOpenRes = h.run('quickOpen.projects');
  assert.deepEqual(keepOpenRes, { executed: true, id: 'quickOpen.projects', afterExecute: 'keepOpen' });
  tracker.onOpen({ isConnected: true, focus: () => assert.fail('mode switch must not overwrite original trigger') });
  const cancelled = tracker.onClose('cancel');
  assert.equal(cancelled.restored, true);
  assert.equal(triggerFocused, 1);

  // Open QuickOpen again, execute git.focusCommitBox -> closes with 'execute', does NOT steal focus back to trigger.
  tracker.onOpen(trigger);
  const execRes = h.run('git.focusCommitBox');
  assert.equal(execRes.executed, true);
  const afterExec = tracker.onClose('execute');
  assert.equal(afterExec.restored, false);
  assert.equal(triggerFocused, 1, 'execute close must leave focus on command target');
});

test('editor, project, and review command edge guards handle CRLF toggle, read-only/saving/binary tabs, and non-git scope', () => {
  // CRLF -> LF toggle and fallback EOL when tab.current is absent.
  const crlf = createHarness('workbench', 1280, { eol: 'crlf' });
  assert.equal(crlf.run('editor.toggleEol').executed, true);
  assert.deepEqual(crlf.events, ['editor:toggleEol:/work/demo/src/app.ts:lf']);

  const binaryTab: Tab = {
    key: '/work/demo/logo.png',
    workspaceId: 'ws-1',
    file: {
      workspaceId: 'ws-1',
      path: 'logo.png',
      target: '/work/demo/logo.png',
      inWorkspace: 'logo.png',
      version: { sha256: 'bin', size: 42 },
      content: { kind: 'binary' },
    },
    generation: 1,
    base: { sha256: 'bin', size: 42 },
    saving: false,
    savedHere: false,
  };
  const binSnap = activeEditorSnapshot({ tabs: [binaryTab], active: binaryTab.key, opening: false });
  assert.deepEqual(binSnap, { key: '/work/demo/logo.png', editable: false, saving: false, eol: 'lf' });
  assert.equal(activeEditorSnapshot({ tabs: [], opening: false }), null);

  // Read-only text tab must report editable: false (distinct from binary).
  const readOnlyFixtures = makeFixtures({ editable: false });
  assert.deepEqual(activeEditorSnapshot(readOnlyFixtures.editorState), {
    key: '/work/demo/src/app.ts',
    editable: false,
    saving: false,
    eol: 'lf',
  });

  // Direct handler calls must remain safe no-ops when editor is missing, read-only, or saving, or project is archived.
  const calls: string[] = [];
  const noopShell = {
    setRoute: (r: ShellRoute) => calls.push(`route:${r}`),
    setEditor: (open: boolean) => calls.push(`editor:${open}`),
    requestFocus: (t: string) => calls.push(`focus:${t}`),
  };
  const guarded = createWorkbenchCommandHandlers({
    currentProject: { id: 'p1', archived: true },
    activeEditor: { key: '/a', editable: false, saving: true, eol: 'lf' },
    shell: noopShell as Parameters<typeof createWorkbenchCommandHandlers>[0]['shell'],
    setQuickOpenQuery: () => calls.push('q'),
    openFolder: () => calls.push('open'),
    openCloneDialog: () => calls.push('clone'),
    requestAddWorkspace: () => calls.push('addWs'),
    saveEditor: () => calls.push('save'),
    closeEditorTab: () => calls.push('close'),
    switchEditorEol: () => calls.push('eol'),
    refreshGit: () => calls.push('gitRefresh'),
    initGit: () => calls.push('gitInit'),
  });
  guarded['project.addWorkspace']();
  guarded['editor.save']();
  guarded['editor.toggleEol']();
  assert.equal(calls.length, 0);

  const savingEditable = createWorkbenchCommandHandlers({
    currentProject: { id: 'p1', archived: false },
    activeEditor: { key: '/a', editable: true, saving: true, eol: 'lf' },
    shell: noopShell as Parameters<typeof createWorkbenchCommandHandlers>[0]['shell'],
    setQuickOpenQuery: () => calls.push('q'),
    openFolder: () => calls.push('open'),
    openCloneDialog: () => calls.push('clone'),
    requestAddWorkspace: () => calls.push('addWs'),
    saveEditor: () => calls.push('save'),
    closeEditorTab: () => calls.push('close'),
    switchEditorEol: () => calls.push('eol'),
    refreshGit: () => calls.push('gitRefresh'),
    initGit: () => calls.push('gitInit'),
  });
  savingEditable['editor.save']();
  assert.equal(calls.length, 0);

  const noFileHandlers = createWorkbenchCommandHandlers({
    currentProject: null,
    activeEditor: null,
    shell: noopShell as Parameters<typeof createWorkbenchCommandHandlers>[0]['shell'],
    setQuickOpenQuery: () => calls.push('q'),
    openFolder: () => calls.push('open'),
    openCloneDialog: () => calls.push('clone'),
    requestAddWorkspace: () => calls.push('addWs'),
    saveEditor: () => calls.push('save'),
    closeEditorTab: () => calls.push('close'),
    switchEditorEol: () => calls.push('eol'),
    refreshGit: () => calls.push('gitRefresh'),
    initGit: () => calls.push('gitInit'),
  });
  noFileHandlers['view.project']();
  noFileHandlers['editor.save']();
  noFileHandlers['editor.toggleEol']();
  noFileHandlers['editor.closeTab']();
  assert.equal(calls.length, 0);

  // Review scope resolver switches to repo scope for commitBox/branchPicker (when git exists) and session batch scope regardless of git.
  assert.equal(resolveReviewFocusScope('gitPanel', true), undefined);
  assert.equal(resolveReviewFocusScope('commitBox', false), undefined);
  assert.equal(resolveReviewFocusScope('branchPicker', false), undefined);
  assert.equal(resolveReviewFocusScope('sessionBatch', true), '本会话批次改动');
  assert.equal(resolveReviewFocusScope('sessionBatch', false), '本会话批次改动');
});

test('dispatchShellFocusRequest dispatches every settings section via shared SHELL_FOCUS_TARGETS descriptor', () => {
  for (const section of SETTINGS_SECTIONS) {
    let state = reduceShellState(createInitialShellState(1280), {
      type: 'requestFocus',
      target: `settings.${section.id}`,
    });
    const focused: SettingsSectionId[] = [];
    const consumedBeforeMount = dispatchShellFocusRequest(
      state,
      0,
      (seq) => {
        state = reduceShellState(state, { type: 'consumeFocus', seq });
      },
      {
        onFilesFocus: () => assert.fail('unexpected files focus'),
        onReviewFocus: () => assert.fail('unexpected review focus'),
        onArchivedFocus: () => assert.fail('unexpected archived focus'),
        onHistoryFocus: () => assert.fail('unexpected history focus'),
        getSettingsElement: () => null,
      },
    );
    assert.equal(consumedBeforeMount, 0, section.id);
    assert.ok(state.focusRequest !== null, section.id);

    const consumedAfterMount = dispatchShellFocusRequest(
      state,
      consumedBeforeMount,
      (seq) => {
        state = reduceShellState(state, { type: 'consumeFocus', seq });
      },
      {
        onFilesFocus: () => assert.fail('unexpected files focus'),
        onReviewFocus: () => assert.fail('unexpected review focus'),
        onArchivedFocus: () => assert.fail('unexpected archived focus'),
        onHistoryFocus: () => assert.fail('unexpected history focus'),
        getSettingsElement: (sec) => ({ focus: () => focused.push(sec) }),
      },
    );
    assert.equal(consumedAfterMount, 1, section.id);
    assert.deepEqual(focused, [section.id], section.id);
    assert.equal(state.focusRequest, null, section.id);
  }
});
