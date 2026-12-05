import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GatewayFrame } from '@durio/protocol';
import { ACK_LIMITS, createSleepAwareClock, runStream } from '../src/runEvents.ts';

function stream(limits = { events: 1000, ms: 5000 }) {
  const sent: GatewayFrame[] = [];
  let lags = 0;
  let clock = 0;
  const events = runStream(
    'run-1',
    (frame) => sent.push(frame),
    () => lags++,
    limits,
    () => clock,
  );
  return { sent, events, lags: () => lags, advance: (ms: number) => (clock += ms) };
}

test('each run numbers its events from 1 in the order they are sent', () => {
  const sent: GatewayFrame[] = [];
  const one = runStream(
    'run-1',
    (f) => sent.push(f),
    () => {},
  );
  const two = runStream(
    'run-2',
    (f) => sent.push(f),
    () => {},
  );
  one.emit({ type: 'started' });
  two.emit({ type: 'started' });
  one.emit({ type: 'output', delta: 'a' });
  one.emit({ type: 'toolExecCancelled', callId: 'c' });

  assert.deepEqual(sent, [
    { type: 'runEvent', runId: 'run-1', seq: 1, event: { type: 'started' } },
    { type: 'runEvent', runId: 'run-2', seq: 1, event: { type: 'started' } },
    { type: 'runEvent', runId: 'run-1', seq: 2, event: { type: 'output', delta: 'a' } },
    { type: 'runEvent', runId: 'run-1', seq: 3, event: { type: 'toolExecCancelled', callId: 'c' } },
  ]);
});

test('too many unacknowledged events make the stream lag and the run is told to stop', () => {
  const s = stream({ events: 2, ms: 5000 });
  s.events.emit({ type: 'started' });
  s.events.emit({ type: 'output', delta: 'a' });
  assert.equal(s.events.lagging(), false, 'two unacknowledged events are within the limit');
  s.events.acked(1);
  s.events.emit({ type: 'output', delta: 'b' });
  assert.equal(s.events.lagging(), false, 'an acknowledged event no longer counts');

  s.events.acked(3);
  s.events.emit({ type: 'output', delta: 'c' });
  s.events.emit({ type: 'output', delta: 'd' });
  assert.equal(s.lags(), 0);
  s.events.emit({ type: 'output', delta: 'e' });
  assert.equal(s.lags(), 1, 'sending past the limit tells the run to stop');
  s.events.emit({ type: 'output', delta: 'f' });
  assert.equal(s.events.lagging(), true);
  assert.equal(s.lags(), 1, 'subsequent deltas and checks while already lagging do not spam onLag');
  s.events.acked(7);
  assert.equal(s.events.lagging(), false, 'a cumulative acknowledgement clears everything up to it');
  s.events.emit({ type: 'output', delta: 'g' });
  s.events.emit({ type: 'output', delta: 'h' });
  s.events.emit({ type: 'output', delta: 'i' });
  assert.equal(s.lags(), 2, 'entering lag again after catching up notifies onLag once more');
});

test('write backpressure marks the stream lagging once until writes flush or acks catch up', () => {
  let writable = false;
  let lags = 0;
  const events = runStream(
    'run-1',
    () => writable,
    () => lags++,
    { events: 1000, ms: 5000 },
  );
  events.emit({ type: 'output', delta: 'a' });
  assert.equal(events.lagging(), true);
  assert.equal(lags, 1, 'backpressure triggers onLag once');
  events.emit({ type: 'output', delta: 'b' });
  assert.equal(lags, 1, 'continued backpressure does not spam onLag');
  events.acked(2);
  assert.equal(events.lagging(), false, 'catching up past the backpressured seq clears lag');

  events.emit({ type: 'output', delta: 'c' });
  assert.equal(events.lagging(), true);
  assert.equal(lags, 2, 'a new backpressure episode notifies onLag again');
  writable = true;
  events.emit({ type: 'output', delta: 'd' });
  assert.equal(events.lagging(), false, 'a subsequent flushed write clears backpressure');
});

