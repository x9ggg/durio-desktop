(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory(require('../20-workbench-interaction/model.js'));
  else root.DurioRound2 = factory(root.DurioProto);
}(typeof self !== 'undefined' ? self : this, function (Base) {
  'use strict';
  const SOURCE = 'export function App() {\n  const title = "待办清单";\n  return <h1>{title}</h1>;\n}';
  function initial() {
    let core = Base.initial();
    for (const id of ['openEmptyDir', 'sendTask', 'agentWrites', 'runCompletes']) core = Base.reduce(core, {id});
    return {
      core, editor: {path: 'src/App.tsx', disk: SOURCE, buffer: SOURCE, dirty: false, conflict: false, waiting: false, compare: false, hunk: 1, closed: false},
      extension: {admission: '待准入', enabled: false, connection: '已配置未准入', identity: 1, rule: false, call: '未调用', input: ''},
      memories: [
        {id: 'a', text: '界面默认使用浅色主题', status: '有冲突', source: '用户确认', task: '设定工作台偏好', tokens: 18},
        {id: 'b', text: '界面跟随系统主题', status: '有冲突', source: '待确认', task: '调整工作台主题', tokens: 16},
        {id: 'pending', text: '优先展示未完成任务', status: '待确认', source: '待确认', task: '整理任务列表', tokens: 20},
        {id: 'old', text: '测试命令使用 npm test', status: '可能过期', source: '自动生效', task: '初次设置项目', tokens: 12}
      ],
      storage: {space: '充足', core: '正常', writes: 0, backup: false, restored: false, preserved: false, revokedReplayed: 0, erasedReplayed: 0, trace: '完整', shared: true},
      evals: {kind: '完整 Agent', planned: 6, started: 3, completed: 3, valid: 2, success: 1, assessments: 3, stopped: false, reviewed: false},
      system: {boundary: '通过', run: '未启动', grant: '当前范围', alias: '未发现', toolchain: '待确认', update: '已下载'},
      dialog: null, message: '示例数据已就绪；可以自由操作，或从引导第一步开始。', tone: 'info', history: []
    };
  }
  const say = (s, text, tone = 'info') => { s.message = text; s.tone = tone; };
  function useDisk(s) { Object.assign(s.editor, {buffer: s.editor.disk, dirty: false, conflict: false, compare: false}); }
  function coreAction(s, id) {
    s.core = Base.reduce(s.core, {id, path: s.editor.path});
    const entry = s.core.log[s.core.log.length - 1];
    say(s, entry ? entry.text : '已更新审阅状态');
  }
  const handlers = {
    editBuffer(s, a) { s.editor.buffer = a.text; s.editor.dirty = a.text !== s.editor.disk; },
    externalWrite(s) {
      s.editor.disk = 'export const title = "外部程序更新的标题";';
      coreAction(s, 'externalModifies');
      if (s.editor.dirty) { s.editor.conflict = true; say(s, '外部修改：磁盘与未保存缓冲不同，请选择如何处理。', 'warn'); }
      else { useDisk(s); say(s, '已重新读取（外部修改）；来源无法仅由文件事件确定。'); }
    },
    saveBuffer(s) {
      if (s.editor.conflict) return say(s, '保存被暂缓：请先比较外部修改，或选择磁盘版本／另存。', 'warn');
      s.editor.disk = s.editor.buffer; s.editor.dirty = false;
      coreAction(s, 'userEdits');
      say(s, '已保存；文件含你的修改，需要重新审阅。');
    },
    compare(s) { s.editor.compare = true; say(s, '两份内容都保留；比较不会保存或覆盖。'); },
    useDisk(s) { useDisk(s); say(s, '已采用磁盘版本，未保存缓冲已放弃。'); },
    saveAs(s) { useDisk(s); say(s, '模拟另存为 App.draft.tsx；原文件重新读取磁盘版本。'); s.dialog = null; },
    hostWrite(s) {
      if (s.editor.dirty) { s.editor.waiting = true; say(s, 'Run 等待：你正在编辑 src/App.tsx，没有超时默认选项。', 'warn'); }
      else say(s, '缓冲干净，可由宿主工具写入并重新载入。');
    },
    saveContinue(s) {
      if (s.editor.conflict) return say(s, '先处理外部修改冲突，当前 Run 继续等待。', 'warn');
      handlers.saveBuffer(s); s.editor.waiting = false; say(s, '你的内容已保存；Run 可核对当前磁盘后继续。');
    },
    discardContinue(s) { useDisk(s); s.editor.waiting = false; say(s, '已放弃未保存内容，Run 可继续。'); },
    retainContinue(s) { s.editor.waiting = false; s.editor.conflict = true; say(s, '让 durio 先写；你的缓冲保留，写入后待合并。', 'warn'); },
    acceptFile(s) { coreAction(s, 'acceptFile'); }, rejectFile(s) { coreAction(s, 'rejectFile'); },
    acceptAll(s) { coreAction(s, 'acceptAll'); }, rejectAll(s) { coreAction(s, 'rejectAll'); },
    nextHunk(s) { s.editor.hunk = s.editor.hunk === 1 ? 2 : 1; say(s, '待审阅位置 ' + s.editor.hunk + '／2'); },
    prevHunk(s) { handlers.nextHunk(s); },
    closeTab(s) { if (s.editor.dirty) s.dialog = 'close'; else s.editor.closed = true; },
    discardClose(s) { useDisk(s); s.editor.closed = true; s.dialog = null; say(s, '已关闭标签，未保存内容已放弃。'); },
    saveClose(s) { handlers.saveBuffer(s); if (!s.editor.dirty) { s.editor.closed = true; s.dialog = null; } },
    openFile(s, a) { s.editor.closed = false; s.editor.path = a.path || 'src/App.tsx'; s.editor.openSeq = (s.editor.openSeq || 0) + 1; s.dialog = null; say(s, '已打开 ' + s.editor.path); },
    sendTask(s) { if (s.editor.dirty) s.dialog = 'unsaved'; else say(s, '模拟发送任务：使用当前磁盘版本。'); },
    diskOnly(s) { s.dialog = null; say(s, '模拟任务只使用磁盘版；你的缓冲仍未保存。'); },
    saveSend(s) { handlers.saveBuffer(s); if (!s.editor.dirty) { s.dialog = null; say(s, '模拟任务使用保存后的磁盘版本。'); } },
    openDialog(s, a) { s.dialog = a.name; }, cancel(s) { s.dialog = null; say(s, '已取消；没有执行操作。'); },
    admitExtension(s) { s.extension.admission = '已准入'; s.extension.connection = '未启用'; say(s, '已准入当前身份；启用后工具才可进入目录。'); },
    enableExtension(s) {
      if (s.extension.admission !== '已准入') return say(s, '请先核对身份并准入。', 'warn');
      s.extension.enabled = true; s.extension.connection = '待首次调用连接'; say(s, '已启用，首次调用时连接并询问权限。');
    },
    callTool(s) {
      const e = s.extension;
      if (!e.enabled || e.admission !== '已准入') return say(s, '工具不可用：尚未准入或启用。', 'warn');
      if (['执行中', '等待输入', '效果未知'].includes(e.call)) return say(s, '已有在途或效果未知的调用，不自动重发。', 'warn');
      e.connection = '已连接 · 2026-07-28'; e.call = e.rule ? '执行中' : '待审批';
      say(s, e.rule ? '规则允许当前身份的工具调用。' : '首次调用需要询问；服务器“只读”自述不能跳过审批。');
    },
    allowTool(s, a) {
      if (s.extension.call !== '待审批' || s.extension.admission !== '已准入' || !s.extension.enabled) return say(s, '没有适用的待审批调用。', 'warn');
      s.extension.rule = !!a.save; s.extension.call = '执行中'; say(s, a.save ? '允许并保存为本 Workspace 的工具规则。' : '仅允许这一次。');
    },
    denyTool(s) { s.extension.call = '已拒绝'; say(s, '调用已拒绝，没有执行。'); },
    cancelTool(s) { s.extension.call = '效果未知'; say(s, '取消请求已发出；服务器效果未知，不自动重发。', 'warn'); },
    identityChange(s) {
      if (['执行中','等待输入'].includes(s.extension.call)) s.extension.call = '效果未知';
      else if (s.extension.call === '待审批') s.extension.call = '审批已失效';
      Object.assign(s.extension, {identity: s.extension.identity + 1, admission: '待准入', enabled: false, rule: false, connection: '已配置未准入'});
      say(s, 'origin 已变更，需重新准入；旧 Workspace 规则作废。', 'warn');
    },
    askInput(s) {
      if (s.extension.call !== '执行中') return say(s, '先启动一次工具调用。', 'warn');
      s.extension.call = '等待输入'; s.dialog = 'elicitation'; say(s, '等待输入 · 来自 docs-helper，表单不收取秘密。');
    },
    submitInput(s, a) { s.extension.input = a.text || '搜索当前版本'; s.extension.call = '执行中'; s.dialog = null; say(s, '已把表单答复交给 docs-helper。'); },
    declineInput(s) { s.dialog = null; s.extension.call = '执行中'; say(s, '已拒绝提供表单输入，等待服务器处理。'); },
    keepMemory(s, a) {
      for (const m of s.memories.filter(m => ['a', 'b'].includes(m.id))) { m.status = m.id === a.keep ? '生效' : '已被替换'; if (m.id === a.keep) m.source = '用户确认'; }
      say(s, '已保留所选记忆；另一条已被替换，可查看与恢复，不再注入。');
    },
    keepBoth(s) { for (const m of s.memories.filter(m => ['a', 'b'].includes(m.id))) { m.status = '生效'; m.source = '用户确认'; } say(s, '按你的判断，两条不矛盾，均生效。'); },
    mergeMemories(s,a) {
      if (!a.text || !a.text.trim()) return say(s,'请填写合并后的内容。','warn');
      for (const m of s.memories.filter(m=>['a','b'].includes(m.id))) m.status='已被替换';
      s.memories=s.memories.filter(m=>m.id!=='merged');
      s.memories.push({id:'merged',text:a.text.trim(),status:'生效',source:'用户确认',sources:['a','b'],task:'合并两条主题偏好',tokens:24});
      s.dialog=null;say(s,'合并条目生效，来源指向原两条；原条目保留为已被替换。');
    },
    confirmMemory(s, a) { const m = s.memories.find(m => m.id === a.memory); m.status = '生效'; m.source = '用户确认'; say(s, '已确认，下一个 Run 可注入这条记忆。'); },
    restoreMemory(s, a) { for (const m of s.memories.filter(m => ['a', 'b'].includes(m.id))) m.status = '有冲突'; say(s, '恢复旧条目会重新出现冲突，双方暂停注入，等你选择。', 'warn'); },
    lowDisk(s) { s.storage.space = '不足'; say(s, '磁盘空间不足：阻止新写入批次与新模型调用；允许收束和清理。', 'warn'); },
    diskRecovered(s) { s.storage.space = '充足'; say(s, '重新核对后空间充足；已中断操作不会自动重放。'); },
    newWrite(s) { if (s.storage.space === '不足' || s.storage.core !== '正常') return say(s, '无法开启新工作：请先处理存储问题。', 'warn'); s.storage.writes++; say(s, '模拟开启新写入批次。'); },
    corruptCore(s) { s.storage.core = '损坏'; s.dialog = 'corrupt'; say(s, '核心库损坏：停止写入，保留原文件；不会自动重建。', 'err'); },
    backup(s) { s.storage.backup = true; s.dialog = null; say(s, '模拟完整备份完成：核心库一致快照、引用的附件和版本清单。'); },
    restoreBackup(s) {
      if (s.storage.space === '不足') return say(s, '恢复需要可用空间，当前不能开始。', 'warn');
      Object.assign(s.storage, {core: '正常', restored: true, preserved: true, revokedReplayed: 2, erasedReplayed: 3});
      s.dialog = null; say(s, '模拟恢复完成；旧目录移旁保留，已重放 2 项撤权和 3 项清除；缺失凭证需重新绑定。');
    },
    emptyCore(s) { s.storage.core = '正常'; s.storage.preserved = true; s.dialog = null; say(s, '模拟创建空库：原损坏文件保留，旧历史不可用。', 'warn'); },
    cleanContent(s) { s.storage.trace = '内容已清理'; s.dialog = null; say(s, '内容已清理；用量与来源骨架保留，共享附件仍被其他记录引用。'); },
    eraseTrace(s) { s.storage.trace = '历史不完整'; s.dialog = null; say(s, '记录与统计贡献已移除，已写清除账本；共享附件和外部备份仍可能含内容。', 'warn'); },
    snapshot(s) { say(s, '模拟迁移前快照完成；仅继续兼容的前向迁移。'); },
    evalKind(s, a) { s.evals.kind = a.kind; say(s, '查看' + a.kind + '实验；计数为示例，未执行真实评测。'); },
    rescore(s) { if (s.evals.stopped) return say(s, '预算停止，不能启动新的评分调用。', 'warn'); s.evals.assessments++; say(s, '模拟对同一产物追加评分；不增加执行试次或有效分母，旧评分保留。'); },
    rerun(s) {
      if (s.evals.stopped || s.evals.started >= s.evals.planned) return say(s, '不能开启新试次：预算停止或计划已全部启动。', 'warn');
      s.evals.started++; say(s, '模拟从冻结起点重跑一条计划试次，新身份、独立消耗，旧失败保留。');
    },
    budgetStop(s) { s.evals.stopped = true; say(s, '预算已达上限：停止新调度并收束在途；未启动与未评分仍显示，费用不撤销。', 'warn'); },
    reviewScore(s) { s.evals.reviewed = true; say(s, '模拟人工复核完成，原评分与分歧记录保留；这不等于整体校准通过。'); },
    selfCheckFail(s) { s.system.boundary = '失败'; say(s, '隔离自检失败：可浏览、编辑与导出诊断，拒绝新 Run，没有绕过选项。', 'err'); },
    selfCheckPass(s) { s.system.boundary = '通过'; say(s, '模拟重新自检通过；不会自动启动 Run。'); },
    startRun(s) {
      if (s.system.boundary !== '通过' || s.system.run === '停止未决' || s.system.grant === '已撤销') return say(s, '不能启动 Run：先处理隔离边界、授权或未决资源。', 'warn');
      s.system.run = '运行中'; say(s, '模拟 Run 启动。');
    },
    expandGrant(s) { s.system.grant = '扩大授权 · 待重启生效'; say(s, '长进程仍使用旧范围；扩大授权待重启生效。'); },
    revoke(s) { s.system.grant = '已撤销'; s.system.run = '停止未决'; say(s, '受控出口已断连，已发出进程树终止；后代仍未确认退出。', 'warn'); },
    confirmExit(s) { s.system.run = '已停止'; say(s, '已核实进程树退出，资源占用已释放。'); },
    aliasFound(s) {
      s.system.alias = '一级禁区别名已移除 · 二级 1 条披露';
      if (s.system.run === '运行中') s.system.run = '停止未决';
      say(s, '发现外部植入的别名：指向一级禁区的 node_modules/.cache/k 已移除，相关 Run 已停止（未决）；指向二级禁区的 1 条仅披露。别名检测不是强制边界。', 'warn');
    },
    aliasChecked(s) { s.system.alias = '已核对 · 无一级别名'; say(s, '模拟核对完成：一级禁区别名集合为空；二级披露条目保留。不表示所有入口完成验收。'); },
    registerToolchain(s) { s.system.toolchain = '已登记 · npm'; say(s, '已登记所示路径；项目仍可执行工具链代码，按声明范围只读访问。'); },
    rescan(s) { s.system.toolchain = '待确认'; say(s, '重新扫描发现 npm 与 pnpm；pnpm 不限版本、待验证，等待确认登记。'); },
    restartUpdate(s) {
      if (['运行中', '停止未决'].includes(s.system.run)) { s.dialog = 'update'; return; }
      s.system.update = '模拟重启完成'; say(s, '模拟重启以更新完成。');
    },
    stopForUpdate(s) { s.system.run = '停止未决'; s.dialog = null; say(s, '已请求停止；核实资源退出后才可重启更新。', 'warn'); },
    diagnostics(s) { say(s, '模拟导出脱敏诊断包；仅展示完成提示，没有写入本机文件。'); }
  };
  function reduce(prev, action) {
    const s = JSON.parse(JSON.stringify(prev));
    s.tone = 'info';
    if (handlers[action.id]) handlers[action.id](s, action);
    else say(s, '原型尚未提供这个操作。', 'warn');
    if (action.id !== 'editBuffer') s.history = [s.message, ...s.history].slice(0, 6);
    return s;
  }
  function memoryUsage(s) { const entries = s.memories.filter(m => m.status === '生效'); return {entries, count: entries.length, tokens: entries.reduce((n, m) => n + m.tokens, 0)}; }
  return {initial, reduce, memoryUsage};
}));
