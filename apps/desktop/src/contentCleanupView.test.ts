import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { ContentCleanup, CopyChoice, RunSelection, RunSummary, ToolCallView, TraceErasure } from '@durio/protocol';
import {
  cleanupOutcome,
  confirmContentCleanup,
  confirmTraceErasure,
  copyChoice,
  erasureOutcome,
  followCleanupBar,
  skippedRuns,
  shownCommand,
  type CleanupBarHost,
  type CleanupBarState,
} from './contentCleanupView.ts';
import { describeToolCall, runRow, traceState } from './runView.ts';
import { turnContextView } from './turnContextView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  projectId: 'p1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  input: 'hi',
  status: { state: 'completed' },
  output: 'reply',
  traceGap: null,
  acceptedAt: 1,
  endedAt: 2,
  modelRequestCount: 2,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: null,
  lastAttemptUnreachable: false,
  pause: null,
  contentClearedAt: null,
  followupCount: 0,
  pendingFollowupCount: 0,
  ...over,
});

const cleared = run({ input: '', output: null, contentClearedAt: 5 });

const plan = (over: Partial<ContentCleanup> = {}): ContentCleanup => ({
  cleared: ['r1', 'r2'],
  alreadyCleared: [],
  skipped: [],
  sharedAttachments: [],
  copies: [],
  copiesUnverified: null,
  ...over,
});

test('票 129: a cleaned run reads as content cleaned in the list and the trace, never as a whole record', () => {
  const row = runRow(cleared, undefined, false);
  assert.equal(row.input, '内容已清理');
  assert.equal(row.output, '内容已清理');
  assert.equal(runRow(run(), undefined, false).input, 'hi', 'an uncleaned run shows its input');
  const state = traceState(cleared, []);
  assert.match(state, /^内容已清理/);
  assert.doesNotMatch(state, /完整/);
});

test('票 129: in a cleaned trace the tool arguments, output and context content read as cleaned', () => {
  const tool = {
    id: 'c1',
    seq: 1,
    providerCallId: 'p',
    modelCallId: 'm',
    tool: 'bash',
    command: '',
    workspaceRoot: '/ws',
    executor: 'executionSupervisor',
    supervisorPid: 7,
    grant: null,
    access: [],
    proposedBy: 'q1',
    resultRequestId: null,
    state: { state: 'exited', exitCode: 0, signal: null },
    outputBytes: 0,
    hostStop: null,
    collection: null,
    gitEffects: null,
  } as unknown as ToolCallView;
  const facts = new Map(describeToolCall(tool, [], true).facts);
  assert.equal(facts.get('命令'), '内容已清理');
  assert.equal(facts.get('完整输出'), '内容已清理');
  const context = turnContextView(
    {
      id: 'u1',
      gateChoice: null,
      context: [
        {
          ordinal: 1,
          role: 'attachment',
          path: 'notes.md',
          lines: null,
          version: null,
          state: { state: 'sent', snapshot: 'e3', bytes: 18, truncated: false },
        },
      ],
    } as never,
    true,
  );
  assert.equal(context.rows[0]!.viewable, false, 'no content to open');
  assert.equal(context.rows[0]!.detail, '内容已清理');
});

test('票 129: the confirmation says what is removed, what stays, and which attachments other records still hold', () => {
  const view = confirmContentCleanup(
    plan({
      sharedAttachments: [
        { runId: 'r1', path: 'notes.md' },
        { runId: 'r2', path: null },
      ],
    }),
    'runs',
  );
  assert.equal(view.canConfirm, true);
  assert.equal(view.title, '清理 2 个 Run 的内容');
  assert.ok(view.lines.some((l) => l.includes('对话、请求、流事件、最终回复、工具参数与结果、附件')));
  assert.ok(view.lines.some((l) => l.includes('用量与费用') && l.includes('保留')));
  assert.ok(view.lines.some((l) => l.includes('改动批次与检查点不受影响')));
  assert.ok(view.lines.includes('这些附件仍被其他记录引用，因此仍在本机：notes.md、（无路径的附件）'));
  assert.equal(
    confirmContentCleanup(plan(), 'runs').lines.some((l) => l.includes('仍在本机')),
    false,
    'no shared line when nothing is shared',
  );
});

