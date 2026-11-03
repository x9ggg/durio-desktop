import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  RegisterToolchain,
  ToolCandidate,
  ToolKind,
  ToolProblem,
  ToolchainDiscovery,
  ToolchainView,
} from '@durio/protocol';
import {
  candidateFacts,
  commandLineToolsText,
  describeCheck,
  executionFacts,
  followToolchain,
  INSTALL_GUIDE,
  loginPathText,
  problemText,
  reasonText,
  toolchainPanel,
  toolchainSummary,
  type ToolchainState,
} from './toolchainView.ts';

const candidate = (kind: ToolKind, command: string): ToolCandidate => ({
  kind,
  command,
  realPath: `${command}.real`,
  identity: 'id',
  source: 'homebrew',
  resources: [{ path: '/opt/homebrew', identity: 'dir' }],
});
const node = candidate('node', '/opt/homebrew/bin/node');
const nvmNode = candidate('node', '/Users/u/.nvm/versions/node/v24/bin/node');
const npm = candidate('npm', '/opt/homebrew/bin/npm');
const pnpm = candidate('pnpm', '/opt/homebrew/bin/pnpm');

const discovery = (candidates: ToolCandidate[], missing: ToolKind[] = []): ToolchainDiscovery => ({
  loginPath: { outcome: 'read', shell: '/bin/zsh', entries: ['/opt/homebrew/bin', '/usr/bin'] },
  candidates,
  unusable: [],
  missing,
});

const basis = {
  path: ['/opt/homebrew/bin', '/usr/bin'],
  readOnly: ['/opt/homebrew'],
  writable: [],
  machServices: ['com.apple.trustd.agent'],
  env: [['COREPACK_HOME', '/exec/home/.cache/node/corepack']] as Array<[string, string]>,
};

const registered = (tools: Array<[ToolCandidate, ToolchainView['tools'][number]['check']]>): ToolchainView => ({
  tools: tools.map(([registered, check]) => ({ registered, registeredAt: 1, check })),
  commandLineTools: { state: 'present', root: '/Library/Developer/CommandLineTools' },
  execution: tools.length > 0 && tools.every(([, check]) => check.state === 'matches') ? basis : null,
});

// ---- 展示规则 ----

test('a registered tool that matches is described by its path and identity, never as having run', () => {
  const shown = describeCheck({ state: 'matches' });

  assert.equal(shown.tone, 'ok');
  assert.equal(shown.label, '与登记一致');
  assert.match(shown.detail, /尚未在受限环境中运行/);
  assert.doesNotMatch(`${shown.label}${shown.detail}`, /可用|成功|正常|已运行/);
});

test('a missing, changed or unusable tool is an error that says what happened', () => {
  const missing = describeCheck({
    state: 'problem',
    problem: { kind: 'missing', detail: 'No such file (os error 2)' },
  });
  const moved = describeCheck({
    state: 'problem',
    problem: { kind: 'moved', nowAt: '/opt/homebrew/Cellar/node/27/bin/node' },
  });
  const replacedDir = describeCheck({ state: 'problem', problem: { kind: 'resourceReplaced', path: '/nvm/v24' } });
  const notExecutable = describeCheck({ state: 'problem', problem: { kind: 'notExecutable' } });

  assert.deepEqual(
    [missing, moved, replacedDir, notExecutable].map((s) => [s.tone, s.label]),
    [
      ['err', '缺失'],
      ['err', '已变化'],
      ['err', '已变化'],
      ['err', '不可用'],
    ],
  );
  assert.match(missing.detail, /No such file \(os error 2\)/);
  assert.match(moved.detail, /\/opt\/homebrew\/Cellar\/node\/27\/bin\/node/);
  assert.match(replacedDir.detail, /\/nvm\/v24/);
});

test('every problem has its own explanation and keeps the facts it carries', () => {
  const problems: ToolProblem[] = [
    { kind: 'missing', detail: 'D1' },
    { kind: 'notExecutable' },
    { kind: 'unreadable', detail: 'D2' },
    { kind: 'unidentifiableVolume', fileSystem: 'exfat' },
    { kind: 'bundledRuntime', root: '/app/sidecars/node' },
    { kind: 'broadResource', path: '/Users/u' },
    { kind: 'moved', nowAt: '/new' },
    { kind: 'replaced' },
    { kind: 'modified' },
    { kind: 'resourceReplaced', path: '/swapped' },
  ];

  const texts = problems.map(problemText);

  assert.equal(new Set(texts).size, problems.length);
  for (const [fact, at] of [
    ['D1', 0],
    ['D2', 2],
    ['exfat', 3],
    ['/new', 6],
    ['/swapped', 9],
  ] as const) {
    assert.ok(texts[at]!.includes(fact), `${texts[at]} keeps ${fact}`);
  }
  assert.match(texts[4]!, /\/app\/sidecars\/node.*只供 durio 自身使用/);
  assert.match(texts[5]!, /\/Users\/u.*范围过宽/);
});

