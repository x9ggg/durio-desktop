import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {
  buildWorkbenchCommandContext,
  evaluateWorkbenchCommands,
  matchWorkbenchCommands,
} from '../workbenchCommandView.ts';
import {
  SETTINGS_SECTIONS,
  SHELL_FOCUS_TARGETS,
  canConsumeFocusRequest,
  createInitialShellState,
  isFocusTargetVisible,
  reduceShellState,
  resolveShellTitle,
  resolveShellVisibility,
  toCompatCommandViewMode,
  type ShellAction,
  type ShellFocusTarget,
  type ShellState,
} from './shellState.ts';

function apply(initial: ShellState, ...actions: ShellAction[]): ShellState {
  return actions.reduce(reduceShellState, initial);
}

test('default startup shell state opens sidebar, collapses editor/rightPanel/terminal, and starts on workbench', () => {
  const state = createInitialShellState(1280);
  const vis = resolveShellVisibility(state);

  assert.equal(state.route, 'workbench');
  assert.equal(state.settingsSection, 'appearance');
  assert.equal(state.rightPanelTab, 'changes');
  assert.equal('rightPanelWide' in state, false, 'rightPanelWide belongs exclusively to rightPanelModel.ts');
  assert.equal(vis.isWide, true);
  assert.equal(vis.sidebarOpen, true);
  assert.equal(vis.sidebarAutoCollapsed, false);
  assert.equal(vis.sidebarVisible, true);
  assert.equal(vis.workbenchVisible, true);
  assert.equal(vis.projectVisible, false);
  assert.equal(vis.editorVisible, false);
  assert.equal(vis.fileTreeVisible, false);
  assert.equal(vis.rightPanelVisible, false);
  assert.equal(vis.terminalVisible, false);
  assert.equal(state.terminalEverOpened, false);
});

test('editor split and right panel are mutually exclusive in the right primary slot', () => {
  let state = createInitialShellState(1280);

  state = apply(state, { type: 'toggleEditor' });
  assert.equal(resolveShellVisibility(state).editorVisible, true);
  assert.equal(resolveShellVisibility(state).rightPanelVisible, false);

  // Toggling editor again on workbench closes it cleanly.
  state = apply(state, { type: 'toggleEditor' });
  assert.equal(resolveShellVisibility(state).editorVisible, false);
  state = apply(state, { type: 'toggleEditor' });
  assert.equal(resolveShellVisibility(state).editorVisible, true);

  // Toggling editor from settings when editor was ALREADY open returns to workbench keeping editor open.
  const editorStillOpen = apply(state, { type: 'openSettings' }, { type: 'toggleEditor' });
  assert.equal(editorStillOpen.route, 'workbench');
  assert.equal(editorStillOpen.editorOpen, true);

  state = apply(state, { type: 'toggleRightPanel', tab: 'verification' });
  assert.equal(resolveShellVisibility(state).editorVisible, false);
  assert.equal(resolveShellVisibility(state).rightPanelVisible, true);
  assert.equal(state.rightPanelTab, 'verification');

  state = apply(state, { type: 'setEditor', open: true });
  assert.equal(resolveShellVisibility(state).editorVisible, true);
  assert.equal(resolveShellVisibility(state).rightPanelVisible, false);

  // Switching tab while right panel is open keeps it open; clicking same tab toggles closed.
  state = apply(state, { type: 'setRightPanel', open: true, tab: 'changes' });
  state = apply(state, { type: 'toggleRightPanel', tab: 'usage' });
  assert.equal(state.rightPanelOpen, true);
  assert.equal(state.rightPanelTab, 'usage');
  state = apply(state, { type: 'toggleRightPanel', tab: 'usage' });
  assert.equal(state.rightPanelOpen, false);
});

