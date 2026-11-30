import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { DirectoryProblem, NotOpenedReason, OpenWorkspace, Project, WorkspaceView } from '@durio/protocol';
import {
  currentView,
  activeWorkbench,
  describeDirectory,
  followWorkbench,
  openNotice,
  workbenchPanel,
  type WorkbenchState,
} from './workspaceView.ts';

const view = (id: string, rootPath: string, empty = true): WorkspaceView => ({
  workspace: { id, projectId: `p-${id}`, rootPath, registeredAt: 1 },
  directory: { state: 'available', empty },
});
const projectFor = (ws: WorkspaceView): Project => ({
  id: ws.workspace.projectId,
  name: ws.workspace.rootPath.split('/').at(-1) || '未命名项目',
  createdAt: 1,
  pinnedAt: null,
  archivedAt: null,
  lastOpenedAt: 1,
  activeWorkspaceId: ws.workspace.id,
});
const openedOutcome = (
  ws: WorkspaceView,
  reused: boolean,
  options?: { unarchived?: boolean; notice?: string | null },
): OpenWorkspace => ({
  outcome: 'opened',
  view: ws,
  reused,
  project: projectFor(ws),
  unarchived: options?.unarchived ?? false,
  notice: options?.notice ?? null,
});
const a = view('a', '/work/a');
const b = view('b', '/work/b');

test('closed Workbench listeners ignore a late refresh or open request', async () => {
  const calls: string[] = [];
  const active = activeWorkbench({
    refresh: async () => {
      calls.push('refresh');
    },
    receive: async () => {
      calls.push('receive');
    },
  });
  await active.refresh();
  await active.receive();
  active.close();
  await active.refresh();
  await active.receive();
  assert.deepEqual(calls, ['refresh', 'receive']);
});

/** 宿主替身：每次调用交出一个由测试决定何时、以什么结果完成的 Promise。 */
function host() {
  const reads: Array<(v: WorkspaceView | null) => void> = [];
  const opens: Array<{ resolve: (o: OpenWorkspace) => void; reject: (e: unknown) => void }> = [];
  const states: WorkbenchState[] = [];
  const errors: unknown[] = [];
  const bench = followWorkbench(
    {
      current: () => new Promise((resolve) => reads.push(resolve)),
      open: () => new Promise((resolve, reject) => opens.push({ resolve, reject })),
    },
    (s) => states.push(s),
    (e) => errors.push(e),
  );
  const last = () => states.at(-1);
  /** 第 i 次读取当前 Workspace 以 v 完成；先确认宿主确实被读取过。 */
  const read = (i: number, v: WorkspaceView | null) => {
    assert.ok(reads[i], `the host was asked for the current workspace ${i + 1} time(s)`);
    reads[i](v);
  };
  /** 第 i 次打开的结局；先确认确实请求了宿主打开。 */
  const opened = (i: number) => {
    assert.ok(opens[i], `the host was asked to open ${i + 1} time(s)`);
    return opens[i];
  };
  return { bench, reads, opens, states, errors, last, read, opened };
}

const tick = () => new Promise((r) => setImmediate(r));

test('workbench startup receives a folder forwarded before its window started listening', async () => {
  const responses: OpenWorkspace[] = [openedOutcome(b, true)];
  const renders: WorkbenchState[] = [];
  const adapter = {
    current: async () => a,
    open: async (): Promise<OpenWorkspace> => {
      throw new Error('no second file panel is needed');
    },
    takeRequested: async () => responses.shift() ?? null,
  };
  const bench = followWorkbench(
    adapter,
    (state) => renders.push(state),
    (error) => {
      throw error;
    },
  );
  await bench.refresh();

  assert.equal(renders.at(-1)?.current, b, 'the first window did not consume the forwarded folder');
  assert.match(renders.at(-1)?.notice?.text ?? '', /已登记.*\/work\/b/);
});

