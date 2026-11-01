const {test} = require('node:test');
const assert = require('node:assert/strict');
const M = require('./model.js');
const act = (s, id, extra = {}) => M.reduce(s, {id, ...extra});

test('边界自检失败时拒绝新 Run；一级禁区别名被移除并停止 Run；撤权后残留未决不能被展示为已退出', () => {
  let s = act(M.initial(), 'selfCheckFail');
  s = act(s, 'startRun');
  assert.equal(s.system.run, '未启动');
  s = act(s, 'selfCheckPass');
  s = act(s, 'startRun');
  assert.equal(s.system.run, '运行中');
  s = act(s, 'aliasFound');
  assert.equal(s.system.run, '停止未决');
  assert.match(s.system.alias, /已移除/);
  s = act(s, 'confirmExit');
  s = act(s, 'aliasChecked');
  s = act(s, 'startRun');
  assert.equal(s.system.run, '运行中');
  s = act(s, 'revoke');
  assert.equal(s.system.run, '停止未决');
  s = act(s, 'startRun');
  assert.equal(s.system.run, '停止未决');
  s = act(s, 'confirmExit');
  s = act(s, 'startRun');
  assert.equal(s.system.run, '已停止');
});

test('重评分不增加执行样本；预算停止保留计划分母并拒绝新增试次', () => {
  let s = M.initial();
  s = act(s, 'rescore');
  assert.equal(s.evals.started, 3);
  assert.equal(s.evals.assessments, 4);
  s = act(s, 'rerun');
  assert.equal(s.evals.started, 4);
  s = act(s, 'budgetStop');
  s = act(s, 'rerun');
  assert.equal(s.evals.started, 4);
  assert.equal(s.evals.planned, 6);
  assert.equal(s.evals.valid, 2);
});

test('低空间阻止新工作；备份恢复须显示账本重放与移旁保留', () => {
  let s = act(M.initial(), 'lowDisk');
  s = act(s, 'newWrite');
  assert.equal(s.storage.writes, 0);
  s = act(s, 'restoreBackup');
  assert.equal(s.storage.restored, false);
  s = act(s, 'diskRecovered');
  s = act(s, 'restoreBackup');
  assert.equal(s.storage.restored, true);
  assert.equal(s.storage.preserved, true);
  assert.equal(s.storage.revokedReplayed, 2);
  assert.equal(s.storage.erasedReplayed, 3);
});

test('扩展身份变更撤销旧规则，取消在途调用保留效果未知，不自动重发', () => {
  let s = M.initial();
  s = act(s, 'callTool');
  assert.equal(s.extension.call, '未调用');
  s = act(s, 'admitExtension');
  s = act(s, 'enableExtension');
  s = act(s, 'callTool');
  assert.equal(s.extension.call, '待审批');
  s = act(s, 'allowTool', {save: true});
  assert.equal(s.extension.rule, true);
  s = act(s, 'cancelTool');
  assert.equal(s.extension.call, '效果未知');
  s = act(s, 'identityChange');
  assert.equal(s.extension.admission, '待准入');
  assert.equal(s.extension.rule, false);
  s = act(s, 'callTool');
  assert.equal(s.extension.call, '效果未知');
});

test('扩展变更身份后旧审批失效，在途效果记未知', () => {
  let s = M.initial();
  for (const id of ['admitExtension','enableExtension','callTool','identityChange']) s=act(s,id);
  s=act(s,'allowTool',{save:true});
  assert.equal(s.extension.rule,false);
  assert.notEqual(s.extension.call,'执行中');
  s=M.initial();
  for (const id of ['admitExtension','enableExtension','callTool','allowTool','identityChange']) s=act(s,id);
  assert.equal(s.extension.call,'效果未知');
});

test('未保存缓冲遇到外部修改，比较保留两份，采用磁盘版才解除冲突', () => {
  let s = act(M.initial(), 'editBuffer', {text: '我的草稿'});
  s = act(s, 'externalWrite');
  s = act(s, 'saveBuffer');
  assert.equal(s.editor.buffer, '我的草稿');
  assert.equal(s.editor.dirty, true);
  assert.equal(s.editor.conflict, true);
  s = act(s, 'compare');
  assert.equal(s.editor.dirty, true);
  s = act(s, 'useDisk');
  assert.equal(s.editor.dirty, false);
  assert.equal(s.editor.conflict, false);
  assert.notEqual(s.editor.buffer, '我的草稿');
});

test('冲突双方与未确认记忆均不注入，保留一方后只注入所选条目', () => {
  let s = M.initial();
  assert.equal(M.memoryUsage(s).count, 0);
  s = act(s, 'keepMemory', {id: 'keepMemory', keep: 'b'});
  assert.equal(M.memoryUsage(s).count, 1);
  assert.equal(s.memories.find(m => m.id === 'a').status, '已被替换');
  s = act(s, 'confirmMemory', {memory: 'pending'});
  assert.equal(M.memoryUsage(s).count, 2);
  s = act(s, 'restoreMemory', {memory: 'a'});
  assert.equal(M.memoryUsage(s).count, 1);
  s = act(s, 'mergeMemories', {text: '默认跟随系统，演示时用浅色'});
  assert.equal(M.memoryUsage(s).count, 2);
  assert.equal(s.memories.find(m=>m.id==='a').status,'已被替换');
  assert.equal(s.memories.find(m=>m.id==='b').status,'已被替换');
  assert.deepEqual(s.memories.find(m=>m.id==='merged').sources,['a','b']);
});
