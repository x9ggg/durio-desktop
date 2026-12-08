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

test('all 7 embedded settings panels are de-nested onto SettingsSection with zero bare text inputs', () => {
  const panelFiles = [
    '../ModelServicePanel.tsx',
    '../PriceBookPanel.tsx',
    '../GlobalInstructionsPanel.tsx',
    '../ToolchainPanel.tsx',
    '../DataManagementPanel.tsx',
    '../GatewayPanel.tsx',
    '../StartupPanel.tsx',
  ];

  for (const file of panelFiles) {
    const src = readSrc(file);
    assert.match(src, /<SettingsSection\b/, `${file} must render flat SettingsSection(s)`);
    assert.doesNotMatch(
      src,
      /rounded-xl\s+border\s+border-line\s+bg-raised\s+p-5/,
      `${file} must remove legacy nested rounded-xl card wrapper`,
    );
    assert.doesNotMatch(
      src,
      /<input\b(?![^>]*type=["'](?:checkbox|radio)["'])/,
      `${file} must use ui/TextField instead of bare text/password <input>`,
    );
  }

  const appSrc = readSrc('../App.tsx');
  assert.match(appSrc, /from\s*'\.\/GatewayPanel\.tsx'/);
  assert.match(appSrc, /from\s*'\.\/StartupPanel\.tsx'/);

  const modelService = readSrc('../ModelServicePanel.tsx');
  assert.match(modelService, /<TextField\b/);
  assert.match(modelService, /type:\s*'secret'|type="secret"/);

  const priceBook = readSrc('../PriceBookPanel.tsx');
  assert.match(priceBook, /<Table\b/);
  assert.match(priceBook, /<TextField\b/);

  const startupPanel = readSrc('../StartupPanel.tsx');
  assert.match(startupPanel, /<Table\b/);
  assert.match(startupPanel, /<SettingRow\b/);
});

test('ProjectPage and HistorySearchPanel align to 920px .du-page primitives, .du-hl, and danger card', () => {
  const projectPage = readSrc('../ProjectPage.tsx');
  assert.doesNotMatch(projectPage, /<select\b/, 'ProjectPage must use ui/Select instead of raw <select>');
  assert.match(projectPage, /<Select\b/);
  assert.match(projectPage, /<KeyValueGrid\b/);
  assert.match(projectPage, /<ResourceList\b/);
  assert.match(projectPage, /du-sset-card-danger/);
  assert.match(projectPage, /<Dialog\b/);

  const historyPanel = readSrc('../HistorySearchPanel.tsx');
  assert.match(historyPanel, /<mark[^>]*className="du-hl"/);
});

test('CloneDialog, QuitPanel, and StartupRecoveryPanel unify onto ui/Dialog, ResourceList, and Notice', () => {
  const cloneDialog = readSrc('../CloneDialog.tsx');
  assert.match(cloneDialog, /<Notice\b/);
  assert.match(cloneDialog, /<KeyValueGrid\b/);
  assert.match(cloneDialog, /<ResourceList\b/);
  assert.match(cloneDialog, /<StatusDot\b/);

  const quitPanel = readSrc('../QuitPanel.tsx');
  assert.match(quitPanel, /<Dialog\b/);
  assert.match(quitPanel, /role="alertdialog"/);
  assert.match(quitPanel, /<ResourceList\b/);
  assert.match(quitPanel, /\bdense\b/);
  assert.doesNotMatch(quitPanel, /<dialog\b/, 'QuitPanel must use ui/Dialog instead of hand-rolled <dialog>');
  assert.doesNotMatch(quitPanel, /\bautoFocus\b/, 'QuitPanel must not use autoFocus');

  const startupRecovery = readSrc('../StartupRecoveryPanel.tsx');
  assert.match(startupRecovery, /<SettingsSection\b/);
  assert.match(startupRecovery, /<Dialog\b/);
  assert.match(startupRecovery, /role="alertdialog"/);
  assert.match(startupRecovery, /<ResourceList\b/);
  assert.match(startupRecovery, /<KeyValueGrid\b/);
  assert.match(startupRecovery, /visibleRecoveryCards\(/);
});
