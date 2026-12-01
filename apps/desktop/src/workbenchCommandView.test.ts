// 票 160：QuickOpen `>` 工作台命令注册表、上下文可用性谓词、中英文模糊匹配、键盘导航、执行守卫与回焦状态机测试（接缝 ③）。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GitTreeStatus, OpenedFile, Project, ProjectView, WorkspaceView } from '@durio/protocol';
import type { EditorState, Tab } from './editorView.ts';
import type { TreeState } from './fileTreeView.ts';
import {
  dispatchQuickOpenShortcut,
  followQuickOpen,
  quickOpenCommandFilter,
  quickOpenView,
  type QuickOpenState,
} from './searchView.ts';
import {
  WORKBENCH_COMMAND_IDS,
  buildWorkbenchCommandContext,
  createQuickOpenFocusTracker,
  defaultQuickOpenIndex,
  evaluateWorkbenchCommands,
  executeWorkbenchCommand,
  matchWorkbenchCommands,
  moveQuickOpenIndex,
  resolveQuickOpenSubmit,
  type FocusableTarget,
  type WorkbenchCommandContext,
  type WorkbenchCommandHandlers,
  type WorkbenchCommandId,
} from './workbenchCommandView.ts';

function fullContext(overrides: Partial<WorkbenchCommandContext> = {}): WorkbenchCommandContext {
  return {
    viewMode: 'workbench',
    hasCurrentProject: true,
    projectArchived: false,
    openingFolder: false,
    filesPanelEnabled: true,
    archivedProjectCount: 2,
    topPanels: {
      modelService: true,
      toolchain: true,
      dataManagement: true,
      globalInstructions: true,
    },
    activeEditor: {
      key: '/work/demo/src/main.ts',
      editable: true,
      saving: false,
      eol: 'lf',
    },
    hasActiveWorkspace: true,
    gitState: 'ready',
    gitWorking: false,
    ...overrides,
  };
}

function makeHandlers() {
  const calls: WorkbenchCommandId[] = [];
  const handlers = Object.fromEntries(
    WORKBENCH_COMMAND_IDS.map((id) => [
      id,
      () => {
        calls.push(id);
      },
    ]),
  ) as WorkbenchCommandHandlers;
  return { handlers, calls };
}

test('exhaustive command registry declares every required command with unique IDs and zero placeholders', () => {
  const expectedIds: WorkbenchCommandId[] = [
    // 视图与面板 (12)
    'view.workbench',
    'view.project',
    'view.history',
    'panel.focusFileTree',
    'panel.focusSearch',
    'panel.focusReplace',
    'panel.modelService',
    'panel.toolchain',
    'panel.dataManagement',
    'panel.globalInstructions',
    'quickOpen.files',
    'quickOpen.projects',
    // 项目与工作目录 (4)
    'project.openFolder',
    'project.cloneRepository',
    'project.addWorkspace',
    'project.viewArchived',
    // 编辑器与当前工作目录 Git (7)
    'editor.save',
    'editor.closeTab',
    'editor.toggleEol',
    'git.refresh',
    'git.init',
    'git.focusCommitBox',
    'git.openBranchPicker',
  ];

  assert.deepEqual([...WORKBENCH_COMMAND_IDS], expectedIds);
  assert.equal(new Set(WORKBENCH_COMMAND_IDS).size, 23);

  // Every command in a Git-ready context except git.init executes its real bound handler;
  // git.init executes in a non-Git context. Thus all 23 commands are genuinely executable with zero no-ops.
  const gitCtx = fullContext({ gitState: 'ready' });
  const nonGitCtx = fullContext({ gitState: 'notRepository' });
  const { handlers, calls } = makeHandlers();

  const gitCommands = evaluateWorkbenchCommands(gitCtx);
  assert.equal(gitCommands.length, 23);
  for (const cmd of gitCommands) {
    assert.ok(cmd.title.trim().length > 0, `${cmd.id} must have a non-empty title`);
    assert.ok(cmd.keywords.length > 0, `${cmd.id} must declare search keywords`);
    if (cmd.id === 'git.init') {
      assert.equal(cmd.enabled, false);
      assert.equal(executeWorkbenchCommand(cmd, handlers).executed, false);
    } else {
      assert.equal(cmd.enabled, true, `${cmd.id} should be enabled in full Git context`);
      const res = executeWorkbenchCommand(cmd, handlers);
      assert.equal(res.executed, true);
      if (cmd.id === 'quickOpen.files' || cmd.id === 'quickOpen.projects') {
        assert.equal(res.afterExecute, 'keepOpen');
      } else {
        assert.equal(res.afterExecute, 'close');
      }
    }
  }

  const initCmd = evaluateWorkbenchCommands(nonGitCtx).find((c) => c.id === 'git.init')!;
  assert.equal(initCmd.enabled, true);
  assert.equal(executeWorkbenchCommand(initCmd, handlers).executed, true);

  assert.equal(new Set(calls).size, 23, 'all 23 commands must invoke distinct real handlers');
});

