import assert from 'node:assert/strict';
import test from 'node:test';
import type {
  GitLogEntry,
  GitOperationLog,
  GitPanelAction,
  GitPanelRecord,
  GitPanelResult,
  RunSummary,
} from '@durio/protocol';
import {
  OPERATION_LOG_SCOPE,
  emptyLogView,
  followToolCallJumps,
  historyMark,
  jumpToToolCall,
  operationLogFlow,
  operationLogRows,
  revealFocused,
  toolCallJump,
  type LogView,
} from './gitOperationLogView.ts';

const A = 'aaaaaaaa11111111111111111111111111111111';
const B = 'bbbbbbbb22222222222222222222222222222222';
const C = 'cccccccc33333333333333333333333333333333';
const JAN_1 = 1704067200000;

function finished(code: number, after: GitPanelResult['after']): GitPanelResult {
  return {
    endedAt: JAN_1 + 1000,
    execution: { state: 'finished', exit: { kind: 'code', code }, collection: { state: 'collected', forced: false } },
    output: [],
    after,
    switchBlockers: [],
    switchBlockersUnread: null,
    movedFiles: false,
  };
}

function panel(id: string, action: GitPanelAction, result: GitPanelResult | null, startedAt = JAN_1): GitLogEntry {
  const record: GitPanelRecord = {
    id,
    workspaceId: 'w',
    action,
    startedAt,
    before: { branch: 'main', head: A },
    result,
  };
  return { kind: 'panel', record };
}

test('panel entries show the operation, its target, the result and HEAD before and after', () => {
  const rows = operationLogRows({
    entries: [
      panel(
        'p1',
        { kind: 'commit', message: 'Fix login\n\nlonger body' },
        finished(0, { state: 'known', position: { branch: 'main', head: B } }),
      ),
      panel(
        'p2',
        { kind: 'switchBranch', name: 'feature' },
        finished(1, { state: 'known', position: { branch: 'main', head: A } }),
        JAN_1 + 60000,
      ),
      panel('p3', { kind: 'stage', path: 'src/a.ts' }, null, JAN_1 + 120000),
    ],
    marks: [],
  });
  assert.deepEqual(rows, [
    {
      key: 'panel:p1',
      time: '2024-01-01 00:00:00 UTC',
      title: '面板 · 提交「Fix login」',
      facts: [
        ['结果', 'Git 操作已完成'],
        ['HEAD', 'main @aaaaaaaa → main @bbbbbbbb'],
      ],
    },
    {
      key: 'panel:p2',
      time: '2024-01-01 00:01:00 UTC',
      title: '面板 · 切换分支 feature',
      facts: [
        ['结果', 'Git 操作失败（退出码 1）'],
        ['HEAD', 'main @aaaaaaaa → main @aaaaaaaa'],
      ],
    },
    {
      key: 'panel:p3',
      time: '2024-01-01 00:02:00 UTC',
      title: '面板 · 暂存 src/a.ts',
      facts: [
        ['结果', 'Git 操作结果尚未记下，结局未确认'],
        ['HEAD', 'main @aaaaaaaa → 未记下'],
      ],
    },
  ]);
});

test('every panel operation is named with its target', () => {
  const actions: [GitPanelAction, string][] = [
    [{ kind: 'init' }, '面板 · 初始化 Git'],
    [{ kind: 'stage', path: 'a' }, '面板 · 暂存 a'],
    [{ kind: 'unstage', path: 'a' }, '面板 · 取消暂存 a'],
    [{ kind: 'discard', path: 'a', confirmation: 'x' }, '面板 · 放弃更改 a'],
    [{ kind: 'createBranch', name: 'topic' }, '面板 · 创建分支 topic'],
    [{ kind: 'switchBranch', name: 'topic' }, '面板 · 切换分支 topic'],
    [{ kind: 'trackBranch', remote: 'origin/topic' }, '面板 · 跟踪远端分支 origin/topic'],
    [{ kind: 'commit', message: 'Only line' }, '面板 · 提交「Only line」'],
    [{ kind: 'markResolved', path: 'a' }, '面板 · 标记为已解决 a'],
    [{ kind: 'continue' }, '面板 · 继续进行中的 Git 操作'],
    [{ kind: 'abort' }, '面板 · 中止进行中的 Git 操作'],
  ];
  const rows = operationLogRows({ entries: actions.map(([action], i) => panel(`p${i}`, action, null)), marks: [] });
  assert.deepEqual(
    rows.map((row) => row.title),
    actions.map(([, title]) => title),
  );
});

