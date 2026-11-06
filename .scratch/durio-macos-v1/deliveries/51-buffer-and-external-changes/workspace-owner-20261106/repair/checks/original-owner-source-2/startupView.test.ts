import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { PreMigrationSnapshot, StartupReport, StoreStartup } from '@durio/protocol';
import { viewStartup, type StepState } from './startupView.ts';

const snapshot: PreMigrationSnapshot = {
  path: '/data/backups/core-v6-0190.db',
  schemaVersion: 6,
  bytes: 4096,
  sha256: 'ab12cd34',
};
const report = (store: StoreStartup, marker?: string): StartupReport => ({
  dataArea: '/data',
  previousExit: marker === undefined ? { kind: 'clean' } : { kind: 'abnormal', marker },
  store,
});
const states = (r: StartupReport): [string, StepState][] => viewStartup(r).steps.map((s) => [s.label, s.state]);
const detail = (r: StartupReport, label: string) => viewStartup(r).steps.find((s) => s.label === label)?.detail ?? '';

test('an upgrade shows where it went and the snapshot that protects the old store', () => {
  const upgraded = report({
    state: 'ready',
    integrity: 'notRun',
    schema: { kind: 'upgraded', from: 6, to: 7, snapshot },
  });

  const view = viewStartup(upgraded);

  assert.equal(view.blocked, false);
  assert.match(view.title, /已升级/);
  assert.match(view.summary, /v6 → v7/);
  assert.deepEqual(states(upgraded), [
    ['上次退出', 'done'],
    ['完整性核对', 'skipped'],
    ['核心库版本', 'done'],
    ['迁移前快照', 'done'],
    ['迁移', 'done'],
    ['Gateway 与执行', 'done'],
  ]);
  const saved = detail(upgraded, '迁移前快照');
  for (const fact of [snapshot.path, '4096', snapshot.sha256, 'v6']) assert.ok(saved.includes(fact), saved);
});

test('a fresh data area and an up-to-date store need no snapshot', () => {
  for (const [schema, why] of [
    [{ kind: 'created', version: 7 }, /新数据区/],
    [{ kind: 'current', version: 7 }, /无需迁移/],
  ] as const) {
    const r = report({ state: 'ready', integrity: 'notRun', schema });
    assert.equal(viewStartup(r).blocked, false);
    assert.equal(states(r)[3]?.[1], 'skipped', schema.kind);
    assert.match(detail(r, '迁移前快照'), why);
  }
});

test('a newer store is refused, nothing after it ran, and the diagnosis says nothing was written', () => {
  const refused = report({ state: 'newerSchema', integrity: 'notRun', found: 8, supported: 7 });

  const view = viewStartup(refused);

  assert.equal(view.blocked, true);
  assert.match(view.title, /启动已阻止/);
  assert.deepEqual(states(refused).slice(2), [
    ['核心库版本', 'failed'],
    ['迁移前快照', 'notReached'],
    ['迁移', 'notReached'],
    ['Gateway 与执行', 'notReached'],
  ]);
  assert.match(detail(refused, '核心库版本'), /v8.*v7.*未写入/);
  assert.match(view.summary, /\/data\/core\.db/);
  assert.match(view.summary, /\/data\/logs\/host\.log/);
});

test('a failed migration says which step failed, that it rolled back, and where the snapshot is', () => {
  const failed = report(
    {
      state: 'migrationFailed',
      integrity: 'passed',
      from: 6,
      to: 8,
      failedVersion: 8,
      detail: 'no such table: missing',
      snapshot,
    },
    '4242',
  );

  const view = viewStartup(failed);

  assert.equal(view.blocked, true);
  assert.deepEqual(states(failed), [
    ['上次退出', 'warn'],
    ['完整性核对', 'done'],
    ['核心库版本', 'done'],
    ['迁移前快照', 'done'],
    ['迁移', 'failed'],
    ['Gateway 与执行', 'notReached'],
  ]);
  assert.match(detail(failed, '上次退出'), /4242/);
  assert.match(detail(failed, '迁移'), /v8.*no such table: missing.*回滚.*v6/);
  assert.ok(detail(failed, '迁移前快照').includes(snapshot.path));
});

test('a snapshot failure stops before migrating', () => {
  const failed = report({ state: 'snapshotFailed', integrity: 'notRun', from: 6, to: 7, detail: 'disk full' });

  assert.deepEqual(states(failed).slice(3), [
    ['迁移前快照', 'failed'],
    ['迁移', 'notReached'],
    ['Gateway 与执行', 'notReached'],
  ]);
  assert.match(detail(failed, '迁移前快照'), /disk full/);
});