test('availability predicates honestly disable and explain commands across no-file, read-only, non-Git, Git, no-project, and archived-project contexts', () => {
  const byId = (ctx: WorkbenchCommandContext) =>
    new Map(evaluateWorkbenchCommands(ctx).map((cmd) => [cmd.id, cmd] as const));

  // 1. No open file -> disable save, closeTab, toggleEol with honest reason
  const noFile = byId(fullContext({ activeEditor: undefined }));
  for (const id of ['editor.save', 'editor.closeTab', 'editor.toggleEol'] as const) {
    assert.equal(noFile.get(id)?.enabled, false, `${id} disabled without open file`);
    assert.equal(noFile.get(id)?.disabledReason, '当前没有打开的文件');
  }

  // 2. Read-only open file -> closeTab stays enabled, save and toggleEol disabled with honest reason
  const readOnlyFile = byId(
    fullContext({
      activeEditor: {
        key: '/outside/readme.md',
        editable: false,
        saving: false,
        uneditableReason: '当前文件为只读（不在工作目录内）',
      },
    }),
  );
  assert.equal(readOnlyFile.get('editor.closeTab')?.enabled, true);
  assert.equal(readOnlyFile.get('editor.save')?.enabled, false);
  assert.match(readOnlyFile.get('editor.save')?.disabledReason ?? '', /只读/);
  assert.equal(readOnlyFile.get('editor.toggleEol')?.enabled, false);
  assert.match(readOnlyFile.get('editor.toggleEol')?.disabledReason ?? '', /只读/);

  // 3. Open editable file with CRLF shows honest target EOL in detail
  const crlfFile = byId(
    fullContext({ activeEditor: { key: '/work/a.ts', editable: true, saving: false, eol: 'crlf' } }),
  );
  assert.match(crlfFile.get('editor.toggleEol')?.detail ?? '', /CRLF.*LF/);

  // 4. Non-Git workspace -> enable git.init & git.refresh, disable CommitBox & BranchPicker
  const nonGit = byId(fullContext({ gitState: 'notRepository' }));
  assert.equal(nonGit.get('git.init')?.enabled, true);
  assert.equal(nonGit.get('git.refresh')?.enabled, true);
  assert.equal(nonGit.get('git.focusCommitBox')?.enabled, false);
  assert.equal(nonGit.get('git.focusCommitBox')?.disabledReason, '当前工作目录不是 Git 仓库');
  assert.equal(nonGit.get('git.openBranchPicker')?.enabled, false);
  assert.equal(nonGit.get('git.openBranchPicker')?.disabledReason, '当前工作目录不是 Git 仓库');

  // 5. Git workspace -> disable git.init, enable CommitBox & BranchPicker & refresh
  const isGit = byId(fullContext({ gitState: 'ready' }));
  assert.equal(isGit.get('git.init')?.enabled, false);
  assert.equal(isGit.get('git.init')?.disabledReason, '当前工作目录已是 Git 仓库');
  assert.equal(isGit.get('git.focusCommitBox')?.enabled, true);
  assert.equal(isGit.get('git.openBranchPicker')?.enabled, true);
  assert.equal(isGit.get('git.refresh')?.enabled, true);

  // 6. Welcome screen / no active project -> top panels, clone, openFolder, history, viewArchived, project switch stay enabled; project/workspace/editor/git commands disabled
  const noProject = byId(
    fullContext({
      hasCurrentProject: false,
      filesPanelEnabled: false,
      hasActiveWorkspace: false,
      activeEditor: undefined,
      gitState: 'none',
    }),
  );
  for (const id of [
    'view.workbench',
    'view.history',
    'panel.modelService',
    'panel.toolchain',
    'panel.dataManagement',
    'panel.globalInstructions',
    'quickOpen.projects',
    'project.openFolder',
    'project.cloneRepository',
    'project.viewArchived',
  ] as const) {
    assert.equal(noProject.get(id)?.enabled, true, `${id} must stay usable on welcome screen`);
  }
  for (const id of [
    'view.project',
    'panel.focusFileTree',
    'panel.focusSearch',
    'panel.focusReplace',
    'quickOpen.files',
    'project.addWorkspace',
    'git.refresh',
    'git.init',
    'git.focusCommitBox',
    'git.openBranchPicker',
  ] as const) {
    assert.equal(noProject.get(id)?.enabled, false, `${id} must be disabled without active project`);
    assert.equal(noProject.get(id)?.disabledReason, '当前没有活动项目');
  }

  // 7. Archived current project -> addWorkspace disabled with honest archived reason
  const archivedProject = byId(fullContext({ projectArchived: true }));
  assert.equal(archivedProject.get('project.addWorkspace')?.enabled, false);
  assert.match(archivedProject.get('project.addWorkspace')?.disabledReason ?? '', /已归档/);

  // 8. Transient/error states: saving, openingFolder, git loading/failed/working
  const saving = byId(
    fullContext({ activeEditor: { key: '/a.ts', editable: true, saving: true, eol: 'lf' }, openingFolder: true }),
  );
  assert.equal(saving.get('editor.save')?.enabled, false);
  assert.match(saving.get('editor.save')?.disabledReason ?? '', /正在保存/);
  assert.equal(saving.get('project.openFolder')?.enabled, false);
  assert.match(saving.get('project.openFolder')?.disabledReason ?? '', /正在打开/);

  const gitLoading = byId(fullContext({ gitState: 'loading' }));
  for (const id of ['git.init', 'git.focusCommitBox', 'git.openBranchPicker'] as const) {
    assert.equal(gitLoading.get(id)?.enabled, false);
    assert.match(gitLoading.get(id)?.disabledReason ?? '', /正在读取 Git 状态/);
  }
  const gitFailed = byId(fullContext({ gitState: 'failed' }));
  for (const id of ['git.init', 'git.focusCommitBox', 'git.openBranchPicker'] as const) {
    assert.equal(gitFailed.get(id)?.enabled, false);
    assert.match(gitFailed.get(id)?.disabledReason ?? '', /读取失败/);
  }
  const gitBusy = byId(fullContext({ gitState: 'notRepository', gitWorking: true }));
  assert.equal(gitBusy.get('git.init')?.enabled, false);
  assert.match(gitBusy.get('git.init')?.disabledReason ?? '', /正在进行/);
});

