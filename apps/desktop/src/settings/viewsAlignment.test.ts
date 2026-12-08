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

test('T183-R1-001: every var(--...) token referenced in settings.css is declared in tokens.css', () => {
  const settingsCss = readSrc('./settings.css');
  const tokensCss = readSrc('../tokens.css');

  const declaredTokens = new Set<string>();
  for (const match of tokensCss.matchAll(/(--[a-z0-9-]+)\s*:/gi)) {
    declaredTokens.add(match[1]!);
  }

  const missingTokens: string[] = [];
  for (const match of settingsCss.matchAll(/var\(\s*(--[a-z0-9-]+)\s*(?:,|\))/gi)) {
    const token = match[1]!;
    if (!declaredTokens.has(token)) {
      missingTokens.push(token);
    }
  }

  assert.deepEqual(missingTokens, [], `settings.css references undeclared CSS variables: ${missingTokens.join(', ')}`);
  assert.match(settingsCss, /\.du-sset-card-danger\s*\{[^}]*var\(--ac-err\)/);
});

test('T183-R1-002: modal dialogs render refusal/error notices and active blockers inside the Dialog', () => {
  const dataPanel = readSrc('../DataManagementPanel.tsx');
  const startupRecovery = readSrc('../StartupRecoveryPanel.tsx');
  const projectPage = readSrc('../ProjectPage.tsx');

  // 1. BackupInspectionDialog accepts notice and blockers props and renders them inside its <Dialog>.
  const backupDialogBody = dataPanel.slice(
    dataPanel.indexOf('export function BackupInspectionDialog'),
    dataPanel.indexOf('export type DataManagementPanelProps'),
  );
  assert.match(backupDialogBody, /\bnotice\b/);
  assert.match(backupDialogBody, /\bblockers\b/);
  assert.match(backupDialogBody, /blockers\.map\(/);
  assert.match(
    dataPanel,
    /<BackupInspectionDialog[\s\S]*notice=\{state\.restoreNotice\}[\s\S]*blockers=\{state\.restoreBlockers\}/,
  );
  assert.match(
    startupRecovery,
    /<BackupInspectionDialog[\s\S]*notice=\{state\.backupNotice\}[\s\S]*blockers=\{state\.backupBlockers\}/,
  );

  // 2. StartupRecoveryPanel fresh-store confirmation <Dialog> renders state.freshStoreNotice inside the dialog.
  const freshDialogStart = startupRecovery.indexOf('open={Boolean(freshConfirm)}');
  assert.ok(freshDialogStart > 0);
  const freshDialogBody = startupRecovery.slice(freshDialogStart);
  assert.match(freshDialogBody, /state\.freshStoreNotice/);

  // 3. ProjectPage relocate, remove, and erase confirmation <Dialog>s each render state.notice inside the dialog.
  const relocateStart = projectPage.indexOf('open={Boolean(state.relocateDialog)}');
  const removeStart = projectPage.indexOf('open={Boolean(state.removeDialog)}');
  const eraseStart = projectPage.indexOf('open={Boolean(dialog)}');
  assert.ok(relocateStart > 0 && removeStart > relocateStart && eraseStart > removeStart);

  const relocateDialogBody = projectPage.slice(relocateStart, removeStart);
  const removeDialogBody = projectPage.slice(removeStart, projectPage.indexOf('function ProjectDangerZoneSection'));
  const eraseDialogBody = projectPage.slice(eraseStart, projectPage.indexOf('function WorkspaceIdentificationCard'));

  assert.match(relocateDialogBody, /state\.notice/);
  assert.match(removeDialogBody, /state\.notice/);
  assert.match(eraseDialogBody, /state\.notice/);
});

test('T183-R1-003: ToolchainPanel and ModelServicePanel map semantic tone directly without className.includes reverse-parsing', () => {
  const toolchainPanel = readSrc('../ToolchainPanel.tsx');
  const modelServicePanel = readSrc('../ModelServicePanel.tsx');

  assert.doesNotMatch(toolchainPanel, /\.className\.includes\(/, 'ToolchainPanel must not reverse-parse className');
  assert.doesNotMatch(
    modelServicePanel,
    /\.className\.includes\(/,
    'ModelServicePanel must not reverse-parse className',
  );
  assert.match(toolchainPanel, /\btoneToNoticeTone\b/);
  assert.match(modelServicePanel, /\btoneToNoticeTone\b/);
});

test('T183-R1-004: PriceBookPanel separates loadError, ruleNotice, and rateNotice into their respective sections', () => {
  const priceBook = readSrc('../PriceBookPanel.tsx');
  const rulesSectionIdx = priceBook.indexOf('title="参考价格规则"');
  const ratesSectionIdx = priceBook.indexOf('title="参考汇率换算"');
  assert.ok(rulesSectionIdx > 0 && ratesSectionIdx > rulesSectionIdx);

  const beforeRules = priceBook.slice(priceBook.indexOf('data-settings-subsection="price-book"'), rulesSectionIdx);
  const rulesSection = priceBook.slice(rulesSectionIdx, ratesSectionIdx);
  const ratesSection = priceBook.slice(ratesSectionIdx, priceBook.indexOf('function RuleEntry'));

  assert.match(beforeRules, /loadError/);
  assert.match(rulesSection, /ruleNotice/);
  assert.match(ratesSection, /rateNotice/);
});

test('T183-R1-005: CloneDialog progress log <pre> avoids conflicting du-out class and uses monospace wrapping container', () => {
  const cloneDialog = readSrc('../CloneDialog.tsx');
  const logStart = cloneDialog.indexOf('role="log"');
  assert.ok(logStart > 0);
  const logSnippet = cloneDialog.slice(logStart, cloneDialog.indexOf('</pre>', logStart));

  assert.doesNotMatch(
    logSnippet,
    /\bdu-out\b/,
    'CloneDialog log <pre> must not combine unlayered du-out with wrap utilities',
  );
  assert.match(logSnippet, /\bfont-mono\b/);
  assert.match(logSnippet, /\bwhitespace-pre-wrap\b/);
  assert.match(logSnippet, /\bbreak-all\b/);
});