test('HEAD positions say when there was no repository, no commit, a detached HEAD or an unread end', () => {
  const entry = (before: GitPanelRecord['before'], after: GitPanelResult['after']): GitLogEntry => ({
    kind: 'panel',
    record: {
      id: 'p',
      workspaceId: 'w',
      action: { kind: 'init' },
      startedAt: JAN_1,
      before,
      result: finished(0, after),
    },
  });
  const heads = operationLogRows({
    entries: [
      entry(null, { state: 'known', position: { branch: 'main', head: null } }),
      entry({ branch: null, head: C }, { state: 'unavailable', detail: 'HEAD 损坏' }),
      entry({ branch: 'main', head: A }, { state: 'known', position: null }),
    ],
    marks: [],
  }).map((row) => row.facts[1]);
  assert.deepEqual(heads, [
    ['HEAD', '不是 Git 仓库 → main（尚无提交）'],
    ['HEAD', '游离 HEAD @cccccccc → 未采集：HEAD 损坏'],
    ['HEAD', 'main @aaaaaaaa → 不是 Git 仓库'],
  ]);
});

test('a pending process collection is not presented as a settled panel operation', () => {
  const result = finished(0, { state: 'known', position: { branch: 'main', head: B } });
  result.execution = {
    state: 'finished',
    exit: { kind: 'code', code: 0 },
    collection: { state: 'pending', running: [42], detail: '仍有 1 个成员在运行' },
  };
  const row = operationLogRows({ entries: [panel('p', { kind: 'init' }, result)], marks: [] })[0]!;
  assert.deepEqual(row.facts[0], ['结果', 'Git 命令已退出，进程收束未确认：仍有 1 个成员在运行']);
});

test('Git effects observed during a Run jump to their ToolCall and keep uncertain or uncollected states', () => {
  const rows = operationLogRows({
    entries: [
      {
        kind: 'effect',
        at: JAN_1,
        runId: 'run-1',
        toolCallId: 'tool-1',
        tool: 'bash',
        observation: {
          state: 'changed',
          effects: [{ kind: 'newCommit', sha: C }],
          attributionUncertain: true,
          startedAt: JAN_1,
          endedAt: JAN_1 + 5,
        },
      },
      {
        kind: 'effect',
        at: JAN_1 + 1000,
        runId: 'run-1',
        toolCallId: 'tool-2',
        tool: 'edit',
        observation: { state: 'notCollected', detail: '结果到达后快照读取失败：坏 HEAD' },
      },
    ],
    marks: [],
  });
  assert.deepEqual(rows, [
    {
      key: 'effect:tool-1',
      time: '2024-01-01 00:00:00 UTC',
      title: 'Run 期间 · ToolCall bash',
      facts: [
        ['Git 效果', `发生在该 ToolCall 期间：新提交 ${C}`],
        ['Git 观察范围', '不跟踪 index、stash、远端引用与仓库配置'],
        ['Git 效果归属', '归属不确定'],
      ],
      jump: { runId: 'run-1', toolCallId: 'tool-1' },
    },
    {
      key: 'effect:tool-2',
      time: '2024-01-01 00:00:01 UTC',
      title: 'Run 期间 · ToolCall edit',
      facts: [
        ['Git 效果', 'Git 效果未采集：结果到达后快照读取失败：坏 HEAD'],
        ['Git 观察范围', '不跟踪 index、stash、远端引用与仓库配置'],
      ],
      jump: { runId: 'run-1', toolCallId: 'tool-2' },
    },
  ]);
});

test('the log explains that changes made outside any Run are not recorded', () => {
  assert.match(OPERATION_LOG_SCOPE, /面板发起的操作/);
  assert.match(OPERATION_LOG_SCOPE, /Run 期间/);
  assert.match(OPERATION_LOG_SCOPE, /Run 之外由终端或外部程序造成的变化不记录/);
});

test('history commits seen during a Run carry a durio mark that jumps to the Run and ToolCall', () => {
  const marks = [
    { sha: B, runId: 'run-1', toolCallId: 'tool-1', attributionUncertain: false },
    { sha: C, runId: 'run-2', toolCallId: 'tool-9', attributionUncertain: true },
  ];
  assert.deepEqual(historyMark(B, marks), { label: 'durio', jump: { runId: 'run-1', toolCallId: 'tool-1' } });
  assert.deepEqual(historyMark(C, marks), {
    label: 'durio · 归属不确定',
    jump: { runId: 'run-2', toolCallId: 'tool-9' },
  });
  assert.equal(historyMark(A, marks), undefined, 'commits made in the panel or a terminal carry no mark');
});

