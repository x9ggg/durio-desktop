export { SettingRow, SettingsSection, type SettingRowProps, type SettingsSectionProps } from './SettingsSection.tsx';
export { SettingsView, type SettingsViewProps } from './SettingsView.tsx';
export {
  COMMAND_TO_SETTINGS_SECTION,
  INSTRUCTIONS_SCOPE_DISTINCTION,
  SETTINGS_NAV_GROUPS,
  SETTINGS_SECTION_REGISTRY,
  describeAppearanceTheme,
  getSettingsSectionMeta,
  nextSettingsSection,
  resolveSettingsFocusTarget,
  resolveSettingsSectionForCommand,
  type AppearanceSummary,
  type InstructionScopeComparisonItem,
  type SettingsGroupId,
  type SettingsNavGroup,
  type SettingsPanelCommandId,
  type SettingsSectionMeta,
} from './settingsModel.ts';
export {
  SHORTCUTS_READONLY_NOTICE,
  SHORTCUT_GROUPS,
  allShortcutItems,
  type ShortcutCategoryId,
  type ShortcutGroup,
  type ShortcutReferenceItem,
} from './shortcutsData.ts';
