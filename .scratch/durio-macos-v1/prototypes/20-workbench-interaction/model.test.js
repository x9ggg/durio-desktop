// 行为测试：按票 09／10／11／14／22 的决议检查纯模型。运行：node --test model.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const M = require('./model.js');
const { SCENARIOS } = require('./scenarios.js');

const A = (id, p) => Object.assign({ id }, p || {});
const play = (actions, from) => actions.reduce((s, a) => M.reduce(s, a), from || M.initial());
const cur = (s) => s.runs[s.runs.length - 1];
const lastLog = (s) => s.log[s.log.length - 1];
const fileOf = (s, path) => { for (let i = s.batches.length - 1; i >= 0; i--) { const f = s.batches[i].files.find((x) => x.path === path); if (f) return f; } return null; };

test('打开空目录并发送任务：建立 Project／Workspace、Session／Task 与运行中的 Run，不需要 Git', () => {
  const s = play([A('openEmptyDir'), A('sendTask', { text: '从空目录创建一个 React/TypeScript 待办应用' })]);
  assert.equal(s.project.workspace.git, false);
  assert.equal(s.session.title, '从空目录创建一个 React/TypeScript 待办应用');
  assert.equal(s.task.status, 'active');
  assert.equal(cur(s).phase, 'running');
  assert.equal(s.turns.length, 1);
});

test('Agent 写入文件：先建基线与检查点，再直接落盘，文件进入待审阅', () => {
  const s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites')]);
  assert.equal(s.batches.length, 1);
  assert.equal(s.batches[0].baseline.captured, true);
  assert.equal(s.checkpoints.length, 1);
  assert.ok(s.batches[0].files.length >= 2);
  assert.ok(s.batches[0].files.every((f) => f.review === 'pending'));
  assert.ok(s.batches[0].files.every((f) => s.disk[f.path].version === f.version));
});

test('Run 正常结束不等于任务完成：Task 仍进行中，验证结果与改动接受分别表达', () => {
  const s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites'), A('agentRunsVerification', { outcome: 'mixed' }), A('runCompletes')]);
  assert.equal(cur(s).phase, 'ended');
  assert.equal(cur(s).endReason, 'completed');
  assert.equal(s.task.status, 'active');
  assert.ok(s.verification.verdict.includes('还不能算'));
  assert.equal(s.batches[0].files[0].review, 'pending');
});

test('有在途步骤时暂停：先“正在暂停”，到达边界才“已暂停”并释放写入占用；继续后重新取得', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentStartsStep'), A('pause')]);
  assert.equal(cur(s).phase, 'pausing');
  s = M.reduce(s, A('reachBoundary'));
  assert.equal(cur(s).phase, 'paused');
  assert.equal(cur(s).writerLock, false);
  s = M.reduce(s, A('resume'));
  assert.equal(cur(s).phase, 'running');
  assert.equal(cur(s).writerLock, true);
});

test('没有在途步骤时暂停立即生效', () => {
  const s = play([A('openEmptyDir'), A('sendTask'), A('pause')]);
  assert.equal(cur(s).phase, 'paused');
});

test('暂停期间批准到达：审批记为已允许，但执行保持已暂停', () => {
  const s = play([A('openEmptyDir'), A('sendTask'), A('agentAsksPermission'), A('pause'), A('approve')]);
  assert.equal(s.approvals[0].status, 'allowed');
  assert.equal(cur(s).phase, 'paused');
  const t = M.reduce(s, A('resume'));
  assert.equal(cur(t).phase, 'running');
  assert.equal(cur(t).waiting, null);
});

test('停止后宽限到期：后代进程未确认退出 → 停止未决，写入占用保留，新任务排队；核实退出后排队任务开始', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentStartsDevServer'), A('stop')]);
  assert.equal(cur(s).phase, 'stopping');
  s = M.reduce(s, A('graceExpires'));
  assert.equal(cur(s).phase, 'ended');
  assert.equal(cur(s).endReason, 'stopped');
  assert.ok(cur(s).stopPending);
  assert.equal(cur(s).writerLock, true);
  s = M.reduce(s, A('sendTask', { text: '再加一个删除按钮' }));
  assert.equal(s.queued.length, 1);
  assert.equal(s.runs.length, 1);
  s = M.reduce(s, A('confirmChildExited'));
  assert.equal(s.runs[0].stopPending, null);
  assert.equal(s.queued.length, 0);
  assert.equal(s.runs.length, 2);
  assert.equal(cur(s).phase, 'running');
});