test('an unacknowledged event older than the limit makes the stream lag', () => {
  const s = stream({ events: 1000, ms: 5000 });
  s.events.emit({ type: 'started' });
  s.advance(5000);
  assert.equal(s.events.lagging(), false, 'exactly at the limit is still on time');
  s.advance(1);
  assert.equal(s.events.lagging(), true);
  assert.equal(s.lags(), 1);

  const acknowledged = stream({ events: 1000, ms: 5000 });
  acknowledged.events.emit({ type: 'started' });
  acknowledged.events.acked(1);
  acknowledged.advance(60_000);
  assert.equal(acknowledged.events.lagging(), false, 'only unacknowledged events age');
});

test('default runStream clock is monotonic and ignores Date.now wall-clock jumps across sleep', () => {
  const realDateNow = Date.now;
  let fakeWallMs = 1_700_000_000_000;
  Date.now = () => fakeWallMs;
  try {
    let lags = 0;
    const events = runStream(
      'run-monotonic',
      () => true,
      () => lags++,
      { events: 1000, ms: 5000 },
    );
    events.emit({ type: 'started' });
    // Simulate a 60s wall-clock jump (NTP/sleep) without monotonic time advancing past 5s.
    fakeWallMs += 60_000;
    assert.equal(events.lagging(), false, 'wall-clock jump must not trigger 5s ACK timeout');
    assert.equal(lags, 0);
  } finally {
    Date.now = realDateNow;
  }
});

test('sleep-aware clock freezes 5s ACK timer while sleeping >5s while keeping real awake lag, >1000 count, and write backpressure independently enforced', () => {
  let monoMs = 1_000;
  const clock = createSleepAwareClock(() => monoMs);
  let lags = 0;
  let writable = true;
  const events = runStream(
    'run-sleep',
    () => writable,
    () => lags++,
    ACK_LIMITS,
    clock.now,
  );

  // Emit an unacked event, stay awake 2s, then sleep 60s (>> 5s), then wake and stay awake 2.5s (total awake 4.5s <= 5s).
  assert.equal(events.highWater(), 0);
  assert.equal(events.emit({ type: 'started' }), 1);
  assert.equal(events.highWater(), 1);
  monoMs += 2_000;
  clock.onSleep();
  assert.equal(clock.isSleeping(), true);
  // Idempotent duplicate onSleep must not shift sleepStartedAt.
  monoMs += 30_000;
  clock.onSleep();
  monoMs += 30_000;
  assert.equal(events.lagging(), false, 'sleeping >5s must not trigger false ACK timeout');
  assert.equal(lags, 0);

  // Wake up: elapsed awake time resumes from 2_000ms (not 62_000ms).
  clock.onWake();
  assert.equal(clock.isSleeping(), false);
  // Idempotent duplicate onWake is a no-op.
  clock.onWake();
  monoMs += 2_500;
  assert.equal(events.lagging(), false, '4.5s total awake time is still within 5s ACK limit');
  assert.equal(lags, 0);

  // Real non-sleep lag past 5s total awake time MUST trigger lag.
  monoMs += 600;
  assert.equal(events.lagging(), true, '5.1s awake lag must still abort run');
  assert.equal(lags, 1);

  // Ack clears lag; now prove count > 1000 triggers even WHILE sleeping!
  events.acked(1);
  assert.equal(events.lagging(), false);
  clock.onSleep();
  for (let i = 0; i < ACK_LIMITS.events; i++) {
    events.emit({ type: 'output', delta: 'x' });
  }
  assert.equal(events.lagging(), false, 'exactly 1000 unacked events stays within count bound');
  assert.equal(lags, 1);
  events.emit({ type: 'output', delta: 'overflow' });
  assert.equal(events.lagging(), true, 'unacked > 1000 MUST trigger lag even while sleeping');
  assert.equal(lags, 2);
  assert.equal(events.highWater(), 1 + ACK_LIMITS.events + 1);

  // Catch up ACKs while sleeping, then prove write backpressure STILL triggers while sleeping!
  events.acked(events.highWater());
  assert.equal(events.lagging(), false);
  writable = false;
  events.emit({ type: 'output', delta: 'bp' });
  assert.equal(events.lagging(), true, 'write backpressure MUST trigger lag even while sleeping');
  assert.equal(lags, 3);
});
