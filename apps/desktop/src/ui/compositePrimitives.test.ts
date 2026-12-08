import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from 'tailwindcss';
import {
  computeSelectionState,
  isDataTableActivateKey,
  isInteractiveCellTarget,
  toggleAllChecked,
  toggleRowChecked,
} from './dataTableNav.ts';
import {
  capturePopoverTrigger,
  createPopoverFocusState,
  handlePopoverKeyDown,
  isActiveFocusOutsidePopover,
  isOutsidePopover,
  markPopoverCloseReason,
  nextMenuIndex,
  recordPopoverFocusIn,
  recordPopoverFocusOut,
  restorePopoverFocus,
  shouldRestorePopoverFocus,
} from './popoverNav.ts';
import { assignStableKeys } from './stableKeys.ts';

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

  // REV-1: prefers-reduced-motion must appear strictly after all animation: rules and :focus-visible must include .du-think-head.
  const reducedMotionIdx = stylesCss.indexOf('@media (prefers-reduced-motion: reduce)');
  assert.ok(reducedMotionIdx > 0, 'styles.css must define @media (prefers-reduced-motion: reduce)');
  const afterReducedMotion = stylesCss.slice(reducedMotionIdx);
  const reducedMotionEnd = reducedMotionIdx + afterReducedMotion.indexOf('\n}\n') + 3;
  const beforeReducedMotion = stylesCss.slice(0, reducedMotionIdx);
  const tailAfterReducedMotion = stylesCss.slice(reducedMotionEnd);
  assert.ok(beforeReducedMotion.includes('animation:'), 'animation rules should precede reduced-motion block');
  assert.doesNotMatch(
    tailAfterReducedMotion,
    /\banimation\s*:/,
    'no animation: declarations may appear after @media (prefers-reduced-motion: reduce)',
  );
  const focusVisibleBlock = /:where\(([\s\S]*?)\):focus-visible/.exec(stylesCss)?.[1] ?? '';
  assert.match(focusVisibleBlock, /\.du-think-head\b/, ':focus-visible list must include .du-think-head');

  // REV-3: .du-cp-a and .du-msg-acts must stay keyboard-reachable (no display:none / visibility:hidden).
  const cpActionsRule = /\.du-cp-a\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '';
  assert.doesNotMatch(cpActionsRule, /display\s*:\s*none/, '.du-cp-a must not use display: none');
  assert.match(cpActionsRule, /opacity\s*:\s*0/, '.du-cp-a should hide visually with opacity: 0');
  assert.match(stylesCss, /\.du-cp-i:focus-within\s+\.du-cp-a/);
  const msgActsRule = /\.du-msg-acts\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '';
  assert.doesNotMatch(msgActsRule, /visibility\s*:\s*hidden/, '.du-msg-acts must not use visibility: hidden');

  // REV-5: system dark mode dialog backdrop and .du-richtext zero bottom margin.
  assert.match(
    stylesCss,
    /@media\s*\(prefers-color-scheme:\s*dark\)\s*\{[\s\S]*?:root:not\(\[data-theme='light'\]\)\s+dialog\.du-dialog::backdrop/,
  );
  const richTextPRule = /\.du-richtext\s+p\s*\{[^}]*\}/.exec(stylesCss)?.[0] ?? '';
  assert.match(richTextPRule, /margin\s*:\s*0\s*;/, '.du-richtext p should use margin: 0 so gap controls spacing');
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
  recordPopoverFocusIn(state);
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(anchorFocused, 1);
  assert.equal(state.previousTrigger, null);

  capturePopoverTrigger(state, null, () => active);
  assert.equal(state.previousTrigger, active);
  recordPopoverFocusIn(state);
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(activeFocused, 1);

  const detached = {
    isConnected: false,
    focus() {
      throw new Error('should not focus detached element');
    },
  };
  capturePopoverTrigger(state, detached, () => null);
  recordPopoverFocusIn(state);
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

  // REV-2: shouldRestorePopoverFocus & closeReason prevent focus hijack on outside click / background programmatic close.
  assert.equal(shouldRestorePopoverFocus('escape', false), true);
  assert.equal(shouldRestorePopoverFocus('escape', true), true);
  assert.equal(shouldRestorePopoverFocus('outside', true), false);
  assert.equal(shouldRestorePopoverFocus('outside', false), false);
  assert.equal(shouldRestorePopoverFocus('programmatic', true), true);
  assert.equal(shouldRestorePopoverFocus('programmatic', false), false);

  // Outside pointer close must not hijack focus even if focus was inside popover on mousedown.
  capturePopoverTrigger(state, anchor, () => null);
  recordPopoverFocusIn(state);
  markPopoverCloseReason(state, 'outside');
  assert.equal(restorePopoverFocus(state), false);
  assert.equal(anchorFocused, 1);
  assert.equal(state.previousTrigger, null);
  assert.equal(state.closeReason, 'programmatic');

  // Escape close restores focus even if focus wasn't inside popover.
  capturePopoverTrigger(state, anchor, () => null);
  markPopoverCloseReason(state, 'escape');
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(anchorFocused, 2);
  assert.equal(state.closeReason, 'programmatic');

  // Programmatic close only restores focus when focus had been inside popover.
  capturePopoverTrigger(state, anchor, () => null);
  assert.equal(restorePopoverFocus(state), false);
  assert.equal(anchorFocused, 2);
  assert.equal(state.previousTrigger, null);

  capturePopoverTrigger(state, anchor, () => null);
  recordPopoverFocusIn(state);
  assert.equal(restorePopoverFocus(state), true);
  assert.equal(anchorFocused, 3);
});

