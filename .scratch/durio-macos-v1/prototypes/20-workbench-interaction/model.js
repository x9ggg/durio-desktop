/* durio 交互原型（票 20）· 纯状态模型
   页面只调用 reduce(state, action) 并按新状态渲染；这里没有 DOM、定时器或随机数。
   术语沿用 GLOSSARY.md：Project／Workspace／Session／Task／Turn／Run／ModelRequest／Attempt／
   Change Batch／Code Checkpoint／Background Job／Subagent／Trace。行为按票 09／10／11／14／22 的决议。
   这一文件可整体搬进真实代码库作为领域模型起点；原型页面（index.html）是一次性的。 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) { module.exports = factory(); }
  else { root.DurioProto = factory(); }
}(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  var PRICE = { version: '公开价 2026-10（示例）', currency: 'CNY', input: 0.002, output: 0.008 }; // 每 1K tokens 的参考价
  var PHASE_LABEL = { running: '运行中', pausing: '正在暂停', paused: '已暂停', stopping: '正在停止', ended: '已结束' };
  var END_LABEL = { completed: '正常结束', stopped: '已停止', crashed: '执行中断' };

  function initial() {
    return {
      project: null, session: null, task: null,
      runs: [], queued: [], turns: [], approvals: [], batches: [], checkpoints: [],
      disk: {}, git: null, children: [], jobs: [], subagents: [],
      trace: { requests: [], auth: [], erased: 0 },
      verification: null, window: 'open', log: [], seq: 0
    };
  }

  /* ---------- 小工具 ---------- */
  function clone(s) { return JSON.parse(JSON.stringify(s)); }
  function nextId(s, prefix) { s.seq += 1; return prefix + s.seq; }
  function cur(s) { return s.runs.length ? s.runs[s.runs.length - 1] : null; }
  function runById(s, id) { for (var i = 0; i < s.runs.length; i++) if (s.runs[i].id === id) return s.runs[i]; return null; }
  function busyRun(s) { for (var i = s.runs.length - 1; i >= 0; i--) { var p = s.runs[i].phase; if (p === 'running' || p === 'pausing' || p === 'stopping') return s.runs[i]; } return null; }
  function writersBusy(s) { return !!busyRun(s); }
  function lockHeld(s) {
    for (var i = 0; i < s.runs.length; i++) if (s.runs[i].writerLock) return true;
    for (var j = 0; j < s.jobs.length; j++) if (s.jobs[j].state !== 'exited' && s.jobs[j].writes) return true;
    return false;
  }
  function lockReason(s) {
    for (var i = s.runs.length - 1; i >= 0; i--) { var r = s.runs[i]; if (r.writerLock) return r.stopPending ? 'Run #' + r.id + ' 停止未决' : 'Run #' + r.id + ' 持有写入占用'; }
    for (var j = 0; j < s.jobs.length; j++) if (s.jobs[j].state !== 'exited' && s.jobs[j].writes) return '后台作业 ' + s.jobs[j].name + ' 可能写入';
    return '';
  }
  function log(s, kind, text) { s.log.push({ i: s.log.length + 1, kind: kind, text: text }); return s; }
  function ok(s, t) { return log(s, 'ok', t); }
  function refuse(s, t) { return log(s, 'refused', t); }
  function note(s, t) { return log(s, 'note', t); }
  function turnText(s, n) { for (var i = 0; i < s.turns.length; i++) if (s.turns[i].n === n) return s.turns[i].text; return ''; }
  function waitingLabel(r) {
    if (!r || !r.waiting) return '';
    var w = r.waiting;
    if (w.reason === 'approval') return '审批 · ' + w.detail;
    if (w.reason === 'provider') return 'Provider · ' + w.detail;
    return w.reason + ' · ' + (w.detail || '');
  }
  function writerNote(writer) { return { user: '含你的修改', external: '外部修改', mixed: '归属不确定' }[writer] || null; }
  function pad(n) { return (n < 10 ? '0' : '') + n; }
  function fmtElapsed(sec) { return sec >= 60 ? Math.floor(sec / 60) + ' 分 ' + pad(sec % 60) + ' 秒' : sec + ' 秒'; }

  /* ---------- Trace ---------- */
  function usageField(v, src) { return v == null ? { v: null, src: 'missing' } : { v: v, src: src || 'reported' }; }
  function attempt(s, status, final, u) {
    u = u || {};
    return {
      id: nextId(s, 'att'), status: status, final: final,
      usage: { input: usageField(u.input), cached: usageField(u.cached), output: usageField(u.output) },
      redactions: ['Authorization 头（已脱敏）', 'OPENAI_API_KEY（已脱敏）'],
      gaps: final ? [] : [u.gap || ('无 final 事件：' + (status === '429' ? '服务端返回 429，没有 usage' : '流在' + (u.cut || '生成中') + '中断'))],
      revisions: 0
    };
  }
  function addRequest(s, run, purpose, opts) {
    opts = opts || {};
    var n = s.trace.requests.length + s.trace.erased + 1;
    var attempts = opts.attempts || [attempt(s, 'ok', true, { input: 12480 + n * 310, cached: n > 1 ? 8192 : 0, output: 640 + n * 37 })];
    var req = { id: nextId(s, 'req'), n: n, purpose: purpose, runId: run ? run.id : null, turnN: run ? run.turnN : null, agent: opts.agent || '主智能体', attempts: attempts, content: 'full', time: '14:' + pad(2 + n) + ':' + pad((n * 17) % 60) };
    s.trace.requests.push(req);
    return req;
  }
  function usageTotals(trace) {
    var t = { input: 0, output: 0, cached: 0, attempts: 0, missingAttempts: 0, late: 0, erased: trace.erased, requests: trace.requests.length, failed: 0 };
    trace.requests.forEach(function (r) {
      r.attempts.forEach(function (a) {
        t.attempts += 1; if (a.status !== 'ok') t.failed += 1;
        var miss = false;
        ['input', 'output', 'cached'].forEach(function (k) { var u = a.usage[k]; if (u.src === 'missing') miss = true; else { t[k] += u.v; if (u.late) t.late += 1; } });
        if (miss) t.missingAttempts += 1;
      });
    });
    return t;
  }
  function costEstimate(trace) {
    var t = usageTotals(trace);
    var base = { currency: PRICE.currency, priceVersion: PRICE.version, missingAttempts: t.missingAttempts, erased: trace.erased };
    if (t.attempts === 0) { base.amount = null; base.coverage = 'none'; return base; }
    base.amount = (t.input / 1000) * PRICE.input + (t.output / 1000) * PRICE.output;
    base.coverage = t.missingAttempts ? 'partial' : (trace.erased ? 'gap' : 'complete');
    return base;
  }

  /* ---------- Run ---------- */
  function createRun(s, turnN, why) {
    var id = s.runs.length + 1;
    var run = { id: id, turnN: turnN, phase: 'running', endReason: null, waiting: null, inflight: null, connection: 'connected', stopPending: null, writerLock: true, step: '规划', queue: [], openBatch: null, steps: [{ kind: 'think', label: '已思考', duration: '4s' }], reply: null, verificationId: null };
    s.runs.push(run);
    addRequest(s, run, '规划');
    ok(s, 'Run #' + id + ' 开始（' + why + '）：取得 Workspace 写入归属，执行阶段“运行中”');
    return run;
  }
  function maybeStart(s) {
    if (!busyRun(s) && !lockHeld(s) && s.queued.length) {
      var q = s.queued.shift();
      createRun(s, q.turnN, '排队任务轮到了');
    }
  }
  function needRunning(s) {
    var r = cur(s);
    if (!r || r.phase === 'ended') { refuse(s, '没有运行中的执行；先发送任务'); return null; }
    if (r.phase !== 'running') { refuse(s, 'Run #' + r.id + ' 处于“' + PHASE_LABEL[r.phase] + '”，不开启新步骤'); return null; }
    if (r.connection === 'lost') { refuse(s, 'Run #' + r.id + ' 失联中：失去可靠控制／观测时停止新调度，先重连'); return null; }
    if (r.waiting) { refuse(s, 'Run #' + r.id + ' 正在等待：' + waitingLabel(r) + '；先处理它'); return null; }
    return r;
  }
  function kidsOf(s, r) { return s.children.filter(function (c) { return c.runId === r.id && c.state === 'running'; }); }
  function lockNote(s, r) {
    var kids = kidsOf(s, r);
    return r.writerLock ? '；写入占用保留：子进程 ' + kids.map(function (c) { return c.name; }).join('、') + ' 仍在运行' : '；写入占用已释放，排队的任务可以推进';
  }
  function settlePause(s, r) {
    r.phase = 'paused'; r.inflight = null; r.step = '已暂停';
    r.steps.forEach(function (st) { if (st.state === 'running') delete st.state; });
    r.writerLock = kidsOf(s, r).length > 0;
    maybeStart(s);
  }
  function finishStop(s, r, forced) {
    var kids = kidsOf(s, r);
    r.phase = 'ended'; r.endReason = 'stopped'; r.step = null; r.inflight = null;
    r.steps.forEach(function (st) { if (st.state === 'running') st.state = 'failed'; });
    if (forced && kids.length) {
      kids.forEach(function (c) { c.state = 'unconfirmed'; });
      r.stopPending = { unconfirmed: kids.map(function (c) { return c.name; }) };
      r.writerLock = true;
      return ok(s, '强制终止已发出，但 ' + r.stopPending.unconfirmed.join('、') + ' 无法确认已退出：显示“停止未决”，写入占用保留，依赖它的操作阻塞。信号发送成功、父进程结束都不是全部已停止的证明');
    }
    kids.forEach(function (c) { c.state = 'exited'; });
    r.writerLock = false; r.stopPending = null;
    ok(s, (forced ? '强制终止后 ' : '协作取消完成，') + 'Run #' + r.id + ' 已停止；目标仍是“进行中”，可以用新 Run 继续');
    maybeStart(s);
  }
  function decide(s, verdict) {
    var ap = null;
    for (var i = s.approvals.length - 1; i >= 0; i--) if (s.approvals[i].status === 'pending' || s.approvals[i].status === 'stale') { ap = s.approvals[i]; break; }
    if (!ap) return refuse(s, '没有待处理的审批');
    if (ap.status === 'stale') return refuse(s, '这条审批已失效（' + ap.note + '）：旧答复不授权新动作，等新的执行重新询问');
    ap.status = verdict;
    var r = runById(s, ap.runId);
    var word = verdict === 'allowed' ? '已允许' : '已拒绝';
    if (!r || r.phase === 'ended') return ok(s, word + '，但所属执行已结束，不会据此执行任何动作');
    if (r.waiting && r.waiting.reason === 'approval') r.waiting = null;
    if (r.phase === 'paused' || r.phase === 'pausing') {
      r.step = '已暂停 · 审批已记录';
      return ok(s, word + ' `' + ap.target + '`，但 Run #' + r.id + ' 保持“' + PHASE_LABEL[r.phase] + '”：批准不自动解除暂停，要继续请点“继续”（继续时重验仍适用）');
    }
    if (verdict === 'allowed') { r.step = '运行 `' + ap.target + '`'; r.steps.push({ kind: 'bash', label: '运行', target: ap.target, duration: '12s' }); }
    else { r.step = '没有执行 `' + ap.target + '`，改用别的办法'; }
    ok(s, word + ' `' + ap.target + '`，Run #' + r.id + ' 继续');
  }

  /* ---------- 文件、批次、检查点 ---------- */
  function openBatch(s, run, label) {
    if (run.openBatch) { for (var i = 0; i < s.batches.length; i++) if (s.batches[i].id === run.openBatch) return s.batches[i]; }
    var n = s.batches.length + 1;
    var b = { id: nextId(s, 'batch'), n: n, runId: run.id, turnN: run.turnN, kind: 'edit', label: label || ('第 ' + run.turnN + ' 轮'), baseline: { captured: true, versions: {} }, files: [], restore: null, undone: false };
    s.batches.push(b); run.openBatch = b.id;
    s.checkpoints.push({ id: nextId(s, 'cp'), label: (label ? label + '之前' : '第 ' + run.turnN + ' 轮之前') + ' · ' + turnText(s, run.turnN), batchId: b.id, n: n });
    return b;
  }
  function writeFiles(s, run, files, writer, kind, label) {
    var b = openBatch(s, run, label); if (kind) b.kind = kind;
    files.forEach(function (f) {
      var d = s.disk[f.path] || { version: 0, writer: null, exists: false };
      if (!(f.path in b.baseline.versions)) b.baseline.versions[f.path] = d.version;
      d.version += 1; d.writer = writer; d.exists = true; s.disk[f.path] = d;
      var isNew = b.baseline.versions[f.path] === 0;
      var existing = null; for (var i = 0; i < b.files.length; i++) if (b.files[i].path === f.path) existing = b.files[i];
      if (existing) { existing.version = d.version; existing.review = 'pending'; existing.note = null; existing.added += f.added || 0; existing.removed += f.removed || 0; }
      else b.files.push({ path: f.path, isNew: isNew, added: f.added || 0, removed: f.removed || 0, version: d.version, review: 'pending', reviewedVersion: null, note: null });
      run.steps.push({ kind: isNew ? 'write' : 'edit', label: isNew ? '写入' : '编辑', target: f.path, duration: '0.2s' });
    });
    return b;
  }
  function latestBatchWith(s, path) {
    for (var i = s.batches.length - 1; i >= 0; i--) for (var j = 0; j < s.batches[i].files.length; j++) if (s.batches[i].files[j].path === path) return { batch: s.batches[i], file: s.batches[i].files[j] };
    return null;
  }
  function firstPending(s) {
    for (var i = s.batches.length - 1; i >= 0; i--) for (var j = 0; j < s.batches[i].files.length; j++) { var f = s.batches[i].files[j]; if (f.review === 'pending' && s.disk[f.path] && s.disk[f.path].exists) return { batch: s.batches[i], file: f }; }
    return null;
  }
  function firstPendingPath(s) { var h = firstPending(s); if (h) return h.file.path; var keys = Object.keys(s.disk); return keys.length ? keys[0] : null; }
  function reviewBatch(s) {
    for (var i = s.batches.length - 1; i >= 0; i--) if (s.batches[i].files.some(function (f) { return f.review === 'pending'; })) return s.batches[i];
    return s.batches.length ? s.batches[s.batches.length - 1] : null;
  }
  function restoreFile(s, b, f) {
    var base = b.baseline.versions[f.path]; var d = s.disk[f.path];
    d.version = base; d.writer = base === 0 ? null : 'restored'; d.exists = base !== 0;
    f.review = 'rejected'; f.restoredTo = base;
  }
  function conflictsOf(s, b) { return b.files.filter(function (f) { return f.review !== 'rejected' && s.disk[f.path].version !== f.version; }).map(function (f) { return f.path; }); }
  function restoreBatch(s, b, label) {
    if (writersBusy(s)) return refuse(s, '先收束写入者：Run 仍在运行或有在途写入；暂停、停止或等它结束后再恢复文件');
    var candidates = b.files.filter(function (f) { return f.review !== 'rejected'; });
    if (!candidates.length) return refuse(s, label + '：这批没有可恢复的文件');
    var conflicts = conflictsOf(s, b);
    if (conflicts.length) {
      b.restore = { status: 'held', conflicts: conflicts, pending: candidates.map(function (f) { return f.path; }).filter(function (p) { return conflicts.indexOf(p) < 0; }), restored: [], skipped: [] };
      return refuse(s, label + '：整批暂缓。' + conflicts.join('、') + ' 在这批之后又被修改过（后续批次、你或外部程序），不能自动覆盖；可以“只恢复无冲突项”或手动合并');
    }
    candidates.forEach(function (f) { restoreFile(s, b, f); });
    b.restore = { status: 'done', conflicts: [], pending: [], restored: candidates.map(function (f) { return f.path; }), skipped: [] }; b.undone = true;
    ok(s, label + '：已恢复 ' + candidates.length + ' 个文件到该批基线；对话、Trace、用量与审阅历史保留，Git 暂存区与历史不变，这一步本身也有记录');
  }
  function heldBatch(s) { for (var i = s.batches.length - 1; i >= 0; i--) if (s.batches[i].restore && s.batches[i].restore.status === 'held') return s.batches[i]; return null; }
  function defaultFiles(s) {
    if (s.git) return s.disk['src/settings/ThemeToggle.tsx']
      ? [{ path: 'src/settings/ThemeToggle.tsx', added: 6, removed: 2 }, { path: 'src/settings/General.tsx', added: 12, removed: 9 }]
      : [{ path: 'src/theme/index.ts', added: 18, removed: 4 }, { path: 'src/settings/ThemeToggle.tsx', added: 42, removed: 0 }];
    return s.disk['src/App.tsx']
      ? [{ path: 'src/App.tsx', added: 9, removed: 3 }, { path: 'src/TodoList.tsx', added: 31, removed: 0 }]
      : [{ path: 'src/App.tsx', added: 48, removed: 0 }, { path: 'package.json', added: 22, removed: 0 }];
  }

  /* ---------- 子智能体 ---------- */
  function pickSub(s, id, pred) {
    if (id) { for (var i = 0; i < s.subagents.length; i++) if (s.subagents[i].id === id) return s.subagents[i]; return null; }
    for (var j = 0; j < s.subagents.length; j++) if (pred(s.subagents[j])) return s.subagents[j];
    return null;
  }
  function retentionReasons(sub) {
    var w = [];
    if (sub.state === 'running') w.push('writer 还在运行，未收束');
    if (sub.state === 'failed') w.push('失败产物未整合');
    if (sub.state === 'done' && sub.integration !== 'integrated') w.push('结果尚未整合');
    if (sub.copy && sub.copy.pinned) w.push('你已固定');
    return w;
  }
  function doIntegrate(s, sub) {
    var r = busyRun(s);
    if (!r || r.phase !== 'running') return refuse(s, '主协调者的执行不在运行中，无法取得目标写入占用来整合');
    var stale = sub.files.filter(function (p) { return (s.disk[p] ? s.disk[p].version : 0) !== sub.baseline[p]; });
    if (stale.length) {
      sub.integration = 'conflict'; sub.conflictWith = stale;
      return refuse(s, '整合「' + sub.name + '」暂停：三方核对发现目标 ' + stale.join('、') + ' 已不是它的基线版本（前一份整合或其他修改改变了目标）；这一项暂停并询问，其他分支不受影响；没有文本冲突也不证明语义兼容');
    }
    r.openBatch = null;
    var b = writeFiles(s, r, sub.files.map(function (p) { return { path: p, added: 24, removed: 6 }; }), 'agent', 'integration', '整合「' + sub.name + '」');
    r.openBatch = null;
    sub.integration = 'integrated'; sub.conflictWith = [];
    addRequest(s, r, '整合 · ' + sub.name);
    ok(s, '已整合「' + sub.name + '」：核对子基线、子结果与目标当前版本后只应用相对基线的改动，产生可审阅的目标版本（第 ' + b.n + ' 批，待审阅）；不隐式 Commit，不等于改动接受，受影响部分需补验');
  }
  function pickReq(s, id, preferLast) {
    if (id) { for (var i = 0; i < s.trace.requests.length; i++) if (s.trace.requests[i].id === id) return s.trace.requests[i]; return null; }
    var list = s.trace.requests; if (!list.length) return null;
    return preferLast ? list[list.length - 1] : list[0];
  }

  /* ---------- 动作处理 ---------- */
  var HANDLERS = {
    openEmptyDir: function (s) {
      if (s.project) return refuse(s, '已经打开了一个项目；这个原型一次只演示一个项目，点“重置”再试');
      s.project = { name: 'todo-app', workspace: { path: '~/code/todo-app', git: false } };
      ok(s, '已登记 Project「todo-app」与 Workspace ~/code/todo-app：空目录、不是 git 仓库；没有信任弹窗，目录里不写 durio 标识文件');
    },
    openGitDir: function (s) {
      if (s.project) return refuse(s, '已经打开了一个项目；点“重置”再试');
      s.project = { name: 'notes-app', workspace: { path: '~/code/notes-app', git: true } };
      s.git = { branch: 'feat/dark-mode', staged: ['docs/CHANGELOG.md'], dirty: ['README.md'] };
      ['README.md', 'docs/CHANGELOG.md', 'src/theme/index.ts', 'src/settings/General.tsx', 'src/upload/index.ts', 'src/upload/chunked.ts'].forEach(function (p) { s.disk[p] = { version: 1, writer: 'user', exists: true }; });
      ok(s, '已登记 Project「notes-app」（Git 仓库，分支 feat/dark-mode）：README.md 有你未提交的修改，docs/CHANGELOG.md 已在暂存区；它们进入基线，不会被当成 Agent 的改动');
    },
    sendTask: function (s, a) {
      if (!s.project) return refuse(s, '先打开一个目录');
      var text = a.text || (s.task ? '再加一个删除按钮' : (s.git ? '给设置页加深色模式开关，默认跟随系统' : '从空目录创建一个 React/TypeScript 待办应用并跑起来'));
      if (!s.session) s.session = { title: text.split('\n')[0] };
      if (s.task) note(s, '这是新目标：按身份决议用新 Task（原型里仍显示在同一会话）');
      s.task = { title: text, status: 'active' };
      var n = s.turns.length + 1;
      s.turns.push({ n: n, text: text, status: 'accepted', kind: 'task' });
      var busy = busyRun(s);
      if (busy || lockHeld(s)) {
        var why = busy ? 'Run #' + busy.id + ' 仍在' + PHASE_LABEL[busy.phase] : '写入占用未释放（' + lockReason(s) + '）';
        s.queued.push({ turnN: n, reason: why });
        return ok(s, '任务已接受并排队（第 ' + s.queued.length + ' 位）：' + why + '。排队记录不是已发起的执行');
      }
      createRun(s, n, '收到任务');
    },
    followUp: function (s, a) {
      if (!s.task) return refuse(s, '还没有任务');
      var text = a.text || '顺便把删除按钮做成红色';
      var n = s.turns.length + 1;
      var r = cur(s);
      if (r && r.phase !== 'ended') {
        s.turns.push({ n: n, text: text, status: 'accepted', kind: 'followup' });
        r.queue.push(n);
        return ok(s, '追加指示已接受（Turn ' + n + '）：将在下一个安全边界加入 Run #' + r.id + '，现在还不是“已采用”');
      }
      s.turns.push({ n: n, text: text, status: 'applied', kind: 'followup' });
      if (lockHeld(s)) { s.queued.push({ turnN: n, reason: lockReason(s) }); return ok(s, '追加指示已接受并排队：' + lockReason(s)); }
      createRun(s, n, '继续同一目标');
    },
    agentWrites: function (s, a) {
      var r = needRunning(s); if (!r) return;
      var files = a.files || defaultFiles(s);
      var b = writeFiles(s, r, files, 'agent', 'edit');
      r.step = '编辑 ' + files[files.length - 1].path;
      addRequest(s, r, '编辑');
      ok(s, '已直接写入磁盘 ' + files.map(function (f) { return f.path; }).join('、') + '，进入待审阅（第 ' + b.n + ' 批，基线已捕获，检查点已存）；界面写“已写入，等你审阅”，不是提案区');
    },
    agentStartsStep: function (s, a) {
      var r = needRunning(s); if (!r) return;
      r.inflight = { kind: 'tool', label: a.label || '运行 `npm test`' };
      r.step = r.inflight.label; r.steps.push({ kind: 'bash', label: '运行', target: 'npm test', state: 'running' });
      addRequest(s, r, '工具调用');
      ok(s, '在途步骤：' + r.inflight.label + '。它会一直运行到“到达边界”');
    },
    agentStartsDevServer: function (s) {
      var r = needRunning(s); if (!r) return;
      s.children.push({ id: nextId(s, 'proc'), name: 'pnpm dev', runId: r.id, state: 'running', port: 5173 });
      r.steps.push({ kind: 'bash', label: '运行', target: 'pnpm dev', state: 'running' });
      ok(s, '`pnpm dev` 作为 Run #' + r.id + ' 的子进程启动（localhost:5173）：它属于这次执行，写入归属随 Run；名字叫 dev server 不是只读证明');
    },
    adoptAsJob: function (s) {
      var c = null; for (var i = 0; i < s.children.length; i++) if (s.children[i].state === 'running') { c = s.children[i]; break; }
      if (!c) return refuse(s, '没有可以转为后台作业的子进程');
      s.children = s.children.filter(function (x) { return x !== c; });
      s.jobs.push({ id: nextId(s, 'job'), name: c.name, sourceRun: c.runId, state: 'running', authority: '独立授权：监听本机 5173、读取 Workspace', writes: false, port: c.port });
      ok(s, '已登记为后台作业：来源 Run #' + c.runId + '、实际进程、监督责任与独立授权都记下了；它声明只读 Workspace，所以不占写入归属；可在“任务”里单独停止');
    },
    stopJob: function (s) {
      var j = null; for (var i = 0; i < s.jobs.length; i++) if (s.jobs[i].state === 'running') { j = s.jobs[i]; break; }
      if (!j) return refuse(s, '没有运行中的后台作业');
      j.state = 'exited';
      ok(s, '已停止后台作业 ' + j.name + '（进程退出已核实）');
    },
    agentAsksPermission: function (s, a) {
      var r = needRunning(s); if (!r) return;
      var target = a.target || 'npm install';
      s.approvals.push({ id: nextId(s, 'ap'), runId: r.id, target: target, kind: ['execute', 'network'], status: 'pending', note: null });
      r.waiting = { reason: 'approval', detail: target }; r.step = '等你确认 · 运行 `' + target + '`';
      addRequest(s, r, '工具调用请求');
      ok(s, '停在待审批：运行 `' + target + '`。审批绑定这次具体操作与 Run #' + r.id + '；侧栏、任务列表和运行条显示空心圆环');
    },
    approve: function (s) { decide(s, 'allowed'); },
    deny: function (s) { decide(s, 'denied'); },
    pause: function (s, a) {
      var r = a.runId ? runById(s, a.runId) : cur(s);
      if (!r || r.phase === 'ended') return refuse(s, '没有可以暂停的执行');
      if (r.phase === 'paused') return refuse(s, 'Run #' + r.id + ' 已经暂停');
      if (r.phase === 'pausing') return refuse(s, 'Run #' + r.id + ' 正在暂停：等在途步骤到达边界');
      if (r.phase === 'stopping') return refuse(s, 'Run #' + r.id + ' 正在停止，停止优先于暂停');
      if (r.inflight) { r.phase = 'pausing'; r.step = '正在暂停 · 等「' + r.inflight.label + '」到达边界'; return ok(s, '暂停已受理：不再派发新步骤；在途步骤「' + r.inflight.label + '」到达可继续边界后才显示“已暂停”。这不是跨进程的瞬时屏障'); }
      settlePause(s, r);
      ok(s, 'Run #' + r.id + ' 已暂停（没有在途步骤，直接到达边界）' + lockNote(s, r));
    },
    reachBoundary: function (s) {
      var r = busyRun(s) || cur(s);
      if (!r || r.phase === 'ended') return refuse(s, '没有在途的执行');
      if (r.phase === 'pausing') { settlePause(s, r); return ok(s, '在途步骤到达边界：Run #' + r.id + ' 现在是“已暂停”' + lockNote(s, r)); }
      if (r.phase === 'stopping') { finishStop(s, r, false); return; }
      if (r.phase === 'running') {
        if (!r.inflight && !r.queue.length) return refuse(s, '没有在途步骤，也没有排队的追加指示');
        if (r.inflight) { r.steps.forEach(function (st) { if (st.state === 'running') delete st.state; }); r.inflight = null; r.step = '思考下一步'; }
        if (r.queue.length) {
          var applied = r.queue.map(function (n) { for (var i = 0; i < s.turns.length; i++) if (s.turns[i].n === n) s.turns[i].status = 'applied'; return 'Turn ' + n; });
          r.queue = []; r.openBatch = null;
          return ok(s, '到达安全边界：' + applied.join('、') + ' 已加入 Run #' + r.id + '（现在才是“已生效”）；下次写入会开新的改动批次');
        }
        return ok(s, '在途步骤完成，Run #' + r.id + ' 继续');
      }
      refuse(s, 'Run #' + r.id + ' 处于“' + PHASE_LABEL[r.phase] + '”，没有在途步骤');
    },
    resume: function (s, a) {
      var r = a.runId ? runById(s, a.runId) : null;
      if (!r) { for (var i = s.runs.length - 1; i >= 0; i--) if (s.runs[i].phase === 'paused') { r = s.runs[i]; break; } }
      if (!r) r = cur(s);
      if (!r || r.phase === 'ended') return refuse(s, '没有可以继续的执行');
      if (r.phase === 'pausing') return refuse(s, '还在暂停中：等在途步骤到达边界后才能继续');
      if (r.phase !== 'paused') return refuse(s, 'Run #' + r.id + ' 没有暂停');
      var busy = busyRun(s);
      if (busy) return refuse(s, 'Run #' + busy.id + ' 正在运行：同一 Workspace 一次只有一个写入执行，它结束或暂停后再继续');
      r.phase = 'running'; r.writerLock = true; r.openBatch = null; r.step = '重验后继续';
      ok(s, 'Run #' + r.id + ' 继续：重新排队并取得写入占用，重验权限、有效期、磁盘版本与上下文；暂停前准备的编辑不跳过版本核验，下次写入建新批次' + (r.waiting ? '；仍在等待：' + waitingLabel(r) : ''));
    },
    stop: function (s, a) {
      var r = a.runId ? runById(s, a.runId) : cur(s);
      if (!r || r.phase === 'ended') return refuse(s, '没有可以停止的执行');
      if (r.phase === 'stopping') return refuse(s, '已经在停止中');
      r.phase = 'stopping'; r.waiting = null; r.step = '正在停止 · 协作取消';
      s.approvals.forEach(function (ap) { if (ap.runId === r.id && ap.status === 'pending') { ap.status = 'stale'; ap.note = '所属执行已停止'; } });
      ok(s, '停止已受理：先协作取消；有限宽限到期后，对本次明确拥有且可监督的本地进程升级为强制终止。目标与历史保留，待处理的审批失效');
    },
    graceExpires: function (s) {
      var r = null; for (var i = 0; i < s.runs.length; i++) if (s.runs[i].phase === 'stopping') r = s.runs[i];
      if (!r) return refuse(s, '没有正在停止的执行');
      finishStop(s, r, true);
    },
    confirmChildExited: function (s) {
      var r = null; for (var i = 0; i < s.runs.length; i++) if (s.runs[i].stopPending) r = s.runs[i];
      if (!r) return refuse(s, '没有停止未决的执行');
      s.children.forEach(function (c) { if (c.runId === r.id) c.state = 'exited'; });
      r.stopPending = null; r.writerLock = false;
      ok(s, '已核实后代进程退出：Run #' + r.id + ' 的停止从“未决”变为确定，写入占用释放');
      maybeStart(s);
    },
    connectionLost: function (s) {
      var r = busyRun(s) || cur(s);
      if (!r || r.phase === 'ended') return refuse(s, '没有活动的执行');
      if (r.connection === 'lost') return refuse(s, '已经失联');
      r.connection = 'lost';
      ok(s, '失去控制／观测连接：停止新调度，请求收束；保留“失联／未知”与资源占用，不因连接断开就伪造结束');
    },
    reconnect: function (s) {
      var r = null; for (var i = 0; i < s.runs.length; i++) if (s.runs[i].connection === 'lost' && s.runs[i].phase !== 'ended') r = s.runs[i];
      if (!r) return refuse(s, '没有失联的执行');
      r.connection = 'connected';
      ok(s, '重连成功：核实是同一执行仍活跃（宿主登记、实例、Provider Binding 一致），保留 Run #' + r.id + '，恢复控制与可重放记录，不重新执行旧副作用');
    },
    crash: function (s) {
      var r = busyRun(s); if (!r) { for (var i = s.runs.length - 1; i >= 0; i--) if (s.runs[i].phase !== 'ended') { r = s.runs[i]; break; } }
      if (!r) return refuse(s, '没有活动的执行');
      r.phase = 'ended'; r.endReason = 'crashed'; r.inflight = null; r.waiting = null; r.connection = 'lost'; r.step = null;
      r.steps.forEach(function (st) { if (st.state === 'running') st.state = 'failed'; });
      s.approvals.forEach(function (ap) { if (ap.runId === r.id && ap.status === 'pending') { ap.status = 'stale'; ap.note = '所属执行已中断（崩溃）'; } });
      var kids = kidsOf(s, r);
      if (kids.length) { kids.forEach(function (c) { c.state = 'unconfirmed'; }); r.stopPending = { unconfirmed: kids.map(function (c) { return c.name; }) }; r.writerLock = true; }
      else r.writerLock = false;
      ok(s, 'Provider 崩溃，Run #' + r.id + ' 不可继续：先恢复事实记录，再逐项核对进程、文件、审批与外部效果；默认等你明确继续，不自动重放工具或重启服务；待处理审批失效');
    },
    continueAfterCrash: function (s) {
      var r = null; for (var i = s.runs.length - 1; i >= 0; i--) if (s.runs[i].endReason === 'crashed') { r = s.runs[i]; break; }
      if (!r) return refuse(s, '没有崩溃中断的执行');
      if (busyRun(s)) return refuse(s, '已经有执行在运行');
      if (lockHeld(s)) return refuse(s, '写入占用未释放（' + lockReason(s) + '），先核对');
      var nr = createRun(s, r.turnN, '你明确继续，重建执行');
      var stale = null; for (var j = s.approvals.length - 1; j >= 0; j--) if (s.approvals[j].runId === r.id && s.approvals[j].status === 'stale') { stale = s.approvals[j]; break; }
      if (stale) {
        s.approvals.push({ id: nextId(s, 'ap'), runId: nr.id, target: stale.target, kind: stale.kind, status: 'pending', note: null });
        nr.waiting = { reason: 'approval', detail: stale.target }; nr.step = '等你确认 · 运行 `' + stale.target + '`';
        note(s, '新 Run 重新询问 `' + stale.target + '`：旧答复不作用于新执行');
      }
      ok(s, '新 Run #' + nr.id + ' 重建执行：保留同一 Task／Session 与旧结果，不复活旧终态；外部效果先核对');
    },
    runCompletes: function (s) {
      var r = needRunning(s); if (!r) return;
      if (r.queue.length) return refuse(s, '还有追加指示排在边界之后，先“到达边界”让它们生效');
      r.phase = 'ended'; r.endReason = 'completed'; r.inflight = null; r.step = null; r.openBatch = null;
      r.steps.forEach(function (st) { if (st.state === 'running') delete st.state; });
      r.reply = s.verification && s.verification.runId === r.id ? '改好了。' + s.verification.summary : '改好了，改动与验证结果见下面。';
      var kids = kidsOf(s, r); kids.forEach(function (c) { c.state = 'exited'; });
      r.writerLock = false;
      addRequest(s, r, '最终回复');
      ok(s, 'Run #' + r.id + ' 正常结束：最终回复不等于任务通过验收；改动仍待你审阅，验证结果单独呈现' + (kids.length ? '；未转为后台作业的子进程随 Run 的临时授权失效而停止' : ''));
      maybeStart(s);
    },
    agentRunsVerification: function (s, a) {
      var r = needRunning(s); if (!r) return;
      var mixed = a.outcome === 'mixed';
      s.verification = mixed ? {
        runId: r.id,
        checks: [
          { label: '构建', state: 'ok', detail: 'npm run build · 3.1 秒' },
          { label: '单元测试', state: 'ok', detail: 'npm test · 4 通过 · 2.2 秒' },
          { label: 'Lint', state: 'err', detail: 'npm run lint · 2 个问题', note: '都在 `src/legacy/api.ts`，这次没有改这个文件', analysis: '这两个问题改动前就有（`no-explicit-any` × 2），和这次改动无关，没有顺手修。', output: 'src/legacy/api.ts\n  12:18  error  Unexpected any  @typescript-eslint/no-explicit-any\n  40:7   error  Unexpected any  @typescript-eslint/no-explicit-any' },
          { label: '类型检查', state: 'unverified', detail: '没有找到命令', note: '项目里没有类型检查命令，可以在项目设置里加一条' } ],
        requirements: [
          { label: '待办可以添加与勾选', state: 'ok', detail: '测试 adds and toggles a todo 通过' },
          { label: '应用能在浏览器里打开', state: 'unverified', detail: '没有界面测试', note: '要在浏览器里试一次；要我开预览吗' } ],
        verdict: '**还不能算全部完成**：1 项失败（改动前就有），2 项未验证。',
        summary: 'Lint 的 2 个问题改动前就有；类型检查和浏览器里打开还没有验证，见下面。'
      } : {
        runId: r.id,
        checks: [
          { label: '构建', state: 'ok', detail: 'npm run build · 3.1 秒' },
          { label: '单元测试', state: 'ok', detail: 'npm test · 4 通过 · 2.2 秒' },
          { label: '类型检查', state: 'ok', detail: 'tsc --noEmit · 0 个问题' } ],
        requirements: [
          { label: '待办可以添加与勾选', state: 'ok', detail: '测试 adds and toggles a todo 通过' },
          { label: '应用能在浏览器里打开', state: 'ok', detail: 'npm run dev 启动后 localhost:5173 响应 200' } ],
        verdict: '全部通过：3 项检查、2 项需求，证据来自当前磁盘版本。',
        summary: '验证全部通过。'
      };
      r.steps.push({ kind: 'bash', label: '运行', target: 'npm test', duration: '2.2s', state: mixed ? 'failed' : undefined });
      addRequest(s, r, '验证');
      ok(s, mixed ? '验证完成：通过、失败、未验证分开写；有失败或未验证时不说“完成”' : '验证完成：全部通过；证据绑定当前磁盘版本，之后再改要重新验证');
    },
    acceptFile: function (s, a) {
      var hit = a.path ? latestBatchWith(s, a.path) : firstPending(s);
      if (!hit) return refuse(s, '没有待审阅的文件');
      var f = hit.file, d = s.disk[f.path];
      if (!d || !d.exists) return refuse(s, f.path + ' 当前不在磁盘上，没有可接受的版本');
      if (d.version !== f.version) {
        f.version = d.version; f.review = 'pending'; f.note = writerNote(d.writer) || '后续批次修改';
        return refuse(s, '接受落空：' + f.path + ' 的磁盘版本已变（界面显示的是旧版本）。旧接受不作用于新内容；已刷新为待审阅并标注“' + f.note + '”');
      }
      if (f.review === 'accepted') return refuse(s, f.path + ' 的这个版本已经接受过');
      f.review = 'accepted'; f.reviewedVersion = d.version;
      ok(s, '已接受 ' + f.path + '（版本 v' + d.version + (f.note ? '，' + f.note : '') + '）：确认保留这个版本；不是 Git 提交，也不是验证通过；之后再改会重新待审阅');
    },
    acceptAll: function (s) {
      var b = reviewBatch(s); if (!b) return refuse(s, '没有待审阅的批次');
      var done = [], stale = [];
      b.files.forEach(function (f) {
        if (f.review === 'rejected') return;
        var d = s.disk[f.path]; if (!d || !d.exists) return;
        if (d.version !== f.version) { f.version = d.version; f.review = 'pending'; f.note = writerNote(d.writer) || '后续批次修改'; stale.push(f.path); }
        else if (f.review !== 'accepted') { f.review = 'accepted'; f.reviewedVersion = d.version; done.push(f.path); }
      });
      if (stale.length) return refuse(s, '整批接受只作用于仍适用的版本：已接受 ' + done.length + ' 个；' + stale.join('、') + ' 的版本已变，刷新为待审阅');
      if (!done.length) return refuse(s, '第 ' + b.n + ' 批没有待接受的文件');
      ok(s, '已整批接受第 ' + b.n + ' 批的 ' + done.length + ' 个文件（逐文件绑定版本）');
    },
    rejectFile: function (s, a) {
      var hit = a.path ? latestBatchWith(s, a.path) : firstPending(s);
      if (!hit) return refuse(s, '没有待审阅的文件');
      if (writersBusy(s)) return refuse(s, '先收束写入者：Run 仍在运行或有在途写入；暂停、停止或等它结束后再恢复文件');
      var b = hit.batch, f = hit.file, d = s.disk[f.path];
      if (f.review === 'rejected') return refuse(s, f.path + ' 已经恢复过');
      if (d.version !== f.version) {
        b.restore = b.restore || { status: 'held', conflicts: [], pending: [], restored: [], skipped: [] };
        if (b.restore.conflicts.indexOf(f.path) < 0) b.restore.conflicts.push(f.path);
        b.restore.status = 'held';
        return refuse(s, '拒绝暂缓：' + f.path + ' 在这批之后又被修改（' + (writerNote(d.writer) || '后续批次') + '），不能自动覆盖；请对比后选择合并或明确恢复目标');
      }
      restoreFile(s, b, f);
      ok(s, '已拒绝并恢复 ' + f.path + ' 到第 ' + b.n + ' 批基线（' + (f.isNew ? '文件移除' : '版本 v' + b.baseline.versions[f.path]) + '）：恢复是有日志的写入；对话与 Trace 保留，Git 暂存区不动');
    },
    rejectAll: function (s) { var b = reviewBatch(s); if (!b) return refuse(s, '没有待审阅的批次'); restoreBatch(s, b, '整批拒绝第 ' + b.n + ' 批'); },
    restoreCheckpoint: function (s, a) {
      var cp = null;
      if (a.checkpointId) { for (var i = 0; i < s.checkpoints.length; i++) if (s.checkpoints[i].id === a.checkpointId) cp = s.checkpoints[i]; }
      else cp = s.checkpoints[0] || null;
      if (!cp) return refuse(s, '没有检查点');
      var b = null; for (var j = 0; j < s.batches.length; j++) if (s.batches[j].id === cp.batchId) b = s.batches[j];
      if (!b || b.undone) return refuse(s, '这批已经恢复过');
      restoreBatch(s, b, '回到「' + cp.label + '」');
    },
    restoreNonConflicting: function (s) {
      var b = heldBatch(s); if (!b) return refuse(s, '没有暂缓中的恢复');
      var restored = [];
      b.files.forEach(function (f) { if (f.review === 'rejected') return; if (b.restore.conflicts.indexOf(f.path) >= 0) return; restoreFile(s, b, f); restored.push(f.path); });
      b.restore.status = 'partial'; b.restore.restored = restored; b.restore.skipped = b.restore.conflicts.slice(); b.restore.pending = [];
      ok(s, '只恢复无冲突项：已恢复 ' + (restored.join('、') || '0 个文件') + '；跳过 ' + b.restore.skipped.join('、') + '（冲突，未动）。结果清单如实列出，不显示“整批已回退”；Git 暂存区保持');
    },
    mergeManually: function (s) {
      var b = heldBatch(s); if (!b) return refuse(s, '没有暂缓中的恢复');
      b.restore.status = 'merged';
      ok(s, '转为手动合并：打开对比视图，由你逐文件决定；暂缓解除，没有自动覆盖任何内容');
    },
    userEdits: function (s, a) {
      var path = a.path || firstPendingPath(s); if (!path || !s.disk[path]) return refuse(s, '没有可编辑的文件');
      var d = s.disk[path]; d.version += 1; d.writer = 'user';
      var hit = latestBatchWith(s, path);
      if (hit) { hit.file.version = d.version; hit.file.review = 'pending'; hit.file.note = '含你的修改'; }
      ok(s, '你在编辑器里改了 ' + path + ' 并保存（版本 v' + d.version + '）：重新待审阅，标“含你的修改”；之前的接受只保留历史含义');
    },
    externalModifies: function (s, a) {
      var path = a.path || firstPendingPath(s); if (!path || !s.disk[path]) return refuse(s, '没有可修改的文件');
      var d = s.disk[path]; d.version += 1; d.writer = 'external';
      ok(s, '外部程序修改了 ' + path + '（磁盘版本 v' + d.version + '）：文件事件只触发核对，不证明写入者；界面刷新前按旧版本提交的接受会落空');
    },
    mixedWrite: function (s, a) {
      var path = a.path || firstPendingPath(s); if (!path || !s.disk[path]) return refuse(s, '没有可修改的文件');
      var d = s.disk[path]; d.version += 1; d.writer = 'mixed';
      var hit = latestBatchWith(s, path); if (hit) { hit.file.version = d.version; hit.file.review = 'pending'; hit.file.note = '归属不确定'; }
      ok(s, '脚本与外部编辑器在同一时段改了 ' + path + '：无法区分 Agent、你和外部程序的混合改动，标“归属不确定”，恢复时按保守策略处理，不默认当作 Agent 独占改动');
    },
    stageFile: function (s, a) {
      if (!s.git) return refuse(s, '这个 Workspace 不是 Git 仓库');
      var path = a.path || Object.keys(s.disk)[0];
      if (s.git.staged.indexOf(path) < 0) s.git.staged.push(path);
      ok(s, '你把 ' + path + ' 加入了 Git 暂存区：代码回退不会隐式 reset 它；界面分别显示工作区差异与暂存差异');
    },
    spawnSubagents: function (s) {
      var r = needRunning(s); if (!r) return;
      if (s.subagents.length) return refuse(s, '已经派生过子智能体');
      var defs = [
        { name: '分片上传', role: '编码', writes: true, files: ['src/upload/chunked.ts', 'src/upload/index.ts'] },
        { name: '重试逻辑', role: '编码', writes: true, files: ['src/upload/retry.ts', 'src/upload/index.ts'] },
        { name: '独立审查上传改动', role: '审查', writes: false, files: [] } ];
      defs.forEach(function (d, i) {
        var base = {}; d.files.forEach(function (p) { base[p] = s.disk[p] ? s.disk[p].version : 0; });
        s.subagents.push({ id: 'sub' + (i + 1), runId: r.id, name: d.name, role: d.role, writes: d.writes, state: 'running', baseline: base, files: d.files, result: null, integration: 'none', conflictWith: [], copy: d.writes ? { kind: 'worktree', path: '.durio/worktrees/' + d.name, state: 'active', pinned: false } : null });
        addRequest(s, r, '子智能体 · ' + d.name, { agent: d.name });
      });
      r.steps.push({ kind: 'think', label: '委派', target: '3 个子智能体', duration: '1s' });
      r.step = '等待子任务结果，自己继续其他工作';
      ok(s, '已派生 3 个子智能体，各有独立子 Task／子 Session／Run：两个编码者在各自的受管临时副本（Git Worktree）里工作，基线取自当前磁盘（含未提交内容）；审查者只读。用量分别计入，父级汇总不重复相加');
    },
    subagentReady: function (s, a) {
      var sub = pickSub(s, a.subId, function (x) { return x.state === 'running' && x.writes; });
      if (!sub) return refuse(s, '没有运行中的编码子智能体');
      if (sub.state !== 'running') return refuse(s, '「' + sub.name + '」已经' + (sub.state === 'done' ? '就绪' : '失败'));
      sub.state = 'done'; sub.result = { version: 1, files: sub.files.slice(), evidence: sub.writes ? '它的 worktree 里测试通过' : '审阅意见已写入 review.md' };
      sub.integration = sub.writes ? 'ready' : 'none';
      ok(s, '「' + sub.name + '」提交结果包：结论、交付文件与版本、相对基线的改动、验证证据；状态“就绪待整合”。子完成不等于父目标完成，整合由主协调者按依赖逐项进行');
    },
    integrate: function (s, a) { var sub = pickSub(s, a.subId, function (x) { return x.integration === 'ready'; }); if (!sub) return refuse(s, '没有就绪待整合的结果'); if (sub.integration !== 'ready') return refuse(s, '「' + sub.name + '」不在“就绪待整合”状态'); doIntegrate(s, sub); },
    resolveConflict: function (s, a) {
      var sub = pickSub(s, a.subId, function (x) { return x.integration === 'conflict'; });
      if (!sub || sub.integration !== 'conflict') return refuse(s, '没有冲突中的整合');
      sub.files.forEach(function (p) { sub.baseline[p] = s.disk[p] ? s.disk[p].version : 0; });
      sub.integration = 'ready';
      note(s, '主协调者在目标与授权内修复冲突并复验，再按当前目标版本重新核对');
      doIntegrate(s, sub);
    },
    subagentFails: function (s, a) {
      var sub = pickSub(s, a.subId, function (x) { return x.state === 'running'; });
      if (!sub || sub.state !== 'running') return refuse(s, '没有运行中的子智能体');
      sub.state = 'failed'; sub.integration = 'none';
      ok(s, '「' + sub.name + '」失败：隔离这一分支，依赖它的推进阻塞，其他独立分支继续；失败产物与用量保留，总预算不重置；临时副本因“未整合的产物”保留');
    },
    pinCopy: function (s, a) {
      var sub = pickSub(s, a.subId, function (x) { return x.copy && x.copy.state === 'active' && !x.copy.pinned; });
      if (!sub || !sub.copy || sub.copy.state !== 'active') return refuse(s, '没有可固定的临时副本');
      if (sub.copy.pinned) return refuse(s, '已经固定过');
      sub.copy.pinned = true;
      ok(s, '已固定「' + sub.name + '」的临时副本：自动回收跳过它，直到你取消固定');
    },
    reclaimCopy: function (s, a) {
      var sub = pickSub(s, a.subId, function (x) { return x.copy && x.copy.state === 'active'; });
      if (!sub || !sub.copy || sub.copy.state !== 'active') return refuse(s, '没有可回收的临时副本');
      var why = retentionReasons(sub);
      if (why.length) return refuse(s, '不能回收「' + sub.name + '」的临时副本：' + why.join('；') + '。保留原因显示在列表里，不因容量不足绕过');
      sub.copy.state = 'reclaimed';
      ok(s, '已回收「' + sub.name + '」的临时副本：结果包、实际采用的版本、Trace／用量与审阅依据按各自规则保留，证据链接不失效');
    },
    retryWith429: function (s) {
      var r = cur(s); if (!r) return refuse(s, '还没有执行');
      var n = s.trace.requests.length + s.trace.erased + 1;
      var a1 = attempt(s, '429', false, {});
      var a2 = attempt(s, 'ok', true, { input: 15000 + n * 100, cached: 8192, output: 900 });
      addRequest(s, r, '模型调用（重试）', { attempts: [a1, a2] });
      ok(s, '一次逻辑模型调用、两次发送尝试：第 1 次 429（没有 usage：显示“未返回”，不计为 0，也不算免费），第 2 次成功；两次归同一 ModelRequest，SDK 合计不与组成调用重复入账');
    },
    streamCut: function (s) {
      var r = cur(s); if (!r) return refuse(s, '还没有执行');
      var n = s.trace.requests.length + s.trace.erased + 1;
      var a1 = attempt(s, 'stream-cut', false, { input: 16000 + n * 100, cached: 8192, output: null, cut: '生成到第 412 个 token 时' });
      addRequest(s, r, '模型调用（流中断）', { attempts: [a1] });
      if (r.phase === 'running') { r.waiting = { reason: 'provider', detail: '流中断，核对后再重试' }; r.step = '等待：Provider 流中断'; }
      ok(s, '流中断：保存已收到的过程与缺口，没有 final 事件就不补造成功；输出用量“缺失”而不是 0。这与凭证脱敏是两种不同的标记');
    },
    lateUsageArrives: function (s) {
      var hit = null;
      s.trace.requests.forEach(function (q) { q.attempts.forEach(function (a) { if (a.status === 'stream-cut' && a.usage.output.src === 'missing') hit = a; }); });
      if (!hit) return refuse(s, '没有等待迟到用量的发送尝试');
      hit.usage.output = { v: 412, src: 'reported', late: true }; hit.revisions += 1;
      var r = cur(s); if (r && r.waiting && r.waiting.reason === 'provider') { r.waiting = null; r.step = '重试模型调用'; }
      ok(s, '迟到的 usage 归原来的发送尝试，作为同一测量的修订版本（保留修订历史）；不新增消耗，不让已停止的执行变成成功，也不授权继续执行');
    },
    cleanupContent: function (s, a) {
      var q = pickReq(s, a.reqId, true); if (!q) return refuse(s, '没有可清理的请求');
      if (q.content !== 'full') return refuse(s, '请求 #' + q.n + ' 的内容已清理');
      q.content = 'cleaned';
      ok(s, '已清理请求 #' + q.n + ' 的内容：移除 Prompt、回复、流内容与附件及其索引；保留脱敏后的来源骨架、用量与费用依据，显示“内容已清理”而不是“完整”');
    },
    eraseRequest: function (s, a) {
      var q = pickReq(s, a.reqId, false); if (!q) return refuse(s, '没有可清除的请求');
      s.trace.requests = s.trace.requests.filter(function (x) { return x !== q; });
      s.trace.erased += 1;
      ok(s, '已彻底清除请求 #' + q.n + '：原始记录与它的统计贡献一起移除，汇总显示“历史不完整（已清除 ' + s.trace.erased + ' 条）”；不保留影子费用，已导出的副本与服务商已接收的数据不会被撤回');
    },
    grantReadonly: function (s) {
      if (s.trace.auth.some(function (x) { return x.status === 'active'; })) return refuse(s, '已经有一条生效的只读授权');
      s.trace.auth.push({ id: nextId(s, 'auth'), subject: '扩展 trace-viewer', scope: '本会话的 Trace（脱敏后）', purpose: '用量分析', status: 'active' });
      ok(s, '已授权扩展 trace-viewer 只读查询本会话 Trace：绑定主体、范围、用途与有效期；不因同项目或父子关系自动扩大，查询不绕过脱敏');
    },
    revokeReadonly: function (s) {
      var x = null; for (var i = 0; i < s.trace.auth.length; i++) if (s.trace.auth[i].status === 'active') x = s.trace.auth[i];
      if (!x) return refuse(s, '没有生效的只读授权');
      x.status = 'revoked';
      ok(s, '已撤销授权：后续查询立即拒绝；它已读取过的内容不能由本机撤回');
    },
    exportJson: function (s) {
      if (!s.trace.requests.length) return refuse(s, '没有可导出的记录');
      var t = usageTotals(s.trace);
      ok(s, '已导出 JSON＋附件到你选的本地目录：含格式版本、范围与时间点、来源关系、原始 usage 与归一化口径、价格依据、附件映射、脱敏与缺口说明（' + t.missingAttempts + ' 次尝试用量缺失' + (t.erased ? '、' + t.erased + ' 条已清除' : '') + '）；导出不是账单');
    },
    exportCsv: function (s) {
      if (!s.trace.requests.length) return refuse(s, '没有可导出的记录');
      ok(s, '已导出 CSV 统计：小计、覆盖范围、估算／上报状态、币种与空缺含义分列；缺失不写成 0');
    },
    closeWindow: function (s) {
      if (s.window === 'closed') return refuse(s, '窗口已关闭');
      s.window = 'closed';
      ok(s, '窗口已关闭：应用在后台继续维护任务、终端与后台作业；重新打开可查询实际状态（初版不依赖退出后仍工作的常驻服务）');
    },
    reopenWindow: function (s) {
      if (s.window === 'open') return refuse(s, '窗口已打开');
      s.window = 'open';
      var live = s.runs.filter(function (r) { return r.phase !== 'ended'; }).map(function (r) { return 'Run #' + r.id + '（' + PHASE_LABEL[r.phase] + '）'; })
        .concat(s.jobs.filter(function (j) { return j.state !== 'exited'; }).map(function (j) { return '后台作业 ' + j.name; }));
      ok(s, '窗口重新打开：' + (live.length ? '仍在进行：' + live.join('、') : '没有进行中的执行') + '；状态来自宿主记录，不是重新发起');
    }
  };

  function reduce(state, action) {
    var s = clone(state);
    var fn = HANDLERS[action.id];
    if (!fn) return refuse(s, '未知动作：' + action.id);
    fn(s, action);
    return s;
  }

  /* ---------- 自由操作目录（页面按此生成按钮） ---------- */
  var ACTIONS = [
    { id: 'openEmptyDir', group: '项目与任务', label: '打开一个空目录（不是 Git）' },
    { id: 'openGitDir', group: '项目与任务', label: '打开一个 Git 项目（有未提交与暂存内容）' },
    { id: 'sendTask', group: '项目与任务', label: '发送任务' },
    { id: 'followUp', group: '项目与任务', label: '追加指示' },
    { id: 'agentWrites', group: 'Agent 的步骤', label: 'Agent 写入文件' },
    { id: 'agentStartsStep', group: 'Agent 的步骤', label: 'Agent 开始在途步骤（运行 npm test）' },
    { id: 'agentStartsDevServer', group: 'Agent 的步骤', label: 'Agent 启动 pnpm dev（Run 内子进程）' },
    { id: 'agentAsksPermission', group: 'Agent 的步骤', label: 'Agent 请求运行 npm install（待审批）' },
    { id: 'agentRunsVerification', group: 'Agent 的步骤', label: '自动验证：全部通过', params: { outcome: 'pass' } },
    { id: 'agentRunsVerification', group: 'Agent 的步骤', label: '自动验证：有失败与未验证', params: { outcome: 'mixed' } },
    { id: 'reachBoundary', group: 'Agent 的步骤', label: '在途步骤到达可继续边界' },
    { id: 'runCompletes', group: 'Agent 的步骤', label: '最终回复，Run 正常结束' },
    { id: 'spawnSubagents', group: 'Agent 的步骤', label: '派生子智能体（2 编码 + 1 审查）' },
    { id: 'pause', group: '你的控制', label: '暂停' },
    { id: 'resume', group: '你的控制', label: '继续' },
    { id: 'stop', group: '你的控制', label: '停止' },
    { id: 'approve', group: '你的控制', label: '允许当前审批' },
    { id: 'deny', group: '你的控制', label: '拒绝当前审批' },
    { id: 'adoptAsJob', group: '你的控制', label: '把 pnpm dev 转为后台作业' },
    { id: 'stopJob', group: '你的控制', label: '停止后台作业' },
    { id: 'confirmChildExited', group: '你的控制', label: '核实后代进程已退出' },
    { id: 'continueAfterCrash', group: '你的控制', label: '崩溃后明确继续（新 Run）' },
    { id: 'closeWindow', group: '你的控制', label: '关闭窗口' },
    { id: 'reopenWindow', group: '你的控制', label: '重新打开窗口' },
    { id: 'graceExpires', group: '环境事件', label: '停止的宽限到期（强制终止）' },
    { id: 'connectionLost', group: '环境事件', label: '控制／观测连接断开' },
    { id: 'reconnect', group: '环境事件', label: '重连' },
    { id: 'crash', group: '环境事件', label: 'Provider 崩溃' },
    { id: 'externalModifies', group: '环境事件', label: '外部程序修改了待审阅文件' },
    { id: 'mixedWrite', group: '环境事件', label: '脚本与外部编辑器同时改了文件' },
    { id: 'retryWith429', group: '环境事件', label: '模型调用先 429 再成功' },
    { id: 'streamCut', group: '环境事件', label: '模型调用流中断（没有 final）' },
    { id: 'lateUsageArrives', group: '环境事件', label: '迟到的用量到达' },
    { id: 'acceptFile', group: '改动审阅', label: '接受第一个待审阅文件' },
    { id: 'rejectFile', group: '改动审阅', label: '拒绝第一个待审阅文件' },
    { id: 'acceptAll', group: '改动审阅', label: '整批接受' },
    { id: 'rejectAll', group: '改动审阅', label: '整批拒绝（恢复）' },
    { id: 'userEdits', group: '改动审阅', label: '你在编辑器里续改待审阅文件' },
    { id: 'restoreCheckpoint', group: '改动审阅', label: '回到最早的检查点之前' },
    { id: 'restoreNonConflicting', group: '改动审阅', label: '只恢复无冲突项' },
    { id: 'mergeManually', group: '改动审阅', label: '手动合并（解除暂缓）' },
    { id: 'stageFile', group: '改动审阅', label: '把 src/theme/index.ts 加入暂存区', params: { path: 'src/theme/index.ts' } },
    { id: 'subagentReady', group: '子智能体', label: '一个编码子任务就绪' },
    { id: 'integrate', group: '子智能体', label: '整合一份就绪结果' },
    { id: 'resolveConflict', group: '子智能体', label: '处理冲突后继续整合' },
    { id: 'subagentFails', group: '子智能体', label: '一个子任务失败' },
    { id: 'pinCopy', group: '子智能体', label: '固定一个临时副本' },
    { id: 'reclaimCopy', group: '子智能体', label: '回收一个临时副本' },
    { id: 'cleanupContent', group: '追踪与用量', label: '内容清理最新请求' },
    { id: 'eraseRequest', group: '追踪与用量', label: '彻底清除最早请求' },
    { id: 'grantReadonly', group: '追踪与用量', label: '授权扩展只读查询 Trace' },
    { id: 'revokeReadonly', group: '追踪与用量', label: '撤销只读授权' },
    { id: 'exportJson', group: '追踪与用量', label: '导出 JSON＋附件' },
    { id: 'exportCsv', group: '追踪与用量', label: '导出 CSV 统计' }
  ];

  /* ---------- 面向人的状态描述 ---------- */
  function runLine(s, r) {
    var parts = ['Run #' + r.id + ' · ' + PHASE_LABEL[r.phase] + (r.endReason ? '（' + END_LABEL[r.endReason] + '）' : '')];
    if (r.waiting) parts.push('等待：' + waitingLabel(r));
    if (r.inflight) parts.push('在途：' + r.inflight.label);
    if (r.connection === 'lost' && r.phase !== 'ended') parts.push('失联');
    if (r.stopPending) parts.push('停止未决：' + r.stopPending.unconfirmed.join('、') + ' 未确认退出');
    if (r.writerLock) parts.push('持有写入占用');
    if (r.queue.length) parts.push(r.queue.length + ' 条追加指示等安全边界');
    return parts.join(' · ');
  }
  function describe(s) {
    var rows = [];
    rows.push(['项目／工作目录', s.project ? s.project.name + ' · ' + s.project.workspace.path + (s.git ? ' · Git ' + s.git.branch + '（暂存 ' + s.git.staged.length + '，未提交 ' + s.git.dirty.length + '）' : ' · 不是 git 仓库') : '还没有打开目录']);
    rows.push(['会话／任务', s.task ? s.session.title + ' · 任务进行中 · ' + s.turns.length + ' 条输入' : '—']);
    rows.push(['执行', s.runs.length ? s.runs.filter(function (r) { return r.phase !== 'ended' || r.stopPending || r === cur(s); }).map(function (r) { return runLine(s, r); }).join('\n') : '—']);
    rows.push(['排队', s.queued.length ? s.queued.map(function (q) { return 'Turn ' + q.turnN + '：' + q.reason; }).join('\n') : '无']);
    var pend = s.approvals.filter(function (a) { return a.status === 'pending'; }).length, stale = s.approvals.filter(function (a) { return a.status === 'stale'; }).length;
    rows.push(['审批', s.approvals.length ? (pend + ' 条待处理' + (stale ? '，' + stale + ' 条已失效' : '') + '，共 ' + s.approvals.length + ' 条') : '无']);
    rows.push(['改动批次', s.batches.length ? s.batches.map(function (b) {
      var c = { pending: 0, accepted: 0, rejected: 0 }; b.files.forEach(function (f) { c[f.review] += 1; });
      return '第 ' + b.n + ' 批（' + b.label + '）：待审阅 ' + c.pending + ' · 已接受 ' + c.accepted + ' · 已恢复 ' + c.rejected + (b.restore && b.restore.status === 'held' ? ' · 恢复暂缓（冲突：' + b.restore.conflicts.join('、') + '）' : '') + (b.restore && b.restore.status === 'partial' ? ' · 部分恢复' : '');
    }).join('\n') : '无']);
    rows.push(['检查点', s.checkpoints.length ? s.checkpoints.map(function (c) { return c.label; }).join('\n') : '无']);
    rows.push(['子智能体', s.subagents.length ? s.subagents.map(function (x) { return x.name + '（' + x.role + '）· ' + ({ running: '运行中', done: '已完成', failed: '失败' })[x.state] + ' · 整合：' + ({ none: '—', ready: '就绪待整合', integrated: '已整合', conflict: '冲突暂停' })[x.integration] + (x.copy ? ' · 副本：' + (x.copy.state === 'reclaimed' ? '已回收' : (retentionReasons(x).length ? '保留（' + retentionReasons(x).join('；') + '）' : '可回收')) : ''); }).join('\n') : '无']);
    rows.push(['子进程／后台作业', (s.children.filter(function (c) { return c.state !== 'exited'; }).map(function (c) { return c.name + '（Run #' + c.runId + ' 的子进程 · ' + ({ running: '运行中', unconfirmed: '未确认退出' })[c.state] + '）'; }).concat(s.jobs.map(function (j) { return '后台作业 ' + j.name + ' · ' + ({ running: '运行中', exited: '已退出' })[j.state]; })).join('\n')) || '无']);
    var t = usageTotals(s.trace), c = costEstimate(s.trace);
    rows.push(['追踪／用量', s.trace.requests.length || s.trace.erased ? ('请求 ' + t.requests + ' 条 · 发送尝试 ' + t.attempts + ' 次 · 已知输入 ' + t.input.toLocaleString() + ' · 已知输出 ' + t.output.toLocaleString() + (t.missingAttempts ? ' · ' + t.missingAttempts + ' 次尝试用量缺失' : '') + (t.erased ? ' · 已清除 ' + t.erased + ' 条（历史不完整）' : '') + ' · 费用 ' + fmtCost(c)) : '无']);
    rows.push(['只读授权', s.trace.auth.length ? s.trace.auth.map(function (a) { return a.subject + ' · ' + (a.status === 'active' ? '生效' : '已撤销'); }).join('\n') : '无']);
    rows.push(['窗口', s.window === 'open' ? '打开' : '已关闭（后台继续）']);
    return rows;
  }
  function fmtCost(c) {
    if (c.amount == null) return '未记录';
    var v = '≈¥' + c.amount.toFixed(3);
    if (c.coverage === 'partial') return v + '（部分估算：' + c.missingAttempts + ' 次尝试用量缺失）';
    if (c.coverage === 'gap') return v + '（历史不完整：已清除 ' + c.erased + ' 条）';
    return v + '（按' + c.priceVersion + '）';
  }

  return {
    initial: initial, reduce: reduce, describe: describe, ACTIONS: ACTIONS,
    usageTotals: usageTotals, costEstimate: costEstimate, fmtCost: fmtCost, fmtElapsed: fmtElapsed,
    PHASE_LABEL: PHASE_LABEL, END_LABEL: END_LABEL, PRICE: PRICE,
    helpers: { cur: cur, busyRun: busyRun, waitingLabel: waitingLabel, retentionReasons: retentionReasons, lockHeld: lockHeld, lockReason: lockReason, writerNote: writerNote }
  };
}));
