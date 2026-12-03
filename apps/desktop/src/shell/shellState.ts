// macOS Overlay 满屏壳层状态机、响应式互斥与单次聚焦契约（票 163；纯 TS，无 DOM 依赖）。
// 唯一真相：五页路由、面板展开意图与窄口自动折叠规则全部在此计算，供 App.tsx 与 Wave 3–5 复用。

export const WIDE_VIEWPORT_MIN_WIDTH = 1280;
export const COMPACT_FILE_TREE_MAX_WIDTH = 1023;

export const SHELL_ROUTES = ['workbench', 'settings', 'trace', 'project', 'history'] as const;
export type ShellRoute = (typeof SHELL_ROUTES)[number];

export const SETTINGS_SECTIONS = [
  { id: 'appearance', label: '外观', icon: 'sun' },
  { id: 'model', label: '模型服务与价格表', icon: 'key' },
  { id: 'instructions', label: '全局指令', icon: 'book' },
  { id: 'toolchain', label: '工具链', icon: 'cpu' },
  { id: 'data', label: '数据与备份', icon: 'database' },
  { id: 'diagnostics', label: '网关与启动诊断', icon: 'shield' },
  { id: 'shortcuts', label: '快捷键', icon: 'keyboard' },
] as const;
export type SettingsSectionId = (typeof SETTINGS_SECTIONS)[number]['id'];

export const RIGHT_PANEL_TABS = [
  { id: 'changes', label: '改动' },
  { id: 'verification', label: '验证' },
  { id: 'process', label: '过程' },
  { id: 'usage', label: '用量' },
] as const;
export type RightPanelTab = (typeof RIGHT_PANEL_TABS)[number]['id'];

export type CompatWorkbenchViewMode = 'workbench' | 'project' | 'history';

export type ShellFocusTarget =
  | 'files.tree'
  | 'files.search'
  | 'files.replace'
  | 'review.gitPanel'
  | 'review.commitBox'
  | 'review.branchPicker'
  | 'history.search'
  | 'sidebar.archived'
  | 'settings.appearance'
  | 'settings.model'
  | 'settings.instructions'
  | 'settings.toolchain'
  | 'settings.data'
  | 'settings.diagnostics'
  | 'settings.shortcuts';

export type ShellFocusRequest = {
  readonly target: ShellFocusTarget;
  readonly seq: number;
};

export type ShellState = {
  readonly route: ShellRoute;
  readonly settingsSection: SettingsSectionId;
  readonly viewportWidth: number;
  readonly sidebarIntent: boolean;
  readonly editorOpen: boolean;
  readonly fileTreeIntent: boolean;
  readonly fileTreeTempOpen: boolean;
  readonly rightPanelOpen: boolean;
  readonly rightPanelTab: RightPanelTab;
  readonly rightPanelWide: boolean;
  readonly terminalOpen: boolean;
  readonly terminalEverOpened: boolean;
  readonly focusRequest: ShellFocusRequest | null;
  readonly nextFocusSeq: number;
};

export type ShellVisibility = {
  readonly isWide: boolean;
  readonly isCompactFileTree: boolean;
  readonly sidebarOpen: boolean;
  readonly sidebarAutoCollapsed: boolean;
  readonly sidebarVisible: boolean;
  readonly workbenchVisible: boolean;
  readonly editorVisible: boolean;
  readonly fileTreeOpen: boolean;
  readonly fileTreeVisible: boolean;
  readonly rightPanelVisible: boolean;
  readonly terminalVisible: boolean;
  readonly settingsVisible: boolean;
  readonly traceVisible: boolean;
  readonly projectVisible: boolean;
  readonly historyVisible: boolean;
};

export type ShellAction =
  | { readonly type: 'setRoute'; readonly route: ShellRoute; readonly hasCurrentProject?: boolean }
  | { readonly type: 'openSettings'; readonly section?: SettingsSectionId }
  | { readonly type: 'setViewportWidth'; readonly width: number }
  | { readonly type: 'toggleSidebar' }
  | { readonly type: 'setSidebar'; readonly open: boolean }
  | { readonly type: 'toggleEditor' }
  | { readonly type: 'setEditor'; readonly open: boolean }
  | { readonly type: 'toggleFileTree' }
  | { readonly type: 'setFileTree'; readonly open: boolean }
  | { readonly type: 'toggleRightPanel'; readonly tab?: RightPanelTab }
  | { readonly type: 'setRightPanel'; readonly open: boolean; readonly tab?: RightPanelTab }
  | { readonly type: 'setRightPanelTab'; readonly tab: RightPanelTab }
  | { readonly type: 'setRightPanelWide'; readonly wide: boolean }
  | { readonly type: 'toggleTerminal' }
  | { readonly type: 'setTerminal'; readonly open: boolean }
  | { readonly type: 'requestFocus'; readonly target: ShellFocusTarget }
  | { readonly type: 'consumeFocus'; readonly seq: number }
  | { readonly type: 'reconcileProject'; readonly hasCurrentProject: boolean };

