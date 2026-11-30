import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  CoreStoreCorruption,
  FullBackupCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
} from '@durio/protocol';
import {
  describeBackupInspection,
  describeCreatedBackup,
  describeIntegrityReport,
  describeRestoreOutcome,
  describeStoreCorruption,
  followStoreCorruption,
  initialDataManagementState,
  isDataManagementBusy,
  reduceDataManagement,
} from './dataManagementView.ts';

const SAMPLE_CREATED: FullBackupCreated = {
  directory: '/Users/alice/Backups/durio-backup-20261130-120000-019a1b2c',
  createdAt: 1_796_040_000_000,
  schemaVersion: 54,
  coreDbBytes: 65_536,
  coreDbSha256: 'a'.repeat(64),
  blobCount: 4,
  blobBytes: 20_480,
  totalBytes: 86_528,
  missingBlobs: [],
  excluded: ['登录钥匙串凭证（仅保留设置中的命名引用）', 'providers.noindex/（Provider 私有状态，可丢弃）'],
};

const VALID_INSPECTION: FullBackupInspection = {
  directory: '/Users/alice/Backups/durio-backup-20261130-120000-019a1b2c',
  valid: true,
  refusal: null,
  formatVersion: 1,
  appVersion: '0.1.0',
  schemaVersion: 54,
  supportedSchema: 54,
  createdAt: 1_796_040_000_000,
  coreDbBytes: 65_536,
  blobCount: 4,
  blobBytes: 20_480,
  projectCount: 2,
  workspaceCount: 3,
  runCount: 7,
  missingBlobs: [],
  credentials: [
    {
      credentialName: 'opendesign',
      label: 'OpenDesign',
      serviceState: 'enabled',
      problem: null,
    },
  ],
  excluded: ['登录钥匙串凭证（仅保留设置中的命名引用）'],
};

test('describeCreatedBackup reports verified backup stats cleanly when no blobs are missing', () => {
  const view = describeCreatedBackup(SAMPLE_CREATED);

  assert.equal(view.tone, 'ok');
  assert.equal(view.label, '完整备份已创建');
  assert.equal(view.missingWarning, undefined);
  assert.equal(view.missingBlobs.length, 0);
  assert.ok(view.summary.includes(SAMPLE_CREATED.directory));
  assert.ok(view.summary.includes('4 份引用对象'));
  assert.equal(view.facts.find(([k]) => k === 'Schema 版本')?.[1], 'v54');
  assert.equal(view.facts.find(([k]) => k === '引用对象（Blob）')?.[1], '4 份，共 20.0 KiB');
});

test('describeCreatedBackup honestly discloses missing or corrupt blobs with warning tone', () => {
  const withGaps: FullBackupCreated = {
    ...SAMPLE_CREATED,
    missingBlobs: [
      { id: 'b'.repeat(64), reason: '内容缺失' },
      { id: 'c'.repeat(64), reason: '内容损坏：内容与标识不符' },
    ],
  };

  const view = describeCreatedBackup(withGaps);

  assert.equal(view.tone, 'active');
  assert.match(view.label, /缺失或损坏/);
  assert.match(view.summary, /2 份.*未写入坏字节/);
  assert.match(view.missingWarning ?? '', /2 份/);
  assert.equal(view.missingBlobs.length, 2);
});

test('describeBackupInspection allows confirmation for valid backup and surfaces missing Keychain credentials honestly', () => {
  const missingCredInspection: FullBackupInspection = {
    ...VALID_INSPECTION,
    missingBlobs: [{ id: 'd'.repeat(64), reason: '内容缺失' }],
    credentials: [
      {
        credentialName: 'opendesign',
        label: 'OpenDesign',
        serviceState: 'enabled',
        problem: { kind: 'missing' },
      },
      {
        credentialName: 'locked-key',
        label: 'LockedSvc',
        serviceState: 'disabled',
        problem: { kind: 'denied', code: -128 },
      },
    ],
  };

  const view = describeBackupInspection(missingCredInspection);

  assert.equal(view.valid, true);
  assert.equal(view.canConfirm, true);
  assert.equal(view.tone, 'active');
  assert.equal(view.missingCredentials.length, 2);
  assert.match(view.missingCredentials[0]!.statusText, /缺少命名凭证「opendesign」/);
  assert.match(view.missingCredentials[1]!.statusText, /OSStatus -128/);
  assert.equal(view.facts.find(([k]) => k === '包含记录')?.[1], '2 个项目 · 3 个工作目录 · 7 条 Run');
  assert.ok(view.confirmLines.some((line) => line.includes('replaced/core-<时间戳>/')));
  assert.ok(view.confirmLines.some((line) => line.includes('撤销与清除账本')));
  assert.ok(view.confirmLines.some((line) => line.includes('1 份对象在本机缺失或损坏')));
});