test('buildWorkbenchCommandContext derives predicates from real ProjectView, TreeState, EditorState, and GitTreeView', () => {
  const ws: WorkspaceView = {
    workspace: { id: 'ws-1', projectId: 'p-1', rootPath: '/work/durio', registeredAt: 10 },
    directory: { state: 'available', empty: false },
  };
  const project: Project = {
    id: 'p-1',
    name: 'Durio',
    createdAt: 10,
    pinnedAt: null,
    archivedAt: null,
    lastOpenedAt: 100,
    activeWorkspaceId: 'ws-1',
  };
  const activeProjectView: ProjectView = { project, workspaces: [ws], activeWorkspace: ws };
  const archivedProjectView: ProjectView = {
    project: { ...project, id: 'p-arch', name: 'Old', archivedAt: 200 },
    workspaces: [],
    activeWorkspace: null,
  };
  const openedFile: OpenedFile = {
    workspaceId: 'ws-1',
    path: 'src/index.ts',
    target: '/work/durio/src/index.ts',
    inWorkspace: 'src/index.ts',
    version: { sha256: 'abc', size: 12 },
    content: { kind: 'text', text: 'hello\n', encoding: 'utf8', eol: 'lf', mixedEol: false, readOnly: null },
  };
  const activeTab: Tab = {
    key: openedFile.target,
    workspaceId: 'ws-1',
    file: openedFile,
    generation: 1,
    base: openedFile.version,
    current: { revision: 2, eol: 'crlf' },
    saving: false,
    savedHere: false,
  };
  const editorState: EditorState = { tabs: [activeTab], active: activeTab.key, opening: false };
  const treeState: TreeState = { workspaceId: 'ws-1', listings: {}, expanded: [''], working: false, busy: [] };
  const gitStatus: GitTreeStatus = { state: 'notRepository', nested: [] };

  const ctx = buildWorkbenchCommandContext({
    viewMode: 'project',
    currentProject: activeProjectView,
    allProjects: [activeProjectView, archivedProjectView],
    openingFolder: false,
    treeState,
    editorState,
    git: { workspaceId: 'ws-1', status: gitStatus },
    gitWorking: false,
    topPanels: {
      modelService: true,
      toolchain: true,
      dataManagement: true,
      globalInstructions: true,
    },
  });

  assert.equal(ctx.hasCurrentProject, true);
  assert.equal(ctx.projectArchived, false);
  assert.equal(ctx.filesPanelEnabled, true);
  assert.equal(ctx.archivedProjectCount, 1);
  assert.equal(ctx.hasActiveWorkspace, true);
  assert.equal(ctx.gitState, 'notRepository');
  assert.deepEqual(ctx.activeEditor, {
    key: '/work/durio/src/index.ts',
    editable: true,
    saving: false,
    eol: 'crlf',
    uneditableReason: undefined,
  });

  // Non-text (binary) active tab & unavailable workspace
  const binaryFile: OpenedFile = {
    workspaceId: 'ws-1',
    path: 'assets/logo.bin',
    target: '/work/durio/assets/logo.bin',
    inWorkspace: 'assets/logo.bin',
    version: { sha256: 'def', size: 64 },
    content: { kind: 'binary' },
  };
  const binaryTab: Tab = {
    key: binaryFile.target,
    workspaceId: 'ws-1',
    file: binaryFile,
    generation: 1,
    base: binaryFile.version,
    saving: false,
    savedHere: false,
  };
  const unavailableWs: WorkspaceView = {
    ...ws,
    directory: { state: 'unavailable', problem: { kind: 'missing', detail: 'ENOENT' } },
  };
  const unavailableProject: ProjectView = {
    project,
    workspaces: [unavailableWs],
    activeWorkspace: unavailableWs,
  };
  const ctx2 = buildWorkbenchCommandContext({
    viewMode: 'workbench',
    currentProject: unavailableProject,
    allProjects: [unavailableProject],
    openingFolder: false,
    treeState: { listings: {}, expanded: [''], working: false, busy: [] },
    editorState: { tabs: [binaryTab], active: binaryTab.key, opening: false },
    git: {},
    gitWorking: false,
    topPanels: {
      modelService: true,
      toolchain: true,
      dataManagement: true,
      globalInstructions: true,
    },
  });
  assert.equal(ctx2.hasActiveWorkspace, false);
  assert.equal(ctx2.filesPanelEnabled, false);
  assert.equal(ctx2.gitState, 'none');
  assert.equal(ctx2.activeEditor?.editable, false);
  assert.equal(ctx2.activeEditor?.uneditableReason, '当前文件不是可编辑文本');
});

