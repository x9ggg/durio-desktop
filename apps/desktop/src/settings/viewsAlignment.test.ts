import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const readSrc = (relativePath: string) => readFileSync(new URL(relativePath, import.meta.url), 'utf8');

test('ProjectPage removes embedded second VerificationPanel while preserving data-section="verification" entry and .du-page shell', () => {
  const projectPage = readSrc('../ProjectPage.tsx');

  // Single VerificationPanel invariant: ProjectPage must neither import nor mount VerificationPanel.
  assert.doesNotMatch(
    projectPage,
    /import\s*\{[^}]*\bVerificationPanel\b[^}]*\}\s*from\s*['"]\.\/VerificationPanel\.tsx['"]/,
    'ProjectPage must not import VerificationPanel (single VerificationPanel lives in workbench right panel)',
  );
  assert.doesNotMatch(
    projectPage,
    /<VerificationPanel\b/,
    'ProjectPage must not mount a second VerificationPanel instance',
  );

  // Must preserve #144 verification section entry and jump button.
  assert.match(projectPage, /data-section="verification"/);
  assert.match(projectPage, /打开 Verification 面板/);
  assert.match(projectPage, /onOpenVerification\?: \(\) => void;/);

  // Must remain backwards-compatible with App.tsx passing optional editor prop.
  assert.match(projectPage, /editor\?: Editor;/);

  // Must align to Proto 20 .du-page layout and src/ui/ primitives.
  assert.match(projectPage, /\bdu-page\b/);
  assert.match(projectPage, /from '\.\/ui\/index\.ts'/);
});

test('HistorySearchPanel aligns to .du-page shell and src/ui/ SearchField while preserving FTS5 contracts', () => {
  const historyPanel = readSrc('../HistorySearchPanel.tsx');

  assert.match(historyPanel, /\bdu-page\b/);
  assert.match(historyPanel, /import\s*\{[^}]*\bSearchField\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.match(historyPanel, /<SearchField\b/);
  assert.match(historyPanel, /focusSeq/);
  assert.match(historyPanel, /onOpenHit/);
  assert.match(historyPanel, /FILTER_CHIPS/);
});

test('SettingsView mounts all 7 real sections with PriceBookPanel, diagnosticsSlot, keyboard nav, and read-only shortcuts', () => {
  const settingsView = readSrc('./SettingsView.tsx');
  const modelService = readSrc('../ModelServicePanel.tsx');

  // Left 240px SettingsNav + return-to-workbench button + keyboard navigation.
  assert.match(settingsView, /du-snav-pane/);
  assert.match(settingsView, /onBackToWorkbench/);
  assert.match(settingsView, /nextSettingsSection/);
  assert.match(settingsView, /aria-current=\{active \? 'page' : undefined\}/);

  // All 7 real sections mounted via SECTION_RENDERERS with zero placeholders.
  assert.match(settingsView, /SECTION_RENDERERS/);
  assert.match(settingsView, /\bappearance:/);
  assert.match(settingsView, /<Segmented\b/);
  assert.match(settingsView, /THEME_OPTIONS/);
  assert.match(settingsView, /\bmodel:/);
  assert.match(settingsView, /<ModelServicePanel\b/);
  assert.match(modelService, /<PriceBookPanel\b/);
  assert.match(settingsView, /\binstructions:/);
  assert.match(settingsView, /<GlobalInstructionsPanel\b/);
  assert.match(settingsView, /INSTRUCTIONS_SCOPE_DISTINCTION/);
  assert.match(settingsView, /\btoolchain:/);
  assert.match(settingsView, /<ToolchainPanel\b/);
  assert.match(settingsView, /\bdata:/);
  assert.match(settingsView, /<DataManagementPanel\b/);
  assert.match(settingsView, /\bdiagnostics:/);
  assert.match(settingsView, /diagnosticsSlot/);
  assert.match(settingsView, /\bshortcuts:/);
  assert.match(settingsView, /SHORTCUT_GROUPS/);
  assert.match(settingsView, /SHORTCUTS_READONLY_NOTICE/);

  // Read-only shortcuts constraint: SettingsView must not contain any shortcut-recording/editing inputs.
  assert.doesNotMatch(settingsView, /<(?:input|textarea)\b/, 'SettingsView must not add shortcut editing inputs');

  // Section refs must read directly from props.sectionRefs without legacy sectionRefFor indirection.
  assert.doesNotMatch(
    settingsView,
    /\bsectionRefFor\b/,
    'SettingsView must remove redundant sectionRefFor indirection',
  );
  assert.match(settingsView, /panelRef=\{props\.sectionRefs\?\.model\}/);
  assert.match(settingsView, /panelRef=\{props\.sectionRefs\?\.instructions\}/);
  assert.match(settingsView, /panelRef=\{props\.sectionRefs\?\.toolchain\}/);
  assert.match(settingsView, /panelRef=\{props\.sectionRefs\?\.data\}/);
});
