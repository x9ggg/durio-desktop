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
