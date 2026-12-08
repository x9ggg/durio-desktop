import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { Acceptance, FileDiff, ObjectVersion, ReviewFile } from '@durio/protocol';
import type { SessionBatch } from './gitChangesView.ts';
import {
  acceptDisabledReason,
  acceptNotice,
  batchCard,
  changeRowIcon,
  compactBatchHeader,
  compactFileTags,
  diffPane,
  emptyLine,
  isMultiWorkspaceReview,
  mergePinnedState,
  noticeAfterDraftChange,
  PREFILLED,
  projectCheckpointTimeline,
  prunePinnedOverrides,
  REVIEW_NOTE,
  splitFilePath,
  versionText,
  workspaceLabelFromPath,
} from './reviewView.ts';

const file = (sha: string, size = 3): ObjectVersion => ({ kind: 'file', sha256: sha.padEnd(64, '0'), size });
const V1 = file('aaaa1111');
const V2 = file('bbbb2222');
const V3 = file('cccc3333');

const reviewFile = (over: Partial<ReviewFile> = {}): ReviewFile => ({
  path: 'src/app.ts',
  change: { kind: 'modified' },
  baseline: V1,
  result: V2,
  current: { state: 'read', version: V2 },
  currentObjectIdentity: 'object-from-row',
  sources: [],
  review: { state: 'pending', superseded: null },
  ...over,
});

const batch = (over: Partial<SessionBatch> = {}): SessionBatch => ({
  batchId: 'b1',
  runId: 'r1',
  workspaceId: 'ws-1',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  relocationReadOnly: false,
  relocationReadOnlyReason: null,
  seq: 2,
  turnSeq: 3,
  state: 'released',
  openedAt: 1_000,
  baselineId: 'cp-base',
  rootPath: '/ws',
  result: { checkpointId: 'cp-result', capturedAt: Date.UTC(2026, 10, 3, 8, 0, 0) },
  files: [reviewFile()],
  restores: [],
  checkpointClearedAt: null,
  ...over,
});

const acceptance = (version: ObjectVersion, scope: Acceptance['scope'] = 'file'): Acceptance => ({
  version,
  scope,
  acceptedAt: 5_000,
});

test('a settled batch lists each change with its versions, sources and review state', () => {
  const card = batchCard(
    batch({
      files: [
        reviewFile({ path: 'a.txt', change: { kind: 'created' }, baseline: { kind: 'absent' } }),
        reviewFile({
          path: 'b.txt',
          change: { kind: 'deleted' },
          result: { kind: 'absent' },
          current: { state: 'read', version: { kind: 'absent' } },
          currentObjectIdentity: null,
        }),
        reviewFile({
          path: 'c.txt',
          change: { kind: 'renamed', from: 'old.txt' },
          baseline: V2,
          renameSource: {
            path: 'old.txt',
            current: { state: 'read', version: { kind: 'absent' } },
            objectIdentity: null,
          },
        }),
        reviewFile({ path: 'd.txt', sources: ['includesYourEdits'], current: { state: 'read', version: V3 } }),
        reviewFile({
          path: 'e.txt',
          review: { state: 'accepted', acceptance: acceptance(V2) },
        }),
      ],
    }),
  );

  assert.equal(card.title, 'Change Batch #2 · 第 3 轮');
  assert.deepEqual(card.status, { tone: 'active', label: '5 项改动 · 4 项待审阅' });
  assert.deepEqual(card.facts[0], ['Run', 'r1']);
  assert.deepEqual(card.facts[1], ['基线', 'cp-base']);
  assert.deepEqual(card.facts[2], ['批次结果', 'cp-result · 捕获于 2026-11-03T08:00:00.000Z']);
  assert.deepEqual(
    card.files.map((f) => [f.path, f.change, f.sources, f.review.label]),
    [
      ['a.txt', '新建', [], '待审阅'],
      ['b.txt', '删除', [], '待审阅'],
      ['c.txt', '重命名（自 old.txt）', [], '待审阅'],
      ['d.txt', '修改', ['含你的修改'], '待审阅'],
      ['e.txt', '修改', [], `已接受 · ${V2.kind === 'file' ? V2.sha256.slice(0, 12) : ''}`],
    ],
  );
  assert.deepEqual(card.files[3]!.versions, [
    ['基线', versionText(V1)],
    ['批次结果', versionText(V2)],
    ['磁盘现在', versionText(V3)],
  ]);
  assert.deepEqual(card.files[3]!.accept, {
    batchId: 'b1',
    scope: 'file',
    files: [{ path: 'd.txt', version: V3, objectIdentity: 'object-from-row' }],
  });
  assert.deepEqual(card.files[1]!.accept?.files, [
    { path: 'b.txt', version: { kind: 'absent' }, objectIdentity: null },
  ]);
  assert.equal(card.files[4]!.accept, undefined, 'an accepted version is not accepted again');
  assert.equal(card.files[4]!.review.tone, 'ok');
  assert.equal(card.files[0]!.review.tone, 'active');
});