test('崩溃后旧审批失效；用户明确继续后以新 Run 重建并重新询问', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentAsksPermission'), A('crash')]);
  assert.equal(cur(s).endReason, 'crashed');
  assert.equal(s.approvals[0].status, 'stale');
  s = M.reduce(s, A('approve'));
  assert.equal(lastLog(s).kind, 'refused');
  assert.equal(s.approvals[0].status, 'stale');
  s = M.reduce(s, A('continueAfterCrash'));
  assert.equal(s.runs.length, 2);
  assert.equal(cur(s).phase, 'running');
  assert.equal(s.approvals.filter((a) => a.status === 'pending').length, 1);
  assert.equal(s.approvals[1].runId, cur(s).id);
  s = M.reduce(s, A('approve'));
  assert.equal(s.approvals[1].status, 'allowed');
  assert.equal(cur(s).waiting, null);
});

test('磁盘已被外部修改时接受落空：刷新待审阅并标来源，再次接受才作用于新版本', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites'), A('runCompletes')]);
  const path = s.batches[0].files[0].path;
  s = M.reduce(s, A('externalModifies', { path }));
  s = M.reduce(s, A('acceptFile', { path }));
  let f = fileOf(s, path);
  assert.equal(lastLog(s).kind, 'refused');
  assert.equal(f.review, 'pending');
  assert.equal(f.version, s.disk[path].version);
  assert.equal(f.note, '外部修改');
  s = M.reduce(s, A('acceptFile', { path }));
  f = fileOf(s, path);
  assert.equal(f.review, 'accepted');
  assert.equal(f.reviewedVersion, s.disk[path].version);
});

test('你续改文件后重新待审阅并标“含你的修改”；接受绑定含你修改的版本', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites'), A('runCompletes')]);
  const path = s.batches[0].files[1].path;
  s = M.reduce(s, A('acceptFile', { path }));
  assert.equal(fileOf(s, path).review, 'accepted');
  s = M.reduce(s, A('userEdits', { path }));
  assert.equal(fileOf(s, path).review, 'pending');
  assert.equal(fileOf(s, path).note, '含你的修改');
  s = M.reduce(s, A('acceptFile', { path }));
  assert.equal(fileOf(s, path).review, 'accepted');
  assert.equal(fileOf(s, path).reviewedVersion, 2);
});

test('Run 仍在运行时拒绝恢复文件：先收束写入者', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites')]);
  const path = s.batches[0].files[0].path;
  s = M.reduce(s, A('rejectFile', { path }));
  assert.equal(lastLog(s).kind, 'refused');
  assert.equal(fileOf(s, path).review, 'pending');
});

test('回到第 1 轮之前：第 2 轮改过的文件冲突 → 整批暂缓；只恢复无冲突项后暂存区与用户未提交内容保持', () => {
  let s = play([
    A('openGitDir'), A('sendTask', { text: '给设置页加深色模式开关' }),
    A('agentWrites', { files: [{ path: 'src/theme/index.ts', added: 18, removed: 4 }, { path: 'src/settings/ThemeToggle.tsx', added: 42, removed: 0 }] }), A('runCompletes'),
    A('followUp', { text: '顺便把其他开关统一一下' }),
    A('agentWrites', { files: [{ path: 'src/settings/ThemeToggle.tsx', added: 6, removed: 2 }, { path: 'src/settings/General.tsx', added: 12, removed: 9 }] }), A('runCompletes'),
    A('stageFile', { path: 'src/theme/index.ts' })]);
  assert.equal(s.batches.length, 2);
  assert.equal(s.checkpoints.length, 2);
  assert.equal(s.runs.length, 2);
  s = M.reduce(s, A('restoreCheckpoint', { checkpointId: s.checkpoints[0].id }));
  assert.equal(lastLog(s).kind, 'refused');
  assert.equal(s.batches[0].restore.status, 'held');
  assert.deepEqual(s.batches[0].restore.conflicts, ['src/settings/ThemeToggle.tsx']);
  assert.equal(s.disk['src/theme/index.ts'].version, 2);
  s = M.reduce(s, A('restoreNonConflicting'));
  assert.equal(s.disk['src/theme/index.ts'].version, 1);
  assert.equal(s.disk['src/settings/ThemeToggle.tsx'].version, 2);
  assert.ok(s.git.staged.includes('src/theme/index.ts'));
  assert.ok(s.git.staged.includes('docs/CHANGELOG.md'));
  assert.equal(s.disk['README.md'].version, 1);
  assert.equal(s.batches[0].restore.status, 'partial');
});

