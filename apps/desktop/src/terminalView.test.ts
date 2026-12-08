import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type {
  ServiceState,
  TermSize,
  TerminalAnswer,
  TerminalChunk,
  TerminalInstanceView,
  TerminalOutput,
  TerminalView,
} from '@durio/protocol';
import {
  OutputFeed,
  RESTART_NOTE,
  answerNotice,
  createChunkRenderer,
  droppedNotice,
  followScreen,
  followTerminals,
  jobStatus,
  mergeProjectAndActiveTerminals,
  rendered,
  rowLabels,
  screenCaption,
  serviceStatus,
  shouldExpandTerminalDetails,
  nextTerminalDetailsOpen,
  shownTerminal,
  startRequest,
  terminalControls,
  terminalGroups,
  terminalSidebarRow,
  terminalStatus,
  type ScreenDeps,
  type TerminalDeps,
  type TerminalsState,
} from './terminalView.ts';

const instance = (over: Partial<TerminalInstanceView> = {}): TerminalInstanceView => ({
  instanceId: 'i1',
  seq: 1,
  state: { state: 'running' },
  startedAt: 0,
  leader: 4242,
  suspendedAt: null,
  stopRequestedAt: null,
  stopReason: null,
  endedAt: null,
  collection: null,
  access: [],
  restartPending: false,
  owner: { kind: 'user' },
  ...over,
});

const terminal = (over: Partial<TerminalInstanceView> = {}, pty = true): TerminalView => ({
  sessionId: 's1',
  workspaceId: 'w1',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  command: 'pnpm test',
  pty,
  createdAt: 0,
  instance: instance(over),
  service: null,
});

const ended = (state: TerminalInstanceView['state'], over: Partial<TerminalInstanceView> = {}) =>
  terminal({ state, endedAt: 5, collection: { state: 'collected', forced: false }, ...over });

test('a user-confirmed lost job releases only its Workspace write hold and keeps the original unknown process state', () => {
  const view = ended(
    { state: 'lost', detail: '原结局未知' },
    {
      owner: {
        kind: 'job',
        jobId: 'j1',
        sourceRunId: 'r1',
        handedOverAt: 2,
        access: [],
        readOnlyVerified: false,
        grantExpiresAt: null,
        currentInstance: true,
        detachStage: 'none',
        reattachedAt: null,
      },
      collection: { state: 'pending', running: [], detail: '身份不明' },
      userRelease: { confirmedAt: 20, note: '人工已确认停止', applies: true },
    },
  );
  assert.equal(terminalStatus(view).label, '结果未知');
  assert.match(terminalStatus(view).detail, /用户确认、未经核对/);
  assert.match(jobStatus(view)?.detail ?? '', /Workspace 写入占用已解除/);
  assert.equal(terminalControls(view).restart, false, 'a user release does not restart or reauthorize this job');
});

test('each instance shows its real state, the exit or signal, and a stop request apart from the end', () => {
  assert.deepEqual(terminalStatus(terminal({ state: { state: 'starting' }, leader: null })), {
    tone: 'active',
    label: '启动中',
    detail: '实例 #1 · 已交给执行监督器，命令进程尚未启动',
  });
  assert.deepEqual(terminalStatus(terminal()), { tone: 'active', label: '运行中', detail: '实例 #1 · 组长 4242' });
  assert.deepEqual(terminalStatus(terminal({ stopRequestedAt: 3, stopReason: '用户请求停止' })), {
    tone: 'active',
    label: '正在停止',
    detail: '实例 #1 · 组长 4242 · 已请求停止（用户请求停止），等待实际退出',
  });
  assert.equal(terminalStatus(ended({ state: 'exited', exit: { kind: 'code', code: 0 } })).tone, 'ok');
  assert.deepEqual(terminalStatus(ended({ state: 'exited', exit: { kind: 'code', code: 2 } })), {
    tone: 'err',
    label: '已退出',
    detail: '实例 #1 · 退出码 2',
  });
  assert.deepEqual(
    terminalStatus(
      ended({ state: 'exited', exit: { kind: 'signal', signal: 15 } }, { stopRequestedAt: 3, stopReason: '用户重启' }),
    ),
    { tone: 'err', label: '已退出', detail: '实例 #1 · 被信号 15 终止 · 停止请求：用户重启' },
  );
  assert.equal(
    terminalStatus(ended({ state: 'exited', exit: null })).detail,
    '实例 #1 · 收束到期时组长仍未退出，退出未确认',
  );
  assert.deepEqual(terminalStatus(ended({ state: 'startFailed', detail: '无法进入执行边界' })), {
    tone: 'err',
    label: '未启动',
    detail: '实例 #1 · 无法进入执行边界',
  });
  assert.deepEqual(terminalStatus(ended({ state: 'lost', detail: '执行监督器控制通道已结束' })), {
    tone: 'err',
    label: '结果未知',
    detail: '实例 #1 · 执行监督器控制通道已结束',
  });
  assert.equal(
    terminalStatus(
      ended(
        { state: 'exited', exit: { kind: 'code', code: 0 } },
        { collection: { state: 'pending', running: [7], detail: '强制终止后仍有 1 个成员在运行' } },
      ),
    ).detail,
    '实例 #1 · 退出码 0 · 进程组收束未确认（强制终止后仍有 1 个成员在运行）：仍占用这个终端，不能重启',
  );
});

test('a wider grant after the start is shown as waiting for a restart only while the instance runs', () => {
  assert.equal(terminalStatus(terminal({ restartPending: true })).note, RESTART_NOTE);
  assert.equal(terminalStatus(terminal()).note, undefined);
  assert.equal(
    terminalStatus(ended({ state: 'exited', exit: { kind: 'code', code: 0 } }, { restartPending: true })).note,
    undefined,
  );
});

test('input and stop go only to a running instance; a restart waits until the old group is collected', () => {
  assert.deepEqual(terminalControls(terminal()), {
    input: true,
    stop: true,
    restart: true,
    browser: false,
    keep: false,
    promote: true,
    suspend: true,
    resume: false,
    restartJob: false,
  });
  assert.deepEqual(terminalControls(terminal({ stopRequestedAt: 3, stopReason: 'x' })), {
    input: true,
    stop: false,
    restart: false,
    browser: false,
    keep: false,
    promote: false,
    suspend: false,
    resume: false,
    restartJob: false,
  });
  assert.deepEqual(terminalControls(ended({ state: 'exited', exit: { kind: 'code', code: 0 } })), {
    input: false,
    stop: false,
    restart: true,
    browser: false,
    keep: false,
    promote: false,
    suspend: false,
    resume: false,
    restartJob: false,
  });
  const unsettled = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    { collection: { state: 'pending', running: [], detail: 'x' } },
  );
  assert.deepEqual(terminalControls(unsettled), {
    input: false,
    stop: false,
    restart: false,
    browser: false,
    keep: false,
    promote: false,
    suspend: false,
    resume: false,
    restartJob: false,
  });
  assert.deepEqual(terminalControls(ended({ state: 'lost', detail: 'x' }, { collection: null })), {
    input: false,
    stop: false,
    restart: false,
    browser: false,
    keep: false,
    promote: false,
    suspend: false,
    resume: false,
    restartJob: false,
  });
});

