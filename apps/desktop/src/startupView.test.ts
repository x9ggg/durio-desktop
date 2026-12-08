import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { PreMigrationSnapshot, StartupReport, StoreStartup } from '@durio/protocol';
import { exportNotice, flattenStartupSteps, viewStartup, viewStartupProgress, type StepState } from './startupView.ts';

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
  snapshotRestore: false,
  fullBackupRestore: false,
  freshStoreReset: false,
  ledgerReplay: null,
  isolation: null,
  gateway: null,
  toolchain: null,
});
const states = (r: StartupReport): [string, StepState][] =>
  (viewStartup(r).steps.find((step) => step.label === '数据目录与迁移')?.children ?? []).map((s) => [s.label, s.state]);
const detail = (r: StartupReport, label: string) =>
  viewStartup(r)
    .steps.flatMap((step) => [step, ...(step.children ?? [])])
    .find((s) => s.label === label)?.detail ?? '';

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

test('failed startup checks show a degraded workbench and the three actual causes in order', () => {
  const degraded = {
    ...report({ state: 'ready', integrity: 'notRun', schema: { kind: 'current', version: 7 } }),
    isolation: { state: 'failed', detail: 'Seatbelt blocked the Workspace canary' },
    gateway: { state: 'failed', attempts: 4, failure: { kind: 'handshakeTimeout', seconds: 5 } },
    toolchain: { state: 'unavailable', detail: 'registered Node is missing' },
  } as const;

  const view = viewStartup(degraded);
  assert.equal(view.blocked, false, 'history and editing remain available');
  assert.match(view.title, /降级模式/);
  assert.deepEqual(
    view.steps.map(({ label, state }) => [label, state]),
    [
      ['单实例', 'done'],
      ['数据目录与迁移', 'done'],
      ['隔离自检', 'failed'],
      ['Gateway', 'failed'],
      ['工具链核对', 'failed'],
    ],
  );
  assert.match(detail(degraded, '隔离自检'), /Workspace canary/);
  assert.match(detail(degraded, 'Gateway'), /4 次.*5 秒/);
  assert.match(detail(degraded, '工具链核对'), /registered Node is missing/);
});

test('startup distinguishes a toolchain awaiting registration from a registered tool that disappeared', () => {
  const started: StartupReport = {
    ...report({ state: 'ready', integrity: 'notRun', schema: { kind: 'created', version: 7 } }),
    isolation: { state: 'passed' },
    gateway: { state: 'connected', attempts: 2, protocolVersion: 5, nodeVersion: 'v26.13.0' },
    toolchain: {
      state: 'checked',
      view: { tools: [], execution: null, commandLineTools: { state: 'missing', root: '/fixture/CLT' } },
    },
  };
  assert.equal(viewStartup(started).degraded, false);
  assert.match(detail(started, 'Gateway'), /2 次.*协议 v5.*Node v26\.13\.0/);
  assert.match(detail(started, '工具链核对'), /发现并确认 Node/);

  if (started.toolchain?.state !== 'checked') throw new Error('expected the checked fixture');
  started.toolchain.view.tools = [
    {
      registered: {
        kind: 'node',
        command: '/fixture/bin/node',
        realPath: '/fixture/bin/node',
        identity: '1:1',
        source: 'homebrew',
        resources: [],
      },
      registeredAt: 1000,
      check: { state: 'problem', problem: { kind: 'missing', detail: 'ENOENT' } },
    },
  ];
  assert.equal(viewStartup(started).degraded, true);
  assert.match(detail(started, '工具链核对'), /\/fixture\/bin\/node.*ENOENT/);
});

test('a diagnostics export the save panel returned without a path says nothing was written and why', () => {
  assert.deepEqual(exportNotice(null), {
    tone: 'active',
    detail:
      '未导出：保存面板已取消或没有返回保存位置，未写出文件。在「前往文件夹」里按 Return 会关闭整个保存面板；请双击候选目录后再存储。',
  });
});

test('a written diagnostics export names where it went', () => {
  assert.deepEqual(exportNotice('/Users/me/durio-diagnostics.jsonl'), {
    tone: 'ok',
    detail: '已导出到 /Users/me/durio-diagnostics.jsonl',
  });
});

test('while migrating, the startup line names the stage and step k of n without a percentage', () => {
  const data = (migration: Parameters<typeof viewStartupProgress>[0]['migration']) =>
    viewStartupProgress({ state: 'running', step: 'data', migration });

  assert.equal(data({ kind: 'snapshot' }), '阶段：保存迁移前快照…');
  assert.equal(data({ kind: 'migrating', step: 3, of: 38 }), '阶段：迁移 · 第 3 步／共 38 步…');
  assert.match(data(null), /核对数据目录与核心库版本/);
  assert.match(viewStartupProgress({ state: 'running', step: 'gateway', migration: null }), /Gateway/);
  for (const line of [data({ kind: 'snapshot' }), data({ kind: 'migrating', step: 1, of: 2 })]) {
    assert.doesNotMatch(line, /%/);
  }
});

test('票 129／151: the first start after a restore says how many revocations and erasures the ledger replayed', () => {
  const ready = report({ state: 'ready', integrity: 'notRun', schema: { kind: 'current', version: 48 } });
  const replayed = { ...ready, ledgerReplay: 2 };
  assert.deepEqual(states(replayed).at(-1), ['撤销与清除账本', 'done']);
  assert.equal(detail(replayed, '撤销与清除账本'), '已按账本重放 2 条撤销与清除');
  assert.equal(
    states(ready).some(([label]) => label === '撤销与清除账本'),
    false,
    'an ordinary start shows no replay',
  );
});

