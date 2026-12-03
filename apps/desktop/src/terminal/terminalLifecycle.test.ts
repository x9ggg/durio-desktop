import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ITheme } from '@xterm/xterm';
import type { TermSize } from '@durio/protocol';
import { createXtermTheme } from '../theme/index.ts';
import {
  createDeferredTerminalScreen,
  createTerminalMountGate,
  type DeferredTerminalInstance,
} from './terminalLifecycle.ts';

test('createTerminalMountGate blocks open while hidden or zero-sized, opens once on first visible non-zero, and keeps alive across hide/show', () => {
  let openCount = 0;
  let reappearCount = 0;
  let disposeCount = 0;

  const gate = createTerminalMountGate({
    onOpen: () => {
      openCount += 1;
    },
    onReappear: () => {
      reappearCount += 1;
    },
    onDispose: () => {
      disposeCount += 1;
    },
  });

  assert.equal(gate.phase(), 'pending');
  assert.equal(gate.observe(false, { width: 640, height: 240 }), 'waiting');
  assert.equal(gate.observe(true, { width: 0, height: 240 }), 'waiting');
  assert.equal(gate.observe(true, { width: 640, height: 0 }), 'waiting');
  assert.equal(openCount, 0);

  // First visible non-zero rect opens exactly once.
  assert.equal(gate.observe(true, { width: 640, height: 240 }), 'opened');
  assert.equal(gate.phase(), 'opened');
  assert.equal(openCount, 1);
  assert.equal(reappearCount, 0);

  // Repeated visible observations never re-open or trigger reappear.
  assert.equal(gate.observe(true, { width: 700, height: 260 }), 'visible');
  assert.equal(openCount, 1);
  assert.equal(reappearCount, 0);

  // Collapsing drawer or switching route hides without disposing or re-opening.
  assert.equal(gate.observe(false, { width: 0, height: 0 }), 'hidden');
  assert.equal(gate.phase(), 'opened');
  assert.equal(disposeCount, 0);

  // Re-expanding drawer notifies reappear once, never calls onOpen again or re-fires while staying visible.
  assert.equal(gate.observe(true, { width: 640, height: 240 }), 'visible');
  assert.equal(gate.observe(true, { width: 720, height: 260 }), 'visible');
  assert.equal(openCount, 1);
  assert.equal(reappearCount, 1);

  // Dispose cleans up once; subsequent calls are no-ops.
  gate.dispose();
  gate.dispose();
  assert.equal(gate.phase(), 'disposed');
  assert.equal(disposeCount, 1);
  assert.equal(gate.observe(true, { width: 640, height: 240 }), 'disposed');
  assert.equal(openCount, 1);
});

test('createTerminalMountGate disposed before opening never invokes onDispose or opens later', () => {
  let openCount = 0;
  let disposeCount = 0;
  const gate = createTerminalMountGate({
    onOpen: () => {
      openCount += 1;
    },
    onDispose: () => {
      disposeCount += 1;
    },
  });
  gate.dispose();
  assert.equal(gate.phase(), 'disposed');
  assert.equal(disposeCount, 0);
  assert.equal(gate.observe(true, { width: 500, height: 200 }), 'disposed');
  assert.equal(openCount, 0);
});