const chunk = (index: number, data: string, over: Partial<TerminalChunk> = {}): TerminalChunk => ({
  instanceId: 'i1',
  index,
  stream: 'terminal',
  data: Buffer.from(data).toString('base64'),
  ...over,
});

test('reopening reads back the kept output and then follows only newer chunks of the same instance', () => {
  const feed = new OutputFeed('i1');
  assert.deepEqual(feed.replay({ instanceId: 'i1', chunks: [chunk(0, 'a'), chunk(1, 'b')], droppedBytes: 0 }), [
    chunk(0, 'a'),
    chunk(1, 'b'),
  ]);
  assert.equal(feed.accept(chunk(1, 'b')), false, 'already shown');
  assert.equal(feed.accept(chunk(2, 'c', { instanceId: 'i0' })), false, 'another instance');
  assert.equal(feed.accept(chunk(2, 'c')), true);
  assert.equal(feed.accept(chunk(2, 'c')), false);

  const late = new OutputFeed('i1');
  assert.equal(late.accept(chunk(3, 'd')), false, 'live chunks before replay are buffered instead of written early');
  assert.equal(late.accept(chunk(4, 'e')), false);
  assert.deepEqual(
    late.replay({ instanceId: 'i1', chunks: [chunk(2, 'c'), chunk(3, 'd')], droppedBytes: 5 }),
    [chunk(2, 'c'), chunk(3, 'd'), chunk(4, 'e')],
    'replay emits kept output first and appends only newer buffered chunks in order',
  );
  assert.equal(late.dropped, 5);
  assert.equal(late.accept(chunk(4, 'e')), false, 'buffered chunk already flushed is not repeated');
  assert.equal(late.accept(chunk(5, 'f')), true);

  const fresh = new OutputFeed('i1');
  assert.deepEqual(fresh.replay({ instanceId: 'i1', chunks: [], droppedBytes: 0 }), []);
  assert.equal(fresh.accept(chunk(0, 'first')), true, 'after an empty read-back the very first chunk is shown');
});

test('terminal bytes are written as they are; stderr through pipes is marked, not merged into stdout', () => {
  const pty = rendered(chunk(0, '\u001b[1mbold\r\n'));
  assert.deepEqual([...pty], [...Buffer.from('\u001b[1mbold\r\n')]);
  assert.deepEqual(Buffer.from(rendered(chunk(0, 'out\n', { stream: 'stdout' }))).toString(), 'out\r\n');
  assert.deepEqual(
    Buffer.from(rendered(chunk(0, 'err\n', { stream: 'stderr' }))).toString(),
    '\u001b[31merr\r\n\u001b[0m',
  );
});

test('a refused or attempted-unpersisted answer becomes the notice; an accepted one clears it', () => {
  const refused: TerminalAnswer = { kind: 'refused', detail: '这个实例不是当前仍在运行的实例' };
  const unpersisted: TerminalAnswer = {
    kind: 'attemptedUnpersisted',
    detail: '已尝试停止但请求未落盘：database or disk is full',
    outcome: {
      dispatchSealedOrStopAttempted: true,
      intentPersisted: false,
      collectionConfirmed: false,
      persistenceGap: 'database or disk is full',
    },
  };
  assert.equal(answerNotice(refused), '这个实例不是当前仍在运行的实例');
  assert.equal(answerNotice(unpersisted), '已尝试停止但请求未落盘：database or disk is full');
  assert.equal(answerNotice({ kind: 'accepted' }), '');
});

function deps(over: Partial<TerminalDeps> = {}): TerminalDeps & { calls: string[] } {
  const calls: string[] = [];
  const views = [terminal()];
  return {
    calls,
    list: async () => {
      calls.push('list');
      return views;
    },
    start: async (request) => {
      calls.push(`start ${request.command}`);
      return terminal();
    },
    restart: async (sessionId) => {
      calls.push(`restart ${sessionId}`);
      return terminal({ instanceId: 'i2', seq: 2 });
    },
    stop: async (instanceId) => {
      calls.push(`stop ${instanceId}`);
      return { kind: 'accepted' };
    },
    openService: async (instanceId) => {
      calls.push(`open ${instanceId}`);
      return { kind: 'accepted' };
    },
    keep: async (instanceId) => {
      calls.push(`keep ${instanceId}`);
      return terminal();
    },
    ...over,
  };
}

test('closing the view only hides it; the process keeps running and the view can be reopened', async () => {
  const d = deps();
  const states: TerminalsState[] = [];
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  await panel.refresh();
  panel.open('s1');
  assert.equal(states.at(-1)?.open, 's1');
  panel.close();
  assert.equal(states.at(-1)?.open, undefined);
  assert.deepEqual(d.calls, ['list'], 'closing the view stops nothing');
  panel.open('s1');
  assert.equal(states.at(-1)?.open, 's1');
  assert.equal(states.at(-1)?.terminals[0]?.instance.instanceId, 'i1');
});

test('start, restart and stop go to the host and the list is read back from it', async () => {
  const d = deps({ stop: async () => ({ kind: 'refused', detail: '不是当前实例' }) });
  const states: TerminalsState[] = [];
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  await panel.start({ workspaceId: 'w1', command: 'pnpm install', mode: { kind: 'pipes' }, servicePort: null });
  assert.equal(states.at(-1)?.open, 's1', 'a new terminal opens its view');
  await panel.restart('s1', { rows: 24, cols: 80 });
  await panel.stop('i1');
  assert.deepEqual(d.calls, ['start pnpm install', 'list', 'restart s1', 'list', 'list']);
  assert.equal(states.at(-1)?.notice, '不是当前实例');
});

test('a start or restart the host refuses is shown and nothing else changes', async () => {
  const errors: string[] = [];
  const d = deps({
    start: async () => Promise.reject('隔离自检未通过'),
    restart: async () => Promise.reject('旧实例的进程组收束未确认'),
  });
  const panel = followTerminals(
    d,
    () => {},
    (e) => errors.push(String(e)),
  );
  await panel.start({ workspaceId: 'w1', command: 'x', mode: { kind: 'pipes' }, servicePort: null });
  await panel.restart('s1', undefined);
  assert.deepEqual(errors, ['隔离自检未通过', '旧实例的进程组收束未确认']);
  assert.deepEqual(d.calls, []);
});