const SETTINGS_SECTION_LABELS: Record<SettingsSectionId, string> = {
  appearance: '外观',
  model: '模型服务与价格表',
  instructions: '全局指令',
  toolchain: '工具链',
  data: '数据与备份',
  diagnostics: '网关与启动诊断',
  shortcuts: '快捷键',
};

type FocusTargetDescriptor =
  | { readonly area: 'files' }
  | { readonly area: 'review' }
  | { readonly area: 'history' }
  | { readonly area: 'sidebar' }
  | { readonly area: 'settings'; readonly section: SettingsSectionId };

const FOCUS_TARGET_MAP: Record<ShellFocusTarget, FocusTargetDescriptor> = {
  'files.tree': { area: 'files' },
  'files.search': { area: 'files' },
  'files.replace': { area: 'files' },
  'review.gitPanel': { area: 'review' },
  'review.commitBox': { area: 'review' },
  'review.branchPicker': { area: 'review' },
  'history.search': { area: 'history' },
  'sidebar.archived': { area: 'sidebar' },
  'settings.appearance': { area: 'settings', section: 'appearance' },
  'settings.model': { area: 'settings', section: 'model' },
  'settings.instructions': { area: 'settings', section: 'instructions' },
  'settings.toolchain': { area: 'settings', section: 'toolchain' },
  'settings.data': { area: 'settings', section: 'data' },
  'settings.diagnostics': { area: 'settings', section: 'diagnostics' },
  'settings.shortcuts': { area: 'settings', section: 'shortcuts' },
};

function normalizeViewportWidth(width: number, fallback: number): number {
  if (!Number.isFinite(width) || width <= 0) return fallback;
  return Math.round(width);
}

export function createInitialShellState(viewportWidth = WIDE_VIEWPORT_MIN_WIDTH): ShellState {
  return {
    route: 'workbench',
    settingsSection: 'appearance',
    viewportWidth: normalizeViewportWidth(viewportWidth, WIDE_VIEWPORT_MIN_WIDTH),
    sidebarIntent: true,
    editorOpen: false,
    fileTreeIntent: true,
    fileTreeTempOpen: false,
    rightPanelOpen: false,
    rightPanelTab: 'changes',
    rightPanelWide: false,
    terminalOpen: false,
    terminalEverOpened: false,
    focusRequest: null,
    nextFocusSeq: 1,
  };
}

function resolveSidebarState(state: ShellState, isWide: boolean, workbenchVisible: boolean) {
  const sidebarAutoCollapsed = workbenchVisible && state.editorOpen && !isWide;
  const sidebarOpen = sidebarAutoCollapsed ? false : state.sidebarIntent;
  const sidebarVisible = state.route !== 'settings' && sidebarOpen;
  return { sidebarAutoCollapsed, sidebarOpen, sidebarVisible };
}

function resolveWorkbenchPanes(state: ShellState, isCompactFileTree: boolean, workbenchVisible: boolean) {
  const editorVisible = workbenchVisible && state.editorOpen;
  const fileTreeOpen = isCompactFileTree ? state.fileTreeTempOpen : state.fileTreeIntent;
  return {
    editorVisible,
    fileTreeOpen,
    fileTreeVisible: editorVisible && fileTreeOpen,
    rightPanelVisible: workbenchVisible && state.rightPanelOpen,
    terminalVisible: workbenchVisible && state.terminalOpen,
  };
}

export function resolveShellVisibility(state: ShellState): ShellVisibility {
  const isWide = state.viewportWidth >= WIDE_VIEWPORT_MIN_WIDTH;
  const isCompactFileTree = state.viewportWidth <= COMPACT_FILE_TREE_MAX_WIDTH;
  const workbenchVisible = state.route === 'workbench';
  const sidebar = resolveSidebarState(state, isWide, workbenchVisible);
  const panes = resolveWorkbenchPanes(state, isCompactFileTree, workbenchVisible);
  return {
    isWide,
    isCompactFileTree,
    ...sidebar,
    workbenchVisible,
    ...panes,
    settingsVisible: state.route === 'settings',
    traceVisible: state.route === 'trace',
    projectVisible: state.route === 'project',
    historyVisible: state.route === 'history',
  };
}

