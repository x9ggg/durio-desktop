import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from 'tailwindcss';
import { computeSelectionState, isDataTableActivateKey, toggleAllChecked, toggleRowChecked } from './dataTableNav.ts';
import {
  capturePopoverTrigger,
  createPopoverFocusState,
  handlePopoverKeyDown,
  isOutsidePopover,
  nextMenuIndex,
  restorePopoverFocus,
} from './popoverNav.ts';

const desktopSrcDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const stylesCss = readFileSync(path.join(desktopSrcDir, 'styles.css'), 'utf8');
const tokensCss = readFileSync(path.join(desktopSrcDir, 'tokens.css'), 'utf8');

test('styles.css isolates Tailwind rounded-* utilities via @theme inline while preserving Durio 4-tier semantic radii', async () => {
  const compiler = await compile(stylesCss, {
    base: desktopSrcDir,
    async loadStylesheet(id, base) {
      const resolved =
        id === 'tailwindcss'
          ? path.resolve(desktopSrcDir, '../node_modules/tailwindcss/index.css')
          : path.resolve(base, id);
      return {
        path: resolved,
        base: path.dirname(resolved),
        content: readFileSync(resolved, 'utf8'),
      };
    },
  });

  const built = compiler.build(['rounded-xs', 'rounded-sm', 'rounded-md', 'rounded-lg', 'rounded-xl', 'rounded-2xl']);
  const expected: ReadonlyArray<readonly [string, string]> = [
    ['rounded-xs', '2px'],
    ['rounded-sm', '4px'],
    ['rounded-md', '6px'],
    ['rounded-lg', '8px'],
    ['rounded-xl', '12px'],
    ['rounded-2xl', '16px'],
  ];

  for (const [cls, px] of expected) {
    const match = new RegExp(`\\.${cls}\\s*\\{[^}]*border-radius:\\s*([^;]+);`).exec(built);
    assert.ok(match, `compiled CSS missing .${cls}`);
    assert.equal(match[1]!.trim(), px, `.${cls} must inline ${px} instead of var(--radius-*)`);
  }

  // tokens.css keeps its 4-tier Durio semantic radius definitions intact.
  assert.match(tokensCss, /--radius-sm:\s*8px;/);
  assert.match(tokensCss, /--radius-md:\s*12px;/);
  assert.match(tokensCss, /--radius-lg:\s*18px;/);
  assert.match(tokensCss, /--radius-full:\s*999px;/);

  // Durio components keep their exact 4-tier radii in styles.css.
  assert.match(/\.du-btn\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-sm\)/);
  assert.match(/\.du-field-box\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-sm\)/);
  assert.match(/\.du-select\s+select\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-sm\)/);
  assert.match(/\.du-pop\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-md\)/);
  assert.match(/\.du-codeblock\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-md\)/);
  assert.match(/\.du-composer\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-lg\)/);
  assert.match(/\.du-bubble\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-lg\)/);
  assert.match(/\.du-send\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '', /border-radius:\s*var\(--radius-full\)/);

  // Focus-visible and prefers-reduced-motion cover new interactive controls and animated dots.
  assert.match(stylesCss, /\.du-mp-row/);
  assert.match(stylesCss, /\.du-dt\s+tbody\s+tr:focus-visible/);
  assert.match(stylesCss, /\.du-tool-run\s+\.du-dot/);
});

test('popoverNav navigates menu items with ArrowDown/ArrowUp/Home/End while skipping disabled and separator rows', () => {
  const items = [
    { kind: 'item' as const },
    { kind: 'separator' as const },
    { kind: 'item' as const, disabled: true },
    { kind: 'item' as const },
    { kind: 'item' as const },
  ];

  assert.equal(nextMenuIndex(items, 0, 'ArrowDown'), 3);
  assert.equal(nextMenuIndex(items, 3, 'ArrowDown'), 4);
  assert.equal(nextMenuIndex(items, 4, 'ArrowDown'), 0);
  assert.equal(nextMenuIndex(items, 0, 'ArrowUp'), 4);
  assert.equal(nextMenuIndex(items, 3, 'ArrowUp'), 0);
  assert.equal(nextMenuIndex(items, 3, 'Home'), 0);
  assert.equal(nextMenuIndex(items, 0, 'End'), 4);
  assert.equal(nextMenuIndex(items, -1, 'ArrowDown'), 0);
  assert.equal(nextMenuIndex(items, -1, 'ArrowUp'), 4);
  assert.equal(nextMenuIndex(items, 0, 'Tab'), -1);
  assert.equal(nextMenuIndex([], 0, 'ArrowDown'), -1);
  assert.equal(nextMenuIndex([{ kind: 'separator' }, { kind: 'item', disabled: true }], 0, 'Home'), -1);
});