test('versions name the object: a file by its digest and size, a link by its target', () => {
  assert.equal(versionText(V1), `文件 · ${'aaaa1111'.padEnd(12, '0')} · 3\u00a0字节`);
  assert.equal(versionText({ kind: 'directory' }), '目录');
  assert.equal(versionText({ kind: 'symlink', target: '../lib' }), '链接 → ../lib');
  assert.equal(versionText({ kind: 'absent' }), '不存在');
  const deleted = reviewFile({
    result: { kind: 'absent' },
    current: { state: 'read', version: { kind: 'absent' } },
    currentObjectIdentity: null,
    review: { state: 'accepted', acceptance: acceptance({ kind: 'absent' }) },
  });
  assert.equal(batchCard(batch({ files: [deleted] })).files[0]!.review.label, '已接受 · 不存在');
});

test('a batch still held by its writer, or without a recorded result, offers nothing to accept', () => {
  const held = batchCard(batch({ state: 'open', result: null, files: [] }));
  assert.equal(held.status.tone, 'active');
  assert.match(held.status.label, /写入者.*持有写入归属/);
  assert.equal(held.acceptAll, undefined);
  assert.deepEqual(held.facts[2], ['批次结果', '尚未记录']);

  const unrecorded = batchCard(batch({ result: null, files: [] }));
  assert.match(unrecorded.status.label, /没有可审阅的改动/);
  assert.equal(unrecorded.acceptAll, undefined);

  const same = batchCard(batch({ files: [] }));
  assert.deepEqual(same.status, { tone: 'ok', label: '批次结果与基线相同：没有改动' });
});

test('an acceptance whose version is no longer on disk shows the file pending again in red, with its source', () => {
  const [row] = batchCard(
    batch({
      files: [
        reviewFile({
          current: { state: 'read', version: V3 },
          sources: ['attributionUncertain'],
          review: { state: 'pending', superseded: acceptance(V2) },
        }),
      ],
    }),
  ).files;

  assert.equal(row!.review.tone, 'err');
  assert.equal(row!.review.label, '待审阅 · 请重新确认当前磁盘版本');
  assert.deepEqual(row!.sources, ['归属不确定']);
  assert.deepEqual(row!.accept?.files, [{ path: 'src/app.ts', version: V3, objectIdentity: 'object-from-row' }]);
});

test('an unconfirmed result or an unreadable file cannot be accepted', () => {
  const card = batchCard(
    batch({
      files: [
        reviewFile({ path: 'a', change: { kind: 'unconfirmed', reason: { kind: 'secretContent' } }, result: null }),
        reviewFile({
          path: 'b',
          current: { state: 'unreadable', detail: 'Permission denied' },
          currentObjectIdentity: null,
        }),
      ],
    }),
  );

  assert.match(card.files[0]!.change, /^结果未确认：含宿主已知的秘密/);
  assert.equal(card.files[0]!.accept, undefined);
  assert.deepEqual(card.files[1]!.versions[2], ['磁盘现在', '读不到：Permission denied']);
  assert.equal(card.files[1]!.accept, undefined);
  assert.equal(card.acceptAll, undefined, 'the whole batch needs every change acceptable');
});