test('a row says how the terminal runs and whether its view is open; the open view is the listed one', () => {
  assert.deepEqual(rowLabels(terminal(), false), { mode: '伪终端', view: '打开视图' });
  assert.deepEqual(rowLabels(terminal({}, false), true), { mode: '管道', view: '关闭视图' });
  const state: TerminalsState = { terminals: [terminal()], open: 's1', notice: '' };
  assert.equal(shownTerminal(state)?.sessionId, 's1');
  assert.equal(shownTerminal({ ...state, open: 'gone' }), undefined);
  assert.equal(screenCaption(terminal()), '实例 i1 · 伪终端字节流');
  assert.equal(screenCaption(terminal({}, false)), '实例 i1 · stdout 与 stderr（红色）分开');
});

test('toggling a view opens it, toggling again only closes it', async () => {
  const d = deps();
  const states: TerminalsState[] = [];
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  panel.toggle('s1');
  assert.equal(states.at(-1)?.open, 's1');
  panel.toggle('s1');
  assert.equal(states.at(-1)?.open, undefined);
  assert.deepEqual(d.calls, []);
});

function screenDeps(output: TerminalOutput) {
  const written: string[] = [];
  const sent: [string, boolean][] = [];
  const notices: string[] = [];
  const resized: TermSize[] = [];
  const fitted: TermSize[] = [];
  let onChunk: (chunk: TerminalChunk) => void = () => {};
  let typed: (data: string) => void = () => {};
  let unlistened = 0;
  let disposed = 0;
  const screen: ScreenDeps = {
    write: (bytes) => written.push(Buffer.from(bytes).toString()),
    listen: async (handler) => {
      onChunk = handler;
      return () => unlistened++;
    },
    output: async () => output,
    onData: (handler) => {
      typed = handler;
      return { dispose: () => disposed++ };
    },
    send: async (data, close) => {
      sent.push([data, close]);
      return { kind: 'refused', detail: '不是当前实例' };
    },
    resize: async (size) => {
      resized.push(size);
      return { kind: 'accepted' };
    },
    notice: (text) => notices.push(text),
    fit: (size) => fitted.push(size),
  };
  return {
    screen,
    written,
    sent,
    notices,
    resized,
    fitted,
    chunk: (c: TerminalChunk) => onChunk(c),
    type: (data: string) => typed(data),
    counts: () => ({ unlistened, disposed }),
  };
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test('a terminal view replays the kept output, follows newer chunks and sends typed input for its own instance', async () => {
  const s = screenDeps({ instanceId: 'i1', chunks: [chunk(0, 'kept')], droppedBytes: 0 });
  const view = followScreen('i1', true, s.screen);
  await settle();
  s.chunk(chunk(0, 'kept'));
  s.chunk(chunk(1, 'new'));
  s.type('x');
  await settle();
  assert.deepEqual(s.written, ['kept', 'new']);
  assert.deepEqual(s.sent, [['x', false]]);
  assert.deepEqual(s.notices, ['不是当前实例'], 'a refused input is shown');
  view.resize({ rows: 30, cols: 100 });
  await settle();
  assert.deepEqual(s.resized, [{ rows: 30, cols: 100 }]);
  assert.deepEqual(s.fitted, [{ rows: 30, cols: 100 }]);
  assert.equal(view.lines, undefined, 'a PTY takes keystrokes, not lines');
  view.dispose();
  await settle();
  assert.deepEqual(s.counts(), { unlistened: 1, disposed: 1 }, 'leaving the view only stops showing it');
});

test('a pipes view takes lines and an end of input but has no terminal size to change', async () => {
  const s = screenDeps({ instanceId: 'i1', chunks: [], droppedBytes: 0 });
  const view = followScreen('i1', false, s.screen);
  view.lines?.line('hello');
  view.lines?.endInput();
  view.resize({ rows: 30, cols: 100 });
  await settle();
  assert.deepEqual(s.sent, [
    ['hello\n', false],
    ['', true],
  ]);
  assert.deepEqual(s.resized, []);
  assert.deepEqual(s.fitted, [{ rows: 30, cols: 100 }], 'the view itself still changes size');
});

const served = (state: ServiceState, readyAddress: string | null = null, over: Partial<TerminalInstanceView> = {}) => ({
  ...terminal(over, false),
  service: { port: 5173, readyAddress, state },
});

test('a dev server shows starting, ready, unconfirmed, exited and failed apart, with its port exception', () => {
  const exception = '端口 5173 · 本机监听例外：入站，仅此端口，至本实例结束';
  assert.equal(serviceStatus(terminal()), undefined, 'a plain terminal is no dev server');
  assert.deepEqual(serviceStatus(served({ state: 'starting' })), {
    tone: 'active',
    label: '启动中',
    detail: `${exception} · 尚未核对到本实例的监听与 HTTP 应答`,
  });
  assert.deepEqual(serviceStatus(served({ state: 'ready', url: 'http://127.0.0.1:5173/' }, '127.0.0.1:5173')), {
    tone: 'ok',
    label: '就绪',
    detail: `${exception} · 本实例监听 127.0.0.1:5173 并已应答 HTTP · http://127.0.0.1:5173/`,
  });
  assert.deepEqual(serviceStatus(served({ state: 'unconfirmed', detail: '本实例的进程没有在端口 5173 上监听' })), {
    tone: 'err',
    label: '未确认',
    detail: `${exception} · 本实例的进程没有在端口 5173 上监听`,
  });
  assert.deepEqual(serviceStatus(served({ state: 'exited' }, '127.0.0.1:5173')), {
    tone: 'err',
    label: '已退出',
    detail: `${exception} · 曾在 127.0.0.1:5173 就绪，之后已退出`,
  });
  assert.deepEqual(serviceStatus(served({ state: 'failed', detail: '就绪之前已退出' })), {
    tone: 'err',
    label: '失败',
    detail: `${exception} · 就绪之前已退出`,
  });
});

test('only a running, ready dev server offers to open the browser', () => {
  const ready: ServiceState = { state: 'ready', url: 'http://127.0.0.1:5173/' };
  assert.equal(terminalControls(served(ready, '127.0.0.1:5173')).browser, true);
  assert.equal(terminalControls(served({ state: 'starting' })).browser, false);
  assert.equal(terminalControls(served({ state: 'unconfirmed', detail: 'x' })).browser, false);
  assert.equal(
    terminalControls(served(ready, '127.0.0.1:5173', { endedAt: 5, state: { state: 'exited', exit: null } })).browser,
    false,
    'an instance that has ended is not opened even if a stale view still says ready',
  );
});

test('a port in the run form makes a dev server; a port outside 1–65535 is refused before the host', () => {
  const pipes = { kind: 'pipes' } as const;
  assert.deepEqual(startRequest('w1', 'pnpm dev', pipes, ''), {
    workspaceId: 'w1',
    command: 'pnpm dev',
    mode: pipes,
    servicePort: null,
  });
  assert.deepEqual(startRequest('w1', 'pnpm dev', pipes, ' 5173 '), {
    workspaceId: 'w1',
    command: 'pnpm dev',
    mode: pipes,
    servicePort: 5173,
  });
  for (const bad of ['0', '65536', '51.5', 'abc', '-1']) {
    assert.equal(startRequest('w1', 'pnpm dev', pipes, bad), '端口须是 1–65535 的整数', bad);
  }
  assert.equal(startRequest('', 'pnpm dev', pipes, ''), '没有可用的目标 Workspace，无法启动终端');
  assert.equal(startRequest(undefined, 'pnpm dev', pipes, ''), '没有可用的目标 Workspace，无法启动终端');
});

test('opening the browser goes to the host for that instance; a refusal is shown', async () => {
  const d = deps({
    openService: async (id) => {
      d.calls.push(`open ${id}`);
      return { kind: 'refused', detail: '未就绪' };
    },
  });
  const states: TerminalsState[] = [];
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  await panel.openService('i1');
  assert.deepEqual(d.calls, ['open i1']);
  assert.equal(states.at(-1)?.notice, '未就绪');
});

test('the run form starts a dev server with its port; an invalid port is only shown and never sent', async () => {
  const requests: unknown[] = [];
  const d = deps({
    start: async (request) => {
      requests.push(request);
      return terminal();
    },
  });
  const states: TerminalsState[] = [];
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  await panel.submit('w1', 'pnpm dev', { kind: 'pipes' }, '70000');
  assert.equal(states.at(-1)?.notice, '端口须是 1–65535 的整数');
  assert.deepEqual(requests, []);
  await panel.submit('w1', 'pnpm dev', { kind: 'pipes' }, '5173');
  assert.deepEqual(requests, [{ workspaceId: 'w1', command: 'pnpm dev', mode: { kind: 'pipes' }, servicePort: 5173 }]);
});

test('票 65: a dev server an agent started belongs to its run until the run ends and cannot be restarted here', () => {
  const ready: ServiceState = { state: 'ready', url: 'http://127.0.0.1:5173/' };
  const owned = served(ready, '127.0.0.1:5173', { owner: { kind: 'run', runId: 'run-7' } });
  assert.deepEqual(serviceStatus(owned), {
    tone: 'ok',
    label: '就绪',
    detail:
      '端口 5173 · 本机监听例外：入站，仅此端口，至 Run run-7 结束 · 由 Run run-7 的 Agent 启动，' +
      'Run 结束且未被接管时随之收束 · 本实例监听 127.0.0.1:5173 并已应答 HTTP · http://127.0.0.1:5173/',
  });
  const controls = terminalControls(owned);
  assert.equal(controls.restart, false, 'restarting would take it over from the run');
  assert.equal(controls.stop, true, 'the user can still stop it');
  assert.equal(controls.browser, true);
  assert.equal(
    terminalControls(
      served(ready, '127.0.0.1:5173', {
        owner: { kind: 'run', runId: 'run-7' },
        endedAt: 5,
        collection: { state: 'collected', forced: false },
        state: { state: 'exited', exit: null },
      }),
    ).restart,
    false,
  );
});

const job = (over: Partial<TerminalInstanceView> = {}) =>
  served({ state: 'ready', url: 'http://127.0.0.1:5173/' }, '127.0.0.1:5173', {
    owner: {
      kind: 'job',
      jobId: 'job-3',
      sourceRunId: 'run-7',
      handedOverAt: 9,
      access: [
        { path: 'localhost:5173', action: 'listen', source: { kind: 'job', jobId: 'job-3' } },
        { path: '/data', action: 'read', source: { kind: 'rule', ruleId: 4, ruleVersion: 2 } },
      ],
      readOnlyVerified: false,
      grantExpiresAt: null,
      currentInstance: true,
      detachStage: 'none',
      reattachedAt: null,
    },
    ...over,
  });

test('票 66: a server kept as a background job shows its own identity, grant and held resources apart from its run', () => {
  assert.deepEqual(jobStatus(job()), {
    label: '后台作业 job-3',
    detail:
      '接管自 Run run-7，不随它结束 · 独立授权：入站监听（仅此端口） localhost:5173（后台作业 job-3 的授权）；' +
      '只读＋执行 /data（Workspace 规则 #4 · v2） · 占用：端口 5173、Workspace 写入归属（进程组收束确认后释放）',
  });
  assert.equal(
    serviceStatus(job())?.detail,
    '端口 5173 · 本机监听例外：入站，仅此端口，由后台作业 job-3 自己的授权放行，至作业停止 · ' +
      '本实例监听 127.0.0.1:5173 并已应答 HTTP · http://127.0.0.1:5173/',
  );
  const collected = job({
    endedAt: 5,
    state: { state: 'exited', exit: null },
    collection: { state: 'collected', forced: false },
  });
  assert.equal(
    jobStatus(collected)?.detail,
    '接管自 Run run-7，不随它结束 · 独立授权：入站监听（仅此端口） localhost:5173（后台作业 job-3 的授权）；' +
      '只读＋执行 /data（Workspace 规则 #4 · v2） · 已收束，占用已释放',
  );
  const pending = job({
    endedAt: 5,
    state: { state: 'lost', detail: 'x' },
    collection: { state: 'pending', running: [], detail: 'y' },
  });
  assert.match(jobStatus(pending)?.detail ?? '', /占用：端口 5173、Workspace 写入归属（进程组收束确认后释放）$/);
  assert.equal(jobStatus(served({ state: 'starting' }, null, { owner: { kind: 'run', runId: 'run-7' } })), undefined);
  assert.equal(jobStatus(terminal()), undefined);
});

test('票 66: only a running server its run still owns can be kept; a job is stopped here but not restarted', () => {
  const ready: ServiceState = { state: 'ready', url: 'http://127.0.0.1:5173/' };
  const owned = (over: Partial<TerminalInstanceView> = {}) =>
    served(ready, '127.0.0.1:5173', { owner: { kind: 'run', runId: 'run-7' }, ...over });
  assert.equal(terminalControls(owned()).keep, true);
  assert.equal(terminalControls(owned({ stopReason: 'Run 已结束' })).keep, false, 'already being collected');
  assert.equal(
    terminalControls(owned({ endedAt: 5, state: { state: 'exited', exit: null } })).keep,
    false,
    'no longer running',
  );
  assert.equal(terminalControls(served(ready, '127.0.0.1:5173')).keep, false, 'a user server needs no takeover');
  const kept = terminalControls(job());
  assert.deepEqual([kept.keep, kept.stop, kept.restart, kept.browser], [false, true, false, true]);
});

test('票 66: keeping a server goes to the host for that instance and the list is read back; a refusal is shown', async () => {
  const d = deps();
  const errors: string[] = [];
  const panel = followTerminals(
    d,
    () => {},
    (e) => errors.push(String(e)),
  );
  await panel.keep('i1');
  assert.deepEqual(d.calls, ['keep i1', 'list']);
  const refused = deps({ keep: async () => Promise.reject('Run run-7 已结束或正在停止') });
  const late = followTerminals(
    refused,
    () => {},
    (e) => errors.push(String(e)),
  );
  await late.keep('i1');
  assert.deepEqual(errors, ['Run run-7 已结束或正在停止']);
  assert.deepEqual(refused.calls, [], 'nothing else is read or changed');
});

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('F-H3: live chunks arriving before terminal_output resolves are buffered so output is never appended out of order', async () => {
  const outputGate = deferred<TerminalOutput>();
  const s = screenDeps({ instanceId: 'i1', chunks: [], droppedBytes: 0 });
  const droppedSeen: number[] = [];
  const view = followScreen('i1', true, {
    ...s.screen,
    output: () => outputGate.promise,
    onDropped: (bytes) => droppedSeen.push(bytes),
  });
  await settle();
  // Live chunks arrive before replay resolves.
  s.chunk(chunk(3, 'd'));
  s.chunk(chunk(4, 'e'));
  assert.deepEqual(s.written, [], 'nothing written before replay completes');

  outputGate.resolve({ instanceId: 'i1', chunks: [chunk(2, 'c'), chunk(3, 'd')], droppedBytes: 128 });
  await settle();
  assert.deepEqual(s.written, ['c', 'd', 'e']);
  assert.deepEqual(droppedSeen, [128]);
  assert.equal(droppedNotice(0), '');
  assert.match(droppedNotice(128), /128/);

  s.chunk(chunk(5, 'f'));
  assert.deepEqual(s.written, ['c', 'd', 'e', 'f']);
  view.dispose();
});

test('F-H3: followScreen guards writes and notices after dispose and handles listen/output rejections cleanly', async () => {
  // 1. Dispose before listen resolves: unsubscribes on resolve, never calls output() or write().
  const listenGate = deferred<() => void>();
  let outputCalled = 0;
  let unsubscribed = 0;
  const s1 = screenDeps({ instanceId: 'i1', chunks: [chunk(0, 'late')], droppedBytes: 10 });
  const dropped1: number[] = [];
  const view1 = followScreen('i1', true, {
    ...s1.screen,
    listen: () => listenGate.promise,
    output: async () => {
      outputCalled += 1;
      return { instanceId: 'i1', chunks: [chunk(0, 'late')], droppedBytes: 10 };
    },
    onDropped: (b) => dropped1.push(b),
  });
  view1.dispose();
  view1.dispose();
  view1.resize({ rows: 40, cols: 120 });
  listenGate.resolve(() => {
    unsubscribed += 1;
  });
  await settle();
  assert.equal(unsubscribed, 1, 'late subscription is immediately torn down');
  assert.equal(outputCalled, 0, 'output is not fetched after dispose');
  assert.deepEqual(s1.written, []);
  assert.deepEqual(s1.fitted, [], 'fit is not called on disposed xterm');
  assert.deepEqual(dropped1, []);

  // 2. Dispose while output() is in flight: late replay does not write or call onDropped.
  const outputGate = deferred<TerminalOutput>();
  const s2 = screenDeps({ instanceId: 'i1', chunks: [], droppedBytes: 0 });
  const dropped2: number[] = [];
  const view2 = followScreen('i1', true, {
    ...s2.screen,
    output: () => outputGate.promise,
    onDropped: (b) => dropped2.push(b),
  });
  await settle();
  view2.dispose();
  outputGate.resolve({ instanceId: 'i1', chunks: [chunk(0, 'after-dispose')], droppedBytes: 9 });
  await settle();
  assert.deepEqual(s2.written, [], 'must not write to disposed xterm');
  assert.deepEqual(dropped2, []);

  // 3. output() rejection surfaces notice AND flushes buffered live chunks without unhandled rejection.
  const failGate = deferred<TerminalOutput>();
  const s3 = screenDeps({ instanceId: 'i1', chunks: [], droppedBytes: 0 });
  const view3 = followScreen('i1', true, {
    ...s3.screen,
    output: () => failGate.promise,
  });
  await settle();
  s3.chunk(chunk(1, 'live-after-fail'));
  failGate.reject(new Error('replay failed'));
  await settle();
  assert.deepEqual(s3.written, ['live-after-fail']);
  assert.match(s3.notices[0] ?? '', /replay failed/);
  view3.dispose();

  // 4. listen() rejection surfaces notice without unhandled rejection.
  const s4 = screenDeps({ instanceId: 'i1', chunks: [], droppedBytes: 0 });
  const view4 = followScreen('i1', true, {
    ...s4.screen,
    listen: () => Promise.reject(new Error('listen failed')),
  });
  await settle();
  assert.match(s4.notices[0] ?? '', /listen failed/);
  view4.dispose();
});

test('F-H3: pipe mode decodes multi-byte UTF-8/CJK per stream with stream:true across split interleaved chunks', async () => {
  const bytesChunk = (index: number, stream: 'stdout' | 'stderr', bytes: number[]): TerminalChunk => ({
    instanceId: 'i1',
    index,
    stream,
    data: Buffer.from(bytes).toString('base64'),
  });
  const okBytes = [...Buffer.from('你好\n')];
  const errBytes = [...Buffer.from('错误\n')];

  const render = createChunkRenderer();
  assert.deepEqual(
    [...render(bytesChunk(0, 'stdout', okBytes.slice(0, 2)))],
    [],
    'partial stdout char buffers cleanly',
  );
  assert.deepEqual(
    [...render(bytesChunk(1, 'stderr', errBytes.slice(0, 2)))],
    [],
    'partial stderr char does not emit empty ANSI color codes',
  );
  assert.equal(Buffer.from(render(bytesChunk(2, 'stdout', okBytes.slice(2)))).toString(), '你好\r\n');
  assert.equal(
    Buffer.from(render(bytesChunk(3, 'stderr', errBytes.slice(2)))).toString(),
    '\u001b[31m错误\r\n\u001b[0m',
  );

  // Also verify end-to-end through followScreen.
  const s = screenDeps({
    instanceId: 'i1',
    chunks: [bytesChunk(0, 'stdout', okBytes.slice(0, 2)), bytesChunk(1, 'stderr', errBytes.slice(0, 2))],
    droppedBytes: 0,
  });
  const view = followScreen('i1', false, s.screen);
  await settle();
  s.chunk(bytesChunk(2, 'stdout', okBytes.slice(2)));
  s.chunk(bytesChunk(3, 'stderr', errBytes.slice(2)));
  assert.deepEqual(s.written, ['你好\r\n', '\u001b[31m错误\r\n\u001b[0m']);
  view.dispose();
});

test('F-H3: followTerminals.refresh ignores out-of-order list() resolutions and stale rejections', async () => {
  const slowOld = deferred<TerminalView[]>();
  const fastNew = deferred<TerminalView[]>();
  const staleReject = deferred<TerminalView[]>();
  const newestOk = deferred<TerminalView[]>();
  let call = 0;
  const states: TerminalsState[] = [];
  const errors: unknown[] = [];

  const panel = followTerminals(
    deps({
      list: () => {
        call += 1;
        if (call === 1) return slowOld.promise;
        if (call === 2) return fastNew.promise;
        if (call === 3) return staleReject.promise;
        return newestOk.promise;
      },
    }),
    (s) => states.push(s),
    (e) => errors.push(e),
  );

  const p1 = panel.refresh();
  const p2 = panel.refresh();
  fastNew.resolve([terminal({ instanceId: 'new-instance' })]);
  await p2;
  assert.equal(states.at(-1)?.terminals[0]?.instance.instanceId, 'new-instance');

  slowOld.resolve([terminal({ instanceId: 'old-instance' })]);
  await p1;
  assert.equal(
    states.at(-1)?.terminals[0]?.instance.instanceId,
    'new-instance',
    'older list() must not overwrite newer terminals list',
  );

  const p3 = panel.refresh();
  const p4 = panel.refresh();
  newestOk.resolve([terminal({ instanceId: 'latest-instance' })]);
  await p4;
  staleReject.reject(new Error('stale list error'));
  await p3;
  assert.deepEqual(errors, [], 'stale list() rejection must not surface after a newer refresh succeeded');
  assert.equal(states.at(-1)?.terminals[0]?.instance.instanceId, 'latest-instance');
});

test('F-H3: TerminalPanel surfaces droppedBytes via droppedNotice and onDropped', () => {
  const source = readFileSync(new URL('./TerminalPanel.tsx', import.meta.url), 'utf8');
  assert.match(source, /droppedNotice/, 'TerminalPanel must format droppedBytes via droppedNotice');
  assert.match(source, /onDropped:/, 'TerminalPanel must pass onDropped to followScreen');
});

test('票 147: terminals group by Workspace, mark removed Workspaces without restart, and keep cross-project active terminals stoppable', async () => {
  const wsA: TerminalView = {
    ...terminal({ instanceId: 'i-a' }),
    sessionId: 's-a',
    workspaceId: 'w-a',
    workspaceLabel: 'web',
  };
  const wsB: TerminalView = {
    ...terminal({ instanceId: 'i-b' }),
    sessionId: 's-b',
    workspaceId: 'w-b',
    workspaceLabel: 'api',
  };
  const removedRunning: TerminalView = {
    ...terminal({ instanceId: 'i-rem' }),
    sessionId: 's-rem',
    workspaceId: 'w-rem',
    workspaceLabel: 'legacy',
    workspaceRemoved: true,
  };
  const otherActive: TerminalView = {
    ...terminal({ instanceId: 'i-other' }),
    sessionId: 's-other',
    workspaceId: 'w-other',
    workspaceLabel: 'other-app',
  };
  const otherRemovedActive: TerminalView = {
    ...terminal({ instanceId: 'i-other-rem' }),
    sessionId: 's-other-rem',
    workspaceId: 'w-other-rem',
    workspaceLabel: 'other-legacy',
    workspaceRemoved: true,
  };

  // Removed Workspace running terminal can still be stopped, but cannot be restarted.
  const removedControls = terminalControls(removedRunning);
  assert.equal(removedControls.stop, true, 'running terminal in removed Workspace stays stoppable');
  assert.equal(removedControls.restart, false, 'removed Workspace terminal cannot be restarted');

  // Merge deduplicates shared active session and tags only foreign-project active sessions.
  const merged = mergeProjectAndActiveTerminals([wsA, wsB, removedRunning], [wsA, otherActive, otherRemovedActive]);
  assert.deepEqual(
    merged.terminals.map((t) => t.sessionId),
    ['s-a', 's-b', 's-rem', 's-other', 's-other-rem'],
  );
  assert.deepEqual([...merged.otherProjectIds], ['s-other', 's-other-rem']);

  const groups = terminalGroups(merged.terminals, {
    activeWorkspaceId: 'w-b',
    otherProjectSessionIds: merged.otherProjectIds,
  });
  assert.deepEqual(
    groups.map((g) => ({
      workspaceId: g.workspaceId,
      label: g.label,
      badge: g.badge,
      removed: g.removed,
      otherProject: g.otherProject,
    })),
    [
      { workspaceId: 'w-b', label: 'api', badge: '', removed: false, otherProject: false },
      { workspaceId: 'w-a', label: 'web', badge: '', removed: false, otherProject: false },
      { workspaceId: 'w-rem', label: 'legacy', badge: 'Workspace 已移除', removed: true, otherProject: false },
      { workspaceId: 'w-other', label: 'other-app', badge: '其他项目 · 活跃终端', removed: false, otherProject: true },
      {
        workspaceId: 'w-other-rem',
        label: 'other-legacy',
        badge: '其他项目 · 活跃终端 · Workspace 已移除',
        removed: true,
        otherProject: true,
      },
    ],
  );

  // followTerminals merges list() + listActive() and lets user stop the cross-project active terminal.
  const states: TerminalsState[] = [];
  const d = deps({
    list: async () => [wsA],
    listActive: async () => [wsA, otherActive],
  });
  const panel = followTerminals(
    d,
    (s) => states.push(s),
    (e) => assert.fail(String(e)),
  );
  await panel.refresh();
  assert.deepEqual(
    states.at(-1)?.terminals.map((t) => t.sessionId),
    ['s-a', 's-other'],
  );
  assert.equal(states.at(-1)?.otherProjectIds?.has('s-other'), true);
  await panel.stop('i-other');
  assert.ok(d.calls.includes('stop i-other'));
});

test('票 174: suspended process group, user-promoted read-only job, and explicit job restart controls', async () => {
  const suspended = terminal({ suspendedAt: 1234 });
  const susStatus = terminalStatus(suspended);
  assert.equal(susStatus.label, '进程组已挂起');
  assert.match(susStatus.detail, /保留既有资源与写锁/);
  assert.match(susStatus.detail, /与 Agent 暂停不同/);
  const susControls = terminalControls(suspended);
  assert.equal(susControls.suspend, false);
  assert.equal(susControls.resume, true);
  assert.equal(susControls.stop, true);

  const userRoJob = terminal({
    owner: {
      kind: 'job',
      jobId: 'job-ro',
      sourceRunId: null,
      handedOverAt: 55,
      access: [],
      readOnlyVerified: true,
      grantExpiresAt: 99999,
      currentInstance: true,
      detachStage: 'none',
      reattachedAt: null,
    },
  });
  assert.match(jobStatus(userRoJob)?.detail ?? '', /由用户受管终端转为独立后台作业/);
  assert.match(jobStatus(userRoJob)?.detail ?? '', /已核实只读（不占 Workspace 写入归属）/);
  assert.equal(terminalControls(userRoJob).restartJob, false, 'running job cannot restart until settled');

  const settledJob = ended({ state: 'exited', exit: { kind: 'code', code: 0 } }, { owner: userRoJob.instance.owner });
  assert.equal(terminalControls(settledJob).restartJob, true, 'settled current job can restart by job grant');
  assert.equal(terminalControls(settledJob).restart, false, 'plain user restart remains disabled for job');

  const historicalJob = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    {
      owner: {
        kind: 'job',
        jobId: 'job-ro',
        sourceRunId: null,
        handedOverAt: 55,
        access: [],
        readOnlyVerified: true,
        grantExpiresAt: null,
        currentInstance: false,
        detachStage: 'none',
        reattachedAt: null,
      },
    },
  );
  assert.equal(terminalControls(historicalJob).restartJob, false, 'historical old job instance cannot restart');
  assert.match(jobStatus(historicalJob)?.detail ?? '', /历史旧实例/);

  const removedWorkspaceJob = { ...settledJob, workspaceRemoved: true };
  assert.equal(terminalControls(removedWorkspaceJob).restartJob, false, 'removed workspace blocks job restart');

  const releasedJob = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    {
      owner: userRoJob.instance.owner,
      userRelease: {
        applies: true,
        confirmedAt: 99,
        note: '用户已释放',
      },
    },
  );
  assert.equal(terminalControls(releasedJob).restartJob, false, 'user-released job cannot restart');

  const startFailedJob = ended(
    { state: 'startFailed', detail: 'exec failed' },
    { owner: userRoJob.instance.owner, collection: null },
  );
  assert.equal(terminalControls(startFailedJob).restartJob, true, 'startFailed current job can restart cleanly');

  const panelCalls: string[] = [];
  const d = deps({
    promote: async (id) => {
      panelCalls.push(`promote ${id}`);
      return userRoJob;
    },
    suspend: async (id) => {
      panelCalls.push(`suspend ${id}`);
      return { kind: 'accepted' };
    },
    resume: async (id) => {
      panelCalls.push(`resume ${id}`);
      return { kind: 'accepted' };
    },
    restartJob: async (jobId) => {
      panelCalls.push(`restartJob ${jobId}`);
      return userRoJob;
    },
  });
  const panel = followTerminals(
    d,
    () => {},
    (e) => assert.fail(String(e)),
  );
  await panel.promote('i1');
  await panel.suspend('i1');
  await panel.resume('i1');
  await panel.restartJob('job-ro', undefined);
  assert.deepEqual(panelCalls, ['promote i1', 'suspend i1', 'resume i1', 'restartJob job-ro']);

  // Verify UI contract buttons & accessible Chinese labels in TerminalPanel and ChatTurnControls.
  const termPanelSrc = readFileSync(new URL('./TerminalPanel.tsx', import.meta.url), 'utf8');
  assert.match(termPanelSrc, /aria-label="转为后台作业"/);
  assert.match(termPanelSrc, /挂起进程组/);
  assert.match(termPanelSrc, /继续进程组/);
  assert.match(termPanelSrc, /aria-label="按作业授权重启"/);
  const turnControlsSrc = readFileSync(new URL('./chat/ChatTurnControls.tsx', import.meta.url), 'utf8');
  assert.match(turnControlsSrc, /aria-label="停止当前任务"/);
  assert.match(turnControlsSrc, /aria-label="停止任务及全部关联后台资源"/);
});

