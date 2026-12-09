import { strict as assert } from 'node:assert';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cx } from './cx.ts';
import {
  createDialogFocusState,
  handleDialogCancel,
  handleDialogKeyDown,
  readActiveFocusableElement,
  restoreDialogFocus,
  syncNativeDialog,
  type FocusableElementLike,
  type NativeDialogLike,
} from './dialogLifecycle.ts';
import { ICON_NAMES, ICON_PATHS, isFilledIcon, type IconName } from './icons.ts';
import { nextSegmentedIndex } from './segmentedNav.ts';
import { STATUS_DOT_LABELS, TONE_TO_DOT } from './statusDotModel.ts';

function createFakeDialog(initialOpen = false) {
  let open = initialOpen;
  let showModalCalls = 0;
  let closeCalls = 0;
  const dialog: NativeDialogLike = {
    get open() {
      return open;
    },
    showModal() {
      showModalCalls += 1;
      open = true;
    },
    close() {
      closeCalls += 1;
      open = false;
    },
  };
  return {
    dialog,
    get showModalCalls() {
      return showModalCalls;
    },
    get closeCalls() {
      return closeCalls;
    },
  };
}

function createFocusable(connected = true) {
  let focused = 0;
  const element: FocusableElementLike = {
    isConnected: connected,
    focus() {
      focused += 1;
    },
  };
  return {
    element,
    get focused() {
      return focused;
    },
  };
}

test('cx joins truthy class tokens cleanly', () => {
  assert.equal(cx('du-btn', false, 'du-btn-primary', undefined, null, 'extra'), 'du-btn du-btn-primary extra');
  assert.equal(cx(false, null, undefined), '');
});

test('icon catalog defines exactly 49 single-color SVG icons covering all desktop workbench domains', () => {
  assert.equal(ICON_NAMES.length, 49, 'expected 49 icons in ICON_NAMES');
  assert.equal(new Set(ICON_NAMES).size, 49, 'icon names must be unique');
  for (const name of ICON_NAMES) {
    const d = ICON_PATHS[name];
    assert.equal(typeof d, 'string', `missing path for ${name}`);
    assert.match(d!, /^M\d/, `icon ${name} must define a valid SVG path`);
  }
  assert.equal(isFilledIcon('stop'), true);
  assert.equal(isFilledIcon('play'), false);
  const requiredIcons: readonly IconName[] = [
    'sidebar',
    'panel-right',
    'folder',
    'file',
    'file-diff',
    'branch',
    'commit',
    'merge',
    'terminal',
    'play',
    'pause',
    'stop',
    'chart',
    'settings',
    'sun',
    'alert',
    'check',
    'x',
    'braces',
    'sparkle',
    'more',
  ];
  for (const required of requiredIcons) {
    assert.ok(ICON_NAMES.includes(required), `missing required icon ${required}`);
  }
});

test('native dialog lifecycle opens via showModal, intercepts Esc cancel, and returns focus to connected trigger', () => {
  const fake = createFakeDialog(false);
  const trigger = createFocusable(true);
  const state = createDialogFocusState();

  syncNativeDialog(fake.dialog, true, state, () => trigger.element);
  assert.equal(fake.dialog.open, true);
  assert.equal(fake.showModalCalls, 1);
  assert.equal(state.previousTrigger, trigger.element);

  // Re-syncing while already open does not call showModal again or clobber trigger.
  const innerButton = createFocusable(true);
  syncNativeDialog(fake.dialog, true, state, () => innerButton.element);
  assert.equal(fake.showModalCalls, 1);
  assert.equal(state.previousTrigger, trigger.element);

  // Esc cancel event prevents uncontrolled close and delegates to onClose.
  let prevented = false;
  let closeRequested = 0;
  handleDialogCancel(
    {
      preventDefault() {
        prevented = true;
      },
    },
    () => {
      closeRequested += 1;
    },
  );
  assert.equal(prevented, true);
  assert.equal(closeRequested, 1);

  // Closing closes the native dialog and returns focus to the saved trigger once.
  syncNativeDialog(fake.dialog, false, state);
  assert.equal(fake.dialog.open, false);
  assert.equal(fake.closeCalls, 1);
  assert.equal(trigger.focused, 1);
  assert.equal(state.previousTrigger, null);

  // Disconnected trigger is not focused, connected trigger returns true, and null dialog is a safe no-op.
  syncNativeDialog(null, true, state);
  const direct = createFocusable(true);
  state.previousTrigger = direct.element;
  assert.equal(restoreDialogFocus(state), true);
  assert.equal(direct.focused, 1);

  const detached = createFocusable(false);
  state.previousTrigger = detached.element;
  assert.equal(restoreDialogFocus(state), false);
  assert.equal(detached.focused, 0);
  assert.equal(state.previousTrigger, null);
});