test('whole-batch acceptance sends every change at its current version, and is not offered when all are accepted', () => {
  const card = batchCard(
    batch({
      files: [
        reviewFile({ path: 'a', currentObjectIdentity: 'object-a' }),
        reviewFile({
          path: 'b',
          current: { state: 'read', version: V3 },
          currentObjectIdentity: 'object-b',
          review: { state: 'accepted', acceptance: acceptance(V3) },
        }),
      ],
    }),
  );
  assert.deepEqual(card.acceptAll, {
    batchId: 'b1',
    scope: 'batch',
    files: [
      { path: 'a', version: V2, objectIdentity: 'object-a' },
      { path: 'b', version: V3, objectIdentity: 'object-b' },
    ],
  });

  const done = batchCard(batch({ files: [reviewFile({ review: { state: 'accepted', acceptance: acceptance(V2) } })] }));
  assert.equal(done.acceptAll, undefined);
  assert.deepEqual(done.status, { tone: 'ok', label: '1 项改动 · 全部已接受' });
});

test('rename review shows the source on disk and sends both sides for every acceptance entry point', () => {
  const renameSource = {
    path: 'old.txt',
    current: { state: 'read', version: V3 },
    objectIdentity: 'source-now',
  } as const;
  const renamed = reviewFile({
    path: 'new.txt',
    change: { kind: 'renamed', from: 'old.txt' },
    currentObjectIdentity: 'target-now',
    renameSource,
  });
  const diff = {
    batchId: 'b1',
    path: 'new.txt',
    baseline: { kind: 'text', version: V2, text: 'moved\n' },
    current: { kind: 'text', version: V2, text: 'moved\n' },
    currentObjectIdentity: 'target-now',
    renameSource,
  } as const;
  const card = batchCard(batch({ files: [renamed] }));
  const pane = diffPane(diff, 'cp-base');
  const shown = {
    path: 'new.txt',
    version: V2,
    objectIdentity: 'target-now',
    renameSource: { path: 'old.txt', version: V3, objectIdentity: 'source-now' },
  };

  assert.deepEqual(
    [card.files[0]!.accept?.files, card.acceptAll?.files, pane.accept?.files],
    [[shown], [shown], [shown]],
  );
  assert.deepEqual(card.files[0]!.versions.at(-1), ['原路径 · 磁盘现在', `old.txt · ${versionText(V3)}`]);
  assert.equal(pane.notes.at(-1), `原路径 · 磁盘现在 · old.txt · ${versionText(V3)}`);

  const unreadable = {
    path: 'old.txt',
    current: { state: 'unreadable', detail: 'EACCES' },
    objectIdentity: null,
  } as const;
  const blocked = batchCard(batch({ files: [{ ...renamed, renameSource: unreadable }] }));
  assert.equal(blocked.files[0]!.accept, undefined);
  assert.equal(blocked.acceptAll, undefined);
  assert.equal(diffPane({ ...diff, renameSource: unreadable }, 'cp-base').accept, undefined);
});

test('accept outcomes say what was recorded: acceptance is only a review decision, a stale view records nothing', () => {
  const accepted = acceptNotice({ outcome: 'accepted', acceptedAt: 1 });
  assert.equal(accepted.tone, 'ok');
  assert.match(accepted.text, /没有写入任何文件/);
  assert.match(accepted.text, /不代表 Run 已结束或验证已通过/);

  const stale = acceptNotice({
    outcome: 'stale',
    files: [
      { path: 'a.txt', shown: V2, now: { state: 'read', version: V3 } },
      { path: 'b.txt', shown: null, now: { state: 'read', version: { kind: 'absent' } } },
    ],
  });
  assert.equal(stale.tone, 'err');
  assert.equal(
    stale.text,
    `展示的磁盘对象或版本已过时，没有记录接受：a.txt（现在：${versionText(V3)}）；b.txt（不在所接受的视图中）。已刷新，请重新审阅。`,
  );

  const refusals = [
    [{ kind: 'notSettled' }, '写入者尚未收束，还没有可接受的已落盘版本'],
    [{ kind: 'unknownBatch' }, '批次不存在或不可审阅'],
    [{ kind: 'notInBatch', path: 'x' }, 'x 不是本批次的改动'],
    [{ kind: 'unconfirmed', path: 'x' }, 'x 的结果版本未确认，不能接受'],
    [{ kind: 'invalidRequest' }, '接受请求无效'],
  ] as const;
  for (const [reason, text] of refusals) {
    assert.deepEqual(acceptNotice({ outcome: 'refused', reason }), { tone: 'err', text });
  }
});

