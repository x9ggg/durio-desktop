import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ApprovalAnswer, ApprovalState, ApprovalView, ToolCallView, WorkspaceRules } from '@durio/protocol';
import {
  accessFact,
  answerLine,
  canRevoke,
  decision,
  describeApproval,
  restartNote,
  revokeLine,
  rulesView,
} from './approvalView.ts';

const approval = (state: ApprovalState, over: Partial<ApprovalView> = {}): ApprovalView => ({
  id: 'ap-1',
  runId: 'run-1',
  toolCallId: 'tc-1',
  command: 'cat ../outside/secret.txt',
  resources: [{ requested: '../outside', resolved: '/real/outside', action: 'write' }],
  purpose: 'read the secret',
  ruleVersion: 2,
  requestedAt: 0,
  expiresAt: 600_000,
  state,
  ...over,
});

const tool = (over: Partial<ToolCallView> = {}): ToolCallView => ({
  id: 'tc-1',
  seq: 1,
  providerCallId: 'call_1|fc',
  modelCallId: 'call_1',
  tool: 'bash',
  command: 'cat ../outside/secret.txt',
  workspaceRoot: '/ws',
  executor: 'executionSupervisor',
  supervisorPid: null,
  grant: null,
  access: [],
  proposedBy: 'mr-1',
  resultRequestId: null,
  state: { state: 'running' },
  stopRequested: false,
  hostStop: null,
  processLeader: null,
  collection: null,
  requestedAt: 0,
  endedAt: null,
  outputBytes: null,
  ...over,
});

const grant = { readWrite: ['/ws'], readOnly: [], home: '/Users/u', denied: [], machServices: [], listen: [] };

test('a waiting approval shows the actual resources, purpose, run, deadline and rule version, and can be answered', () => {
  const shown = describeApproval(approval({ state: 'pending' }), [tool()]);

  assert.equal(shown.tone, 'active');
  assert.equal(shown.label, '等你确认 · 越界访问');
  assert.equal(shown.open, true);
  assert.deepEqual(shown.resources, ['读写 · /real/outside（声明为 ../outside）']);
  assert.equal(shown.purpose, '模型给出的用途（只作说明，不构成授权）：read the secret');
  assert.deepEqual(shown.facts, [
    ['Run', 'run-1'],
    ['命令', 'cat ../outside/secret.txt'],
    ['请求于', new Date(0).toISOString()],
    ['期限', `${new Date(600_000).toISOString()}（到时没有答复即超时，原操作不执行）`],
    ['规则版本', 'Workspace 规则 v2'],
  ]);
  const same = describeApproval(
    approval({ state: 'pending' }, { purpose: '', resources: [{ requested: '/x', resolved: '/x', action: 'read' }] }),
    [],
  );
  assert.deepEqual(same.resources, ['只读＋执行 · /x']);
  const port = describeApproval(
    approval(
      { state: 'pending' },
      { resources: [{ requested: 'localhost:5173', resolved: 'localhost:5173', action: 'listen' }] },
    ),
    [],
  );
  assert.deepEqual(port.resources, ['入站监听（仅此端口，至 Run 结束） · localhost:5173'], '票 65');
  assert.equal(same.purpose, '模型给出的用途（只作说明，不构成授权）：未说明');
});