test('子结果就绪后逐项整合：目标未变则整合为待审阅版本；基线过期则冲突并暂停该项；副本回收受保留条件约束', () => {
  let s = play([A('openGitDir'), A('sendTask', { text: '把上传改成分片并加重试' }), A('spawnSubagents')]);
  assert.equal(s.subagents.length, 3);
  const [a, b] = s.subagents;
  s = M.reduce(s, A('reclaimCopy', { subId: a.id }));
  assert.equal(lastLog(s).kind, 'refused');
  s = M.reduce(s, A('subagentReady', { subId: a.id }));
  assert.equal(s.subagents[0].integration, 'ready');
  s = M.reduce(s, A('integrate', { subId: a.id }));
  assert.equal(s.subagents[0].integration, 'integrated');
  assert.equal(s.batches[s.batches.length - 1].kind, 'integration');
  assert.ok(s.batches[s.batches.length - 1].files.every((f) => f.review === 'pending'));
  s = M.reduce(s, A('subagentReady', { subId: b.id }));
  s = M.reduce(s, A('integrate', { subId: b.id }));
  assert.equal(s.subagents[1].integration, 'conflict');
  s = M.reduce(s, A('resolveConflict', { subId: b.id }));
  assert.equal(s.subagents[1].integration, 'integrated');
  s = M.reduce(s, A('pinCopy', { subId: b.id }));
  s = M.reduce(s, A('reclaimCopy', { subId: b.id }));
  assert.equal(lastLog(s).kind, 'refused');
  s = M.reduce(s, A('reclaimCopy', { subId: a.id }));
  assert.equal(s.subagents[0].copy.state, 'reclaimed');
});

test('Trace：一次逻辑调用两次尝试；流中断没有 final 且用量缺失，不计为 0；迟到用量修订原调用而不新增', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('retryWith429')]);
  const r = s.trace.requests[s.trace.requests.length - 1];
  assert.equal(r.attempts.length, 2);
  assert.equal(r.attempts[0].status, '429');
  assert.equal(r.attempts[0].usage.output.src, 'missing');
  const n = s.trace.requests.length;
  s = M.reduce(s, A('streamCut'));
  const c = s.trace.requests[s.trace.requests.length - 1];
  assert.equal(c.attempts[0].final, false);
  assert.equal(c.attempts[0].usage.output.src, 'missing');
  assert.ok(M.usageTotals(s.trace).missingAttempts >= 2);
  assert.equal(M.costEstimate(s.trace).coverage, 'partial');
  s = M.reduce(s, A('lateUsageArrives'));
  assert.equal(s.trace.requests.length, n + 1);
  assert.equal(s.trace.requests[n].attempts[0].usage.output.src, 'reported');
  assert.equal(s.trace.requests[n].attempts[0].final, false);
});

test('内容清理保留用量骨架；彻底清除移除记录与统计贡献并留下缺口计数', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentWrites')]);
  const id0 = s.trace.requests[0].id, id1 = s.trace.requests[1].id;
  const before = M.usageTotals(s.trace);
  s = M.reduce(s, A('cleanupContent', { reqId: id1 }));
  assert.equal(s.trace.requests[1].content, 'cleaned');
  assert.equal(M.usageTotals(s.trace).input, before.input);
  s = M.reduce(s, A('eraseRequest', { reqId: id0 }));
  assert.equal(s.trace.requests.find((r) => r.id === id0), undefined);
  assert.equal(s.trace.erased, 1);
  assert.ok(M.usageTotals(s.trace).input < before.input);
  assert.equal(M.costEstimate(s.trace).coverage, 'gap');
});

test('扩展只读授权可撤销', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('grantReadonly')]);
  assert.equal(s.trace.auth[0].status, 'active');
  s = M.reduce(s, A('revokeReadonly'));
  assert.equal(s.trace.auth[0].status, 'revoked');
});

test('转为后台作业后，来源 Run 结束不影响作业；作业可单独停止', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentStartsDevServer'), A('adoptAsJob'), A('runCompletes')]);
  assert.equal(s.jobs.length, 1);
  assert.equal(s.jobs[0].state, 'running');
  assert.equal(cur(s).phase, 'ended');
  assert.equal(cur(s).writerLock, false);
  s = M.reduce(s, A('stopJob'));
  assert.equal(s.jobs[0].state, 'exited');
});

test('追加指示先“已接受”，到达安全边界后才“已生效”', () => {
  let s = play([A('openEmptyDir'), A('sendTask'), A('agentStartsStep'), A('followUp', { text: '顺便加个删除按钮' })]);
  assert.equal(s.turns[1].status, 'accepted');
  s = M.reduce(s, A('reachBoundary'));
  assert.equal(s.turns[1].status, 'applied');
});

test('reduce 不修改传入的状态', () => {
  const s0 = play([A('openEmptyDir')]);
  const snapshot = JSON.stringify(s0);
  M.reduce(s0, A('sendTask'));
  assert.equal(JSON.stringify(s0), snapshot);
});

test('每个引导场景都能从头跑完；标记为“会被拒绝”的步骤确实被拒绝，其余不被拒绝', () => {
  for (const sc of SCENARIOS) {
    let s = play(sc.setup);
    for (const st of sc.steps) {
      if (!st.action) continue;
      s = M.reduce(s, st.action);
      const l = lastLog(s);
      if (st.expectRefused) assert.equal(l.kind, 'refused', `${sc.id} / ${st.label}: 应被拒绝，实际：${l.text}`);
      else assert.notEqual(l.kind, 'refused', `${sc.id} / ${st.label}: ${l.text}`);
    }
  }
});
