import { useCallback, useEffect, useMemo, useReducer } from 'react';
import {
  WIDE_VIEWPORT_MIN_WIDTH,
  createInitialShellState,
  reduceShellState,
  resolveShellVisibility,
  type RightPanelTab,
  type SettingsSectionId,
  type ShellFocusTarget,
  type ShellRoute,
  type ShellState,
  type ShellVisibility,
} from './shellState.ts';

function readWindowWidth(): number {
  if (typeof window === 'undefined') return WIDE_VIEWPORT_MIN_WIDTH;
  return window.innerWidth || WIDE_VIEWPORT_MIN_WIDTH;
}

export type ShellController = {
  readonly state: ShellState;
  readonly visibility: ShellVisibility;
  readonly setRoute: (route: ShellRoute, hasCurrentProject?: boolean) => void;
  readonly openSettings: (section?: SettingsSectionId) => void;
  readonly toggleSidebar: () => void;
  readonly setSidebar: (open: boolean) => void;
  readonly toggleEditor: () => void;
  readonly setEditor: (open: boolean) => void;
  readonly toggleFileTree: () => void;
  readonly setFileTree: (open: boolean) => void;
  readonly toggleRightPanel: (tab?: RightPanelTab) => void;
  readonly openRightPanel: (tab?: RightPanelTab) => void;
  readonly closeRightPanel: () => void;
  readonly setRightPanelTab: (tab: RightPanelTab) => void;
  readonly setRightPanelWide: (wide: boolean) => void;
  readonly toggleTerminal: () => void;
  readonly setTerminal: (open: boolean) => void;
  readonly requestFocus: (target: ShellFocusTarget) => void;
  readonly consumeFocus: (seq: number) => void;
  readonly reconcileProject: (hasCurrentProject: boolean) => void;
};

/** 壳层状态 React 宿主：监听视口宽度变化并暴露给 App.tsx 与 Wave 3 槽位的声明式控制契约。 */
export function useShellState(): ShellController {
  const [state, dispatch] = useReducer(reduceShellState, undefined, () => createInitialShellState(readWindowWidth()));

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onResize = () => dispatch({ type: 'setViewportWidth', width: readWindowWidth() });
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const visibility = useMemo(() => resolveShellVisibility(state), [state]);

  const setRoute = useCallback(
    (route: ShellRoute, hasCurrentProject?: boolean) => dispatch({ type: 'setRoute', route, hasCurrentProject }),
    [],
  );
  const openSettings = useCallback((section?: SettingsSectionId) => dispatch({ type: 'openSettings', section }), []);
  const toggleSidebar = useCallback(() => dispatch({ type: 'toggleSidebar' }), []);
  const setSidebar = useCallback((open: boolean) => dispatch({ type: 'setSidebar', open }), []);
  const toggleEditor = useCallback(() => dispatch({ type: 'toggleEditor' }), []);
  const setEditor = useCallback((open: boolean) => dispatch({ type: 'setEditor', open }), []);
  const toggleFileTree = useCallback(() => dispatch({ type: 'toggleFileTree' }), []);
  const setFileTree = useCallback((open: boolean) => dispatch({ type: 'setFileTree', open }), []);
  const toggleRightPanel = useCallback((tab?: RightPanelTab) => dispatch({ type: 'toggleRightPanel', tab }), []);
  const openRightPanel = useCallback((tab?: RightPanelTab) => dispatch({ type: 'setRightPanel', open: true, tab }), []);
  const closeRightPanel = useCallback(() => dispatch({ type: 'setRightPanel', open: false }), []);
  const setRightPanelTab = useCallback((tab: RightPanelTab) => dispatch({ type: 'setRightPanelTab', tab }), []);
  const setRightPanelWide = useCallback((wide: boolean) => dispatch({ type: 'setRightPanelWide', wide }), []);
  const toggleTerminal = useCallback(() => dispatch({ type: 'toggleTerminal' }), []);
  const setTerminal = useCallback((open: boolean) => dispatch({ type: 'setTerminal', open }), []);
  const requestFocus = useCallback((target: ShellFocusTarget) => dispatch({ type: 'requestFocus', target }), []);
  const consumeFocus = useCallback((seq: number) => dispatch({ type: 'consumeFocus', seq }), []);
  const reconcileProject = useCallback(
    (hasCurrentProject: boolean) => dispatch({ type: 'reconcileProject', hasCurrentProject }),
    [],
  );

  return useMemo(
    () => ({
      state,
      visibility,
      setRoute,
      openSettings,
      toggleSidebar,
      setSidebar,
      toggleEditor,
      setEditor,
      toggleFileTree,
      setFileTree,
      toggleRightPanel,
      openRightPanel,
      closeRightPanel,
      setRightPanelTab,
      setRightPanelWide,
      toggleTerminal,
      setTerminal,
      requestFocus,
      consumeFocus,
      reconcileProject,
    }),
    [
      state,
      visibility,
      setRoute,
      openSettings,
      toggleSidebar,
      setSidebar,
      toggleEditor,
      setEditor,
      toggleFileTree,
      setFileTree,
      toggleRightPanel,
      openRightPanel,
      closeRightPanel,
      setRightPanelTab,
      setRightPanelWide,
      toggleTerminal,
      setTerminal,
      requestFocus,
      consumeFocus,
      reconcileProject,
    ],
  );
}