test('popoverNav restores focus across React 19 controlled unmount timing without stealing deliberate external focus', () => {
  let triggerFocused = 0;
  const trigger = {
    isConnected: true,
    focus() {
      triggerFocused += 1;
    },
  };
  const body = { tag: 'BODY' };
  const docEl = { tag: 'HTML' };
  const menuItem = { tag: 'BUTTON' };
  const secondItem = { tag: 'BUTTON' };
  const externalInput = { tag: 'INPUT' };

  const livePopover = { contains: (node: unknown) => node === menuItem || node === secondItem };
  const detachedPopover = { contains: () => false };

  // Direct branch coverage for isActiveFocusOutsidePopover & shouldRestorePopoverFocus.
  assert.equal(isActiveFocusOutsidePopover({ activeElement: null, body, documentElement: docEl }), false);
  assert.equal(isActiveFocusOutsidePopover({ activeElement: body, body, documentElement: docEl }), false);
  assert.equal(isActiveFocusOutsidePopover({ activeElement: docEl, body, documentElement: docEl }), false);
  assert.equal(
    isActiveFocusOutsidePopover({
      activeElement: menuItem,
      body,
      documentElement: docEl,
      popoverElement: livePopover,
    }),
    false,
  );
  assert.equal(
    isActiveFocusOutsidePopover({
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: livePopover,
    }),
    true,
  );
  assert.equal(
    isActiveFocusOutsidePopover({
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: null,
    }),
    true,
  );
  assert.equal(
    shouldRestorePopoverFocus('programmatic', true, {
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    false,
  );
  assert.equal(
    shouldRestorePopoverFocus('programmatic', true, {
      activeElement: body,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    true,
  );

  // Path 1: Menu item click -> React 19 detaches ref & removes menuitem (focusout relatedTarget=null, activeElement=body) -> restores trigger.
  const state = createPopoverFocusState();
  assert.equal(state.hadFocusInside, false);
  capturePopoverTrigger(state, trigger, () => null);
  recordPopoverFocusIn(state);
  // Moving focus between items inside popover keeps hadFocusInside=true.
  recordPopoverFocusOut(state, secondItem, livePopover);
  assert.equal(state.hadFocusInside, true);
  // React 19 removes menuitem from DOM -> focusout has relatedTarget=null, must NOT clear hadFocusInside.
  recordPopoverFocusOut(state, null, livePopover);
  assert.equal(state.hadFocusInside, true);
  // Cleanup runs after DOM removal with popRef.current === null and document.activeElement === body.
  assert.equal(
    restorePopoverFocus(state, {
      activeElement: body,
      body,
      documentElement: docEl,
      popoverElement: null,
    }),
    true,
  );
  assert.equal(triggerFocused, 1);
  assert.equal(state.hadFocusInside, false);

  // Path 2a: Menu item onSelect synchronously moves focus to an external input (focusout delivers relatedTarget=externalInput).
  capturePopoverTrigger(state, trigger, () => null);
  recordPopoverFocusIn(state);
  recordPopoverFocusOut(state, externalInput, null);
  assert.equal(state.hadFocusInside, false);
  recordPopoverFocusIn(state);
  recordPopoverFocusOut(state, externalInput, livePopover);
  assert.equal(state.hadFocusInside, false);
  assert.equal(
    restorePopoverFocus(state, {
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    false,
  );
  assert.equal(triggerFocused, 1);

  // Path 2b: Even if focusout was not observed before unmount, activeElement on externalInput prevents focus hijack.
  capturePopoverTrigger(state, trigger, () => null);
  recordPopoverFocusIn(state);
  assert.equal(
    restorePopoverFocus(state, {
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    false,
  );
  assert.equal(triggerFocused, 1);

  // Path 3: Outside pointer click closes popover -> never steals focus even if activeElement reset to body.
  capturePopoverTrigger(state, trigger, () => null);
  recordPopoverFocusIn(state);
  markPopoverCloseReason(state, 'outside');
  assert.equal(
    restorePopoverFocus(state, {
      activeElement: body,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    false,
  );
  assert.equal(triggerFocused, 1);

  // Path 4: Escape closes popover -> always restores focus to trigger.
  capturePopoverTrigger(state, trigger, () => null);
  markPopoverCloseReason(state, 'escape');
  assert.equal(
    restorePopoverFocus(state, {
      activeElement: externalInput,
      body,
      documentElement: docEl,
      popoverElement: detachedPopover,
    }),
    true,
  );
  assert.equal(triggerFocused, 2);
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

  // REV-6: ignore keydown bubbling from interactive controls inside DataTable cells.
  assert.equal(isInteractiveCellTarget(null), false);
  assert.equal(isInteractiveCellTarget(undefined), false);
  assert.equal(isInteractiveCellTarget({ tagName: 'button' }), true);
  assert.equal(isInteractiveCellTarget({ tagName: 'A' }), true);
  assert.equal(isInteractiveCellTarget({ tagName: 'INPUT' }), true);
  assert.equal(isInteractiveCellTarget({ tagName: 'SELECT' }), true);
  assert.equal(isInteractiveCellTarget({ tagName: 'TEXTAREA' }), true);
  assert.equal(isInteractiveCellTarget({ tagName: 'TD' }), false);
  assert.equal(
    isInteractiveCellTarget({ tagName: 'SPAN', closest: (sel) => (sel.includes('button') ? {} : null) }),
    true,
  );
  assert.equal(isInteractiveCellTarget({ tagName: 'SPAN', closest: () => null }), false);

  // REV-8: shared assignStableKeys produces sequential collision-free keys.
  assert.deepEqual(
    assignStableKeys([], () => 'x'),
    [],
  );
  assert.deepEqual(
    assignStableKeys(['sep', 'a', 'sep', 'a'], (x) => x),
    [
      { key: 'sep-0', item: 'sep' },
      { key: 'a-0', item: 'a' },
      { key: 'sep-1', item: 'sep' },
      { key: 'a-1', item: 'a' },
    ],
  );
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

  // REV-2 & REV2-1: ActionMenu/Popover focus tracking across React 19 controlled unmount.
  assert.doesNotMatch(popoverSrc, /itemRefs\.current\[idx\]\s*=\s*null;/);
  assert.match(popoverSrc, /itemRefs\.current\.indexOf\(/);
  assert.match(popoverSrc, /markPopoverCloseReason\(/);
  assert.match(popoverSrc, /addEventListener\('focusin'/);
  assert.match(popoverSrc, /addEventListener\('focusout'/);
  assert.doesNotMatch(popoverSrc, /popRef\.current\?\.contains\(/);

  // REV-5 & REV2-3: settings.css scopes .du-kbd, .du-nav, and .du-nav-* inside .du-settings-shell.
  const settingsCss = readFileSync(path.join(desktopSrcDir, 'settings/settings.css'), 'utf8');
  assert.doesNotMatch(settingsCss, /^\.du-kbd\s*\{/m, 'settings.css must scope .du-kbd under .du-settings-shell');
  assert.doesNotMatch(settingsCss, /^\.du-nav\s*\{/m, 'settings.css must scope .du-nav under .du-settings-shell');
  assert.doesNotMatch(
    settingsCss,
    /^\.du-nav-row\s*\{/m,
    'settings.css must scope .du-nav-row under .du-settings-shell',
  );

  // REV-6 & REV2-2: StatList finite ratio guard, StepList failed accessible text, DataTable indeterminate, aria-sort & click guard.
  assert.match(statSrc, /Number\.isFinite\(/);
  assert.match(stepSrc, /失败/);
  assert.match(dataTableSrc, /indeterminate\s*=/);
  assert.match(dataTableSrc, /aria-sort=/);
  assert.match(dataTableSrc, /isInteractiveCellTarget\(/);
  assert.doesNotMatch(
    dataTableSrc,
    /onClick=\{\(\)\s*=>\s*onSelect\?\.\(row\)\}/,
    'DataTable row onClick must guard interactive cell targets',
  );

  // REV-7: CodeBlock handles clipboard promise rejection without unhandled rejection.
  assert.match(codeBlockSrc, /\.writeText\(value\)\.then\(/);

  // REV-8: toggleRowChecked and toggleAllChecked are exported from src/ui/index.ts.
  assert.match(barrel, /\btoggleRowChecked\b/);
  assert.match(barrel, /\btoggleAllChecked\b/);
});
