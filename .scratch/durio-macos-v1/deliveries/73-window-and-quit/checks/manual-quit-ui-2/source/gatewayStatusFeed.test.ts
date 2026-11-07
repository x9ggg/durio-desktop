import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GatewayStatus, GatewayStatusUpdate } from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';

const starting: GatewayStatus = { state: 'starting' };
const connected: GatewayStatus = {
  state: 'connected',
  gatewayInstanceId: 'i-1',
  pid: 1,
  protocolVersion: 1,
  nodeVersion: 'v26.13.0',
  capabilities: { agentProviders: [] },
};
const flush = () => new Promise((resolve) => setImmediate(resolve));

/** 可控的宿主：手动决定订阅何时注册、快照何时返回，状态变化只推给已注册的订阅。 */
function fakeHost() {
  let current: GatewayStatusUpdate = { revision: 0, status: starting };
  let listener: ((u: GatewayStatusUpdate) => void) | undefined;
  const pendingRegistrations: (() => void)[] = [];
  const pendingSnapshots: (() => void)[] = [];
  let unsubscribed = 0;
  return {
    bridge: {
      subscribe: (onEvent: (u: GatewayStatusUpdate) => void) =>
        new Promise<() => void>((resolve) =>
          pendingRegistrations.push(() => {
            listener = onEvent;
            resolve(() => {
              listener = undefined;
              unsubscribed++;
            });
          }),
        ),
      snapshot: () =>
        new Promise<GatewayStatusUpdate>((resolve) => {
          const captured = current;
          pendingSnapshots.push(() => resolve(captured));
        }),
    },
    publish(status: GatewayStatus) {
      current = { revision: current.revision + 1, status };
      listener?.(current);
    },
    registerSubscription: () => pendingRegistrations.shift()!(),
    answerSnapshot: () => pendingSnapshots.shift()!(),
    get unsubscribed() {
      return unsubscribed;
    },
  };
}

function follow(host: ReturnType<typeof fakeHost>) {
  const seen: GatewayStatus[] = [];
  const errors: unknown[] = [];
  const stop = followGatewayStatus(
    host.bridge,
    (u) => seen.push(u.status),
    (e) => errors.push(e),
  );
  return { seen, errors, stop, latest: () => seen.at(-1) };
}

test('a change before the subscription is registered still reaches the UI', async () => {
  const host = fakeHost();
  const ui = follow(host);

  host.publish(connected); // 订阅尚未注册：事件送不到
  host.registerSubscription();
  await flush();
  host.answerSnapshot();
  await flush();

  assert.deepEqual(ui.latest(), connected);
});

test('a snapshot that answers late never rolls back a newer event', async () => {
  const host = fakeHost();
  const ui = follow(host);
  host.registerSubscription();
  await flush(); // 快照此刻取到 starting，但尚未返回

  host.publish(connected);
  host.answerSnapshot();
  await flush();

  assert.deepEqual(ui.latest(), connected);
  assert.deepEqual(ui.seen, [connected]);
});

test('stopping before registration completes unsubscribes and delivers nothing more', async () => {
  const host = fakeHost();
  const ui = follow(host);

  ui.stop();
  host.registerSubscription();
  await flush();
  host.publish(connected);
  await flush();

  assert.deepEqual(ui.seen, []);
  assert.equal(host.unsubscribed, 1);
});

test('a failed status query is reported instead of leaving the panel silent', async () => {
  const host = fakeHost();
  host.bridge.snapshot = () => Promise.reject(new Error('ipc down'));
  const ui = follow(host);

  host.registerSubscription();
  await flush();
  await flush();

  assert.equal(String(ui.errors[0]), 'Error: ipc down');
});
