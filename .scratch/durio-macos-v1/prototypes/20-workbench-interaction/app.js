/* durio 交互原型 · 页面（一次性外壳）。把 model.js 的状态渲染成 durio 设计系统的真实组件，
   左侧是引导场景、自由操作、“刚才发生了什么”和当前状态。这里不含业务规则：所有规则在 model.js。 */
(function () {
  'use strict';
  var h = React.createElement, F = React.Fragment, P = window.Durio, M = window.DurioProto, SCENARIOS = window.DurioScenarios.SCENARIOS;
  var MODEL = 'deepseek-v4.1-flash';

  function cur(s) { return s.runs.length ? s.runs[s.runs.length - 1] : null; }
  function liveRun(s) { for (var i = s.runs.length - 1; i >= 0; i--) if (s.runs[i].phase !== 'ended') return s.runs[i]; return null; }
  function turnText(s, n) { for (var i = 0; i < s.turns.length; i++) if (s.turns[i].n === n) return s.turns[i].text; return ''; }
  function fmtK(n) { return n >= 1e6 ? (n / 1e6).toFixed(2) + 'M' : n >= 1000 ? (n / 1000).toFixed(1) + 'K' : String(n); }
  function fmtNum(n) { return Number(n).toLocaleString('en-US'); }
  function usageText(u) { return u.src === 'missing' ? '未返回' : fmtNum(u.v) + (u.late ? '（迟到修订）' : ''); }
  function code(t) { return h('code', { className: 'du-code' }, t); }
  function lights() { return h('div', { className: 'du-lights', 'aria-hidden': 'true' }, h('i'), h('i'), h('i')); }
  var INTEGRATION = { none: null, ready: '就绪待整合', integrated: '已整合', conflict: '整合冲突，暂停' };
  var SUBSTATE = { running: '运行中', done: '已完成', failed: '失败' };
  function subMeta(x) {
    var parts = [];
    parts.push(INTEGRATION[x.integration] || SUBSTATE[x.state]);
    if (x.copy) parts.push('副本：' + (x.copy.state === 'reclaimed' ? '已回收' : (M.helpers.retentionReasons(x).length ? '保留（' + M.helpers.retentionReasons(x).join('；') + '）' : '可回收')));
    return parts.join(' · ');
  }
  function attemptLabel(a) { return a.status === 'ok' ? '完成' : a.status === '429' ? '429' : '流中断'; }
  function reviewTag(f) {
    if (f.review === 'accepted') return h(P.Status, { state: 'ok' }, '已接受 v' + f.reviewedVersion);
    if (f.review === 'rejected') return h(P.Tag, { tone: 'outline' }, f.isNew ? '已移除' : '已恢复');
    return h(P.Tag, { tone: 'brand' }, (f.note ? f.note + ' · ' : '') + '待审阅');
  }

  /* ---------- 侧栏与标题栏 ---------- */
  function navState(s) {
    var r = liveRun(s);
    if (r) return r.waiting && r.waiting.reason === 'approval' ? 'waiting' : 'running';
    var c = cur(s);
    if (c && c.endReason === 'crashed') return 'failed';
    if (c && c.stopPending) return 'waiting';
    return undefined;
  }
  function Sidebar(s, view, go, dispatch) {
    var sessions = s.session ? [{ id: 's1', title: s.session.title, state: navState(s) }] : [];
    var projects = s.project ? [{ name: s.project.name, pinned: true, open: true, sessions: sessions }] : [];
    var attention = s.approvals.some(function (a) { return a.status === 'pending'; }) || s.runs.some(function (r) { return r.stopPending || r.endReason === 'crashed' && r === cur(s); });
    return h('aside', { className: 'du-side' },
      h('div', { className: 'du-side-top' }, lights(), h(P.IconButton, { icon: 'sidebar', label: '收起侧栏' })),
      h('div', { className: 'du-side-scroll' }, h(P.SessionNav, { activeId: s.session ? 's1' : 'new', recent: [{ id: 'new', title: '新建任务' }], projects: projects, onSelect: function () { go({ screen: 'chat' }); }, onAddProject: function () { if (!s.project) dispatch({ id: 'openEmptyDir' }); } })),
      h('div', { className: 'du-side-foot' },
        h(P.IconButton, { icon: 'settings', label: '设置', size: 'sm' }),
        h('span', { className: 'du-badge' }, h(P.IconButton, { icon: 'activity', label: '任务', size: 'sm', active: view.screen === 'tasks', onClick: function () { go({ screen: view.screen === 'tasks' ? 'chat' : 'tasks' }); } }), attention ? h('span', { className: 'du-ring-dot' }) : null),
        h(P.IconButton, { icon: 'bookmark', label: '记忆', size: 'sm' }),
        h(P.IconButton, { icon: 'chart', label: '追踪与评测', size: 'sm', active: view.screen === 'trace', onClick: function () { go({ screen: 'trace' }); } }),
        h(P.IconButton, { icon: 'plug', label: '技能与 MCP', size: 'sm' }),
        h('span', { className: 'du-side-ver' }, '原型')));
  }
  function Actions(view, go) {
    return h(F, null,
      h(P.IconButton, { icon: 'compose', label: '新会话' }),
      h(P.IconButton, { icon: 'search', label: '搜索' }),
      h(P.IconButton, { icon: 'terminal', label: '打开终端' }),
      h(P.IconButton, { icon: 'braces', label: '打开编辑器' }),
      h(P.IconButton, { icon: 'panel-right', label: view.panel ? '关闭右侧栏' : '显示右侧栏', active: view.panel, onClick: function () { go({ panel: !view.panel }); } }));
  }

  /* ---------- 对话流 ---------- */
  function runBlock(s, r, view, go, dispatch) {
    var calls = r.steps.filter(function (st) { return st.kind !== 'think'; }).map(function (st) { return { tool: st.kind, target: st.target, state: st.state, meta: st.state ? undefined : st.duration }; });
    var live = r.phase !== 'ended';
    var body = [];
    if (calls.length) body.push(h(P.ToolGroup, { key: 'tg', calls: calls, open: live }));
    s.batches.filter(function (b) { return b.runId === r.id; }).forEach(function (b) {
      var cp = s.checkpoints.filter(function (c) { return c.batchId === b.id; })[0];
      if (cp) body.push(h(P.EventLine, { key: 'cp' + b.id, icon: 'undo', actions: [{ label: '回到这里', onClick: function () { dispatch({ id: 'restoreCheckpoint', checkpointId: cp.id }); } }] }, '已存检查点：' + cp.label));
      if (b.kind === 'integration') body.push(h(P.EventLine, { key: 'int' + b.id, icon: 'merge', tone: 'ok' }, b.label + '：产生待审阅的目标版本（第 ' + b.n + ' 批），没有提交'));
      body.push(h(P.ChangeCard, { key: 'cc' + b.id, files: b.files.map(function (f) { return { path: f.path, added: f.added, removed: f.removed }; }), undone: b.undone, onUndo: function () { if (cp) dispatch({ id: 'restoreCheckpoint', checkpointId: cp.id }); }, onRedo: function () {}, onView: function () { go({ panel: true, panelTab: 'changes' }); } }));
      if (b.restore && b.restore.status === 'held') body.push(h(P.Notice, { key: 'held' + b.id, tone: 'warn', icon: 'alert', title: '恢复第 ' + b.n + ' 批：整批暂缓', actions: h(F, null, h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'restoreNonConflicting' }); } }, '只恢复无冲突项'), h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'mergeManually' }); } }, '手动合并')) }, b.restore.conflicts.join('、') + ' 在这批之后又被修改过，不能自动覆盖'));
      if (b.restore && b.restore.status === 'partial') body.push(h(P.Notice, { key: 'part' + b.id, tone: 'info', icon: 'undo', title: '部分恢复的结果' }, '已恢复：' + (b.restore.restored.join('、') || '无') + '；未动（冲突）：' + b.restore.skipped.join('、') + '。Git 暂存区保持'));
    });
    s.approvals.filter(function (a) { return a.runId === r.id; }).forEach(function (a) {
      if (a.status === 'pending') body.push(h(P.PermissionPrompt, { key: a.id, kind: a.kind, target: a.target, reason: '安装依赖后才能运行应用，需要从 npm 下载。', details: [['工作目录', s.project.workspace.path], ['会访问', 'registry.npmjs.org'], ['会改', 'package.json · node_modules/']], always: h(F, null, '总是允许 ', code('npm install')), onAllow: function () { dispatch({ id: 'approve' }); }, onAlways: function () { dispatch({ id: 'approve' }); }, onDeny: function () { dispatch({ id: 'deny' }); } }));
      else if (a.status === 'stale') body.push(h(P.Notice, { key: a.id, tone: 'warn', icon: 'alert', title: '这条审批已失效' }, '运行 ', code(a.target), ' · ' + a.note + '。旧答复不授权新动作，新的执行会重新询问'));
      else body.push(h(P.PermissionPrompt, { key: a.id, decision: a.status, target: a.target }));
    });
    s.subagents.filter(function (x) { return x.runId === r.id; }).forEach(function (x) {
      body.push(h(P.ToolCall, { key: x.id, tool: 'agent', target: x.role + ' · ' + x.name, state: x.state === 'failed' ? 'failed' : (x.state === 'running' ? 'running' : undefined), meta: subMeta(x), onOpen: function () { go({ panel: true, panelTab: 'agents', agentOpen: x.id }); } }));
      if (x.integration === 'conflict') body.push(h(P.Notice, { key: 'cf' + x.id, tone: 'err', icon: 'merge', title: '整合「' + x.name + '」暂停：目标版本已变', actions: h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'resolveConflict', subId: x.id }); } }, '处理冲突后继续') }, '三方核对发现 ' + x.conflictWith.join('、') + ' 已不是它的基线版本；其他分支不受影响'));
    });
    if (s.verification && s.verification.runId === r.id) body.push(h(P.VerifyReport, { key: 'vr', checks: s.verification.checks, requirements: s.verification.requirements, verdict: s.verification.verdict, onRerun: function () { dispatch({ id: 'agentRunsVerification', outcome: 'pass' }); } }));
    if (r.phase === 'pausing') body.push(h(P.Notice, { key: 'st', tone: 'info', icon: 'pause', title: '正在暂停' }, '不再派发新步骤；等「' + (r.inflight ? r.inflight.label : '') + '」到达可继续边界后才是“已暂停”'));
    if (r.phase === 'paused') body.push(h(P.Notice, { key: 'st', tone: 'info', icon: 'pause', title: '已暂停', actions: h(F, null, h(P.Button, { size: 'sm', icon: 'play', onClick: function () { dispatch({ id: 'resume', runId: r.id }); } }, '继续'), h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'stop', runId: r.id }); } }, '结束')) }, r.writerLock ? '写入占用保留：子进程仍在运行' : '写入占用已释放；继续时重验权限与磁盘版本，下次写入开新批次'));
    if (r.phase === 'stopping') body.push(h(P.Notice, { key: 'st', tone: 'warn', icon: 'stop', title: '正在停止' }, '协作取消中；宽限到期后对本次拥有的本地进程强制终止'));
    if (live && r.waiting && r.waiting.reason === 'provider') body.push(h(P.Notice, { key: 'pv', tone: 'warn', icon: 'alert', title: 'Provider 流中断' }, '没有 final 事件：已收到的内容保留并标明缺口，核对后再重试'));
    if (live && r.connection === 'lost') body.push(h(P.Notice, { key: 'cn', tone: 'err', icon: 'alert', title: '失去控制／观测连接', actions: h(P.Button, { size: 'sm', icon: 'refresh', onClick: function () { dispatch({ id: 'reconnect' }); } }, '重连') }, '停止新调度；失联不等于已停止，资源占用保留'));
    if (r.phase === 'ended' && r.endReason === 'completed') body.push(h(P.ChatMessage, { key: 'reply', meta: MODEL }, r.reply));
    if (r.phase === 'ended' && r.endReason === 'stopped' && !r.stopPending) body.push(h(P.EventLine, { key: 'end', icon: 'stop', tone: 'err' }, 'Run #' + r.id + ' 已停止 · 目标仍是进行中'));
    if (r.stopPending) body.push(h(P.Notice, { key: 'sp', tone: 'warn', icon: 'alert', title: '已停止，但停止未决', actions: h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'confirmChildExited' }); } }, '核实已退出') }, r.stopPending.unconfirmed.join('、') + ' 无法确认已退出；写入占用保留，依赖它的操作阻塞'));
    if (r.phase === 'ended' && r.endReason === 'crashed') body.push(h(P.Notice, { key: 'cr', tone: 'err', icon: 'alert', title: 'Provider 崩溃，Run #' + r.id + ' 中断', actions: h(P.Button, { size: 'sm', icon: 'play', onClick: function () { dispatch({ id: 'continueAfterCrash' }); } }, '继续（新 Run）') }, '已恢复事实记录；不自动重放工具或重启服务，等你明确继续'));
    if (r.phase === 'ended' && r.endReason === 'completed' && calls.length) {
      var folded = body.filter(function (x) { return x.key === 'tg'; });
      var rest = body.filter(function (x) { return x.key !== 'tg'; });
      return h(F, { key: 'run' + r.id }, h(P.TurnFold, { duration: M.fmtElapsed(r.steps.length * 23) }, folded), rest);
    }
    return h(F, { key: 'run' + r.id }, body);
  }
  function Stream(s, view, go, dispatch) {
    var items = [];
    s.turns.forEach(function (t) {
      var queued = s.queued.some(function (x) { return x.turnN === t.n; });
      var inRunQueue = s.runs.some(function (r) { return r.queue.indexOf(t.n) >= 0; });
      var meta = queued ? '排队中' : (inRunQueue ? '已接受 · 等安全边界再生效' : (t.kind === 'followup' && t.status === 'applied' ? '已加入执行' : null));
      items.push(h(P.ChatMessage, { key: 'u' + t.n, role: 'user', meta: meta }, t.text));
      s.runs.filter(function (r) { return r.turnN === t.n; }).forEach(function (r) { items.push(runBlock(s, r, view, go, dispatch)); });
    });
    return h('div', { className: 'du-stream' }, items);
  }
  function Dock(s, dispatch) {
    var r = liveRun(s);
    var bar = null;
    if (r) {
      var state = r.phase === 'paused' ? 'paused' : (r.waiting ? (r.waiting.reason === 'provider' ? 'retrying' : 'waiting') : 'running');
      bar = h(P.RunBar, { state: state, step: r.step || '—', elapsed: M.fmtElapsed(r.steps.length * 23), queue: r.queue.map(function (n) { return turnText(s, n); }), onPause: function () { dispatch({ id: 'pause', runId: r.id }); }, onResume: function () { dispatch({ id: 'resume', runId: r.id }); }, onStop: function () { dispatch({ id: 'stop', runId: r.id }); } });
    }
    return h('div', { className: 'du-dock' }, bar, h(P.Composer, { running: !!r, model: MODEL, effort: 'max', contextRatio: Math.min(0.9, 0.08 + s.trace.requests.length * 0.03), placeholder: r ? '补充说明，或排一个后续请求' : (s.task ? '继续这个任务，或说一个新目标' : '说说你想做什么'), onSubmit: function (text) { dispatch({ id: s.task ? 'followUp' : 'sendTask', text: text }); }, onStop: function () { if (r) dispatch({ id: 'stop', runId: r.id }); } }));
  }
  function ChatMain(s, view, go, dispatch) {
    var head = h(P.TitleBar, { title: s.session ? s.session.title : '新会话', actions: Actions(view, go) });
    if (!s.session) {
      return h('main', { className: 'du-main' }, head, h('div', { className: 'du-center' },
        h(P.Welcome, { project: s.project ? s.project.name : undefined, branch: s.git ? s.git.branch : undefined, recent: [] },
          h(P.Composer, { model: MODEL, effort: 'max', placeholder: s.project ? '说说你想做什么' : '先选一个项目目录', onSubmit: function (text) { dispatch({ id: 'sendTask', text: text }); } }),
          s.project ? null : h('div', { className: 'pt-welcome-row' },
            h(P.Button, { icon: 'folder', onClick: function () { dispatch({ id: 'openEmptyDir' }); } }, '打开空目录 todo-app'),
            h(P.Button, { icon: 'branch', onClick: function () { dispatch({ id: 'openGitDir' }); } }, '打开 Git 项目 notes-app')))));
    }
    return h('main', { className: 'du-main' }, head, h('div', { className: 'du-scroll', id: 'pt-stream-scroll' }, Stream(s, view, go, dispatch)), Dock(s, dispatch));
  }

  /* ---------- 右侧栏 ---------- */
  function fileRow(s, b, f, dispatch) {
    var pending = f.review === 'pending';
    return h('div', { className: 'pt-file', key: f.path },
      h('span', { className: 'path', title: f.path }, f.path),
      h('span', { className: 'pm' }, h('span', { className: 'add' }, '+' + f.added), ' ', h('span', { className: 'del' }, '−' + f.removed)),
      reviewTag(f),
      pending ? h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'acceptFile', path: f.path }); } }, '接受此文件') : null,
      pending ? h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'rejectFile', path: f.path }); } }, '拒绝此文件') : null);
  }
  function ChangesTab(s, view, go, dispatch) {
    var parts = [];
    if (s.git) parts.push(h(P.Segmented, { key: 'scope', stretch: true, role: 'tablist', label: '审阅范围', value: view.scope, options: [{ value: 'session', label: '本会话批次改动' }, { value: 'repo', label: '仓库未提交改动' }], onChange: function (v) { go({ scope: v }); } }));
    if (view.scope === 'repo' && s.git) {
      var rows = [];
      s.git.staged.forEach(function (p) { rows.push(h('div', { className: 'pt-file', key: 'st' + p }, h('span', { className: 'path' }, p), h(P.Tag, { tone: 'outline' }, '已暂存'))); });
      Object.keys(s.disk).forEach(function (p) { var d = s.disk[p]; if (!d.exists) return; var staged = s.git.staged.indexOf(p) >= 0; var changed = d.version > 1 || d.writer === 'agent' || s.git.dirty.indexOf(p) >= 0; if (!changed) return; rows.push(h('div', { className: 'pt-file', key: 'wt' + p }, h('span', { className: 'path' }, p), h(P.Tag, { tone: 'outline' }, staged ? '工作区与暂存区不同' : '未暂存'), d.writer === 'agent' ? h(P.Tag, { tone: 'brand' }, 'durio 改动') : null)); });
      parts.push(h('div', { className: 'du-nav-h', key: 'h' }, '仓库未提交改动 · 工作区差异与暂存差异分别显示'));
      parts.push(h('div', { key: 'rows' }, rows));
      parts.push(h(P.CommitBox, { key: 'cb', branch: s.git.branch, ahead: 0, behind: 0, rows: 3, message: '', commitLabel: '提交所选文件' }));
    } else {
      if (!s.batches.length) parts.push(h('div', { className: 'du-stack', key: 'empty' }, h(P.Notice, { tone: 'info' }, '还没有改动批次。Agent 第一次写入前会先建基线和检查点')));
      s.batches.slice().reverse().forEach(function (b) {
        var hasPending = b.files.some(function (f) { return f.review === 'pending'; });
        parts.push(h('div', { className: 'du-nav-h', key: 'bh' + b.id }, '第 ' + b.n + ' 批 · ' + b.label + (b.kind === 'integration' ? '（整合）' : '') + (b.undone ? ' · 已恢复' : '')));
        parts.push(h('div', { key: 'bf' + b.id }, b.files.map(function (f) { return fileRow(s, b, f, dispatch); })));
        if (hasPending) parts.push(h('div', { className: 'pt-actions', key: 'ba' + b.id }, h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'acceptAll' }); } }, '整批接受'), h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'rejectAll' }); } }, '整批拒绝')));
        if (b.restore && b.restore.status === 'held') parts.push(h('div', { className: 'pt-actions', key: 'bheld' + b.id }, h(P.Tag, { tone: 'outline', icon: 'alert' }, '恢复暂缓：' + b.restore.conflicts.join('、')), h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'restoreNonConflicting' }); } }, '只恢复无冲突项')));
      });
    }
    var cps = [{ kind: 'current', label: '现在', meta: pendingCount(s) + ' 个文件待审阅' }];
    s.checkpoints.slice().reverse().forEach(function (c) { var b = s.batches.filter(function (x) { return x.id === c.batchId; })[0]; cps.push({ id: c.id, label: c.label, meta: '自动保存' + (b && b.undone ? ' · 已回到这里' : '') }); });
    if (s.git) cps.push({ kind: 'commit', label: 'fix(upload): 失败的分片单独重传', meta: '昨天 18:40 · 已提交' });
    parts.push(h('div', { className: 'du-stats-sep', key: 'sep' }));
    parts.push(h('div', { className: 'du-nav-h', key: 'cph' }, '检查点'));
    parts.push(h(P.CheckpointList, { key: 'cpl', items: cps, onRestore: function (c) { if (c.id) dispatch({ id: 'restoreCheckpoint', checkpointId: c.id }); }, onCompare: function () {} }));
    return h(F, null, parts);
  }
  function pendingCount(s) { var n = 0; s.batches.forEach(function (b) { b.files.forEach(function (f) { if (f.review === 'pending') n += 1; }); }); return n; }
  function StepsTab(s, go) {
    var r = cur(s);
    if (!r) return h('div', { className: 'du-stack' }, h(P.Notice, { tone: 'info' }, '还没有执行'));
    return h(P.StepList, { summary: r.steps.length + ' 步 · ' + M.fmtElapsed(r.steps.length * 23) + ' · Run #' + r.id, steps: r.steps, onOpenTrace: function () { go({ screen: 'trace' }); } });
  }
  function AgentsTab(s, view, go, dispatch) {
    if (!s.subagents.length) return h('div', { className: 'du-stack' }, h(P.Notice, { tone: 'info' }, '还没有子智能体。派生后这里列出每个子任务、结果包与整合状态'));
    if (view.agentOpen) {
      var x = s.subagents.filter(function (y) { return y.id === view.agentOpen; })[0];
      if (x) return h(P.SubagentView, { name: x.name, role: x.role, model: MODEL, branch: x.copy ? x.copy.path : undefined, state: x.state, onBack: function () { go({ agentOpen: null }); } },
        h(P.ChatMessage, { role: 'user' }, x.writes ? '在你自己的副本里完成「' + x.name + '」：基线是当前磁盘（含未提交内容）；交付文件、相对基线的改动和验证证据。' : '只读检查上传改动，问题写进 review.md，不要改代码。'),
        h(P.ToolGroup, { calls: x.files.length ? x.files.map(function (p) { return { tool: 'edit', target: p, added: 24, removed: 6 }; }) : [{ tool: 'read', target: 'src/upload/index.ts', meta: '140 行' }] }),
        x.state === 'running' ? h(P.Thinking, { state: 'running', seconds: 3 }, '继续处理。') : h(P.ChatMessage, null, x.state === 'failed' ? '失败：分支隔离，产物保留未整合。' : '结果包已提交：结论、交付版本、相对基线的改动与验证证据。'),
        x.result && x.writes ? h(P.ChangeCard, { files: x.files.map(function (p) { return { path: p, added: 24, removed: 6 }; }) }) : null,
        h(P.Notice, { tone: 'info', flat: true }, '只读：要补充指示，回主对话里说'));
    }
    var rows = s.subagents.map(function (x) {
      return h('div', { className: 'pt-file', key: x.id },
        h('span', { className: 'path' }, x.name),
        h(P.Tag, { tone: x.integration === 'conflict' ? 'brand' : 'outline' }, subMeta(x)),
        x.integration === 'ready' ? h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'integrate', subId: x.id }); } }, '整合') : null,
        x.integration === 'conflict' ? h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'resolveConflict', subId: x.id }); } }, '处理冲突') : null,
        x.copy && x.copy.state === 'active' ? h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'reclaimCopy', subId: x.id }); } }, '回收副本') : null,
        x.copy && x.copy.state === 'active' && !x.copy.pinned ? h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'pinCopy', subId: x.id }); } }, '固定') : null);
    });
    return h(F, null,
      h(P.SubagentList, { agents: s.subagents.map(function (x) { return { id: x.id, name: x.name, role: x.role, state: x.state }; }), onOpen: function (a) { go({ agentOpen: a.id }); } }),
      h('div', { className: 'du-stats-sep' }),
      h('div', { className: 'du-nav-h' }, '结果与整合 · 副本保留原因'),
      rows);
  }
  function UsageTab(s, go) {
    var t = M.usageTotals(s.trace), c = M.costEstimate(s.trace);
    return h(F, null, h(P.StatList, { items: [
      { label: '已知输入 tokens', value: fmtK(t.input), hint: t.missingAttempts ? '只是已知小计，不含缺失的尝试' : undefined },
      { label: '已知输出 tokens', value: fmtK(t.output) },
      { label: '用量缺失', value: t.missingAttempts ? t.missingAttempts + ' 次尝试' : '无' },
      { sep: true },
      { label: '估算费用', value: c.amount == null ? '未记录' : '≈¥' + c.amount.toFixed(3) + (c.coverage === 'partial' ? '（部分）' : ''), hint: c.priceVersion + '，不是账单' },
      { label: '历史缺口', value: t.erased ? '已清除 ' + t.erased + ' 条' : '无' },
      { sep: true },
      { label: '模型', value: MODEL + ' · max' },
      { label: '权限', value: '受控自动开发' } ] }),
      h('div', { className: 'pt-actions' }, h(P.Button, { size: 'sm', variant: 'ghost', icon: 'chart', onClick: function () { go({ screen: 'trace' }); } }, '在追踪中查看每个请求')));
  }
  function Panel(s, view, go, dispatch) {
    var tabs = [
      { id: 'changes', label: '改动', count: pendingCount(s) || undefined, content: ChangesTab(s, view, go, dispatch) },
      { id: 'steps', label: '过程', content: StepsTab(s, go) },
      { id: 'agents', label: '子智能体', count: s.subagents.length || undefined, content: AgentsTab(s, view, go, dispatch) },
      { id: 'usage', label: '用量', content: UsageTab(s, go) } ];
    return h(P.SidePanel, { key: view.panelTab + (view.agentOpen || ''), tabs: tabs, active: view.panelTab, wide: view.panelTab === 'agents' && !!view.agentOpen, onClose: function () { go({ panel: false }); } });
  }

  /* ---------- 任务视图 ---------- */
  function TasksScreen(s, view, go, dispatch) {
    var tasks = [], proj = s.project ? s.project.name : '—';
    s.runs.forEach(function (r) {
      var st = r.phase === 'running' ? (r.waiting ? 'waiting' : 'running') : r.phase === 'pausing' ? 'running' : r.phase === 'paused' ? 'paused' : r.phase === 'stopping' ? 'running' : (r.stopPending ? 'waiting' : (r.endReason === 'crashed' ? 'failed' : 'done'));
      var step = r.stopPending ? '停止未决：' + r.stopPending.unconfirmed.join('、') + ' 未确认退出' : (r.phase === 'ended' ? (r.endReason === 'completed' ? '已完成 · 改动待审阅' : M.END_LABEL[r.endReason]) : (r.step || M.PHASE_LABEL[r.phase]));
      tasks.push({ id: 'run' + r.id, title: (s.task ? s.task.title : '') + ' · Run #' + r.id, state: st, project: proj, step: step, progress: [Math.min(r.steps.length, 6), 6], stats: [M.fmtElapsed(r.steps.length * 23)] });
    });
    s.queued.forEach(function (q, i) { tasks.push({ id: 'q' + q.turnN, title: turnText(s, q.turnN), state: 'queued', project: proj, step: '排在第 ' + (i + 1) + ' 位 · ' + q.reason, stats: [] }); });
    s.subagents.forEach(function (x) { tasks.push({ id: x.id, title: x.role + ' · ' + x.name, state: x.state === 'running' ? 'running' : x.state === 'failed' ? 'failed' : 'done', project: proj, step: subMeta(x), stats: [] }); });
    s.children.filter(function (c) { return c.state !== 'exited'; }).forEach(function (c) { tasks.push({ id: c.id, title: c.name, state: 'process', project: proj, step: c.state === 'unconfirmed' ? '未确认退出 · Run #' + c.runId + ' 的子进程' : 'localhost:' + c.port + ' · Run #' + c.runId + ' 的子进程', stats: ['运行中'] }); });
    s.jobs.forEach(function (j) { tasks.push({ id: j.id, title: j.name, state: j.state === 'exited' ? 'done' : 'process', project: proj, step: j.state === 'exited' ? '已退出' : 'localhost:' + j.port + ' · 后台作业 · ' + j.authority, stats: [] }); });
    var crashed = s.runs.filter(function (r) { return r.endReason === 'crashed' && r === cur(s); })[0];
    var main = h('main', { className: 'du-main' }, h('div', { className: 'du-scroll' }, h('div', { className: 'du-page' },
      h('div', { className: 'du-page-h' }, h('div', { className: 'du-page-ht' }, h('h1', { className: 'du-settings-t' }, '任务'), h('div', { className: 'du-settings-sub' }, tasks.filter(function (t) { return t.state === 'running'; }).length + ' 个运行中 · ' + tasks.filter(function (t) { return t.state === 'waiting' || t.state === 'failed'; }).length + ' 个等你处理 · ' + s.queued.length + ' 个排队'))),
      s.window === 'closed' ? h(P.Notice, { tone: 'info', title: '窗口已关闭（模拟）', actions: h(P.Button, { size: 'sm', onClick: function () { dispatch({ id: 'reopenWindow' }); } }, '重新打开') }, '应用在后台继续维护任务、终端与后台作业') : null,
      crashed ? h(P.Notice, { tone: 'warn', title: 'Provider 崩溃中断了「' + s.task.title + '」', actions: h(P.Button, { size: 'sm', icon: 'play', onClick: function () { dispatch({ id: 'continueAfterCrash' }); } }, '继续运行') }, '已恢复事实记录；不自动重放工具或重启服务') : null,
      tasks.length ? h(P.TaskList, { tasks: tasks,
        onOpen: function () { go({ screen: 'chat' }); },
        onPause: function (t) { if (t.id.indexOf('run') === 0) dispatch({ id: 'pause', runId: Number(t.id.slice(3)) }); },
        onResume: function (t) { if (t.id.indexOf('run') === 0) dispatch({ id: 'resume', runId: Number(t.id.slice(3)) }); },
        onStop: function (t) { if (t.id.indexOf('run') === 0) dispatch({ id: 'stop', runId: Number(t.id.slice(3)) }); else if (t.id.indexOf('job') === 0) dispatch({ id: 'stopJob' }); else if (t.id.indexOf('proc') === 0) dispatch({ id: 'confirmChildExited' }); },
        onRestart: function () { dispatch({ id: 'continueAfterCrash' }); } }) : h(P.Notice, { tone: 'info' }, '没有任务'))));
    return h('div', { className: 'du-win' }, Sidebar(s, view, go, dispatch), main);
  }

  /* ---------- 追踪视图 ---------- */
  function sumKnown(q, k) {
    var sum = 0, missing = 0;
    q.attempts.forEach(function (a) { var u = a.usage[k]; if (u.src === 'missing') missing += 1; else sum += u.v; });
    if (missing === q.attempts.length) return '未返回';
    return fmtNum(sum) + (missing ? '（部分）' : '');
  }
  function reqCost(q) {
    var sum = 0, missing = 0;
    q.attempts.forEach(function (a) { if (a.usage.input.src === 'missing' || a.usage.output.src === 'missing') { missing += 1; return; } sum += (a.usage.input.v / 1000) * M.PRICE.input + (a.usage.output.v / 1000) * M.PRICE.output; });
    if (missing === q.attempts.length) return '未知（用量缺失）';
    return '≈¥' + sum.toFixed(4) + (missing ? '（部分）' : '');
  }
  function detailProps(s, q, view, go) {
    var last = q.attempts[q.attempts.length - 1];
    var cleaned = q.content === 'cleaned';
    var userText = q.turnN ? turnText(s, q.turnN) : '（系统来源，没有用户输入）';
    return {
      title: '请求 #' + q.n, subtitle: q.purpose + ' · Run #' + q.runId + ' · ' + q.agent + ' · ' + q.time,
      status: { state: last.status === 'ok' ? 'ok' : 'err', text: attemptLabel(last) + (cleaned ? ' · 内容已清理' : '') },
      stats: [['输入', usageText(last.usage.input)], ['缓存', usageText(last.usage.cached)], ['输出', usageText(last.usage.output)], ['尝试', q.attempts.length + ' 次'], ['费用', reqCost(q)]],
      params: [['model', MODEL], ['stream', 'true'], ['max_tokens', '8,192'], ['request_id', 'req_' + q.id], ['Authorization', '[已脱敏]'], ['api_key', '[已脱敏：OPENAI_API_KEY]'], ['来源', 'Run #' + q.runId + ' · Turn ' + (q.turnN || '—') + ' · ' + q.agent], ['用途', q.purpose], ['finish_reason', last.final ? 'tool_calls' : '—（无 final）']],
      messages: cleaned ? [{ role: 'system', content: '内容已清理：Prompt、回复、流内容与附件及其索引已移除。保留脱敏后的来源骨架、用量与费用依据。', open: true }] : [
        { role: 'system', tokens: 8960, content: '你是 durio，在用户的电脑上运行的 coding 智能体。先读再改；改完运行相关测试。\n…' },
        { role: 'tools', tokens: 3120, preview: 'read · edit · write · bash', content: '[{"type":"function","function":{"name":"read",…}}, …]' },
        { role: 'user', tokens: 42, content: userText, open: true },
        { role: 'assistant', tokens: last.usage.output.v || undefined, preview: q.purpose, content: last.final ? '{"tool_calls":[…]}' : '（无 final：流在生成中中断；已收到的增量保留，标为采集缺口）' } ],
      request: cleaned ? '（内容已清理）' : '{\n  "model": "' + MODEL + '",\n  "stream": true,\n  "headers": { "Authorization": "[已脱敏]" },\n  "api_key": "[已脱敏：OPENAI_API_KEY]",\n  "messages": [\n    { "role": "system", "content": "你是 durio，…" },\n    { "role": "user", "content": "' + userText + '" }\n  ]\n}',
      response: {
        text: last.final && !cleaned ? '（回复文字）' : undefined,
        meta: [['prompt_tokens', usageText(last.usage.input)], ['cache', usageText(last.usage.cached)], ['completion_tokens', usageText(last.usage.output)], ['脱敏', last.redactions.join('、')], ['采集缺口', last.gaps.length ? last.gaps.join('、') : '无']],
        raw: cleaned ? '（内容已清理）' : (last.final ? '{\n  "id": "req_' + q.id + '",\n  "usage": { "prompt_tokens": ' + last.usage.input.v + ', "completion_tokens": ' + last.usage.output.v + ' }\n}' : '无 final 事件（采集缺口）：' + last.gaps.join('；'))
      },
      spansTitle: '发送尝试（同一 ModelRequest）',
      spans: q.attempts.map(function (a, i) { return { kind: 'llm', name: '尝试 ' + (i + 1) + ' · ' + attemptLabel(a), start: i * 1300, duration: a.status === '429' ? 300 : 1100, state: a.status === 'ok' ? undefined : 'failed', selected: i === q.attempts.length - 1 }; }),
      tab: view.reqTab,
      onClose: function () { go({ screen: 'chat' }); }
    };
  }
  function TraceScreen(s, view, go, dispatch) {
    var reqs = s.trace.requests, t = M.usageTotals(s.trace), c = M.costEstimate(s.trace);
    var selId = view.selectedReq && reqs.some(function (q) { return q.id === view.selectedReq; }) ? view.selectedReq : (reqs.length ? reqs[reqs.length - 1].id : null);
    var sel = reqs.filter(function (q) { return q.id === selId; })[0] || null;
    var n429 = 0, nCut = 0; reqs.forEach(function (q) { q.attempts.forEach(function (a) { if (a.status === '429') n429 += 1; if (a.status === 'stream-cut') nCut += 1; }); });
    var scope = [{ id: 'all', label: '所有项目', icon: 'stack', meta: fmtK(t.input + t.output), open: true, children: s.project ? [{ id: 'p1', label: s.project.name, icon: 'folder', meta: fmtK(t.input + t.output), open: true, children: s.session ? [{ id: 's1', label: s.session.title, meta: fmtK(t.input + t.output) }] : [] }] : [] }];
    var side = h('aside', { className: 'du-side' },
      h('div', { className: 'du-side-top' }, lights(), h(P.IconButton, { icon: 'arrow-left', label: '返回对话', onClick: function () { go({ screen: 'chat' }); } })),
      h('div', { className: 'du-side-scroll' }, h('div', { className: 'du-obs-nav' },
        h(P.Segmented, { stretch: true, label: '追踪、评测与审计', value: 'trace', options: [{ value: 'trace', label: '追踪' }, { value: 'eval', label: '评测' }, { value: 'audit', label: '审计' }] }),
        h(P.ScopeTree, { nodes: scope, activeId: 's1' }))));
    var tiles = [
      { label: '请求', value: fmtNum(t.requests), sub: t.erased ? '已清除 ' + t.erased + ' 条 · 历史不完整' : t.attempts + ' 次发送尝试' },
      { label: '输入 tokens', value: fmtK(t.input), sub: t.missingAttempts ? '已知小计 · ' + t.missingAttempts + ' 次尝试缺失' : '完整' },
      { label: '输出 tokens', value: fmtK(t.output), sub: t.missingAttempts ? '已知小计' : '完整' },
      { label: '估算费用', value: c.amount == null ? '未记录' : '≈¥' + c.amount.toFixed(2), sub: c.coverage === 'partial' ? '部分估算 · ' + c.missingAttempts + ' 次尝试缺失' : (c.coverage === 'gap' ? '历史不完整' : c.priceVersion) },
      { label: '失败／缺口', value: String(t.failed), sub: '429 × ' + n429 + ' · 流中断 × ' + nCut } ];
    var cols = [{ key: 't', label: '时间', width: 72 }, { key: 'p', label: '用途' }, { key: 'src', label: '来源', width: 118 }, { key: 'att', label: '尝试', num: true, width: 44 }, { key: 'in', label: '输入', num: true, width: 76 }, { key: 'out', label: '输出', num: true, width: 70 }, { key: 'st', label: '状态', width: 88 }];
    var rows = reqs.slice().reverse().map(function (q) {
      var last = q.attempts[q.attempts.length - 1];
      return { id: q.id, cells: { t: q.time, p: '#' + q.n + ' · ' + q.purpose + (q.content === 'cleaned' ? ' · 内容已清理' : ''), src: 'Run #' + q.runId + (q.agent !== '主智能体' ? ' · ' + q.agent : ''), att: q.attempts.length, in: sumKnown(q, 'input'), out: sumKnown(q, 'output'), st: h(P.Status, { state: last.status === 'ok' ? 'ok' : 'err' }, attemptLabel(last)) } };
    });
    var auth = s.trace.auth.filter(function (a) { return a.status === 'active'; })[0];
    var main = h('main', { className: 'du-main' }, h('div', { className: 'du-scroll' }, h('div', { className: 'du-obs' },
      h('div', { className: 'du-obs-h' }, h('div', { className: 'du-obs-ht' }, h('div', { className: 'du-crumb' }, (s.project ? s.project.name : '所有项目') + ' ›'), h('h1', { className: 'du-obs-t' }, s.session ? s.session.title : '—')), h(P.Select, { label: '时间范围', value: '今天', options: ['今天', '近 7 天', '近 30 天'] })),
      auth ? h(P.Notice, { tone: 'info', icon: 'key', title: auth.subject + ' 可只读查询' + auth.scope, actions: h(P.Button, { size: 'sm', variant: 'ghost', onClick: function () { dispatch({ id: 'revokeReadonly' }); } }, '撤销') }, '用途：' + auth.purpose + '；查询不绕过脱敏，撤销立即生效') : null,
      h(P.StatTiles, { items: tiles }),
      h('div', { className: 'du-obs-sec' },
        h(P.QueryBar, { filters: [{ key: '会话', value: s.session ? s.session.title : '—' }], count: reqs.length + ' 个请求' + (t.erased ? '（已清除 ' + t.erased + ' 条）' : '') }),
        h('div', { className: 'pt-actions' },
          h(P.Button, { size: 'sm', variant: 'ghost', icon: 'eye-off', disabled: !sel, onClick: function () { if (sel) dispatch({ id: 'cleanupContent', reqId: sel.id }); } }, '内容清理（选中）'),
          h(P.Button, { size: 'sm', variant: 'danger', icon: 'trash', disabled: !sel, onClick: function () { if (sel) dispatch({ id: 'eraseRequest', reqId: sel.id }); } }, '彻底清除（选中）'),
          h(P.Button, { size: 'sm', variant: 'ghost', icon: 'download', onClick: function () { dispatch({ id: 'exportJson' }); } }, '导出 JSON＋附件'),
          h(P.Button, { size: 'sm', variant: 'ghost', icon: 'download', onClick: function () { dispatch({ id: 'exportCsv' }); } }, '导出 CSV'),
          auth ? null : h(P.Button, { size: 'sm', variant: 'ghost', icon: 'key', onClick: function () { dispatch({ id: 'grantReadonly' }); } }, '授权扩展只读查询')),
        reqs.length ? h(P.DataTable, { columns: cols, rows: rows, selectedId: selId, onSelect: function (row) { go({ selectedReq: row.id }); }, sortKey: 't', sortDir: 'desc' }) : h(P.Notice, { tone: 'info' }, '还没有请求' + (t.erased ? '；已清除 ' + t.erased + ' 条' : ''))))));
    var detail = sel ? h(P.RequestDetail, Object.assign({ key: sel.id + '/' + sel.content + '/' + sel.attempts.map(function (a) { return a.revisions; }).join('') }, detailProps(s, sel, view, go)))
      : h('aside', { className: 'du-side' }, h('div', { className: 'du-stack' }, h(P.Notice, { tone: 'info' }, '选中一个请求，这里显示它的参数、Prompt、请求体、回复与时间线')));
    return h('div', { className: 'du-win du-win-panel-wide' }, side, main, detail);
  }

  /* ---------- durio 窗口 ---------- */
  function DurioWindow(s, view, go, dispatch) {
    if (view.screen === 'trace') return TraceScreen(s, view, go, dispatch);
    if (view.screen === 'tasks') return TasksScreen(s, view, go, dispatch);
    var panel = view.panel && s.session ? Panel(s, view, go, dispatch) : null;
    var cls = 'du-win' + (panel ? (view.panelTab === 'agents' && view.agentOpen ? ' du-win-panel-wide' : ' du-win-panel') : '');
    return h('div', { className: cls }, Sidebar(s, view, go, dispatch), ChatMain(s, view, go, dispatch), panel);
  }

  /* ---------- 外壳 ---------- */
  function btn(label, onClick, opts) { opts = opts || {}; return h('button', { type: 'button', className: 'pt-btn' + (opts.primary ? ' primary' : ''), 'data-on': opts.on ? 'true' : 'false', onClick: onClick, key: opts.key, title: opts.title, disabled: opts.disabled }, label); }
  function App() {
    var ss = React.useState(function () { return M.initial(); }); var s = ss[0], setS = ss[1];
    var vv = React.useState({ screen: 'chat', panel: false, panelTab: 'changes', agentOpen: null, selectedReq: null, reqTab: 'response', scope: 'session', left: 'guide' }); var view = vv[0], setView = vv[1];
    var gg = React.useState({ id: SCENARIOS[0].id, next: 0, started: false }); var guide = gg[0], setGuide = gg[1];
    var tt = React.useState('system'); var theme = tt[0], setTheme = tt[1];
    var frameRef = React.useRef(null), stageRef = React.useRef(null), memo = React.useRef({ s: null, rows: null, changed: [] });
    function go(patch) { setView(function (v) { return Object.assign({}, v, patch); }); }
    function dispatch(a) { setS(function (prev) { return M.reduce(prev, a); }); }
    function reset() { setS(M.initial()); setGuide({ id: guide.id, next: 0, started: false }); go({ screen: 'chat', panel: false, agentOpen: null, selectedReq: null }); }
    function startScenario(id) {
      var sc = SCENARIOS.filter(function (x) { return x.id === id; })[0];
      var s0 = sc.setup.reduce(function (acc, a) { return M.reduce(acc, a); }, M.initial());
      setS(s0); setGuide({ id: id, next: 0, started: true });
      var panelFor = { 'stale-accept': 'changes', 'restore-conflict': 'changes', 'subagents': 'agents', 'first-loop': 'changes' };
      go({ screen: 'chat', panel: !!panelFor[id], panelTab: panelFor[id] || 'changes', agentOpen: null, selectedReq: null, left: 'guide', scope: 'session' });
    }
    function runStep(sc, i) { var st = sc.steps[i]; if (st.action) dispatch(st.action); if (st.view) go({ screen: st.view }); setGuide({ id: sc.id, next: i + 1, started: true }); }
    React.useEffect(function () { var el = document.documentElement; if (theme === 'system') el.removeAttribute('data-theme'); else el.setAttribute('data-theme', theme); }, [theme]);
    React.useEffect(function () {
      function fit() { if (!frameRef.current || !stageRef.current) return; var w = frameRef.current.clientWidth; var k = Math.min(1, w / 1280); stageRef.current.style.transform = 'scale(' + k + ')'; frameRef.current.style.height = Math.round(820 * k) + 'px'; }
      fit(); window.addEventListener('resize', fit); return function () { window.removeEventListener('resize', fit); };
    }, []);
    React.useEffect(function () { var el = document.getElementById('pt-stream-scroll'); if (el) el.scrollTop = el.scrollHeight; }, [s, view.screen]);
    if (memo.current.s !== s) { var nr = M.describe(s), old = memo.current.rows; memo.current = { s: s, rows: nr, changed: nr.map(function (r, i) { return old ? old[i][1] !== r[1] : false; }) }; }
    var rows = memo.current.rows, changed = memo.current.changed;
    var sc = SCENARIOS.filter(function (x) { return x.id === guide.id; })[0];
    var groups = []; M.ACTIONS.forEach(function (a) { var g = groups.filter(function (x) { return x.name === a.group; })[0]; if (!g) { g = { name: a.group, items: [] }; groups.push(g); } g.items.push(a); });
    var recent = s.log.slice(-6).reverse();

    var header = h('header', { className: 'pt-head' },
      h('div', { className: 'pt-head-text' },
        h('h1', { className: 'pt-title' }, 'durio 交互原型 · 任务控制、改动接受与追踪查询'),
        h('p', { className: 'pt-q' }, '这个原型回答一个问题：按已经裁定的运行时、文件审阅与追踪语义，用 durio 现有设计稿的组件，“暂停／停止／审批／恢复”“接受／拒绝／回到检查点”“请求查询／缺失用量／清理清除”这些交互放在一起，你能不能一眼看懂它现在处于什么状态、按下去会发生什么。界面是设计系统里的真实组件；底下的状态模型是一份可搬进代码库的纯函数（model.js）。'),
        h('p', { className: 'pt-q pt-hint' }, '怎么用：左边按“引导场景”的顺序点，或切到“自由操作”乱点；每点一下，右边的窗口和“刚才发生了什么”都会更新。右边的窗口本身也能点：标题栏右侧开右侧栏，侧栏底部的图表按钮进追踪，活动按钮进任务。被拒绝的操作会用红底说明原因——那些正是要你判断“这样对不对”的地方。')),
      h('div', { className: 'pt-head-tools' },
        h('span', { className: 'pt-label' }, '主题'),
        btn('跟随系统', function () { setTheme('system'); }, { on: theme === 'system' }),
        btn('淡黄 · Custard', function () { setTheme('light'); }, { on: theme === 'light' }),
        btn('夜 · Husk', function () { setTheme('dark'); }, { on: theme === 'dark' })));

    var left = h('aside', { className: 'pt-left' },
      h('div', { className: 'pt-card' },
        h('div', { className: 'pt-tabs' }, btn('引导场景', function () { go({ left: 'guide' }); }, { on: view.left === 'guide' }), btn('自由操作', function () { go({ left: 'free' }); }, { on: view.left === 'free' }), h('span', { className: 'pt-spacer' }), btn('重置', reset, { title: '回到空白状态' })),
        view.left === 'guide' ? h(F, null,
          h('div', { className: 'pt-scen-list' }, SCENARIOS.map(function (x, i) { return h('button', { key: x.id, type: 'button', className: 'pt-scen', 'data-on': x.id === guide.id ? 'true' : 'false', onClick: function () { startScenario(x.id); } }, (i + 1) + ' · ' + x.title); })),
          h('div', { className: 'pt-scen-body' },
            h('p', { className: 'pt-intro' }, sc.intro),
            h('ul', { className: 'pt-watch' }, sc.watch.map(function (w, i) { return h('li', { key: i }, w); })),
            guide.started ? null : h('p', { className: 'pt-intro' }, h('button', { type: 'button', className: 'pt-btn primary', onClick: function () { startScenario(sc.id); } }, '开始这个场景'), '（会重置到它的起点）'),
            h('div', { className: 'pt-steps' }, sc.steps.map(function (st, i) {
              return h('button', { key: i, type: 'button', className: 'pt-step', 'data-done': i < guide.next ? 'true' : 'false', 'data-next': guide.started && i === guide.next ? 'true' : 'false', disabled: !guide.started, onClick: function () { runStep(sc, i); } }, h('span', { className: 'n' }, i + 1), h('span', null, st.label), st.expectRefused ? h('span', { className: 'pt-expect' }, '预期被拒绝') : null, st.view ? h('span', { className: 'pt-expect' }, '切换视图') : null);
            })),
            guide.started ? h('p', { className: 'pt-intro' }, h('button', { type: 'button', className: 'pt-btn', onClick: function () { startScenario(sc.id); } }, '重新开始这个场景')) : null))
        : h('div', { className: 'pt-free' }, groups.map(function (g) {
          return h('div', { key: g.name }, h('div', { className: 'g' }, g.name), h('div', { className: 'row' }, g.items.map(function (a, i) { return btn(a.label, function () { dispatch(Object.assign({ id: a.id }, a.params || {})); }, { key: a.id + i }); })));
        }))),
      h('div', { className: 'pt-card' },
        h('div', { className: 'pt-card-h' }, '刚才发生了什么'),
        recent.length ? h('ul', { className: 'pt-log' }, recent.map(function (l) { return h('li', { key: l.i, 'data-kind': l.kind }, h('span', { className: 'pt-log-i' }, l.i + ' · '), (l.kind === 'refused' ? '没有照做：' : '') + l.text); })) : h('p', { className: 'pt-intro' }, '还没有动作。')),
      h('div', { className: 'pt-card' },
        h('div', { className: 'pt-card-h' }, '当前状态（模型里的事实）'),
        h('dl', { className: 'pt-state' }, rows.map(function (r, i) { return h(F, { key: r[0] }, h('dt', null, r[0]), h('dd', { 'data-changed': changed[i] ? 'true' : 'false' }, r[1])); }))));

    var main = h('section', { className: 'pt-main' },
      h('div', { className: 'pt-viewbar' },
        h('span', { className: 'pt-label' }, '窗口视图'),
        btn('对话', function () { go({ screen: 'chat' }); }, { on: view.screen === 'chat' }),
        btn('任务', function () { go({ screen: 'tasks' }); }, { on: view.screen === 'tasks' }),
        btn('追踪', function () { go({ screen: 'trace' }); }, { on: view.screen === 'trace' }),
        h('span', { className: 'pt-spacer' }),
        view.screen === 'chat' ? btn(view.panel ? '关闭右侧栏' : '打开右侧栏', function () { go({ panel: !view.panel }); }, { on: view.panel }) : null,
        view.screen === 'chat' && view.panel ? h(F, null, btn('改动', function () { go({ panelTab: 'changes', agentOpen: null }); }, { on: view.panelTab === 'changes' }), btn('过程', function () { go({ panelTab: 'steps', agentOpen: null }); }, { on: view.panelTab === 'steps' }), btn('子智能体', function () { go({ panelTab: 'agents' }); }, { on: view.panelTab === 'agents' }), btn('用量', function () { go({ panelTab: 'usage', agentOpen: null }); }, { on: view.panelTab === 'usage' })) : null),
      h('div', { className: 'pt-frame', ref: frameRef }, h('div', { className: 'pt-stage', ref: stageRef }, DurioWindow(s, view, go, dispatch))),
      h('p', { className: 'pt-foot' }, '原型，不是产品：数字、文件名和模型名都是示意；没有真实的模型调用、文件写入或进程。规则来源：票 09（文件与恢复）、10（执行生命周期）、11（Trace 与用量）、14（多 Agent）、22（工作台）。'));

    return h('div', { className: 'pt-wrap' }, header, h('div', { className: 'pt-body' }, left, main));
  }
  ReactDOM.createRoot(document.getElementById('app')).render(h(App));
}());