test('damage found after an abnormal exit is shown with its findings, and an unreadable store before any check', () => {
  const damaged = report(
    { state: 'damaged', findings: ['Tree 3 page 21: btreeInitPage() returns error code 11'] },
    '77',
  );
  const unreadable = report({ state: 'unreadable', detail: 'file is not a database' });

  assert.deepEqual(states(damaged).slice(1, 3), [
    ['完整性核对', 'failed'],
    ['核心库版本', 'notReached'],
  ]);
  assert.match(detail(damaged, '完整性核对'), /btreeInitPage/);
  assert.match(viewStartup(damaged).summary, /不会自动重建/);
  assert.deepEqual(states(unreadable).slice(1, 3), [
    ['完整性核对', 'notReached'],
    ['核心库版本', 'failed'],
  ]);
  assert.match(detail(unreadable, '核心库版本'), /file is not a database/);
});

test('a version that cannot be read after the check passed keeps the check and fails at the version step', () => {
  // 形状取自真实启动结果：P0 库文件头 user_version 最高位被翻转，异常退出后经宿主入口打开。
  const refused = report(
    {
      state: 'versionUnreadable',
      integrity: 'passed',
      detail: '无法读取或解释核心库版本 /data/core.db：Integer -2147483641 out of range at index 0',
    },
    '13382',
  );

  const view = viewStartup(refused);

  assert.equal(view.blocked, true);
  assert.deepEqual(states(refused), [
    ['上次退出', 'warn'],
    ['完整性核对', 'done'],
    ['核心库版本', 'failed'],
    ['迁移前快照', 'notReached'],
    ['迁移', 'notReached'],
    ['Gateway 与执行', 'notReached'],
  ]);
  assert.match(detail(refused, '完整性核对'), /quick_check 通过/);
  assert.match(detail(refused, '核心库版本'), /-2147483641/);
  assert.match(view.summary, /保持打开前的内容/);
});

test('after an abnormal exit the check is never explained as skipped for a clean exit', () => {
  // 异常退出时只有核心库文件不存在才不核对（新数据区）。
  for (const store of [
    { state: 'ready', integrity: 'notRun', schema: { kind: 'created', version: 7 } },
    { state: 'writeOpenFailed', integrity: 'notRun', from: 0, to: 7, detail: 'unable to open', snapshot: null },
  ] as const satisfies StoreStartup[]) {
    const abnormal = report(store, '77');

    assert.equal(states(abnormal)[1]?.[1], 'skipped', store.state);
    assert.doesNotMatch(detail(abnormal, '完整性核对'), /正常退出/, store.state);
    assert.match(detail(report(store), '完整性核对'), /上次正常退出，未执行/, store.state);
  }
  assert.match(
    detail(
      report({ state: 'ready', integrity: 'notRun', schema: { kind: 'created', version: 7 } }, '77'),
      '完整性核对',
    ),
    /没有.*核心库/,
  );
});

test('a new data area whose first migration fails had nothing to protect', () => {
  const failed = report({
    state: 'migrationFailed',
    integrity: 'notRun',
    from: 0,
    to: 7,
    failedVersion: 3,
    detail: 'disk I/O error',
    snapshot: null,
  });

  assert.deepEqual(states(failed).slice(3, 5), [
    ['迁移前快照', 'skipped'],
    ['迁移', 'failed'],
  ]);
  assert.match(detail(failed, '迁移前快照'), /新数据区/);
});

test('a store that cannot be opened for writing keeps the check and snapshot already done and says what failed', () => {
  const failed = report(
    {
      state: 'writeOpenFailed',
      integrity: 'passed',
      from: 6,
      to: 7,
      detail: '无法以可写方式打开核心库 /data/core.db：attempt to write a readonly database',
      snapshot,
    },
    '4242',
  );

  const view = viewStartup(failed);

  assert.equal(view.blocked, true);
  assert.deepEqual(states(failed), [
    ['上次退出', 'warn'],
    ['完整性核对', 'done'],
    ['核心库版本', 'done'],
    ['迁移前快照', 'done'],
    ['迁移', 'failed'],
    ['Gateway 与执行', 'notReached'],
  ]);
  assert.match(detail(failed, '核心库版本'), /v6.*v7/);
  const saved = detail(failed, '迁移前快照');
  for (const fact of [snapshot.path, '4096', snapshot.sha256, 'v6']) assert.ok(saved.includes(fact), saved);
  assert.match(detail(failed, '迁移'), /可写.*readonly.*没有开始迁移/);
});

test('a current store or a new data area that cannot be opened for writing had no snapshot to make', () => {
  const current = report({
    state: 'writeOpenFailed',
    integrity: 'passed',
    from: 7,
    to: 7,
    detail: 'attempt to write a readonly database',
    snapshot: null,
  });
  const fresh = report({
    state: 'writeOpenFailed',
    integrity: 'notRun',
    from: 0,
    to: 7,
    detail: 'unable to open database file',
    snapshot: null,
  });

  assert.match(detail(current, '核心库版本'), /已是 v7/);
  assert.deepEqual(states(current).slice(3, 5), [
    ['迁移前快照', 'skipped'],
    ['迁移', 'failed'],
  ]);
  assert.match(detail(current, '迁移前快照'), /无需迁移/);
  assert.deepEqual(states(fresh).slice(3, 5), [
    ['迁移前快照', 'skipped'],
    ['迁移', 'failed'],
  ]);
  assert.match(detail(fresh, '迁移前快照'), /新数据区/);
});