test('the inline diff compares the batch baseline with the disk now; non-text sides compare versions only', () => {
  const diff = (over: Partial<FileDiff>): FileDiff => ({
    batchId: 'b1',
    path: 'src/app.ts',
    baseline: { kind: 'text', version: V1, text: 'one\n' },
    current: { kind: 'text', version: V2, text: 'two\n' },
    currentObjectIdentity: 'object-from-diff',
    ...over,
  });

  const pane = diffPane(diff({}), 'cp-base');
  assert.equal(pane.title, 'src/app.ts');
  assert.equal(pane.compared, '批次基线（检查点 cp-base）→ 磁盘现在');
  assert.deepEqual(pane.text, { original: 'one\n', modified: 'two\n' });
  assert.deepEqual(pane.notes, [`基线 · ${versionText(V1)}`, `磁盘现在 · ${versionText(V2)}`]);
  assert.deepEqual(pane.accept, {
    batchId: 'b1',
    scope: 'file',
    files: [{ path: 'src/app.ts', version: V2, objectIdentity: 'object-from-diff' }],
  });

  const binary = diffPane(diff({ current: { kind: 'notText', version: V3, reason: 'binary' } }), 'cp-base');
  assert.equal(binary.text, undefined, 'no text diff against a binary side');
  assert.deepEqual(binary.notes, [
    `基线 · ${versionText(V1)}`,
    `磁盘现在 · ${versionText(V3)}（不是文本，按完整文件审阅）`,
  ]);
  assert.deepEqual(binary.accept?.files, [{ path: 'src/app.ts', version: V3, objectIdentity: 'object-from-diff' }]);

  const large = diffPane(diff({ baseline: { kind: 'notText', version: V1, reason: 'tooLarge' } }), 'cp-base');
  assert.equal(large.notes[0], `基线 · ${versionText(V1)}（超过 Inline Diff 上限，只比较版本）`);
  const dir = diffPane(
    diff({ current: { kind: 'notText', version: { kind: 'directory' }, reason: 'notAFile' } }),
    'cp-base',
  );
  assert.equal(dir.notes[1], '磁盘现在 · 目录');

  const unreadable = diffPane(
    diff({ current: { kind: 'unreadable', detail: 'EACCES' }, currentObjectIdentity: null }),
    'cp-base',
  );
  assert.equal(unreadable.text, undefined);
  assert.equal(unreadable.notes[1], '磁盘现在 · 读不到：EACCES');
  assert.equal(unreadable.accept, undefined);
});

test('the review never claims a Git HEAD or index', () => {
  const texts = [
    REVIEW_NOTE,
    JSON.stringify(batchCard(batch())),
    JSON.stringify(
      diffPane(
        {
          batchId: 'b1',
          path: 'a',
          baseline: { kind: 'text', version: V1, text: '' },
          current: { kind: 'text', version: V2, text: '' },
          currentObjectIdentity: 'object-from-diff',
        },
        'cp',
      ),
    ),
  ].join('\n');
  assert.doesNotMatch(texts, /HEAD|index|暂存区/i);
  assert.match(REVIEW_NOTE, /审阅决定/);
  assert.match(REVIEW_NOTE, /Run 结束/);
  assert.match(REVIEW_NOTE, /验证/);
  assert.match(REVIEW_NOTE, /已在磁盘上/);
});

test('a Workspace without reviewable batches says so; with batches nothing extra is shown', () => {
  assert.equal(emptyLine([]), '当前 Workspace 还没有可审阅的 Change Batch。');
  assert.equal(emptyLine([batch()]), '');
});