test('an answered, expired or stale approval shows its real state and can no longer be answered', () => {
  const cases: [ApprovalState, ToolCallView | undefined, string, string][] = [
    [{ state: 'denied', decidedAt: 1 }, undefined, 'err', '已拒绝 · 原操作未执行'],
    [{ state: 'expired', endedAt: 1 }, undefined, 'err', '已超时 · 原操作未执行'],
    [
      { state: 'stale', endedAt: 1, detail: 'Run 已结束，命令未执行' },
      undefined,
      'err',
      '这条审批已失效 · Run 已结束，命令未执行',
    ],
    [
      { state: 'revoked', decidedAt: 1, revokedAt: 2 },
      tool({ supervisorPid: 7 }),
      'err',
      '已撤销 · 之后的命令不再获得这些资源，依赖它的在途命令已要求停止',
    ],
    [{ state: 'approved', decidedAt: 1, savedAsRule: false }, tool(), 'active', '已批准 · 等待交出 · 只在本 Run 有效'],
    [
      { state: 'approved', decidedAt: 1, savedAsRule: true },
      tool({ supervisorPid: 7 }),
      'ok',
      '已批准 · 已生效 · 已保存为 Workspace 规则',
    ],
    [
      { state: 'approved', decidedAt: 1, savedAsRule: false },
      tool({ state: { state: 'exited', exitCode: 0, signal: null } }),
      'ok',
      '已批准 · 已生效 · 只在本 Run 有效',
    ],
    [
      { state: 'approved', decidedAt: 1, savedAsRule: false },
      tool({ state: { state: 'notStarted', detail: '声明的资源 ../outside 已变化' } }),
      'err',
      '已批准 · 原操作未执行：声明的资源 ../outside 已变化 · 只在本 Run 有效',
    ],
  ];
  const unread = describeApproval(approval({ state: 'approved', decidedAt: 1, savedAsRule: false }), []);
  assert.deepEqual([unread.tone, unread.label], ['active', '已批准 · 只在本 Run 有效'], 'no claim without the record');
  for (const [state, call, tone, label] of cases) {
    const shown = describeApproval(approval(state), call ? [tool({ id: 'other' }), call] : []);
    assert.deepEqual([shown.tone, shown.label, shown.open], [tone, label, false], label);
  }
});

test('an answer is sent as the decision the user chose, and the host reply says whether it took effect', () => {
  assert.deepEqual(decision('approve', true), { kind: 'approve', saveAsRule: true });
  assert.deepEqual(decision('approve', false), { kind: 'approve', saveAsRule: false });
  assert.deepEqual(decision('deny', true), { kind: 'deny' });

  const reply = (kind: ApprovalAnswer['kind'], state: ApprovalState) =>
    answerLine({ kind, approval: approval(state) } as ApprovalAnswer);
  assert.deepEqual(reply('applied', { state: 'denied', decidedAt: 1 }), { tone: 'ok', text: '答复已记录并生效' });
  assert.deepEqual(reply('repeated', { state: 'denied', decidedAt: 1 }), {
    tone: 'ok',
    text: '这条答复此前已生效，不会重复执行',
  });
  assert.deepEqual(reply('refused', { state: 'stale', endedAt: 1, detail: 'Run 已结束' }), {
    tone: 'err',
    text: '答复未生效：这条审批已失效 · Run 已结束',
  });
  assert.deepEqual(reply('refused', { state: 'approved', decidedAt: 1, savedAsRule: false }), {
    tone: 'err',
    text: '答复未生效：已有不同的答复（已批准）',
  });
  assert.equal(reply('refused', { state: 'denied', decidedAt: 1 }).text, '答复未生效：已有不同的答复（已拒绝）');
  assert.equal(reply('refused', { state: 'expired', endedAt: 1 }).text, '答复未生效：已超时 · 原操作未执行');
  assert.equal(reply('refused', { state: 'pending' }).text, '答复未生效：审批仍在等待');
});

test('a command shows the access granted beyond the default scope and where each came from', () => {
  assert.equal(accessFact(tool()), '无（只有 Workspace 与登记的工具链）');
  assert.equal(
    accessFact(
      tool({
        access: [
          { path: '/real/outside', action: 'write', source: { kind: 'approval', approvalId: 'ap-1' } },
          { path: '/real/cache', action: 'read', source: { kind: 'rule', ruleId: 3, ruleVersion: 2 } },
        ],
      }),
    ),
    '读写 /real/outside（本 Run 的批准 ap-1）；只读＋执行 /real/cache（Workspace 规则 #3 · v2）',
  );
});