test('票 129: a running or paused run cannot be cleaned; choosing by date skips them and says how many and why', () => {
  const skipped = plan({
    cleared: ['r3'],
    skipped: [
      { runId: 'r1', reason: 'running' },
      { runId: 'r2', reason: 'paused' },
      { runId: 'r4', reason: 'running' },
    ],
  });
  const picked = confirmContentCleanup(skipped, 'runs');
  assert.equal(picked.canConfirm, false);
  assert.ok(picked.lines.includes('3 个 Run 不能清理：2 个尚未结束、1 个已暂停；本次未清理任何 Run'));
  const byDate = confirmContentCleanup(skipped, 'before');
  assert.equal(byDate.canConfirm, true);
  assert.equal(byDate.title, '清理 1 个 Run 的内容');
  assert.ok(byDate.lines.includes('将跳过 3 个 Run：2 个尚未结束、1 个已暂停'));
  const nothing = confirmContentCleanup(plan({ cleared: [], alreadyCleared: ['r1'] }), 'runs');
  assert.equal(nothing.canConfirm, false, 'nothing left to clean');
  assert.ok(nothing.lines.includes('1 个 Run 已清理过，再清理没有额外效果'));
});

test('票 129: the outcome line counts the cleaned, the already cleaned and the skipped', () => {
  assert.equal(
    cleanupOutcome(plan({ alreadyCleared: ['r9'], skipped: [{ runId: 'r1', reason: 'paused' }] })),
    '已清理 2 个 Run 的内容；1 个此前已清理；跳过 1 个：1 个已暂停',
  );
  assert.equal(cleanupOutcome(plan()), '已清理 2 个 Run 的内容');
});

const erasure = (over: Partial<TraceErasure> = {}): TraceErasure => ({
  erased: ['r1', 'r2'],
  skipped: [],
  sharedAttachments: [],
  copies: [],
  copiesUnverified: null,
  ...over,
});

test('票 130: the erasure confirmation says the totals become incomplete, the changes cannot be restored and what stays', () => {
  const view = confirmTraceErasure(
    erasure({
      sharedAttachments: [{ runId: 'r1', path: 'notes.md' }],
      copies: [
        { kind: 'snapshot', path: '/data/backups/core-v40-a.db', savedAt: 5, outcome: null },
        { kind: 'failedSnapshot', path: '/data/backups/core-v41-b.db.partial', savedAt: 6, outcome: null },
        { kind: 'replaced', path: '/data/replaced/core-7', savedAt: 7, outcome: null },
      ],
    }),
    'runs',
  );
  assert.equal(view.title, '彻底清除 2 个 Run');
  assert.equal(view.canConfirm, true);
  assert.ok(
    view.lines.includes('用量与费用合计将显示「历史不完整」：只留一条只含范围与时间的历史缺口，不含金额与内容'),
  );
  assert.ok(view.lines.includes('这些 Run 的改动批次与检查点一并删除，这些改动将不能再恢复'));
  assert.ok(view.lines.includes('这些附件仍被其他记录引用，因此仍在本机：notes.md'));
  assert.ok(
    view.lines.includes(
      '这些应用内副本仍含这些记录：迁移前快照 /data/backups/core-v40-a.db、保存失败的快照材料 /data/backups/core-v41-b.db.partial、被替换的库 /data/replaced/core-7；默认保留；勾选哪一份就删除整份副本',
    ),
  );
  assert.ok(view.lines.includes('已导出的外部副本与 Time Machine 备份不受应用控制，不会被删除'));
  assert.ok(view.lines.some((l) => l.includes('Workspace 规则') && l.includes('项目文件') && l.includes('不变')));
  assert.ok(confirmTraceErasure(erasure(), 'runs').lines.includes('没有其他应用内副本含这些记录'));
});