test('popoverNav captures trigger, handles Esc without IME interference, detects outside clicks, and restores focus', () => {
  let anchorFocused = 0;
  let activeFocused = 0;
  const anchor = {
    isConnected: true,
    focus() {
      anchorFocused += 1;
    },
  };
  const active = {
    isConnected: true,
    focus() {
      activeFocused += 1;
    },
  };

  const state = createPopoverFocusState();
  capturePopoverTrigger(state, anchor, () => active);
  assert.equal(state.previousTrigger, anchor);
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(anchorFocused, 1);
  assert.equal(state.previousTrigger, null);

  capturePopoverTrigger(state, null, () => active);
  assert.equal(state.previousTrigger, active);
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(activeFocused, 1);

  const detached = {
    isConnected: false,
    focus() {
      throw new Error('should not focus detached element');
    },
  };
  capturePopoverTrigger(state, detached, () => null);
  assert.equal(restorePopoverFocus(state), false);
  assert.equal(state.previousTrigger, null);

  let prevented = 0;
  let closed = 0;
  const makeKey = (key: string, extra: { defaultPrevented?: boolean; isComposing?: boolean } = {}) => ({
    key,
    ...extra,
    preventDefault() {
      prevented += 1;
    },
  });
  assert.equal(
    handlePopoverKeyDown(makeKey('Enter'), () => (closed += 1)),
    false,
  );
  assert.equal(
    handlePopoverKeyDown(makeKey('Escape', { defaultPrevented: true }), () => (closed += 1)),
    false,
  );
  assert.equal(
    handlePopoverKeyDown(makeKey('Escape', { isComposing: true }), () => (closed += 1)),
    false,
  );
  assert.equal(
    handlePopoverKeyDown(makeKey('Escape'), () => (closed += 1)),
    true,
  );
  assert.equal(prevented, 1);
  assert.equal(closed, 1);

  const insideNode = {};
  const outsideNode = {};
  const pop = { contains: (n: unknown) => n === insideNode };
  const anc = { contains: (n: unknown) => n === anchor };
  assert.equal(isOutsidePopover(insideNode, pop, anc), false);
  assert.equal(isOutsidePopover(anchor, pop, anc), false);
  assert.equal(isOutsidePopover(outsideNode, pop, anc), true);
  assert.equal(isOutsidePopover(outsideNode, pop, null), true);
  assert.equal(isOutsidePopover(null, pop, anc), false);
});

test('dataTableNav handles keyboard row activation and checkbox selection state cleanly', () => {
  assert.equal(isDataTableActivateKey({ key: 'Enter' }), true);
  assert.equal(isDataTableActivateKey({ key: ' ' }), true);
  assert.equal(isDataTableActivateKey({ key: 'Spacebar' }), false);
  assert.equal(isDataTableActivateKey({ key: 'Enter', metaKey: true }), false);
  assert.equal(isDataTableActivateKey({ key: ' ', ctrlKey: true }), false);
  assert.equal(isDataTableActivateKey({ key: 'Enter', altKey: true }), false);

  assert.deepEqual(computeSelectionState([], new Set()), { allChecked: false, someChecked: false });
  assert.deepEqual(computeSelectionState(['a', 'b'], new Set()), { allChecked: false, someChecked: false });
  assert.deepEqual(computeSelectionState(['a', 'b'], new Set(['a'])), { allChecked: false, someChecked: true });
  assert.deepEqual(computeSelectionState(['a', 'b'], new Set(['a', 'b'])), { allChecked: true, someChecked: true });

  assert.deepEqual([...toggleRowChecked(new Set(['a']), 'b', true)], ['a', 'b']);
  assert.deepEqual([...toggleRowChecked(new Set(['a', 'b']), 'a', false)], ['b']);
  assert.deepEqual([...toggleAllChecked(['a', 'b'], true)], ['a', 'b']);
  assert.deepEqual([...toggleAllChecked(['a', 'b'], false)], []);
});