test('createDeferredTerminalScreen defers term.open and followScreen, hot-swaps Custard/Husk theme, and preserves single subscription across hide/show', () => {
  const container = { tag: 'terminal-host' };
  let createCalls = 0;
  let openCalls = 0;
  let subscribeCalls = 0;
  const refreshRanges: Array<[number, number]> = [];
  let clearCalls = 0;
  let termDisposed = 0;
  let viewDisposed = 0;
  const openedWithSizes: TermSize[] = [];
  const resizedTo: TermSize[] = [];
  const viewChanges: Array<boolean> = [];
  let createdTerm: DeferredTerminalInstance | undefined;

  const screen = createDeferredTerminalScreen({
    container,
    initialSize: { cols: 80, rows: 24 },
    initialTheme: 'light',
    createTerminal: (size) => {
      createCalls += 1;
      openedWithSizes.push(size);
      const term: DeferredTerminalInstance = {
        options: { theme: undefined as ITheme | undefined },
        rows: size.rows,
        open: (el) => {
          assert.equal(el, container);
          openCalls += 1;
        },
        refresh: (start, end) => {
          refreshRanges.push([start, end]);
        },
        clear: () => {
          clearCalls += 1;
        },
        dispose: () => {
          termDisposed += 1;
        },
      };
      createdTerm = term;
      return term;
    },
    startFollow: () => {
      subscribeCalls += 1;
      return {
        resize: (next) => resizedTo.push(next),
        dispose: () => {
          viewDisposed += 1;
        },
      };
    },
    onViewChange: (v) => viewChanges.push(v !== undefined),
  });

  // Changes while collapsed do NOT open xterm or subscribe.
  screen.setSize({ cols: 120, rows: 32 });
  screen.setTheme('dark');
  assert.equal(screen.observe(false, { width: 0, height: 0 }), 'waiting');
  assert.equal(createCalls, 0);
  assert.equal(openCalls, 0);
  assert.equal(subscribeCalls, 0);
  assert.equal(screen.view(), undefined);

  // First visible non-zero measurement opens once with latest size & Husk dark theme.
  assert.equal(screen.observe(true, { width: 800, height: 240 }), 'opened');
  assert.equal(createCalls, 1);
  assert.equal(openCalls, 1);
  assert.equal(subscribeCalls, 1);
  assert.deepEqual(openedWithSizes, [{ cols: 120, rows: 32 }]);
  assert.deepEqual(createdTerm?.options.theme, createXtermTheme('dark'));
  assert.ok(screen.view());
  assert.deepEqual(viewChanges, [true]);

  // Theme hot-swap updates options.theme in-place without recreating or re-subscribing.
  screen.setTheme('light');
  assert.deepEqual(createdTerm?.options.theme, createXtermTheme('light'));
  assert.equal(createCalls, 1);
  assert.equal(openCalls, 1);
  assert.equal(subscribeCalls, 1);

  // Grid size toggle forwards to view.resize().
  screen.setSize({ cols: 80, rows: 24 });
  assert.deepEqual(resizedTo, [{ cols: 80, rows: 24 }]);

  // Hide and re-show: keeps xterm & single subscription alive, refreshes exact 0..rows-1 range once on reappear.
  assert.equal(screen.observe(false, { width: 0, height: 0 }), 'hidden');
  assert.equal(viewDisposed, 0);
  assert.equal(termDisposed, 0);
  assert.equal(screen.observe(true, { width: 800, height: 240 }), 'visible');
  assert.equal(openCalls, 1);
  assert.equal(subscribeCalls, 1);
  assert.deepEqual(refreshRanges, [[0, 31]]);

  // If terminal has 0 rows (or 1 row boundary), refresh respects rows > 0 cleanly.
  createdTerm!.rows = 0;
  assert.equal(screen.observe(false, { width: 0, height: 0 }), 'hidden');
  assert.equal(screen.observe(true, { width: 800, height: 240 }), 'visible');
  assert.deepEqual(refreshRanges, [[0, 31]]);
  createdTerm!.rows = 1;
  assert.equal(screen.observe(false, { width: 0, height: 0 }), 'hidden');
  assert.equal(screen.observe(true, { width: 800, height: 240 }), 'visible');
  assert.deepEqual(refreshRanges, [
    [0, 31],
    [0, 0],
  ]);

  // Clear delegates to xterm clear().
  screen.clear();
  assert.equal(clearCalls, 1);

  // Dispose tears down view & term once and ignores later operations.
  screen.dispose();
  assert.equal(viewDisposed, 1);
  assert.equal(termDisposed, 1);
  assert.equal(screen.view(), undefined);
  assert.deepEqual(viewChanges, [true, false]);
  screen.clear();
  screen.setSize({ cols: 120, rows: 32 });
  assert.equal(clearCalls, 1);
  assert.deepEqual(resizedTo, [{ cols: 80, rows: 24 }]);
});

test('DeferredTerminalScreen.refresh repaints full row range only while opened and visible', () => {
  const refreshRanges: Array<[number, number]> = [];
  let createdTerm: DeferredTerminalInstance | undefined;

  const screen = createDeferredTerminalScreen({
    container: { tag: 'terminal-host' },
    initialSize: { cols: 80, rows: 24 },
    initialTheme: 'light',
    createTerminal: (size) => {
      const term: DeferredTerminalInstance = {
        options: { theme: undefined as ITheme | undefined },
        rows: size.rows,
        open: () => {},
        refresh: (start, end) => refreshRanges.push([start, end]),
        dispose: () => {},
      };
      createdTerm = term;
      return term;
    },
    startFollow: () => ({
      resize: () => {},
      dispose: () => {},
    }),
  });

  // Pending: refresh is a no-op.
  screen.refresh();
  assert.deepEqual(refreshRanges, []);

  // Opened and visible: refresh repaints 0..rows-1.
  assert.equal(screen.observe(true, { width: 640, height: 240 }), 'opened');
  screen.refresh();
  assert.deepEqual(refreshRanges, [[0, 23]]);

  // Collapsed / hidden: refresh is a no-op.
  assert.equal(screen.observe(false, { width: 0, height: 0 }), 'hidden');
  screen.refresh();
  assert.deepEqual(refreshRanges, [[0, 23]]);

  // Zero-sized rect while visible=true is also hidden: refresh stays a no-op.
  assert.equal(screen.observe(true, { width: 0, height: 240 }), 'hidden');
  screen.refresh();
  assert.deepEqual(refreshRanges, [[0, 23]]);

  // Re-visible: observe triggers onReappear once, then explicit refresh repaints again.
  assert.equal(screen.observe(true, { width: 640, height: 240 }), 'visible');
  assert.deepEqual(refreshRanges, [
    [0, 23],
    [0, 23],
  ]);
  createdTerm!.rows = 32;
  screen.refresh();
  assert.deepEqual(refreshRanges, [
    [0, 23],
    [0, 23],
    [0, 31],
  ]);

  // Disposed: refresh is a no-op.
  screen.dispose();
  screen.refresh();
  assert.deepEqual(refreshRanges, [
    [0, 23],
    [0, 23],
    [0, 31],
  ]);

  // Terminal without optional refresh() handles explicit refresh safely without throwing.
  const withoutRefresh = createDeferredTerminalScreen({
    container: { tag: 'terminal-host-no-refresh' },
    initialSize: { cols: 80, rows: 24 },
    initialTheme: 'light',
    createTerminal: (size) => ({
      options: { theme: undefined as ITheme | undefined },
      rows: size.rows,
      open: () => {},
      dispose: () => {},
    }),
    startFollow: () => ({
      resize: () => {},
      dispose: () => {},
    }),
  });
  assert.equal(withoutRefresh.observe(true, { width: 640, height: 240 }), 'opened');
  withoutRefresh.refresh();
  withoutRefresh.dispose();
});
