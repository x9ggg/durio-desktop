import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  BatchReview,
  ObjectVersion,
  RestoreChanges,
  RestoreItem,
  RestoreOutcome,
  RestoreRecord,
} from '@durio/protocol';
import {
  NO_RESTORE,
  restoreAll,
  restoreFile,
  restoreHistory,
  restoreNotice,
  restoreNoticeOn,
  restoreNoticeUnplaced,
} from './restoreView.ts';

/** 结果所属的恢复请求；测试只关心结果文字时用它。 */
const REQUESTED: RestoreChanges = { batchId: 'b1', scope: 'batch', paths: [], onConflict: 'holdBatch' };

const file = (sha: string): ObjectVersion => ({ kind: 'file', sha256: sha.padEnd(64, '0'), size: 3 });
const V1 = file('aaaa1111');
const V2 = file('bbbb2222');
const V3 = file('cccc3333');

const item = (path: string, outcome: RestoreItem['outcome']): RestoreItem => ({
  path,
  change: { kind: 'modified' },
  target: V1,
  before: { state: 'read', version: V2 },
  outcome,
});

const record = (over: Partial<RestoreRecord>): RestoreRecord => ({
  id: 'x1',
  batchId: 'b1',
  scope: 'batch',
  onConflict: 'holdBatch',
  basisCheckpoint: 'cp-result',
  requestedAt: Date.UTC(2026, 10, 4, 8, 0, 0),
  endedAt: Date.UTC(2026, 10, 4, 8, 0, 1),
  settledAt: null,
  state: 'restored',
  items: [],
  ...over,
});

const done = (restore: RestoreRecord): RestoreOutcome => ({ outcome: 'done', restore });

const batch = (over: Partial<BatchReview> = {}): BatchReview => ({
  batchId: 'b1',
  runId: 'r1',
  workspaceId: 'ws-1',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  relocationReadOnly: false,
  relocationReadOnlyReason: null,
  seq: 1,
  state: 'released',
  openedAt: 1_000,
  baselineId: 'cp-base',
  rootPath: '/ws',
  result: { checkpointId: 'cp-result', capturedAt: 2_000 },
  files: [
    {
      path: 'a.txt',
      change: { kind: 'modified' },
      baseline: V1,
      result: V2,
      current: { state: 'read', version: V2 },
      currentObjectIdentity: 'object-a',
      sources: [],
      review: { state: 'pending', superseded: null },
    },
  ],
  restores: [],
  checkpointClearedAt: null,
  ...over,
});

test('rejecting asks the host to restore with the whole batch held on any conflict by default', () => {
  assert.deepEqual(restoreFile(batch(), 'a.txt'), {
    batchId: 'b1',
    scope: 'file',
    paths: ['a.txt'],
    onConflict: 'holdBatch',
  });
  assert.deepEqual(restoreAll(batch()), { batchId: 'b1', scope: 'batch', paths: [], onConflict: 'holdBatch' });
  assert.equal(restoreAll(batch({ result: null })), undefined, 'nothing to restore before the writer settles');
  assert.equal(restoreFile(batch({ result: null }), 'a.txt'), undefined);
  assert.equal(restoreAll(batch({ files: [] })), undefined);
});

test('changes Outside Agent Reach cannot be rejected and a mixed source is a conflict', () => {
  const outside = batch();
  outside.files[0]!.sources = ['includesYourEdits', 'outsideAgentReach'];
  assert.equal(restoreFile(outside, 'a.txt'), undefined, 'not one of the Agent changes');
  assert.equal(restoreAll(outside), undefined, 'no Agent change to restore');
  const notice = restoreNotice(
    done(
      record({
        state: 'held',
        items: [item('a.txt', { outcome: 'conflict', conflict: { kind: 'mixedSource' } })],
      }),
    ),
    REQUESTED,
  );
  assert.match(notice.items[0]!, /^a\.txt · 冲突：批次期间也有你的保存或文件操作/);
});