test('conditionally mounted <Dialog open> preserves Esc focus return across React StrictMode mount -> cleanup -> remount -> unmount', () => {
  let open = false;
  let showModalCalls = 0;
  let closeCalls = 0;
  let activeElement: FocusableElementLike | null = null;
  let triggerFocused = 0;

  const insideDialog: FocusableElementLike = {
    isConnected: true,
    focus() {
      activeElement = insideDialog;
    },
  };
  const trigger: FocusableElementLike = {
    isConnected: true,
    focus() {
      assert.equal(open, false, 'dialog.close() must lift modal top-layer inertness before restoring trigger focus');
      triggerFocused += 1;
      activeElement = trigger;
    },
  };
  const dialog: NativeDialogLike = {
    get open() {
      return open;
    },
    showModal() {
      showModalCalls += 1;
      open = true;
      activeElement = insideDialog;
    },
    close() {
      closeCalls += 1;
      open = false;
    },
  };

  const state = createDialogFocusState();
  activeElement = trigger;

  // 1. Initial mount of conditionally mounted <Dialog open> (e.g. ArchiveConfirmDialog).
  const cleanupFirstMount = syncNativeDialog(dialog, true, state, () => activeElement);
  assert.equal(dialog.open, true);
  assert.equal(showModalCalls, 1);
  assert.equal(state.previousTrigger, trigger);
  assert.equal(activeElement, insideDialog);

  // 2. React <StrictMode> simulated unmount closes the native dialog and returns focus to trigger.
  cleanupFirstMount();
  assert.equal(dialog.open, false);
  assert.equal(closeCalls, 1);
  assert.equal(triggerFocused, 1);
  assert.equal(activeElement, trigger);
  assert.equal(state.previousTrigger, null);

  // 3. React <StrictMode> remount re-captures trigger cleanly because dialog was closed first.
  const cleanupRemount = syncNativeDialog(dialog, true, state, () => activeElement);
  assert.equal(dialog.open, true);
  assert.equal(showModalCalls, 2);
  assert.equal(state.previousTrigger, trigger);
  assert.equal(activeElement, insideDialog);

  // 4. Esc triggers onClose and parent unmounts <Dialog open>; cleanup closes dialog and returns focus to trigger.
  let closed = 0;
  assert.equal(
    handleDialogKeyDown({ key: 'Escape', preventDefault() {} }, () => {
      closed += 1;
    }),
    true,
  );
  assert.equal(closed, 1);
  cleanupRemount();
  assert.equal(dialog.open, false);
  assert.equal(closeCalls, 2);
  assert.equal(triggerFocused, 2);
  assert.equal(activeElement, trigger);
  assert.equal(state.previousTrigger, null);

  // 5. Always-mounted controlled dialog (CloneDialog pattern: open false -> true -> false) closes and restores once.
  const cleanupClosedMount = syncNativeDialog(dialog, false, state, () => activeElement);
  cleanupClosedMount();
  const cleanupOpen = syncNativeDialog(dialog, true, state, () => activeElement);
  assert.equal(dialog.open, true);
  assert.equal(showModalCalls, 3);
  cleanupOpen();
  const cleanupNextClosed = syncNativeDialog(dialog, false, state, () => activeElement);
  cleanupNextClosed();
  assert.equal(dialog.open, false);
  assert.equal(closeCalls, 3);
  assert.equal(triggerFocused, 3);
  assert.equal(activeElement, trigger);
});

