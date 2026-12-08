import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { parseEditHistoryAction } from '../editor/editHistoryMenu.ts';
import { quickOpenShortcut } from '../searchView.ts';
import { SETTINGS_SECTIONS, type SettingsSectionId } from '../shell/shellState.ts';
import { evaluateWorkbenchCommands, type WorkbenchCommandContext } from '../workbenchCommandView.ts';
import {
  clampConcurrencyLimitValue,
  COMMAND_TO_SETTINGS_SECTION,
  DEFAULT_MAX_CONCURRENT_RUNS,
  describeAppearanceTheme,
  getSettingsSectionMeta,
  INSTRUCTIONS_SCOPE_DISTINCTION,
  MAX_CONCURRENT_RUNS_OPTIONS,
  nextSettingsSection,
  resolveSettingsFocusTarget,
  resolveSettingsSectionForCommand,
  SETTINGS_NAV_GROUPS,
  SETTINGS_SECTION_REGISTRY,
  toneToNoticeTone,
} from './settingsModel.ts';
import { allShortcutItems, SHORTCUT_GROUPS, SHORTCUTS_READONLY_NOTICE } from './shortcutsData.ts';

const readSrc = (relativePath: string) => readFileSync(new URL(relativePath, import.meta.url), 'utf8');

function sampleCommandContext(): WorkbenchCommandContext {
  return {
    viewMode: 'workbench',
    hasCurrentProject: true,
    projectArchived: false,
    openingFolder: false,
    filesPanelEnabled: true,
    archivedProjectCount: 0,
    topPanels: {
      modelService: true,
      toolchain: true,
      dataManagement: true,
      globalInstructions: true,
    },
    activeEditor: {
      key: 'ws-1:README.md',
      editable: true,
      saving: false,
      eol: 'lf',
    },
    hasActiveWorkspace: true,
    gitState: 'ready',
    gitWorking: false,
  };
}

test('settings registry covers all 7 SETTINGS_SECTIONS in exact order with 1-to-1 nav groups and zero placeholders', () => {
  assert.equal(SETTINGS_SECTION_REGISTRY.length, 7);
  assert.deepEqual(
    SETTINGS_SECTION_REGISTRY.map((s) => s.id),
    SETTINGS_SECTIONS.map((s) => s.id),
  );
  for (const section of SETTINGS_SECTIONS) {
    const meta = getSettingsSectionMeta(section.id);
    assert.equal(meta.label, section.label);
    assert.equal(meta.icon, section.icon);
    assert.ok(meta.subtitle.length > 0, `${section.id} must have a non-empty subtitle`);
    assert.equal(meta.focusTarget, `settings.${section.id}`);
    assert.equal(resolveSettingsFocusTarget(section.id), `settings.${section.id}`);
  }

  // Flattened nav groups match SETTINGS_SECTIONS 1-to-1 in order.
  const flattened = SETTINGS_NAV_GROUPS.flatMap((group) => group.items);
  assert.deepEqual(
    flattened.map((item) => item.id),
    SETTINGS_SECTIONS.map((s) => s.id),
  );
  assert.ok(SETTINGS_NAV_GROUPS.length >= 2, 'SettingsNav should organize the 7 sections into logical groups');
});

test('panel.* workbench commands map deterministically to their corresponding settings sections', () => {
  assert.equal(resolveSettingsSectionForCommand('panel.modelService'), 'model');
  assert.equal(resolveSettingsSectionForCommand('panel.toolchain'), 'toolchain');
  assert.equal(resolveSettingsSectionForCommand('panel.dataManagement'), 'data');
  assert.equal(resolveSettingsSectionForCommand('panel.globalInstructions'), 'instructions');

  assert.equal(resolveSettingsSectionForCommand('view.workbench'), undefined);
  assert.equal(resolveSettingsSectionForCommand('editor.save'), undefined);
  assert.deepEqual(Object.keys(COMMAND_TO_SETTINGS_SECTION).sort(), [
    'panel.dataManagement',
    'panel.globalInstructions',
    'panel.modelService',
    'panel.toolchain',
  ]);
});

test('SettingsNav keyboard navigation supports ArrowDown/ArrowUp wrap-around, Home/End, and ignores unrelated keys', () => {
  const ordered: readonly SettingsSectionId[] = SETTINGS_SECTIONS.map((s) => s.id);
  assert.equal(nextSettingsSection(ordered[0]!, 'ArrowDown'), ordered[1]);
  assert.equal(nextSettingsSection(ordered[ordered.length - 1]!, 'ArrowDown'), ordered[0]);
  assert.equal(nextSettingsSection(ordered[0]!, 'ArrowUp'), ordered[ordered.length - 1]);
  assert.equal(nextSettingsSection(ordered[2]!, 'ArrowUp'), ordered[1]);
  assert.equal(nextSettingsSection(ordered[4]!, 'Home'), ordered[0]);
  assert.equal(nextSettingsSection(ordered[1]!, 'End'), ordered[ordered.length - 1]);
  assert.equal(nextSettingsSection(ordered[0]!, 'Enter'), null);
  assert.equal(nextSettingsSection(ordered[0]!, 'Escape'), null);
  assert.equal(nextSettingsSection(ordered[0]!, 'ArrowLeft'), null);
});