test('composite primitives export required components with accessible roles and RunsPanel upgrades Facts and SendGate', () => {
  const barrel = readFileSync(new URL('./index.ts', import.meta.url), 'utf8');
  for (const symbol of [
    'Select',
    'Popover',
    'ActionMenu',
    'CodeBlock',
    'Table',
    'DataTable',
    'KeyValueGrid',
    'StepList',
    'StatList',
    'CheckpointList',
    'ResourceList',
    'EventLine',
    'ContextRing',
    'RichText',
  ]) {
    assert.match(barrel, new RegExp(`\\b${symbol}\\b`), `src/ui/index.ts missing export ${symbol}`);
  }

  const selectSrc = readFileSync(new URL('./Select.tsx', import.meta.url), 'utf8');
  assert.match(selectSrc, /\blabel:\s*string;/);
  assert.match(selectSrc, /aria-label=\{label\}/);
  assert.match(selectSrc, /className=\{cx\('du-select'/);

  const popoverSrc = readFileSync(new URL('./Popover.tsx', import.meta.url), 'utf8');
  assert.match(popoverSrc, /role="menu"/);
  assert.match(popoverSrc, /role="menuitem"/);
  assert.match(popoverSrc, /restorePopoverFocus\(/);

  const codeBlockSrc = readFileSync(new URL('./CodeBlock.tsx', import.meta.url), 'utf8');
  assert.match(codeBlockSrc, /className=\{cx\('du-codeblock'/);
  assert.match(codeBlockSrc, /<IconButton\b/);

  const tableSrc = readFileSync(new URL('./Table.tsx', import.meta.url), 'utf8');
  assert.match(tableSrc, /className=\{cx\('du-table'/);
  assert.match(tableSrc, /scope="col"/);

  const dataTableSrc = readFileSync(new URL('./DataTable.tsx', import.meta.url), 'utf8');
  assert.match(dataTableSrc, /className=\{cx\('du-dt-wrap'/);
  assert.match(dataTableSrc, /stopPropagation\(/);
  assert.match(dataTableSrc, /aria-selected=/);

  const kvSrc = readFileSync(new URL('./KeyValueGrid.tsx', import.meta.url), 'utf8');
  assert.match(kvSrc, /<dl\b/);
  assert.match(kvSrc, /du-kv2/);

  const stepSrc = readFileSync(new URL('./StepList.tsx', import.meta.url), 'utf8');
  assert.match(stepSrc, /du-steps/);

  const statSrc = readFileSync(new URL('./StatList.tsx', import.meta.url), 'utf8');
  assert.match(statSrc, /du-stats/);
  assert.match(statSrc, /du-bar-hot/);

  const cpSrc = readFileSync(new URL('./CheckpointList.tsx', import.meta.url), 'utf8');
  assert.match(cpSrc, /<ol\b/);
  assert.match(cpSrc, /du-cp/);

  const resSrc = readFileSync(new URL('./ResourceList.tsx', import.meta.url), 'utf8');
  assert.match(resSrc, /du-reslist/);
  assert.match(resSrc, /aria-expanded=/);

  const eventSrc = readFileSync(new URL('./EventLine.tsx', import.meta.url), 'utf8');
  assert.match(eventSrc, /du-event/);

  const ringSrc = readFileSync(new URL('./ContextRing.tsx', import.meta.url), 'utf8');
  assert.match(ringSrc, /role="img"/);
  assert.match(ringSrc, /du-ring-hot/);

  const runsPanelSrc = readFileSync(new URL('../RunsPanel.tsx', import.meta.url), 'utf8');
  assert.match(runsPanelSrc, /KeyValueGrid/);
  assert.match(runsPanelSrc, /role="alertdialog"/);
  assert.match(runsPanelSrc, /aria-label="未保存的文件"/);
  assert.match(runsPanelSrc, /du-notice-warn/);
  assert.match(runsPanelSrc, /<Button\b/);
});