test('a held restore says nothing was written and offers only the clean items or a manual merge', () => {
  const notice = restoreNotice(
    done(
      record({
        state: 'held',
        items: [
          item('a.txt', { outcome: 'untouched', detail: '同批有冲突，整批暂缓' }),
          item('b.txt', {
            outcome: 'conflict',
            conflict: { kind: 'changedSince', now: { state: 'read', version: V3 } },
          }),
        ],
      }),
    ),
    REQUESTED,
  );
  assert.equal(notice.tone, 'err');
  assert.match(notice.text, /整批暂缓/);
  assert.match(notice.text, /没有写入任何文件/);
  assert.deepEqual(notice.items, [
    'a.txt · 未动：同批有冲突，整批暂缓',
    `b.txt · 冲突：批次结果之后又有改动（现在：文件 · ${V3.kind === 'file' ? V3.sha256.slice(0, 12) : ''} · 3\u00a0字节）`,
  ]);
  assert.deepEqual(notice.cleanOnly, { batchId: 'b1', scope: 'batch', paths: [], onConflict: 'cleanOnly' });
  assert.deepEqual(notice.merge, ['b.txt']);
});

test('a held restore with nothing clean offers no partial restore', () => {
  const notice = restoreNotice(
    done(
      record({
        scope: 'file',
        state: 'held',
        items: [item('a.txt', { outcome: 'conflict', conflict: { kind: 'materialMissing', detail: 'Blob 不在' } })],
      }),
    ),
    REQUESTED,
  );
  assert.equal(notice.cleanOnly, undefined);
  assert.deepEqual(notice.items, ['a.txt · 冲突：恢复材料缺失：Blob 不在']);
  assert.deepEqual(notice.merge, ['a.txt']);
});

test('a partial restore never reads as a whole-batch restore and lists every real outcome', () => {
  const notice = restoreNotice(
    done(
      record({
        onConflict: 'cleanOnly',
        state: 'partial',
        items: [
          item('a.txt', { outcome: 'restored', replaced: false }),
          item('b.txt', { outcome: 'failed', detail: '磁盘仍是恢复前的版本：Permission denied' }),
          item('c.txt', { outcome: 'unknown', detail: '写入中失败' }),
          item('d.txt', {
            outcome: 'conflict',
            conflict: { kind: 'occupied', path: 'old.txt', now: { state: 'read', version: V3 } },
          }),
          item('e.txt', { outcome: 'conflict', conflict: { kind: 'parentMissing', path: 'gone' } }),
          item('f.txt', { outcome: 'conflict', conflict: { kind: 'notWritable', path: 'locked' } }),
          item('g', { outcome: 'conflict', conflict: { kind: 'directoryNotEmpty' } }),
          item('h.txt', {
            outcome: 'conflict',
            conflict: { kind: 'unconfirmed', reason: { kind: 'secretContent' } },
          }),
          item('i.txt', null),
        ],
      }),
    ),
    REQUESTED,
  );
  assert.equal(notice.tone, 'err');
  assert.match(notice.text, /部分恢复/);
  assert.match(notice.text, /1 \/ 9/);
  assert.doesNotMatch(notice.text, /全部/);
  assert.deepEqual(notice.items.slice(0, 3), [
    'a.txt · 已恢复',
    'b.txt · 失败：磁盘仍是恢复前的版本：Permission denied',
    'c.txt · 未知：写入中失败',
  ]);
  assert.match(notice.items[3]!, /^d\.txt · 冲突：old\.txt 已被后来的对象占用/);
  assert.equal(notice.items[4], 'e.txt · 冲突：上级目录 gone 不存在');
  assert.equal(notice.items[5], 'f.txt · 冲突：目录 locked 不可写');
  assert.equal(notice.items[6], 'g · 冲突：新建的目录里还有不在本次恢复中的内容');
  assert.match(notice.items[7]!, /^h\.txt · 冲突：结果未确认：/);
  assert.equal(notice.items[8], 'i.txt · 未记下结局（效果未知）');
  assert.equal(notice.cleanOnly, undefined, 'already a partial restore');
});

test('a complete restore says what now needs review again', () => {
  const notice = restoreNotice(
    done(record({ items: [item('a.txt', { outcome: 'restored', replaced: false })] })),
    REQUESTED,
  );
  assert.equal(notice.tone, 'ok');
  assert.match(notice.text, /已恢复全部 1 项/);
  assert.match(notice.text, /重新审阅/);
  assert.match(notice.text, /验证/);
});

test('an object replaced after the batch is named as replaced, never as a failed read', () => {
  const notice = restoreNotice(
    done(
      record({
        state: 'held',
        items: [
          item('a.txt', { outcome: 'restored', replaced: true }),
          item('link', { outcome: 'conflict', conflict: { kind: 'replaced' } }),
        ],
      }),
    ),
    REQUESTED,
  );
  assert.deepEqual(notice.items, [
    'a.txt · 已恢复（该路径上的对象在批次之后被替换过，内容仍是批次结果）',
    'link · 冲突：该路径上的对象在批次之后被替换过，不是批次写出的那个对象',
  ]);
  assert.doesNotMatch(notice.items.join('\n'), /读取失败/);
});