test('票 152: viewStartup forwards recovery capability flags and trusts host-parsed previousExit and Damaged findings', () => {
  const fromCorruptHalt: StartupReport = {
    ...report({
      state: 'damaged',
      findings: [
        '上次运行期间检测到核心库损坏并进入停写保护态（退出标记 corrupt:4242），已阻止直接打开，请选择恢复或新建空库',
      ],
    }),
    previousExit: { kind: 'corruptHalt', marker: 'corrupt:4242' },
    snapshotRestore: true,
    fullBackupRestore: true,
    freshStoreReset: true,
  };
  const view = viewStartup(fromCorruptHalt);
  assert.equal(view.blocked, true);
  assert.equal(view.dataArea, '/data');
  assert.equal(view.snapshotRestore, true);
  assert.equal(view.fullBackupRestore, true);
  assert.equal(view.freshStoreReset, true);
  assert.match(detail(fromCorruptHalt, '上次退出'), /核心库损坏并停写.*corrupt:4242/);
  assert.match(detail(fromCorruptHalt, '完整性核对'), /检测到核心库损坏：上次运行期间检测到核心库损坏/);
  assert.doesNotMatch(
    detail(fromCorruptHalt, '完整性核对'),
    /quick_check 发现问题/,
    'non-quick_check Damaged paths must not be misattributed to quick_check',
  );

  // 空 PID 的异常退出标记（"corrupt:"）由宿主边界拒绝为普通 abnormal，视图绝不再二次解析为损坏停写。
  const malformedCorruptMarker: StartupReport = {
    ...report({ state: 'damaged', findings: ['file is not a database'] }, 'corrupt:'),
    snapshotRestore: true,
    fullBackupRestore: true,
    freshStoreReset: true,
  };
  assert.match(detail(malformedCorruptMarker, '上次退出'), /上次未正常退出（退出标记 corrupt:）/);
  assert.doesNotMatch(detail(malformedCorruptMarker, '上次退出'), /核心库损坏并停写/);
  assert.equal(detail(malformedCorruptMarker, '完整性核对'), '检测到核心库损坏：file is not a database');
  assert.doesNotMatch(detail(malformedCorruptMarker, '完整性核对'), /quick_check 发现问题/);

  const cleanExitDamaged: StartupReport = {
    ...report({ state: 'damaged', findings: ['file is not a database'] }),
    snapshotRestore: true,
    fullBackupRestore: true,
    freshStoreReset: true,
  };
  assert.equal(detail(cleanExitDamaged, '完整性核对'), '检测到核心库损坏：file is not a database');
});

test('票 171: storageUnavailable startup blocks cleanly with retry guidance and never claims core store corruption', () => {
  const diskFull = report(
    {
      state: 'storageUnavailable',
      kind: 'diskFull',
      integrity: 'notRun',
      detail: 'database or disk is full (code 13)',
    },
    '8888',
  );
  const fullView = viewStartup(diskFull);
  assert.equal(fullView.blocked, true);
  assert.equal(fullView.storageRetryable, true);
  assert.equal(fullView.freshStoreReset, false);
  assert.equal(fullView.snapshotRestore, false);
  assert.equal(fullView.fullBackupRestore, false);
  assert.match(fullView.title, /磁盘空间不足/);
  assert.match(fullView.summary, /未被判定为损坏/);
  assert.match(detail(diskFull, '完整性核对'), /非核心库损坏.*code 13/);

  const ioErr = report(
    {
      state: 'storageUnavailable',
      kind: 'ioError',
      integrity: 'passed',
      detail: 'disk I/O error',
    },
    '8889',
  );
  const ioView = viewStartup(ioErr);
  assert.equal(ioView.blocked, true);
  assert.equal(ioView.storageRetryable, true);
  assert.match(ioView.title, /存储不可写或读取失败/);
  assert.match(detail(ioErr, '完整性核对'), /quick_check 通过/);
  assert.match(detail(ioErr, '核心库版本'), /disk I\/O error/);
});

test('flattenStartupSteps flattens nested startup steps preserving order and depth', () => {
  assert.deepEqual(flattenStartupSteps([]), []);

  const rows = flattenStartupSteps([
    { label: '单实例', state: 'done', detail: '已独占' },
    {
      label: '数据目录与迁移',
      state: 'done',
      detail: '/data',
      children: [
        { label: '上次退出', state: 'done', detail: '正常退出' },
        { label: '完整性核对', state: 'skipped', detail: '未执行', children: [] },
      ],
    },
    { label: 'Gateway', state: 'failed', detail: '超时' },
  ]);

  assert.deepEqual(rows, [
    { label: '单实例', state: 'done', detail: '已独占', depth: 0 },
    { label: '数据目录与迁移', state: 'done', detail: '/data', depth: 0 },
    { label: '上次退出', state: 'done', detail: '正常退出', depth: 1 },
    { label: '完整性核对', state: 'skipped', detail: '未执行', depth: 1 },
    { label: 'Gateway', state: 'failed', detail: '超时', depth: 0 },
  ]);
});