/**
 * 仅供冻结模块 `workbenchCommandView.ts` 构造 `WorkbenchCommandContext.viewMode` 的显式兼容投影：
 * `'settings' | 'trace'` 映射为 `'workbench'`；壳层自身的可见性、标题与焦点调度绝不读取此投影。
 */
export function toCompatCommandViewMode(route: ShellRoute): CompatWorkbenchViewMode {
  if (route === 'project' || route === 'history') return route;
  return 'workbench';
}

function withProjectPrefix(projectName: string, suffix: string): string {
  return projectName ? `${projectName} · ${suffix}` : suffix;
}

const ROUTE_TITLE: Record<ShellRoute, (state: ShellState, projectName: string) => string> = {
  workbench: (_state, projectName) => projectName || 'durio',
  settings: (state) => `设置 · ${SETTINGS_SECTION_LABELS[state.settingsSection]}`,
  trace: (_state, projectName) => withProjectPrefix(projectName, '追踪'),
  project: (_state, projectName) => withProjectPrefix(projectName, '项目'),
  history: () => '历史搜索',
};

export function resolveShellTitle(state: ShellState, currentProjectName?: string | null): string {
  const projectName = currentProjectName?.trim() || '';
  return ROUTE_TITLE[state.route](state, projectName);
}

export function isFocusTargetVisible(state: ShellState, target: ShellFocusTarget): boolean {
  const vis = resolveShellVisibility(state);
  const descriptor = FOCUS_TARGET_MAP[target];
  if (descriptor.area === 'settings') return vis.settingsVisible && state.settingsSection === descriptor.section;
  if (descriptor.area === 'files') return vis.fileTreeVisible;
  if (descriptor.area === 'review') return vis.rightPanelVisible && state.rightPanelTab === 'changes';
  if (descriptor.area === 'history') return vis.historyVisible;
  return vis.sidebarVisible;
}

export function canConsumeFocusRequest(
  state: ShellState,
  target: ShellFocusTarget,
  consumedSeq: number,
): ShellFocusRequest | null {
  const req = state.focusRequest;
  if (!req || req.target !== target || req.seq <= consumedSeq) return null;
  return isFocusTargetVisible(state, target) ? req : null;
}

function applyRoute(state: ShellState, route: ShellRoute, hasCurrentProject?: boolean): ShellState {
  const resolvedRoute = route === 'project' && hasCurrentProject === false ? 'workbench' : route;
  return state.route === resolvedRoute ? state : { ...state, route: resolvedRoute };
}

function applyViewportWidth(state: ShellState, width: number): ShellState {
  const nextWidth = normalizeViewportWidth(width, state.viewportWidth);
  const leavingCompact = nextWidth > COMPACT_FILE_TREE_MAX_WIDTH;
  const nextTemp = leavingCompact ? false : state.fileTreeTempOpen;
  if (nextWidth === state.viewportWidth && nextTemp === state.fileTreeTempOpen) return state;
  return { ...state, viewportWidth: nextWidth, fileTreeTempOpen: nextTemp };
}

function applySidebar(state: ShellState, open: boolean): ShellState {
  if (!open) return { ...state, sidebarIntent: false };
  const isWide = state.viewportWidth >= WIDE_VIEWPORT_MIN_WIDTH;
  const nextRoute = state.route === 'settings' ? 'workbench' : state.route;
  const mustCloseEditor = !isWide && state.editorOpen;
  return {
    ...state,
    route: nextRoute,
    sidebarIntent: true,
    editorOpen: mustCloseEditor ? false : state.editorOpen,
    fileTreeTempOpen: mustCloseEditor ? false : state.fileTreeTempOpen,
  };
}

function applyEditor(state: ShellState, open: boolean): ShellState {
  if (!open) return { ...state, editorOpen: false, fileTreeTempOpen: false };
  return { ...state, route: 'workbench', editorOpen: true, rightPanelOpen: false };
}

function applyFileTree(state: ShellState, open: boolean): ShellState {
  const isCompact = state.viewportWidth <= COMPACT_FILE_TREE_MAX_WIDTH;
  if (isCompact) return { ...state, fileTreeTempOpen: open };
  return { ...state, fileTreeIntent: open };
}

function applyRightPanel(state: ShellState, open: boolean, tab?: RightPanelTab): ShellState {
  const nextTab = tab ?? state.rightPanelTab;
  if (!open) return { ...state, rightPanelOpen: false, rightPanelTab: nextTab };
  return {
    ...state,
    route: 'workbench',
    rightPanelOpen: true,
    rightPanelTab: nextTab,
    editorOpen: false,
    fileTreeTempOpen: false,
  };
}