test('the summary follows only this readback: an earlier match does not hide a missing tool', () => {
  const before = registered([
    [node, { state: 'matches' }],
    [npm, { state: 'matches' }],
  ]);
  const after = registered([
    [node, { state: 'problem', problem: { kind: 'missing', detail: 'gone' } }],
    [npm, { state: 'matches' }],
  ]);

  assert.deepEqual(toolchainSummary(registered([])), {
    tone: 'active',
    label: '尚未登记',
    detail: '发现并确认 Node 与包管理器后，项目命令才有工具链。',
  });
  assert.equal(toolchainSummary(before).label, '已登记');
  assert.match(toolchainSummary(before).detail, /功能核对尚未执行/);
  assert.equal(toolchainSummary(after).tone, 'err');
  assert.equal(toolchainSummary(after).label, '工具链不可用');
});

test('the execution basis is shown as it will be used', () => {
  assert.deepEqual(executionFacts(basis), [
    ['PATH', '/opt/homebrew/bin:/usr/bin'],
    ['只读执行', '/opt/homebrew'],
    ['另可写', '无'],
    ['平台服务', 'com.apple.trustd.agent'],
    ['环境', 'COREPACK_HOME=/exec/home/.cache/node/corepack'],
  ]);
  assert.equal(
    executionFacts({ ...basis, writable: ['/private/tmp/pnpm-locks-501'] })[2]![1],
    '/private/tmp/pnpm-locks-501',
  );
});

test('a tool is shown with its command, real file, source, read-only directories and identity', () => {
  assert.deepEqual(
    candidateFacts({
      ...nvmNode,
      source: 'nvm',
      resources: [
        { path: '/a', identity: 'x' },
        { path: '/b', identity: 'y' },
      ],
    }),
    [
      ['命令', nvmNode.command],
      ['实际文件', `${nvmNode.command}.real`],
      ['来源', 'nvm'],
      ['只读目录', '/a，/b'],
      ['身份', 'id'],
    ],
  );
});

test('command line tools are named when present and come with guidance when missing', () => {
  assert.deepEqual(commandLineToolsText({ state: 'present', root: '/clt' }), {
    tone: 'ok',
    text: 'Command Line Tools：/clt（git 与编译器使用其中的实际程序）',
  });
  assert.deepEqual(commandLineToolsText({ state: 'missing', root: '/clt' }), {
    tone: 'active',
    text: '未找到 Command Line Tools（/clt）：需要 git 或编译器时请自行运行 xcode-select --install。',
  });
});

test('a missing tool comes with install guidance and durio does not install it', () => {
  for (const kind of ['node', 'npm', 'pnpm'] as const) {
    assert.match(INSTALL_GUIDE[kind], /未找到/);
    assert.match(INSTALL_GUIDE[kind], /重新发现/);
  }
  assert.match(INSTALL_GUIDE.node, /自行安装/);
});

test('the login shell probe is reported whether it worked or not', () => {
  const failed = loginPathText({
    ...discovery([]),
    loginPath: { outcome: 'failed', shell: '/bin/zsh', detail: '登录 shell 10 s 内没有报告 PATH，已终止' },
  });
  const noAccount = loginPathText({
    ...discovery([]),
    loginPath: { outcome: 'failed', shell: '', detail: '账户记录中没有当前用户的登录 shell' },
  });

  assert.deepEqual(loginPathText(discovery([])), {
    tone: 'ok',
    text: '登录 shell /bin/zsh 的 PATH 共 2 项，另搜索了已知安装位置。',
  });
  assert.deepEqual(failed, {
    tone: 'err',
    text: '登录 shell /bin/zsh 探测失败（登录 shell 10 s 内没有报告 PATH，已终止）；仍搜索了已知安装位置。',
  });
  assert.equal(noAccount.text, '登录 shell 探测失败（账户记录中没有当前用户的登录 shell）；仍搜索了已知安装位置。');
});

test('each refusal of a selection says why', () => {
  assert.equal(reasonText({ kind: 'duplicateKind', tool: 'node' }), 'Node 只能选一个。');
  assert.match(
    reasonText({ kind: 'changed', command: '/opt/homebrew/bin/node' }),
    /\/opt\/homebrew\/bin\/node.*重新发现/,
  );
  assert.match(
    reasonText({ kind: 'unusable', command: '/x/pnpm', problem: { kind: 'missing', detail: 'gone' } }),
    /\/x\/pnpm.*gone/,
  );
  assert.match(reasonText({ kind: 'store', detail: 'disk full' }), /登记保持原样.*disk full/);
});

