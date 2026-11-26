import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { SnapshotRestoreOptions, StartupReport, StoreStartup } from '@durio/protocol';
import { confirmSnapshotRestore, viewSnapshotChoices } from './snapshotRestoreView.ts';
import { viewStartup } from './startupView.ts';

const report = (store: StoreStartup): StartupReport => ({
  dataArea: '/data',
  previousExit: { kind: 'clean' },
  store,
  isolation: null,
  gateway: null,
  toolchain: null,
});

const savedAt = new Date(2026, 10, 20, 9, 5, 7).getTime();
const options: SnapshotRestoreOptions = {
  dataArea: '/data',
  supported: 44,
  snapshots: [
    {
      name: 'core-v45-b.db',
      path: '/data/backups/core-v45-b.db',
      savedAt: savedAt + 60_000,
      schema: { kind: 'version', version: 45 },
    },
    {
      name: 'core-v3-c.db',
      path: '/data/backups/core-v3-c.db',
      savedAt: savedAt + 30_000,
      schema: { kind: 'unreadable', detail: '不是 SQLite 数据库文件' },
    },
    { name: 'core-v6-a.db', path: '/data/backups/core-v6-a.db', savedAt, schema: { kind: 'version', version: 6 } },
    {
      name: 'core-v44-d.db',
      path: '/data/backups/core-v44-d.db',
      savedAt: savedAt - 10_000,
      schema: { kind: 'version', version: 44 },
    },
  ],
};

test('only the newer-schema and migration-failed pages offer snapshot restore', () => {
  const pages: [StoreStartup, boolean][] = [
    [{ state: 'newerSchema', integrity: 'notRun', found: 45, supported: 44 }, true],
    [
      {
        state: 'migrationFailed',
        integrity: 'notRun',
        from: 6,
        to: 44,
        failedVersion: 7,
        detail: 'x',
        snapshot: null,
      },
      true,
    ],
    [{ state: 'snapshotFailed', integrity: 'notRun', from: 6, to: 44, detail: 'x' }, false],
    [{ state: 'damaged', findings: ['x'] }, false],
    [{ state: 'unreadable', detail: 'x' }, false],
    [{ state: 'ready', integrity: 'notRun', schema: { kind: 'current', version: 44 } }, false],
  ];

  for (const [store, offered] of pages) assert.equal(viewStartup(report(store)).snapshotRestore, offered, store.state);
});

test('each snapshot shows its time and version; one this build cannot open is not selectable and says why', () => {
  const view = viewSnapshotChoices(options);

  assert.deepEqual(
    view.choices.map(({ name, label, selectable }) => [name, label, selectable]),
    [
      ['core-v45-b.db', '2026-11-20 09:06:07 · v45', false],
      ['core-v3-c.db', '2026-11-20 09:05:37 · 版本未知', false],
      ['core-v6-a.db', '2026-11-20 09:05:07 · v6', true],
      ['core-v44-d.db', '2026-11-20 09:04:57 · v44', true],
    ],
  );
  assert.equal(view.choices[0]?.reason, 'v45 高于本构建支持的 v44，不能恢复');
  assert.equal(view.choices[1]?.reason, '无法读取版本（不是 SQLite 数据库文件），不能恢复');
  assert.equal(view.choices[2]?.reason, undefined);
  assert.equal(view.empty, undefined);
  assert.match(viewSnapshotChoices({ ...options, snapshots: [] }).empty ?? '', /\/data\/backups\/ 里没有迁移前快照/);
});

test('the confirmation names the snapshot time, the later records left out and where the replaced store is kept', () => {
  const confirm = confirmSnapshotRestore(options, 'core-v6-a.db');

  assert.ok(confirm);
  const text = confirm.lines.join('\n');
  for (const fact of [
    '2026-11-20 09:05:07',
    'v6',
    '这之后的记录不在恢复后的库里',
    '/data/replaced/',
    'WAL 与共享内存文件',
    '不删除',
  ]) {
    assert.ok(text.includes(fact), `${fact} in ${text}`);
  }
  assert.equal(confirmSnapshotRestore(options, 'core-v45-b.db'), undefined, 'a refused snapshot has no confirmation');
});

test('票 116: the confirmation says the saved approval rules will be disabled after the restore', () => {
  const text = confirmSnapshotRestore(options, 'core-v6-a.db')?.lines.join('\n') ?? '';

  for (const fact of ['保存的审批规则会停用', '逐条重新启用']) {
    assert.ok(text.includes(fact), `${fact} in ${text}`);
  }
});