test('jumping to a ToolCall selects its Run and Task in the Run list', () => {
  const runs = [
    { id: 'run-1', workspaceId: 'w1', taskId: 'task-1' },
    { id: 'run-2', workspaceId: 'w2', taskId: null },
  ] as RunSummary[];
  assert.deepEqual(toolCallJump(runs, { runId: 'run-2', toolCallId: 't' }), {
    workspaceId: 'w2',
    run: 'run-2',
    task: null,
  });
  assert.deepEqual(toolCallJump(runs, { runId: 'run-1', toolCallId: 't' }), {
    workspaceId: 'w1',
    run: 'run-1',
    task: 'task-1',
  });
  assert.equal(toolCallJump(runs, { runId: 'gone', toolCallId: 't' }), undefined);
});

test('a jump request reaches the Run list as the Run and Task to select plus the ToolCall to reveal, the Run read by its identity even when no loaded page holds it', async () => {
  const events = new EventTarget();
  const run = { id: 'run-1', workspaceId: 'w1', taskId: 'task-1' } as RunSummary;
  const asked: string[] = [];
  const read = async (runId: string) => {
    asked.push(runId);
    return runId === run.id ? run : null;
  };
  const seen: [unknown, string][] = [];
  const stop = followToolCallJumps(events, read, (picked, toolCallId) => seen.push([picked, toolCallId]));
  jumpToToolCall({ runId: 'run-1', toolCallId: 'tool-3' }, events);
  jumpToToolCall({ runId: 'unknown', toolCallId: 'tool-4' }, events);
  await new Promise((resolve) => setTimeout(resolve, 0));
  jumpToToolCall({ runId: 'run-1', toolCallId: 'tool-6' }, events);
  stop();
  jumpToToolCall({ runId: 'run-1', toolCallId: 'tool-5' }, events);
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(asked, ['run-1', 'unknown', 'run-1'], 'a read still under way when following stops selects nothing');
  assert.deepEqual(seen, [[{ workspaceId: 'w1', run: 'run-1', task: 'task-1' }, 'tool-3']]);
});

test('only the focused ToolCall card is scrolled into view', () => {
  const scrolled: unknown[] = [];
  const element = { scrollIntoView: (options: unknown) => scrolled.push(options) };
  revealFocused(false, element);
  revealFocused(true, null);
  revealFocused(true, element);
  assert.deepEqual(scrolled, [{ block: 'center' }]);
});

test('the log reads from the host, shows a failure reason without old entries, and ignores late answers', async () => {
  const entry = panel('p', { kind: 'init' }, null);
  const answers: ((log: GitOperationLog) => void)[] = [];
  const failures: ((error: unknown) => void)[] = [];
  const views: LogView[] = [];
  const flow = operationLogFlow(
    () =>
      new Promise<GitOperationLog>((resolve, reject) => {
        answers.push(resolve);
        failures.push(reject);
      }),
    (view) => views.push(view),
  );
  assert.deepEqual(emptyLogView(), { log: { entries: [], marks: [] } });
  const first = flow.refresh();
  answers[0]!({ entries: [entry], marks: [] });
  await first;
  assert.deepEqual(views.at(-1), { log: { entries: [entry], marks: [] } });
  const failed = flow.refresh();
  failures[1]!(new Error('核心库不可读'));
  await failed;
  assert.deepEqual(views.at(-1), { log: { entries: [], marks: [] }, error: 'Error: 核心库不可读' });
  const stale = flow.refresh();
  const fresh = flow.refresh();
  answers[3]!({ entries: [], marks: [] });
  await fresh;
  answers[2]!({ entries: [entry], marks: [] });
  await stale;
  assert.deepEqual(views.at(-1), { log: { entries: [], marks: [] } }, 'an older read cannot overwrite a newer one');
  const late = flow.refresh();
  flow.dispose();
  answers[4]!({ entries: [entry], marks: [] });
  await late;
  assert.deepEqual(views.at(-1), { log: { entries: [], marks: [] } }, 'nothing renders after disposal');
});
