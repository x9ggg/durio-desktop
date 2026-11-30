import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import { createWatchCoalescer, WATCH_COALESCE_MS } from './watchCoalesce.ts';

test('rapid scheduled bursts coalesce into one read after the 75ms debounce window', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const values: string[] = [];
  let reads = 0;
  const coalescer = createWatchCoalescer({
    read: async () => `v${++reads}`,
    onValue: (v) => values.push(v),
    onError: (e) => assert.fail(`unexpected error: ${String(e)}`),
  });

  for (let i = 0; i < 10; i++) {
    coalescer.schedule();
    t.mock.timers.tick(10);
  }
  assert.equal(reads, 0, 'debounce window resets on each event in the burst');

  t.mock.timers.tick(WATCH_COALESCE_MS - 11);
  assert.equal(reads, 0);
  t.mock.timers.tick(1);
  assert.equal(reads, 1, 'entire burst triggers exactly one read');

  await setImmediate();
  assert.deepEqual(values, ['v1']);

  t.mock.timers.tick(1000);
  await setImmediate();
  assert.equal(reads, 1, 'remains idle after settling');
});

test('10 events during an in-flight read never overlap, apply the first result, and run one coalesced follow-up', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const first = Promise.withResolvers<string>();
  const second = Promise.withResolvers<string>();
  const values: string[] = [];
  let inFlight = 0;
  let maxInFlight = 0;
  let reads = 0;

  const coalescer = createWatchCoalescer({
    read: async () => {
      reads += 1;
      inFlight += 1;
      maxInFlight = Math.max(maxInFlight, inFlight);
      try {
        return await (reads === 1 ? first.promise : second.promise);
      } finally {
        inFlight -= 1;
      }
    },
    onValue: (v) => values.push(v),
    onError: (e) => assert.fail(`unexpected error: ${String(e)}`),
  });

  coalescer.refresh();
  assert.equal(reads, 1);

  for (let i = 0; i < 10; i++) {
    coalescer.schedule();
  }
  t.mock.timers.tick(1000);
  assert.equal(reads, 1, 'must never fire concurrent reads while first is unresolved');
  assert.equal(maxInFlight, 1);

  first.resolve('first-result');
  await setImmediate();
  assert.deepEqual(values, ['first-result'], 'completed in-flight read must render immediately');
  assert.equal(reads, 1, 'trailing scheduled read waits for debounce window');

  t.mock.timers.tick(WATCH_COALESCE_MS - 1);
  assert.equal(reads, 1);
  t.mock.timers.tick(1);
  assert.equal(reads, 2, 'exactly one coalesced follow-up read starts');
  assert.equal(maxInFlight, 1);

  second.resolve('second-result');
  await setImmediate();
  assert.deepEqual(values, ['first-result', 'second-result']);
  assert.equal(reads, 2);
});

test('refresh cancels a pending debounce timer when idle and upgrades to an immediate follow-up when in flight', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const first = Promise.withResolvers<string>();
  const second = Promise.withResolvers<string>();
  const values: string[] = [];
  let reads = 0;

  const coalescer = createWatchCoalescer({
    read: async () => (++reads === 1 ? first.promise : second.promise),
    onValue: (v) => values.push(v),
    onError: (e) => assert.fail(`unexpected error: ${String(e)}`),
  });

  coalescer.schedule();
  t.mock.timers.tick(20);
  assert.equal(reads, 0);

  // Explicit refresh starts immediately and cancels the scheduled debounce timer.
  coalescer.refresh();
  assert.equal(reads, 1);
  t.mock.timers.tick(1000);
  assert.equal(reads, 1, 'cancelled debounce timer does not start a second read');

  // Schedule then explicit refresh while in flight -> follow-up starts immediately on settle.
  coalescer.schedule();
  coalescer.refresh();
  first.resolve('r1');
  await setImmediate();
  assert.deepEqual(values, ['r1']);
  assert.equal(reads, 2, 'immediate follow-up runs without waiting for debounce');

  second.resolve('r2');
  await setImmediate();
  assert.deepEqual(values, ['r1', 'r2']);
  assert.equal(reads, 2);
});

test('cancel discards late resolutions, late rejections, and queued follow-up work', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const pendingOk = Promise.withResolvers<string>();
  const pendingErr = Promise.withResolvers<string>();
  const values: string[] = [];
  const errors: unknown[] = [];
  let reads = 0;

  const coalescer = createWatchCoalescer({
    read: async () => (++reads === 1 ? pendingOk.promise : pendingErr.promise),
    onValue: (v) => values.push(v),
    onError: (e) => errors.push(e),
  });

  coalescer.refresh();
  coalescer.schedule();
  coalescer.cancel();
  pendingOk.resolve('stale');
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.deepEqual(values, []);
  assert.equal(reads, 1, 'queued follow-up was cancelled');

  coalescer.refresh();
  coalescer.cancel();
  pendingErr.reject(new Error('stale error'));
  await setImmediate();
  assert.deepEqual(errors, [], 'late rejection from cancelled session is ignored');
});

test('an error during read still reports onError and runs a queued follow-up read', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const first = Promise.withResolvers<string>();
  const values: string[] = [];
  const errors: string[] = [];
  let reads = 0;

  const coalescer = createWatchCoalescer({
    read: async () => (++reads === 1 ? first.promise : 'recovered'),
    onValue: (v) => values.push(v),
    onError: (e) => errors.push(String(e)),
  });

  coalescer.refresh();
  coalescer.schedule();
  first.reject(new Error('transient'));
  await setImmediate();
  assert.deepEqual(errors, ['Error: transient']);
  assert.equal(reads, 1);

  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(reads, 2);
  assert.deepEqual(values, ['recovered']);
});

test('calling cancel inside onValue prevents any queued follow-up from firing', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const first = Promise.withResolvers<string>();
  let reads = 0;

  const coalescer = createWatchCoalescer({
    read: async () => (++reads === 1 ? first.promise : 'should-not-run'),
    onValue: () => coalescer.cancel(),
    onError: (e) => assert.fail(`unexpected error: ${String(e)}`),
  });

  coalescer.refresh();
  coalescer.refresh();
  first.resolve('done');
  await setImmediate();
  t.mock.timers.tick(1000);
  await setImmediate();
  assert.equal(reads, 1);
});

test('ReviewPanel, VerificationPanel and gitTreeView share the watch coalescing policy (ticket 140)', () => {
  const review = readFileSync(new URL('./ReviewPanel.tsx', import.meta.url), 'utf8');
  const verification = readFileSync(new URL('./VerificationPanel.tsx', import.meta.url), 'utf8');
  const gitTree = readFileSync(new URL('./gitTreeView.ts', import.meta.url), 'utf8');

  assert.match(review, /createWatchCoalescer<BatchReview\[]>/);
  assert.match(verification, /createWatchCoalescer<VerificationView \| null>/);
  assert.match(verification, /createWatchCoalescer<TaskResults>/);
  assert.match(gitTree, /WATCH_COALESCE_MS/);
});
