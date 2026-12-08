import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  AdjustPlan,
  CheckEvidence,
  DecisionOutcome,
  ItemJudgment,
  PlanItem,
  RepairState,
  TaskOutcome,
  TaskResult,
  TaskResults,
  VerificationProblem,
  VerificationView,
  VerifyReport,
} from '@durio/protocol';
import {
  adjustRequest,
  crossWorkspaceEvidenceRows,
  decisionForms,
  decisionRequest,
  itemRows,
  planHeading,
  repairView,
  resultRate,
  REPORT_NOTE,
  reportView,
  splitVerificationItems,
  submitAdjust,
  submitDecision,
  VERIFICATION_NOTE,
  verificationProblems,
  verifyReportSummary,
  type ReportRow as ReportRowT,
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

const idle: RepairState = {
  startedAt: null,
  limit: { rounds: 3, minutes: 30, modelRequests: 20 },
  used: { rounds: 0, minutes: 0, modelRequests: 0 },
  stalled: 0,
  stop: null,
  grants: [],
};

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
  report: null,
  repair: idle,
  acceptances: [],
  ...over,
});

test('the heading names the task and the plan version with where it came from', () => {
  assert.match(planHeading(null), /还没有 Run/);
  assert.equal(planHeading(view()), 'Task task-123 · 计划 v2（用户调整 script:test：run the check script）');
  const discovered = view({
    plan: { ...view().plan!, version: 1, origin: { kind: 'discovered', turnId: 't1' } },
  });
  assert.equal(planHeading(discovered), 'Task task-123 · 计划 v1（受理 Turn 时由宿主发现）');
  const erased = view({ plan: { ...view().plan!, version: 1, origin: { kind: 'discovered', turnId: null } } });
  assert.equal(planHeading(erased), 'Task task-123 · 计划 v1（自动发现（来源 Turn 已彻底清除））', '票 130');
  assert.match(planHeading(view({ plan: null })), /没有 Verification Plan/);
  assert.match(VERIFICATION_NOTE, /不需要审批/);
  assert.match(VERIFICATION_NOTE, /不能改变权限或验收规则/);
  assert.match(VERIFICATION_NOTE, /exit 0 不证明需求已覆盖/);
});

test('each item shows its sources, necessity, selection, adjustment and latest evidence', () => {
  assert.deepEqual(itemRows(null), []);
  assert.deepEqual(itemRows(view({ plan: null })), []);
  const failed = 'ToolCall tc-12345 的结果「断言失败」：被测输入、方法与工具链未变，仍适用';
  const rows = itemRows(
    view({
      report: report({
        conclusion: 'failed',
        items: [
          judgment({ itemKey: 'script:test', conclusion: 'failed', basis: failed }),
          judgment({
            itemKey: 'script:lint',
            kind: 'lint',
            conclusion: 'unverified',
            basis: '尚未检查',
            evidence: null,
          }),
        ],
      }),
    }),
  );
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
    ['失败', 'err', failed],
  );
  assert.equal(
    test_!.evidence.facts,
    '采用的证据：断言失败或规则违反：1 个用例失败（Tap，共 2） · 退出码 1 · 计划 v2 · Run run-abcd · ToolCall tc-12345 · 被测输入 4 个文件',
  );
  assert.equal(lint!.selection, '未选：只改动了文档（README.md）');
  assert.deepEqual(
    [lint!.evidence.conclusion, lint!.evidence.outcome, lint!.evidence.facts],
    ['未验证', '尚未检查', ''],
  );
});

