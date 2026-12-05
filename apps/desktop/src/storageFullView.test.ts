import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { StorageFullSnapshot, StorageFullState } from '@durio/protocol';
import {
  acceptStorageFullSnapshot,
  describeStorageFull,
  followStorageFull,
  formatStorageBytes,
} from './storageFullView.ts';

const SAMPLE_STATE: StorageFullState = {
  generation: 2,
  source: 'preflight',
  detail: '应用数据区与外部备份卷可用空间低于 256.0 MiB',
  triggeredAt: 1_796_040_000_000,
  volumes: [
    {
      volumeId: 'vol-app',
      mountPoint: '/System/Volumes/Data',
      path: '/Users/alice/Library/Application Support/dev.durio.desktop',
      role: 'appData',
      availableBytes: 64 * 1024 * 1024,
      requiredFreeBytes: 256 * 1024 * 1024,
    },
    {
      volumeId: 'vol-backup',
      mountPoint: '/Volumes/BackupDisk',
      path: '/Volumes/BackupDisk/durio-backups',
      role: 'externalBackup',
      availableBytes: 12 * 1024 * 1024,
      requiredFreeBytes: 256 * 1024 * 1024,
    },
  ],
};

test('describeStorageFull projects readable Chinese aria-label, multi-volume facts, and no-auto-replay guidance', () => {
  const view = describeStorageFull(SAMPLE_STATE);

  assert.equal(view.ariaLabel, view.title);
  assert.match(view.ariaLabel, /磁盘空间不足/);
  assert.match(view.summary, /停止在途执行与撤销授权仍可继续/);
  assert.match(view.summary, /不会自动重放/);
  assert.equal(view.sourceLabel, '多卷空间预检');
  assert.equal(view.volumes.length, 2);
  assert.equal(view.volumes[0]!.roleLabel, '应用数据区卷');
  assert.equal(view.volumes[0]!.mountPoint, '/System/Volumes/Data');
  assert.match(view.volumes[0]!.spaceText, /64\.0 MiB.*256\.0 MiB/);
  assert.equal(view.volumes[1]!.roleLabel, '外部备份目标卷');
  assert.equal(view.volumes[1]!.mountPoint, '/Volumes/BackupDisk');
  assert.match(view.volumes[1]!.spaceText, /12\.0 MiB.*256\.0 MiB/);
});

test('describeStorageFull maps sqliteFull and enospc sources distinctly', () => {
  assert.match(describeStorageFull({ ...SAMPLE_STATE, source: 'sqliteFull' }).sourceLabel, /SQLITE_FULL/);
  assert.match(describeStorageFull({ ...SAMPLE_STATE, source: 'enospc' }).sourceLabel, /ENOSPC/);
  assert.equal(formatStorageBytes(0), '0 B');
  assert.equal(formatStorageBytes(512), '512 B');
  assert.equal(formatStorageBytes(2 * 1024 * 1024 * 1024), '2.0 GiB');
});

test('followStorageFull merges initial snapshot and live events strictly by monotonic generation', async () => {
  let emit: ((snapshot: StorageFullSnapshot) => void) | undefined;
  let resolveInitial: ((snapshot: StorageFullSnapshot) => void) | undefined;
  const received: StorageFullSnapshot[] = [];

  const stop = followStorageFull(
    {
      subscribe: async (onEvent) => {
        emit = onEvent;
        return () => {};
      },
      snapshot: () =>
        new Promise((resolve) => {
          resolveInitial = resolve;
        }),
    },
    (snapshot) => received.push(snapshot),
  );

  await Promise.resolve();
  // Live recheck clear at generation 3 arrives before stale initial snapshot at generation 2.
  emit?.({ generation: 3, state: null });
  resolveInitial?.({ generation: 2, state: SAMPLE_STATE });
  await Promise.resolve();
  await Promise.resolve();

  assert.deepEqual(received, [{ generation: 3, state: null }]);

  // Stale lower-generation event is ignored, newer generation is accepted.
  emit?.({ generation: 2, state: SAMPLE_STATE });
  emit?.({ generation: 4, state: { ...SAMPLE_STATE, generation: 4, source: 'enospc' } });
  assert.equal(received.length, 2);
  const latest: StorageFullSnapshot | undefined = received[1];
  assert.equal(latest?.generation, 4);
  assert.equal(latest?.state?.source, 'enospc');

  assert.equal(acceptStorageFullSnapshot(4, { generation: 4, state: null }).accepted, false);
  assert.equal(acceptStorageFullSnapshot(4, { generation: 5, state: null }).accepted, true);
  stop();
});

test('followStorageFull forwards subscribe and snapshot rejections to onError instead of silently swallowing them', async () => {
  const errors: unknown[] = [];
  const stop = followStorageFull(
    {
      subscribe: async () => {
        throw new Error('subscribe boom');
      },
      snapshot: async () => {
        throw new Error('snapshot boom');
      },
    },
    () => {},
    (err) => errors.push(err),
  );
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(errors.length, 2);
  assert.match(String(errors[0]), /subscribe boom/);
  assert.match(String(errors[1]), /snapshot boom/);
  stop();
});