test('viewport < 1280px auto-collapses sidebar on editor open and restores user intent on 1279 -> 1280 or editor close', () => {
  // User intent starts true.
  let state = createInitialShellState(1279);
  assert.equal(resolveShellVisibility(state).sidebarOpen, true);

  state = apply(state, { type: 'setEditor', open: true });
  let vis = resolveShellVisibility(state);
  assert.equal(vis.editorVisible, true);
  assert.equal(vis.sidebarAutoCollapsed, true);
  assert.equal(vis.sidebarOpen, false);
  assert.equal(vis.sidebarVisible, false);
  assert.equal(state.sidebarIntent, true);

  // Widening 1279 -> 1280 restores sidebar while keeping editor open.
  state = apply(state, { type: 'setViewportWidth', width: 1280 });
  vis = resolveShellVisibility(state);
  assert.equal(vis.isWide, true);
  assert.equal(vis.sidebarAutoCollapsed, false);
  assert.equal(vis.sidebarOpen, true);
  assert.equal(vis.sidebarVisible, true);
  assert.equal(vis.editorVisible, true);

  // Shrinking 1280 -> 1279 auto-collapses sidebar again, and closing editor restores intent.
  state = apply(state, { type: 'setViewportWidth', width: 1279 });
  assert.equal(resolveShellVisibility(state).sidebarOpen, false);
  state = apply(state, { type: 'setEditor', open: false });
  assert.equal(resolveShellVisibility(state).sidebarOpen, true);
  assert.equal(resolveShellVisibility(state).sidebarAutoCollapsed, false);

  // If user intentionally closed sidebar, 1279 -> 1280 must NOT force it open.
  let manualClosed = apply(
    createInitialShellState(1280),
    { type: 'setSidebar', open: false },
    { type: 'setViewportWidth', width: 1279 },
    { type: 'setEditor', open: true },
    { type: 'setViewportWidth', width: 1280 },
  );
  assert.equal(manualClosed.sidebarIntent, false);
  assert.equal(resolveShellVisibility(manualClosed).sidebarOpen, false);

  // At 900px narrow viewport with editor open, toggling sidebar explicitly re-opens sidebar and closes editor.
  manualClosed = apply(createInitialShellState(900), { type: 'setEditor', open: true }, { type: 'toggleSidebar' });
  assert.equal(resolveShellVisibility(manualClosed).sidebarOpen, true);
  assert.equal(resolveShellVisibility(manualClosed).editorVisible, false);
});

test('compact 900px viewport folds file tree by default, supports temporary toggle, and restores intent when widened', () => {
  let state = apply(createInitialShellState(900), { type: 'setEditor', open: true });
  const vis = resolveShellVisibility(state);
  assert.equal(vis.isCompactFileTree, true);
  assert.equal(vis.editorVisible, true);
  assert.equal(vis.fileTreeOpen, false);
  assert.equal(vis.fileTreeVisible, false);
  assert.equal(state.fileTreeIntent, true);

  // User temporarily expands file tree at 900px without losing intent.
  state = apply(state, { type: 'toggleFileTree' });
  assert.equal(resolveShellVisibility(state).fileTreeVisible, true);

  // Staying at compact boundary 1023px keeps compact mode and temporary open state.
  state = apply(state, { type: 'setViewportWidth', width: 1023 });
  assert.equal(resolveShellVisibility(state).isCompactFileTree, true);
  assert.equal(state.fileTreeTempOpen, true);

  // Closing editor or opening right panel or forcing sidebar at 900px clears fileTreeTempOpen.
  assert.equal(apply(state, { type: 'setEditor', open: false }).fileTreeTempOpen, false);
  assert.equal(apply(state, { type: 'setRightPanel', open: true }).fileTreeTempOpen, false);
  assert.equal(apply(state, { type: 'toggleSidebar' }).fileTreeTempOpen, false);

  // At compact boundary 1023px, setFileTree toggles only fileTreeTempOpen (never mutates fileTreeIntent).
  const compactClosed = apply(state, { type: 'setFileTree', open: false });
  assert.equal(compactClosed.fileTreeTempOpen, false);
  assert.equal(compactClosed.fileTreeIntent, true);

  // Crossing 1023 -> 1024 leaves compact mode, clears temp flag, and restores fileTreeIntent.
  state = apply(state, { type: 'setViewportWidth', width: 1024 });
  assert.equal(resolveShellVisibility(state).isCompactFileTree, false);
  assert.equal(state.fileTreeTempOpen, false);
  assert.equal(resolveShellVisibility(state).fileTreeVisible, true);

  // Explicit close on wide updates fileTreeIntent to false.
  state = apply(state, { type: 'toggleFileTree' });
  assert.equal(state.fileTreeIntent, false);
  assert.equal(resolveShellVisibility(state).fileTreeVisible, false);
});