test('describeBackupInspection refuses invalid or newer-schema backups and disables confirmation', () => {
  const newerSchema: FullBackupInspection = {
    ...VALID_INSPECTION,
    valid: false,
    refusal: '备份核心库版本为 v99，高于本构建支持的 v54，拒绝降级恢复',
    schemaVersion: 99,
    supportedSchema: 54,
  };

  const view = describeBackupInspection(newerSchema);

  assert.equal(view.valid, false);
  assert.equal(view.canConfirm, false);
  assert.equal(view.tone, 'err');
  assert.match(view.summary, /v99.*v54.*拒绝降级/);
  assert.equal(view.confirmLines.length, 0);
});

test('describeRestoreOutcome lists every global Q6 blocker without leaking internal UUIDs', () => {
  const refused: FullBackupRestoreOutcome = {
    outcome: 'refused',
    reason: {
      kind: 'activeExecutions',
      blockers: [
        {
          kind: 'run',
          id: 'run-secret-uuid-1',
          workspaceId: 'ws-uuid-1',
          workspaceRoot: '/Users/alice/code/alpha',
          label: '修复登录逻辑',
          detail: '执行进行中，请先等待或停止该执行',
        },
        {
          kind: 'terminal',
          id: 'term-uuid-2',
          workspaceId: 'ws-uuid-2',
          workspaceRoot: '/Users/alice/code/beta',
          label: '终端：pnpm dev',
          detail: '终端仍在运行，请先停止该终端',
        },
      ],
    },
  };

  const projected = describeRestoreOutcome(refused);

  assert.equal(projected.ok, false);
  assert.equal(projected.tone, 'err');
  assert.match(projected.detail, /2 项活跃执行资源.*零改动/);
  assert.equal(projected.blockers.length, 2);
  assert.match(projected.blockers[0]!.summaryLine, /\[进行中的 Run\] 修复登录逻辑（alpha）/);
  assert.match(projected.blockers[1]!.summaryLine, /\[运行中的终端\] 终端：pnpm dev（beta）/);
  for (const b of projected.blockers) {
    assert.ok(!b.summaryLine.includes('run-secret-uuid-1'));
    assert.ok(!b.summaryLine.includes('ws-uuid-1'));
  }
});

test('describeRestoreOutcome formats restored outcome with replaced path and blob counts', () => {
  const restored: FullBackupRestoreOutcome = {
    outcome: 'restored',
    backup: VALID_INSPECTION.directory,
    replaced: '/Users/alice/Library/Application Support/app.durio.desktop/replaced/core-1796040009000',
    restoredBlobs: 3,
    keptBlobs: 1,
    missingBlobs: [],
    credentials: [
      {
        credentialName: 'opendesign',
        label: 'OpenDesign',
        serviceState: 'enabled',
        problem: { kind: 'missing' },
      },
    ],
  };

  const projected = describeRestoreOutcome(restored);

  assert.equal(projected.ok, true);
  assert.equal(projected.label, '完整备份恢复已完成');
  assert.equal(projected.blockers.length, 0);
  assert.equal(projected.missingBlobs.length, 0);
  assert.equal(projected.missingWarning, undefined);
  assert.match(projected.detail, /replaced\/core-1796040009000/);
  assert.match(projected.detail, /补齐／修复 3 份对象，保留 1 份完好对象/);
  assert.match(projected.detail, /缺失的钥匙串凭证/);
  assert.match(projected.detail, /正在重新启动/);
});

test('describeRestoreOutcome honestly surfaces missing or corrupt blobs instead of claiming complete restore', () => {
  const missingBlobs = [
    { id: 'e'.repeat(64), reason: '内容缺失' },
    { id: 'f'.repeat(64), reason: '内容损坏：内容与标识不符' },
  ];
  const restoredWithGaps: FullBackupRestoreOutcome = {
    outcome: 'restored',
    backup: VALID_INSPECTION.directory,
    replaced: '/Users/alice/Library/Application Support/app.durio.desktop/replaced/core-1796040010000',
    restoredBlobs: 2,
    keptBlobs: 1,
    missingBlobs,
    credentials: [],
  };

  const projected = describeRestoreOutcome(restoredWithGaps);

  assert.equal(projected.ok, true);
  assert.equal(projected.tone, 'active');
  assert.notEqual(projected.label, '完整备份恢复已完成');
  assert.match(projected.label, /缺失或损坏/);
  assert.match(projected.detail, /2 份引用对象缺失或损坏/);
  assert.match(projected.missingWarning ?? '', /2 份/);
  assert.deepEqual(projected.missingBlobs, missingBlobs);

  let state = initialDataManagementState();
  state = reduceDataManagement(state, { type: 'beginInspect' });
  state = reduceDataManagement(state, { type: 'finishInspect', inspection: VALID_INSPECTION });
  state = reduceDataManagement(state, { type: 'beginRestore' });
  state = reduceDataManagement(state, { type: 'finishRestore', outcome: restoredWithGaps });
  assert.equal(state.restored, true);
  assert.match(state.restoreNotice?.label ?? '', /缺失或损坏/);
  assert.deepEqual(state.restoreMissingBlobs, missingBlobs);
  assert.match(state.restoreMissingWarning ?? '', /2 份/);
});