test('a restore lists the changes it kept Outside Agent Reach without counting them as restored', () => {
  const kept = record({
    items: [
      item('a.txt', { outcome: 'restored', replaced: false }),
      item('b.txt', { outcome: 'outsideAgentReach' }),
      item('x.txt', { outcome: 'outsideAgentReach' }),
    ],
  });
  const notice = restoreNotice(done(kept), REQUESTED);
  assert.equal(notice.tone, 'ok');
  assert.match(notice.text, /已恢复全部 1 项/);
  assert.match(notice.text, /2 项不在 Agent 写入范围内，保留原样/);
  assert.deepEqual(notice.items, [
    'a.txt · 已恢复',
    'b.txt · 保留：不在 Agent 写入范围（批次期间观察到的改动，未恢复）',
    'x.txt · 保留：不在 Agent 写入范围（批次期间观察到的改动，未恢复）',
  ]);
  const held = restoreNotice(
    done(
      record({
        state: 'held',
        items: [
          item('a.txt', { outcome: 'conflict', conflict: { kind: 'mixedSource' } }),
          item('b.txt', { outcome: 'outsideAgentReach' }),
        ],
      }),
    ),
    REQUESTED,
  );
  assert.equal(held.cleanOnly, undefined, 'a kept change is not a clean item to restore');
  assert.deepEqual(restoreHistory(batch({ restores: [kept] })), [
    ['恢复 · 2026-11-04T08:00:00.000Z', '已全部恢复 · 1 / 1 项已恢复 · 保留 2 项（不在 Agent 写入范围）'],
  ]);
});

test('nothing restored and an interrupted restore are reported as such', () => {
  const nothing = restoreNotice(
    done(
      record({
        onConflict: 'cleanOnly',
        state: 'nothingRestored',
        items: [item('a.txt', { outcome: 'untouched', detail: 'x' })],
      }),
    ),
    REQUESTED,
  );
  assert.equal(nothing.tone, 'err');
  assert.match(nothing.text, /没有任何一项恢复/);
  const cut = restoreNotice(
    done(record({ state: 'interrupted', endedAt: null, items: [item('a.txt', null)] })),
    REQUESTED,
  );
  assert.match(cut.text, /中断/);
});

test('评审修复 D-1: a settled interrupted restore says the unrecorded items are unknown, when it was settled, and to review again', () => {
  const settled = record({
    state: 'interrupted',
    endedAt: null,
    settledAt: Date.UTC(2026, 10, 5, 9, 0, 0),
    items: [item('a.txt', null)],
  });
  assert.deepEqual(restoreHistory(batch({ restores: [settled] })), [
    [
      '恢复 · 2026-11-04T08:00:00.000Z',
      '恢复中断，未记下结局的项效果未知，请重新审阅 · 了结于 2026-11-05T09:00:00.000Z · 0 / 1 项已恢复',
    ],
  ]);
});

test('a refused restore says why nothing started', () => {
  const texts = (
    [
      { kind: 'unknownBatch' },
      { kind: 'notSettled' },
      { kind: 'writerActive' },
      { kind: 'stopPending', runId: 'r9' },
      { kind: 'notInBatch', path: 'z.txt' },
      { kind: 'invalidRequest' },
    ] as const
  ).map((reason) => restoreNotice({ outcome: 'refused', reason }, REQUESTED).text);
  assert.deepEqual(texts, [
    '批次不存在或不可审阅，没有开始恢复',
    '写入者尚未收束，没有开始恢复',
    '另一个写入者正持有这个 Workspace 的写入归属，没有开始恢复；稍后再试',
    'Run r9 的命令进程收束尚未确认（停止未决），没有开始恢复',
    'z.txt 不是本批次的改动',
    '恢复请求无效',
  ]);
});

test('the batch card keeps each restore as history with its real result', () => {
  const lines = restoreHistory(
    batch({
      restores: [
        record({ state: 'held', items: [item('a.txt', { outcome: 'untouched', detail: 'x' })] }),
        record({
          id: 'x2',
          onConflict: 'cleanOnly',
          state: 'partial',
          items: [
            item('a.txt', { outcome: 'restored', replaced: false }),
            item('b.txt', { outcome: 'conflict', conflict: { kind: 'directoryNotEmpty' } }),
          ],
        }),
      ],
    }),
  );
  assert.deepEqual(lines, [
    ['恢复 · 2026-11-04T08:00:00.000Z', '整批暂缓（有冲突，未写入） · 0 / 1 项已恢复'],
    ['恢复 · 2026-11-04T08:00:00.000Z', '部分恢复 · 1 / 2 项已恢复'],
  ]);
});