test('Chinese and English fuzzy matching finds commands accurately across titles, categories, and multi-token queries', () => {
  const all = evaluateWorkbenchCommands(fullContext());

  // Empty / whitespace filter keeps full list in declaration order
  assert.equal(matchWorkbenchCommands(all, '').length, 23);
  assert.equal(matchWorkbenchCommands(all, '   ').length, 23);

  // Chinese queries
  assert.equal(matchWorkbenchCommands(all, '全局替换')[0]?.id, 'panel.focusReplace');
  assert.equal(matchWorkbenchCommands(all, '分支')[0]?.id, 'git.openBranchPicker');
  assert.equal(matchWorkbenchCommands(all, '克隆')[0]?.id, 'project.cloneRepository');
  assert.equal(matchWorkbenchCommands(all, '全局指令')[0]?.id, 'panel.globalInstructions');
  assert.equal(matchWorkbenchCommands(all, '行尾')[0]?.id, 'editor.toggleEol');
  assert.equal(matchWorkbenchCommands(all, '已归档')[0]?.id, 'project.viewArchived');

  // English queries & acronyms / fuzzy subsequences
  assert.equal(matchWorkbenchCommands(all, 'replace')[0]?.id, 'panel.focusReplace');
  assert.equal(matchWorkbenchCommands(all, 'clone')[0]?.id, 'project.cloneRepository');
  assert.equal(matchWorkbenchCommands(all, 'branch')[0]?.id, 'git.openBranchPicker');
  assert.equal(matchWorkbenchCommands(all, 'commit')[0]?.id, 'git.focusCommitBox');
  assert.equal(matchWorkbenchCommands(all, 'crlf')[0]?.id, 'editor.toggleEol');
  assert.equal(matchWorkbenchCommands(all, 'toolchain')[0]?.id, 'panel.toolchain');
  assert.equal(matchWorkbenchCommands(all, 'backup')[0]?.id, 'panel.dataManagement');

  // Mixed CN/EN multi-token query
  assert.equal(matchWorkbenchCommands(all, 'git 刷新')[0]?.id, 'git.refresh');
  assert.equal(matchWorkbenchCommands(all, 'git init')[0]?.id, 'git.init');

  // Unmatched query yields empty list
  assert.deepEqual(matchWorkbenchCommands(all, 'zzzz-no-such-command'), []);
});