test('the panel disables discovery while busy, shows only the latest notice, and no discovery before one', () => {
  const idle = toolchainPanel({ view: undefined, selection: [], busy: false });
  assert.deepEqual(idle.discover, { label: '发现工具链', disabled: false });
  assert.deepEqual(idle.notice, { text: '', className: 'text-ok' });
  assert.equal(idle.discovery, undefined);

  const busy = toolchainPanel({
    view: undefined,
    selection: [],
    busy: true,
    notice: { tone: 'err', text: '无法发现工具链：x' },
  });
  assert.deepEqual(busy.discover, { label: '请稍候…', disabled: true });
  assert.deepEqual(busy.notice, { text: '无法发现工具链：x', className: 'text-err' });
  const done = toolchainPanel({ view: undefined, selection: [], busy: false, notice: { tone: 'ok', text: '已登记' } });
  assert.deepEqual(done.notice, { text: '已登记', className: 'text-ok' });
});

test('a discovery can be confirmed only with a complete selection and while nothing else is running', () => {
  const found = discovery([node, npm]);
  const shown = (selection: string[], busy: boolean) =>
    toolchainPanel({ view: undefined, discovery: found, selection, busy }).discovery;

  const none = shown([], false);
  assert.equal(none?.discovery, found);
  assert.deepEqual(none?.selection, []);
  assert.deepEqual(none?.probe, {
    text: '登录 shell /bin/zsh 的 PATH 共 2 项，另搜索了已知安装位置。',
    className: 'text-ok',
  });
  assert.deepEqual(none?.confirm, { disabled: true, problem: '请选择一个 Node。' });
  assert.deepEqual(shown([node.command], false)?.selection, [node.command]);
  assert.deepEqual(shown([node.command], false)?.confirm, {
    disabled: true,
    problem: reasonText({ kind: 'noPackageManager' }),
  });
  assert.deepEqual(shown([node.command, npm.command], false)?.confirm, { disabled: false, problem: '' });
  assert.deepEqual(shown([node.command, npm.command], true)?.confirm, { disabled: true, problem: '' });

  const failed = toolchainPanel({
    view: undefined,
    discovery: { ...found, loginPath: { outcome: 'failed', shell: '', detail: 'x' } },
    selection: [],
    busy: false,
  });
  assert.equal(failed.discovery?.probe.className, 'text-err');
});

// ---- 读取、发现与确认 ----

/** 宿主替身：每次调用交出一个由测试决定何时、以什么结果完成的 Promise。 */
function fake() {
  const reads: Array<(v: ToolchainView) => void> = [];
  const discoveries: Array<(d: ToolchainDiscovery) => void> = [];
  const registrations: Array<{ selection: ToolCandidate[]; resolve: (o: RegisterToolchain) => void }> = [];
  const states: ToolchainState[] = [];
  const panel = followToolchain(
    {
      status: () => new Promise((resolve) => reads.push(resolve)),
      discover: () => new Promise((resolve) => discoveries.push(resolve)),
      register: (selection) => new Promise((resolve) => registrations.push({ selection, resolve })),
    },
    (s) => states.push(s),
    () => {},
  );
  const last = () => states.at(-1)!;
  const tick = () => new Promise((resolve) => setImmediate(resolve));
  /** 第 i 次读取以 v 完成；先确认宿主确实被读取过。 */
  const read = (i: number, v: ToolchainView) => {
    assert.ok(reads[i], `the host was asked for the toolchain ${i + 1} time(s)`);
    reads[i](v);
  };
  /** 第 i 次发现以 d 完成；先确认确实请求了宿主发现。 */
  const discovered = (i: number, d: ToolchainDiscovery) => {
    assert.ok(discoveries[i], `the host was asked to discover ${i + 1} time(s)`);
    discoveries[i](d);
  };
  return { panel, discoveries, registrations, last, tick, read, discovered };
}

test('only one tool of each kind can be chosen and choosing again unchooses it', async () => {
  const { panel, discovered, last, tick } = fake();
  const done = panel.discover();
  discovered(0, discovery([node, nvmNode, npm, pnpm]));
  await done;

  panel.toggle(node.command);
  panel.toggle(npm.command);
  panel.toggle(nvmNode.command);
  panel.toggle(pnpm.command);
  panel.toggle(npm.command);
  panel.toggle('/not/a/candidate');
  await tick();

  assert.deepEqual(last().selection, [nvmNode.command, pnpm.command]);
});