function applyToggleRightPanel(state: ShellState, tab?: RightPanelTab): ShellState {
  if (state.route !== 'workbench') return applyRightPanel(state, true, tab);
  if (state.rightPanelOpen && tab && tab !== state.rightPanelTab) {
    return { ...state, rightPanelTab: tab };
  }
  return applyRightPanel(state, !state.rightPanelOpen, tab);
}

function applyTerminal(state: ShellState, open: boolean): ShellState {
  return {
    ...state,
    route: open ? 'workbench' : state.route,
    terminalOpen: open,
    terminalEverOpened: state.terminalEverOpened || open,
  };
}

function revealForFocusTarget(state: ShellState, target: ShellFocusTarget): ShellState {
  const descriptor = FOCUS_TARGET_MAP[target];
  if (descriptor.area === 'settings') return { ...state, route: 'settings', settingsSection: descriptor.section };
  if (descriptor.area === 'files') return applyFileTree(applyEditor(state, true), true);
  if (descriptor.area === 'review') return applyRightPanel(state, true, 'changes');
  if (descriptor.area === 'history') return { ...state, route: 'history' };
  return applySidebar(state, true);
}

function applyRequestFocus(state: ShellState, target: ShellFocusTarget): ShellState {
  const revealed = revealForFocusTarget(state, target);
  return {
    ...revealed,
    focusRequest: { target, seq: state.nextFocusSeq },
    nextFocusSeq: state.nextFocusSeq + 1,
  };
}

function applyOpenSettings(state: ShellState, section?: SettingsSectionId): ShellState {
  return { ...state, route: 'settings', settingsSection: section ?? state.settingsSection };
}

function applyConsumeFocus(state: ShellState, seq: number): ShellState {
  return state.focusRequest?.seq === seq ? { ...state, focusRequest: null } : state;
}

function applyReconcileProject(state: ShellState, hasCurrentProject: boolean): ShellState {
  return !hasCurrentProject && state.route === 'project' ? { ...state, route: 'workbench' } : state;
}

function applyRightPanelTab(state: ShellState, tab: RightPanelTab): ShellState {
  return state.rightPanelTab === tab ? state : { ...state, rightPanelTab: tab };
}

function applyRightPanelWide(state: ShellState, wide: boolean): ShellState {
  return state.rightPanelWide === wide ? state : { ...state, rightPanelWide: wide };
}

type ActionHandlerMap = {
  [K in ShellAction['type']]: (state: ShellState, action: Extract<ShellAction, { type: K }>) => ShellState;
};

const ACTION_HANDLERS: ActionHandlerMap = {
  setRoute: (state, action) => applyRoute(state, action.route, action.hasCurrentProject),
  openSettings: (state, action) => applyOpenSettings(state, action.section),
  setViewportWidth: (state, action) => applyViewportWidth(state, action.width),
  toggleSidebar: (state) => applySidebar(state, !resolveShellVisibility(state).sidebarVisible),
  setSidebar: (state, action) => applySidebar(state, action.open),
  toggleEditor: (state) => applyEditor(state, state.route !== 'workbench' ? true : !state.editorOpen),
  setEditor: (state, action) => applyEditor(state, action.open),
  toggleFileTree: (state) => applyFileTree(state, !resolveShellVisibility(state).fileTreeOpen),
  setFileTree: (state, action) => applyFileTree(state, action.open),
  toggleRightPanel: (state, action) => applyToggleRightPanel(state, action.tab),
  setRightPanel: (state, action) => applyRightPanel(state, action.open, action.tab),
  setRightPanelTab: (state, action) => applyRightPanelTab(state, action.tab),
  setRightPanelWide: (state, action) => applyRightPanelWide(state, action.wide),
  toggleTerminal: (state) => applyTerminal(state, state.route !== 'workbench' ? true : !state.terminalOpen),
  setTerminal: (state, action) => applyTerminal(state, action.open),
  requestFocus: (state, action) => applyRequestFocus(state, action.target),
  consumeFocus: (state, action) => applyConsumeFocus(state, action.seq),
  reconcileProject: (state, action) => applyReconcileProject(state, action.hasCurrentProject),
};

export function reduceShellState(state: ShellState, action: ShellAction): ShellState {
  const handler = ACTION_HANDLERS[action.type] as (s: ShellState, a: ShellAction) => ShellState;
  return handler(state, action);
}