test('the resolve prefill notice goes once the draft is sent or cleared', () => {
  const draft = { input: '解决冲突', attachments: [{ kind: 'gitConflicts' as const }] };
  assert.equal(noticeAfterDraftChange(PREFILLED, draft), PREFILLED, 'still shown while the prefilled draft is there');
  assert.equal(noticeAfterDraftChange(PREFILLED, { input: '', attachments: [] }), undefined, 'sent or cleared');
  assert.equal(
    noticeAfterDraftChange(PREFILLED, { input: '', attachments: [{ kind: 'gitConflicts' }] }),
    PREFILLED,
    'the text was cleared but the conflicts are still attached: the draft is still there',
  );
  assert.equal(
    noticeAfterDraftChange(PREFILLED, { input: '解决冲突', attachments: [] }),
    PREFILLED,
    'the attachment was removed but the text is still there',
  );
  const other = { tone: 'err' as const, text: 'accept failed' };
  assert.equal(
    noticeAfterDraftChange(other, { input: '', attachments: [] }),
    other,
    'other notices are not the draft’s',
  );
});

test('票 127: a cleared batch reads as cleared by the retention rule, not as a batch without changes', () => {
  const card = batchCard(batch({ files: [], checkpointClearedAt: 3 }));
  assert.deepEqual(card.status, { tone: 'err', label: '检查点已按保留规则清理：改动不能再审阅或恢复' });
});

test('票 147: multi-workspace batches attribute source Workspace on batch and file rows, and mark removed or Q3 read-only batches', () => {
  assert.equal(workspaceLabelFromPath('/Users/dev/frontend/'), 'frontend');
  assert.equal(workspaceLabelFromPath('/'), '/');
  assert.equal(workspaceLabelFromPath(undefined), undefined);

  const bWeb = batch({ batchId: 'b-web', workspaceId: 'w-web', workspaceLabel: 'web', rootPath: '/p/web' });
  const bApi = batch({
    batchId: 'b-api',
    workspaceId: 'w-api',
    workspaceLabel: 'api',
    rootPath: '/p/api',
    turnSeq: undefined,
  });
  assert.equal(isMultiWorkspaceReview([bWeb], 1, 'w-web'), false);
  assert.equal(isMultiWorkspaceReview([bWeb], 2, 'w-web'), true);
  assert.equal(isMultiWorkspaceReview([bWeb, bApi], 1, 'w-web'), true);
  assert.equal(isMultiWorkspaceReview([bApi], 1, 'w-web'), true);

  const apiCard = batchCard(bApi, { multiWorkspace: true });
  assert.equal(apiCard.title, 'Change Batch #2');
  assert.equal(apiCard.workspaceBadge, 'api');
  assert.equal(apiCard.workspaceRemoved, false);
  assert.equal(apiCard.restoreDisabledReason, undefined);
  assert.deepEqual(apiCard.facts[3], ['Workspace', 'api']);
  assert.equal(apiCard.files[0]?.workspaceLabel, 'api');
  assert.equal(apiCard.files[0]?.workspaceRemoved, false);

  const removedCard = batchCard(batch({ workspaceId: 'w-old', workspaceLabel: 'legacy', workspaceRemoved: true }));
  assert.equal(removedCard.workspaceBadge, 'legacy · Workspace 已移除');
  assert.equal(removedCard.workspaceRemoved, true);
  assert.match(removedCard.restoreDisabledReason ?? '', /Workspace 已移除/);
  assert.equal(removedCard.files[0]?.workspaceLabel, 'legacy');
  assert.equal(removedCard.files[0]?.workspaceRemoved, true);

  const q3Reason =
    'Workspace 目录在重定位后指向了不同的文件系统对象（例如复制目录）；此旧批次仅支持只读审阅，不能回写恢复。';
  const q3Card = batchCard(batch({ relocationReadOnly: true, relocationReadOnlyReason: q3Reason }), {
    multiWorkspace: true,
  });
  assert.equal(q3Card.restoreDisabledReason, q3Reason);
  assert.ok(q3Card.facts.some(([k, v]) => k === '只读审阅' && v === q3Reason));
});