test('Up/Down keyboard navigation skips disabled commands cleanly and Enter never executes disabled commands', () => {
  const { handlers, calls } = makeHandlers();
  const nonGit = evaluateWorkbenchCommands(fullContext({ gitState: 'notRepository' }));
  // Filter to git commands: git.refresh (enabled), git.init (enabled), git.focusCommitBox (disabled), git.openBranchPicker (disabled)
  const gitList = nonGit.filter((c) => c.id.startsWith('git.'));
  assert.deepEqual(
    gitList.map((c) => [c.id, c.enabled]),
    [
      ['git.refresh', true],
      ['git.init', true],
      ['git.focusCommitBox', false],
      ['git.openBranchPicker', false],
    ],
  );

  // Default selects first enabled item (index 0: git.refresh)
  let index = defaultQuickOpenIndex(gitList);
  assert.equal(index, 0);

  // ArrowDown moves to index 1 (git.init), next ArrowDown skips disabled items 2 & 3 and wraps to 0
  index = moveQuickOpenIndex(gitList, index, 1);
  assert.equal(index, 1);
  index = moveQuickOpenIndex(gitList, index, 1);
  assert.equal(index, 0);

  // ArrowUp wraps backwards directly to last enabled item (index 1: git.init)
  index = moveQuickOpenIndex(gitList, index, -1);
  assert.equal(index, 1);

  // Enter executes active enabled item (git.init)
  const chosen = resolveQuickOpenSubmit(gitList, index);
  assert.equal(chosen?.id, 'git.init');
  const execResult = executeWorkbenchCommand(chosen, handlers);
  assert.equal(execResult.executed, true);
  assert.deepEqual(calls, ['git.init']);

  // When ALL matched items are disabled (e.g. searching CommitBox in non-Git dir):
  const onlyDisabled = matchWorkbenchCommands(nonGit, 'CommitBox');
  assert.equal(onlyDisabled.length, 1);
  assert.equal(onlyDisabled[0]?.enabled, false);
  assert.equal(defaultQuickOpenIndex(onlyDisabled), -1);
  assert.equal(moveQuickOpenIndex(onlyDisabled, -1, 1), -1);
  assert.equal(moveQuickOpenIndex(onlyDisabled, -1, -1), -1);
  assert.equal(resolveQuickOpenSubmit(onlyDisabled, -1), undefined);
  assert.equal(
    resolveQuickOpenSubmit(onlyDisabled, 0),
    undefined,
    'even forced index 0 must never resolve disabled item',
  );
  assert.equal(executeWorkbenchCommand(onlyDisabled[0], handlers).executed, false);
  assert.deepEqual(calls, ['git.init'], 'disabled command handler must never be called');
});