test('appearance description clearly communicates effective Custard/Husk theme and system-follow state', () => {
  const sysLight = describeAppearanceTheme({ preference: 'system', effective: 'light' });
  assert.equal(sysLight.preferenceLabel, '跟随系统');
  assert.match(sysLight.effectiveLabel, /淡黄 · Custard/);
  assert.match(sysLight.summary, /跟随系统/);
  assert.match(sysLight.summary, /Monaco/);
  assert.match(sysLight.summary, /终端/);

  const sysDark = describeAppearanceTheme({ preference: 'system', effective: 'dark' });
  assert.equal(sysDark.preferenceLabel, '跟随系统');
  assert.match(sysDark.effectiveLabel, /夜 · Husk/);

  const fixedLight = describeAppearanceTheme({ preference: 'light', effective: 'light' });
  assert.equal(fixedLight.preferenceLabel, '淡黄 · Custard');
  assert.match(fixedLight.effectiveLabel, /淡黄 · Custard/);
  assert.doesNotMatch(fixedLight.summary, /跟随系统/);

  const fixedDark = describeAppearanceTheme({ preference: 'dark', effective: 'dark' });
  assert.equal(fixedDark.preferenceLabel, '夜 · Husk');
  assert.match(fixedDark.effectiveLabel, /夜 · Husk/);
});

test('global instructions terminology table clearly separates 全局指令, 项目说明文件, 规则文件, and 工作目录权限规则', () => {
  const terms = INSTRUCTIONS_SCOPE_DISTINCTION.map((item) => item.term);
  assert.deepEqual(terms, ['全局指令', '项目说明文件', '规则文件', '工作目录权限规则']);
  for (const item of INSTRUCTIONS_SCOPE_DISTINCTION) {
    assert.ok(item.scope.length > 0 && item.detail.length > 0);
  }
});

