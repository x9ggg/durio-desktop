import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { AdjustPlan, CheckEvidence, PlanItem, VerificationProblem, VerificationView } from '@durio/protocol';
import {
  adjustRequest,
  itemRows,
  planHeading,
  submitAdjust,
  VERIFICATION_NOTE,
  verificationProblems,
} from './verificationView.ts';

const sha = (s: string) => s.padEnd(64, '0');

const items: PlanItem[] = [
  {
    key: 'requirement',
    kind: 'requirement',
    command: null,
    necessity: 'required',
    reason: '原始需求符合度：命令 exit 0 不证明需求已覆盖，需要需求审阅或用户验收',
    sources: [{ label: 'Turn 1 输入', path: null, line: null, version: null, excerpt: 'Build a todo app' }],
    adjustment: null,
  },
  {
    key: 'script:test',
    kind: 'test',
    command: 'sh durio-check.sh',
    necessity: 'required',
    reason: 'package.json 的 test 脚本：默认必需',
    sources: [
      {
        label: 'package.json scripts.test',
        path: 'package.json',
        line: 8,
        version: { sha256: sha('abcd1234'), size: 10 },
        excerpt: '"test": vitest run',
      },
    ],
    adjustment: { version: 2, necessity: 'required', command: 'sh durio-check.sh', reason: 'run the check script' },
  },
  {
    key: 'script:lint',
    kind: 'lint',
    command: 'npm run lint',
    necessity: 'supplementary',
    reason: 'package.json 的 lint 脚本：补充检查',
    sources: [],
    adjustment: null,
  },
  {
    key: 'mentioned:e2e',
    kind: 'script',
    command: null,
    necessity: 'excluded',
    reason: 'README.md:7 提到 npm run e2e，但 package.json 没有 e2e 脚本',
    sources: [],
    adjustment: null,
  },
];

const evidence = (over: Partial<CheckEvidence> = {}): CheckEvidence => ({
  toolCallId: 'tc-1234567890',
  runId: 'run-abcdef123',
  planVersion: 2,
  itemKey: 'script:test',
  necessity: 'required',
  command: 'sh durio-check.sh',
  cwd: '/ws',
  environment: { variables: [['PATH', '/tools/bin']], tools: ['node /tools/bin/node'] },
  inputs: { blobId: sha('feedbeef'), files: 4, unreadable: [] },
  unsaved: [],
  execution: { kind: 'exited', exitCode: 1, signal: null },
  outputBlob: sha('0utput'),
  startedAt: 1_000,
  endedAt: 2_000,
  result: {
    outcome: { kind: 'assertionFailed', detail: '1 个用例失败（Tap，共 2）' },
    conclusion: 'failed',
    changedDuring: [],
    createdDuring: [],
    problems: [],
  },
  ...over,
});

const problem = (over: Partial<VerificationProblem> = {}): VerificationProblem => ({
  problem: { path: 'src/a.js', line: 2, column: 3, message: 'expected 1 item' },
  itemKey: 'script:test',
  kind: 'test',
  command: 'sh durio-check.sh',
  toolCallId: 'tc-1234567890',
  tested: { sha256: sha('cafe5678'), size: 40 },
  state: 'current',
  ...over,
});

const view = (over: Partial<VerificationView> = {}): VerificationView => ({
  taskId: 'task-12345678',
  runId: 'run-abcdef123',
  plan: {
    planId: 'p2',
    taskId: 'task-12345678',
    version: 2,
    origin: { kind: 'adjusted', itemKey: 'script:test', reason: 'run the check script' },
    createdAt: 3_000,
    items,
  },
  selection: [
    { itemKey: 'requirement', selected: true, reason: '需求符合度每次都要核对（需求审阅或用户验收）' },
    { itemKey: 'script:test', selected: true, reason: '改动涉及 src/a.js' },
    { itemKey: 'script:lint', selected: false, reason: '只改动了文档（README.md）' },
    { itemKey: 'mentioned:e2e', selected: false, reason: '已排除：…' },
  ],
  latest: [evidence()],
  problems: [problem()],
  ...over,
});

test('the heading names the task and the plan version with where it came from', () => {
  assert.match(planHeading(null), /还没有 Run/);
  assert.equal(planHeading(view()), 'Task task-123 · 计划 v2（用户调整 script:test：run the check script）');
  const discovered = view({
    plan: { ...view().plan!, version: 1, origin: { kind: 'discovered', turnId: 't1' } },
  });
  assert.equal(planHeading(discovered), 'Task task-123 · 计划 v1（受理 Turn 时由宿主发现）');
  assert.match(planHeading(view({ plan: null })), /没有 Verification Plan/);
  assert.match(VERIFICATION_NOTE, /不需要审批/);
  assert.match(VERIFICATION_NOTE, /不能改变权限或验收规则/);
  assert.match(VERIFICATION_NOTE, /exit 0 不证明需求已覆盖/);
});

