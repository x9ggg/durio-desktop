import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ContentCleanup, RunSummary, ToolCallView, TraceErasure } from '@durio/protocol';
import {
  cleanupOutcome,
  confirmContentCleanup,
  confirmTraceErasure,
  copyChoice,
  erasureOutcome,
  skippedRuns,
  shownCommand,
} from './contentCleanupView.ts';
import { describeToolCall, runRow, traceState } from './runView.ts';
import { turnContextView } from './turnContextView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  workspaceId: 'w1',
  workspaceRoot: '/ws',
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