test('5-page routing projects settings/trace to workbench compat context without affecting shell titles or visibility', () => {
  assert.equal(toCompatCommandViewMode('workbench'), 'workbench');
  assert.equal(toCompatCommandViewMode('settings'), 'workbench');
  assert.equal(toCompatCommandViewMode('trace'), 'workbench');
  assert.equal(toCompatCommandViewMode('project'), 'project');
  assert.equal(toCompatCommandViewMode('history'), 'history');

  let state = apply(createInitialShellState(1280), { type: 'openSettings', section: 'model' });
  const vis = resolveShellVisibility(state);
  assert.equal(state.route, 'settings');
  assert.equal(state.settingsSection, 'model');
  assert.equal(vis.settingsVisible, true);
  assert.equal(vis.workbenchVisible, false);
  assert.equal(vis.sidebarVisible, false);
  assert.equal(resolveShellTitle(state, 'demo-app'), '设置 · 模型服务与价格表');

  // Frozen workbenchCommandView.ts evaluates all 23 commands cleanly under settings/trace compat projection.
  const compatContext = buildWorkbenchCommandContext({
    viewMode: toCompatCommandViewMode(state.route),
    currentProject: null,
    allProjects: [],
    openingFolder: false,
    treeState: { listings: {}, expanded: [], working: false, busy: [] },
    editorState: { tabs: [], opening: false },
    git: {},
    gitWorking: false,
    topPanels: {
      modelService: true,
      toolchain: true,
      dataManagement: true,
      globalInstructions: true,
    },
  });
  const commands = evaluateWorkbenchCommands(compatContext);
  assert.equal(commands.length, 23);
  assert.equal(matchWorkbenchCommands(commands, '切换到工作台')[0]?.enabled, true);
  assert.equal(matchWorkbenchCommands(commands, '模型服务')[0]?.enabled, true);

  state = apply(state, { type: 'setRoute', route: 'trace' });
  assert.equal(resolveShellVisibility(state).traceVisible, true);
  assert.equal(resolveShellVisibility(state).workbenchVisible, false);
  assert.equal(resolveShellTitle(state, 'demo-app'), 'demo-app · 追踪');

  // Project route is rejected when there is no current project and reconciled if project disappears.
  state = apply(state, { type: 'setRoute', route: 'project', hasCurrentProject: false });
  assert.equal(state.route, 'workbench');
  state = apply(state, { type: 'setRoute', route: 'project', hasCurrentProject: true });
  assert.equal(state.route, 'project');
  assert.equal(resolveShellVisibility(state).projectVisible, true);
  assert.equal(resolveShellTitle(state, 'demo-app'), 'demo-app · 项目');
  state = apply(state, { type: 'reconcileProject', hasCurrentProject: false });
  assert.equal(state.route, 'workbench');

  state = apply(state, { type: 'setRoute', route: 'history' });
  assert.equal(resolveShellVisibility(state).historyVisible, true);
  assert.equal(resolveShellTitle(state, 'demo-app'), '历史搜索');
});