test('a forwarded folder waits for the open panel and becomes current after it closes', async () => {
  const panel = Promise.withResolvers<OpenWorkspace>();
  const renders: WorkbenchState[] = [];
  let forwarded: OpenWorkspace | null = openedOutcome(b, true);
  let reads = 0;
  const bench = followWorkbench(
    {
      current: async () => a,
      open: () => panel.promise,
      takeRequested: async () => {
        reads += 1;
        const next = forwarded;
        forwarded = null;
        return next;
      },
    },
    (state) => renders.push(state),
    (error) => {
      throw error;
    },
  );
  const opening = bench.open();
  await bench.receive();
  assert.equal(reads, 0, 'the host should not attempt to open while the panel holds its opening gate');
  panel.resolve(openedOutcome(a, false));
  await opening;
  assert.equal(renders.at(-1)?.current, b);
  assert.equal(renders.at(-1)?.opening, false);
});

test('an opened folder becomes the current workspace and the notice says whether it was registered before', async () => {
  const h = host();
  const loading = h.bench.refresh();
  h.read(0, a);
  await loading;
  assert.equal(h.last()?.current, a);

  const opening = h.bench.open();
  assert.equal(h.last()?.opening, true);
  h.opened(0).resolve(openedOutcome(b, false));
  await opening;
  assert.equal(h.last()?.current, b);
  assert.equal(h.last()?.opening, false);
  assert.equal(h.last()?.notice?.tone, 'ok');
  assert.match(h.last()?.notice?.text ?? '', /\/work\/b/);
  assert.match(h.last()?.notice?.text ?? '', /新登记/);

  const again = h.bench.open();
  h.opened(1).resolve(openedOutcome(a, true));
  await again;
  assert.equal(h.last()?.current, a);
  assert.match(h.last()?.notice?.text ?? '', /已登记/);
});

test('openNotice displays host-provided switch and unarchive notices verbatim and falls back to Q2 restore copy', () => {
  assert.deepEqual(openNotice(openedOutcome(a, true, { notice: '已切换到所属项目 a' })), {
    tone: 'ok',
    text: '已切换到所属项目 a',
  });
  assert.deepEqual(openNotice(openedOutcome(a, true, { unarchived: true, notice: '已从归档恢复项目 a' })), {
    tone: 'ok',
    text: '已从归档恢复项目 a',
  });
  assert.deepEqual(openNotice(openedOutcome(a, true, { unarchived: true, notice: null })), {
    tone: 'ok',
    text: '已从归档恢复项目 a',
  });
});

test('cancelling keeps the current workspace and leaves no earlier success notice behind', async () => {
  const h = host();
  const first = h.bench.open();
  h.opened(0).resolve(openedOutcome(a, false));
  await first;
  assert.ok(h.last()?.notice);

  const cancelled = h.bench.open();
  h.opened(1).resolve({ outcome: 'cancelled' });
  await cancelled;

  assert.equal(h.last()?.current, a);
  assert.equal(h.last()?.notice, undefined);
  assert.equal(h.last()?.opening, false);
});

test('a refusal keeps the current workspace and replaces the earlier success with the reason', async () => {
  const h = host();
  const first = h.bench.open();
  h.opened(0).resolve(openedOutcome(a, false));
  await first;

  const refused = h.bench.open();
  assert.equal(h.last()?.notice, undefined, 'the old success is gone while the panel is up');
  h.opened(1).resolve({
    outcome: 'notOpened',
    selected: '/work/link',
    resolved: '/Users/me',
    reason: { kind: 'homeDirectory' },
  });
  await refused;

  assert.equal(h.last()?.current, a);
  const notice = h.last()?.notice;
  assert.equal(notice?.tone, 'err');
  assert.match(notice?.text ?? '', /主目录/);
  assert.match(notice?.text ?? '', /\/work\/link/);
  assert.match(notice?.text ?? '', /\/Users\/me/);
  assert.doesNotMatch(notice?.text ?? '', /已打开/);
});

test('a read started before an open never replaces the folder that open just made current', async () => {
  const h = host();
  const stale = h.bench.refresh();
  const opening = h.bench.open();
  h.opened(0).resolve(openedOutcome(b, false));
  await opening;

  h.read(0, a);
  await stale;

  assert.equal(h.last()?.current, b);
  assert.ok(h.states.every((s) => s.current !== a));
});

test('a second open is not started while one is in flight', async () => {
  const h = host();
  const first = h.bench.open();
  const second = h.bench.open();
  await tick();

  assert.equal(h.opens.length, 1);
  h.opened(0).resolve({ outcome: 'cancelled' });
  await Promise.all([first, second]);
});

