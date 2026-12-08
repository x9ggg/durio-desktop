import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const readDesktop = (rel: string) => readFileSync(new URL(rel, import.meta.url), 'utf8');

test('EditorPanel removes fixed h-[420px], uses elastic full height, bottom status bar, layout recovery, and dual-theme sync without changing MonacoView key', () => {
  const source = readDesktop('../EditorPanel.tsx');

  assert.doesNotMatch(source, /h-\[420px\]/, 'EditorPanel must not hardcode h-[420px]');
  assert.doesNotMatch(source, /h-\[320px\]/, 'CompareBody diff editor must not hardcode h-[320px]');
  assert.match(
    source,
    /useMonacoThemeSync\(/,
    'EditorPanel must hot-swap durio-light/durio-dark via useMonacoThemeSync',
  );
  assert.match(
    source,
    /useMonacoContainerLayout\(/,
    'EditorPanel must recover Monaco layout on hidden->visible non-zero restore',
  );
  assert.match(source, /buildEditorStatusBar\(/, 'EditorPanel must render bottom status bar via buildEditorStatusBar');
  assert.match(source, /aria-label="编辑器状态栏"/, 'EditorPanel must expose accessible bottom editor status bar');
  assert.match(source, /binding\.switchEol\(/, 'Status bar EOL control must invoke binding.switchEol');
  assert.match(source, /export function EditorGlobalGates\(/, 'EditorGlobalGates must remain exported');

  // MonacoView must NOT have a dynamic key that resets the editor instance on route/theme/breakpoint changes.
  const monacoMountMatch = /<MonacoView\b[^>]*\/>/.exec(source);
  assert.ok(monacoMountMatch, 'MonacoView must be mounted inside EditorPanel');
  assert.doesNotMatch(
    monacoMountMatch[0],
    /\bkey=/,
    'MonacoView must keep a stable React identity without dynamic key',
  );
});

test('DiffView hot-swaps durio-light/durio-dark theme, recovers layout, and keeps Proto 28 hunk navigation only', () => {
  const source = readDesktop('../DiffView.tsx');

  assert.match(source, /useMonacoThemeSync\(/, 'DiffView must sync Monaco theme in-place');
  assert.match(source, /useMonacoContainerLayout\(/, 'DiffView must recover diff layout when shown');
  assert.match(source, /上一处/, 'DiffView must preserve previous hunk navigation');
  assert.match(source, /下一处/, 'DiffView must preserve next hunk navigation');
  assert.match(source, /接受此文件/, 'DiffView must preserve file-level acceptance');
  assert.doesNotMatch(
    source,
    /接受此改动块|拒绝此改动块|接受此 hunk|拒绝此 hunk/,
    'Proto 28 forbids per-hunk accept/reject',
  );
});

test('TerminalPanel uses deferred visible non-zero open gate, removes hardcoded bg-black, syncs Custard/Husk xterm theme, and preserves fixed grids and droppedNotice', () => {
  const source = readDesktop('../TerminalPanel.tsx');

  assert.doesNotMatch(source, /\bbg-black\b/, 'TerminalPanel must remove hardcoded bg-black');
  assert.doesNotMatch(
    source,
    /term\.open\(container\)/,
    'TerminalPanel must not call unconditional term.open(container) on mount',
  );
  assert.match(
    source,
    /createDeferredTerminalScreen(?:<[^>]+>)?\(/,
    'TerminalPanel must gate first term.open() and single subscription via createDeferredTerminalScreen',
  );
  assert.match(source, /useTheme\(/, 'TerminalPanel must sync Custard/Husk xterm theme via useTheme');
  assert.match(source, /rows:\s*24,\s*cols:\s*80/, 'TerminalPanel must preserve 80x24 fixed grid');
  assert.match(source, /rows:\s*32,\s*cols:\s*120/, 'TerminalPanel must preserve 120x32 fixed grid');
  assert.match(source, /droppedNotice/, 'TerminalPanel must preserve droppedNotice');
  assert.match(source, /onDropped:/, 'TerminalPanel must preserve onDropped:');
  assert.match(source, /du-term-drawer/, 'TerminalPanel must use two-column drawer layout');
});

test('FilesPanel adopts split file tree layout with narrow collapse hook while preserving workspace switch and QuickOpen contracts', () => {
  const source = readDesktop('../FilesPanel.tsx');

  assert.match(source, /du-ft-panel/, 'FilesPanel must adopt split file tree container layout');
  assert.match(source, /onCollapse\?:/, 'FilesPanel must support narrow-window independent collapse');
  assert.match(source, /设为当前工作目录/, 'FilesPanel must preserve active workspace switch button');
  assert.match(source, /QUICK_OPEN_DIALOG_ATTR/, 'FilesPanel must preserve data-quick-open-dialog contract');
  assert.match(
    source,
    /className="du-ft-tree\b/,
    'Split file tree should fill available vertical height via du-ft-tree',
  );
});

test('TerminalPanel narrows sidebar gracefully and wraps .du-term-header controls without clipping on narrow 900x640 windows', () => {
  const termCss = readDesktop('./editorTerminal.css');
  const termTsx = readDesktop('../TerminalPanel.tsx');

  const drawerBlock = /\.du-term-drawer\s*\{([^}]*)\}/.exec(termCss)?.[1] ?? '';
  const headerBlock = /\.du-term-header\s*\{([^}]*)\}/.exec(termCss)?.[1] ?? '';
  const infoBlock = /\.du-term-header-info\s*\{([^}]*)\}/.exec(termCss)?.[1] ?? '';
  const titleBlock = /\.du-term-header-title\s*\{([^}]*)\}/.exec(termCss)?.[1] ?? '';
  const actionsBlock = /\.du-term-header-actions\s*\{([^}]*)\}/.exec(termCss)?.[1] ?? '';

  assert.match(
    drawerBlock,
    /grid-template-columns:\s*clamp\(\s*\d+px\s*,\s*\d+%\s*,\s*240px\s*\)\s+minmax\(0,\s*1fr\);/,
    '.du-term-drawer must narrow sidebar responsively up to 240px',
  );
  assert.match(headerBlock, /flex-wrap:\s*wrap;/, '.du-term-header must wrap cleanly');
  assert.match(headerBlock, /min-width:\s*0;/, '.du-term-header must set min-width: 0');
  assert.match(infoBlock, /min-width:\s*0;/, '.du-term-header-info must allow shrinking');
  assert.match(titleBlock, /text-overflow:\s*ellipsis;/, '.du-term-header-title must truncate with ellipsis');
  assert.match(actionsBlock, /flex-wrap:\s*wrap;/, '.du-term-header-actions must wrap controls');
  assert.match(actionsBlock, /max-width:\s*100%;/, '.du-term-header-actions must stay within container width');
  assert.match(actionsBlock, /min-width:\s*0;/, '.du-term-header-actions must set min-width: 0');

  assert.match(
    termTsx,
    /className="du-term-header-info"/,
    'TerminalPanel header must group status/title in .du-term-header-info',
  );
  assert.match(
    termTsx,
    /className="du-term-header-actions"/,
    'TerminalPanel header must use wrapping .du-term-header-actions',
  );
  assert.doesNotMatch(
    termTsx,
    /className="ml-auto flex shrink-0 items-center gap-1"/,
    'TerminalPanel header must not lock controls into a non-wrapping shrink-0 row',
  );
});

test('票 182: FilesPanel removes 8-button TreeToolbar wall and adopts ActionMenu, .du-sres, and native .du-qo dialog', () => {
  const filesTsx = readDesktop('../FilesPanel.tsx');
  const css = readDesktop('./editorTerminal.css');

  assert.doesNotMatch(filesTsx, /function TreeToolbar\b/, 'FilesPanel must remove the 8-button TreeToolbar wall');
  assert.match(filesTsx, /className="du-files-h"/, 'FilesPanel must use compact .du-files-h header');
  assert.match(filesTsx, /<ActionMenu\b/, 'FilesPanel must render row actions in ActionMenu popover');
  assert.match(filesTsx, /du-tree-row/, 'FilesPanel must use 28px .du-tree-row items');
  assert.match(filesTsx, /du-tree-more/, 'FilesPanel must expose keyboard-accessible .du-tree-more trigger');
  assert.match(filesTsx, /aria-haspopup="menu"/, 'More button must announce menu popup');
  assert.match(filesTsx, /ContextMenu/, 'FilesPanel tree must support keyboard ContextMenu / Shift+F10');
  assert.match(filesTsx, /du-sres/, 'SearchPanel must adopt .du-sres result list classes');
  assert.match(filesTsx, /<dialog\b[\s\S]*?QUICK_OPEN_DIALOG_PROPS/, 'QuickOpen must use native <dialog>');
  assert.match(filesTsx, /className="du-qo"/, 'QuickOpen must adopt 600px .du-qo layout');
  assert.doesNotMatch(css, /\.du-tree-more[^}]*display:\s*none/, '.du-tree-more must remain keyboard-focusable');
});

test('票 182: EditorPanel removes redundant App top bar, uses editorSaveButtonState, flat Notice, .du-cf, and .du-dialog gates', () => {
  const editorTsx = readDesktop('../EditorPanel.tsx');
  const conflictTsx = readDesktop('../ConflictTools.tsx');
  const appTsx = readDesktop('../App.tsx');

  assert.doesNotMatch(appTsx, /收起编辑器/, 'App.tsx must remove redundant editor collapse top bar');
  assert.match(editorTsx, /editorSaveButtonState\(/, 'EditorPanel must compute Save button state via pure function');
  assert.match(editorTsx, /du-ed-mod/, 'EditorPanel tabs must use .du-ed-mod dirty indicator');
  assert.match(editorTsx, /<Notice\b[^>]*flat/, 'EditorPanel alerts/notices must use flat Notice');
  assert.match(editorTsx, /<Dialog\b/, 'CloseDialog must adopt design-system Dialog');
  assert.match(editorTsx, /className="du-dialog"/, 'HostGateDialog must adopt native .du-dialog');
  assert.match(conflictTsx, /className="du-cf"/, 'ConflictTools must adopt .du-cf ConflictView layout');
  assert.match(conflictTsx, /className="du-cf-h"/, 'ConflictTools must render .du-cf-h header');
});

test('票 182: TerminalPanel uses single-line .du-term-s sidebar rows and collapsible .du-term-detail header strip', () => {
  const termTsx = readDesktop('../TerminalPanel.tsx');
  const css = readDesktop('./editorTerminal.css');

  assert.match(termTsx, /terminalSidebarRow\(/, 'TerminalPanel sidebar must project rows via terminalSidebarRow');
  assert.match(termTsx, /du-term-s\b/, 'TerminalPanel sidebar must render single-line .du-term-s buttons');
  assert.match(termTsx, /du-term-sm\b/, 'TerminalPanel sidebar must render right-aligned .du-term-sm metadata');
  assert.match(termTsx, /du-term-detail\b/, 'TerminalPanel right pane must render collapsible .du-term-detail strip');
  assert.match(css, /\.du-term-s\s*\{/, 'editorTerminal.css must define .du-term-s');
  assert.match(css, /\.du-term-detail\s*\{/, 'editorTerminal.css must define .du-term-detail');
});

test('票 182 R1: editorTerminal.css only references CSS custom properties declared in tokens.css and fixes unlayered cascade', () => {
  const css = readDesktop('./editorTerminal.css');
  const tokensCss = readDesktop('../tokens.css');

  const declared = new Set(Array.from(tokensCss.matchAll(/(--[a-z0-9-]+)\s*:/gi), (m) => m[1]));
  const referenced = Array.from(css.matchAll(/var\(\s*(--[a-z0-9-]+)/gi), (m) => m[1]);
  const missing = referenced.filter((name) => !declared.has(name));
  assert.deepEqual(missing, [], `editorTerminal.css references undeclared tokens: ${missing.join(', ')}`);

  assert.match(
    css,
    /\.du-pop\.du-ft-menu\s*\{[^}]*width:\s*204px;/,
    '.du-pop.du-ft-menu must constrain width to 204px',
  );
  assert.match(css, /\.du-tree-main\s*\{[^}]*font-family:\s*inherit;/, '.du-tree-main must use font-family: inherit');
  assert.doesNotMatch(
    css,
    /\.du-tree-main\s*\{[^}]*\bfont:\s*inherit;/,
    '.du-tree-main must not reset font-weight via font: inherit',
  );
  assert.match(
    css,
    /\.du-tree-root\s*\{[^}]*font-weight:\s*600;/,
    'editorTerminal.css must define unlayered .du-tree-root',
  );
  assert.match(
    css,
    /\.du-tag-outline\.du-tag-err\s*\{[^}]*color:\s*var\(--ac-err\);/,
    'must define unlayered .du-tag-outline.du-tag-err',
  );
  assert.match(
    css,
    /\.du-tag-outline\.du-tag-active\s*\{[^}]*color:\s*var\(--ac-active\);/,
    'must define unlayered .du-tag-outline.du-tag-active',
  );
  assert.match(
    css,
    /\[data-theme='dark'\]\s+dialog\.du-qo-dialog::backdrop/,
    'QuickOpen backdrop must support dark theme',
  );
  assert.match(
    css,
    /\.du-term-s\s*\{[^}]*min-width:\s*0;[^}]*overflow:\s*hidden;/,
    '.du-term-s must guard narrow overflow',
  );
  assert.match(css, /\.du-term-s:focus-visible\s*\{/, '.du-term-s must expose focus-visible ring');
  assert.match(css, /\.du-files-h\s*\{[^}]*gap:\s*2px;/, '.du-files-h must tighten gap to 2px');
});

test('票 182 R1: FilesPanel, EditorPanel, and TerminalPanel satisfy focus, menu, notice wrap, and a11y contracts', () => {
  const filesTsx = readDesktop('../FilesPanel.tsx');
  const editorTsx = readDesktop('../EditorPanel.tsx');
  const termTsx = readDesktop('../TerminalPanel.tsx');

  // R1-001: QuickOpen single layout effect captures focus before showModal, no window keydown Esc
  assert.doesNotMatch(
    filesTsx,
    /window\.addEventListener\('keydown',\s*onWindowKeyDown\)/,
    'QuickOpen must not bind window keydown Esc',
  );
  assert.match(
    filesTsx,
    /focusTracker\.onOpen\([\s\S]{0,400}showModal\(\)/,
    'QuickOpen must capture activeElement before showModal()',
  );
  assert.match(
    editorTsx,
    /if \(e\.key === 'Escape'\)\s*\{\s*e\.preventDefault\(\);\s*e\.stopPropagation\(\);/,
    'HostGateDialog Esc must stopPropagation',
  );

  // R1-002 & R1-003 & R1-004: single ActionMenu with Git actions, 204px class, 324px clamp, working guard, DOM row key
  assert.doesNotMatch(filesTsx, /<GitFileMenu\b/, 'FilesPanel must remove inline GitFileMenu');
  assert.match(filesTsx, /gitFileMenuView\(/, 'FilesPanel must merge gitFileMenuView actions into ActionMenu');
  assert.match(filesTsx, /className="du-ft-menu"/, 'ActionMenu must apply .du-ft-menu width class');
  assert.match(filesTsx, /const TREE_MENU_HEIGHT = 324;/, 'TREE_MENU_HEIGHT must match .du-pop-b 324px max height');
  assert.match(filesTsx, /data-tree-row-key=\{row\.key\}/, 'TreeRow must expose data-tree-row-key for Shift+F10');
  assert.match(
    filesTsx,
    /const visibleMenu = state\.working \? null : menu;/,
    'FileTree must derive visibleMenu during render',
  );

  // R1-007 & R1-008: search/replace file header separator & unlayered tag classes
  assert.match(
    filesTsx,
    /<span className="du-change-dir">\{dir\}\/<\/span>/,
    'Search/Replace header must separate dir/ and name',
  );
  assert.doesNotMatch(
    filesTsx,
    /<Tag tone="outline" className="text-(?:err|active)"/,
    'Outline tags must use unlayered du-tag-err/du-tag-active',
  );

  // R1-005 & R1-010: EditorPanel External/Problem Notice wrap & HostGateChoices syncNativeDialog
  assert.match(editorTsx, /syncNativeDialog\(/, 'HostGateChoices must reuse syncNativeDialog');
  assert.doesNotMatch(
    editorTsx,
    /querySelector<HTMLButtonElement>\('\[data-host-gate-primary\]'\)/,
    'HostGateChoices must focus primary button via React ref',
  );

  // R1-006 & R1-009: TerminalPanel runtime details auto-expand, suspended a11y, Switch labels
  assert.match(termTsx, /nextTerminalDetailsOpen\(/, 'TerminalScreen must handle runtime false->true autoExpand');
  assert.match(
    termTsx,
    /role="img"\s+aria-label=\{row\.indicatorLabel\}/,
    'Suspended icon must have accessible role=img label',
  );
  assert.match(termTsx, /<label htmlFor=\{/, 'StartForm Switches must bind explicit <label htmlFor>');
});