test('segmented keyboard navigation wraps around, skips disabled options, and supports Home/End', () => {
  const options = [{}, { disabled: true }, {}, {}];
  assert.equal(nextSegmentedIndex(options, 0, 'ArrowRight'), 2);
  assert.equal(nextSegmentedIndex(options, 2, 'ArrowLeft'), 0);
  assert.equal(nextSegmentedIndex(options, 3, 'ArrowRight'), 0);
  assert.equal(nextSegmentedIndex(options, 0, 'ArrowLeft'), 3);
  assert.equal(nextSegmentedIndex(options, 2, 'Home'), 0);
  assert.equal(nextSegmentedIndex(options, 0, 'End'), 3);
  assert.equal(nextSegmentedIndex([{ disabled: true }, {}, { disabled: true }], 1, 'Home'), 1);
  assert.equal(nextSegmentedIndex([{}, {}, { disabled: true }], 0, 'End'), 1);
  assert.equal(nextSegmentedIndex([{}], 0, 'ArrowLeft'), 0);
  assert.equal(nextSegmentedIndex(options, 0, 'Enter'), -1);
  assert.equal(nextSegmentedIndex([{ disabled: true }, { disabled: true }], 0, 'ArrowRight'), -1);
  assert.equal(nextSegmentedIndex([], 0, 'Home'), -1);
});