test('each item shows its sources, necessity, selection, adjustment and latest evidence', () => {
  assert.deepEqual(itemRows(null), []);
  assert.deepEqual(itemRows(view({ plan: null })), []);
  const rows = itemRows(view());
  assert.deepEqual(
    rows.map((r) => [r.key, r.kind, r.command, r.necessity]),
    [
      ['requirement', '需求符合度', '没有命令（需求审阅或用户验收）', '必需'],
      ['script:test', '测试', 'sh durio-check.sh', '必需'],
      ['script:lint', 'Lint', 'npm run lint', '补充'],
      ['mentioned:e2e', '脚本', '没有可执行的命令', '排除'],
    ],
  );
  const [requirement, test_, lint] = rows;
  assert.deepEqual(requirement!.sources, ['Turn 1 输入 · Build a todo app']);
  assert.equal(requirement!.evidence.conclusion, '未验证');
  assert.match(requirement!.evidence.outcome, /exit 0 不证明需求覆盖/);
  assert.deepEqual(test_!.sources, ['package.json:8 @abcd1234 · package.json scripts.test · "test": vitest run']);
  assert.equal(test_!.selection, '选入：改动涉及 src/a.js');
  assert.equal(test_!.adjustment, 'v2 用户调整：必需，命令 sh durio-check.sh（run the check script）');
  assert.deepEqual(
    [test_!.evidence.conclusion, test_!.evidence.tone, test_!.evidence.outcome],
    ['失败', 'err', '断言失败或规则违反：1 个用例失败（Tap，共 2）'],
  );
  assert.equal(test_!.evidence.facts, '退出码 1 · 计划 v2 · Run run-abcd · ToolCall tc-12345 · 被测输入 4 个文件');
  assert.equal(lint!.selection, '未选：只改动了文档（README.md）');
  assert.deepEqual([lint!.evidence.conclusion, lint!.evidence.outcome], ['未验证', '还没有检查证据']);
});

test('outcomes keep infrastructure, missing output, zero tests and required skips apart from a pass', () => {
  const outcome = (result: CheckEvidence['result'], execution?: CheckEvidence['execution']) =>
    itemRows(view({ latest: [evidence({ result, ...(execution && { execution }) })] }))[1]!.evidence;
  const base = { changedDuring: [], createdDuring: [], problems: [] };
  const cases: [CheckEvidence['result'], string, string][] = [
    [{ ...base, outcome: { kind: 'passed', counts: null }, conclusion: 'passed' }, '通过', '通过：只有退出码作依据'],
    [
      {
        ...base,
        outcome: { kind: 'passed', counts: { format: 'vitest', passed: 3, failed: 0, skipped: 1, total: 4 } },
        conclusion: 'passed',
      },
      '通过',
      '通过：vitest 报告 通过 3／失败 0／跳过 1（共 4）',
    ],
    [
      { ...base, outcome: { kind: 'infrastructureFailed', detail: '退出码 127' }, conclusion: 'unverified' },
      '未验证',
      '基础设施失败：退出码 127',
    ],
    [
      { ...base, outcome: { kind: 'missingOutput', detail: '没有输出' }, conclusion: 'unverified' },
      '未验证',
      '缺输出：没有输出',
    ],
    [
      { ...base, outcome: { kind: 'zeroTests', detail: '0 个用例' }, conclusion: 'unverified' },
      '未验证',
      '零测试：0 个用例',
    ],
    [
      { ...base, outcome: { kind: 'requiredSkip', skipped: 2 }, conclusion: 'unverified' },
      '未验证',
      '必需项有 2 个用例跳过',
    ],
  ];
  for (const [result, conclusion, text] of cases) {
    const cell = outcome(result);
    assert.deepEqual([cell.conclusion, cell.outcome], [conclusion, text]);
  }
  const signal = outcome(cases[2]![0], { kind: 'exited', exitCode: 137, signal: 9 });
  assert.match(signal.facts, /^信号 9/);
  const notStarted = outcome(cases[2]![0], { kind: 'notStarted', detail: '监督器不可用' });
  assert.match(notStarted.facts, /^未执行：监督器不可用/);
});