test('票 130: a run that cannot be erased blocks a pick with its reason and is skipped by date', () => {
  const plan = erasure({
    erased: ['r3'],
    skipped: [
      { runId: 'r1', reason: 'pinned' },
      { runId: 'r2', reason: 'pendingReview' },
      { runId: 'r4', reason: 'processesUnconfirmed' },
    ],
  });
  const picked = confirmTraceErasure(plan, 'runs');
  assert.equal(picked.canConfirm, false);
  assert.ok(
    picked.lines.includes(
      '3 个 Run 不能彻底清除：1 个有已固定的批次、1 个有待审阅的批次、1 个进程是否已停止尚未确认；本次未清理任何 Run',
    ),
    picked.lines.join('\n'),
  );
  const byDate = confirmTraceErasure(plan, 'before');
  assert.ok(!byDate.lines.some((l) => l.includes('本次未清理任何 Run')), byDate.lines.join('\n'));
  assert.equal(byDate.canConfirm, true);
  assert.equal(byDate.title, '彻底清除 1 个 Run');
  assert.ok(
    byDate.lines.includes('将跳过 3 个 Run：1 个有已固定的批次、1 个有待审阅的批次、1 个进程是否已停止尚未确认'),
  );
  assert.equal(confirmTraceErasure(erasure({ erased: [] }), 'before').canConfirm, false);
});

test('票 130: the erasure outcome says the totals now read as incomplete and what happened to each copy', () => {
  const copy = (path: string, outcome: TraceErasure['copies'][number]['outcome']) =>
    ({ kind: 'snapshot', path, savedAt: 1, outcome }) as TraceErasure['copies'][number];
  assert.equal(
    erasureOutcome(
      erasure({
        copies: [
          copy('/b/x.db', { kind: 'deleted' }),
          copy('/b/y.db', { kind: 'kept' }),
          copy('/b/z.db', { kind: 'notConfirmed' }),
          copy('/r/core-1', { kind: 'failed', reason: 'Permission denied' }),
        ],
      }),
    ),
    '已彻底清除 2 个 Run，合计显示「历史不完整」；已删除应用内副本 /b/x.db；保留 /b/y.db（未勾选）；保留 /b/z.db（确认之后才出现，未经确认）；未能删除 /r/core-1（Permission denied）',
  );
  assert.equal(
    erasureOutcome(
      erasure({ skipped: [{ runId: 'r9', reason: 'running' }], copiesUnverified: '未能核实副本：无法读取 /r' }),
    ),
    '已彻底清除 2 个 Run，合计显示「历史不完整」；跳过 1 个：1 个尚未结束；未能核实副本：无法读取 /r',
  );
});

test('评审修复 S-1: only the copies the confirmation showed are sent, and deleted only when ticked', () => {
  const plan = erasure({
    copies: [
      { kind: 'snapshot', path: '/b/x.db', savedAt: 1, outcome: null },
      { kind: 'replaced', path: '/r/core-2', savedAt: 2, outcome: null },
    ],
  });
  assert.deepEqual(copyChoice(plan, []), { shown: ['/b/x.db', '/r/core-2'], delete: [] });
  assert.deepEqual(copyChoice(plan, ['/r/core-2', '/elsewhere']), {
    shown: ['/b/x.db', '/r/core-2'],
    delete: ['/r/core-2'],
  });
});

test('a command cleared by content cleanup reads as cleared where the command was', () => {
  assert.equal(shownCommand(''), '命令内容已清理');
  assert.equal(shownCommand('pnpm dev'), 'pnpm dev');
});

test('评审修复 S-2／D-3: every refused or skipped run is listed with its own reason and way out', () => {
  const skipped = [
    { runId: 'r1', reason: 'running' },
    { runId: 'r2', reason: 'processesUnconfirmed' },
    { runId: 'r3', reason: 'processesRunning' },
  ] as ContentCleanup['skipped'];
  const each = [
    'r1：尚未结束，请先结束它',
    'r2：进程是否已停止尚未确认，请先处理进程恢复',
    'r3：请先停止该 Run 启动的命令、开发服务器或后台作业',
  ];
  const picked = confirmContentCleanup(plan({ cleared: ['r4'], skipped }), 'runs');
  assert.deepEqual(picked.skipped, each);
  assert.ok(picked.lines.some((l) => l.includes('本次未清理任何 Run')));
  assert.ok(
    !picked.skipped.slice(1).some((l) => l.includes('请先结束')),
    'a pending process is not told to end the run',
  );
  assert.deepEqual(confirmContentCleanup(plan({ cleared: ['r4'], skipped }), 'before').skipped, each);
  assert.deepEqual(confirmTraceErasure(erasure({ skipped }), 'before').skipped, each);
  assert.deepEqual(skippedRuns(skipped), each, 'the result after committing lists them the same way');
  assert.deepEqual(confirmContentCleanup(plan(), 'before').skipped, []);
});