test('reduceDataManagement handles create, cancel, inspect, Q6 refusal, and restore transitions cleanly', () => {
  let state = initialDataManagementState();

  // Create canceled
  state = reduceDataManagement(state, { type: 'beginCreate' });
  assert.equal(state.creatingBackup, true);
  state = reduceDataManagement(state, { type: 'cancelCreate' });
  assert.equal(state.creatingBackup, false);
  assert.equal(state.backupNotice?.label, '未创建备份');

  // Create succeeded
  state = reduceDataManagement(state, { type: 'beginCreate' });
  state = reduceDataManagement(state, { type: 'finishCreate', created: SAMPLE_CREATED });
  assert.equal(state.createdBackup?.directory, SAMPLE_CREATED.directory);
  assert.equal(state.backupNotice?.tone, 'ok');

  // Inspect invalid -> beginRestore is a no-op
  state = reduceDataManagement(state, { type: 'beginInspect' });
  state = reduceDataManagement(state, {
    type: 'finishInspect',
    inspection: { ...VALID_INSPECTION, valid: false, refusal: '核心库校验和不符' },
  });
  assert.equal(state.inspection?.valid, false);
  state = reduceDataManagement(state, { type: 'beginRestore' });
  assert.equal(state.restoringBackup, false, 'invalid inspection must never start restore');

  // Inspect valid -> Q6 refusal keeps inspection dialog open and lists blockers
  state = reduceDataManagement(state, { type: 'beginInspect' });
  state = reduceDataManagement(state, { type: 'finishInspect', inspection: VALID_INSPECTION });
  state = reduceDataManagement(state, { type: 'beginRestore' });
  assert.equal(state.restoringBackup, true);
  state = reduceDataManagement(state, {
    type: 'finishRestore',
    outcome: {
      outcome: 'refused',
      reason: {
        kind: 'activeExecutions',
        blockers: [
          {
            kind: 'pausedRun',
            id: 'r1',
            workspaceId: 'w1',
            workspaceRoot: '/Users/alice/repo',
            label: '重构备份模块',
            detail: '执行已暂停',
          },
        ],
      },
    },
  });
  assert.equal(state.restoringBackup, false);
  assert.equal(state.restored, false);
  assert.equal(state.restoreBlockers.length, 1);
  assert.ok(state.inspection, 'dialog remains open so user can retry after stopping blockers');

  // Retry succeeds -> clears dialog and marks restored
  state = reduceDataManagement(state, { type: 'beginRestore' });
  state = reduceDataManagement(state, {
    type: 'finishRestore',
    outcome: {
      outcome: 'restored',
      backup: VALID_INSPECTION.directory,
      replaced: '/data/replaced/core-123',
      restoredBlobs: 2,
      keptBlobs: 2,
      missingBlobs: [],
      credentials: [],
    },
  });
  assert.equal(state.restoringBackup, false);
  assert.equal(state.restored, true);
  assert.equal(state.inspection, undefined);
  assert.equal(state.restoreBlockers.length, 0);
  assert.match(state.restoreNotice?.detail ?? '', /\/data\/replaced\/core-123/);
});

