/* @ds-bundle: {"format":4,"namespace":"Durio","components":[{"name":"Icon"},{"name":"Button"},{"name":"IconButton"},{"name":"SelectChip"},{"name":"ContextRing"},{"name":"SessionNav"},{"name":"TitleBar"},{"name":"ChatMessage"},{"name":"Thinking"},{"name":"ToolCall"},{"name":"Table"},{"name":"Composer"},{"name":"Dialog"},{"name":"SidePanel"},{"name":"ChangeList"},{"name":"StepList"},{"name":"StatList"},{"name":"Mark"},{"name":"Welcome"},{"name":"Switch"},{"name":"Select"},{"name":"Segmented"},{"name":"SearchField"},{"name":"SettingsNav"},{"name":"SettingsSection"},{"name":"SettingRow"},{"name":"ToolGroup"},{"name":"TurnFold"},{"name":"ChangeCard"},{"name":"SubagentList"},{"name":"SubagentView"},{"name":"Status"},{"name":"Delta"},{"name":"ScoreBar"},{"name":"StatTiles"},{"name":"TokenChart"},{"name":"ScopeTree"},{"name":"QueryBar"},{"name":"Highlight"},{"name":"DataTable"},{"name":"CodeBlock"},{"name":"Waterfall"},{"name":"RequestDetail"},{"name":"RunCompare"},{"name":"Tag"},{"name":"TextField"},{"name":"Notice"},{"name":"EventLine"},{"name":"PermissionPrompt"},{"name":"VerifyReport"},{"name":"PlanList"},{"name":"RunBar"},{"name":"ContextBreakdown"},{"name":"ModelPicker"},{"name":"TerminalPanel"},{"name":"FileTree"},{"name":"CodeEditor"},{"name":"DiffView"},{"name":"ConflictView"},{"name":"CheckpointList"},{"name":"CommitBox"},{"name":"BranchPicker"},{"name":"QuickOpen"},{"name":"SearchResults"},{"name":"ResourceList"},{"name":"TaskList"},{"name":"MemoryList"},{"name":"MemoryDetail"},{"name":"MemoryConflict"},{"name":"CodeGraph"}]} */
(function () {
  var React = window.React;
  var h = React.createElement;
  var useState = React.useState;

  function cx() {
    var out = [];
    for (var i = 0; i < arguments.length; i++) if (arguments[i]) out.push(arguments[i]);
    return out.join(' ');
  }
  function omit(obj, keys) {
    var out = {};
    for (var k in obj) if (Object.prototype.hasOwnProperty.call(obj, k) && keys.indexOf(k) < 0) out[k] = obj[k];
    return out;
  }

  /* ---------- Icon: 24 grid, 1.6 stroke, currentColor ---------- */
  var PATHS = {
    plus: 'M12 5v14M5 12h14',
    search: 'M16 16l4 4M18 11a7 7 0 1 1-14 0 7 7 0 0 1 14 0z',
    sidebar: 'M6.5 4.5h11a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3h-11a3 3 0 0 1-3-3v-9a3 3 0 0 1 3-3zM9.5 4.5v15',
    'panel-right': 'M6.5 4.5h11a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3h-11a3 3 0 0 1-3-3v-9a3 3 0 0 1 3-3zM14.5 4.5v15',
    compose: 'M11.5 4.5H7a2.5 2.5 0 0 0-2.5 2.5v10A2.5 2.5 0 0 0 7 19.5h10a2.5 2.5 0 0 0 2.5-2.5v-4.5M17 4l3 3-7.5 7.5-3.5.5.5-3.5z',
    folder: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z',
    star: 'M12 4l2.4 5 5.4.6-4 3.7 1.1 5.4L12 16l-4.9 2.7 1.1-5.4-4-3.7 5.4-.6z',
    'chevron-right': 'M10 6.5l5.5 5.5-5.5 5.5',
    'chevron-down': 'M6.5 10l5.5 5.5 5.5-5.5',
    settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M17 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM11 17a2 2 0 1 1-4 0 2 2 0 0 1 4 0z',
    plug: 'M9 3.5v4M15 3.5v4M7 7.5h10v3a5 5 0 0 1-10 0zM12 15.5v5',
    bell: 'M6.5 16.5V11a5.5 5.5 0 0 1 11 0v5.5l1.5 1.5h-14zM10 20.5h4',
    'arrow-up': 'M12 19V5M6 11l6-6 6 6',
    sparkle: 'M12 3.5l1.8 5.2 5.2 1.8-5.2 1.8-1.8 5.2-1.8-5.2L5 10.5l5.2-1.8zM18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z',
    shield: 'M12 3.5l7 2.5v5.5c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6z',
    cpu: 'M8.5 6.5h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM9.5 3.5v3M14.5 3.5v3M9.5 17.5v3M14.5 17.5v3M3.5 9.5h3M3.5 14.5h3M17.5 9.5h3M17.5 14.5h3',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    x: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
    file: 'M7 3.5h7l4.5 4.5v12.5H7zM14 3.5V8h4.5',
    pencil: 'M15.5 4.5l4 4L9 19l-4.5 1 1-4.5z',
    terminal: 'M5 7l5 5-5 5M12.5 17.5h6.5',
    'arrow-left': 'M19 12H5M11 6l-6 6 6 6',
    external: 'M8 16l8-8M9.5 8H16v6.5',
    sun: 'M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M6 6l1.4 1.4M16.6 16.6L18 18M6 18l1.4-1.4M16.6 7.4L18 6M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0z',
    keyboard: 'M5.5 6.5h13a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM7.5 10h.01M10.5 10h.01M13.5 10h.01M16.5 10h.01M8.5 14h7',
    key: 'M19 9a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM12.2 11.8l-7.7 7.7M7 17.3l2 2M4.5 19.5l1.5 1.5',
    book: 'M6.5 4.5h11v15h-11a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2zM4.5 17.5a2 2 0 0 1 2-2h11',
    anchor: 'M14 5.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM12 7.5v13M4 12.5a8 8 0 0 0 16 0M8.5 10.5h7',
    archive: 'M4 5.5h16v4H4zM5.5 9.5v8a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-8M10 13h4',
    chart: 'M5 19.5V12M10 19.5V5M15 19.5v-6M20 19.5V9',
    info: 'M20.5 12a8.5 8.5 0 1 1-17 0 8.5 8.5 0 0 1 17 0zM12 11v5M12 8h.01',
    globe: 'M20.5 12a8.5 8.5 0 1 1-17 0 8.5 8.5 0 0 1 17 0zM3.5 12h17M12 3.5c2.4 2.6 3.5 5.6 3.5 8.5s-1.1 5.9-3.5 8.5c-2.4-2.6-3.5-5.6-3.5-8.5s1.1-5.9 3.5-8.5z',
    stack: 'M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4',
    undo: 'M4.5 9.5h9.5a5 5 0 0 1 0 10H9M8 6L4.5 9.5 8 13',
    redo: 'M19.5 9.5H10a5 5 0 0 0 0 10h5M16 6l3.5 3.5L16 13',
    'file-diff': 'M7 3.5h7l4.5 4.5v12.5H7zM14 3.5V8h4.5M10 12.5h5M12.5 10v5M10 17.5h5',
    copy: 'M9.5 9.5h9v10h-9zM14.5 9.5V4.5h-9v10h4',
    branch: 'M6 4v10.5M8.5 17.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM20.5 6.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM18 9c0 5-4 8.5-9.5 8.5',
    commit: 'M3.5 12h5M15.5 12h5M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0z',
    merge: 'M8.5 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM20.5 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM6 8.5v12M6 9c0 5 4 9 9.5 9',
    'circle-dashed': 'M12.84 4.04A8 8 0 0 1 16.36 5.29M18.22 6.97A8 8 0 0 1 19.83 10.34M19.96 12.84A8 8 0 0 1 18.71 16.36M17.03 18.22A8 8 0 0 1 13.66 19.83M11.16 19.96A8 8 0 0 1 7.64 18.71M5.78 17.03A8 8 0 0 1 4.17 13.66M4.04 11.16A8 8 0 0 1 5.29 7.64M6.97 5.78A8 8 0 0 1 10.34 4.17',
    pause: 'M8.5 5.5v13M15.5 5.5v13',
    play: 'M7.5 5.5v13l11-6.5z',
    refresh: 'M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4h-4',
    trash: 'M4.5 6.5h15M9.5 6.5v-2h5v2M6.5 6.5l1 13h9l1-13M10 10.5v5.5M14 10.5v5.5',
    eye: 'M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12zM14.5 12a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
    'eye-off': 'M3.5 3.5l17 17M10 5.7c.6-.1 1.3-.2 2-.2 6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-2.6 3.4M6.6 6.6C3.9 8.4 2.5 12 2.5 12s3.5 6.5 9.5 6.5c1.9 0 3.5-.6 4.9-1.5M9.9 9.9a3 3 0 0 0 4.2 4.2',
    bookmark: 'M7 4.5h10v15.5l-5-3.5-5 3.5z',
    database: 'M19.5 6c0 1.4-3.4 2.5-7.5 2.5S4.5 7.4 4.5 6s3.4-2.5 7.5-2.5 7.5 1.1 7.5 2.5zM4.5 6v12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5V6M4.5 12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5',
    activity: 'M3.5 12h4l2.5-6.5 4 13 2.5-6.5h4',
    'function': 'M15 4.5h-1a3 3 0 0 0-3 3v9a3 3 0 0 1-3 3H7M7.5 10.5H15',
    braces: 'M8.5 4.5h-1a2 2 0 0 0-2 2v3.5l-2 2 2 2v3.5a2 2 0 0 0 2 2h1M15.5 4.5h1a2 2 0 0 1 2 2v3.5l2 2-2 2v3.5a2 2 0 0 1-2 2h-1',
    alert: 'M10.3 5.1a2 2 0 0 1 3.4 0l6.8 11.8a2 2 0 0 1-1.7 3H5.2a2 2 0 0 1-1.7-3zM12 10v3.5M12 16.5h.01',
    clock: 'M20.5 12a8.5 8.5 0 1 1-17 0 8.5 8.5 0 0 1 17 0zM12 7.5V12l3 2',
    download: 'M12 4.5v11M7.5 11l4.5 4.5 4.5-4.5M5 19.5h14',
    message: 'M6.5 5.5h11a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2H11l-4 3v-3h-.5a2 2 0 0 1-2-2V7.5a2 2 0 0 1 2-2z',
    bolt: 'M13 3.5l-7.5 10h6l-1 7 7.5-10h-6z'
  };
  function Icon(props) {
    var size = props.size || 16;
    if (props.name === 'agent') return h(AgentAvatar, { size: size });
    if (props.name === 'stop') {
      return h('svg', { className: 'du-icon', width: size, height: size, viewBox: '0 0 24 24', 'aria-hidden': 'true' },
        h('rect', { x: 7, y: 7, width: 10, height: 10, rx: 2, fill: 'currentColor' }));
    }
    return h('svg', { className: cx('du-icon', props.className), width: size, height: size, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', strokeWidth: props.strokeWidth || 1.6, strokeLinecap: 'round', strokeLinejoin: 'round', 'aria-hidden': 'true' },
      h('path', { d: PATHS[props.name] || '' }));
  }

  /* ---------- Button ---------- */
  function Button(props) {
    var rest = omit(props, ['variant', 'size', 'icon', 'className', 'children']);
    return h('button', Object.assign({ type: 'button' }, rest, {
      className: cx('du-btn', 'du-btn-' + (props.variant || 'quiet'), props.size === 'sm' && 'du-btn-sm', props.className)
    }), props.icon ? h(Icon, { name: props.icon }) : null, props.children);
  }

  /* ---------- IconButton ---------- */
  function IconButton(props) {
    var rest = omit(props, ['icon', 'label', 'size', 'active', 'className']);
    return h('button', Object.assign({ type: 'button', 'aria-label': props.label, title: props.label, 'aria-pressed': props.active != null ? !!props.active : null }, rest, {
      className: cx('du-ib', props.size === 'sm' && 'du-ib-sm', props.active && 'du-ib-on', props.className)
    }), h(Icon, { name: props.icon, size: props.size === 'sm' ? 16 : 18 }));
  }

  /* ---------- SelectChip ---------- */
  function SelectChip(props) {
    var rest = omit(props, ['icon', 'label', 'value', 'className']);
    return h('button', Object.assign({ type: 'button', 'aria-haspopup': 'listbox' }, rest, { className: cx('du-chip', props.className) }),
      props.icon ? h(Icon, { name: props.icon }) : null,
      props.label ? h('span', null, props.label) : null,
      props.value ? h('span', { className: 'du-chip-v' }, props.value) : null,
      h(Icon, { name: 'chevron-down', size: 14 }));
  }

  /* ---------- ContextRing ---------- */
  function ContextRing(props) {
    var r = Math.max(0, Math.min(1, props.ratio || 0));
    var C = 2 * Math.PI * 6;
    var pct = Math.round(r * 100);
    return h('span', { className: cx('du-ring', r >= 0.8 && 'du-ring-hot'), title: '上下文已用 ' + pct + '%', role: 'img', 'aria-label': '上下文已用 ' + pct + '%' },
      h('svg', { width: 16, height: 16, viewBox: '0 0 16 16', 'aria-hidden': 'true' },
        h('circle', { className: 'du-ring-track', cx: 8, cy: 8, r: 6, fill: 'none', strokeWidth: 2 }),
        h('circle', { className: 'du-ring-fill', cx: 8, cy: 8, r: 6, fill: 'none', strokeWidth: 2, strokeLinecap: 'round', strokeDasharray: C * r + ' ' + C, transform: 'rotate(-90 8 8)' })),
      pct + '%');
  }

  /* ---------- SessionNav ---------- */
  function Dot(state) {
    if (state === 'running') return h('span', { className: 'du-dot', role: 'img', 'aria-label': '运行中' });
    if (state === 'waiting') return h('span', { className: 'du-ring-dot', role: 'img', 'aria-label': '等你确认' });
    if (state === 'failed') return h('span', { className: 'du-dot du-dot-failed', role: 'img', 'aria-label': '失败' });
    return null;
  }
  function SessionNav(props) {
    var opened = {};
    (props.projects || []).forEach(function (p) { opened[p.name] = !!p.open; });
    var s = useState(opened), open = s[0], setOpen = s[1];
    function row(item, nested) {
      var on = item.id === props.activeId;
      return h('button', { key: item.id, type: 'button', 'aria-current': on ? 'true' : null, className: cx('du-nav-row', nested && 'du-nav-in', on && 'du-nav-row-on'), onClick: props.onSelect ? function () { props.onSelect(item); } : null },
        Dot(item.state), item.fork ? h(Icon, { name: 'branch', size: 14, className: 'du-nav-fork' }) : null,
        h('span', { className: 'du-nav-t', title: item.fork ? '从「' + item.fork + '」分出' : null }, item.title));
    }
    var out = [];
    if (props.recent && props.recent.length) {
      out.push(h('div', { key: 'hr', className: 'du-nav-h' }, '会话'));
      props.recent.forEach(function (it) { out.push(row(it, false)); });
    }
    if (props.projects && props.projects.length) {
      out.push(h('div', { key: 'hp', className: cx('du-nav-h', props.onAddProject && 'du-nav-h-row') }, '项目',
        props.onAddProject ? h('button', { type: 'button', className: 'du-nav-add', 'aria-label': '打开文件夹', title: '打开文件夹', onClick: props.onAddProject }, h(Icon, { name: 'plus', size: 14 })) : null));
      props.projects.forEach(function (p) {
        var isOpen = open[p.name];
        var busy = (p.sessions || []).some(function (x) { return x.state === 'running'; });
        var waiting = (p.sessions || []).some(function (x) { return x.state === 'waiting'; });
        out.push(h('button', { key: 'p-' + p.name, type: 'button', 'aria-expanded': isOpen, className: 'du-nav-row du-nav-proj', onClick: function () { var n = Object.assign({}, open); n[p.name] = !isOpen; setOpen(n); } },
          h('span', { className: 'du-nav-chev' }, h(Icon, { name: isOpen ? 'chevron-down' : 'chevron-right', size: 14 })),
          h(Icon, { name: p.pinned ? 'star' : 'folder' }),
          h('span', { className: 'du-nav-t' }, p.name),
          (busy || waiting) && !isOpen ? Dot(waiting ? 'waiting' : 'running') : null));
        if (!isOpen) return;
        (p.sessions || []).forEach(function (it) { out.push(row(it, true)); });
        if (p.earlier && p.earlier.length) {
          out.push(h('div', { key: 'e-' + p.name, className: 'du-nav-sub' }, '更早'));
          p.earlier.forEach(function (it) { out.push(row(it, true)); });
        }
        if (p.more) out.push(h('div', { key: 'm-' + p.name, className: 'du-nav-more' }, '加载更多（' + p.more + ' 条）'));
      });
    }
    return h('nav', { className: 'du-nav', 'aria-label': '会话与项目' }, out);
  }

  /* ---------- TitleBar ---------- */
  function TitleBar(props) {
    return h('header', { className: 'du-titlebar' },
      props.lead ? h('div', { className: 'du-titlebar-l' }, props.lead) : null,
      h('h1', { className: 'du-titlebar-t' }, props.title),
      props.actions ? h('div', { className: 'du-titlebar-a' }, props.actions) : null);
  }

  /* ---------- ChatMessage ---------- */
  function inline(text, key) {
    var out = [], re = /(`[^`]+`|\*\*[^*]+\*\*)/g, last = 0, m, i = 0;
    while ((m = re.exec(text))) {
      if (m.index > last) out.push(text.slice(last, m.index));
      var t = m[0];
      out.push(t[0] === '`' ? h('code', { key: key + '-' + i++, className: 'du-code' }, t.slice(1, -1)) : h('strong', { key: key + '-' + i++ }, t.slice(2, -2)));
      last = m.index + t.length;
    }
    if (last < text.length) out.push(text.slice(last));
    return out;
  }
  function richText(src) {
    return String(src).split(/\n\n+/).map(function (block, b) {
      var lines = block.split('\n');
      if (lines.every(function (l) { return /^- /.test(l); })) {
        return h('ul', { key: b }, lines.map(function (l, i) { return h('li', { key: i }, inline(l.slice(2), b + '.' + i)); }));
      }
      return h('p', { key: b }, inline(block, String(b)));
    });
  }
  function ChatMessage(props) {
    if (props.role === 'user') {
      var bubble = h('div', { className: 'du-bubble' }, props.children);
      return h('div', { className: 'du-msg du-msg-user' }, props.actions
        ? h('div', { className: 'du-msg-col' }, bubble, h('div', { className: cx('du-msg-acts', props.actionsShown && 'du-msg-acts-on') }, props.actions))
        : bubble);
    }
    return h('div', { className: 'du-msg du-msg-ai' },
      typeof props.children === 'string' ? richText(props.children) : props.children,
      props.meta ? h('div', null, h('span', { className: 'du-meta' }, props.meta)) : null);
  }

  /* ---------- Thinking ---------- */
  function Thinking(props) {
    var running = props.state === 'running';
    var s = useState(props.open != null ? props.open : running), open = s[0], setOpen = s[1];
    var label = (running ? '思考中' : '已思考') + (props.seconds != null ? ' · ' + props.seconds + 's' : '');
    return h('div', { className: cx('du-think', running && 'du-think-run') },
      h('button', { type: 'button', className: 'du-think-head', 'aria-expanded': open, onClick: function () { setOpen(!open); } },
        h(Icon, { name: 'sparkle' }), h('span', null, label), h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 })),
      open && props.children ? h('div', { className: 'du-think-body' }, props.children) : null);
  }

  /* ---------- ToolCall ---------- */
  /* ---------- AgentAvatar: a half-disc, after π ---------- */
  function AgentAvatar(props) {
    var size = props.size || 16;
    return h('svg', { className: cx('du-av', props.running && 'du-av-run'), width: size, height: size, viewBox: '0 0 16 16', 'aria-hidden': 'true' },
      h('circle', { className: 'du-av-t', cx: 8, cy: 8, r: 7, strokeWidth: 1 }),
      h('path', { className: 'du-av-b', d: 'M1 8a7 7 0 0 0 14 0z' }));
  }

  /* ---------- ToolCall ---------- */
  var TOOLS = { read: ['file', '读取'], write: ['file', '写入'], edit: ['pencil', '编辑'], bash: ['terminal', '运行'], web: ['globe', '搜索'], plugin: ['plug', '调用'], agent: [null, '子智能体'] };
  function ToolCall(props) {
    var def = TOOLS[props.tool] || TOOLS.read;
    var agent = props.tool === 'agent';
    var hasBody = !agent && !!(props.diff || props.output);
    var s = useState(!!props.open), open = s[0], setOpen = s[1];
    var meta = null;
    if (props.state === 'running') {
      meta = h('span', { className: 'du-tool-run' }, h('span', { className: 'du-dot' }), '运行中');
    } else if (props.state === 'failed') {
      meta = h('span', { className: 'du-tool-meta du-fail' }, h(Icon, { name: 'x', size: 14 }), props.exit != null ? ' exit ' + props.exit : ' 失败');
    } else if (props.added != null || props.removed != null) {
      meta = h('span', { className: 'du-tool-meta' }, h('span', { className: 'du-add' }, '+' + (props.added || 0)), ' ', h('span', { className: 'du-del' }, '−' + (props.removed || 0)));
    } else if (props.meta) {
      meta = h('span', { className: 'du-tool-meta' }, props.meta);
    }
    var body = null;
    if (hasBody && open) {
      body = h('div', { className: 'du-tool-body' }, props.diff
        ? props.diff.map(function (d, i) {
            var t = d.t || 'ctx';
            return h('div', { key: i, className: cx('du-line', t !== 'ctx' && 'du-line-' + t) }, h('span', { className: 'du-line-p' }, t === 'add' ? '+' : t === 'del' ? '−' : ''), d.s);
          })
        : h('div', { className: 'du-out' }, props.output));
    }
    var onClick = agent ? props.onOpen : hasBody ? function () { setOpen(!open); } : null;
    return h('div', { className: cx('du-tool', agent && 'du-tool-agent') },
      h('button', { type: 'button', className: 'du-tool-head', 'aria-expanded': hasBody ? open : null, onClick: onClick },
        agent ? h(AgentAvatar, { running: props.state === 'running' }) : h(Icon, { name: def[0] }),
        h('span', { className: 'du-tool-verb' }, def[1]),
        h('span', { className: cx('du-tool-target', (agent || props.tool === 'web') && 'du-tool-target-sans') }, props.target), meta,
        agent || hasBody ? h('span', { className: 'du-tool-chev' }, h(Icon, { name: agent || !open ? 'chevron-right' : 'chevron-down', size: 14 })) : null),
      body);
  }

  /* ---------- ToolGroup: consecutive calls folded into one line ---------- */
  var PAST = { read: ['读取了', '个文件'], write: ['写入了', '个文件'], edit: ['编辑了', '个文件'], bash: ['运行了', '条命令'], web: ['搜索了', '次网页'], plugin: ['调用了', '次插件'], agent: ['启动了', '个子智能体'] };
  var FILE_KINDS = { read: 1, write: 1, edit: 1 };
  function ToolGroup(props) {
    var calls = props.calls || [];
    var running = calls.some(function (c) { return c.state === 'running'; });
    var failed = calls.filter(function (c) { return c.state === 'failed'; }).length;
    var s = useState(props.open != null ? props.open : running), open = s[0], setOpen = s[1];
    var order = [], counts = {}, seen = {};
    calls.forEach(function (c) {
      if (c.state === 'running') return;
      var k = c.tool;
      if (counts[k] == null) { counts[k] = 0; seen[k] = {}; order.push(k); }
      if (!FILE_KINDS[k]) counts[k]++;
      else if (!seen[k][c.target]) { seen[k][c.target] = 1; counts[k]++; }
    });
    var text = order.map(function (k) { var p = PAST[k] || ['调用了', '次工具']; return p[0] + ' ' + counts[k] + ' ' + p[1]; }).join('，');
    var kinds = calls.map(function (c) { return c.tool; });
    var same = kinds.every(function (k) { return k === kinds[0]; });
    var icon = same && TOOLS[kinds[0]] && TOOLS[kinds[0]][0] ? TOOLS[kinds[0]][0] : 'stack';
    return h('div', { className: 'du-group' },
      h('button', { type: 'button', className: 'du-tool-head', 'aria-expanded': open, onClick: function () { setOpen(!open); } },
        h(Icon, { name: icon }),
        h('span', { className: 'du-group-t' }, text || '正在调用工具'),
        failed ? h('span', { className: 'du-tool-meta du-fail' }, h(Icon, { name: 'x', size: 14 }), ' ' + failed + ' 项失败') : null,
        running ? h('span', { className: 'du-tool-run' }, h('span', { className: 'du-dot' }), '进行中') : null,
        h('span', { className: 'du-tool-chev' }, h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 }))),
      open ? h('div', { className: 'du-group-b' }, calls.map(function (c, i) { return h(ToolCall, Object.assign({ key: i }, c)); })) : null);
  }

  /* ---------- TurnFold: a finished turn's work, behind its duration ---------- */
  function TurnFold(props) {
    var s = useState(!!props.open), open = s[0], setOpen = s[1];
    return h('div', { className: 'du-fold' },
      h('button', { type: 'button', className: 'du-fold-head', 'aria-expanded': open, onClick: function () { setOpen(!open); } },
        h('span', null, '用时 ' + props.duration), h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 })),
      open ? h('div', { className: 'du-fold-b' }, props.children) : null);
  }

  /* ---------- ChangeCard: what a turn edited, with undo ---------- */
  function ChangeCard(props) {
    var files = props.files || [];
    var add = 0, del = 0;
    files.forEach(function (f) { add += f.added || 0; del += f.removed || 0; });
    var one = files.length === 1;
    var name = one ? files[0].path.slice(files[0].path.lastIndexOf('/') + 1) : files.length + ' 个文件';
    var title = props.undone ? '已撤销 ' + name + ' 的编辑' : '已编辑 ' + name;
    return h('div', { className: cx('du-cc', props.undone && 'du-cc-undone') },
      h('div', { className: 'du-cc-h' },
        h('span', { className: 'du-cc-ic' }, h(Icon, { name: 'file-diff', size: 18 })),
        h('div', { className: 'du-cc-t' },
          h('div', { className: 'du-cc-title', title: one ? files[0].path : null }, title),
          h('div', { className: 'du-cc-n' }, h('span', { className: 'du-add' }, '+' + add), ' ', h('span', { className: 'du-del' }, '−' + del))),
        h('div', { className: 'du-cc-a' },
          props.undone
            ? h(Button, { variant: 'ghost', size: 'sm', icon: 'redo', onClick: props.onRedo }, '重做')
            : h(Button, { variant: 'ghost', size: 'sm', icon: 'undo', onClick: props.onUndo }, '撤销'),
          h(Button, { size: 'sm', onClick: props.onView }, '查看变更'))),
      one ? null : files.slice(0, 5).map(function (f) {
        var cut = f.path.lastIndexOf('/');
        return h('div', { key: f.path, className: 'du-cc-row', title: f.path },
          h('span', { className: 'du-change-p' }, cut > 0 ? h('span', { className: 'du-change-dir' }, f.path.slice(0, cut + 1)) : null, h('span', { className: 'du-change-name' }, f.path.slice(cut + 1))),
          h('span', { className: 'du-change-n' }, h('span', { className: 'du-add' }, '+' + (f.added || 0)), ' ', h('span', { className: 'du-del' }, '−' + (f.removed || 0))));
      }),
      !one && files.length > 5 ? h('div', { className: 'du-cc-more' }, '还有 ' + (files.length - 5) + ' 个文件') : null);
  }

  /* ---------- Table ---------- */
  function Table(props) {
    var cols = props.columns || [];
    return h('table', { className: 'du-table' },
      h('thead', null, h('tr', null, cols.map(function (c, i) { return h('th', { key: i, className: c.num ? 'du-num' : null }, c.label); }))),
      h('tbody', null, (props.rows || []).map(function (r, i) {
        return h('tr', { key: i }, cols.map(function (c, j) { return h('td', { key: j, className: c.num ? 'du-num' : null }, r[j]); }));
      })));
  }

  /* ---------- Composer ---------- */
  function Composer(props) {
    var s = useState(''), text = s[0], setText = s[1];
    var running = !!props.running;
    function submit() { if (props.onSubmit && text.trim()) { props.onSubmit(text); setText(''); } }
    return h('div', { className: cx('du-composer', props.compact && 'du-composer-compact') },
      props.attachments && props.attachments.length ? h('div', { className: 'du-att-row' }, props.attachments.map(function (a, i) {
        return h('span', { key: i, className: 'du-att', title: a.label }, h(Icon, { name: a.icon || 'file', size: 14 }), h('span', { className: 'du-att-l' }, a.label),
          h('button', { type: 'button', className: 'du-att-x', 'aria-label': '移除 ' + a.label, onClick: a.onRemove }, h(Icon, { name: 'x', size: 12 })));
      })) : null,
      h('textarea', { rows: 2, value: text, placeholder: props.placeholder || '让 durio 帮你做任何事', 'aria-label': '输入任务',
        onChange: function (e) { setText(e.target.value); },
        onKeyDown: function (e) { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); submit(); } } }),
      h('div', { className: 'du-composer-bar' },
        h(IconButton, { icon: 'plus', label: '添加文件或图片', size: 'sm' }),
        h(SelectChip, { icon: 'shield', label: props.agent || '智能体', className: 'du-chip-agent' }),
        h(SelectChip, { label: props.permission || '全自动' }),
        h('span', { className: 'du-composer-sp' }),
        props.contextRatio != null ? h(ContextRing, { ratio: props.contextRatio }) : null,
        h(SelectChip, { icon: 'cpu', label: props.model || '选择模型', value: props.effort, className: 'du-chip-model' }),
        running
          ? h('button', { type: 'button', className: 'du-send du-send-stop', 'aria-label': '停止', title: '停止', onClick: props.onStop }, h(Icon, { name: 'stop' }))
          : h('button', { type: 'button', className: 'du-send', 'aria-label': '发送', title: '发送', disabled: !text.trim(), onClick: submit }, h(Icon, { name: 'arrow-up', strokeWidth: 2 }))));
  }

  /* ---------- Dialog ---------- */
  function Dialog(props) {
    return h('div', { className: 'du-dialog', role: 'dialog', 'aria-modal': 'true', 'aria-label': props.title },
      h('h2', { className: 'du-dialog-t' }, props.title),
      h('div', { className: 'du-dialog-b' }, typeof props.children === 'string' ? h('p', null, props.children) : props.children),
      h('div', { className: 'du-dialog-f' },
        h(Button, { variant: 'ghost', onClick: props.onCancel }, props.cancelLabel || '取消'),
        h(Button, { variant: props.danger ? 'danger' : 'primary', onClick: props.onConfirm }, props.confirmLabel)));
  }

  /* ---------- SidePanel: right panel, closed by default ---------- */
  /* ---------- Segmented: two to four options, or the panel's tabs ---------- */
  function Segmented(props) {
    var opts = (props.options || []).map(function (o) { return typeof o === 'string' ? { value: o, label: o } : o; });
    var s = useState(props.value != null ? props.value : (opts[0] && opts[0].value)), cur = s[0], setCur = s[1];
    var value = props.onChange && props.value != null ? props.value : cur;
    var tabs = props.role === 'tablist';
    return h('div', { className: cx('du-seg', props.stretch && 'du-seg-stretch'), role: tabs ? 'tablist' : 'radiogroup', 'aria-label': props.label },
      opts.map(function (o) {
        var on = o.value === value;
        return h('button', { key: o.value, type: 'button', role: tabs ? 'tab' : 'radio', 'aria-selected': tabs ? on : null, 'aria-checked': tabs ? null : on, className: cx('du-seg-b', on && 'du-seg-on'), onClick: function () { setCur(o.value); if (props.onChange) props.onChange(o.value); } },
          o.label, o.count != null ? h('span', { className: 'du-seg-n' }, o.count) : null);
      }));
  }

  function SidePanel(props) {
    var tabs = props.tabs || [];
    var s = useState(props.active || (tabs[0] && tabs[0].id)), active = s[0], setActive = s[1];
    var cur = tabs.filter(function (t) { return t.id === active; })[0];
    return h('aside', { className: cx('du-panel', props.wide && 'du-panel-wide'), 'aria-label': props.label || '详情' },
      h('div', { className: 'du-panel-h' },
        h(Segmented, { role: 'tablist', stretch: true, value: active, onChange: setActive, options: tabs.map(function (t) { return { value: t.id, label: t.label, count: t.count }; }) }),
        h(IconButton, { icon: 'x', label: '关闭右侧栏', size: 'sm', onClick: props.onClose })),
      h('div', { className: 'du-panel-b', role: 'tabpanel' }, cur ? cur.content : null));
  }

  /* ---------- SubagentList ---------- */
  function SubagentList(props) {
    var agents = props.agents || [];
    var run = agents.filter(function (a) { return a.state === 'running'; });
    var done = agents.filter(function (a) { return a.state !== 'running'; });
    function row(a) {
      var meta = a.state === 'running' ? h('span', { className: 'du-tool-run' }, h('span', { className: 'du-dot' }), '运行中')
        : a.state === 'failed' ? h('span', { className: 'du-tool-meta du-fail' }, h(Icon, { name: 'x', size: 14 }), ' 失败')
        : h('span', { className: 'du-agent-time' }, a.time);
      return h('button', { key: a.id, type: 'button', className: 'du-change du-agent-row', onClick: props.onOpen ? function () { props.onOpen(a); } : null },
        h(AgentAvatar, { running: a.state === 'running' }), h('span', { className: 'du-change-p du-change-name' }, a.name), a.role ? h(Tag, null, a.role) : null, meta);
    }
    return h('div', { className: 'du-agents' },
      h('div', { className: 'du-nav-h' }, '运行中 · ' + run.length),
      run.length ? run.map(row) : h('div', { className: 'du-agents-empty' }, '没有运行中的子智能体'),
      h('div', { className: 'du-nav-h' }, '已完成 · ' + done.length),
      done.length ? done.map(row) : h('div', { className: 'du-agents-empty' }, '还没有完成的子智能体'));
  }

  /* ---------- SubagentView: one subagent's own conversation ---------- */
  function SubagentView(props) {
    return h('div', { className: 'du-subview' },
      h('div', { className: 'du-subview-h' },
        h(IconButton, { icon: 'arrow-left', label: '返回子智能体列表', size: 'sm', onClick: props.onBack }),
        h(AgentAvatar, { running: props.state === 'running' }),
        h('div', { className: 'du-subview-ht' },
          h('span', { className: 'du-subview-n', title: props.name }, props.name),
          props.model || props.branch ? h('span', { className: 'du-subview-m' }, [props.model, props.branch ? 'worktree ' + props.branch : null].filter(Boolean).join(' · ')) : null),
        props.role ? h(Tag, null, props.role) : null),
      h('div', { className: 'du-subview-b' }, props.children));
  }

  /* ---------- ChangeList ---------- */
  function DiffBody(lines) {
    return h('div', { className: 'du-tool-body' }, lines.map(function (d, i) {
      var t = d.t || 'ctx';
      return h('div', { key: i, className: cx('du-line', t !== 'ctx' && 'du-line-' + t) }, h('span', { className: 'du-line-p' }, t === 'add' ? '+' : t === 'del' ? '−' : ''), d.s);
    }));
  }
  function ChangeList(props) {
    var files = props.files || [];
    var s = useState(props.openPath || null), openPath = s[0], setOpen = s[1];
    var add = 0, del = 0;
    files.forEach(function (f) { add += f.added || 0; del += f.removed || 0; });
    if (!files.length) return h('div', { className: 'du-empty' }, '这个会话还没有改动文件');
    return h('div', { className: 'du-changes' },
      h('div', { className: 'du-sum' }, h('b', null, files.length + ' 个文件'), h('span', { className: 'du-add' }, '+' + add), h('span', { className: 'du-del' }, '−' + del)),
      files.map(function (f) {
        var cut = f.path.lastIndexOf('/');
        var on = openPath === f.path;
        return h(React.Fragment, { key: f.path },
          h('button', { type: 'button', className: cx('du-change', on && 'du-change-on'), 'aria-expanded': f.diff ? on : null, title: f.path, onClick: function () { setOpen(on ? null : f.path); if (props.onOpen) props.onOpen(f); } },
            h(Icon, { name: f.state === 'new' ? 'file' : 'pencil' }),
            h('span', { className: 'du-change-p' }, cut > 0 ? h('span', { className: 'du-change-dir' }, f.path.slice(0, cut + 1)) : null, h('span', { className: 'du-change-name' }, f.path.slice(cut + 1))),
            f.state === 'new' ? h('span', { className: 'du-change-tag' }, '新建') : null,
            h('span', { className: 'du-change-n' }, h('span', { className: 'du-add' }, '+' + (f.added || 0)), ' ', h('span', { className: 'du-del' }, '−' + (f.removed || 0)))),
          on && f.diff ? DiffBody(f.diff) : null);
      }));
  }

  /* ---------- StepList: the run as plain steps ---------- */
  var STEP_ICON = { think: 'sparkle', read: 'file', write: 'file', edit: 'pencil', bash: 'terminal' };
  function StepList(props) {
    var steps = props.steps || [];
    return h('div', { className: 'du-steps' },
      props.summary ? h('div', { className: 'du-sum' }, h('b', null, props.summary)) : null,
      steps.map(function (st, i) {
        var t = st.state === 'running' ? h('span', { className: 'du-tool-run' }, h('span', { className: 'du-dot' }), '运行中')
          : st.state === 'failed' ? h('span', { className: 'du-fail' }, h(Icon, { name: 'x', size: 14 }), ' ' + (st.duration || '失败'))
          : st.duration;
        return h('div', { key: i, className: cx('du-step', 'du-step-' + st.kind) },
          h(Icon, { name: STEP_ICON[st.kind] || 'file' }),
          h('span', { className: 'du-step-l' }, st.label, st.target ? h('span', { className: 'du-step-x' }, ' ' + st.target) : null),
          h('span', { className: 'du-step-t' }, t));
      }),
      props.sources && props.sources.length ? h(React.Fragment, null,
        h('div', { className: 'du-stats-sep' }),
        h('div', { className: 'du-nav-h' }, '来源'),
        props.sources.map(function (src, i) {
          return h('div', { key: i, className: 'du-step' }, h(Icon, { name: src.icon || 'plug' }), h('span', { className: 'du-step-l' }, src.label), h('span', { className: 'du-step-t' }, src.meta || ''));
        })) : null,
      props.onOpenTrace ? h('button', { type: 'button', className: 'du-step-link', onClick: props.onOpenTrace }, h(Icon, { name: 'chart', size: 14 }), '在追踪中查看每个请求') : null);
  }

  /* ---------- StatList ---------- */
  function StatList(props) {
    return h('div', { className: 'du-stats' }, (props.items || []).map(function (it, i) {
      if (it.sep) return h('div', { key: i, className: 'du-stats-sep' });
      return h('div', { key: i, className: 'du-stat' },
        h('div', { className: 'du-stat-r' }, h('span', { className: 'du-stat-l' }, it.label), h('span', { className: 'du-stat-v' }, it.value)),
        it.ratio != null ? h('div', { className: cx('du-bar', it.ratio >= 0.8 && 'du-bar-hot'), role: 'img', 'aria-label': it.label + ' ' + Math.round(it.ratio * 100) + '%' }, h('i', { style: { width: Math.max(0, Math.min(1, it.ratio)) * 100 + '%' } })) : null,
        it.hint ? h('div', { className: 'du-stat-hint' }, it.hint) : null);
    }));
  }

  /* ---------- Mark: the logo, a durian pie with one slice lifted ---------- */
  var PIE = { crust: 'M32 6.4 A4.98 4.98 0 0 1 40.76 7.94 A4.98 4.98 0 0 1 48.46 12.39 A4.98 4.98 0 0 1 54.17 19.2 A4.98 4.98 0 0 1 57.21 27.55 A4.98 4.98 0 0 1 57.21 36.45 A4.98 4.98 0 0 1 54.17 44.8 A4.98 4.98 0 0 1 48.46 51.61 A4.98 4.98 0 0 1 40.76 56.06 A4.98 4.98 0 0 1 32 57.6 A4.98 4.98 0 0 1 23.24 56.06 A4.98 4.98 0 0 1 15.54 51.61 A4.98 4.98 0 0 1 9.83 44.8 A4.98 4.98 0 0 1 6.79 36.45 A4.98 4.98 0 0 1 6.79 27.55 A4.98 4.98 0 0 1 9.83 19.2 A4.98 4.98 0 0 1 15.54 12.39 A4.98 4.98 0 0 1 23.24 7.94 A4.98 4.98 0 0 1 32 6.4Z', body: 'M32 32L70.04 19.64A40 40 0 1 1 32 -8Z', slice: 'M32 32L32 -8A40 40 0 0 1 70.04 19.64Z', lines: 'M32 32L43.17 47.37 M32 32L20.83 47.37 M32 32L13.93 26.13', lift: 'translate(2.12 -2.91)' };
  var markSeq = 0;
  function Mark(props) {
    var size = props.size || 32;
    var id = useState(function () { return 'du-mk' + (++markSeq); })[0];
    function pie(k) {
      return [h('path', { key: k + 'c', className: 'du-mark-crust', d: PIE.crust }),
        h('circle', { key: k + 'f', className: 'du-mark-fill', cx: 32, cy: 32, r: 19.5, strokeWidth: 1.2 })];
    }
    return h('svg', { className: 'du-mark', width: size, height: size, viewBox: '0 0 64 64', role: 'img', 'aria-label': 'durio' },
      h('defs', null, h('clipPath', { id: id + 'b' }, h('path', { d: PIE.body })), h('clipPath', { id: id + 's' }, h('path', { d: PIE.slice }))),
      h('g', { clipPath: 'url(#' + id + 'b)' }, pie('b'), h('path', { className: 'du-mark-line', d: PIE.lines, fill: 'none', strokeWidth: 1.4, strokeLinecap: 'round' })),
      h('g', { transform: PIE.lift, clipPath: 'url(#' + id + 's)' }, pie('s')));
  }

  /* ---------- Welcome: an empty session ---------- */
  function Welcome(props) {
    var recent = props.recent || [];
    return h('div', { className: 'du-welcome' },
      h(Mark, { size: 44 }),
      h('h1', { className: 'du-welcome-t' }, props.title || '说说你想做什么'),
      props.project || props.branch ? h('div', { className: 'du-welcome-chips' },
        props.project ? h(SelectChip, { icon: 'folder', label: props.project, onClick: props.onProject }) : null,
        props.branch ? h(SelectChip, { icon: 'branch', label: props.branch, onClick: props.onBranch }) : null) : null,
      h('div', { className: 'du-welcome-box' }, props.children),
      recent.length ? h('div', { className: 'du-welcome-recent' },
        h('div', { className: 'du-welcome-h' }, '继续最近的会话'),
        recent.map(function (r) {
          return h('button', { key: r.id, type: 'button', className: 'du-welcome-row', onClick: props.onResume ? function () { props.onResume(r); } : null },
            h('span', { className: 'du-dot-slot' }, Dot(r.state)), h('span', { className: 'du-nav-t' }, r.title), h('span', { className: 'du-nav-chev' }, h(Icon, { name: 'chevron-right', size: 14 })));
        })) : null);
  }

  /* ---------- Switch ---------- */
  function Switch(props) {
    var s = useState(!!(props.checked != null ? props.checked : props.defaultChecked)), cur = s[0], setCur = s[1];
    var on = props.onChange && props.checked != null ? props.checked : cur;
    return h('button', { type: 'button', role: 'switch', 'aria-checked': on, 'aria-label': props.label, disabled: props.disabled, className: cx('du-switch', on && 'du-switch-on'),
      onClick: function () { var v = !on; setCur(v); if (props.onChange) props.onChange(v); } },
      h('span', { className: 'du-switch-k' }));
  }

  /* ---------- Select: a native select, styled ---------- */
  function Select(props) {
    var opts = (props.options || []).map(function (o) { return typeof o === 'string' ? { value: o, label: o } : o; });
    var s = useState(props.value != null ? props.value : (opts[0] && opts[0].value)), cur = s[0], setCur = s[1];
    var value = props.onChange && props.value != null ? props.value : cur;
    return h('span', { className: 'du-select' },
      h('select', { value: value, 'aria-label': props.label, disabled: props.disabled, onChange: function (e) { setCur(e.target.value); if (props.onChange) props.onChange(e.target.value); } },
        opts.map(function (o) { return h('option', { key: o.value, value: o.value }, o.label); })),
      h(Icon, { name: 'chevron-down', size: 14 }));
  }

  /* ---------- SearchField ---------- */
  function SearchField(props) {
    return h('label', { className: 'du-search' },
      h(Icon, { name: 'search' }),
      h('input', { type: 'search', placeholder: props.placeholder || '搜索', value: props.value, onChange: props.onChange, 'aria-label': props.label || props.placeholder || '搜索' }));
  }

  /* ---------- SettingsNav ---------- */
  function SettingsNav(props) {
    return h('nav', { className: 'du-snav', 'aria-label': '设置' },
      h('h2', { className: 'du-snav-t' }, props.title || '设置'),
      props.search === false ? null : h(SearchField, { placeholder: '搜索设置' }),
      (props.groups || []).map(function (g) {
        return h('div', { key: g.label, className: 'du-nav' },
          h('div', { className: 'du-nav-h' }, g.label),
          g.items.map(function (it) {
            var on = it.id === props.active;
            return h('button', { key: it.id, type: 'button', 'aria-current': on ? 'page' : null, className: cx('du-nav-row', 'du-snav-row', on && 'du-nav-row-on'), onClick: props.onSelect ? function () { props.onSelect(it); } : null },
              h(Icon, { name: it.icon || 'settings' }), h('span', { className: 'du-nav-t' }, it.label),
              it.external ? h('span', { className: 'du-nav-chev' }, h(Icon, { name: 'external', size: 14 })) : null);
          }));
      }));
  }

  /* ---------- SettingsSection / SettingRow ---------- */
  function SettingsSection(props) {
    return h('section', { className: 'du-sset' },
      props.title ? h('h2', { className: 'du-sset-t' }, props.title) : null,
      h('div', { className: 'du-sset-card' }, props.children));
  }
  function SettingRow(props) {
    return h('div', { className: 'du-srow' },
      h('div', { className: 'du-srow-text' },
        h('div', { className: 'du-srow-t' }, props.title),
        props.description ? h('div', { className: 'du-srow-d' }, props.description) : null),
      props.children ? h('div', { className: 'du-srow-c' }, props.children) : null);
  }

  /* ---------- Status: an icon or a dot, plus a word ---------- */
  function Status(props) {
    var st = props.state || 'ok';
    return h('span', { className: cx('du-st', 'du-st-' + st) },
      st === 'running' ? h('span', { className: 'du-dot' }) : h(Icon, { name: st === 'err' ? 'x' : st === 'unverified' ? 'circle-dashed' : 'check', size: 14 }),
      h('span', null, props.children));
  }

  /* ---------- Delta: an arrow, a signed value, coloured by whether the move is good ---------- */
  function Delta(props) {
    var dir = props.dir || 'flat';
    if (dir === 'flat') return h('span', { className: 'du-delta du-delta-flat' }, props.children || '—');
    return h('span', { className: cx('du-delta', props.good ? 'du-delta-good' : 'du-delta-bad') },
      h(Icon, { name: 'arrow-up', size: 12, strokeWidth: 2, className: dir === 'down' ? 'du-flip' : null }), props.children);
  }

  /* ---------- ScoreBar: an inline meter ---------- */
  function ScoreBar(props) {
    var r = Math.max(0, Math.min(1, props.value || 0));
    var pct = Math.round(r * 100) + '%';
    return h('span', { className: 'du-score' },
      h('span', { className: 'du-score-t', role: 'img', 'aria-label': (props.label ? props.label + ' ' : '') + pct }, h('span', { className: 'du-score-f', style: { width: r * 100 + '%' } })),
      h('span', { className: 'du-score-v' }, props.text != null ? props.text : pct));
  }

  /* ---------- StatTiles: a KPI row ---------- */
  function StatTiles(props) {
    var items = props.items || [];
    return h('div', { className: 'du-tiles', style: { gridTemplateColumns: 'repeat(' + items.length + ', minmax(0, 1fr))' } }, items.map(function (it, i) {
      return h('div', { key: i, className: 'du-tile' },
        h('div', { className: 'du-tile-l' }, it.label),
        h('div', { className: 'du-tile-v' }, it.value),
        it.delta || it.sub ? h('div', { className: 'du-tile-s' }, it.delta ? h(Delta, { dir: it.dir, good: it.good }, it.delta) : null, it.sub ? h('span', null, it.sub) : null) : null);
    }));
  }

  /* ---------- TokenChart: input and output tokens per bucket, stacked ---------- */
  function compact(n) {
    if (n >= 1e6) return +(n / 1e6).toFixed(n >= 1e7 ? 0 : 1) + 'M';
    if (n >= 1e3) return +(n / 1e3).toFixed(n >= 1e5 ? 0 : 1) + 'K';
    return String(Math.round(n));
  }
  function niceMax(v) {
    var p = Math.pow(10, Math.floor(Math.log(v) / Math.LN10)), m = v / p;
    return (m <= 1 ? 1 : m <= 2 ? 2 : m <= 3 ? 3 : m <= 5 ? 5 : 10) * p;
  }
  function TokenChart(props) {
    var data = props.buckets || [];
    var s = useState(-1), hover = s[0], setHover = s[1];
    var v = useState('chart'), view = v[0], setView = v[1];
    var totals = data.map(function (d) { return d.input + d.output; });
    var max = niceMax(Math.max.apply(null, totals.concat([1])));
    var top = totals.indexOf(Math.max.apply(null, totals));
    var swatch = function (k) { return h('i', { className: 'du-sw du-sw-' + k }); };
    var head = h('div', { className: 'du-chart-h' },
      h('div', { className: 'du-chart-t' }, props.title || 'tokens'),
      h('div', { className: 'du-legend' }, h('span', null, swatch('in'), '输入'), h('span', null, swatch('out'), '输出')),
      h(Segmented, { label: '显示方式', value: view, onChange: setView, options: [{ value: 'chart', label: '图表' }, { value: 'table', label: '表格' }] }));
    if (view === 'table') {
      return h('div', { className: 'du-chart' }, head, h(Table, {
        columns: [{ label: props.bucketLabel || '日期' }, { label: '输入', num: true }, { label: '输出', num: true }],
        rows: data.map(function (d) { return [d.label, d.input.toLocaleString('en-US'), d.output.toLocaleString('en-US')]; }) }));
    }
    var pct = function (n) { return n / max * 100 + '%'; };
    return h('div', { className: 'du-chart' }, head,
      h('div', { className: 'du-plot' },
        [0, max / 2, max].map(function (t, i) { return h('div', { key: 'g' + i, className: 'du-grid', style: { bottom: pct(t) } }, h('span', null, compact(t))); }),
        h('div', { className: 'du-cols' }, data.map(function (d, i) {
          var tot = totals[i], on = hover === i;
          return h('div', { key: i, className: cx('du-col', on && 'du-col-on'), tabIndex: 0, role: 'img', 'aria-label': d.label + '：输入 ' + d.input.toLocaleString('en-US') + '，输出 ' + d.output.toLocaleString('en-US'),
              onMouseEnter: function () { setHover(i); }, onMouseLeave: function () { setHover(-1); }, onFocus: function () { setHover(i); }, onBlur: function () { setHover(-1); } },
            h('div', { className: 'du-colstack', style: { height: pct(tot) } },
              h('i', { className: 'du-seg-out', style: { flexGrow: d.output } }),
              h('i', { className: 'du-seg-in', style: { flexGrow: d.input } })),
            i === top && !on ? h('span', { className: 'du-cap', style: { bottom: pct(tot) } }, compact(tot)) : null,
            on ? h('div', { className: 'du-tip', style: { bottom: 'calc(' + pct(tot) + ' + 10px)' } },
              h('b', null, d.label),
              h('span', null, swatch('in'), '输入 ' + d.input.toLocaleString('en-US')),
              h('span', null, swatch('out'), '输出 ' + d.output.toLocaleString('en-US'))) : null);
        }))),
      h('div', { className: 'du-xaxis' }, data.map(function (d, i) { return h('span', { key: i }, d.label); })));
  }

  /* ---------- ScopeTree: all projects → project → session, with a figure per row ---------- */
  function ScopeTree(props) {
    var initial = {};
    (function mark(ns) { (ns || []).forEach(function (n) { if (n.open) initial[n.id] = true; mark(n.children); }); })(props.nodes);
    var s = useState(initial), open = s[0], setOpen = s[1];
    var rows = [];
    (function walk(ns, depth) {
      (ns || []).forEach(function (n) {
        var kids = n.children && n.children.length, isOpen = !!open[n.id], on = n.id === props.activeId;
        rows.push(h('div', { key: n.id, className: cx('du-tree-row', on && 'du-nav-row-on'), style: { paddingLeft: 4 + depth * 16 } },
          kids ? h('button', { type: 'button', className: 'du-tree-tog', 'aria-label': isOpen ? '收起' : '展开', 'aria-expanded': isOpen,
              onClick: function () { var o = Object.assign({}, open); o[n.id] = !isOpen; setOpen(o); } }, h(Icon, { name: isOpen ? 'chevron-down' : 'chevron-right', size: 14 }))
            : h('span', { className: 'du-tree-sp' }),
          h('button', { type: 'button', className: 'du-tree-main', 'aria-current': on ? 'true' : null, onClick: props.onSelect ? function () { props.onSelect(n); } : null },
            n.icon ? h(Icon, { name: n.icon }) : null, h('span', { className: 'du-nav-t' }, n.label), n.meta != null ? h('span', { className: 'du-tree-m' }, n.meta) : null)));
        if (kids && isOpen) walk(n.children, depth + 1);
      });
    })(props.nodes, 0);
    return h('nav', { className: 'du-tree', 'aria-label': props.label || '范围' }, rows);
  }

  /* ---------- QueryBar: free text plus key:value filters ---------- */
  function QueryBar(props) {
    return h('div', { className: 'du-query' },
      h(Icon, { name: 'search' }),
      (props.filters || []).map(function (f, i) {
        return h('span', { key: i, className: 'du-qchip' }, h('span', { className: 'du-qchip-k' }, f.key + ':'), h('span', null, f.value),
          h('button', { type: 'button', className: 'du-qchip-x', 'aria-label': '移除过滤 ' + f.key, onClick: props.onRemove ? function () { props.onRemove(i); } : null }, h(Icon, { name: 'x', size: 12 })));
      }),
      h('input', { type: 'search', className: 'du-query-in', defaultValue: props.value, 'aria-label': '查询', placeholder: props.placeholder || '搜索 prompt、回复和参数' }),
      props.count != null ? h('span', { className: 'du-query-n' }, props.count) : null,
      h(Button, { variant: 'ghost', size: 'sm', icon: 'plus', onClick: props.onAdd }, '过滤'));
  }

  /* ---------- Highlight: marks every match of a query ---------- */
  function Highlight(props) {
    var text = String(props.text == null ? '' : props.text), q = props.query;
    if (!q) return text;
    var out = [], low = text.toLowerCase(), ql = q.toLowerCase(), i = 0, j, k = 0;
    while ((j = low.indexOf(ql, i)) >= 0) {
      if (j > i) out.push(text.slice(i, j));
      out.push(h('mark', { key: k++, className: 'du-hl' }, text.slice(j, j + q.length)));
      i = j + q.length;
    }
    if (i < text.length) out.push(text.slice(i));
    return h(React.Fragment, null, out);
  }

  /* ---------- DataTable: selectable rows, numeric columns, optional match snippets ---------- */
  function DataTable(props) {
    var cols = props.columns || [];
    function pick(r) { return props.onSelect ? function () { props.onSelect(r); } : null; }
    function keys(r) { return props.onSelect ? function (e) { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); props.onSelect(r); } } : null; }
    return h('div', { className: 'du-dt-wrap' }, h('table', { className: 'du-dt' },
      h('colgroup', null, cols.map(function (c, i) { return h('col', { key: i, style: c.width ? { width: c.width } : null }); })),
      h('thead', null, h('tr', null, cols.map(function (c) {
        var sorted = props.sortKey === c.key;
        return h('th', { key: c.key, scope: 'col', className: c.num ? 'du-num' : null, 'aria-sort': sorted ? (props.sortDir === 'asc' ? 'ascending' : 'descending') : null },
          c.label, sorted ? h(Icon, { name: 'chevron-down', size: 12, className: props.sortDir === 'asc' ? 'du-flip' : null }) : null);
      }))),
      h('tbody', null, (props.rows || []).map(function (r) {
        var on = r.id === props.selectedId;
        var row = h('tr', { key: r.id, className: cx(on && 'du-dt-on', r.snippet && 'du-dt-has-snip'), onClick: pick(r), onKeyDown: keys(r), tabIndex: props.onSelect ? 0 : null, 'aria-selected': props.onSelect ? on : null },
          cols.map(function (c) { return h('td', { key: c.key, className: c.num ? 'du-num' : null }, r.cells[c.key]); }));
        if (!r.snippet) return row;
        return [row, h('tr', { key: r.id + '-s', className: cx('du-dt-snip', on && 'du-dt-on'), onClick: pick(r) }, h('td', { colSpan: cols.length }, r.snippet))];
      }))));
  }

  /* ---------- CodeBlock: raw text with a copy button ---------- */
  function CodeBlock(props) {
    var s = useState(false), copied = s[0], setCopied = s[1];
    function copy() {
      var p = navigator.clipboard && navigator.clipboard.writeText(props.code || '');
      if (p && p.catch) p.catch(function () {});
      setCopied(true); setTimeout(function () { setCopied(false); }, 1200);
    }
    return h('div', { className: 'du-codeblock' },
      h('div', { className: 'du-codeblock-h' }, h('span', null, props.label || '原文'), h(IconButton, { icon: copied ? 'check' : 'copy', label: copied ? '已复制' : '复制', size: 'sm', onClick: copy })),
      h('pre', { style: props.maxHeight ? { maxHeight: props.maxHeight } : null }, h(Highlight, { text: props.code, query: props.highlight })));
  }

  /* ---------- Waterfall: a turn's requests and tool calls on one time axis ---------- */
  function secs(ms) { return ms >= 1000 ? (ms / 1000).toFixed(ms >= 10000 ? 0 : 1) + ' 秒' : ms + ' 毫秒'; }
  function Waterfall(props) {
    var spans = props.spans || [];
    var total = props.total || spans.reduce(function (m, sp) { return Math.max(m, sp.start + sp.duration); }, 0) || 1;
    var swatch = function (k) { return h('i', { className: 'du-sw du-sw-' + k }); };
    return h('div', { className: 'du-wf' },
      h('div', { className: 'du-wf-row du-wf-axis' }, h('span', null, props.title || ''), h('span', { className: 'du-wf-ax' }, h('span', null, '0'), h('span', null, secs(total))), h('span')),
      spans.map(function (sp, i) {
        return h('div', { key: i, className: cx('du-wf-row', 'du-wf-' + (sp.kind || 'llm'), sp.state === 'failed' && 'du-wf-failed', sp.selected && 'du-wf-on') },
          h('span', { className: 'du-wf-l' }, h(Icon, { name: sp.kind === 'tool' ? sp.icon || 'terminal' : 'cpu', size: 14 }), h('span', { className: 'du-wf-n' }, sp.name),
            sp.state === 'failed' ? h('span', { className: 'du-fail', 'aria-label': '失败' }, h(Icon, { name: 'x', size: 12 })) : null),
          h('span', { className: 'du-wf-track' }, h('i', { className: 'du-wf-bar', style: { left: sp.start / total * 100 + '%', width: Math.max(sp.duration / total * 100, 1) + '%' } })),
          h('span', { className: 'du-wf-t' }, secs(sp.duration)));
      }),
      h('div', { className: 'du-legend du-wf-legend' }, h('span', null, swatch('llm'), '模型请求'), h('span', null, swatch('tool'), '工具调用'), h('span', null, swatch('fail'), '失败')));
  }

  /* ---------- RequestDetail: one model request, all of it ---------- */
  var ROLES = { system: '系统', user: '用户', assistant: '助手', tool: '工具', tools: '工具定义' };
  function PromptRow(props) {
    var m = props.m;
    var s = useState(!!m.open), open = s[0], setOpen = s[1];
    return h('div', { className: 'du-pm-row' },
      h('button', { type: 'button', className: 'du-pm-head', 'aria-expanded': open, onClick: function () { setOpen(!open); } },
        h('span', { className: 'du-pm-role' }, ROLES[m.role] || m.role),
        h('span', { className: 'du-pm-prev' }, h(Highlight, { text: m.preview || String(m.content).split('\n')[0], query: props.highlight })),
        h('span', { className: 'du-pm-tok' }, m.tokens != null ? m.tokens.toLocaleString('en-US') : ''),
        h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 })),
      open ? h('pre', { className: 'du-pm-body' }, h(Highlight, { text: m.content, query: props.highlight })) : null);
  }
  function KV(pairs, sans) {
    return h('dl', { className: cx('du-kv2', sans && 'du-kv2-sans') }, (pairs || []).map(function (p, i) { return [h('dt', { key: 'k' + i }, p[0]), h('dd', { key: 'v' + i }, p[1])]; }));
  }
  function RequestDetail(props) {
    var s = useState(props.tab || 'params'), tab = s[0], setTab = s[1];
    var q = props.highlight, r = props.response || {}, body;
    if (tab === 'params') body = KV(props.params);
    else if (tab === 'prompt') body = h('div', { className: 'du-pm' }, (props.messages || []).map(function (m, i) { return h(PromptRow, { key: i, m: m, highlight: q }); }));
    else if (tab === 'request') body = h(CodeBlock, { label: '请求体 · JSON', code: props.request, highlight: q, maxHeight: 560 });
    else if (tab === 'response') body = h('div', { className: 'du-rd-stack' },
      r.text ? h('div', { className: 'du-msg du-msg-ai du-rd-text' }, h(Highlight, { text: r.text, query: q })) : null,
      r.toolCalls ? h(CodeBlock, { label: 'tool_calls', code: r.toolCalls, highlight: q }) : null,
      r.meta ? KV(r.meta) : null,
      r.raw ? h(CodeBlock, { label: '原始回复 · JSON', code: r.raw, highlight: q, maxHeight: 240 }) : null);
    else body = h(Waterfall, { spans: props.spans, title: props.spansTitle });
    return h('aside', { className: 'du-rd', 'aria-label': props.title },
      h('div', { className: 'du-rd-h' },
        h('div', { className: 'du-rd-ht' }, h('div', { className: 'du-rd-t' }, props.title), props.subtitle ? h('div', { className: 'du-rd-sub' }, props.subtitle) : null),
        h(IconButton, { icon: 'x', label: '关闭详情', size: 'sm', onClick: props.onClose })),
      h('div', { className: 'du-rd-meta' },
        props.status ? h(Status, { state: props.status.state }, props.status.text) : null,
        (props.stats || []).map(function (st, i) { return h('span', { key: i }, st[0] + ' ', h('b', null, st[1])); })),
      h('div', { className: 'du-rd-tabs' }, h(Segmented, { stretch: true, role: 'tablist', label: '请求详情', value: tab, onChange: setTab, options: [
        { value: 'params', label: '参数' }, { value: 'prompt', label: 'Prompt' }, { value: 'request', label: '请求' }, { value: 'response', label: '回复' }, { value: 'timeline', label: '时间线' }] })),
      h('div', { className: 'du-rd-b', role: 'tabpanel' }, body));
  }

  /* ---------- RunCompare: two eval runs, metric by metric ---------- */
  function RunCompare(props) {
    var a = props.a || {}, b = props.b || {};
    var side = function (letter, x) {
      return h('span', { className: 'du-cmp-side' }, h('span', { className: 'du-ab' }, letter), h('span', { className: 'du-cmp-run' }, h('span', null, x.label), x.sub ? h('span', { className: 'du-cmp-sub' }, x.sub) : null));
    };
    return h('div', { className: 'du-cmp' },
      h('div', { className: 'du-cmp-r du-cmp-h' }, h('span', { className: 'du-cmp-l' }, props.title || '对比'), side('A', a), side('B', b), h('span', { className: 'du-num' }, '变化')),
      (props.metrics || []).map(function (m, i) {
        return h('div', { key: i, className: 'du-cmp-r' }, h('span', { className: 'du-cmp-l' }, m.label), h('span', { className: 'du-cmp-v' }, m.a), h('span', { className: 'du-cmp-v' }, m.b),
          h('span', { className: 'du-num' }, h(Delta, { dir: m.dir, good: m.good }, m.delta)));
      }));
  }

  function rich(x, k) { return typeof x === 'string' ? inline(x, k) : x; }

  /* ---------- Tag: a short label ---------- */
  function Tag(props) {
    return h('span', { className: cx('du-tag', props.tone && 'du-tag-' + props.tone, props.mono && 'du-tag-mono'), title: props.title },
      props.icon ? h(Icon, { name: props.icon, size: 12 }) : null, props.children);
  }

  /* ---------- TextField: label, input and hint; a secret stays masked until revealed ---------- */
  var fieldSeq = 0;
  function TextField(props) {
    var id = useState(function () { return 'du-f' + (++fieldSeq); })[0];
    var s = useState(false), shown = s[0], setShown = s[1];
    var secret = props.type === 'secret';
    var attrs = { id: id, defaultValue: props.value, placeholder: props.placeholder, readOnly: props.readOnly, spellCheck: false, onChange: props.onChange, 'aria-invalid': props.error ? 'true' : null };
    var input = props.multiline
      ? h('textarea', Object.assign({ rows: props.rows || 3, className: props.mono ? 'du-field-mono' : null }, attrs))
      : h('input', Object.assign({ type: secret && !shown ? 'password' : 'text', className: props.mono || secret ? 'du-field-mono' : null }, attrs));
    return h('div', { className: 'du-field', style: props.width ? { width: props.width } : null },
      props.label ? h('label', { htmlFor: id, className: cx('du-field-l', props.hideLabel && 'du-vh') }, props.label) : null,
      h('div', { className: cx('du-field-box', props.multiline && 'du-field-multi', props.error && 'du-field-bad') }, input,
        secret ? h(IconButton, { icon: shown ? 'eye-off' : 'eye', label: shown ? '隐藏' : '显示', size: 'sm', onClick: function () { setShown(!shown); } }) : null,
        props.suffix || null),
      props.error || props.hint ? h('div', { className: cx('du-field-h', props.error && 'du-fail') }, props.error || props.hint) : null);
  }

  /* ---------- Notice: something changed under you, and what to do about it ---------- */
  var NOTICE_ICON = { info: 'info', warn: 'alert', err: 'x', ok: 'check' };
  function Notice(props) {
    var tone = props.tone || 'info';
    return h('div', { className: cx('du-notice', 'du-notice-' + tone, props.flat && 'du-notice-flat'), role: tone === 'warn' || tone === 'err' ? 'alert' : 'status' },
      h('span', { className: 'du-notice-ic' }, h(Icon, { name: props.icon || NOTICE_ICON[tone] })),
      h('div', { className: 'du-notice-t' },
        props.title ? h('div', { className: 'du-notice-h' }, rich(props.title, 'nt')) : null,
        props.children ? h('div', null, rich(props.children, 'nb')) : null),
      props.actions ? h('div', { className: 'du-notice-a' }, props.actions) : null,
      props.onClose ? h(IconButton, { icon: 'x', label: '关闭提示', size: 'sm', onClick: props.onClose }) : null);
  }

  /* ---------- EventLine: a quiet line in the stream for something the runtime did ---------- */
  function EventLine(props) {
    return h('div', { className: cx('du-event', props.tone && 'du-event-' + props.tone) },
      h(Icon, { name: props.icon || 'info', size: 14 }),
      h('span', { className: 'du-event-t' }, rich(props.children, 'ev')),
      (props.actions || []).map(function (a, i) { return h('button', { key: i, type: 'button', className: 'du-event-a', onClick: a.onClick }, a.label); }));
  }

  /* ---------- PermissionPrompt: the run waits here until you decide ---------- */
  var PERM = {
    read: ['file', '读取文件', '读取这个文件？'], edit: ['pencil', '编辑文件', '修改这个文件？'], execute: ['terminal', '运行命令', '运行这条命令？'],
    network: ['globe', '访问网络', '访问这个地址？'], external: ['folder', '项目外的文件', '读取项目外的文件？'],
    destructive: ['alert', '高风险操作', '执行这个高风险操作？'], tool: ['plug', '调用工具', '调用这个工具？']
  };
  function PermissionPrompt(props) {
    var kinds = [].concat(props.kind || 'execute');
    var main = PERM[kinds[0]] || PERM.execute;
    var danger = kinds.indexOf('destructive') >= 0;
    if (props.decision) {
      var ok = props.decision !== 'denied';
      return h(EventLine, { icon: ok ? 'check' : 'x', tone: ok ? 'ok' : 'err' },
        h(React.Fragment, null, props.decision === 'always' ? '已总是允许 ' : ok ? '已允许 ' : '已拒绝 ', h('code', { className: 'du-code' }, props.target), props.rule ? ' · ' + props.rule : null));
    }
    return h('section', { className: cx('du-perm', danger && 'du-perm-danger'), 'aria-label': props.title || main[2] },
      h('div', { className: 'du-perm-h' },
        kinds.map(function (k) { var d = PERM[k] || PERM.execute; return h(Tag, { key: k, icon: d[0] }, d[1]); }),
        h('span', { className: 'du-perm-who' }, props.agent ? props.agent + ' 在等你确认' : '在等你确认')),
      h('div', { className: 'du-perm-b' },
        h('h3', { className: 'du-perm-t' }, props.title || main[2]),
        props.diff ? DiffBody(props.diff) : h('pre', { className: 'du-perm-cmd' }, props.target),
        props.reason ? h('p', { className: 'du-perm-r' }, rich(props.reason, 'pr')) : null,
        props.details && props.details.length ? h('div', { className: 'du-perm-d' }, props.details.map(function (d, i) { return h('span', { key: i }, d[0] + ' ', h('b', null, d[1])); })) : null,
        props.risk ? h('div', { className: 'du-perm-risk' }, h(Icon, { name: 'alert', size: 14 }), h('span', null, rich(props.risk, 'rk'))) : null),
      h('div', { className: 'du-perm-f' },
        h('span', { className: 'du-perm-k' }, danger ? '高风险操作不能用回车确认' : h(React.Fragment, null, h('kbd', { className: 'du-kbd' }, 'Enter'), ' 允许 · ', h('kbd', { className: 'du-kbd' }, 'Esc'), ' 拒绝')),
        h(Button, { variant: 'ghost', size: 'sm', onClick: props.onDeny }, '拒绝'),
        props.always ? h(Button, { size: 'sm', onClick: props.onAlways }, props.always) : null,
        h(Button, { variant: danger ? 'danger' : 'primary', size: 'sm', onClick: props.onAllow }, props.allowLabel || '允许')));
  }

  /* ---------- VerifyReport: what was checked, what failed, what was not checked ---------- */
  var VERDICT = { ok: '通过', err: '失败', unverified: '未验证', running: '验证中' };
  function CheckIcon(state) {
    if (state === 'running') return h('span', { className: 'du-vr-ic' }, h('span', { className: 'du-dot' }));
    return h('span', { className: cx('du-vr-ic', 'du-vr-' + state) }, h(Icon, { name: state === 'ok' ? 'check' : state === 'err' ? 'x' : 'circle-dashed', size: 16 }));
  }
  function CheckRow(props) {
    var c = props.c;
    var s = useState(!!c.open), open = s[0], setOpen = s[1];
    var more = !!(c.output || c.analysis);
    return h('div', { className: cx('du-vr-row', 'du-vr-row-' + c.state) },
      h('button', { type: 'button', className: 'du-vr-head', 'aria-expanded': more ? open : null, disabled: !more, onClick: function () { setOpen(!open); } },
        CheckIcon(c.state),
        h('span', { className: 'du-vr-l' }, c.label),
        h('span', { className: 'du-vr-d' }, c.detail || ''),
        h('span', { className: 'du-vr-v' }, VERDICT[c.state] || ''),
        h('span', { className: 'du-tool-chev' }, more ? h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 }) : null)),
      c.note ? h('div', { className: 'du-vr-note' }, rich(c.note, 'n')) : null,
      open && c.analysis ? h('div', { className: 'du-vr-note' }, rich(c.analysis, 'a')) : null,
      open && c.output ? h('div', { className: 'du-tool-body' }, h('div', { className: 'du-out' }, c.output)) : null);
  }
  function VerifyReport(props) {
    var all = (props.checks || []).concat(props.requirements || []);
    var n = { ok: 0, err: 0, unverified: 0, running: 0 };
    all.forEach(function (c) { n[c.state] = (n[c.state] || 0) + 1; });
    var sum = [];
    if (n.ok) sum.push(h(Status, { key: 'ok', state: 'ok' }, n.ok + ' 项通过'));
    if (n.err) sum.push(h(Status, { key: 'err', state: 'err' }, n.err + ' 项失败'));
    if (n.unverified) sum.push(h(Status, { key: 'un', state: 'unverified' }, n.unverified + ' 项未验证'));
    if (n.running) sum.push(h(Status, { key: 'run', state: 'running' }, n.running + ' 项验证中'));
    function section(title, list) {
      return list && list.length ? h('div', { className: 'du-vr-sec' }, h('div', { className: 'du-vr-sh' }, title), list.map(function (c, i) { return h(CheckRow, { key: i, c: c }); })) : null;
    }
    return h('section', { className: 'du-vr', 'aria-label': props.title || '验证' },
      h('div', { className: 'du-vr-h' },
        h('span', { className: 'du-vr-t' }, props.title || '验证'),
        h('span', { className: 'du-vr-sum' }, sum),
        props.onRerun ? h(Button, { variant: 'ghost', size: 'sm', icon: 'refresh', onClick: props.onRerun }, '重新验证') : null),
      section('检查', props.checks),
      section('需求', props.requirements),
      props.impact ? h('div', { className: 'du-vr-foot' }, h(Icon, { name: 'function', size: 14 }), h('span', null, rich(props.impact, 'im')),
        props.onImpact ? h('button', { type: 'button', className: 'du-event-a du-vr-link', onClick: props.onImpact }, '看调用图') : null) : null,
      props.verdict ? h('div', { className: 'du-vr-foot du-vr-verdict' }, h('span', null, rich(props.verdict, 'vd'))) : null);
  }

  /* ---------- PlanList: the agent's plan as a checklist ---------- */
  function PlanList(props) {
    var steps = props.steps || [];
    var done = steps.filter(function (p) { return p.state === 'done'; }).length;
    return h('div', { className: cx('du-plan', props.card && 'du-plan-card') },
      props.title === false ? null : h('div', { className: 'du-plan-h' }, h('span', null, props.title || '计划'), h('span', { className: 'du-plan-n' }, done + ' / ' + steps.length)),
      h('ol', { className: 'du-plan-l' }, steps.map(function (p, i) {
        var st = p.state || 'pending';
        var ic = st === 'done' ? h(Icon, { name: 'check', size: 14 }) : st === 'failed' ? h(Icon, { name: 'x', size: 14 })
          : st === 'running' ? h('span', { className: 'du-dot' }) : st === 'waiting' ? h('span', { className: 'du-ring-dot' }) : h('span', { className: 'du-plan-o' });
        return h('li', { key: i, className: cx('du-plan-i', 'du-plan-' + st) },
          h('span', { className: 'du-plan-ic' }, ic), h('span', { className: 'du-plan-x' }, rich(p.text, 'p' + i)), p.note ? h('span', { className: 'du-plan-note' }, p.note) : null);
      })));
  }

  /* ---------- RunBar: the run in one line above the composer, with pause ---------- */
  function RunBar(props) {
    var st = props.state || 'running';
    var s = useState(!!props.open), open = s[0], setOpen = s[1];
    var plan = props.plan || [], queue = props.queue || [];
    var done = plan.filter(function (p) { return p.state === 'done'; }).length;
    var lead = st === 'paused' ? h(Icon, { name: 'pause', size: 14 }) : h('span', { className: st === 'waiting' ? 'du-ring-dot' : 'du-dot' });
    var pre = st === 'waiting' ? '等你确认 · ' : st === 'paused' ? '已暂停 · 下一步：' : '';
    return h('div', { className: cx('du-runbar', 'du-runbar-' + st) },
      open && (plan.length || queue.length) ? h('div', { className: 'du-runbar-pop' },
        plan.length ? h(PlanList, { steps: plan }) : null,
        queue.length ? h('div', { className: 'du-runbar-q' },
          h('div', { className: 'du-plan-h' }, h('span', null, '排队'), h('span', { className: 'du-plan-n' }, queue.length)),
          queue.map(function (t, i) {
            return h('div', { key: i, className: 'du-runbar-qi' }, h('span', { className: 'du-nav-t' }, t), h(IconButton, { icon: 'x', label: '移出队列', size: 'sm', onClick: props.onDequeue ? function () { props.onDequeue(i); } : null }));
          })) : null) : null,
      h('div', { className: 'du-runbar-row' },
        h('button', { type: 'button', className: 'du-runbar-main', 'aria-expanded': open, onClick: function () { setOpen(!open); } },
          lead,
          h('span', { className: 'du-runbar-t' }, pre, rich(props.step || '', 'rb')),
          plan.length ? h('span', { className: 'du-runbar-m' }, done + ' / ' + plan.length + ' 步') : null,
          queue.length ? h('span', { className: 'du-runbar-m' }, '排队 ' + queue.length) : null,
          props.elapsed ? h('span', { className: 'du-runbar-m' }, props.elapsed) : null,
          h(Icon, { name: 'chevron-down', size: 14, className: cx('du-runbar-chev', !open && 'du-flip') })),
        st === 'paused'
          ? h(React.Fragment, null, h(Button, { variant: 'ghost', size: 'sm', onClick: props.onStop }, '结束'), h(Button, { size: 'sm', icon: 'play', onClick: props.onResume }, '继续'))
          : h(Button, { variant: 'ghost', size: 'sm', icon: 'pause', onClick: props.onPause }, '暂停')));
  }

  /* ---------- ContextBreakdown: what is in the context window right now ---------- */
  function ContextBreakdown(props) {
    var items = props.items || [];
    var used = props.used || items.reduce(function (sum, it) { return sum + it.tokens; }, 0);
    var ratio = used / (props.limit || 1);
    var s = useState(props.openLabel || null), open = s[0], setOpen = s[1];
    return h('div', { className: 'du-ctx' },
      h('div', { className: 'du-stat' },
        h('div', { className: 'du-stat-r' }, h('span', { className: 'du-stat-l' }, '上下文'), h('span', { className: 'du-stat-v' }, '≈ ' + compact(used) + ' / ' + compact(props.limit || 0))),
        h('div', { className: cx('du-bar', ratio >= 0.8 && 'du-bar-hot'), role: 'img', 'aria-label': '上下文已用 ' + Math.round(ratio * 100) + '%' }, h('i', { style: { width: Math.min(1, ratio) * 100 + '%' } })),
        props.hint ? h('div', { className: 'du-stat-hint' }, props.hint) : null),
      h('div', { className: 'du-ctx-l' }, items.map(function (it) {
        var kids = !!(it.children && it.children.length), on = open === it.label;
        return h(React.Fragment, { key: it.label },
          h('button', { type: 'button', className: 'du-ctx-row', 'aria-expanded': kids ? on : null, disabled: !kids, onClick: function () { setOpen(on ? null : it.label); } },
            h('span', { className: 'du-ctx-chev' }, kids ? h(Icon, { name: on ? 'chevron-down' : 'chevron-right', size: 12 }) : null),
            h('span', { className: 'du-ctx-n' }, it.label, it.meta ? h('span', { className: 'du-ctx-m' }, ' · ' + it.meta) : null),
            h('span', { className: 'du-ctx-bar' }, h('i', { style: { width: Math.max(it.tokens / used * 100, 1) + '%' } })),
            h('span', { className: 'du-ctx-v' }, compact(it.tokens))),
          on ? it.children.map(function (c) {
            return h('div', { key: c.label, className: 'du-ctx-sub' },
              h('span', { className: 'du-ctx-p', title: c.label }, c.label), c.via ? h(Tag, null, c.via) : h('span'),
              h('span', { className: 'du-ctx-v' }, compact(c.tokens)),
              c.pinned ? h('span') : h(IconButton, { icon: 'x', label: '移出上下文', size: 'sm', className: 'du-ctx-x' }));
          }) : null);
      })),
      h('div', { className: 'du-ctx-f' }, h(Button, { size: 'sm', icon: 'stack', onClick: props.onCompact }, '现在压缩'), props.footnote ? h('span', { className: 'du-stat-hint' }, props.footnote) : null));
  }

  /* ---------- ModelPicker: models by provider, plus reasoning effort ---------- */
  function ModelPicker(props) {
    var s = useState(props.value), cur = s[0], setCur = s[1];
    return h('div', { className: 'du-pop du-mp', role: 'dialog', 'aria-label': '选择模型' },
      h('div', { className: 'du-pop-search' }, h(SearchField, { placeholder: '搜索模型' })),
      h('div', { className: 'du-pop-b', role: 'listbox', 'aria-label': '模型' }, (props.groups || []).map(function (g) {
        return h('div', { key: g.label },
          h('div', { className: 'du-nav-h' }, g.label),
          g.models.map(function (m) {
            var on = m.id === cur;
            return h('button', { key: m.id, type: 'button', role: 'option', 'aria-selected': on, disabled: m.disabled, className: cx('du-mp-row', on && 'du-mp-on'),
                onClick: function () { setCur(m.id); if (props.onSelect) props.onSelect(m); } },
              h('span', { className: 'du-mp-n' }, m.name || m.id), m.meta ? h('span', { className: 'du-mp-m' }, m.meta) : null,
              h('span', { className: 'du-mp-ck' }, on ? h(Icon, { name: 'check', size: 14 }) : null));
          }));
      })),
      props.efforts ? h('div', { className: 'du-pop-sec' }, h('span', { className: 'du-pop-l' }, '推理强度'), h(Segmented, { label: '推理强度', value: props.effort, options: props.efforts, onChange: props.onEffort })) : null,
      h('button', { type: 'button', className: 'du-pop-link', onClick: props.onManage }, h(Icon, { name: 'key', size: 14 }), h('span', null, '管理模型与密钥'), h(Icon, { name: 'chevron-right', size: 14 })));
  }

  /* ---------- TerminalPanel: shell sessions, durio's and yours, plus background processes ---------- */
  function termLine(l, i) {
    if (l.t === 'cmd') return h('div', { key: i, className: 'du-term-cmd' }, h('span', { className: 'du-term-ps' }, '$'), l.s);
    return h('div', { key: i, className: l.t ? 'du-term-' + l.t : null }, l.s);
  }
  function TerminalPanel(props) {
    var sessions = props.sessions || [];
    var s = useState(props.active || (sessions[0] && sessions[0].id)), active = s[0], setActive = s[1];
    var cur = sessions.filter(function (x) { return x.id === active; })[0] || {};
    return h('section', { className: 'du-term', 'aria-label': '终端' },
      h('div', { className: 'du-term-list' },
        h('div', { className: 'du-term-lh' }, h('span', null, '终端'), h(IconButton, { icon: 'plus', label: '新终端', size: 'sm', onClick: props.onNew })),
        sessions.map(function (x) {
          var on = x.id === active;
          var meta = x.port ? ':' + x.port : x.exit != null ? 'exit ' + x.exit : '';
          return h('button', { key: x.id, type: 'button', 'aria-current': on ? 'true' : null, title: x.cmd || x.title, className: cx('du-term-s', on && 'du-term-s-on'), onClick: function () { setActive(x.id); } },
            h('span', { className: 'du-dot-slot' }, Dot(x.state)),
            h('span', { className: 'du-nav-t' }, x.title),
            x.by === 'durio' ? h(Tag, null, 'durio') : null,
            meta ? h('span', { className: cx('du-term-sm', x.state === 'failed' && 'du-fail') }, meta) : null);
        })),
      h('div', { className: 'du-term-main' },
        h('div', { className: 'du-term-h' },
          h('span', { className: 'du-term-c', title: cur.cmd }, cur.cmd || cur.title),
          (cur.info || []).map(function (t, i) { return h('span', { key: i, className: 'du-term-i' }, t); }),
          h('span', { className: 'du-composer-sp' }),
          cur.state === 'running' ? h(Button, { variant: 'ghost', size: 'sm', icon: 'refresh', onClick: props.onRestart }, '重启') : null,
          cur.state === 'running' ? h(Button, { variant: 'ghost', size: 'sm', icon: 'stop', onClick: props.onStop }, '停止') : null,
          h(IconButton, { icon: 'trash', label: '清空输出', size: 'sm', onClick: props.onClear }),
          h(IconButton, { icon: 'chevron-down', label: '收起终端', size: 'sm', onClick: props.onClose })),
        h('div', { className: 'du-term-out', role: 'log', 'aria-label': cur.title }, (cur.lines || []).map(termLine),
          cur.by === 'durio'
            ? h('div', { className: 'du-term-note' }, 'durio 在用这个终端；要自己输入命令，开一个新终端')
            : h('div', { className: 'du-term-cmd' }, h('span', { className: 'du-term-ps' }, '$'), h('span', { className: 'du-caret' })))));
  }

  /* ---------- FileTree: the project's files, with git status and durio's edits ---------- */
  var GIT = { M: ['已修改', 'mod'], A: ['新文件', 'add'], U: ['未跟踪', 'add'], D: ['已删除', 'del'], R: ['已重命名', 'mod'], C: ['有冲突', 'del'] };
  function FileTree(props) {
    var initial = {};
    (function mark(ns, base) { (ns || []).forEach(function (n) { var p = base + n.name; if (n.open) initial[p] = true; mark(n.children, p + '/'); }); })(props.nodes, '');
    var s = useState(initial), open = s[0], setOpen = s[1];
    var rows = [];
    (function walk(ns, depth, base) {
      (ns || []).forEach(function (n) {
        var path = base + n.name, dir = !!n.children, isOpen = !!open[path], on = path === props.activePath, g = n.git && GIT[n.git];
        rows.push(h('div', { key: path, className: cx('du-tree-row', on && 'du-nav-row-on', n.ignored && 'du-ft-ign'), style: { paddingLeft: 4 + depth * 14 } },
          dir ? h('button', { type: 'button', className: 'du-tree-tog', 'aria-label': isOpen ? '收起' : '展开', 'aria-expanded': isOpen,
              onClick: function () { var o = Object.assign({}, open); o[path] = !isOpen; setOpen(o); } }, h(Icon, { name: isOpen ? 'chevron-down' : 'chevron-right', size: 14 }))
            : h('span', { className: 'du-tree-sp' }),
          h('button', { type: 'button', className: 'du-tree-main', 'aria-current': on ? 'true' : null, title: n.note ? path + ' · ' + n.note : path, onClick: props.onOpen && !dir ? function () { props.onOpen(path); } : null },
            h(Icon, { name: dir ? 'folder' : 'file' }),
            h('span', { className: cx('du-nav-t', n.git === 'D' && 'du-ft-gone') }, n.name),
            n.busy ? h('span', { className: 'du-dot', role: 'img', 'aria-label': 'durio 正在编辑' }) : null,
            n.note ? h('span', { className: 'du-ft-note', role: 'img', 'aria-label': n.note }, h(Icon, { name: 'alert', size: 12 })) : null,
            g ? h('span', { className: 'du-ft-git du-ft-' + g[1], title: g[0] }, n.git) : null)));
        if (dir && isOpen) walk(n.children, depth + 1, path + '/');
      });
    })(props.nodes, 0, '');
    return h('nav', { className: 'du-tree du-ft', 'aria-label': props.label || '文件' }, rows);
  }

  /* ---------- CodeEditor: tabs, highlighted code, durio's pending edits, problems, completion ---------- */
  var SYN_KW = /^(?:const|let|var|function|return|if|else|import|from|export|default|type|interface|extends|implements|new|await|async|true|false|null|undefined|class|for|while|of|in|try|catch|throw|typeof|as|void)$/;
  var SYN_RE = /(\/\/.*$)|('(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*"|`(?:[^`\\]|\\.)*`)|(\b\d[\d_.]*\b)|([A-Za-z_$][\w$]*)/g;
  function syntax(src, key) {
    var out = [], last = 0, m, k = 0, re = new RegExp(SYN_RE.source, 'g');
    src = String(src == null ? '' : src);
    while ((m = re.exec(src))) {
      if (m.index > last) out.push(src.slice(last, m.index));
      var cls = m[1] ? 'c' : m[2] ? 's' : m[3] ? 'n' : SYN_KW.test(m[4]) ? 'k' : src.charAt(re.lastIndex) === '(' ? 'f' : /^[A-Z]/.test(m[4]) ? 't' : null;
      out.push(cls ? h('span', { key: key + '-' + k++, className: 'du-syn-' + cls }, m[0]) : m[0]);
      last = re.lastIndex;
    }
    if (last < src.length) out.push(src.slice(last));
    return out;
  }
  var CMPL_ICON = { function: 'function', var: 'braces', type: 'stack', file: 'file' };
  function codeLine(l, i) {
    var t = l.t || 'ctx', code = l.s || '', at = l.diag ? code.indexOf(l.diag.text) : -1, body;
    if (at >= 0) body = syntax(code.slice(0, at), i + 'a').concat([h('span', { key: 'sq', className: 'du-squig', title: l.diag.msg }, syntax(l.diag.text, i + 'b'))], syntax(code.slice(at + l.diag.text.length), i + 'c'));
    else body = syntax(code, String(i));
    var cm = l.complete;
    return h('div', { key: i, className: cx('du-ed-line', t !== 'ctx' && 'du-line-' + t, l.current && 'du-ed-cur') },
      h('span', { className: 'du-ed-n' }, t === 'del' ? '' : l.n),
      h('span', { className: 'du-ed-p' }, t === 'add' ? '+' : t === 'del' ? '−' : ''),
      h('span', { className: 'du-ed-c' }, body,
        l.caret ? h('span', { className: 'du-caret' }) : null,
        l.diag ? h('span', { className: 'du-ed-hint' }, l.diag.msg) : null,
        cm ? h('div', { className: 'du-cmpl', role: 'listbox', 'aria-label': '补全', style: { left: cm.col + 'ch' } }, cm.items.map(function (c, j) {
          var mt = cm.match || '';
          return h('div', { key: j, role: 'option', 'aria-selected': !!c.on, className: cx('du-cmpl-i', c.on && 'du-cmpl-on') },
            h(Icon, { name: CMPL_ICON[c.kind] || 'braces', size: 14 }),
            h('span', null, h('b', null, c.label.slice(0, mt.length)), c.label.slice(mt.length)),
            c.detail ? h('span', { className: 'du-cmpl-d' }, c.detail) : null);
        })) : null));
  }
  function CodeEditor(props) {
    var tabs = props.tabs || [];
    var path = props.path || (tabs[0] && tabs[0].path) || '';
    var parts = path.split('/');
    return h('section', { className: 'du-ed', 'aria-label': '编辑器' },
      h('div', { className: 'du-ed-tabs', role: 'tablist', 'aria-label': '打开的文件' }, tabs.map(function (t) {
        var on = t.path === path, name = t.path.slice(t.path.lastIndexOf('/') + 1);
        return h('div', { key: t.path, role: 'tab', 'aria-selected': on, title: t.path, className: cx('du-ed-tab', on && 'du-ed-tab-on') },
          h(Icon, { name: 'file', size: 14 }), h('span', null, name),
          t.modified ? h('span', { className: 'du-ed-mod', role: 'img', 'aria-label': '未保存' }) : null,
          h('button', { type: 'button', className: 'du-ed-x', 'aria-label': '关闭 ' + name }, h(Icon, { name: 'x', size: 12 })));
      })),
      h('div', { className: 'du-ed-bar' },
        h('span', { className: 'du-ed-crumb' }, parts.map(function (p, i) {
          return h(React.Fragment, { key: i }, i ? h(Icon, { name: 'chevron-right', size: 12 }) : null, h('span', { className: i === parts.length - 1 ? 'du-ed-crumb-on' : null }, p));
        })),
        props.pending ? h('span', { className: 'du-ed-pend' }, props.pending) : null,
        props.pending ? h(Button, { variant: 'ghost', size: 'sm', onClick: props.onRejectAll }, '全部拒绝') : null,
        props.pending ? h(Button, { size: 'sm', icon: 'check', onClick: props.onAcceptAll }, '全部接受') : null,
        h(IconButton, { icon: 'external', label: '在外部编辑器中打开', size: 'sm', onClick: props.onExternal })),
      props.notice || null,
      h('div', { className: 'du-ed-code' }, (props.lines || []).map(function (l, i) {
        if (l.hunk) return h('div', { key: i, className: 'du-ed-hunk' }, h(Icon, { name: 'sparkle', size: 12 }), h('span', { className: 'du-ed-hunk-t' }, rich(l.hunk, 'h' + i)),
          h(Button, { variant: 'ghost', size: 'sm', onClick: l.onReject }, '拒绝'), h(Button, { size: 'sm', onClick: l.onAccept }, '接受'));
        if (l.fold != null) return foldRow(l.fold, i);
        return codeLine(l, i);
      })),
      props.status ? h('div', { className: 'du-ed-status' }, props.status.map(function (t, i) { return h('span', { key: i }, t); })) : null);
  }

  /* ---------- DiffView: whole files, unified or side by side ---------- */
  function foldRow(n, key) { return h('div', { key: key, className: 'du-ed-fold' }, h(Icon, { name: 'chevron-right', size: 12 }), n + ' 行没有改动'); }
  function pairRows(lines) {
    var rows = [], i = 0;
    while (i < lines.length) {
      var l = lines[i];
      if (l.fold != null) { rows.push({ fold: l.fold }); i++; continue; }
      if (!l.t || l.t === 'ctx') { rows.push({ a: l, b: l }); i++; continue; }
      var dels = [], adds = [];
      while (i < lines.length && lines[i].t === 'del') dels.push(lines[i++]);
      while (i < lines.length && lines[i].t === 'add') adds.push(lines[i++]);
      for (var k = 0; k < Math.max(dels.length, adds.length); k++) rows.push({ a: dels[k] || null, b: adds[k] || null });
    }
    return rows;
  }
  function diffCell(l, side, key) {
    if (!l) return h('div', { key: key, className: 'du-dv-cell du-dv-empty' });
    var t = l.t || 'ctx';
    return h('div', { key: key, className: cx('du-dv-cell', t !== 'ctx' && 'du-line-' + t) },
      h('span', { className: 'du-ed-n' }, side === 'a' ? l.a : l.b), h('span', { className: 'du-ed-p' }, t === 'add' ? '+' : t === 'del' ? '−' : ''), h('span', { className: 'du-ed-c' }, syntax(l.s, key)));
  }
  function DiffView(props) {
    var s = useState(props.mode || 'unified'), mode = s[0], setMode = s[1];
    return h('section', { className: 'du-dv', 'aria-label': props.title || '改动' },
      h('div', { className: 'du-dv-h' },
        h('div', { className: 'du-dv-ht' }, h('div', { className: 'du-dv-t' }, props.title || '改动'), props.sub ? h('div', { className: 'du-dv-sub' }, props.sub) : null),
        h(Segmented, { label: '显示方式', value: mode, onChange: setMode, options: [{ value: 'unified', label: '统一' }, { value: 'split', label: '并排' }] })),
      (props.files || []).map(function (f) {
        var cut = f.path.lastIndexOf('/');
        return h('div', { key: f.path, className: 'du-dv-file' },
          h('div', { className: 'du-dv-fh' },
            h(Icon, { name: f.state === 'new' ? 'file' : 'pencil' }),
            h('span', { className: 'du-change-p' }, cut > 0 ? h('span', { className: 'du-change-dir' }, f.path.slice(0, cut + 1)) : null, h('span', { className: 'du-change-name' }, f.path.slice(cut + 1))),
            h('span', { className: 'du-change-n' }, h('span', { className: 'du-add' }, '+' + (f.added || 0)), ' ', h('span', { className: 'du-del' }, '−' + (f.removed || 0))),
            h(Button, { variant: 'ghost', size: 'sm', icon: 'undo', onClick: f.onUndo }, '撤销')),
          (f.hunks || []).map(function (hk, j) {
            return h('div', { key: j, className: 'du-dv-hunk' },
              hk.header ? h('div', { className: 'du-dv-hh' }, hk.header) : null,
              mode === 'split'
                ? pairRows(hk.lines).map(function (r, k) { return r.fold != null ? foldRow(r.fold, k) : h('div', { key: k, className: 'du-dv-split' }, diffCell(r.a, 'a', j + 'a' + k), diffCell(r.b, 'b', j + 'b' + k)); })
                : hk.lines.map(function (l, k) {
                    if (l.fold != null) return foldRow(l.fold, k);
                    var t = l.t || 'ctx';
                    return h('div', { key: k, className: cx('du-dv-uni', t !== 'ctx' && 'du-line-' + t) },
                      h('span', { className: 'du-ed-n' }, l.a), h('span', { className: 'du-ed-n' }, l.b),
                      h('span', { className: 'du-ed-p' }, t === 'add' ? '+' : t === 'del' ? '−' : ''), h('span', { className: 'du-ed-c' }, syntax(l.s, j + 'u' + k)));
                  }));
          }));
      }));
  }

  /* ---------- ConflictView: one conflict, both sides, and durio's suggestion ---------- */
  function ConflictView(props) {
    function side(letter, x) {
      return h('div', { className: 'du-cf-side' },
        h('div', { className: 'du-cf-sh' }, h('span', { className: 'du-ab' }, letter), h('span', null, x.label), x.sub ? h('span', { className: 'du-cf-sub' }, x.sub) : null),
        h('pre', { className: 'du-cf-code' }, (x.lines || []).map(function (l, i) { return h('div', { key: i }, syntax(l, letter + i)); })));
    }
    var sug = props.suggestion;
    return h('section', { className: 'du-cf', 'aria-label': '解决冲突' },
      h('div', { className: 'du-cf-h' }, h(Icon, { name: 'merge' }), h('span', { className: 'du-cf-t' }, props.path), props.count ? h('span', { className: 'du-cf-n' }, props.count) : h('span', { className: 'du-cf-n' }),
        h(Button, { variant: 'ghost', size: 'sm', onClick: props.onPrev }, '上一个'), h(Button, { variant: 'ghost', size: 'sm', onClick: props.onNext }, '下一个')),
      h('div', { className: 'du-cf-sides' }, side('A', props.ours || {}), side('B', props.theirs || {})),
      sug ? h('div', { className: 'du-cf-sug' },
        h('div', { className: 'du-cf-sh' }, h(Icon, { name: 'sparkle', size: 14 }), h('span', null, 'durio 的合并建议')),
        h('pre', { className: 'du-cf-code' }, (sug.lines || []).map(function (l, i) { return h('div', { key: i }, syntax(l, 's' + i)); })),
        sug.note ? h('p', { className: 'du-cf-note' }, rich(sug.note, 'sn')) : null) : null,
      h('div', { className: 'du-cf-f' },
        h(Button, { size: 'sm', onClick: props.onOurs }, '采用 A'), h(Button, { size: 'sm', onClick: props.onTheirs }, '采用 B'), h(Button, { variant: 'ghost', size: 'sm', onClick: props.onBoth }, '两边都保留'),
        h('span', { className: 'du-composer-sp' }),
        sug ? h(Button, { size: 'sm', icon: 'check', onClick: props.onSuggestion }, '采用建议') : null));
  }

  /* ---------- CheckpointList: where this session can go back to ---------- */
  function CheckpointList(props) {
    return h('ol', { className: 'du-cp', 'aria-label': '检查点' }, (props.items || []).map(function (it, i) {
      var kind = it.kind || 'checkpoint';
      return h('li', { key: i, className: cx('du-cp-i', 'du-cp-' + kind, it.on && 'du-cp-on') },
        h('span', { className: 'du-cp-mk' }, kind === 'commit' ? h(Icon, { name: 'commit', size: 14 }) : h('i')),
        h('div', { className: 'du-cp-t' }, h('div', { className: 'du-cp-l', title: it.label }, it.label), it.meta ? h('div', { className: 'du-cp-m' }, it.meta) : null),
        kind === 'current' ? null : h('div', { className: 'du-cp-a' },
          h(Button, { variant: 'ghost', size: 'sm', onClick: props.onCompare ? function () { props.onCompare(it); } : null }, '对比'),
          kind === 'commit' ? null : h(Button, { variant: 'ghost', size: 'sm', icon: 'undo', onClick: props.onRestore ? function () { props.onRestore(it); } : null }, '回到这里')));
    }));
  }

  /* ---------- CommitBox: branch, message, commit ---------- */
  function CommitBox(props) {
    return h('div', { className: 'du-commit' },
      h('div', { className: 'du-commit-h' },
        h(SelectChip, { icon: 'branch', label: props.branch, onClick: props.onBranch }),
        props.ahead || props.behind ? h('span', { className: 'du-commit-ab', title: '领先 ' + (props.ahead || 0) + ' 个提交，落后 ' + (props.behind || 0) + ' 个' }, '↑' + (props.ahead || 0) + ' ↓' + (props.behind || 0)) : null,
        h('span', { className: 'du-composer-sp' }),
        props.onSync ? h(IconButton, { icon: 'refresh', label: '与远程同步', size: 'sm', onClick: props.onSync }) : null),
      h('textarea', { className: 'du-commit-msg', rows: props.rows || 4, defaultValue: props.message, placeholder: '提交信息', 'aria-label': '提交信息' }),
      props.generated ? h('div', { className: 'du-commit-gen' }, h(Icon, { name: 'sparkle', size: 14 }), h('span', null, props.generated), h('button', { type: 'button', className: 'du-event-a', onClick: props.onRegenerate }, '重新生成')) : null,
      h('div', { className: 'du-commit-f' },
        h(Button, { size: 'sm', icon: 'commit', onClick: props.onCommit }, props.commitLabel || '提交'),
        props.onPush ? h(Button, { variant: 'ghost', size: 'sm', onClick: props.onPush }, '提交并推送') : null));
  }

  /* ---------- BranchPicker: switch, create, or give a branch its own worktree ---------- */
  function BranchPicker(props) {
    return h('div', { className: 'du-pop du-bp', role: 'dialog', 'aria-label': '切换分支' },
      h('div', { className: 'du-pop-search' }, h(SearchField, { placeholder: '搜索或新建分支' })),
      h('div', { className: 'du-pop-b', role: 'listbox', 'aria-label': '分支' }, (props.branches || []).map(function (b) {
        return h('button', { key: b.name, type: 'button', role: 'option', 'aria-selected': !!b.current, className: cx('du-mp-row', b.current && 'du-mp-on') },
          h(Icon, { name: 'branch', size: 14 }), h('span', { className: 'du-mp-n' }, b.name),
          b.worktree ? h(Tag, null, b.worktree) : null,
          b.meta ? h('span', { className: 'du-mp-m' }, b.meta) : null,
          h('span', { className: 'du-mp-ck' }, b.current ? h(Icon, { name: 'check', size: 14 }) : null));
      })),
      h('button', { type: 'button', className: 'du-pop-link', onClick: props.onCreate }, h(Icon, { name: 'plus', size: 14 }), h('span', null, '从当前分支新建…')),
      h('button', { type: 'button', className: 'du-pop-link', onClick: props.onWorktree }, h(Icon, { name: 'folder', size: 14 }), h('span', null, '在新 worktree 里开一个会话…')));
  }

  /* ---------- QuickOpen: one box for files, symbols, commands and projects ---------- */
  function QuickOpen(props) {
    return h('div', { className: 'du-qo', role: 'dialog', 'aria-label': props.label || '快速打开' },
      h('div', { className: 'du-qo-in' }, h(Icon, { name: 'search' }),
        props.prefix ? h('span', { className: 'du-qo-pre' }, props.prefix) : null,
        h('input', { type: 'text', defaultValue: props.query, placeholder: props.placeholder || '搜索文件、符号、命令和项目', 'aria-label': '搜索' })),
      h('div', { className: 'du-qo-b', role: 'listbox' }, (props.groups || []).map(function (g) {
        return h('div', { key: g.label },
          h('div', { className: 'du-nav-h' }, g.label),
          g.items.map(function (it, i) {
            return h('div', { key: i, role: 'option', 'aria-selected': !!it.selected, className: cx('du-qo-row', it.selected && 'du-qo-on') },
              h(Icon, { name: it.icon || 'file' }),
              h('span', { className: cx('du-qo-l', it.mono && 'du-qo-mono') }, h(Highlight, { text: it.label, query: props.match })),
              it.detail ? h('span', { className: 'du-qo-d' }, it.detail) : h('span', { className: 'du-qo-d' }),
              it.meta ? h('span', { className: 'du-qo-m' }, it.meta) : null);
          }));
      })),
      h('div', { className: 'du-qo-f' }, (props.hints || [['↑↓', '选择'], ['Enter', '打开'], ['@', '符号'], ['>', '命令'], ['#', '项目']]).map(function (k, i) {
        return h('span', { key: i }, h('kbd', { className: 'du-kbd' }, k[0]), ' ' + k[1]);
      })));
  }

  /* ---------- SearchResults: matches grouped by file; also references and problems ---------- */
  function SearchResults(props) {
    var groups = props.groups || [];
    var initial = {};
    groups.forEach(function (g) { initial[g.path] = g.open !== false; });
    var s = useState(initial), open = s[0], setOpen = s[1];
    function text(it) {
      if (props.replace == null || !props.query) return h(Highlight, { text: it.text, query: it.match || props.query });
      var out = [];
      String(it.text).split(props.query).forEach(function (p, i) {
        if (i) out.push(h('del', { key: 'd' + i }, props.query), h('ins', { key: 'i' + i }, props.replace));
        out.push(p);
      });
      return out;
    }
    return h('div', { className: 'du-sres' },
      props.summary ? h('div', { className: 'du-sum' }, h('b', null, props.summary)) : null,
      groups.map(function (g) {
        var cut = g.path.lastIndexOf('/'), isOpen = !!open[g.path];
        return h('div', { key: g.path },
          h('button', { type: 'button', className: 'du-change du-sres-f', 'aria-expanded': isOpen, title: g.path, onClick: function () { var o = Object.assign({}, open); o[g.path] = !isOpen; setOpen(o); } },
            h(Icon, { name: isOpen ? 'chevron-down' : 'chevron-right', size: 14 }),
            h('span', { className: 'du-change-p' }, h('span', { className: 'du-change-name' }, g.path.slice(cut + 1)), cut > 0 ? h('span', { className: 'du-change-dir' }, '  ' + g.path.slice(0, cut)) : null),
            h('span', { className: 'du-sres-n' }, g.items.length)),
          isOpen ? g.items.map(function (it, i) {
            return h('button', { key: i, type: 'button', className: 'du-sres-i', onClick: props.onOpen ? function () { props.onOpen(g, it); } : null },
              it.icon ? h('span', { className: cx('du-sres-ic', it.tone && 'du-sres-' + it.tone) }, h(Icon, { name: it.icon, size: 14 })) : null,
              h('span', { className: cx('du-sres-t', !it.icon && 'du-sres-code') }, text(it)),
              h('span', { className: 'du-sres-ln' }, it.line));
          }) : null);
      }));
  }

  /* ---------- ResourceList: providers, skills, MCP servers, tools, rules, roles ---------- */
  function ResourceRow(props) {
    var it = props.it;
    var s = useState(!!it.open), open = s[0], setOpen = s[1];
    var kids = !!it.children;
    var title = h('span', { className: it.mono ? 'du-res-mono' : null }, it.title);
    return h('div', { className: cx('du-res', it.off && 'du-res-off') },
      h('div', { className: 'du-res-r' },
        it.icon != null ? h('span', { className: 'du-res-ic' }, typeof it.icon === 'string' ? h(Icon, { name: it.icon, size: 18 }) : it.icon) : null,
        h('div', { className: 'du-res-text' },
          h('div', { className: 'du-res-t' },
            kids ? h('button', { type: 'button', className: 'du-res-tog', 'aria-expanded': open, onClick: function () { setOpen(!open); } }, title, h(Icon, { name: open ? 'chevron-down' : 'chevron-right', size: 14 })) : title,
            (it.tags || []).map(function (t, i) { return typeof t === 'string' ? h(Tag, { key: i }, t) : h(Tag, Object.assign({ key: i }, t)); })),
          it.description ? h('div', { className: 'du-res-d' }, rich(it.description, 'd')) : null,
          it.meta ? h('div', { className: 'du-res-m' }, it.meta) : null,
          it.error ? h('div', { className: 'du-res-err' }, h(Icon, { name: 'x', size: 14 }), h('span', null, rich(it.error, 'e'))) : null),
        it.control ? h('div', { className: 'du-srow-c' }, it.control) : null),
      kids && open ? h('div', { className: 'du-res-kids' }, it.children) : null);
  }
  function ResourceList(props) {
    var items = props.items || [];
    return h('div', { className: cx('du-reslist', props.dense && 'du-reslist-dense') },
      items.length ? items.map(function (it, i) { return h(ResourceRow, { key: it.id || i, it: it }); }) : h('div', { className: 'du-empty' }, props.empty || '还没有添加'),
      props.footer ? h('div', { className: 'du-res-foot' }, props.footer) : null);
  }

  /* ---------- TaskList: every task across projects — waiting, running, queued, done ---------- */
  var TASK_GROUPS = [['attention', '等你处理'], ['running', '运行中'], ['paused', '已暂停'], ['queued', '排队中'], ['process', '后台进程'], ['done', '最近完成']];
  function TaskIcon(st) {
    if (st === 'running') return h('span', { className: 'du-dot', role: 'img', 'aria-label': '运行中' });
    if (st === 'waiting') return h('span', { className: 'du-ring-dot', role: 'img', 'aria-label': '等你确认' });
    if (st === 'failed') return h('span', { className: 'du-fail' }, h(Icon, { name: 'x', size: 14 }));
    if (st === 'done') return h('span', { className: 'du-ok-ic' }, h(Icon, { name: 'check', size: 14 }));
    return h(Icon, { name: st === 'paused' ? 'pause' : st === 'queued' ? 'clock' : 'terminal', size: 14 });
  }
  function TaskList(props) {
    var tasks = props.tasks || [];
    function on(fn, t) { return fn ? function () { fn(t); } : null; }
    function actions(t) {
      if (t.state === 'running') return [h(IconButton, { key: 'p', icon: 'pause', label: '暂停', size: 'sm', onClick: on(props.onPause, t) }), h(IconButton, { key: 's', icon: 'stop', label: '停止', size: 'sm', onClick: on(props.onStop, t) })];
      if (t.state === 'paused') return [h(Button, { key: 'r', size: 'sm', icon: 'play', onClick: on(props.onResume, t) }, '继续')];
      if (t.state === 'waiting') return [h(Button, { key: 'w', size: 'sm', onClick: on(props.onOpen, t) }, '去确认')];
      if (t.state === 'failed') return [h(Button, { key: 'f', size: 'sm', onClick: on(props.onOpen, t) }, '查看')];
      if (t.state === 'queued') return [h(IconButton, { key: 'x', icon: 'x', label: '移出队列', size: 'sm', onClick: on(props.onStop, t) })];
      if (t.state === 'process') return [h(IconButton, { key: 'r', icon: 'refresh', label: '重启', size: 'sm', onClick: on(props.onRestart, t) }), h(IconButton, { key: 's', icon: 'stop', label: '停止', size: 'sm', onClick: on(props.onStop, t) })];
      return [];
    }
    function row(t) {
      var p = t.progress;
      return h('div', { key: t.id, className: cx('du-task', 'du-task-' + t.state) },
        h('span', { className: 'du-task-ic' }, TaskIcon(t.state)),
        h('div', { className: 'du-task-main' },
          h('button', { type: 'button', className: 'du-task-t', title: t.title, onClick: on(props.onOpen, t) }, t.title),
          h('div', { className: 'du-task-m' }, t.project ? h('span', { className: 'du-task-proj' }, t.project) : null, t.project && t.step ? ' · ' : null, t.step ? rich(t.step, t.id) : null),
          p ? h('div', { className: 'du-task-p' }, h('div', { className: 'du-bar', role: 'img', 'aria-label': '第 ' + p[0] + ' 步，共 ' + p[1] + ' 步' }, h('i', { style: { width: p[0] / p[1] * 100 + '%' } })), h('span', null, p[0] + ' / ' + p[1] + ' 步')) : null),
        h('div', { className: 'du-task-s' }, (t.stats || []).map(function (x, i) { return h('span', { key: i }, x); })),
        h('div', { className: 'du-task-a' }, actions(t)));
    }
    return h('div', { className: 'du-tasks' }, TASK_GROUPS.map(function (g) {
      var list = tasks.filter(function (t) { return (t.state === 'waiting' || t.state === 'failed' ? 'attention' : t.state) === g[0]; });
      if (!list.length) return null;
      return h('section', { key: g[0], className: 'du-tasks-g', 'aria-label': g[1] },
        h('div', { className: 'du-tasks-h' }, g[1], h('span', null, list.length)),
        h('div', { className: 'du-tasks-card' }, list.map(row)));
    }));
  }

  /* ---------- MemoryList: what durio remembers, one record per row ---------- */
  var MEM_TYPE = { fact: '项目事实', decision: '决策', preference: '偏好', history: '任务经验' };
  var MEM_STATUS = { pending: ['待确认', 'brand', null], stale: ['可能过期', 'outline', 'clock'], conflict: ['有冲突', 'outline', 'alert'] };
  function MemoryList(props) {
    return h('div', { className: 'du-mem', role: 'listbox', 'aria-label': '记忆' }, (props.items || []).map(function (m) {
      var on = m.id === props.selectedId, st = MEM_STATUS[m.status];
      var meta = [m.source ? '来自「' + m.source + '」' : null, m.updated, m.uses != null ? (m.uses ? '用过 ' + m.uses + ' 次' : '还没用过') : null].filter(Boolean).join(' · ');
      return h('div', { key: m.id, role: 'option', 'aria-selected': on, tabIndex: 0, className: cx('du-mem-i', on && 'du-mem-on', m.status === 'stale' && 'du-mem-stale'), onClick: props.onSelect ? function () { props.onSelect(m); } : null },
        h('div', { className: 'du-mem-top' },
          h(Tag, null, MEM_TYPE[m.type] || m.type),
          m.scope === 'global' ? h(Tag, { tone: 'outline' }, '全局') : null,
          st ? h(Tag, { tone: st[1], icon: st[2] }, st[0]) : null),
        h('div', { className: 'du-mem-x' }, h(Highlight, { text: m.text, query: props.query })),
        meta ? h('div', { className: 'du-mem-m' }, meta) : null);
    }));
  }

  /* ---------- MemoryDetail: one memory, edited in place ---------- */
  function MemoryDetail(props) {
    var m = props.memory || {};
    return h('aside', { className: 'du-rd du-memd', 'aria-label': '记忆详情' },
      h('div', { className: 'du-rd-h' },
        h('div', { className: 'du-rd-ht' }, h('div', { className: 'du-rd-t' }, MEM_TYPE[m.type] || '记忆'), h('div', { className: 'du-rd-sub' }, props.saved || '改动会自动保存')),
        h(IconButton, { icon: 'x', label: '关闭详情', size: 'sm', onClick: props.onClose })),
      h('div', { className: 'du-rd-b du-memd-b' },
        m.status === 'pending' ? h(Notice, { title: '这条是 durio 自动记下的', actions: h(React.Fragment, null, h(Button, { variant: 'ghost', size: 'sm' }, '丢弃'), h(Button, { size: 'sm', icon: 'check' }, '确认')) }, '确认之前，它不会用在别的会话里。') : null,
        h(TextField, { label: '内容', multiline: true, rows: 4, value: m.text }),
        m.why != null ? h(TextField, { label: '为什么记下', multiline: true, rows: 2, value: m.why }) : null,
        h('div', { className: 'du-memd-row' }, h('span', { className: 'du-field-l' }, '类型'),
          h(Select, { label: '类型', value: m.type, options: Object.keys(MEM_TYPE).map(function (k) { return { value: k, label: MEM_TYPE[k] }; }) })),
        h('div', { className: 'du-memd-row' }, h('span', { className: 'du-field-l' }, '范围'),
          h(Segmented, { label: '范围', value: m.scope === 'global' ? 'global' : 'project', options: [{ value: 'project', label: props.project || '本项目' }, { value: 'global', label: '全局' }] })),
        props.fields ? KV(props.fields, true) : null,
        h('div', { className: 'du-memd-f' }, h(Button, { variant: 'danger', size: 'sm', icon: 'trash', onClick: props.onDelete }, '删除这条记忆'))));
  }

  /* ---------- MemoryConflict: two memories that disagree ---------- */
  function MemoryConflict(props) {
    function side(letter, x) {
      return h('div', { className: 'du-mc-side' },
        h('div', { className: 'du-cf-sh' }, h('span', { className: 'du-ab' }, letter), h('span', { className: 'du-mc-meta' }, x.meta)),
        h('div', { className: 'du-mc-x' }, x.text));
    }
    return h('section', { className: 'du-mc', 'aria-label': '记忆冲突' },
      h('div', { className: 'du-mc-h' }, h(Icon, { name: 'alert', size: 16 }), h('span', { className: 'du-mc-t' }, props.title || '这两条记忆互相矛盾'), props.note ? h('span', { className: 'du-mc-n' }, props.note) : null),
      h('div', { className: 'du-mc-sides' }, side('A', props.a || {}), side('B', props.b || {})),
      h('div', { className: 'du-cf-f' },
        h(Button, { size: 'sm', onClick: props.onKeepA }, '保留 A'), h(Button, { size: 'sm', onClick: props.onKeepB }, '保留 B'), h(Button, { variant: 'ghost', size: 'sm', onClick: props.onKeepBoth }, '都保留'),
        h('span', { className: 'du-composer-sp' }),
        h(Button, { variant: 'ghost', size: 'sm', icon: 'pencil', onClick: props.onMerge }, '合并成一条')));
  }

  /* ---------- CodeGraph: who calls what, or who imports what, as columns joined by curves ---------- */
  var GRAPH_ICON = { function: 'function', component: 'stack', type: 'braces', module: 'file', test: 'file', package: 'archive', api: 'globe' };
  var graphSeq = 0;
  function CodeGraph(props) {
    var uid = useState(function () { return 'du-cg' + (++graphSeq); })[0];
    var hs = useState(null), hover = hs[0], setHover = hs[1];
    var vs = useState(props.view || 'graph'), view = vs[0], setView = vs[1];
    var nodes = props.nodes || [], edges = props.edges || [], layers = props.layers || [], labels = props.columnLabels;
    var byId = {};
    nodes.forEach(function (n) { byId[n.id] = n; });
    var W = props.nodeWidth || 168, H = 50, GX = props.gap || 56, GY = 12, TOP = labels ? 28 : 0;
    var tallest = Math.max.apply(null, layers.map(function (l) { return l.length; }).concat([1]));
    var plotH = tallest * H + (tallest - 1) * GY;
    var pos = {}, col = {};
    layers.forEach(function (ids, c) {
      var y0 = TOP + (plotH - (ids.length * H + (ids.length - 1) * GY)) / 2;
      ids.forEach(function (id, r) { pos[id] = { x: c * (W + GX), y: y0 + r * (H + GY) }; col[id] = c; });
    });
    var back = function (e) { return col[e.to] <= col[e.from]; };
    var width = layers.length * W + Math.max(0, layers.length - 1) * GX;
    var height = TOP + plotH + (edges.some(back) ? 60 : 6);
    var active = hover || props.focusId, near = {};
    edges.forEach(function (e) { if (e.from === active) near[e.to] = 1; if (e.to === active) near[e.from] = 1; });
    var tags = [];
    var paths = edges.map(function (e, i) {
      var a = pos[e.from], b = pos[e.to];
      if (!a || !b) return null;
      var d, mx, my;
      if (!back(e)) {
        var x1 = a.x + W, y1 = a.y + H / 2, x2 = b.x - 1, y2 = b.y + H / 2, xm = (x1 + x2) / 2;
        d = 'M' + x1 + ' ' + y1 + 'C' + xm + ' ' + y1 + ' ' + xm + ' ' + y2 + ' ' + x2 + ' ' + y2;
        mx = xm; my = (y1 + y2) / 2;
      } else {
        var u1 = a.x + W / 2, v1 = a.y + H, u2 = b.x + W / 2 + 12, v2 = b.y + H + 1, low = Math.max(v1, v2) + 46;
        d = 'M' + u1 + ' ' + v1 + 'C' + u1 + ' ' + low + ' ' + u2 + ' ' + low + ' ' + u2 + ' ' + v2;
        mx = (u1 + u2) / 2; my = low - 10;
      }
      var on = !!active && (e.from === active || e.to === active), dim = !!hover && !on;
      if (e.label) tags.push(h('span', { key: 'l' + i, className: cx('du-cg-el', e.cycle && 'du-cg-el-err', dim && 'du-cg-dim'), style: { left: mx, top: my } }, e.label));
      return h('path', { key: i, d: d, markerEnd: 'url(#' + uid + (e.cycle ? 'err' : on ? 'on' : 'base') + ')',
        className: cx('du-cg-e', e.kind === 'test' && 'du-cg-e-test', on && 'du-cg-e-on', e.cycle && 'du-cg-e-err', dim && 'du-cg-dim') });
    });
    function marker(name) {
      return h('marker', { id: uid + name, viewBox: '0 0 8 8', refX: 7.5, refY: 4, markerWidth: 8, markerHeight: 8, markerUnits: 'userSpaceOnUse', orient: 'auto' },
        h('path', { d: 'M0 .8L8 4 0 7.2z', className: 'du-cg-m-' + name }));
    }
    var boxes = nodes.map(function (n) {
      var p = pos[n.id];
      if (!p) return null;
      var dim = !!hover && hover !== n.id && !near[n.id];
      return h('button', { key: n.id, type: 'button', title: n.title || n.label + (n.sub ? ' · ' + n.sub : ''), 'aria-pressed': props.onSelect ? n.id === props.selectedId : null,
          className: cx('du-cg-n', !n.changed && 'du-cg-n-l', !n.tag && 'du-cg-n-s', n.id === props.focusId && 'du-cg-focus', n.id === props.selectedId && 'du-cg-sel', n.uncovered && 'du-cg-unc', n.external && 'du-cg-ext', dim && 'du-cg-dim'),
          style: { left: p.x, top: p.y, width: W, height: H },
          onMouseEnter: function () { setHover(n.id); }, onMouseLeave: function () { setHover(null); },
          onFocus: function () { setHover(n.id); }, onBlur: function () { setHover(null); },
          onClick: props.onSelect ? function () { props.onSelect(n); } : null },
        h(Icon, { name: GRAPH_ICON[n.kind] || 'function', size: 14 }),
        h('span', { className: 'du-cg-l' }, n.label),
        n.changed ? h('span', { className: 'du-cg-c' }, h('span', { className: 'du-add' }, '+' + n.changed[0]), ' ', h('span', { className: 'du-del' }, '−' + n.changed[1])) : null,
        h('span', { className: 'du-cg-s' }, n.sub || ''),
        n.tag ? h(Tag, { tone: n.uncovered ? 'outline' : null }, n.tag) : null);
    });
    var has = function (f) { return nodes.some(f) || false; };
    var legend = h('div', { className: 'du-legend' },
      props.focusId ? h('span', null, h('i', { className: 'du-cg-k du-cg-k-focus' }), '当前') : null,
      has(function (n) { return n.changed; }) ? h('span', null, h('b', { className: 'du-add' }, '+N'), 'durio 改过') : null,
      has(function (n) { return n.uncovered; }) ? h('span', null, h('i', { className: 'du-cg-k du-cg-k-unc' }), '没有测试') : null,
      has(function (n) { return n.external; }) ? h('span', null, h('i', { className: 'du-cg-k du-cg-k-ext' }), '外部') : null,
      edges.some(function (e) { return e.kind === 'test'; }) ? h('span', null, h('i', { className: 'du-cg-k du-cg-k-test' }), '测试') : null,
      edges.some(function (e) { return e.cycle; }) ? h('span', null, h('i', { className: 'du-cg-k du-cg-k-err' }), '循环依赖') : null);
    var list = h(Table, { columns: [{ label: props.fromLabel || '从' }, { label: props.toLabel || '到' }, { label: '说明' }], rows: edges.map(function (e) {
      var a = byId[e.from] || {}, b = byId[e.to] || {};
      return [h('code', { className: 'du-code' }, a.label), h('code', { className: 'du-code' }, b.label), e.cycle ? '循环依赖' : e.kind === 'test' ? '测试' : e.label || ''];
    }) });
    return h('section', { className: 'du-cg', 'aria-label': props.title || '代码关系' },
      h('div', { className: 'du-chart-h' }, h('div', { className: 'du-chart-t' }, props.title || ''), legend,
        h(Segmented, { label: '显示方式', value: view, onChange: setView, options: [{ value: 'graph', label: '图' }, { value: 'list', label: '列表' }] })),
      view === 'list' ? list : h('div', { className: 'du-cg-scroll' }, h('div', { className: 'du-cg-canvas', style: { width: width, height: height } },
        labels ? labels.map(function (t, c) { return t ? h('div', { key: 'c' + c, className: 'du-cg-cl', style: { left: c * (W + GX), width: W } }, t) : null; }) : null,
        h('svg', { className: 'du-cg-svg', width: width, height: height, 'aria-hidden': 'true' }, h('defs', null, marker('base'), marker('on'), marker('err')), paths),
        tags, boxes)));
  }

  window.Durio = Object.assign(window.Durio || {}, {
    Icon: Icon, Button: Button, IconButton: IconButton, SelectChip: SelectChip, ContextRing: ContextRing, SessionNav: SessionNav,
    TitleBar: TitleBar, ChatMessage: ChatMessage, Thinking: Thinking, ToolCall: ToolCall, Table: Table, Composer: Composer, Dialog: Dialog,
    SidePanel: SidePanel, ChangeList: ChangeList, StepList: StepList, StatList: StatList, Mark: Mark, Welcome: Welcome,
    Switch: Switch, Select: Select, Segmented: Segmented, SearchField: SearchField, SettingsNav: SettingsNav,
    SettingsSection: SettingsSection, SettingRow: SettingRow, ToolGroup: ToolGroup, TurnFold: TurnFold, ChangeCard: ChangeCard,
    SubagentList: SubagentList, SubagentView: SubagentView,
    Status: Status, Delta: Delta, ScoreBar: ScoreBar, StatTiles: StatTiles, TokenChart: TokenChart, ScopeTree: ScopeTree, QueryBar: QueryBar, Highlight: Highlight, DataTable: DataTable, CodeBlock: CodeBlock, Waterfall: Waterfall, RequestDetail: RequestDetail, RunCompare: RunCompare,
    Tag: Tag, TextField: TextField, Notice: Notice, EventLine: EventLine, PermissionPrompt: PermissionPrompt, VerifyReport: VerifyReport, PlanList: PlanList, RunBar: RunBar, ContextBreakdown: ContextBreakdown, ModelPicker: ModelPicker, TerminalPanel: TerminalPanel, FileTree: FileTree, CodeEditor: CodeEditor,
    DiffView: DiffView, ConflictView: ConflictView, CheckpointList: CheckpointList, CommitBox: CommitBox, BranchPicker: BranchPicker, QuickOpen: QuickOpen, SearchResults: SearchResults, ResourceList: ResourceList, TaskList: TaskList, MemoryList: MemoryList, MemoryDetail: MemoryDetail, MemoryConflict: MemoryConflict, CodeGraph: CodeGraph
  });
})();
