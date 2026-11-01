/* 引导场景：每个场景从已知初始状态开始（setup），按顺序按按钮（steps）。
   expectRefused 标记的步骤是“故意试一下不该成立的事”，模型应当拒绝并解释。 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) { module.exports = factory(); }
  else { root.DurioScenarios = factory(); }
}(typeof self !== 'undefined' ? self : this, function () {
  'use strict';
  function A(id, p) { return Object.assign({ id: id }, p || {}); }
  var SCENARIOS = [
    {
      id: 'first-loop', title: '首个闭环：空目录到可审阅的改动',
      intro: '从一个不是 Git 仓库的空目录开始，发一个任务，看 Agent 写入、请求权限、验证、结束，最后由你接受改动。',
      watch: ['没有 Git 也能审阅与恢复，不弹信任框', 'Run 结束、验证通过、你接受改动是三件不同的事', '改动是“已写入，等你审阅”，不是等你同意才写'],
      setup: [],
      steps: [
        { label: '打开一个空目录', action: A('openEmptyDir') },
        { label: '发送任务', action: A('sendTask') },
        { label: 'Agent 写入文件', action: A('agentWrites') },
        { label: 'Agent 请求运行 npm install', action: A('agentAsksPermission') },
        { label: '允许', action: A('approve') },
        { label: '自动验证：全部通过', action: A('agentRunsVerification', { outcome: 'pass' }) },
        { label: '最终回复，Run 结束', action: A('runCompletes') },
        { label: '整批接受', action: A('acceptAll') } ]
    },
    {
      id: 'pause', title: '暂停不是瞬间的',
      intro: '有在途步骤时按暂停，先显示“正在暂停”；到达边界才是“已暂停”。暂停期间批准审批，不会自动继续。',
      watch: ['“正在暂停”和“已暂停”是两个状态', '批准只记录决定，继续要你再按一次', '继续时写入占用重新取得，下次写入开新批次'],
      setup: [A('openEmptyDir'), A('sendTask')],
      steps: [
        { label: 'Agent 开始在途步骤（npm test）', action: A('agentStartsStep') },
        { label: '暂停', action: A('pause') },
        { label: '在途步骤到达边界', action: A('reachBoundary') },
        { label: '继续', action: A('resume') },
        { label: 'Agent 请求运行 npm install', action: A('agentAsksPermission') },
        { label: '暂停', action: A('pause') },
        { label: '允许', action: A('approve') },
        { label: '继续', action: A('resume') } ]
    },
    {
      id: 'stop-pending', title: '停止未决：后代进程没法确认退出',
      intro: 'Agent 启动了 pnpm dev，你按停止。协作取消无响应，宽限到期后强制终止，但子进程没法确认退出：停止停在“未决”，写入占用保留，新任务只能排队。',
      watch: ['“已受理停止”“已发信号”“已退出”是三回事', '未决时新任务排队并说明原因，不是失败', '核实退出后排队任务自动开始'],
      setup: [A('openEmptyDir'), A('sendTask'), A('agentStartsDevServer')],
      steps: [
        { label: '停止', action: A('stop') },
        { label: '宽限到期（强制终止）', action: A('graceExpires') },
        { label: '发送新任务', action: A('sendTask', { text: '再加一个删除按钮' }) },
        { label: '核实后代进程已退出', action: A('confirmChildExited') } ]
    },
    {
      id: 'stale-approval', title: '审批与过时的答复',
      intro: '停在待审批时 Provider 崩溃。旧审批失效，批准它不会放行任何动作；你明确继续后，新 Run 重新询问。',
      watch: ['崩溃后默认等你，不自动重放', '旧审批的“允许”被拒绝，并说明为什么', '新 Run 的审批是新的一条'],
      setup: [A('openEmptyDir'), A('sendTask'), A('agentAsksPermission')],
      steps: [
        { label: 'Provider 崩溃', action: A('crash') },
        { label: '允许（这条审批已失效）', action: A('approve'), expectRefused: true },
        { label: '明确继续（新 Run）', action: A('continueAfterCrash') },
        { label: '允许', action: A('approve') } ]
    },
    {
      id: 'stale-accept', title: '旧接受失效与来源标注',
      intro: '改动写入后，外部程序又改了同一文件。按旧版本点“接受”会落空并刷新；你自己续改的文件标“含你的修改”；混合写入标“归属不确定”。',
      watch: ['接受绑定具体版本，版本变了就刷新待审阅', '三种来源标注：外部修改、含你的修改、归属不确定', '接受不是 Git 提交，也不是验证通过'],
      setup: [A('openEmptyDir'), A('sendTask'), A('agentWrites'), A('runCompletes')],
      steps: [
        { label: '外部程序修改 src/App.tsx', action: A('externalModifies', { path: 'src/App.tsx' }) },
        { label: '接受 src/App.tsx（按旧版本）', action: A('acceptFile', { path: 'src/App.tsx' }), expectRefused: true },
        { label: '再次接受 src/App.tsx', action: A('acceptFile', { path: 'src/App.tsx' }) },
        { label: '你续改 package.json', action: A('userEdits', { path: 'package.json' }) },
        { label: '接受 package.json', action: A('acceptFile', { path: 'package.json' }) },
        { label: '脚本与编辑器同时改 src/App.tsx', action: A('mixedWrite', { path: 'src/App.tsx' }) } ]
    },
    {
      id: 'restore-conflict', title: '回到第 1 轮之前：整批暂缓',
      intro: 'Git 项目里跑了两轮，第 2 轮又改了第 1 轮的文件。回到第 1 轮之前时发现冲突，整批暂缓；只恢复无冲突项后，暂存区和你未提交的内容都不动。',
      watch: ['不是整个目录回到旧快照，只针对那批改动', '冲突文件不自动覆盖，结果清单如实列出', '代码回退保留 Git 暂存区'],
      setup: [
        A('openGitDir'), A('sendTask', { text: '给设置页加深色模式开关，默认跟随系统' }),
        A('agentWrites', { files: [{ path: 'src/theme/index.ts', added: 18, removed: 4 }, { path: 'src/settings/ThemeToggle.tsx', added: 42, removed: 0 }] }), A('runCompletes'),
        A('followUp', { text: '顺便把其他开关统一一下' }),
        A('agentWrites', { files: [{ path: 'src/settings/ThemeToggle.tsx', added: 6, removed: 2 }, { path: 'src/settings/General.tsx', added: 12, removed: 9 }] }), A('runCompletes') ],
      steps: [
        { label: '你把 src/theme/index.ts 加入暂存区', action: A('stageFile', { path: 'src/theme/index.ts' }) },
        { label: '回到第 1 轮之前', action: A('restoreCheckpoint'), expectRefused: true },
        { label: '只恢复无冲突项', action: A('restoreNonConflicting') } ]
    },
    {
      id: 'subagents', title: '子智能体：就绪一份整合一份',
      intro: '主智能体派生两个编码子智能体（各自的临时副本）和一个只读审查。先就绪的先整合；第二份的基线已经过期，整合冲突并暂停这一项。副本回收看条件。',
      watch: ['不等整批结束，就绪一份整合一份', '第二份冲突只暂停这一项，其他分支不受影响', '副本回收被拒绝时说明保留原因'],
      setup: [A('openGitDir'), A('sendTask', { text: '把图片上传改成分片，失败的分片单独重试' }), A('spawnSubagents')],
      steps: [
        { label: '回收「分片上传」的副本（还没整合）', action: A('reclaimCopy', { subId: 'sub1' }), expectRefused: true },
        { label: '「分片上传」就绪', action: A('subagentReady', { subId: 'sub1' }) },
        { label: '整合「分片上传」', action: A('integrate', { subId: 'sub1' }) },
        { label: '「重试逻辑」就绪', action: A('subagentReady', { subId: 'sub2' }) },
        { label: '整合「重试逻辑」', action: A('integrate', { subId: 'sub2' }), expectRefused: true },
        { label: '处理冲突后继续整合', action: A('resolveConflict', { subId: 'sub2' }) },
        { label: '固定「重试逻辑」的副本', action: A('pinCopy', { subId: 'sub2' }) },
        { label: '回收「重试逻辑」的副本', action: A('reclaimCopy', { subId: 'sub2' }), expectRefused: true },
        { label: '回收「分片上传」的副本', action: A('reclaimCopy', { subId: 'sub1' }) } ]
    },
    {
      id: 'trace', title: '追踪：缺失不是 0',
      intro: '一次调用先 429 再成功，一次流中断没有 final。看请求表、请求详情和费用怎么表达“未返回”“缺失”“部分估算”，再试清理、清除、授权与导出。',
      watch: ['429 的尝试没有用量：显示“未返回”，费用标“部分估算”', '脱敏字段和采集缺口是两种标记', '彻底清除后汇总显示历史不完整，不留影子费用'],
      setup: [A('openEmptyDir'), A('sendTask'), A('agentWrites'), A('agentAsksPermission'), A('approve')],
      steps: [
        { label: '模型调用先 429 再成功', action: A('retryWith429') },
        { label: '模型调用流中断', action: A('streamCut') },
        { label: '打开追踪视图', view: 'trace' },
        { label: '迟到的用量到达', action: A('lateUsageArrives') },
        { label: '内容清理最新请求', action: A('cleanupContent') },
        { label: '彻底清除最早请求', action: A('eraseRequest') },
        { label: '授权扩展只读查询', action: A('grantReadonly') },
        { label: '撤销授权', action: A('revokeReadonly') },
        { label: '导出 JSON＋附件', action: A('exportJson') } ]
    },
    {
      id: 'jobs', title: '后台作业与关闭窗口',
      intro: 'pnpm dev 转为后台作业后，来源 Run 结束它还在；关闭窗口不停止任何东西；重新打开能在“任务”里找到它并单独停止。',
      watch: ['后台作业有自己的授权与停止入口', '关闭窗口 ≠ 退出 ≠ 停止', '任务视图列出 Run、排队、后台进程与刚完成的'],
      setup: [A('openEmptyDir'), A('sendTask'), A('agentStartsDevServer')],
      steps: [
        { label: '把 pnpm dev 转为后台作业', action: A('adoptAsJob') },
        { label: '最终回复，Run 结束', action: A('runCompletes') },
        { label: '关闭窗口', action: A('closeWindow') },
        { label: '重新打开窗口', action: A('reopenWindow') },
        { label: '打开任务视图', view: 'tasks' },
        { label: '停止后台作业', action: A('stopJob') } ]
    }
  ];
  return { SCENARIOS: SCENARIOS, A: A };
}));