test('a host that cannot open is shown as an error and the current workspace stays', async () => {
  const h = host();
  const loading = h.bench.refresh();
  h.read(0, a);
  await loading;

  const failed = h.bench.open();
  h.opened(0).reject('ipc down');
  await failed;

  assert.equal(h.last()?.current, a);
  assert.equal(h.last()?.notice?.tone, 'err');
  assert.match(h.last()?.notice?.text ?? '', /ipc down/);
  assert.equal(h.last()?.opening, false);
});

test('a failed read is reported and does not invent a current workspace', async () => {
  const h = host();
  const failing = followWorkbench(
    { current: () => Promise.reject(new Error('locked')), open: () => Promise.reject(new Error('x')) },
    (s) => h.states.push(s),
    (e) => h.errors.push(e),
  );
  await failing.refresh();

  assert.equal(h.errors.length, 1);
  assert.ok(h.states.every((s) => s.current === undefined));
});

const unavailable = (problem: DirectoryProblem) => describeDirectory({ state: 'unavailable', problem });

test('an available folder is shown with whether it is empty', () => {
  assert.deepEqual(describeDirectory({ state: 'available', empty: true }), {
    tone: 'ok',
    label: '可用',
    detail: '空文件夹',
  });
  assert.equal(describeDirectory({ state: 'available', empty: false }).detail, '文件夹非空');
});

test('an unavailable folder says why, keeps the OS error and states that new runs are blocked', () => {
  const missing = unavailable({ kind: 'missing', detail: 'No such file or directory (os error 2)' });
  assert.equal(missing.tone, 'err');
  assert.equal(missing.label, '目录不可用');
  assert.match(missing.detail, /移动|删除|未挂载/);
  assert.match(missing.detail, /os error 2/);
  assert.match(missing.detail, /新 Run 已阻止/);
  assert.match(missing.detail, /历史/);

  const moved = unavailable({ kind: 'moved', nowAt: '/elsewhere' });
  assert.equal(moved.label, '目录不可用');
  assert.match(moved.detail, /\/elsewhere/);

  assert.match(unavailable({ kind: 'notADirectory' }).detail, /不是文件夹/);
  assert.match(unavailable({ kind: 'unreadable', detail: 'Input/output error (os error 5)' }).detail, /os error 5/);
});

test('a different folder at the registered path, or a record without its folder identity, is not taken as the registered folder', () => {
  const replaced = unavailable({ kind: 'replaced' });
  assert.equal(replaced.label, '目录不可用');
  assert.match(replaced.detail, /另一个文件夹/);
  assert.match(replaced.detail, /新的 Workspace/);
  assert.match(replaced.detail, /新 Run 已阻止/);

  const unverified = unavailable({ kind: 'unverified' });
  assert.equal(unverified.label, '目录不可用');
  assert.match(unverified.detail, /无法确认/);
  assert.match(unverified.detail, /新的 Workspace/);
});

test('a macOS refusal points to the privacy settings while a file permission failure is not called one', () => {
  const tcc = unavailable({ kind: 'osDenied', detail: 'Operation not permitted (os error 1)' });
  assert.equal(tcc.label, '权限不足');
  assert.match(tcc.detail, /macOS 未允许 durio 访问此文件夹/);
  assert.match(tcc.detail, /os error 1/);
  assert.match(tcc.detail, /隐私与安全性/);

  const posix = unavailable({ kind: 'permissionDenied', detail: 'Permission denied (os error 13)' });
  assert.equal(posix.label, '目录不可用');
  assert.match(posix.detail, /os error 13/);
  assert.doesNotMatch(posix.detail, /macOS 未允许|隐私与安全性/);
});