test('T184: splitFilePath and changeRowIcon project compact single-line file rows', () => {
  assert.deepEqual(splitFilePath('src/rightPanel/RightPanel.tsx'), {
    dir: 'src/rightPanel/',
    name: 'RightPanel.tsx',
  });
  assert.deepEqual(splitFilePath('README.md'), { dir: '', name: 'README.md' });
  assert.deepEqual(splitFilePath('/root.ts'), { dir: '/', name: 'root.ts' });

  assert.equal(changeRowIcon({ kind: 'created' }), 'file');
  assert.equal(changeRowIcon({ kind: 'deleted' }), 'trash');
  assert.equal(changeRowIcon({ kind: 'modified' }), 'pencil');
  assert.equal(changeRowIcon({ kind: 'renamed', from: 'old.ts' }), 'pencil');
  assert.equal(changeRowIcon({ kind: 'unconfirmed', reason: { kind: 'secretContent' } }), 'pencil');
});

test('T184: compactBatchHeader and compactFileTags omit raw ids while preserving review and source badges', () => {
  const b = batch({ seq: 3, turnSeq: 2, workspaceLabel: 'demo' });
  const single = compactBatchHeader(b, false);
  assert.equal(single.title, '第 3 批 · 第 2 轮');
  assert.equal(single.workspaceLabel, undefined);
  assert.equal(single.workspaceRemoved, false);
  assert.match(single.countLabel, /1 项改动/);

  const multi = compactBatchHeader(
    batch({ seq: 4, turnSeq: undefined, workspaceLabel: 'api', workspaceRemoved: true }),
    false,
  );
  assert.equal(multi.title, '第 4 批');
  assert.equal(multi.workspaceLabel, 'api');
  assert.equal(multi.workspaceRemoved, true);

  const fallbackWs = compactBatchHeader(
    batch({ seq: 5, workspaceId: 'ws-fallback', workspaceLabel: '', rootPath: '' }),
    true,
  );
  assert.equal(fallbackWs.workspaceLabel, 'ws-fallback');

  const pendingFile = b.files[0]!;
  assert.deepEqual(compactFileTags(pendingFile), [{ label: '待审阅', tone: 'brand' }]);

  const supersededFile = {
    ...pendingFile,
    change: { kind: 'deleted' as const },
    sources: [
      'includesYourEdits' as const,
      'attributionUncertain' as const,
      'outsideAgentReach' as const,
      'restored' as const,
    ],
    review: { state: 'pending' as const, superseded: acceptance(V1) },
  };
  assert.deepEqual(
    compactFileTags(supersededFile).map((t) => t.label),
    ['待审阅 · 已变更', '已移除', '含你的修改', '归属不确定', '范围外', '已恢复'],
  );

  const acceptedFile = {
    ...pendingFile,
    review: {
      state: 'accepted' as const,
      acceptance: acceptance(V2),
    },
  };
  assert.deepEqual(compactFileTags(acceptedFile), [{ label: '已接受 vbbbb22', tone: 'default' }]);

  const acceptedAbsent = {
    ...pendingFile,
    review: {
      state: 'accepted' as const,
      acceptance: acceptance({ kind: 'absent' }),
    },
  };
  assert.deepEqual(compactFileTags(acceptedAbsent), [{ label: '已接受', tone: 'default' }]);
});