test('a running command whose run gained access after it started is marked as needing a restart for it', () => {
  const approved = approval({ state: 'approved', decidedAt: 5, savedAsRule: false }, { id: 'ap-2' });
  const running = tool({ supervisorPid: 7, grant });
  const note = '本 Run 的授权在此命令启动后扩大：它仍按启动时的边界运行，新授权待重启生效';

  assert.equal(restartNote(running, [approved]), note);
  const ownApproval = { path: '/real/outside', action: 'write', source: { kind: 'approval', approvalId: 'ap-2' } };
  assert.equal(restartNote(tool({ ...running, access: [ownApproval as never] }), [approved]), '');
  const otherApproval = { ...ownApproval, source: { kind: 'approval', approvalId: 'ap-1' } };
  assert.equal(
    restartNote(tool({ ...running, access: [otherApproval as never] }), [approved]),
    note,
    'an earlier approval in its boundary does not cover a later one',
  );
  assert.equal(restartNote(running, [approval({ state: 'denied', decidedAt: 5 })]), '');
  assert.equal(restartNote(tool({ grant: null }), [approved]), '', 'not handed over yet: it will get the new grant');
  assert.equal(
    restartNote(tool({ ...running, state: { state: 'exited', exitCode: 0, signal: null } }), [approved]),
    '',
    'an ended command needs no restart',
  );
});

test('saved workspace rules show their version and whether each still applies', () => {
  assert.deepEqual(rulesView(undefined), { title: 'Workspace 规则', lines: [] });
  assert.deepEqual(rulesView({ version: 0, rules: [] }), {
    title: 'Workspace 规则 · v0',
    lines: [{ tone: 'ok', text: '没有保存的规则：越界访问逐 Run 批准', ruleId: null }],
  });
  const rules: WorkspaceRules = {
    version: 2,
    rules: [
      {
        id: 1,
        path: '/real/outside',
        action: 'write',
        purpose: 'p',
        approvalId: 'a',
        savedAt: 0,
        problem: null,
        disabled: null,
      },
      {
        id: 2,
        path: '/real/old',
        action: 'read',
        purpose: 'q',
        approvalId: 'b',
        savedAt: 0,
        problem: '路径现在解析到 /x',
        disabled: null,
      },
    ],
  };
  assert.deepEqual(rulesView(rules), {
    title: 'Workspace 规则 · v2',
    lines: [
      { tone: 'ok', text: '#1 读写 /real/outside · p', ruleId: 1 },
      { tone: 'err', text: '#2 只读＋执行 /real/old · q · 未通过重验，不生效：路径现在解析到 /x', ruleId: 2 },
    ],
  });
});

test('票 116: a rule disabled after a snapshot restore says so and offers re-enabling it, and only it', () => {
  const rule = { path: '/real/outside', action: 'write', purpose: 'p', approvalId: 'a', savedAt: 0 } as const;
  const shown = rulesView({
    version: 4,
    rules: [
      { ...rule, id: 1, problem: null, disabled: 'snapshotRestore' },
      { ...rule, id: 2, problem: null, disabled: null },
    ],
  });

  assert.deepEqual(shown.lines, [
    { tone: 'err', text: '#1 读写 /real/outside · p · 快照恢复后已停用', ruleId: 1, reEnable: true },
    { tone: 'ok', text: '#2 读写 /real/outside · p', ruleId: 2 },
  ]);
});