test('read-only shortcuts reference stays in exact parity with workbenchCommandView.ts and real keyboard handlers', () => {
  assert.match(SHORTCUTS_READONLY_NOTICE, /只读|暂不支持自定义/);
  assert.ok(SHORTCUT_GROUPS.length >= 3, 'shortcuts should be organized by real interaction scope');

  const items = allShortcutItems();
  assert.ok(items.length >= 10, 'shortcuts list should document all real implemented shortcuts');
  assert.equal(new Set(items.map((item) => item.id)).size, items.length, 'shortcut ids must be unique');

  // 1. Every command in workbenchCommandView.ts that declares a shortcut must exist in SHORTCUT_GROUPS with exact key parity.
  const commandsWithShortcuts = evaluateWorkbenchCommands(sampleCommandContext()).filter((cmd) =>
    Boolean(cmd.shortcut),
  );
  assert.ok(commandsWithShortcuts.length >= 3, 'expected quickOpen.files, quickOpen.projects, editor.save shortcuts');
  for (const cmd of commandsWithShortcuts) {
    const entry = items.find((item) => item.commandId === cmd.id);
    assert.ok(entry, `missing shortcut reference entry for workbench command ${cmd.id} (${cmd.shortcut})`);
    assert.equal(entry.keys, cmd.shortcut, `shortcut key drift for command ${cmd.id}`);
  }

  // 2. Real quickOpenShortcut handler matches ⌘P and ⌘⇧P entries.
  assert.equal(quickOpenShortcut({ metaKey: true, key: 'p' }), 'file');
  assert.equal(quickOpenShortcut({ metaKey: true, shiftKey: true, key: 'p' }), 'command');
  assert.ok(items.some((item) => item.keys === '⌘P'));
  assert.ok(items.some((item) => item.keys === '⌘⇧P'));

  // 3. Real handler source audit: every documented sourceFile exists and actually implements the referenced handler.
  const monacoSource = readSrc('../monacoBinding.ts');
  assert.match(monacoSource, /KeyMod\.CtrlCmd \| monaco\.KeyCode\.KeyS/);
  assert.ok(items.some((item) => item.keys === '⌘S' && item.sourceFile === 'monacoBinding.ts'));

  const fileTreeSource = readSrc('../fileTreeView.ts');
  assert.match(fileTreeSource, /event\.key === 'F2'/);
  assert.match(fileTreeSource, /meta && lower === 'a'/);
  assert.match(fileTreeSource, /meta && event\.shiftKey && lower === 'm'/);
  assert.match(fileTreeSource, /event\.key === 'Backspace' \|\| event\.key === 'Delete'/);
  assert.match(fileTreeSource, /event\.key === 'Escape'/);
  assert.ok(items.some((item) => item.keys === 'F2' && item.sourceFile === 'fileTreeView.ts'));
  assert.ok(items.some((item) => item.keys === '⌘A' && item.sourceFile === 'fileTreeView.ts'));
  assert.ok(items.some((item) => item.keys === '⌘⇧M' && item.sourceFile === 'fileTreeView.ts'));
  assert.ok(items.some((item) => item.keys.includes('Delete') && item.sourceFile === 'fileTreeView.ts'));
  assert.ok(items.some((item) => item.keys === 'Esc' && item.sourceFile === 'fileTreeView.ts'));

  // 4. Native Edit menu undo/redo routing parity (⌘Z / ⇧⌘Z -> editHistoryMenu.ts & native_menu.rs).
  assert.equal(parseEditHistoryAction({ action: 'undo' }), 'undo');
  assert.equal(parseEditHistoryAction({ action: 'redo' }), 'redo');
  const editHistorySource = readSrc('../editor/editHistoryMenu.ts');
  assert.match(editHistorySource, /value === 'undo' \|\| value === 'redo'/);
  assert.match(editHistorySource, /monacoEditor\.trigger\('menu', action, null\)/);
  assert.match(editHistorySource, /env\.execCommand\(action\)/);
  const nativeMenuSource = readSrc('../../src-tauri/src/native_menu.rs');
  assert.match(nativeMenuSource, /ACCEL_UNDO: &str = "CmdOrCtrl\+Z"/);
  assert.match(nativeMenuSource, /ACCEL_REDO: &str = "CmdOrCtrl\+Shift\+Z"/);
  assert.ok(items.some((item) => item.keys === '⌘Z' && item.sourceFile === 'editor/editHistoryMenu.ts'));
  assert.ok(items.some((item) => item.keys === '⇧⌘Z' && item.sourceFile === 'editor/editHistoryMenu.ts'));

  // 5. ChatComposer Enter (send) and ⇧Enter (newline) parity.
  const chatComposerSource = readSrc('../chat/ChatComposer.tsx');
  assert.match(chatComposerSource, /e\.key === 'Enter' && !e\.shiftKey/);
  assert.ok(items.some((item) => item.keys === 'Enter' && item.sourceFile === 'chat/ChatComposer.tsx'));
  assert.ok(items.some((item) => item.keys === '⇧Enter' && item.sourceFile === 'chat/ChatComposer.tsx'));

  // 6. Esc handlers parity across QuickOpen (FilesPanel.tsx) and native modal Dialog (ui/Dialog.tsx).
  const filesPanelSource = readSrc('../FilesPanel.tsx');
  assert.match(filesPanelSource, /e\.key === 'Escape'/);
  assert.ok(items.some((item) => item.keys === 'Esc' && item.sourceFile === 'FilesPanel.tsx'));
  const dialogSource = readSrc('../ui/Dialog.tsx');
  assert.match(dialogSource, /handleDialogCancel/);
  assert.ok(items.some((item) => item.keys === 'Esc' && item.sourceFile === 'ui/Dialog.tsx'));

  // 7. Every sourceFile listed in shortcut items must resolve to a real file in apps/desktop/src/.
  for (const item of items) {
    const src = readSrc(`../${item.sourceFile}`);
    assert.ok(src.length > 0, `referenced sourceFile ${item.sourceFile} must be non-empty`);
  }
});

test('票 173: execution concurrency setting exposes 1–4 (default 2) via Segmented in appearance section', () => {
  assert.equal(DEFAULT_MAX_CONCURRENT_RUNS, 2);
  assert.deepEqual(
    MAX_CONCURRENT_RUNS_OPTIONS.map((o) => o.value),
    ['1', '2', '3', '4'],
  );
  assert.equal(clampConcurrencyLimitValue(0), '1');
  assert.equal(clampConcurrencyLimitValue(2), '2');
  assert.equal(clampConcurrencyLimitValue(5), '4');
  const settingsView = readSrc('./SettingsView.tsx');
  assert.match(settingsView, /同时运行上限/);
  assert.match(settingsView, /MAX_CONCURRENT_RUNS_OPTIONS/);
});

test('toneToNoticeTone maps every semantic tone deterministically to ui/Notice tone', () => {
  assert.equal(toneToNoticeTone('ok'), 'ok');
  assert.equal(toneToNoticeTone('err'), 'err');
  assert.equal(toneToNoticeTone('active'), 'warn');
  assert.equal(toneToNoticeTone('muted'), 'info');
});