test('票 176: reattached job displays 已重连（崩溃前保留）, controls, and lost+pending job allows restart after per-instance release', () => {
  const reattachedJob = terminal({
    owner: {
      kind: 'job',
      jobId: 'job-reattached',
      sourceRunId: null,
      handedOverAt: 50,
      access: [],
      readOnlyVerified: false,
      grantExpiresAt: null,
      currentInstance: true,
      detachStage: 'armed',
      reattachedAt: 1234,
    },
  });
  assert.match(terminalStatus(reattachedJob).detail, /已重连（崩溃前保留）/);
  assert.match(jobStatus(reattachedJob)?.detail ?? '', /已重连（崩溃前保留）/);
  const liveControls = terminalControls(reattachedJob);
  assert.equal(liveControls.stop, true);
  assert.equal(liveControls.suspend, true);
  assert.equal(liveControls.restartJob, false);

  const pidReusedPending = ended(
    { state: 'lost', detail: 'PID 复用，无法核实监督器身份' },
    {
      owner: {
        kind: 'job',
        jobId: 'job-reused',
        sourceRunId: null,
        handedOverAt: 50,
        access: [],
        readOnlyVerified: false,
        grantExpiresAt: null,
        currentInstance: true,
        detachStage: 'none',
        reattachedAt: null,
      },
      collection: { state: 'pending', running: [], detail: '无法核实监督器身份' },
    },
  );
  assert.equal(
    terminalControls(pidReusedPending).restartJob,
    false,
    'lost+pending job holds lock and blocks restart before manual release',
  );

  const pidReusedReleased = {
    ...pidReusedPending,
    instance: {
      ...pidReusedPending.instance,
      userRelease: { confirmedAt: 999, note: '已确认旧进程不存在', applies: true },
    },
  };
  assert.equal(
    terminalControls(pidReusedReleased).restartJob,
    true,
    'lost+pending detached job allows restart-with-grant after per-instance manual release',
  );

  const endedArmedJob = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    {
      owner: {
        kind: 'job',
        jobId: 'job-ended-armed',
        sourceRunId: null,
        handedOverAt: 50,
        access: [],
        readOnlyVerified: false,
        grantExpiresAt: null,
        currentInstance: true,
        detachStage: 'armed',
        reattachedAt: null,
      },
      collection: null,
      userRelease: { confirmedAt: 999, note: 'stale release', applies: true },
    },
  );
  assert.doesNotMatch(
    jobStatus(endedArmedJob)?.detail ?? '',
    /崩溃脱离保护已就绪/,
    'ended job must not advertise live detach protection',
  );
  assert.equal(
    terminalControls(endedArmedJob).restartJob,
    false,
    'exited job with userRelease must remain blocked when collection is not pending/lost',
  );
  const lostNullCollectionReleased = ended(
    { state: 'lost', detail: 'lost without collection' },
    {
      owner: pidReusedReleased.instance.owner,
      collection: null,
      userRelease: { confirmedAt: 999, note: 'released', applies: true },
    },
  );
  assert.equal(
    terminalControls(lostNullCollectionReleased).restartJob,
    false,
    'lost job with null collection must not restart via userRelease',
  );
});