test('a restore result shows only on the batch it belongs to', () => {
  const b1 = batch();
  const b2 = batch({ batchId: 'b2' });
  const restored = restoreNotice(
    done(record({ items: [item('a.txt', { outcome: 'restored', replaced: false })] })),
    restoreAll(b1)!,
  );
  assert.match(restoreNoticeOn(restored, b1).text, /已恢复全部 1 项/);
  assert.equal(restoreNoticeOn(restored, b2), NO_RESTORE, 'another batch never shows it');
  const refused = restoreNotice({ outcome: 'refused', reason: { kind: 'notSettled' } }, restoreAll(b2)!);
  assert.equal(
    restoreNoticeOn(refused, b2).text,
    '写入者尚未收束，没有开始恢复',
    'a refusal shows on the batch asked for',
  );
  assert.equal(restoreNoticeOn(refused, b1), NO_RESTORE);
});

test('a restore result whose batch is no longer listed still shows above the list', () => {
  const b1 = batch();
  const gone = restoreNotice(
    { outcome: 'refused', reason: { kind: 'unknownBatch' } },
    restoreAll(batch({ batchId: 'gone' }))!,
  );
  assert.equal(restoreNoticeUnplaced(gone, [b1]).text, '批次不存在或不可审阅，没有开始恢复');
  const here = restoreNotice({ outcome: 'refused', reason: { kind: 'notSettled' } }, restoreAll(b1)!);
  assert.equal(restoreNoticeUnplaced(here, [b1]), NO_RESTORE, 'a listed batch keeps it on its card only');
  assert.equal(restoreNoticeUnplaced(NO_RESTORE, [b1]), NO_RESTORE);
  const otherSession = restoreNotice(
    done(record({ batchId: 'b0', items: [item('a.txt', { outcome: 'restored', replaced: false })] })),
    { ...REQUESTED, batchId: 'b0' },
  );
  assert.equal(restoreNoticeUnplaced(otherSession, [b1]), NO_RESTORE, 'another batch’s result is not shown here');
});

test('票 127: a batch whose checkpoint was cleared offers no restore and says why if asked', () => {
  const cleared = batch({ checkpointClearedAt: 3 });
  assert.equal(restoreAll(cleared), undefined);
  assert.equal(restoreFile(cleared, 'a.txt'), undefined);
  const refused = restoreNotice(
    { outcome: 'refused', reason: { kind: 'checkpointCleared' } },
    { batchId: 'b1', scope: 'batch', paths: [], onConflict: 'holdBatch' },
  );
  assert.match(refused.text, /检查点已按保留规则清理/);
});

test('评审修复 变异补测: an interrupted restore not yet settled still reads as interrupted, without a settle time', () => {
  const open = record({ state: 'interrupted', endedAt: null, settledAt: null, items: [item('a.txt', null)] });
  const text = restoreHistory(batch({ restores: [open] }))[0]?.[1] ?? '';
  assert.match(text, /^中断（没有记下结束/);
  assert.doesNotMatch(text, /了结于/);
});

test('票 147: removed Workspace and Q3 broken relocation batches disable restore and surface honest refusal reasons', () => {
  const removed = batch({ workspaceRemoved: true });
  assert.equal(restoreAll(removed), undefined);
  assert.equal(restoreFile(removed, 'a.txt'), undefined);
  assert.match(
    restoreNotice({ outcome: 'refused', reason: { kind: 'workspaceRemoved' } }, REQUESTED).text,
    /Workspace 已移除/,
  );

  const q3Reason = 'Workspace 目录对象身份已断开，此旧批次仅支持只读审阅，不能回写恢复。';
  const broken = batch({ relocationReadOnly: true, relocationReadOnlyReason: q3Reason });
  assert.equal(restoreAll(broken), undefined);
  assert.equal(restoreFile(broken, 'a.txt'), undefined);
  assert.equal(
    restoreNotice({ outcome: 'refused', reason: { kind: 'relocationIdentityBroken', reason: q3Reason } }, REQUESTED)
      .text,
    q3Reason,
  );
});
