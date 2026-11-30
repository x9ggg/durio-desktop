import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { FullBackupInspection, SnapshotRestoreOptions } from '@durio/protocol';
import {
  confirmFreshStoreReset,
  confirmStartupSnapshotRestore,
  describeFreshStoreCreated,
  describeStartupBackupInspection,
  hasAnyRecoveryOption,
  initialStartupRecoveryState,
  isStartupRecoveryBusy,
  reduceStartupRecovery,
  visibleRecoveryCards,
} from './startupRecoveryView.ts';

const VALID_INSPECTION: FullBackupInspection = {
  directory: '/Users/alice/Backups/durio-backup-20261130-120000-019a1b2c',
  valid: true,
  refusal: null,
  formatVersion: 1,
  appVersion: '0.1.0',
  schemaVersion: 55,
  supportedSchema: 55,
  createdAt: 1_796_040_000_000,
  coreDbBytes: 65_536,
  blobCount: 2,
  blobBytes: 4096,
  projectCount: 1,
  workspaceCount: 1,
  runCount: 3,
  missingBlobs: [],
  credentials: [],
  excluded: [],
};

const SNAPSHOT_OPTIONS: SnapshotRestoreOptions = {
  dataArea: '/data',
  supported: 55,
  snapshots: [
    {
      name: 'core-v54-019a.db',
      path: '/data/backups/core-v54-019a.db',
      savedAt: 1_796_000_000_000,
      schema: { kind: 'version', version: 54 },
      refusal: null,
    },
  ],
};

test('visibleRecoveryCards and hasAnyRecoveryOption reflect host capability flags strictly', () => {
  assert.deepEqual(
    visibleRecoveryCards({
      dataArea: '/data',
      fullBackupRestore: true,
      snapshotRestore: true,
      freshStoreReset: true,
    }),
    ['fullBackup', 'snapshot', 'freshStore'],
  );
  assert.deepEqual(
    visibleRecoveryCards({
      dataArea: '/data',
      fullBackupRestore: true,
      snapshotRestore: true,
      freshStoreReset: false,
    }),
    ['fullBackup', 'snapshot'],
  );
  assert.deepEqual(
    visibleRecoveryCards({
      dataArea: '/data',
      fullBackupRestore: true,
      snapshotRestore: false,
      freshStoreReset: false,
    }),
    ['fullBackup'],
  );
  assert.equal(
    hasAnyRecoveryOption({ fullBackupRestore: false, snapshotRestore: false, freshStoreReset: false }),
    false,
  );
  assert.equal(hasAnyRecoveryOption({ fullBackupRestore: true, snapshotRestore: false, freshStoreReset: false }), true);
});