test('command focus pipeline reveals route/pane/tab and enforces single-consume seq on visible target', () => {
  // From settings at 900px narrow viewport, request files.replace -> switches to workbench, opens editor + fileTree.
  let state = apply(
    createInitialShellState(900),
    { type: 'openSettings', section: 'data' },
    { type: 'requestFocus', target: 'files.replace' },
  );
  assert.equal(state.route, 'workbench');
  assert.equal(resolveShellVisibility(state).editorVisible, true);
  assert.equal(resolveShellVisibility(state).fileTreeVisible, true);
  assert.equal(isFocusTargetVisible(state, 'files.replace'), true);

  const req1 = canConsumeFocusRequest(state, 'files.replace', 0);
  assert.deepEqual(req1, { target: 'files.replace', seq: 1 });
  // Already consumed seq cannot be re-consumed.
  assert.equal(canConsumeFocusRequest(state, 'files.replace', 1), null);
  // Different target cannot consume this request.
  assert.equal(canConsumeFocusRequest(state, 'files.search', 0), null);

  state = apply(state, { type: 'consumeFocus', seq: 1 });
  assert.equal(state.focusRequest, null);
  // Idempotent double consume is a no-op.
  assert.deepEqual(apply(state, { type: 'consumeFocus', seq: 1 }), state);

  // Request review.commitBox -> reveals rightPanel on changes tab and closes editor.
  state = apply(state, { type: 'requestFocus', target: 'review.commitBox' });
  assert.equal(resolveShellVisibility(state).editorVisible, false);
  assert.equal(resolveShellVisibility(state).rightPanelVisible, true);
  assert.equal(state.rightPanelTab, 'changes');
  assert.deepEqual(canConsumeFocusRequest(state, 'review.commitBox', 1), { target: 'review.commitBox', seq: 2 });

  // If pane becomes hidden before consumption, target is not visible and cannot be consumed.
  const hiddenReview = apply(state, { type: 'setRightPanel', open: false });
  assert.equal(isFocusTargetVisible(hiddenReview, 'review.commitBox'), false);
  assert.equal(canConsumeFocusRequest(hiddenReview, 'review.commitBox', 1), null);

  // Request sidebar.archived from settings at 900px with editor open reveals workbench + sidebar.
  const archivedState = apply(
    createInitialShellState(900),
    { type: 'setEditor', open: true },
    { type: 'openSettings', section: 'appearance' },
    { type: 'requestFocus', target: 'sidebar.archived' },
  );
  assert.equal(archivedState.route, 'workbench');
  assert.equal(resolveShellVisibility(archivedState).sidebarVisible, true);
  assert.equal(resolveShellVisibility(archivedState).editorVisible, false);
  assert.equal(isFocusTargetVisible(archivedState, 'sidebar.archived'), true);

  // Request settings.toolchain navigates to settings + toolchain section.
  const settingsFocus = apply(createInitialShellState(1280), { type: 'requestFocus', target: 'settings.toolchain' });
  assert.equal(settingsFocus.route, 'settings');
  assert.equal(settingsFocus.settingsSection, 'toolchain');
  assert.equal(isFocusTargetVisible(settingsFocus, 'settings.toolchain'), true);
  assert.equal(isFocusTargetVisible(settingsFocus, 'settings.model'), false);
  assert.equal(isFocusTargetVisible(createInitialShellState(1280), 'settings.appearance'), false);

  // Terminal toggle marks terminalEverOpened once opened and keeps it true when closed.
  let termState = apply(createInitialShellState(1280), { type: 'toggleTerminal' });
  assert.equal(resolveShellVisibility(termState).terminalVisible, true);
  assert.equal(termState.terminalEverOpened, true);
  termState = apply(termState, { type: 'toggleTerminal' });
  assert.equal(resolveShellVisibility(termState).terminalVisible, false);
  assert.equal(termState.terminalEverOpened, true);
});

test('edge cases: invalid viewport widths, route toggles from non-workbench routes, and panel setters preserve invariants', () => {
  // Non-positive or NaN viewport widths fall back safely without mutating valid width; positive width 1 is accepted.
  const base = createInitialShellState(Number.NaN);
  assert.equal(base.viewportWidth, 1280);
  assert.equal(createInitialShellState(1).viewportWidth, 1);
  assert.equal(apply(base, { type: 'setViewportWidth', width: 0 }), base);
  assert.equal(apply(base, { type: 'setViewportWidth', width: -10 }), base);
  assert.equal(apply(base, { type: 'setViewportWidth', width: 1280 }), base);
  assert.equal(apply(base, { type: 'setViewportWidth', width: 1023.4 }).viewportWidth, 1023);

  // At exactly 1280px (wide boundary), opening sidebar while editor is open keeps editor open.
  const wideCoexist = apply(
    createInitialShellState(1280),
    { type: 'setSidebar', open: false },
    { type: 'setEditor', open: true },
    { type: 'setSidebar', open: true },
  );
  assert.equal(wideCoexist.sidebarIntent, true);
  assert.equal(wideCoexist.editorOpen, true);

  // Same-route setRoute, reconcileProject, and setRightPanelTab no-ops preserve reference identity.
  assert.equal(apply(base, { type: 'setRoute', route: 'workbench' }), base);
  assert.equal(apply(base, { type: 'reconcileProject', hasCurrentProject: false }), base);
  assert.equal(apply(base, { type: 'setRightPanelTab', tab: base.rightPanelTab }), base);

  // Toggling editor, rightPanel, or terminal from settings returns to workbench and opens the target pane.
  const inSettings = apply(base, { type: 'openSettings' });
  assert.equal(inSettings.settingsSection, 'appearance');
  const fromSettingsEditor = apply(inSettings, { type: 'toggleEditor' });
  assert.equal(fromSettingsEditor.route, 'workbench');
  assert.equal(fromSettingsEditor.editorOpen, true);

  const fromSettingsRight = apply(inSettings, { type: 'toggleRightPanel', tab: 'process' });
  assert.equal(fromSettingsRight.route, 'workbench');
  assert.equal(fromSettingsRight.rightPanelOpen, true);
  assert.equal(fromSettingsRight.rightPanelTab, 'process');

  const fromSettingsTerm = apply(inSettings, { type: 'toggleTerminal' });
  assert.equal(fromSettingsTerm.route, 'workbench');
  assert.equal(fromSettingsTerm.terminalOpen, true);

  const fromSettingsSidebar = apply(inSettings, { type: 'toggleSidebar' });
  assert.equal(fromSettingsSidebar.route, 'workbench');
  assert.equal(resolveShellVisibility(fromSettingsSidebar).sidebarVisible, true);

  // Explicit setters: setRightPanelTab, setTerminal, setFileTree, requestFocus(history.search).
  let s = apply(
    base,
    { type: 'setRightPanelTab', tab: 'usage' },
    { type: 'setTerminal', open: true },
    { type: 'setTerminal', open: false },
    { type: 'setFileTree', open: false },
  );
  assert.equal(s.rightPanelTab, 'usage');
  assert.equal(s.terminalOpen, false);
  assert.equal(s.terminalEverOpened, true);
  assert.equal(s.fileTreeIntent, false);

  s = apply(s, { type: 'requestFocus', target: 'history.search' });
  assert.equal(s.route, 'history');
  assert.equal(isFocusTargetVisible(s, 'history.search'), true);
  assert.equal(canConsumeFocusRequest(s, 'history.search', 0)?.seq, 1);

  // Titles without project name fall back cleanly.
  assert.equal(resolveShellTitle(createInitialShellState(1280), null), 'durio');
  assert.equal(resolveShellTitle(apply(base, { type: 'setRoute', route: 'trace' }), ''), '追踪');
  assert.equal(
    resolveShellTitle(apply(base, { type: 'setRoute', route: 'project', hasCurrentProject: true }), '  '),
    '项目',
  );
});