test('评审修复 D-2: the content cleanup confirmation names the in-app copies that may hold the text, kept unless ticked', () => {
  const view = confirmContentCleanup(
    plan({
      copies: [
        { kind: 'snapshot', path: '/data/backups/core-v40-a.db', savedAt: Date.UTC(2026, 10, 1), outcome: null },
        {
          kind: 'failedSnapshot',
          path: '/data/backups/core-v41-b.db.partial',
          savedAt: Date.UTC(2026, 10, 2),
          outcome: null,
        },
        { kind: 'replaced', path: '/data/replaced/core-7', savedAt: Date.UTC(2026, 10, 3), outcome: null },
      ],
    }),
    'runs',
  );
  for (const words of [
    '迁移前快照 /data/backups/core-v40-a.db（2026-11-01T00:00:00.000Z）',
    '保存失败的快照材料 /data/backups/core-v41-b.db.partial',
    '被替换的库 /data/replaced/core-7',
    '默认保留；勾选哪一份就删除整份副本',
    '撤销与清除账本保证从快照恢复后被清理的内容不会回来',
    '已导出的外部副本与 Time Machine 备份由你自己管理',
  ])
    assert.ok(
      view.lines.some((l) => l.includes(words)),
      `${words}\n${view.lines.join('\n')}`,
    );
  assert.ok(!confirmContentCleanup(plan(), 'runs').lines.some((l) => l.includes('应用内副本仍可能含')));
  assert.equal(
    cleanupOutcome(plan({ copies: [{ kind: 'snapshot', path: '/b/x.db', savedAt: 1, outcome: { kind: 'deleted' } }] })),
    '已清理 2 个 Run 的内容；已删除应用内副本 /b/x.db',
  );
});

test('评审修复 变异补测: a single copy is listed, and a copy with no outcome reads as kept', () => {
  const one = confirmContentCleanup(
    plan({ copies: [{ kind: 'replaced', path: '/data/replaced/core-9', savedAt: 0, outcome: null }] }),
    'runs',
  );
  assert.ok(
    one.lines.some((l) => l.includes('被替换的库 /data/replaced/core-9')),
    one.lines.join('\n'),
  );
  assert.equal(
    erasureOutcome(erasure({ copies: [{ kind: 'snapshot', path: '/b/y.db', savedAt: 1, outcome: null }] })),
    '已彻底清除 2 个 Run，合计显示「历史不完整」；保留 /b/y.db',
  );
});

test('F-H1: confirmTraceErasure never claims no in-app copies when copiesUnverified is present', () => {
  const unverifiedOnly = confirmTraceErasure(
    erasure({ copies: [], copiesUnverified: '未能核实副本：无法读取 /r' }),
    'runs',
  );
  assert.ok(
    unverifiedOnly.lines.includes('未能核实副本：无法读取 /r'),
    `expected unverified warning:\n${unverifiedOnly.lines.join('\n')}`,
  );
  assert.equal(
    unverifiedOnly.lines.includes('没有其他应用内副本含这些记录'),
    false,
    'must not claim there are no other in-app copies when verification failed',
  );

  const mixed = confirmTraceErasure(
    erasure({
      copies: [{ kind: 'snapshot', path: '/b/x.db', savedAt: 1, outcome: null }],
      copiesUnverified: '未能核实副本：无法读取 /r',
    }),
    'runs',
  );
  assert.ok(mixed.lines.some((l) => l.includes('这些应用内副本仍含这些记录：迁移前快照 /b/x.db')));
  assert.ok(mixed.lines.includes('未能核实副本：无法读取 /r'));
  assert.equal(mixed.lines.includes('没有其他应用内副本含这些记录'), false);
});

