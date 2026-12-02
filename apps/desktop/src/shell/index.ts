export { GlobalBanners, type GlobalBannersProps } from './GlobalBanners.tsx';
export { ShellFrame, WorkbenchShellBody, type ShellFrameProps, type WorkbenchShellSlots } from './ShellLayout.tsx';
export {
  COMPACT_FILE_TREE_MAX_WIDTH,
  RIGHT_PANEL_TABS,
  SETTINGS_SECTIONS,
  SHELL_ROUTES,
  WIDE_VIEWPORT_MIN_WIDTH,
  canConsumeFocusRequest,
  createInitialShellState,
  isFocusTargetVisible,
  reduceShellState,
  resolveShellTitle,
  resolveShellVisibility,
  toCompatCommandViewMode,
  type CompatWorkbenchViewMode,
  type RightPanelTab,
  type SettingsSectionId,
  type ShellAction,
  type ShellFocusRequest,
  type ShellFocusTarget,
  type ShellRoute,
  type ShellState,
  type ShellVisibility,
} from './shellState.ts';
export { TitleBar, type TitleBarProps, type TitleBarWorkbenchControls } from './TitleBar.tsx';
export { useShellState, type ShellController } from './useShellState.ts';