test('unsaved buffers and inputs that changed during the check are spelled out', () => {
  const row = itemRows(
    view({
      latest: [
        evidence({
          unsaved: ['src/a.js'],
          inputs: { blobId: sha('feed'), files: 4, unreadable: ['secret.bin'] },
          result: {
            outcome: { kind: 'passed', counts: null },
            conclusion: 'unverified',
            changedDuring: ['src/a.js'],
            createdDuring: ['dist/out.js'],
            problems: [],
          },
        }),
      ],
    }),
  )[1]!;
  assert.equal(row.evidence.conclusion, '未验证');
  assert.deepEqual(row.evidence.notes, [
    '检查时有未保存缓冲：src/a.js；证据只覆盖磁盘版本',
    '检查期间被测输入改变：src/a.js；实际覆盖的版本不确定',
    '检查期间新出现：dist/out.js',
    '读不到、未列入被测输入：secret.bin',
  ]);
});

test('problems name their command and tested version, and only current ones count in the badge', () => {
  const panel = verificationProblems(
    view({
      problems: [
        problem(),
        problem({ problem: { path: 'src/b.ts', line: 4, column: null, message: 'x' }, state: 'changed' }),
        problem({ problem: { path: 'src/c.ts', line: 1, column: 1, message: 'y' }, state: 'removed', tested: null }),
        problem({ problem: { path: 'src/d.ts', line: 9, column: 2, message: 'z' }, state: 'unsaved' }),
      ],
    }),
  );
  assert.equal(panel.heading, '问题 · 验证输出');
  assert.equal(panel.badge, 1);
  assert.match(panel.note, /不是持续运行的语言服务/);
  assert.deepEqual(
    panel.items.map((i) => [i.where, i.message, i.source, i.state, i.stale]),
    [
      ['src/a.js:2:3', 'expected 1 item', '测试 · sh durio-check.sh · 被测版本 cafe5678', '当前', false],
      ['src/b.ts:4', 'x', '测试 · sh durio-check.sh · 被测版本 cafe5678', '文件其后已变（过期）', true],
      ['src/c.ts:1:1', 'y', '测试 · sh durio-check.sh · 被测版本 未知', '文件已删除（过期）', true],
      ['src/d.ts:9:2', 'z', '测试 · sh durio-check.sh · 被测版本 cafe5678', '有未保存缓冲（与被测版本可能不同）', true],
    ],
  );
  assert.deepEqual(panel.items[0]!.at, { line: 2, column: 3, version: { sha256: sha('cafe5678'), size: 40 } });
  assert.deepEqual(panel.items[1]!.at, { line: 4, column: 1, version: { sha256: sha('cafe5678'), size: 40 } });
  assert.deepEqual(verificationProblems(null).items, []);
  assert.deepEqual(
    panel.items.map((i) => i.color),
    ['text-body', 'text-muted', 'text-muted', 'text-muted'],
  );
});

test('an adjustment is based on the version shown and needs a reason', () => {
  assert.deepEqual(
    adjustRequest(view(), 'script:lint', { necessity: 'excluded', command: ' ', reason: 'broken upstream' }),
    {
      taskId: 'task-12345678',
      basedOn: 2,
      itemKey: 'script:lint',
      necessity: 'excluded',
      command: null,
      reason: 'broken upstream',
    },
  );
  assert.deepEqual(
    adjustRequest(view(), 'script:lint', { necessity: 'required', command: ' npm run lint:ci ', reason: 'x' }),
    {
      taskId: 'task-12345678',
      basedOn: 2,
      itemKey: 'script:lint',
      necessity: 'required',
      command: 'npm run lint:ci',
      reason: 'x',
    },
  );
  assert.deepEqual(adjustRequest(view(), 'script:lint', { necessity: 'excluded', command: '', reason: '  ' }), {
    error: '调整需要理由',
  });
  assert.deepEqual(
    adjustRequest(view({ plan: null }), 'script:lint', { necessity: 'excluded', command: '', reason: 'x' }),
    {
      error: '还没有 Verification Plan',
    },
  );
});

test('submitting an adjustment shows why it was not made and nothing once the host adjusted', async () => {
  const sent: AdjustPlan[] = [];
  const host = (kind: 'adjusted' | 'refused') => async (request: AdjustPlan) => {
    sent.push(request);
    return kind === 'refused'
      ? ({ kind, reason: '计划已有新版本 v3' } as const)
      : ({ kind, plan: view().plan! } as const);
  };
  const form = { necessity: 'excluded' as const, command: '', reason: 'broken upstream' };
  assert.equal(await submitAdjust(host('adjusted'), view(), 'script:lint', form), undefined);
  assert.equal(await submitAdjust(host('refused'), view(), 'script:lint', form), '计划已有新版本 v3');
  assert.equal(await submitAdjust(host('adjusted'), view(), 'script:lint', { ...form, reason: '' }), '调整需要理由');
  assert.equal(await submitAdjust(host('adjusted'), null, 'script:lint', form), '还没有 Verification Plan');
  assert.equal(sent.length, 2, 'nothing is sent without a plan or a reason');
});