test('UI primitives enforce accessible IconButton labels, native dialog semantics, and StatusDot ring-dot parity', () => {
  const iconButton = readFileSync(new URL('./IconButton.tsx', import.meta.url), 'utf8');
  assert.match(iconButton, /\blabel:\s*string;/, 'IconButton must require label: string');
  assert.match(iconButton, /aria-label=\{label\}/, 'IconButton must bind aria-label={label}');

  const dialog = readFileSync(new URL('./Dialog.tsx', import.meta.url), 'utf8');
  assert.match(dialog, /<dialog\b/, 'Dialog must render native <dialog>');
  assert.match(dialog, /syncNativeDialog\(/, 'Dialog must manage showModal/close/focus return via syncNativeDialog');
  assert.match(
    dialog,
    /onCancel=\{\(event\) => handleDialogCancel\(event, onClose\)\}/,
    'Dialog must handle Esc cancel',
  );

  const statusDot = readFileSync(new URL('./StatusDot.tsx', import.meta.url), 'utf8');
  assert.match(statusDot, /state === 'waiting'.*du-ring-dot/, 'waiting state must render hollow orange .du-ring-dot');
  assert.match(statusDot, /aria-label=\{text\}/, 'StatusDot must always pair visual indicator with accessible label');

  const barrel = readFileSync(new URL('./index.ts', import.meta.url), 'utf8');
  for (const symbol of [
    'Icon',
    'Mark',
    'Button',
    'IconButton',
    'SelectChip',
    'Segmented',
    'SearchField',
    'TextField',
    'Switch',
    'Tag',
    'StatusDot',
    'Notice',
    'Dialog',
    'EmptyState',
    'StatTile',
  ]) {
    assert.match(barrel, new RegExp(`\\b${symbol}\\b`), `src/ui/index.ts missing export ${symbol}`);
  }
});

test('SelectChip and .du-chip constrain width and truncate long labels cleanly without overflowing narrow cards', () => {
  const chipTsx = readFileSync(new URL('./SelectChip.tsx', import.meta.url), 'utf8');
  const stylesCss = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');

  assert.match(chipTsx, /<span className="du-chip-l">\{label\}<\/span>/, 'SelectChip must wrap label in .du-chip-l');
  assert.match(chipTsx, /<span className="du-chip-v">\{value\}<\/span>/, 'SelectChip must wrap value in .du-chip-v');

  const chipBlock = /\.du-chip\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  assert.match(chipBlock, /max-width:\s*100%;/, '.du-chip must constrain max-width: 100%');
  assert.match(chipBlock, /min-width:\s*0\b/, '.du-chip must allow shrinking via min-width: 0');
  assert.match(chipBlock, /overflow:\s*hidden\b/, '.du-chip must hide overflow');

  const chipLabelBlock = /\.du-chip-l,\s*\.du-chip-v\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  assert.match(chipLabelBlock, /min-width:\s*0\b/, '.du-chip-l/.du-chip-v must set min-width: 0');
  assert.match(chipLabelBlock, /overflow:\s*hidden\b/, '.du-chip-l/.du-chip-v must set overflow: hidden');
  assert.match(chipLabelBlock, /text-overflow:\s*ellipsis\b/, '.du-chip-l/.du-chip-v must truncate with ellipsis');
  assert.match(chipLabelBlock, /white-space:\s*nowrap\b/, '.du-chip-l/.du-chip-v must stay single-line');

  const chipIconBlock = /\.du-chip\s+\.du-icon\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  assert.match(chipIconBlock, /flex:\s*none\b/, '.du-chip icons must not shrink');
});

test('dialog keydown handler intercepts non-composing Escape while ignoring IME composition, prevented events, and other keys', () => {
  const trigger = createFocusable(true);
  assert.equal(readActiveFocusableElement(), null);
  assert.equal(readActiveFocusableElement(null), null);
  assert.equal(readActiveFocusableElement({ activeElement: null }), null);
  assert.equal(readActiveFocusableElement({ activeElement: { focus: 'not-a-fn' } }), null);
  assert.equal(readActiveFocusableElement({ activeElement: trigger.element }), trigger.element);

  let prevented = 0;
  let closed = 0;
  const makeEvent = (overrides: Partial<Parameters<typeof handleDialogKeyDown>[0]> = {}) => ({
    key: 'Escape',
    preventDefault() {
      prevented += 1;
    },
    ...overrides,
  });

  // Non-Escape key is ignored.
  assert.equal(
    handleDialogKeyDown(makeEvent({ key: 'Enter' }), () => (closed += 1)),
    false,
  );
  assert.equal(prevented, 0);
  assert.equal(closed, 0);

  // Already defaultPrevented Escape is ignored.
  assert.equal(
    handleDialogKeyDown(makeEvent({ defaultPrevented: true }), () => (closed += 1)),
    false,
  );
  assert.equal(prevented, 0);
  assert.equal(closed, 0);

  // IME composing Escape (either top-level or React nativeEvent) must not dismiss dialog.
  assert.equal(
    handleDialogKeyDown(makeEvent({ isComposing: true }), () => (closed += 1)),
    false,
  );
  assert.equal(
    handleDialogKeyDown(makeEvent({ nativeEvent: { isComposing: true } }), () => (closed += 1)),
    false,
  );
  assert.equal(prevented, 0);
  assert.equal(closed, 0);

  // Plain Escape prevents default and triggers controlled close.
  assert.equal(
    handleDialogKeyDown(makeEvent(), () => (closed += 1)),
    true,
  );
  assert.equal(prevented, 1);
  assert.equal(closed, 1);
});

test('TONE_TO_DOT and STATUS_DOT_LABELS provide a single complete semantic mapping for all tones and states', () => {
  assert.deepEqual(TONE_TO_DOT, {
    ok: 'ok',
    err: 'failed',
    active: 'running',
    muted: 'idle',
  });
  assert.deepEqual(Object.keys(STATUS_DOT_LABELS).sort(), ['failed', 'idle', 'ok', 'running', 'waiting']);
  for (const state of Object.values(TONE_TO_DOT)) {
    assert.ok(STATUS_DOT_LABELS[state].length > 0, `missing label for mapped state ${state}`);
  }
});

test('CloneDialog and ArchiveConfirmDialog adopt native ui/Dialog with layout-effect focus capture, Esc close, and zero autoFocus', () => {
  const dialogSrc = readFileSync(new URL('./Dialog.tsx', import.meta.url), 'utf8');
  assert.match(
    dialogSrc,
    /useLayoutEffect\(\s*\(\)\s*=>\s*syncNativeDialog\(/,
    'Dialog must return syncNativeDialog cleanup directly from useLayoutEffect so StrictMode closes before restoring focus',
  );
  assert.doesNotMatch(
    dialogSrc,
    /\buseEffect\(/,
    'Dialog must not split restoreDialogFocus into a separate useEffect without closing the native dialog',
  );
  assert.match(dialogSrc, /handleDialogKeyDown\(/, 'Dialog must handle Esc keydown for WebKit input focus parity');

  const cloneDialogSrc = readFileSync(new URL('../CloneDialog.tsx', import.meta.url), 'utf8');
  assert.match(cloneDialogSrc, /import\s*\{[^}]*\bDialog\b[^}]*\bTextField\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.match(cloneDialogSrc, /<Dialog\b/, 'CloneDialog must render through ui/Dialog');
  assert.match(cloneDialogSrc, /<TextField\b/, 'CloneDialog must render literal inputs through ui/TextField');
  assert.doesNotMatch(cloneDialogSrc, /role="dialog"/, 'CloneDialog must not render a custom div role="dialog"');
  assert.match(
    cloneDialogSrc,
    /useLayoutEffect\(/,
    'CloneDialog must move focus to URL input in useLayoutEffect after Dialog captures trigger',
  );
  assert.doesNotMatch(
    cloneDialogSrc,
    /\bautoFocus\b/,
    'CloneDialog must not use autoFocus before Dialog captures the trigger element',
  );

  const sidebarSrc = readFileSync(new URL('../ProjectSidebar.tsx', import.meta.url), 'utf8');
  assert.match(sidebarSrc, /import\s*\{[^}]*\bDialog\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.match(sidebarSrc, /<Dialog\b[\s\S]*role="alertdialog"/, 'ArchiveConfirmDialog must render via ui/Dialog');
});

test('GlobalInstructionsPanel and ProjectPage adopt ui/Switch and ui/TextField with accessible labels', () => {
  const globalInstructionsSrc = readFileSync(new URL('../GlobalInstructionsPanel.tsx', import.meta.url), 'utf8');
  assert.match(
    globalInstructionsSrc,
    /import\s*\{[^}]*\bSwitch\b[^}]*\bTextField\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/,
  );
  assert.match(globalInstructionsSrc, /<Switch\b[\s\S]*label="启用全局指令"/);
  assert.match(globalInstructionsSrc, /<TextField\b[\s\S]*multiline[\s\S]*aria-label="全局指令正文"/);

  const projectPageSrc = readFileSync(new URL('../ProjectPage.tsx', import.meta.url), 'utf8');
  assert.match(projectPageSrc, /import\s*\{[^}]*\bSwitch\b[^}]*\bTextField\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.match(projectPageSrc, /<Switch\b/);
  assert.match(projectPageSrc, /<TextField\b[\s\S]*aria-label="项目名称"/);
});

const desktopSrcDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function collectProdSourcesOutsideUi(rootDir: string, prefix = ''): Array<{ rel: string; source: string }> {
  const dir = prefix ? path.join(rootDir, prefix) : rootDir;
  const out: Array<{ rel: string; source: string }> = [];
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      if (rel === 'ui') continue;
      out.push(...collectProdSourcesOutsideUi(rootDir, rel));
    } else if (entry.isFile() && /\.(?:ts|tsx)$/.test(entry.name) && !entry.name.endsWith('.test.ts')) {
      out.push({ rel, source: readFileSync(path.join(rootDir, rel), 'utf8') });
    }
  }
  return out;
}

function extractBarrelValueExports(barrelSource: string): string[] {
  const exports: string[] = [];
  for (const match of barrelSource.matchAll(/export\s*\{([^}]+)\}\s*from\s*['"][^'"]+['"]/g)) {
    for (const part of match[1]!.split(',')) {
      const trimmed = part.trim();
      if (!trimmed || trimmed.startsWith('type ')) continue;
      const exported = trimmed
        .split(/\s+as\s+/)
        .pop()!
        .trim();
      if (exported) exports.push(exported);
    }
  }
  return exports;
}

function fileImportsValueFromUi(source: string, symbol: string): boolean {
  for (const match of source.matchAll(/import\s*\{([^}]+)\}\s*from\s*['"][^'"]*ui\/[^'"]+['"]/g)) {
    for (const part of match[1]!.split(',')) {
      const trimmed = part.trim();
      if (!trimmed || trimmed.startsWith('type ')) continue;
      const imported = trimmed.split(/\s+as\s+/)[0]!.trim();
      if (imported === symbol) return true;
    }
  }
  return false;
}

function collectUsedIconsOutsideUi(
  files: ReadonlyArray<{ rel: string; source: string }>,
  iconSet: ReadonlySet<string>,
): Set<string> {
  const used = new Set<string>();
  const pullQuotes = (snippet: string) => {
    for (const m of snippet.matchAll(/['"]([a-z][a-z0-9-]*)['"]/g)) {
      if (iconSet.has(m[1]!)) used.add(m[1]!);
    }
  };
  for (const { source } of files) {
    // 1. View-model descriptor fields like `icon: 'sun'`
    for (const m of source.matchAll(/\bicon:\s*([^\n,;]+)/g)) {
      pullQuotes(m[1]!);
    }
    if (!/from\s*['"][^'"]*ui\//.test(source)) continue;
    // 2. JSX `icon="..."` or `icon={...}`
    for (const m of source.matchAll(/\bicon=(?:['"]([^'"]+)['"]|\{([^}]+)\})/g)) {
      if (m[1] && iconSet.has(m[1])) used.add(m[1]);
      if (m[2]) pullQuotes(m[2]);
    }
    // 3. JSX `<Icon ... name="..."` or `name={...}`
    for (const m of source.matchAll(/<Icon\b[^>]*\bname=(?:['"]([^'"]+)['"]|\{([^}]+)\})/g)) {
      if (m[1] && iconSet.has(m[1])) used.add(m[1]);
      if (m[2]) pullQuotes(m[2]);
    }
    // 4. Typed icon helpers/maps returning `IconName`
    for (const m of source.matchAll(/(?:\):\s*IconName|Record<[^,>]+,\s*IconName>)\s*(?:=\s*)?\{([^}]+)\}/g)) {
      pullQuotes(m[1]!);
    }
  }
  return used;
}

// #179 复合原语库契约保留导出（由 compositePrimitives.test.ts 锁定；Wave 2–4 采用了更贴合业务交互形态的对应实现）。
const COMPOSITE_LIBRARY_RESERVED_EXPORTS = new Set<string>([
  'ContextRing',
  'EventLine',
  'StepList',
  'toggleAllChecked',
  'toggleRowChecked',
]);

test('every value export from src/ui/index.ts and all 49 icons in ICON_NAMES are used in production code outside src/ui/', () => {
  const barrel = readFileSync(new URL('./index.ts', import.meta.url), 'utf8');
  const prodFiles = collectProdSourcesOutsideUi(desktopSrcDir);

  const exportedValues = extractBarrelValueExports(barrel);
  assert.ok(exportedValues.length >= 28, 'src/ui/index.ts must export all base and Wave 1 composite Durio primitives');
  const unusedExports = exportedValues.filter(
    (symbol) =>
      !COMPOSITE_LIBRARY_RESERVED_EXPORTS.has(symbol) &&
      !prodFiles.some(({ source }) => fileImportsValueFromUi(source, symbol)),
  );
  assert.deepEqual(
    unusedExports,
    [],
    `src/ui/index.ts has unused value export(s) outside src/ui/: ${unusedExports.join(', ')}`,
  );

  const iconSet = new Set<string>(ICON_NAMES);
  const usedIcons = collectUsedIconsOutsideUi(prodFiles, iconSet);
  const unusedIcons = ICON_NAMES.filter((name) => !usedIcons.has(name));
  assert.deepEqual(
    unusedIcons,
    [],
    `ICON_NAMES has icon(s) unused in production UI outside src/ui/: ${unusedIcons.join(', ')}`,
  );
});

test('ProjectPage reuses shared TONE_TO_DOT from src/ui/ instead of duplicating a local mapping', () => {
  const projectPage = readFileSync(new URL('../ProjectPage.tsx', import.meta.url), 'utf8');
  assert.match(projectPage, /import\s*\{[^}]*\bTONE_TO_DOT\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.doesNotMatch(projectPage, /\bconst\s+TONE_TO_DOT\b/, 'ProjectPage must not redefine local TONE_TO_DOT');
});

test('T186 polish contracts: shared TONE_TO_NOTICE, global outline tag tones, focus guards, live-region dedupe, and radius cleanup', () => {
  const stylesCss = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');
  const settingsCss = readFileSync(new URL('../settings/settings.css', import.meta.url), 'utf8');
  const projectPage = readFileSync(new URL('../ProjectPage.tsx', import.meta.url), 'utf8');
  const cloneDialog = readFileSync(new URL('../CloneDialog.tsx', import.meta.url), 'utf8');
  const globalInstructions = readFileSync(new URL('../GlobalInstructionsPanel.tsx', import.meta.url), 'utf8');
  const startupPanel = readFileSync(new URL('../StartupPanel.tsx', import.meta.url), 'utf8');
  const settingsModel = readFileSync(new URL('../settings/settingsModel.ts', import.meta.url), 'utf8');
  const settingsSection = readFileSync(new URL('../settings/SettingsSection.tsx', import.meta.url), 'utf8');
  const sidebar = readFileSync(new URL('../ProjectSidebar.tsx', import.meta.url), 'utf8');
  const branchPicker = readFileSync(new URL('../GitBranchPicker.tsx', import.meta.url), 'utf8');
  const reviewPanel = readFileSync(new URL('../ReviewPanel.tsx', import.meta.url), 'utf8');
  const verificationPanel = readFileSync(new URL('../VerificationPanel.tsx', import.meta.url), 'utf8');
  const historySearch = readFileSync(new URL('../HistorySearchPanel.tsx', import.meta.url), 'utf8');
  const floatingRunBar = readFileSync(new URL('../chat/FloatingRunBar.tsx', import.meta.url), 'utf8');

  // 1. Shared TONE_TO_NOTICE across all 5 consumers with zero local copies.
  assert.match(projectPage, /import\s*\{[^}]*\bTONE_TO_NOTICE\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.doesNotMatch(projectPage, /\bconst\s+TONE_TO_NOTICE\b/);
  assert.match(cloneDialog, /import\s*\{[^}]*\bTONE_TO_NOTICE\b[^}]*\}\s*from\s*'\.\/ui\/index\.ts'/);
  assert.doesNotMatch(cloneDialog, /\bCLONE_TONE_TO_NOTICE\b/);
  assert.match(globalInstructions, /TONE_TO_NOTICE\[state\.notice\.tone\]/);
  assert.match(startupPanel, /TONE_TO_NOTICE\[notice\.tone\]/);
  assert.match(settingsModel, /from\s*'\.\.\/ui\/statusDotModel\.ts'/);
  assert.doesNotMatch(settingsModel, /\bTONE_TO_NOTICE_MAP\b/);

  // 2. Unlayered .du-tag-outline.du-tag-err / .du-tag-active promoted to styles.css and used in ProjectPage & FloatingRunBar.
  assert.match(stylesCss, /\.du-tag-outline\.du-tag-err\s*\{[^}]*color:\s*var\(--ac-err\);/);
  assert.match(stylesCss, /\.du-tag-outline\.du-tag-active\s*\{[^}]*color:\s*var\(--ac-active\);/);
  assert.doesNotMatch(projectPage, /<Tag\s+tone="outline"\s+className="text-err">/);
  assert.match(projectPage, /<Tag\s+tone="outline"\s+className="du-tag-err">/);
  assert.doesNotMatch(floatingRunBar, /<Tag\s+tone="outline"\s+className="border-active text-active"/);
  assert.match(floatingRunBar, /<Tag\s+tone="outline"\s+className="du-tag-active"/);

  // 3. ProjectSidebar focusLost guard on rename exit + pure effect pendingFocusRef capture on busy menu close.
  assert.match(
    sidebar,
    /const next = reconcileProjectMenuState\(menu, \{ busy, renaming \}\);\s*if \(menu !== null && next === null\) \{\s*if \(busy && !pendingFocusRef\.current\) \{\s*pendingFocusRef\.current = menuAnchorRef\.current \?\? rowBtnRef\.current;\s*\}\s*setMenu\(null\);/,
  );
  assert.match(sidebar, /else if\s*\(isDocumentFocusLost\(\)\)\s*rowBtnRef\.current\?\.focus\(\)/);

  // 4. SettingsSection unused cardClassName removed; settings.css .du-srow-c deduped.
  assert.doesNotMatch(settingsSection, /\bcardClassName\b/);
  const srowCBlock = /\.du-srow-c\s*\{([^}]*)\}/.exec(settingsCss)?.[1] ?? '';
  assert.doesNotMatch(srowCBlock, /\bdisplay:\s*flex\b/);
  assert.match(srowCBlock, /\bflex-wrap:\s*wrap\b/);

  // 5. GitBranchPicker outer read.error & branchNotice guarded by !open; ReviewPanel & VerificationPanel workspace Tag wrap.
  assert.match(branchPicker, /\{!open && read\.error && \(/);
  assert.match(branchPicker, /\{!open && branchNotice && \(/);
  assert.match(reviewPanel, /cx\('du-rp-tag-wrap',\s*header\.workspaceRemoved && 'du-rp-tag-err'\)/);
  assert.match(verificationPanel, /cx\('du-rp-tag-wrap',\s*row\.workspaceRemoved && 'du-rp-tag-err'\)/);

  // 6. HistorySearchPanel filter chips aligned to 8px control radius (rounded-lg).
  assert.match(historySearch, /FILTER_CHIP_CLASS\s*=\s*\n?\s*'rounded-lg\b/);
});
