import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { TerminalAnswer, TerminalChunk, TerminalInstanceView, TerminalView } from '@durio/protocol';
import {
  OutputFeed,
  RESTART_NOTE,
  answerNotice,
  followTerminals,
  rendered,
  terminalControls,
  terminalStatus,
  type TerminalDeps,
  type TerminalsState,
} from './terminalView.ts';

const instance = (over: Partial<TerminalInstanceView> = {}): TerminalInstanceView => ({
  instanceId: 'i1',
  seq: 1,
  state: { state: 'running' },
  startedAt: 0,
  leader: 4242,
  stopRequestedAt: null,
  stopReason: null,
  endedAt: null,
  collection: null,
  access: [],
  restartPending: false,
  ...over,
});

const terminal = (over: Partial<TerminalInstanceView> = {}, pty = true): TerminalView => ({
  sessionId: 's1',
  workspaceId: 'w1',
  command: 'pnpm test',
  pty,
  createdAt: 0,
  instance: instance(over),
});

const ended = (state: TerminalInstanceView['state'], over: Partial<TerminalInstanceView> = {}) =>
  terminal({ state, endedAt: 5, collection: { state: 'collected', forced: false }, ...over });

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
  assert.deepEqual(terminalControls(terminal()), { input: true, stop: true, restart: true });
  assert.deepEqual(terminalControls(terminal({ stopRequestedAt: 3, stopReason: 'x' })), {
    input: true,
    stop: false,
    restart: false,
  });
  assert.deepEqual(terminalControls(ended({ state: 'exited', exit: { kind: 'code', code: 0 } })), {
    input: false,
    stop: false,
    restart: true,
  });
  const unsettled = ended(
    { state: 'exited', exit: { kind: 'code', code: 0 } },
    { collection: { state: 'pending', running: [], detail: 'x' } },
  );
  assert.deepEqual(terminalControls(unsettled), { input: false, stop: false, restart: false });
  assert.deepEqual(terminalControls(ended({ state: 'lost', detail: 'x' }, { collection: null })), {
    input: false,
    stop: false,
    restart: false,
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
  assert.equal(late.accept(chunk(3, 'd')), true, 'a live chunk before the replay is kept');
  assert.deepEqual(
    late.replay({ instanceId: 'i1', chunks: [chunk(2, 'c'), chunk(3, 'd')], droppedBytes: 5 }),
    [chunk(2, 'c')],
    'the replay fills in what came before it',
  );
  assert.equal(late.dropped, 5);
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

test('a refused answer becomes the notice; an accepted one clears it', () => {
  const refused: TerminalAnswer = { kind: 'refused', detail: '这个实例不是当前仍在运行的实例' };
  assert.equal(answerNotice(refused), '这个实例不是当前仍在运行的实例');
  assert.equal(answerNotice({ kind: 'accepted' }), '');
});

function deps(over: Partial<TerminalDeps> = {}): TerminalDeps & { calls: string[] } {
  const calls: string[] = [];
  const views = [terminal()];
  return {
    calls,
    list: async () => (calls.push('list'), views),
    start: async (request) => (calls.push(`start ${request.command}`), terminal()),
    restart: async (sessionId) => (calls.push(`restart ${sessionId}`), terminal({ instanceId: 'i2', seq: 2 })),
    stop: async (instanceId) => (calls.push(`stop ${instanceId}`), { kind: 'accepted' }),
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
  await panel.start({ command: 'pnpm install', mode: { kind: 'pipes' } });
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
  await panel.start({ command: 'x', mode: { kind: 'pipes' } });
  await panel.restart('s1', undefined);
  assert.deepEqual(errors, ['隔离自检未通过', '旧实例的进程组收束未确认']);
  assert.deepEqual(d.calls, []);
});