test('T184: projectCheckpointTimeline renders current head plus batch nodes with pin and restore gates', () => {
  const empty = projectCheckpointTimeline([], {});
  assert.equal(empty.length, 1);
  assert.deepEqual(empty[0], {
    id: 'current',
    kind: 'current',
    label: '现在',
    meta: '当前工作区状态',
    active: false,
    pinned: false,
    canPin: false,
    canRestore: false,
  });

  const normal = batch({
    batchId: 'b1',
    seq: 2,
    result: { checkpointId: 'cp1', capturedAt: Date.UTC(2026, 11, 8, 9, 30, 0) },
  });
  const cleared = batch({ batchId: 'b2', seq: 1, checkpointClearedAt: 500, files: [] });
  const readonly = batch({ batchId: 'b3', seq: 3, relocationReadOnly: true });

  const timeline = projectCheckpointTimeline([normal, cleared, readonly], { b1: true });
  assert.equal(timeline.length, 4);

  const n1 = timeline[1]!;
  assert.equal(n1.batchId, 'b1');
  assert.equal(n1.pinned, true);
  assert.equal(n1.active, true);
  assert.equal(n1.canPin, true);
  assert.equal(n1.canRestore, true);
  assert.match(n1.label, /第 2 批 · 1 个文件/);
  assert.match(n1.meta, /09:30:00.*已固定/);

  const n2 = timeline[2]!;
  assert.equal(n2.pinned, false);
  assert.equal(n2.canPin, false);
  assert.equal(n2.canRestore, false);
  assert.match(n2.meta, /已清理/);

  const n3 = timeline[3]!;
  assert.equal(n3.canPin, false);
  assert.equal(n3.canRestore, false);
});

test('T184-R1-003: mergePinnedState and prunePinnedOverrides prevent stale local pin overrides from shadowing Trace updates', () => {
  assert.deepEqual(mergePinnedState({ b1: true, b2: false }, { b2: true, b3: true }), {
    b1: true,
    b2: true,
    b3: true,
  });

  // Unchanged context and unsynced override -> keeps same object reference
  const overrides = { b1: true, b2: false };
  assert.equal(prunePinnedOverrides(overrides, { b1: false, b2: true }, { b1: false, b2: true }), overrides);

  // Synced override (nextContext matches override) -> pruned
  assert.deepEqual(prunePinnedOverrides({ b1: true, b2: false }, { b1: false, b2: true }, { b1: true, b2: true }), {
    b2: false,
  });

  // Context changed externally (e.g. Trace unpinned b1 from true -> false while local override was true) -> pruned
  assert.deepEqual(prunePinnedOverrides({ b1: true }, { b1: true }, { b1: false }), {});
});

test('T184-R1-006: compactFileTags and acceptDisabledReason surface unconfirmed, unreadable, and renamed reasons', () => {
  const unconfirmed = reviewFile({
    change: { kind: 'unconfirmed', reason: { kind: 'secretContent' } },
    result: null,
  });
  assert.ok(compactFileTags(unconfirmed).some((t) => t.label.includes('未确认')));
  assert.match(acceptDisabledReason(unconfirmed) ?? '', /结果未确认/);

  const unreadable = reviewFile({
    current: { state: 'unreadable', detail: 'EACCES' },
    currentObjectIdentity: null,
  });
  assert.ok(compactFileTags(unreadable).some((t) => t.label === '读不到：EACCES'));
  assert.match(acceptDisabledReason(unreadable) ?? '', /EACCES/);

  const renamedOk = reviewFile({
    path: 'new.ts',
    change: { kind: 'renamed', from: 'old.ts' },
    renameSource: { path: 'old.ts', current: { state: 'read', version: { kind: 'absent' } }, objectIdentity: null },
  });
  assert.ok(compactFileTags(renamedOk).some((t) => t.label === '重命名自 old.ts'));
  assert.equal(acceptDisabledReason(renamedOk), undefined);

  const renamedUnreadable = reviewFile({
    path: 'new.ts',
    change: { kind: 'renamed', from: 'old.ts' },
    renameSource: { path: 'old.ts', current: { state: 'unreadable', detail: 'EPERM' }, objectIdentity: null },
  });
  assert.ok(compactFileTags(renamedUnreadable).some((t) => t.label === '原路径读不到：EPERM'));
  assert.match(acceptDisabledReason(renamedUnreadable) ?? '', /EPERM/);

  const accepted = reviewFile({ review: { state: 'accepted', acceptance: acceptance(V2) } });
  assert.equal(acceptDisabledReason(accepted), '当前版本已接受');

  // Normal acceptable pending file without renameSource -> undefined (guards optional chaining)
  assert.equal(acceptDisabledReason(reviewFile()), undefined);
});
