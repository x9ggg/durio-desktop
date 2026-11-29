import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GatewayFrame } from '@durio/protocol';
import { runStream } from '../src/runEvents.ts';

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