test('isDataManagementBusy and reduceDataManagement enforce mutual exclusion across create, inspect, and restore', () => {
  let state = initialDataManagementState();
  assert.equal(isDataManagementBusy(state), false);

  // Open a valid inspection dialog first, then start creating a backup.
  state = reduceDataManagement(state, { type: 'beginInspect' });
  assert.equal(isDataManagementBusy(state), true);
  assert.equal(
    reduceDataManagement(state, { type: 'beginCreate' }).creatingBackup,
    false,
    'beginCreate must be ignored while inspectingBackup is true',
  );
  state = reduceDataManagement(state, { type: 'finishInspect', inspection: VALID_INSPECTION });
  assert.equal(isDataManagementBusy(state), false);

  // While creatingBackup is true, beginRestore, beginInspect, and closeInspection must all be ignored.
  state = reduceDataManagement(state, { type: 'beginCreate' });
  assert.equal(isDataManagementBusy(state), true);
  const afterRestoreAttempt = reduceDataManagement(state, { type: 'beginRestore' });
  assert.equal(afterRestoreAttempt.restoringBackup, false, 'beginRestore must be ignored while creatingBackup is true');
  assert.equal(afterRestoreAttempt, state);
  assert.equal(
    reduceDataManagement(state, { type: 'beginInspect' }).inspectingBackup,
    false,
    'beginInspect must be ignored while creatingBackup is true',
  );
  assert.equal(
    reduceDataManagement(state, { type: 'closeInspection' }).inspection,
    VALID_INSPECTION,
    'closeInspection must be ignored while creatingBackup is true',
  );

  // Finish create, run restore to completion, and confirm all operations stay locked once restored is true.
  state = reduceDataManagement(state, { type: 'finishCreate', created: SAMPLE_CREATED });
  assert.equal(isDataManagementBusy(state), false);
  state = reduceDataManagement(state, { type: 'beginRestore' });
  state = reduceDataManagement(state, {
    type: 'finishRestore',
    outcome: {
      outcome: 'restored',
      backup: VALID_INSPECTION.directory,
      replaced: '/data/replaced/core-456',
      restoredBlobs: 1,
      keptBlobs: 0,
      missingBlobs: [],
      credentials: [],
    },
  });
  assert.equal(isDataManagementBusy(state), true);
  assert.equal(reduceDataManagement(state, { type: 'beginCreate' }), state);
  assert.equal(reduceDataManagement(state, { type: 'beginInspect' }), state);
  assert.equal(reduceDataManagement(state, { type: 'beginRestore' }), state);
  assert.equal(reduceDataManagement(state, { type: 'beginCheckIntegrity' }), state);
});

test('票 152: describeIntegrityReport, describeStoreCorruption, and integrity check mutual exclusion', () => {
  const okView = describeIntegrityReport({ ok: true, findings: [], checkedAt: 1_796_040_000_000 });
  assert.equal(okView.ok, true);
  assert.equal(okView.tone, 'ok');
  assert.match(okView.label, /核对通过/);
  assert.equal(okView.findings.length, 0);

  const badView = describeIntegrityReport({
    ok: false,
    findings: ['Tree 3 page 21: btreeInitPage() returns error code 11'],
    checkedAt: 1_796_040_005_000,
  });
  assert.equal(badView.ok, false);
  assert.equal(badView.tone, 'err');
  assert.match(badView.label, /损坏.*停写/);
  assert.match(badView.detail, /重启并进入恢复页面/);
  assert.deepEqual(badView.findings, ['Tree 3 page 21: btreeInitPage() returns error code 11']);

  const manualBanner = describeStoreCorruption({
    source: 'manualCheck',
    findings: ['file is not a database'],
    detectedAt: 1_796_040_010_000,
  });
  assert.equal(manualBanner.sourceLabel, '手动完整性核对');
  assert.match(manualBanner.summary, /corrupt:<pid>/);
  assert.match(manualBanner.summary, /绝不自动重建/);

  const runtimeBanner = describeStoreCorruption({
    source: 'runtime',
    findings: ['database disk image is malformed'],
    detectedAt: 1_796_040_010_000,
  });
  assert.equal(runtimeBanner.sourceLabel, '运行中核心库操作');

  // Mutual exclusion: while checkingIntegrity is true, backup/restore cannot start.
  let state = initialDataManagementState();
  state = reduceDataManagement(state, { type: 'beginCheckIntegrity' });
  assert.equal(state.checkingIntegrity, true);
  assert.equal(isDataManagementBusy(state), true);
  assert.equal(reduceDataManagement(state, { type: 'beginCreate' }), state);
  assert.equal(reduceDataManagement(state, { type: 'beginInspect' }), state);
  state = reduceDataManagement(state, {
    type: 'finishCheckIntegrity',
    report: { ok: true, findings: [], checkedAt: 1_796_040_000_000 },
  });
  assert.equal(state.checkingIntegrity, false);
  assert.equal(state.integrityNotice?.tone, 'ok');
});

test('票 152: followStoreCorruption subscribes before snapshot, delivers first corruption once, and unsubscribes cleanly', async () => {
  let listener: ((c: CoreStoreCorruption) => void) | undefined;
  let unlistened = false;
  let resolveSnapshot!: (value: CoreStoreCorruption | null) => void;
  const snapshotPromise = new Promise<CoreStoreCorruption | null>((res) => {
    resolveSnapshot = res;
  });
  const received: CoreStoreCorruption[] = [];

  const stop = followStoreCorruption(
    {
      subscribe: async (onEvent) => {
        listener = onEvent;
        return () => {
          unlistened = true;
        };
      },
      snapshot: () => snapshotPromise,
    },
    (c) => received.push(c),
  );

  await Promise.resolve();
  const liveEvent: CoreStoreCorruption = {
    source: 'runtime',
    findings: ['database disk image is malformed'],
    detectedAt: 100,
  };
  listener?.(liveEvent);
  resolveSnapshot(liveEvent);
  await snapshotPromise;
  await Promise.resolve();

  assert.deepEqual(received, [liveEvent]);
  stop();
  assert.equal(unlistened, true);
});