test('confirmFreshStoreReset clearly names the -corrupt sideline path, unavailable history, and untouched disk/Keychain/data dirs', () => {
  const confirm = confirmFreshStoreReset('/Users/alice/Library/Application Support/app.durio.desktop');
  const text = confirm.lines.join('\n');

  assert.match(confirm.title, /新建空库（历史不可用）/);
  assert.ok(
    text.includes('/Users/alice/Library/Application Support/app.durio.desktop/replaced/core-<时间戳>-corrupt/'),
    text,
  );
  assert.match(text, /绝不删除/);
  assert.match(text, /历史不可用范围/);
  assert.match(text, /项目登记.*Turn／Run.*Trace/);
  assert.match(text, /磁盘上的全部项目与工作目录文件/);
  assert.match(text, /登录钥匙串中的凭证/);
  assert.match(text, /blobs\/、backups\/、ledger\//);
  assert.match(text, /自动重启/);
});

test('corrupt startup mode names replaced/core-<时间戳>-corrupt/ in both full-backup and snapshot confirmations', () => {
  const backupView = describeStartupBackupInspection(VALID_INSPECTION, true);
  assert.ok(
    backupView.confirmLines.some((line) => line.includes('replaced/core-<时间戳>-corrupt/')),
    backupView.confirmLines.join('\n'),
  );

  const nonCorruptBackup = describeStartupBackupInspection(VALID_INSPECTION, false);
  assert.ok(
    nonCorruptBackup.confirmLines.some((line) => line.includes('replaced/core-<时间戳>/')),
    nonCorruptBackup.confirmLines.join('\n'),
  );

  const snapConfirm = confirmStartupSnapshotRestore(SNAPSHOT_OPTIONS, 'core-v54-019a.db', true);
  assert.ok(snapConfirm);
  const snapText = snapConfirm.lines.join('\n');
  assert.ok(snapText.includes('/data/replaced/core-<时间戳>-corrupt/'), snapText);
  assert.match(snapText, /撤销与清除账本/);
});

test('describeFreshStoreCreated reports both sidelined path and absent core.db honestly', () => {
  const withPath = describeFreshStoreCreated({ replaced: '/data/replaced/core-1796040000000-corrupt' });
  assert.equal(withPath.tone, 'active');
  assert.ok(withPath.detail.includes('/data/replaced/core-1796040000000-corrupt'));

  const withoutPath = describeFreshStoreCreated({ replaced: null });
  assert.equal(withoutPath.tone, 'active');
  assert.match(withoutPath.detail, /未发现残留核心库文件/);
});

test('reduceStartupRecovery enforces cross-card mutual exclusion, dialog exclusivity, and post-recovery lock', () => {
  let state = initialStartupRecoveryState();
  assert.equal(isStartupRecoveryBusy(state), false);

  // Opening fresh-store confirm closes any other open dialog; choosing snapshot closes fresh-store confirm.
  state = reduceStartupRecovery(state, { type: 'openFreshStoreConfirm' });
  assert.equal(state.confirmingFreshStore, true);
  state = reduceStartupRecovery(state, { type: 'chooseSnapshot', name: 'core-v54-019a.db' });
  assert.equal(state.confirmingFreshStore, false);
  assert.equal(state.chosenSnapshot, 'core-v54-019a.db');

  // Inspecting backup blocks competing actions while in flight.
  state = reduceStartupRecovery(state, { type: 'beginInspectBackup' });
  assert.equal(isStartupRecoveryBusy(state), true);
  assert.equal(state.chosenSnapshot, undefined);
  assert.equal(reduceStartupRecovery(state, { type: 'openFreshStoreConfirm' }), state);
  assert.equal(reduceStartupRecovery(state, { type: 'chooseSnapshot', name: 'core-v54-019a.db' }), state);

  state = reduceStartupRecovery(state, { type: 'finishInspectBackup', inspection: VALID_INSPECTION });
  assert.equal(isStartupRecoveryBusy(state), false);
  assert.equal(state.backupInspection?.valid, true);

  // Restoring backup blocks snapshot and fresh-store operations, and locks permanently once recovered.
  state = reduceStartupRecovery(state, { type: 'beginRestoreBackup' });
  assert.equal(isStartupRecoveryBusy(state), true);
  assert.equal(reduceStartupRecovery(state, { type: 'openFreshStoreConfirm' }), state);
  assert.equal(reduceStartupRecovery(state, { type: 'closeBackupInspection' }), state);

  state = reduceStartupRecovery(state, {
    type: 'finishRestoreBackup',
    outcome: {
      outcome: 'restored',
      backup: VALID_INSPECTION.directory,
      replaced: '/data/replaced/core-123-corrupt',
      restoredBlobs: 1,
      keptBlobs: 1,
      missingBlobs: [],
      credentials: [],
    },
  });
  assert.equal(state.recovered, true);
  assert.equal(isStartupRecoveryBusy(state), true);
  assert.equal(reduceStartupRecovery(state, { type: 'beginInspectBackup' }), state);
  assert.equal(reduceStartupRecovery(state, { type: 'chooseSnapshot', name: 'core-v54-019a.db' }), state);
  assert.equal(reduceStartupRecovery(state, { type: 'openFreshStoreConfirm' }), state);
});

test('reduceStartupRecovery handles fresh-store reset transition and failure recovery', () => {
  let state = initialStartupRecoveryState();

  // Cannot start fresh store without opening confirmation dialog first.
  assert.equal(reduceStartupRecovery(state, { type: 'beginFreshStore' }), state);

  state = reduceStartupRecovery(state, { type: 'openFreshStoreConfirm' });
  state = reduceStartupRecovery(state, { type: 'beginFreshStore' });
  assert.equal(state.creatingFreshStore, true);
  assert.equal(isStartupRecoveryBusy(state), true);

  state = reduceStartupRecovery(state, { type: 'failFreshStore', error: 'permission denied' });
  assert.equal(state.creatingFreshStore, false);
  assert.equal(state.recovered, false);
  assert.equal(state.freshStoreNotice?.tone, 'err');
  assert.match(state.freshStoreNotice?.detail ?? '', /permission denied/);

  state = reduceStartupRecovery(state, { type: 'beginFreshStore' });
  state = reduceStartupRecovery(state, {
    type: 'finishFreshStore',
    created: { replaced: '/data/replaced/core-999-corrupt' },
  });
  assert.equal(state.recovered, true);
  assert.equal(state.confirmingFreshStore, false);
  assert.match(state.freshStoreNotice?.detail ?? '', /core-999-corrupt/);
});

test('reduceStartupRecovery surfaces missing or corrupt blobs from restore outcome honestly', () => {
  const missingBlobs = [{ id: 'a'.repeat(64), reason: '内容缺失' }];
  let state = initialStartupRecoveryState();
  state = reduceStartupRecovery(state, { type: 'beginInspectBackup' });
  state = reduceStartupRecovery(state, { type: 'finishInspectBackup', inspection: VALID_INSPECTION });
  state = reduceStartupRecovery(state, { type: 'beginRestoreBackup' });
  state = reduceStartupRecovery(state, {
    type: 'finishRestoreBackup',
    outcome: {
      outcome: 'restored',
      backup: VALID_INSPECTION.directory,
      replaced: '/data/replaced/core-777-corrupt',
      restoredBlobs: 1,
      keptBlobs: 0,
      missingBlobs,
      credentials: [],
    },
  });

  assert.equal(state.recovered, true);
  assert.notEqual(state.backupNotice?.label, '完整备份恢复已完成');
  assert.match(state.backupNotice?.label ?? '', /缺失或损坏/);
  assert.deepEqual(state.backupMissingBlobs, missingBlobs);
  assert.match(state.backupMissingWarning ?? '', /1 份/);
});