test('resolveShellTitle displays project and session title on workbench, ignores session title on other routes, and derives settings labels from SETTINGS_SECTIONS', () => {
  const wb = createInitialShellState(1280);
  assert.equal(resolveShellTitle(wb, 'demo-app', '修复登录重试'), 'demo-app · 修复登录重试');
  assert.equal(resolveShellTitle(wb, 'demo-app', '  新会话  '), 'demo-app · 新会话');
  assert.equal(resolveShellTitle(wb, 'demo-app', '   '), 'demo-app');
  assert.equal(resolveShellTitle(wb, 'demo-app', null), 'demo-app');
  assert.equal(resolveShellTitle(wb, null, '新会话'), '新会话');
  assert.equal(resolveShellTitle(wb, '', ''), 'durio');

  // Non-workbench routes ignore currentSessionTitle.
  assert.equal(
    resolveShellTitle(apply(wb, { type: 'setRoute', route: 'trace' }), 'demo-app', '修复登录重试'),
    'demo-app · 追踪',
  );
  assert.equal(
    resolveShellTitle(
      apply(wb, { type: 'setRoute', route: 'project', hasCurrentProject: true }),
      'demo-app',
      '修复登录重试',
    ),
    'demo-app · 项目',
  );
  assert.equal(
    resolveShellTitle(apply(wb, { type: 'setRoute', route: 'history' }), 'demo-app', '修复登录重试'),
    '历史搜索',
  );

  // Every settings section title is derived from SETTINGS_SECTIONS.
  for (const section of SETTINGS_SECTIONS) {
    const inSection = apply(wb, { type: 'openSettings', section: section.id });
    assert.equal(resolveShellTitle(inSection, 'demo-app', '修复登录重试'), `设置 · ${section.label}`);
  }
});

test('SHELL_FOCUS_TARGETS is the single structured descriptor map for all focus targets', () => {
  assert.deepEqual(SHELL_FOCUS_TARGETS['files.tree'], { area: 'files', subtarget: 'tree' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['files.search'], { area: 'files', subtarget: 'search' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['files.replace'], { area: 'files', subtarget: 'replace' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['review.gitPanel'], { area: 'review', subtarget: 'gitPanel' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['review.commitBox'], { area: 'review', subtarget: 'commitBox' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['review.branchPicker'], { area: 'review', subtarget: 'branchPicker' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['history.search'], { area: 'history' });
  assert.deepEqual(SHELL_FOCUS_TARGETS['sidebar.archived'], { area: 'sidebar' });

  for (const section of SETTINGS_SECTIONS) {
    const target: ShellFocusTarget = `settings.${section.id}`;
    assert.deepEqual(SHELL_FOCUS_TARGETS[target], { area: 'settings', section: section.id });
  }
});