test('票 139: when a manual pick is refused as a whole, neither erasure nor cleanup title claims N runs will be removed', () => {
  const mixedErasure = erasure({
    erased: ['r3'],
    skipped: [{ runId: 'r1', reason: 'pinned' }],
  });
  const refusedErase = confirmTraceErasure(mixedErasure, 'runs');
  assert.equal(refusedErase.title, '不能彻底清除所选 Run');
  assert.equal(refusedErase.canConfirm, false);
  assert.ok(refusedErase.lines.some((l) => l.includes('本次未清理任何 Run')));
  assert.deepEqual(refusedErase.skipped, ['r1：有已固定的批次，可以取消固定']);

  const allRefusedErase = confirmTraceErasure(
    erasure({ erased: [], skipped: [{ runId: 'r1', reason: 'pinned' }] }),
    'runs',
  );
  assert.equal(allRefusedErase.title, '不能彻底清除所选 Run');
  assert.equal(allRefusedErase.canConfirm, false);

  const byDateErase = confirmTraceErasure(mixedErasure, 'before');
  assert.equal(byDateErase.title, '彻底清除 1 个 Run');
  assert.equal(byDateErase.canConfirm, true);
  assert.ok(byDateErase.lines.some((l) => l.includes('将跳过 1 个 Run')));

  const mixedCleanup = plan({
    cleared: ['r3'],
    skipped: [{ runId: 'r1', reason: 'running' }],
  });
  const refusedClean = confirmContentCleanup(mixedCleanup, 'runs');
  assert.equal(refusedClean.title, '不能清理所选 Run 的内容');
  assert.equal(refusedClean.canConfirm, false);
  assert.ok(refusedClean.lines.some((l) => l.includes('本次未清理任何 Run')));
  assert.deepEqual(refusedClean.skipped, ['r1：尚未结束，请先结束它']);

  const byDateClean = confirmContentCleanup(mixedCleanup, 'before');
  assert.equal(byDateClean.title, '清理 1 个 Run 的内容');
  assert.equal(byDateClean.canConfirm, true);
  assert.ok(byDateClean.lines.some((l) => l.includes('将跳过 1 个 Run')));
});

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('C-1: switching workspace resets cleanup bar state, drops in-flight previews, and refuses stale confirmation dialogs', async () => {
  const executed: Array<{
    kind: 'content' | 'erase';
    workspaceId: string;
    selection: RunSelection;
    copies: CopyChoice;
  }> = [];
  const previewA = deferred<TraceErasure>();
  const previewAFail = deferred<ContentCleanup>();
  const states: CleanupBarState[] = [];
  let cleaned = 0;

  const host: CleanupBarHost = {
    previewContent: () => previewAFail.promise,
    previewErasure: () => previewA.promise,
    cleanContent: async (workspaceId, selection, copies) => {
      executed.push({ kind: 'content', workspaceId, selection, copies });
      return plan();
    },
    eraseRuns: async (workspaceId, selection, copies) => {
      executed.push({ kind: 'erase', workspaceId, selection, copies });
      return erasure();
    },
  };

  const bar = followCleanupBar(
    host,
    (state) => states.push(state),
    () => {
      cleaned += 1;
    },
  );
  const last = () => states.at(-1)!;
  const selection: RunSelection = { kind: 'before', before: 100 };

  // 1. Open dialog in w1, tick a copy, then switch to w2 -> all state resets and stale confirm is refused.
  bar.attach('w1');
  bar.openChoices();
  assert.equal(last().choosing, true);
  const eraseAsk = bar.ask('erase', selection);
  previewA.resolve(erasure({ copies: [{ kind: 'snapshot', path: '/b/x.db', savedAt: 1, outcome: null }] }));
  await eraseAsk;
  const askedFromA = last().asked!;
  assert.equal(askedFromA.workspaceId, 'w1');
  bar.toggleCopy('/b/x.db', true);
  assert.deepEqual(last().ticked, ['/b/x.db']);

  bar.attach('w2');
  assert.deepEqual(last(), {
    workspaceId: 'w2',
    choosing: false,
    asked: undefined,
    ticked: [],
    busy: false,
    notice: undefined,
  });

  // Even if a stale click handler invokes confirm with w1's asked snapshot after switching to w2, it must refuse.
  await bar.confirm(askedFromA);
  assert.deepEqual(executed, [], 'must never run Workspace A confirmation against Workspace B');
  assert.equal(cleaned, 0);

  // 2. Switching workspace while ask() is in flight discards both late resolve and late reject.
  const inFlightFail = bar.ask('content', selection);
  bar.attach('w3');
  previewAFail.reject(new Error('w2 preview failed'));
  await inFlightFail;
  assert.equal(last().workspaceId, 'w3');
  assert.equal(last().asked, undefined);
  assert.equal(last().notice, undefined);
});

