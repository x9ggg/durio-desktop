import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { cx } from './cx.ts';
import {
  createDialogFocusState,
  handleDialogCancel,
  restoreDialogFocus,
  syncNativeDialog,
  type FocusableElementLike,
  type NativeDialogLike,
} from './dialogLifecycle.ts';
import { ICON_NAMES, ICON_PATHS, isFilledIcon, type IconName } from './icons.ts';
import { nextSegmentedIndex } from './segmentedNav.ts';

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

test('icon catalog defines exactly 46 single-color SVG icons covering all desktop workbench domains', () => {
  assert.equal(ICON_NAMES.length, 46, 'expected 46 icons in ICON_NAMES');
  assert.equal(new Set(ICON_NAMES).size, 46, 'icon names must be unique');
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