test('outcomes keep infrastructure, missing output, zero tests and required skips apart from a pass', () => {
  const outcome = (result: CheckEvidence['result'], execution?: CheckEvidence['execution']) =>
    itemRows(
      view({
        latest: [evidence({ result, ...(execution && { execution }) })],
        report: report({ items: [judgment({ conclusion: result.conclusion })] }),
      }),
    )[1]!.evidence;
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
    assert.equal(cell.conclusion, conclusion);
    assert.equal(cell.facts.split(' · ')[0], `采用的证据：${text}`);
  }
  const signal = outcome(cases[2]![0], { kind: 'exited', exitCode: 137, signal: 9 });
  assert.equal(signal.facts.split(' · ')[1], '信号 9');
  const notStarted = outcome(cases[2]![0], { kind: 'notStarted', detail: '监督器不可用' });
  assert.equal(notStarted.facts.split(' · ')[1], '未执行：监督器不可用');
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
      report: report({ conclusion: 'unverified', items: [judgment({ conclusion: 'unverified' })] }),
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

test('an adjustment preserves exact command bytes, uses the version shown and needs a reason', () => {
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
  const command = 'echo checked; test -f file\\ ';
  assert.deepEqual(adjustRequest(view(), 'script:lint', { necessity: 'required', command, reason: 'x' }), {
    taskId: 'task-12345678',
    basedOn: 2,
    itemKey: 'script:lint',
    necessity: 'required',
    command,
    reason: 'x',
  });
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

// —— 票 68：VerifyReport、修复预算与用户决定 ——

const judgment = (over: Partial<ItemJudgment> = {}): ItemJudgment => ({
  itemKey: 'script:test',
  kind: 'test',
  necessity: 'required',
  conclusion: 'passed',
  basis: 'ToolCall tc-12345 的结果「通过」：被测输入、方法与工具链未变，仍适用',
  evidence: 'tc-1234567890',
  evidenceErased: false,
  stale: [],
  held: null,
  ...over,
});

const report = (over: Partial<VerifyReport> = {}): VerifyReport => ({
  planVersion: 2,
  conclusion: 'passed',
  items: [
    judgment({ itemKey: 'requirement', kind: 'requirement', basis: '用户确认：tried it', evidence: 'c1' }),
    judgment(),
  ],
  gaps: [],
  unsaved: [],
  judgedAt: 5_000,
  ...over,
});

const stale = report({
  conclusion: 'unverified',
  gaps: ['requirement', 'script:test'],
  unsaved: ['src/a.js'],
  items: [
    judgment({
      itemKey: 'requirement',
      kind: 'requirement',
      conclusion: 'unverified',
      basis: '待需求审阅或用户验收：命令 exit 0 与测试通过都不证明需求已覆盖',
      evidence: null,
    }),
    judgment({
      conclusion: 'unverified',
      basis: '最近的证据（ToolCall tc-12345）已不适用于当前对象，需要重新检查',
      evidence: null,
      stale: ['相关输入已变：文件 src/a.js', '恢复改写了 src/a.js：恢复生成的新版本须重新判断，不继承旧结果'],
      held: null,
    }),
    judgment({
      itemKey: 'script:lint',
      kind: 'lint',
      necessity: 'supplementary',
      conclusion: 'failed',
      basis: 'ToolCall tc-99 的结果「断言失败：2 个问题」：被测输入、方法与工具链未变，仍适用',
      held: 'durio 没有运行这一检查：这一检查在相同的被测输入、方法与工具链上已经得出「断言失败」。下一步：先修改相关输入，再复验',
    }),
  ],
});

test('requirement plan rows follow the current confirmation judgment and its invalidation reasons', () => {
  const confirmed = judgment({
    itemKey: 'requirement',
    kind: 'requirement',
    basis: '用户确认：tried the requested behavior',
    evidence: 'confirmation-12345678',
  });
  const waiting = judgment({
    itemKey: 'requirement',
    kind: 'requirement',
    conclusion: 'unverified',
    basis: '待需求审阅或用户验收：命令 exit 0 与测试通过都不证明需求已覆盖',
    evidence: null,
  });
  const changed = {
    ...waiting,
    basis: '用户确认已不适用于当前对象，需要重新验收',
    stale: ['需求已变：当前需求来源与确认时不同', '相关输入已变：文件 src/a.js'],
  };
  for (const [current, conclusion, facts, notes] of [
    [confirmed, '通过', '用户确认 confirma', []],
    [waiting, '未验证', '', []],
    [
      changed,
      '未验证',
      '',
      ['证据已失效：需求已变：当前需求来源与确认时不同', '证据已失效：相关输入已变：文件 src/a.js'],
    ],
  ] as const) {
    const shown = view({
      report: report({
        conclusion: current.conclusion,
        gaps: current.conclusion === 'passed' ? [] : ['requirement'],
        items: [judgment(), current],
      }),
      latest: [
        evidence({
          execution: { kind: 'exited', exitCode: 0, signal: null },
          result: { ...evidence().result, conclusion: 'passed', outcome: { kind: 'passed', counts: null } },
        }),
      ],
    });
    const cell = itemRows(shown)[0]!.evidence;
    assert.equal(cell.conclusion, conclusion, 'the requirement plan row must show the current confirmation judgment');
    assert.equal(cell.tone, current.conclusion === 'passed' ? 'ok' : 'active');
    assert.equal(cell.outcome, current.basis, 'show the host basis, including the actual confirmation note');
    assert.equal(cell.facts, facts, 'a confirmation is identified separately from a command ToolCall');
    assert.deepEqual(cell.notes, notes, 'preserve each current invalidation reason');
    const reportRow = reportView(shown).rows.find((row) => row.key === 'requirement')!;
    assert.equal(cell.conclusion, reportRow.conclusion);
    assert.equal(cell.outcome, reportRow.basis);
    assert.deepEqual(cell.notes, reportRow.stale);
  }
});

test('requirement plan rows without a current judgment do not infer confirmation from a passing command', () => {
  const passed = evidence({
    execution: { kind: 'exited', exitCode: 0, signal: null },
    result: { ...evidence().result, conclusion: 'passed', outcome: { kind: 'passed', counts: null } },
  });
  for (const current of [null, report({ items: [judgment()] })]) {
    const rows = itemRows(view({ report: current, latest: [passed] }));
    assert.equal(rows[0]!.evidence.conclusion, '未验证');
    assert.match(rows[0]!.evidence.outcome, /需要需求审阅或用户验收；exit 0 不证明需求覆盖/);
    assert.equal(rows[0]!.evidence.facts, '');
    assert.deepEqual(rows[0]!.evidence.notes, []);
    assert.equal(
      rows[1]!.evidence.conclusion,
      current ? '通过' : '未判断',
      'a command row shows only the host judgment',
    );
    assert.match(
      rows[1]!.evidence.facts,
      /通过：只有退出码作依据 · 退出码 0 · 计划 v2 · Run run-abcd · ToolCall tc-12345/,
    );
  }
});

test('a command plan row whose passing evidence is stale under the current plan shows the current verdict, not 通过', () => {
  // 原生 60014fae：计划 v3 改用 `npm test -- --run "a b"` 后，VerifyReport 判 test 证据已失效，计划行却仍绿「通过 · 计划 v2」。
  const adjusted = view({
    plan: {
      ...view().plan!,
      version: 3,
      items: items.map((i) => (i.key === 'script:test' ? { ...i, command: 'npm test -- --run "a b"' } : i)),
    },
    latest: [
      evidence({
        command: 'npm run test',
        execution: { kind: 'exited', exitCode: 0, signal: null },
        result: {
          ...evidence().result,
          conclusion: 'passed',
          outcome: { kind: 'passed', counts: { format: 'vitest', passed: 16, failed: 0, skipped: 0, total: 16 } },
        },
      }),
    ],
    report: report({
      planVersion: 3,
      conclusion: 'unverified',
      gaps: ['script:test'],
      items: [
        judgment({ itemKey: 'requirement', kind: 'requirement', basis: '用户确认：tried it', evidence: 'c1' }),
        judgment({
          conclusion: 'unverified',
          basis: '最近的证据（ToolCall tc-12345）已不适用于当前对象，需要重新检查',
          evidence: null,
          stale: ['检查方法已变：证据运行的是 `npm run test`，当前计划是 `npm test -- --run "a b"`'],
        }),
      ],
    }),
  });
  const cell = itemRows(adjusted)[1]!.evidence;
  const summary = reportView(adjusted).rows.find((r) => r.key === 'script:test')!;
  assert.equal(cell.conclusion, '未验证', 'the plan row must not read as a pass once its evidence is stale');
  assert.notEqual(cell.tone, 'ok');
  assert.deepEqual([cell.conclusion, cell.tone, cell.outcome], [summary.conclusion, summary.tone, summary.basis]);
  assert.ok(cell.notes.includes(summary.stale[0]!), 'the stale reason is on the row');
  assert.match(
    cell.facts,
    /^历史证据（不计入当前结论）：通过：vitest 报告 通过 16／失败 0／跳过 0（共 16） · 退出码 0 · 计划 v2/,
  );
});

test('the report is its own verdict, separate from Run end and acceptance, and only a full pass reads as done', () => {
  assert.match(REPORT_NOTE, /Run 结束/);
  assert.match(REPORT_NOTE, /改动接受/);
  assert.match(REPORT_NOTE, /重新核对/);
  assert.equal(reportView(null).heading, 'VerifyReport：还没有 Run');
  assert.equal(reportView(view()).heading, 'VerifyReport：没有计划，无法判断完成');

  const passed = reportView(view({ report: report() }));
  assert.equal(passed.heading, 'VerifyReport（计划 v2）：全部必需条件通过');
  assert.equal(passed.tone, 'ok');
  assert.equal(passed.gaps, '');

  const failed = reportView(view({ report: report({ conclusion: 'failed', gaps: ['script:test'] }) }));
  assert.equal(failed.heading, 'VerifyReport（计划 v2）：有必需条件失败，未完成');
  assert.equal(failed.tone, 'err');
  assert.equal(failed.gaps, '未通过的必需条件：script:test');

  const unverified = reportView(view({ report: stale }));
  assert.equal(unverified.heading, 'VerifyReport（计划 v2）：有必需条件未验证，未完成');
  assert.equal(unverified.tone, 'active');
  assert.equal(unverified.gaps, '未通过的必需条件：requirement、script:test');
  assert.equal(unverified.unsaved, '有未保存缓冲：src/a.js；结论只覆盖磁盘版本');
  for (const r of [failed, unverified]) assert.doesNotMatch(r.heading, /全部必需条件通过|已完成/);
});

test('each judgment shows its conclusion, basis, why older evidence no longer applies and why a rerun is held', () => {
  const rows = reportView(view({ report: stale })).rows;
  assert.deepEqual(
    rows.map((r) => [r.key, r.label, r.conclusion, r.tone]),
    [
      ['requirement', '需求符合度 · 必需', '未验证', 'active'],
      ['script:test', '测试 · 必需', '未验证', 'active'],
      ['script:lint', 'Lint · 补充', '失败', 'err'],
    ],
  );
  const [requirement, test68, lint] = rows as [ReportRowT, ReportRowT, ReportRowT];
  assert.match(requirement.basis, /用户验收/);
  assert.deepEqual(test68.stale, [
    '证据已失效：相关输入已变：文件 src/a.js',
    '证据已失效：恢复改写了 src/a.js：恢复生成的新版本须重新判断，不继承旧结果',
  ]);
  assert.equal(test68.held, '');
  assert.match(lint.held, /^不会重跑：durio 没有运行这一检查：.*下一步/);
});

test('the repair budget shows use against the limit, why it stopped and what can be done next', () => {
  assert.equal(repairView(null).summary, '');
  const before = repairView(view());
  assert.equal(
    before.summary,
    '修复尚未开始（限额 3 轮／30 分钟／20 次 ModelRequest，按 Task 累计，不因重试或新请求重置）',
  );
  assert.equal(before.stop, '');
  assert.equal(before.canExtend, false);

  const stopped: RepairState = {
    startedAt: 1_000,
    limit: { rounds: 6, minutes: 60, modelRequests: 40 },
    used: { rounds: 2, minutes: 4, modelRequests: 9 },
    stalled: 2,
    stop: {
      kind: 'noProgress',
      reason: '连续 2 轮复验的失败没有减少',
      next: '停止重复同样的修复，说明失败原因与依据',
    },
    grants: [{ reason: 'one more try', added: { rounds: 3, minutes: 30, modelRequests: 20 }, grantedAt: 2_000 }],
  };
  const r = repairView(view({ repair: stopped }));
  assert.equal(r.summary, '修复：已用 2／6 轮 · 4／60 分钟 · 9／40 次 ModelRequest · 连续 2 轮没有进展');
  assert.equal(r.stop, '已停止：连续 2 轮复验的失败没有减少。下一步：停止重复同样的修复，说明失败原因与依据');
  assert.deepEqual(r.grants, ['用户延长 +3 轮／+30 分钟／+20 次 ModelRequest：one more try']);
  assert.equal(r.canExtend, true);
});

test('ending with gaps keeps the gaps and says it is neither a pass nor a stage waiver', () => {
  const ended = reportView(
    view({
      report: stale,
      acceptances: [
        {
          taskId: 'task-12345678',
          planVersion: 2,
          reason: 'ship the demo',
          conclusion: 'unverified',
          gaps: stale.items.slice(0, 2),
          acceptedAt: 6_000,
        },
      ],
    }),
  );
  assert.deepEqual(ended.acceptances, [
    '用户带缺口结束（计划 v2，当时结论：未验证；理由：ship the demo）。缺口：requirement、script:test。这不是 Verification 通过，也不豁免 durio 的阶段门槛。',
  ]);
  assert.equal(ended.heading, 'VerifyReport（计划 v2）：有必需条件未验证，未完成', 'the verdict is not rewritten');
  const evidenceGone = reportView(
    view({
      report: stale,
      acceptances: [
        {
          taskId: 'task-12345678',
          planVersion: 2,
          reason: 'ship the demo',
          conclusion: 'unverified',
          gaps: [{ ...stale.items[1]!, evidence: null, evidenceErased: true, stale: ['证据已彻底清除'] }],
          acceptedAt: 6_000,
        },
      ],
    }),
  );
  assert.match(evidenceGone.acceptances[0]!, /缺口：script:test。证据已彻底清除：script:test。/, '票 130');
  const proseChanged = reportView(
    view({
      report: stale,
      acceptances: [
        {
          taskId: 'task-12345678',
          planVersion: 2,
          reason: 'ship the demo',
          conclusion: 'unverified',
          gaps: [
            { ...stale.items[1]!, evidence: null, evidenceErased: true, stale: ['原检查记录已由用户移除（新文案）'] },
            { ...stale.items[0]!, evidence: null, evidenceErased: false, stale: ['证据已彻底清除'] },
          ],
          acceptedAt: 6_000,
        },
      ],
    }),
  );
  assert.match(
    proseChanged.acceptances[0]!,
    /缺口：script:test、requirement。证据已彻底清除：script:test。/,
    '票 135: conclusion comes from evidenceErased, not from matching host prose',
  );
  assert.equal(ended.canEnd, true);
  assert.equal(reportView(view({ report: report() })).canEnd, false, 'nothing to accept when all passed');
  assert.equal(ended.canConfirm, true);
  assert.equal(reportView(view({ report: report() })).canConfirm, false);
  const confirmedOnly = report({
    conclusion: 'unverified',
    gaps: ['script:test'],
    items: [report().items[0]!, judgment({ conclusion: 'unverified', evidence: null })],
  });
  assert.equal(
    reportView(view({ report: confirmedOnly })).canConfirm,
    false,
    'the requirement is already confirmed; a check is what is missing',
  );
});

test('only the decisions that hold are offered', () => {
  assert.deepEqual(decisionForms(null), []);
  assert.deepEqual(decisionForms(view({ report: report() })), [], 'all passed, repair not started');
  const started = { ...idle, startedAt: 1 };
  assert.deepEqual(
    decisionForms(view({ report: stale, repair: started })).map((f) => f.kind),
    ['confirm', 'extend', 'end'],
  );
});

test('decisions are based on the plan version shown and need text; the host refusal is shown', async () => {
  const shown = view({ report: stale });
  assert.deepEqual(decisionRequest(shown, 'end', '  ship  '), {
    taskId: 'task-12345678',
    basedOn: 2,
    reason: 'ship',
  });
  assert.deepEqual(decisionRequest(shown, 'confirm', 'tried it'), {
    taskId: 'task-12345678',
    basedOn: 2,
    itemKey: 'requirement',
    note: 'tried it',
  });
  assert.deepEqual(decisionRequest(shown, 'extend', 'known fix'), { taskId: 'task-12345678', reason: 'known fix' });
  assert.deepEqual(decisionRequest(shown, 'end', ' '), { error: '需要填写理由或说明' });
  assert.deepEqual(decisionRequest(view({ plan: null }), 'end', 'x'), { error: '还没有 Verification Plan' });

  const sent: [string, unknown][] = [];
  const send = (command: string, request: unknown): Promise<DecisionOutcome> => {
    sent.push([command, request]);
    return Promise.resolve(
      command === 'end_with_gaps' ? { kind: 'refused', reason: 'Run 仍在进行' } : { kind: 'recorded' },
    );
  };
  assert.equal(await submitDecision(send, shown, 'end', 'ship'), 'Run 仍在进行');
  assert.equal(await submitDecision(send, shown, 'confirm', 'tried it'), undefined);
  assert.equal(await submitDecision(send, shown, 'extend', 'known fix'), undefined);
  assert.equal(await submitDecision(send, null, 'extend', 'x'), '还没有 Verification Plan');
  assert.equal(await submitDecision(send, shown, 'extend', ''), '需要填写理由或说明');
  assert.deepEqual(
    sent.map(([command]) => command),
    ['end_with_gaps', 'confirm_requirement', 'extend_repair'],
  );
});

// —— 票 75：Task 结果率 ——

const task = (outcome: TaskOutcome, over: Partial<TaskResult> = {}): TaskResult => ({
  taskId: `t-${outcome}`,
  createdAt: Date.UTC(2026, 10, 1),
  runCount: 1,
  outcome,
  planVersion: outcome === 'noPlan' ? null : 1,
  endedWithGaps: false,
  ...over,
});

const results = (tasks: TaskResult[]): TaskResults => ({
  workspaceId: 'w1',
  tasks,
  judgedAt: Date.UTC(2026, 10, 6),
});

test('票 75: the result rate is passes over passes and failures, with its scope, numerator, denominator and gaps', () => {
  const rate = resultRate(
    results([
      task('passed', { taskId: 'a', runCount: 3 }),
      task('failed', { taskId: 'b', createdAt: Date.UTC(2026, 10, 3) }),
      task('passed', { taskId: 'c' }),
      task('unverified', { taskId: 'd', endedWithGaps: true }),
      task('noPlan', { taskId: 'e' }),
      task('inProgress', { taskId: 'f' }),
    ]),
  );
  assert.equal(rate.heading, 'Task 结果率：2 / 3（67%）');
  assert.equal(
    rate.scope,
    '对象：当前 Workspace 的 6 个 Task，每个 Task 计一次，不按 Run 数计 · 时间：受理于 2026-11-01T00:00:00.000Z 至 2026-11-03T00:00:00.000Z · 判断于 2026-11-06T00:00:00.000Z',
  );
  assert.equal(
    rate.basis,
    '分子：此刻 VerifyReport 通过的 Task；分母：通过或失败的 Task（Run 完成、HTTP 200 不计为通过）',
  );
  assert.deepEqual(rate.gaps, [
    '未计入分母：1 个待验证、1 个缺 Verification、1 个未完成',
    '1 个 Task 带缺口结束：仍按其结论归类，不计为通过',
  ]);
});

test('票 75: with no task that has a verdict the rate says there is no usable result, never 0% or 100%', () => {
  assert.equal(
    resultRate(results([task('unverified'), task('inProgress')])).heading,
    'Task 结果率：无可用结果（分母为 0）',
  );
  assert.equal(resultRate(results([])).heading, 'Task 结果率：无可用结果（分母为 0）');
  assert.equal(resultRate(results([])).scope, '对象：当前 Workspace 还没有 Task');
  assert.deepEqual(resultRate(results([task('failed')])).gaps, []);
  assert.equal(resultRate(results([task('failed')])).heading, 'Task 结果率：0 / 1（0%）');
  assert.equal(resultRate(null).heading, 'Task 结果率：尚未读取');
});

// —— 票 148：跨 Workspace Task 的 Verification 视图对齐 ——

test('票 148: cross-workspace VerificationView surfaces workspace labels, sibling evidence, problem workspaceIds, and project-scoped result rate', () => {
  const evA = evidence({
    toolCallId: 'tc-repo-a',
    runId: 'run-repo-a',
    workspaceId: 'wA',
    workspaceLabel: 'repo-a',
    workspaceRemoved: false,
    command: 'sh check-a.sh',
  });
  const evB = evidence({
    toolCallId: 'tc-repo-b',
    runId: 'run-repo-b',
    workspaceId: 'wB',
    workspaceLabel: 'repo-b',
    workspaceRemoved: false,
    command: 'sh check-b.sh',
    execution: { kind: 'exited', exitCode: 0, signal: null },
    result: { ...evidence().result, conclusion: 'passed', outcome: { kind: 'passed', counts: null } },
  });
  const probA: VerificationProblem = {
    itemKey: 'script:test',
    kind: 'test',
    command: 'sh check-a.sh',
    toolCallId: 'tc-repo-a',
    workspaceId: 'wA',
    workspaceLabel: 'repo-a',
    workspaceRemoved: true,
    tested: { sha256: sha('aaaa'), size: 12 },
    state: 'current',
    problem: { path: 'src/a.ts', line: 7, column: 3, message: 'assertion failed in repo-a' },
  };
  const crossView = view({
    projectId: 'p1',
    workspaceId: 'wB',
    workspaceLabel: 'repo-b',
    workspaceRemoved: false,
    latest: [evB, evA],
    problems: [probA],
    report: report({
      conclusion: 'passed',
      items: [
        judgment({ itemKey: 'requirement', kind: 'requirement', basis: '用户确认：ok', evidence: 'c1' }),
        judgment({ itemKey: 'script:test', basis: 'repo-b passed', evidence: 'tc-repo-b' }),
      ],
    }),
  });

  assert.equal(
    planHeading(crossView),
    'Task task-123 · 工作目录 repo-b · 计划 v2（用户调整 script:test：run the check script）',
  );
  const rows = itemRows(crossView);
  assert.match(rows[1]!.evidence.facts, /采用的证据：.*工作目录 repo-b.*ToolCall tc-repo-/);

  const crossRows = crossWorkspaceEvidenceRows(crossView);
  assert.equal(crossRows.length, 1);
  assert.equal(crossRows[0]!.workspaceLabel, 'repo-a');
  assert.equal(crossRows[0]!.command, 'sh check-a.sh');
  assert.match(crossRows[0]!.facts, /^历史证据（来自其他工作目录）：/);

  const probs = verificationProblems(crossView);
  assert.equal(probs.badge, 1);
  assert.equal(probs.items[0]!.where, '[repo-a（已移除）] src/a.ts:7:3');
  assert.equal(probs.items[0]!.workspaceId, 'wA');
  assert.equal(probs.items[0]!.workspaceRemoved, true);

  const projectRate = resultRate({
    projectId: 'p1',
    workspaceId: 'wB',
    tasks: [task('passed', { taskId: 't1', workspaceLabels: ['repo-a', 'repo-b'] })],
    judgedAt: Date.UTC(2026, 10, 6),
  });
  assert.equal(projectRate.heading, 'Task 结果率：1 / 1（100%）');
  assert.match(projectRate.scope, /^对象：当前项目（跨工作目录）的 1 个 Task/);
});

test('T184: verifyReportSummary counts directly from single-source report.items and splitVerificationItems separates checks from requirements', () => {
  const noRun = verifyReportSummary(null);
  assert.deepEqual(noRun, {
    passed: 0,
    failed: 0,
    unverified: 0,
    hasPlan: false,
    planVersion: null,
    verdictLabel: '还没有 Run',
    verdictTone: 'muted',
  });

  const noReport = verifyReportSummary(view({ report: null }));
  assert.equal(noReport.hasPlan, true);
  assert.equal(noReport.planVersion, 2);
  assert.equal(noReport.verdictTone, 'muted');

  const mixed = verifyReportSummary(view({ report: stale }));
  assert.equal(mixed.passed, 0);
  assert.equal(mixed.failed, 1);
  assert.equal(mixed.unverified, 2);
  assert.equal(mixed.hasPlan, true);
  assert.equal(mixed.planVersion, 2);
  assert.equal(mixed.verdictTone, 'active');

  const allPassed = verifyReportSummary(view({ report: report() }));
  assert.equal(allPassed.passed, 2);
  assert.equal(allPassed.failed, 0);
  assert.equal(allPassed.unverified, 0);
  assert.equal(allPassed.verdictTone, 'ok');

  const split = splitVerificationItems(itemRows(view({ report: stale })));
  assert.equal(split.requirements.length, 1);
  assert.equal(split.requirements[0]?.key, 'requirement');
  assert.equal(split.checks.length, 3);
});