test('focus tracker restores previous trigger focus on Esc cancel, preserves trigger across mode switches, and never clobbers focus on command execution', () => {
  const makeTarget = (id: string, connected = true): FocusableTarget & { id: string; focused: number } => ({
    id,
    isConnected: connected,
    focused: 0,
    focus() {
      this.focused += 1;
    },
  });

  const trigger = makeTarget('trigger-btn');
  const quickInput = makeTarget('quick-open-input');
  const tracker = createQuickOpenFocusTracker<typeof trigger>();

  // 1. Open from trigger -> switch mode while still open -> Esc cancel restores original trigger (NOT quickInput!)
  tracker.onOpen(trigger);
  assert.equal(tracker.isOpen(), true);
  tracker.onOpen(quickInput);
  assert.equal(tracker.pendingReturnTarget()?.id, 'trigger-btn');
  const cancelRes = tracker.onClose('cancel');
  assert.equal(cancelRes.restored, true);
  assert.equal(trigger.focused, 1);
  assert.equal(quickInput.focused, 0);
  assert.equal(tracker.isOpen(), false);

  // 2. Open from trigger -> execute a command (e.g. focusReplace / cloneDialog / openBranchPicker) -> does NOT restore trigger!
  tracker.onOpen(trigger);
  const execRes = tracker.onClose('execute');
  assert.equal(execRes.restored, false);
  assert.equal(trigger.focused, 1, 'executing a command must not clobber newly intended focus back to trigger');
  assert.equal(tracker.pendingReturnTarget(), null);

  // 3. Disconnected trigger is safely skipped on cancel without throwing or focusing detached DOM
  const detached = makeTarget('detached-btn', false);
  tracker.onOpen(detached);
  const detachedRes = tracker.onClose('cancel');
  assert.equal(detachedRes.restored, false);
  assert.equal(detached.focused, 0);
});