test('C-1: overlapping ask() previews keep only the latest response, and execution binds asked.workspaceId', async () => {
  const firstPreview = deferred<ContentCleanup>();
  const secondPreview = deferred<TraceErasure>();
  const execErase = deferred<TraceErasure>();
  const executed: Array<{ workspaceId: string; selection: RunSelection; copies: CopyChoice }> = [];
  const states: CleanupBarState[] = [];
  let cleaned = 0;

  const bar = followCleanupBar(
    {
      previewContent: () => firstPreview.promise,
      previewErasure: () => secondPreview.promise,
      cleanContent: async () => plan(),
      eraseRuns: (workspaceId, selection, copies) => {
        executed.push({ workspaceId, selection, copies });
        return execErase.promise;
      },
    },
    (state) => states.push(state),
    () => {
      cleaned += 1;
    },
  );
  const last = () => states.at(-1)!;
  const selA: RunSelection = { kind: 'runs', runIds: ['r1'] };
  const selB: RunSelection = { kind: 'runs', runIds: ['r2'] };

  bar.attach('w1');
  const p1 = bar.ask('content', selA);
  const p2 = bar.ask('erase', selB);
  secondPreview.resolve(erasure({ erased: ['r2'] }));
  await p2;
  assert.equal(last().asked?.kind, 'erase');
  firstPreview.resolve(plan({ cleared: ['r1'] }));
  await p1;
  assert.equal(last().asked?.kind, 'erase', 'stale earlier preview must not overwrite the newer dialog');

  // Confirm runs with w1; switching to w2 while in flight does not clobber w2 state or fire onCleaned in w2.
  const running = bar.confirm();
  assert.equal(last().busy, true);
  assert.deepEqual(executed, [{ workspaceId: 'w1', selection: selB, copies: { shown: [], delete: [] } }]);
  bar.attach('w2');
  execErase.resolve(erasure({ erased: ['r2'] }));
  await running;
  assert.equal(last().workspaceId, 'w2');
  assert.equal(last().notice, undefined, 'w1 completion must not write a notice into w2');
  assert.equal(cleaned, 0, 'w1 completion must not reset w2 selection');
});