test('every reason a folder was not opened has its own message', () => {
  const reasons: Array<[NotOpenedReason, RegExp]> = [
    [{ kind: 'rootVolume' }, /根卷/],
    [{ kind: 'homeDirectory' }, /主目录/],
    [{ kind: 'systemDirectory' }, /系统目录/],
    [{ kind: 'controlData' }, /应用数据区|凭证库/],
    [{ kind: 'directory', problem: { kind: 'notADirectory' } }, /不是文件夹/],
    [{ kind: 'directory', problem: { kind: 'osDenied', detail: 'e1' } }, /macOS 未允许.*e1/],
    [{ kind: 'unidentifiableVolume', fileSystem: 'exfat' }, /exfat.*无法可靠识别.*APFS.*Mac OS 扩展/],
    [{ kind: 'invalidPath' }, /路径无效/],
    [{ kind: 'store', detail: 'disk I/O error' }, /核心库.*disk I\/O error/],
    [{ kind: 'panelFailed', detail: 'no window' }, /系统面板.*no window/],
    [{ kind: 'busy' }, /还没有结束/],
  ];
  const texts = reasons.map(([reason, expected]) => {
    const notice = openNotice({ outcome: 'notOpened', selected: '/x', resolved: null, reason });
    assert.equal(notice?.tone, 'err', reason.kind);
    assert.match(notice?.text ?? '', expected, reason.kind);
    return notice?.text;
  });
  assert.equal(new Set(texts).size, texts.length);
  assert.equal(openNotice({ outcome: 'cancelled' }), undefined);
});

test('the current-workspace area shows readable project and directory names without exposing internal UUIDs', () => {
  assert.deepEqual(currentView(undefined), { shown: false, message: '正在读取当前 Workspace…' });
  const none = currentView(null);
  assert.equal(none.shown, false);
  assert.match(none.shown ? '' : none.message, /尚未打开文件夹/);

  const ws = view('01950000-0000-7000-8000-000000000001', '/work/app', false);
  const project = { ...projectFor(ws), id: '01950000-0000-7000-8000-000000000002', name: 'Durio App' };
  const shown = currentView(ws, project);
  assert.ok(shown.shown);
  assert.equal(shown.root, '/work/app');
  assert.deepEqual(shown.status, { tone: 'ok', label: '可用', detail: '文件夹非空' });
  assert.deepEqual(shown.facts, [
    ['项目', 'Durio App'],
    ['工作目录', 'app'],
    ['登记于', new Date(1).toLocaleString('zh-CN')],
  ]);
  const serialized = JSON.stringify(shown);
  assert.doesNotMatch(serialized, /01950000-0000-7000-8000-000000000001/, 'workspace.id must not be shown');
  assert.doesNotMatch(serialized, /01950000-0000-7000-8000-000000000002/, 'projectId must not be shown');

  const withoutProject = currentView(ws);
  assert.ok(withoutProject.shown);
  assert.deepEqual(withoutProject.facts, [
    ['工作目录', 'app'],
    ['登记于', new Date(1).toLocaleString('zh-CN')],
  ]);
});

test('the workbench panel disables the button while opening and shows only the latest notice and error', () => {
  const idle = workbenchPanel({ current: null, opening: false }, undefined);
  assert.deepEqual(idle.button, { label: '打开文件夹…', disabled: false });
  assert.deepEqual(idle.notice, { text: '', className: 'text-ok' });
  assert.equal(idle.error, '');
  assert.equal(idle.current.shown, false);

  const busy = workbenchPanel({ current: a, opening: true }, '无法读取当前 Workspace：x');
  assert.deepEqual(busy.button, { label: '正在选择…', disabled: true });
  assert.equal(busy.error, '无法读取当前 Workspace：x');
  assert.equal(busy.current.shown, true);

  const refused = workbenchPanel(
    { current: a, opening: false, notice: { tone: 'err', text: '没有打开：x' } },
    undefined,
  );
  assert.deepEqual(refused.notice, { text: '没有打开：x', className: 'text-err' });
  const done = workbenchPanel({ current: a, opening: false, notice: { tone: 'ok', text: '已打开' } }, undefined);
  assert.deepEqual(done.notice, { text: '已打开', className: 'text-ok' });
});

test('a refusal names the chosen path, and where it really is only when that differs', () => {
  const text = (selected: string | null, resolved: string | null) =>
    openNotice({ outcome: 'notOpened', selected, resolved, reason: { kind: 'busy' } })?.text;

  assert.equal(text(null, null), '没有打开：上一次打开文件夹还没有结束。');
  assert.equal(text('/work/a', null), '没有打开 /work/a：上一次打开文件夹还没有结束。');
  assert.equal(text('/work/a', '/work/a'), '没有打开 /work/a：上一次打开文件夹还没有结束。');
  assert.equal(
    text('/work/link', '/Users/me'),
    '没有打开 /work/link，实际位置 /Users/me：上一次打开文件夹还没有结束。',
  );
});