test('end-to-end QuickOpen interaction: ⌘⇧P on welcome screen, disabled guard, keepOpen mode switch, Esc focus return, and command focus handoff', async () => {
  const states: QuickOpenState[] = [];
  let listFilesCalls = 0;
  let listProjectsCalls = 0;
  const quick = followQuickOpen(
    {
      list: async () => {
        listFilesCalls += 1;
        return { outcome: 'notListed', reason: { kind: 'noWorkspace' } };
      },
      listProjects: async () => {
        listProjectsCalls += 1;
        return [];
      },
    },
    (s) => states.push(s),
  );

  const tracker = createQuickOpenFocusTracker<FocusableTarget & { focused: number }>();
  const welcomeBtn = {
    isConnected: true,
    focused: 0,
    focus() {
      this.focused += 1;
    },
  };
  const { handlers, calls } = makeHandlers();
  handlers['quickOpen.projects'] = () => {
    calls.push('quickOpen.projects');
    quick.setQuery('#');
  };

  // Welcome screen (no active project): ⌘⇧P opens command mode directly without calling host.list
  const shortcut = dispatchQuickOpenShortcut(
    { metaKey: true, shiftKey: true, key: 'P', preventDefault() {} },
    {
      blocked: false,
      open: (initialQuery) => {
        tracker.onOpen(welcomeBtn);
        void quick.show(initialQuery);
      },
    },
  );
  assert.equal(shortcut, 'command');
  assert.equal(listFilesCalls, 0);
  assert.equal(quickOpenView(states.at(-1)!).mode, 'command');

  const welcomeCommands = evaluateWorkbenchCommands(
    fullContext({
      hasCurrentProject: false,
      filesPanelEnabled: false,
      hasActiveWorkspace: false,
      activeEditor: undefined,
      gitState: 'none',
    }),
  );

  // Filter to disabled command ('保存当前文件') -> Enter does nothing and QuickOpen stays open
  quick.setQuery('>保存');
  const saveMatches = matchWorkbenchCommands(welcomeCommands, quickOpenCommandFilter(states.at(-1)!.query));
  assert.equal(saveMatches[0]?.id, 'editor.save');
  assert.equal(saveMatches[0]?.enabled, false);
  const saveIndex = defaultQuickOpenIndex(saveMatches);
  assert.equal(saveIndex, -1);
  assert.equal(executeWorkbenchCommand(resolveQuickOpenSubmit(saveMatches, saveIndex), handlers).executed, false);
  assert.equal(states.at(-1)!.shown, true);
  assert.deepEqual(calls, []);

  // Execute keepOpen command ('切换到项目切换（#）') -> stays open, switches to '#' mode, preserves original trigger for Esc
  quick.setQuery('>项目切换');
  const switchMatches = matchWorkbenchCommands(welcomeCommands, quickOpenCommandFilter(states.at(-1)!.query));
  const switchCmd = resolveQuickOpenSubmit(switchMatches, defaultQuickOpenIndex(switchMatches));
  assert.equal(switchCmd?.id, 'quickOpen.projects');
  const switchResult = executeWorkbenchCommand(switchCmd, handlers);
  assert.deepEqual(switchResult, { executed: true, id: 'quickOpen.projects', afterExecute: 'keepOpen' });
  await new Promise((r) => setImmediate(r));
  assert.equal(states.at(-1)!.shown, true);
  assert.equal(quickOpenView(states.at(-1)!).mode, 'project');
  assert.equal(listProjectsCalls, 1);

  // Press Esc -> closes QuickOpen and restores focus back to original welcomeBtn
  quick.key('Escape');
  const cancelRes = tracker.onClose('cancel');
  assert.equal(states.at(-1)!.shown, false);
  assert.equal(cancelRes.restored, true);
  assert.equal(welcomeBtn.focused, 1);

  // Reopen via ⌘⇧P and execute '克隆仓库…' -> closes with 'execute' handoff, does NOT refocus welcomeBtn
  tracker.onOpen(welcomeBtn);
  await quick.show('>');
  quick.setQuery('>clone');
  const cloneMatches = matchWorkbenchCommands(welcomeCommands, quickOpenCommandFilter(states.at(-1)!.query));
  const cloneCmd = resolveQuickOpenSubmit(cloneMatches, defaultQuickOpenIndex(cloneMatches));
  assert.equal(cloneCmd?.id, 'project.cloneRepository');
  quick.hide();
  const handoffRes = tracker.onClose('execute');
  const cloneResult = executeWorkbenchCommand(cloneCmd, handlers);
  assert.equal(handoffRes.restored, false);
  assert.equal(welcomeBtn.focused, 1, 'CloneDialog handoff must not refocus welcomeBtn');
  assert.deepEqual(cloneResult, { executed: true, id: 'project.cloneRepository', afterExecute: 'close' });
  assert.deepEqual(calls, ['quickOpen.projects', 'project.cloneRepository']);
});