test('before any discovery nothing can be chosen and confirming only asks for a Node', async () => {
  const { panel, registrations, last, tick } = fake();

  panel.toggle(node.command);
  await tick();
  await panel.register();

  assert.equal(registrations.length, 0);
  assert.deepEqual(last(), {
    view: undefined,
    selection: [],
    busy: false,
    notice: { tone: 'err', text: '请选择一个 Node。' },
  });
});

test('an incomplete selection is refused without asking the host', async () => {
  const { panel, discovered, registrations, last } = fake();
  const done = panel.discover();
  discovered(0, discovery([node, npm]));
  await done;

  await panel.register();
  const noNode = last().notice;
  panel.toggle(node.command);
  await panel.register();
  const noManager = last().notice;

  assert.equal(registrations.length, 0);
  assert.deepEqual(noNode, { tone: 'err', text: '请选择一个 Node。' });
  assert.deepEqual(noManager, { tone: 'err', text: '请至少选择一个包管理器（npm 或 pnpm）。' });
});

test('a confirmed selection is sent as discovered and the host readback replaces the view', async () => {
  const { panel, read, discovered, registrations, last } = fake();
  const refreshed = panel.refresh();
  read(0, registered([]));
  await refreshed;
  const found = panel.discover();
  discovered(0, discovery([node, npm, pnpm]));
  await found;
  panel.toggle(pnpm.command);
  panel.toggle(node.command);

  const done = panel.register();
  assert.equal(last().busy, true);
  assert.ok(registrations[0], 'the host was asked to register');
  assert.deepEqual(registrations[0].selection, [node, pnpm]);
  const toolchain = registered([
    [node, { state: 'matches' }],
    [pnpm, { state: 'matches' }],
  ]);
  registrations[0].resolve({ outcome: 'registered', toolchain });
  await done;

  assert.deepEqual(last(), {
    view: toolchain,
    discovery: undefined,
    selection: [],
    busy: false,
    notice: { tone: 'ok', text: '已登记所选工具链。' },
  });
});

test('a refused confirmation keeps the registration shown and the choices made', async () => {
  const { panel, read, discovered, registrations, last } = fake();
  const before = registered([
    [node, { state: 'matches' }],
    [npm, { state: 'matches' }],
  ]);
  const refreshed = panel.refresh();
  read(0, before);
  await refreshed;
  const found = panel.discover();
  discovered(0, discovery([nvmNode, npm]));
  await found;
  panel.toggle(nvmNode.command);
  panel.toggle(npm.command);

  const done = panel.register();
  registrations[0]!.resolve({ outcome: 'notRegistered', reason: { kind: 'changed', command: nvmNode.command } });
  await done;

  assert.equal(last().view, before);
  assert.deepEqual(last().selection, [nvmNode.command, npm.command]);
  assert.equal(last().notice?.tone, 'err');
  assert.match(last().notice!.text, /^没有登记：.*\/\.nvm\/versions\/node\/v24\/bin\/node 在发现之后已变化/);
});

test('a status read started before a confirmation never replaces what the host just registered', async () => {
  const { panel, read, discovered, registrations, last } = fake();
  const stale = panel.refresh();
  const found = panel.discover();
  discovered(0, discovery([node, npm]));
  await found;
  panel.toggle(node.command);
  panel.toggle(npm.command);
  const done = panel.register();
  const toolchain = registered([
    [node, { state: 'matches' }],
    [npm, { state: 'matches' }],
  ]);
  registrations[0]!.resolve({ outcome: 'registered', toolchain });
  await done;

  read(0, registered([]));
  await stale;

  assert.equal(last().view, toolchain);
});

test('a host failure while discovering is shown and the panel is usable again', async () => {
  const states: ToolchainState[] = [];
  let calls = 0;
  const panel = followToolchain(
    {
      status: async () => registered([]),
      discover: async () => {
        calls += 1;
        throw new Error('ipc down');
      },
      register: async () => ({ outcome: 'notRegistered', reason: { kind: 'noNode' } }),
    },
    (s) => states.push(s),
    () => {},
  );

  await panel.discover();
  await panel.discover();

  assert.equal(calls, 2);
  assert.deepEqual(states.at(-1)?.notice, { tone: 'err', text: '无法发现工具链：Error: ipc down' });
  assert.equal(states.at(-1)?.busy, false);
});

test('a second discovery while one is running is not started', async () => {
  const { panel, discoveries, discovered, last } = fake();
  const first = panel.discover();
  void panel.discover();
  discovered(0, discovery([node]));
  await first;

  assert.equal(discoveries.length, 1);
  assert.deepEqual(last().discovery?.candidates, [node]);
});