test('票 59: only an approval in force, in a run that still runs, can be revoked, and the reply says what happened', () => {
  const approved = approval({ state: 'approved', decidedAt: 1, savedAsRule: false });
  const running = { state: 'running' } as const;
  assert.equal(canRevoke(approved, running), true);
  assert.equal(canRevoke(approved, { state: 'accepted' }), true);
  assert.equal(canRevoke(approved, { state: 'completed' }), false, 'nothing left to narrow');
  assert.equal(canRevoke(approval({ state: 'pending' }), running), false, 'a waiting one is denied, not revoked');
  assert.equal(canRevoke(approval({ state: 'revoked', decidedAt: 1, revokedAt: 2 }), running), false);

  const revoked = approval({ state: 'revoked', decidedAt: 1, revokedAt: 2 });
  assert.deepEqual(revokeLine({ kind: 'applied', approval: revoked }), {
    tone: 'ok',
    text: '已撤销：之后的命令不再获得这些资源，依赖它的在途命令已要求停止',
  });
  assert.deepEqual(revokeLine({ kind: 'repeated', approval: revoked }), { tone: 'ok', text: '此前已撤销' });
  assert.deepEqual(revokeLine({ kind: 'refused', approval: approval({ state: 'denied', decidedAt: 1 }) }), {
    tone: 'err',
    text: '没有撤销：已拒绝 · 原操作未执行',
  });
  assert.deepEqual(answerLine({ kind: 'refused', approval: revoked }), {
    tone: 'err',
    text: '答复未生效：已撤销 · 之后的命令不再获得这些资源，依赖它的在途命令已要求停止',
  });
});

test('票 66: a keep asks to keep one server as a background job, says what the job will hold, and is never saved as a rule', () => {
  const terms = '实例 i1 · 作业将持有的授权：默认范围＋listen localhost:5173 · 占用：端口 5173、Workspace 写入归属';
  const keep = approval(
    { state: 'pending' },
    { command: 'dev_server keep i1', resources: [{ requested: 'i1', resolved: terms, action: 'keep' }] },
  );
  const shown = describeApproval(keep, []);
  assert.equal(shown.label, '等你确认 · 保留为后台作业');
  assert.deepEqual(shown.resources, [
    `保留为后台作业（不随本 Run 结束，停止或撤销本批准时收束） · ${terms}（声明为 i1）`,
  ]);
  assert.equal(shown.savable, false, 'a keep is only for this one server');
  assert.equal(describeApproval(approval({ state: 'pending' }), []).savable, true);
  assert.equal(
    describeApproval(approval({ state: 'approved', decidedAt: 1, savedAsRule: false }, { resources: keep.resources }), [
      tool({ state: { state: 'exited', exitCode: 0, signal: null } }),
    ]).label,
    '已批准 · 已生效 · 作业的授权，撤销即停止作业',
  );
});

test('评审修复 P-15: an approval of a cleaned run reads as cleaned where its content was, not as unexplained', () => {
  const shown = describeApproval(
    approval({ state: 'approved', decidedAt: 1, savedAsRule: false }, { purpose: '', command: '', resources: [] }),
    [],
    true,
  );
  assert.equal(shown.purpose, '模型给出的用途（只作说明，不构成授权）：内容已清理');
  assert.ok(
    shown.facts.some(([k, v]) => k === '命令' && v === '内容已清理'),
    JSON.stringify(shown.facts),
  );
  assert.deepEqual(shown.resources, []);
  assert.equal(
    describeApproval(approval({ state: 'pending' }, { purpose: '' }), [], false).purpose,
    '模型给出的用途（只作说明，不构成授权）：未说明',
  );
});

test("裁定 T1b: a cleaned approval keeps what kind of access it was, so a kept job still reads as the job's authority", () => {
  const kept = approval(
    { state: 'approved', decidedAt: 1, savedAsRule: false },
    { purpose: '', command: '', resources: [{ requested: '', resolved: '', action: 'keep' }] },
  );
  const shown = describeApproval(kept, [], true);
  assert.match(shown.label, /作业的授权/);
  assert.doesNotMatch(shown.label, /只在本 Run 有效/);
  assert.deepEqual(shown.resources, ['保留为后台作业（不随本 Run 结束，停止或撤销本批准时收束） · 内容已清理']);
});