test('票 182: terminalSidebarRow and shouldExpandTerminalDetails project single-line sidebar rows and detail disclosure', () => {
  // Running dev server with port
  const runningSvc: TerminalView = {
    ...terminal(),
    service: {
      port: 5173,
      state: { state: 'ready', url: 'http://127.0.0.1:5173' },
      readyAddress: '127.0.0.1:5173',
    },
  };
  assert.deepEqual(terminalSidebarRow(runningSvc), {
    indicator: 'running',
    indicatorLabel: '运行中',
    isJob: false,
    otherProject: false,
    meta: ':5173',
    metaFailed: false,
  });
  assert.equal(shouldExpandTerminalDetails(runningSvc), false);

  // Suspended background job from another project
  const suspendedJob = terminal({
    suspendedAt: 99,
    owner: {
      kind: 'job',
      jobId: 'job-1',
      sourceRunId: 'run-1',
      handedOverAt: 10,
      access: [],
      readOnlyVerified: true,
      grantExpiresAt: null,
      currentInstance: true,
      detachStage: 'armed',
      reattachedAt: null,
    },
  });
  assert.deepEqual(terminalSidebarRow(suspendedJob, { otherProject: true }), {
    indicator: 'suspended',
    indicatorLabel: '已挂起',
    isJob: true,
    otherProject: true,
    meta: '已挂起',
    metaFailed: false,
  });
  assert.equal(shouldExpandTerminalDetails(suspendedJob), true);

  // Clean exit 0
  const exitedOk = ended({ state: 'exited', exit: { kind: 'code', code: 0 } });
  assert.deepEqual(terminalSidebarRow(exitedOk), {
    indicator: 'ok',
    indicatorLabel: '已退出',
    isJob: false,
    otherProject: false,
    meta: 'exit 0',
    metaFailed: false,
  });
  assert.equal(shouldExpandTerminalDetails(exitedOk), false);

  // Non-zero exit code & signal & null exit
  const exitedFail = ended({ state: 'exited', exit: { kind: 'code', code: 2 } });
  assert.equal(terminalSidebarRow(exitedFail).indicator, 'failed');
  assert.equal(terminalSidebarRow(exitedFail).meta, 'exit 2');
  assert.equal(terminalSidebarRow(exitedFail).metaFailed, true);

  const signaled = ended({ state: 'exited', exit: { kind: 'signal', signal: 9 } });
  assert.equal(terminalSidebarRow(signaled).indicator, 'failed');
  assert.equal(terminalSidebarRow(signaled).meta, 'sig 9');
  assert.equal(terminalSidebarRow(signaled).metaFailed, true);

  const unconfirmedExit = ended({ state: 'exited', exit: null });
  assert.equal(terminalSidebarRow(unconfirmedExit).meta, '未确认');
  assert.equal(terminalSidebarRow(unconfirmedExit).metaFailed, true);

  // startFailed / lost / unconfirmed service / restartPending / pending collection auto-expand details
  const failedStart = ended({ state: 'startFailed', detail: 'spawn error' });
  assert.equal(terminalSidebarRow(failedStart).indicator, 'failed');
  assert.equal(terminalSidebarRow(failedStart).meta, '异常');
  assert.equal(terminalSidebarRow(failedStart).metaFailed, true);
  assert.equal(shouldExpandTerminalDetails(failedStart), true);

  const unconfirmedSvc: TerminalView = {
    ...terminal(),
    service: { port: 3000, state: { state: 'unconfirmed', detail: 'timeout' }, readyAddress: null },
  };
  assert.equal(terminalSidebarRow(unconfirmedSvc).meta, ':3000');
  assert.equal(terminalSidebarRow(unconfirmedSvc).metaFailed, true);
  assert.equal(shouldExpandTerminalDetails(unconfirmedSvc), true);

  const restartPendingTerm = terminal({ restartPending: true });
  assert.equal(shouldExpandTerminalDetails(restartPendingTerm), true);

  const pendingCollection = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    { collection: { state: 'pending', running: [], detail: 'child alive' } },
  );
  assert.equal(shouldExpandTerminalDetails(pendingCollection), true);

  // Starting, normal running without service, and stopping states
  const startingTerm = terminal({ state: { state: 'starting' } });
  assert.equal(terminalSidebarRow(startingTerm).indicator, 'running');
  assert.equal(terminalSidebarRow(startingTerm).meta, '');
  assert.equal(terminalSidebarRow(startingTerm).metaFailed, false);
  const runningPlain = terminal();
  assert.equal(terminalSidebarRow(runningPlain).meta, '');
  assert.equal(terminalSidebarRow(runningPlain).metaFailed, false);
  const stoppingTerm = terminal({ stopReason: '用户停止' });
  assert.equal(terminalSidebarRow(stoppingTerm).indicatorLabel, '正在停止');
});

test('票 182 R1: nextTerminalDetailsOpen auto-expands on false->true transition while preserving manual collapse', () => {
  assert.equal(nextTerminalDetailsOpen(false, false, true), true, 'false->true edge forces details open');
  assert.equal(nextTerminalDetailsOpen(true, false, true), true, 'already open stays open on false->true');
  assert.equal(
    nextTerminalDetailsOpen(false, true, true),
    false,
    'manual collapse is preserved while autoExpand stays true',
  );
  assert.equal(nextTerminalDetailsOpen(true, true, true), true, 'stays open while autoExpand stays true');
  assert.equal(nextTerminalDetailsOpen(false, false, false), false, 'stays closed when autoExpand stays false');
  assert.equal(
    nextTerminalDetailsOpen(true, false, false),
    true,
    'manual open is preserved when autoExpand stays false',
  );
  assert.equal(nextTerminalDetailsOpen(true, true, false), true, 'open stays open when autoExpand drops true->false');
  assert.equal(
    nextTerminalDetailsOpen(false, true, false),
    false,
    'closed stays closed when autoExpand drops true->false',
  );
});