test('C-1 + Fix 2 + 票 165: TraceView owns ContentCleanupBar keyed by runScopeId and RunPickBar using projectId + workspaceFilter scope', () => {
  const traceView = readFileSync(new URL('./trace/TraceView.tsx', import.meta.url), 'utf8');
  const runsPanel = readFileSync(new URL('./RunsPanel.tsx', import.meta.url), 'utf8');
  const runHost = readFileSync(new URL('./runs/useRunHost.ts', import.meta.url), 'utf8');

  assert.match(
    traceView,
    /<ContentCleanupBar\b[\s\S]*?\bkey=\{runScopeId\b/,
    'TraceView must key ContentCleanupBar by runScopeId',
  );
  assert.match(
    traceView,
    /<ContentCleanupBar\b[\s\S]*?\bprojectId=\{runScope\?\.projectId\b[\s\S]*?\bworkspaceId=\{runScope\?\.workspaceId\b/,
    'TraceView must pass projectId + workspaceFilter scope to ContentCleanupBar',
  );
  assert.match(
    traceView,
    /<ContentCleanupBar\b[\s\S]*?\bonCleaned=\{runHost\.handleCleaned\}/,
    'TraceView cleanup must call shared runHost.handleCleaned to wipe stream/tree/detail caches',
  );
  assert.match(
    traceView,
    /<RunPickBar\b[\s\S]*?\bprojectId=\{runScope\?\.projectId\b[\s\S]*?\bworkspaceId=\{runScope\?\.workspaceId\b/,
    'TraceView must pass projectId + workspaceFilter scope to RunPickBar',
  );
  assert.match(runHost, /clearLiveCache\(\)/, 'useRunHost.handleCleaned must wipe live streaming output cache');
  assert.match(
    runHost,
    /clearTransientRunsInState/,
    'useRunHost.handleCleaned must wipe transient pendingAccepted/pinnedRun caches',
  );
  // 负断言：确认所有权已真实迁入 TraceView.tsx，RunsPanel.tsx 中不存在空桥或重复挂载。
  assert.doesNotMatch(
    runsPanel,
    /<ContentCleanupBar\b/,
    'RunsPanel must not hold duplicate or bridge ContentCleanupBar',
  );
  assert.doesNotMatch(runsPanel, /<RunPickBar\b/, 'RunsPanel must not hold duplicate or bridge RunPickBar');
});

test('票 185: ContentCleanupBar renders alertdialog via ui/Dialog, hides when idle, and keeps rejection/skipped details inside the dialog', () => {
  const cleanupBar = readFileSync(new URL('./ContentCleanupBar.tsx', import.meta.url), 'utf8');
  const traceCss = readFileSync(new URL('./trace/trace.css', import.meta.url), 'utf8');
  assert.match(cleanupBar, /<Dialog\b[\s\S]*?role="alertdialog"/, 'ContentCleanupBar must use #179 Dialog alertdialog');
  assert.match(
    cleanupBar,
    /<Dialog\b[\s\S]*?<SkippedList\s+skipped=\{confirm\.skipped\}/,
    'ContentCleanupBar must render confirm.skipped inside Dialog so Top Layer modal never hides rejection details',
  );
  assert.match(
    cleanupBar,
    /disabled=\{!confirm\.canConfirm \|\| busy\}/,
    'Confirm button inside Dialog must stay disabled when canConfirm is false or busy',
  );
  assert.match(
    cleanupBar,
    /<div\s+className="du-trace-cleanup"\s+hidden=\{!selection && !asked && !notice\}/,
    'ContentCleanupBar must hide container when idle so flex gap is not occupied',
  );
  assert.match(
    traceCss,
    /\.du-trace-cleanup\[hidden\]\s*\{[\s\S]*?display:\s*none;/,
    'trace.css must explicitly hide .du-trace-cleanup[hidden] over display: flex',
  );
});

test('Fix 2: followCleanupBar in 全部工作目录 (project scope) includes sibling-workspace runs and isolates filter switches', async () => {
  const { runScopeArgs, runScopeKey } = await import('./runListView.ts');
  const previewCalls: Array<{ projectId: string | null; workspaceId: string | null; selection: RunSelection }> = [];
  const cleanCalls: Array<{ projectId: string | null; workspaceId: string | null; selection: RunSelection }> = [];
  const states: CleanupBarState[] = [];
  const bar = followCleanupBar(
    {
      previewContent: async (scope, selection) => {
        const args = runScopeArgs(scope);
        previewCalls.push({ ...args, selection });
        return plan({ cleared: ['run-ws-a', 'run-ws-b'] });
      },
      previewErasure: async () => erasure(),
      cleanContent: async (scope, selection) => {
        const args = runScopeArgs(scope);
        cleanCalls.push({ ...args, selection });
        return plan({ cleared: ['run-ws-a', 'run-ws-b'] });
      },
      eraseRuns: async () => erasure(),
    },
    (state) => states.push(state),
    () => {},
  );

  // Under "全部工作目录", workspaceId is null while projectId is set.
  const allScope = runScopeKey({ projectId: 'proj-1', workspaceId: null });
  assert.equal(allScope, 'p:proj-1');
  bar.attach(allScope);
  const siblingPick: RunSelection = { kind: 'runs', runIds: ['run-ws-b'] };
  await bar.ask('content', siblingPick);
  assert.deepEqual(previewCalls, [{ projectId: 'proj-1', workspaceId: null, selection: siblingPick }]);

  await bar.confirm();
  assert.deepEqual(cleanCalls, [{ projectId: 'proj-1', workspaceId: null, selection: siblingPick }]);

  // Switching from 全部工作目录 to a specific workspace isolates asked state and updates args.
  await bar.ask('content', { kind: 'before', before: 5_000 });
  const askedAll = states.at(-1)?.asked;
  assert.ok(askedAll);
  const onlyWsB = runScopeKey({ projectId: 'proj-1', workspaceId: 'ws-b' });
  bar.attach(onlyWsB);
  assert.equal(states.at(-1)?.asked, undefined);
  await bar.confirm(askedAll);
  assert.equal(cleanCalls.length, 1, 'stale all-workspace dialog must not execute after switching to single workspace');

  await bar.ask('content', siblingPick);
  assert.deepEqual(previewCalls.at(-1), { projectId: 'proj-1', workspaceId: 'ws-b', selection: siblingPick });
});
