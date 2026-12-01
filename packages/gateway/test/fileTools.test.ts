// 票 61：Pi 的文件工具经宿主执行。read／write／edit／ls 用 Pi 自己的工具逻辑，文件动作经 Operations 一步一步交给宿主；
// grep／find 换成宿主工具。这里用真实 Pi SDK 对假上游运行，宿主替身在内存里应答每一步（不碰磁盘、不执行命令）。
import { strict as assert } from 'node:assert';
import { mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { test } from 'node:test';
import type { FileOp, GatewayFrame, RuleInjection, RunEvent, ToolExecResult, ToolOutputRef } from '@durio/protocol';
import { startFakeModel } from '../../../scripts/fake-upstream/fake-model.mjs';
import { createReadToolDefinition } from '@earendil-works/pi-coding-agent';
import { formatRuleBlock, hostFileTools, readView, resolveLikePi } from '../src/fileTools.ts';
import { waiterKey, type ToolWaiters } from '../src/hostCall.ts';
import { createPiRuns } from '../src/piRuns.ts';
import { runStream } from '../src/runEvents.ts';
import { OUTPUT_TOKEN, refOf, startOutputHost } from './fakeOutputHost.ts';
import { KEY, LIMITS, NO_CONTEXT, dirs, eventsOf, runOnce, type HostReply } from './piHarness.ts';

type FileStep = Extract<RunEvent, { type: 'fileOpRequested' }>;

const steps = (events: RunEvent[]) => events.filter((e): e is FileStep => e.type === 'fileOpRequested');

type Refuse = (step: FileStep, put: (text: string) => ToolOutputRef) => ToolExecResult | undefined;

/**
 * 宿主替身：Workspace 的文件只在内存里（相对路径 → 内容）。按宿主的约定应答：成功为退出码 0 与内容，失败为非 0 退出码
 * 与说明；`refuse` 可以改写某一步的应答。bash 回复假工具链的输出与 127（缺少 pnpm）。
 */
function memoryHost(files: Map<string, string>, refuse?: Refuse): HostReply {
  return (request, put, root) => {
    const exited = (exitCode: number, text: string): ToolExecResult => ({
      kind: 'exited',
      exitCode,
      output: put(text),
    });
    if (request.type === 'toolExecRequested') {
      return exited(127, 'SYNTHETIC_NODE app/greet.js\nbash: pnpm: command not found\n');
    }
    if (request.type === 'serviceRequested') return exited(1, 'no dev server in this host\n');
    const refused = refuse?.(request, put);
    if (refused) return refused;
    const op = request.op;
    switch (op.kind) {
      case 'read': {
        const text = files.get(relative(root, op.path));
        return text === undefined ? exited(1, `cat: ${op.path}: No such file or directory\n`) : exited(0, text);
      }
      case 'write':
        files.set(relative(root, op.path), op.content);
        return exited(0, '');
      case 'list': {
        const dir = relative(root, op.path);
        const names = [...files.keys()].filter((p) => p.startsWith(`${dir}/`)).map((p) => p.slice(dir.length + 1));
        return exited(0, names.map((n) => `${n}\n`).join(''));
      }
      case 'grep': {
        const lines = [...files].flatMap(([p, text]) =>
          text
            .split('\n')
            .flatMap((line, i) => (line.includes(op.pattern) ? [`${join(root, p)}:${i + 1}:${line}`] : [])),
        );
        return lines.length ? exited(0, `${lines.join('\n')}\n`) : exited(1, '');
      }
      case 'find':
        return exited(0, [...files.keys()].filter((p) => p.endsWith('.js')).join('\n'));
      case 'abandon':
        return { kind: 'failed', detail: 'ended without a write' };
    }
  };
}

const runFiles = (input: string, files = new Map<string, string>(), refuse?: Refuse) =>
  runOnce(input, memoryHost(files, refuse));

const call = (scenario: string) => ({
  callId: `call_synthetic_${scenario}|fc_synthetic_1`,
  modelCallId: `call_synthetic_${scenario}`,
});

test('Pi builds and changes a small project one host step at a time and goes on from each actual result', async () => {
  const files = new Map<string, string>();
  const { events, requests, home } = await runFiles('durio-fake:files-project', files);

  const tools = (JSON.parse(requests[0]!.body).tools as { name: string }[]).map((t) => t.name).sort();
  assert.deepEqual(
    tools,
    ['bash', 'dev_server', 'edit', 'find', 'grep', 'ls', 'read', 'write'],
    'exactly the enabled tools',
  );
  const seen = steps(events).map(({ callId, modelCallId, tool, step, last, op }) => {
    const { kind, ...rest } = op;
    const path = 'path' in rest ? relative(home, rest.path) : undefined;
    return { callId, modelCallId, tool, step, last, kind, path };
  });
  assert.deepEqual(seen, [
    { ...call('files-project'), tool: 'write', step: 0, last: true, kind: 'write', path: 'app/greet.js' },
    { ...call('files-edit'), tool: 'edit', step: 0, last: false, kind: 'read', path: 'app/greet.js' },
    { ...call('files-edit'), tool: 'edit', step: 1, last: true, kind: 'write', path: 'app/greet.js' },
    { ...call('files-read'), tool: 'read', step: 0, last: true, kind: 'read', path: 'app/greet.js' },
    { ...call('files-ls'), tool: 'ls', step: 0, last: true, kind: 'list', path: 'app' },
    { ...call('files-grep'), tool: 'grep', step: 0, last: true, kind: 'grep', path: 'app' },
    { ...call('files-find'), tool: 'find', step: 0, last: true, kind: 'find', path: '' },
  ]);
  const grep = steps(events).find((s) => s.tool === 'grep')!.op;
  assert.deepEqual(grep, {
    kind: 'grep',
    pattern: 'Hi',
    path: join(home, 'app'),
    glob: null,
    ignoreCase: false,
    literal: false,
    context: 0,
    limit: 100,
  });
  assert.deepEqual(steps(events).find((s) => s.tool === 'find')!.op, {
    kind: 'find',
    pattern: '*.js',
    path: home,
    limit: 1000,
  });
  // biome-ignore lint/suspicious/noTemplateCurlyInString: asserts literal JS template source written to fixture file
  assert.equal(files.get('app/greet.js'), 'export const greet = (name) => `Hi, ${name}!`;\n', 'edit wrote Pi’s result');
  assert.ok(
    events.some((e) => e.type === 'toolExecRequested'),
    'bash is still handed to the host',
  );
  assert.deepEqual(readdirSync(home), [], 'the Gateway itself wrote nothing');
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_PROJECT_DONE' },
  });
});

test('an edit whose text is not in the file ends its call without a write and Pi gets the reason', async () => {
  const files = new Map([['durio-marker.txt', 'DURIO_WORKSPACE_MARKER\n']]);
  const { events, requests } = await runFiles('durio-fake:edit-unmatched', files);

  const seen = steps(events).map(({ step, last, op }) => [step, last, op.kind]);
  assert.deepEqual(seen, [
    [0, false, 'read'],
    [1, true, 'abandon'],
  ]);
  const abandon = steps(events).at(-1)!.op;
  assert.ok(abandon.kind === 'abandon' && /Could not find/.test(abandon.detail), JSON.stringify(abandon));
  assert.equal(files.get('durio-marker.txt'), 'DURIO_WORKSPACE_MARKER\n');
  assert.match(requests[1]!.toolResult!.output, /Could not find/);
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_UNMATCHED_SEEN' },
  });
});

test('a write the host refuses and a step the host fails both reach Pi as the failed result of that call', async () => {
  const conflict = await runFiles(
    'durio-fake:edit-conflict',
    new Map([['durio-marker.txt', 'DURIO_WORKSPACE_MARKER\n']]),
    (step, put) =>
      step.op.kind === 'write'
        ? {
            kind: 'exited',
            exitCode: 75,
            output: put(`durio: ${step.op.path} changed since it was read; not written\n`),
          }
        : undefined,
  );
  assert.match(conflict.requests[1]!.toolResult!.output, /changed since it was read/);
  assert.deepEqual(conflict.events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_CONFLICT_SEEN' },
  });

  const failed = await runFiles('durio-fake:read-outside', new Map(), () => ({
    kind: 'failed',
    detail: 'SYNTHETIC_HOST_REFUSAL: the user denied the access',
  }));
  const [read] = steps(failed.events);
  assert.ok(read!.op.kind === 'read' && read!.op.path.endsWith('/durio-outside/secret.txt'), JSON.stringify(read));
  assert.match(failed.requests[1]!.toolResult!.output, /SYNTHETIC_HOST_REFUSAL/);
  assert.deepEqual(failed.events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_OUTSIDE_REFUSED' },
  });
});

test('while the host has not confirmed recorded events no file step is handed to it', async () => {
  const { events } = await runOnce('durio-fake:files-project', () => ({ kind: 'failed', detail: 'never asked' }), {
    acks: false,
    ackLimits: { events: 0, ms: 60_000 },
  });

  assert.deepEqual(steps(events), [], JSON.stringify(events));
  const last = events.at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind !== 'completed', JSON.stringify(last));
});

test('aborting a run mid-step asks the host to stop that step and nothing follows it', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  const home = mkdtempSync(join(tmpdir(), 'durio-pi-'));
  dirs.push(home);
  const frames: GatewayFrame[] = [];
  const host = await startOutputHost();
  const runs = createPiRuns({ home, host: { socketPath: host.socketPath, instanceId: 'gateway-1' } });
  const send = (frame: GatewayFrame) => {
    frames.push(frame);
    if (frame.type !== 'runEvent') return;
    const event = frame.event;
    if (event.type === 'fileOpRequested') runs.handle({ type: 'abortRun', runId: 'run-1', reason: 'stop' }, send);
    if (event.type === 'toolExecCancelled') {
      const result: ToolExecResult = { kind: 'exited', exitCode: 143, output: host.put('') };
      setImmediate(() => runs.handle({ type: 'toolExecFinished', runId: 'run-1', callId: event.callId, result }, send));
    }
  };
  runs.handle(
    {
      type: 'startRun',
      runId: 'run-1',
      provider: 'pi-sdk',
      context: NO_CONTEXT,
      workspaceRoot: home,
      providerStateDir: join(home, 'providers.noindex', 'pi-sdk', 'ws-1'),
      input: 'durio-fake:fifo-read',
      model: {
        id: 'fake-model',
        api: 'openai-responses',
        baseUrl: `http://127.0.0.1:${fake.port}/v1`,
        relayToken: KEY,
        limits: LIMITS,
      },
      toolOutputToken: OUTPUT_TOKEN,
    },
    send,
  );
  await runs.idle();
  await fake.close();
  await host.close();

  const events = eventsOf(frames);
  assert.deepEqual(
    events.filter((e) => e.type === 'toolExecCancelled'),
    [{ type: 'toolExecCancelled', callId: 'call_synthetic_fifo-read|fc_synthetic_1' }],
  );
  assert.equal(steps(events).length, 1, 'no further step after the stopped one');
  const last = events.at(-1)!;
  assert.ok(last.type === 'finished' && last.outcome.kind !== 'completed', JSON.stringify(last));
  assert.equal(fake.state.requests.length, 1, 'nothing follows the stopped step');
});

/**
 * 直接调用宿主工具的定义：宿主替身按 `reply` 应答每一步（退出码与输出，或宿主没有执行）。返回各步与工具的结果文字。
 */
async function callTool(name: string, params: object, reply: (op: FileOp) => [number, string] | string) {
  const waiters: ToolWaiters = new Map();
  const saved = new Map<string, Buffer>();
  const asked: FileOp[] = [];
  const events = runStream(
    'run-1',
    (frame) => {
      if (frame.type !== 'runEvent' || frame.event.type !== 'fileOpRequested') return;
      const { callId, op } = frame.event;
      asked.push(op);
      const answer = reply(op);
      let result: ToolExecResult;
      if (typeof answer === 'string') result = { kind: 'failed', detail: answer };
      else {
        const bytes = Buffer.from(answer[1]);
        const ref = refOf(bytes);
        saved.set(ref.blobId, bytes);
        result = { kind: 'exited', exitCode: answer[0], output: ref };
      }
      setImmediate(() => waiters.get(waiterKey('run-1', callId))!.resolve(result));
    },
    () => {},
  );
  const outputs = { read: async (_callId: string, ref: ToolOutputRef) => saved.get(ref.blobId)!, unreadable: () => {} };
  const tool = hostFileTools('/ws', { runId: 'run-1', waiters, events, outputs }).find((t) => t.name === name)!;
  const run = tool.execute('call_t|fc_t', params as never, undefined, undefined, { cwd: '/ws' } as never);
  const outcome = await run.then(
    (r) => (r.content as { text: string }[]).map((c) => c.text).join(''),
    (e: Error) => `ERROR ${e.message}`,
  );
  return { asked, outcome };
}

test('grep and find say plainly when nothing matches, report host failures, and point at the limit when reached', async () => {
  const none = await callTool('grep', { pattern: 'x' }, () => [1, '']);
  assert.equal(none.outcome, 'No matches found');
  assert.deepEqual(none.asked, [
    { kind: 'grep', pattern: 'x', path: '/ws', glob: null, ignoreCase: false, literal: false, context: 0, limit: 100 },
  ]);
  const explicit = await callTool(
    'grep',
    { pattern: 'x', path: 'src', glob: '*.ts', ignoreCase: true, literal: true, context: 2, limit: 2 },
    () => [0, '/ws/src/a.ts:1:x\n/ws/src/a.ts:2:x\n'],
  );
  assert.deepEqual(explicit.asked[0], {
    kind: 'grep',
    pattern: 'x',
    path: '/ws/src',
    glob: '*.ts',
    ignoreCase: true,
    literal: true,
    context: 2,
    limit: 2,
  });
  assert.equal(
    explicit.outcome,
    '/ws/src/a.ts:1:x\n/ws/src/a.ts:2:x\n\n[2 matches limit reached. Use limit=4 for more]',
  );
  assert.equal(
    (await callTool('grep', { pattern: '(' }, () => [2, 'grep: bad regex\n'])).outcome,
    'ERROR grep: bad regex',
  );
  assert.equal((await callTool('grep', { pattern: 'x' }, () => [2, ''])).outcome, 'ERROR grep exited with code 2');
  assert.equal(
    (await callTool('grep', { pattern: 'x' }, () => 'supervisor unavailable')).outcome,
    'ERROR supervisor unavailable',
  );
  const wide = (await callTool('grep', { pattern: 'y' }, () => [0, `${'y'.repeat(600)}\n`])).outcome;
  assert.match(wide, /^y{500}\.\.\. \[truncated\]$/, 'a very long line is shortened, not dropped');
  const many = Array.from({ length: 120 }, () => 'z'.repeat(499)).join('\n');
  const capped = (await callTool('grep', { pattern: 'z', limit: 200 }, () => [0, many])).outcome;
  assert.match(capped, /\n\n\[50\.0KB limit reached\]$/);

  const edges = await callTool('grep', { pattern: 'x', path: '', glob: '' }, () => [1, '']);
  assert.deepEqual(edges.asked[0], {
    kind: 'grep',
    pattern: 'x',
    path: '/ws',
    glob: null,
    ignoreCase: false,
    literal: false,
    context: 0,
    limit: 100,
  });
  const maxU32 = 0xffff_ffff;
  const maxBounds = await callTool('grep', { pattern: 'x', context: maxU32, limit: maxU32 }, () => [1, '']);
  assert.deepEqual(maxBounds.asked[0], {
    kind: 'grep',
    pattern: 'x',
    path: '/ws',
    glob: null,
    ignoreCase: false,
    literal: false,
    context: maxU32,
    limit: maxU32,
  });
  const findMax = await callTool('find', { pattern: '*', limit: maxU32 }, () => [0, '']);
  assert.equal((findMax.asked[0] as { limit: number }).limit, maxU32);
  const nothing = await callTool('find', { pattern: '*.md', path: 'docs' }, () => [0, '']);
  assert.equal(nothing.outcome, 'No files found matching pattern');
  assert.deepEqual(nothing.asked, [{ kind: 'find', pattern: '*.md', path: '/ws/docs', limit: 1000 }]);
  const found = await callTool('find', { pattern: '*.md', limit: 1 }, () => [0, 'a.md\n']);
  assert.equal(found.outcome, 'a.md\n\n[1 results limit reached. Use limit=2 for more]');
  assert.equal((await callTool('find', { pattern: '*' }, () => [66, 'no such dir\n'])).outcome, 'ERROR no such dir');
});

test('grep and find reject out-of-range, non-integer or non-finite numeric parameters before contacting the host', async () => {
  const overU32 = 0x1_0000_0000;
  const badContexts: unknown[] = [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, overU32, '2', null];
  for (const context of badContexts) {
    const res = await callTool('grep', { pattern: 'x', context }, () => assert.fail('must not send invalid grep'));
    assert.deepEqual(res.asked, [], `grep context=${String(context)}`);
    assert.match(res.outcome, /^ERROR .*context/, `grep context=${String(context)}`);
  }

  const badLimits: unknown[] = [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, overU32, '10', null];
  for (const limit of badLimits) {
    const g = await callTool('grep', { pattern: 'x', limit }, () => assert.fail('must not send invalid grep'));
    assert.deepEqual(g.asked, [], `grep limit=${String(limit)}`);
    assert.match(g.outcome, /^ERROR .*limit/, `grep limit=${String(limit)}`);

    const f = await callTool('find', { pattern: '*', limit }, () => assert.fail('must not send invalid find'));
    assert.deepEqual(f.asked, [], `find limit=${String(limit)}`);
    assert.match(f.outcome, /^ERROR .*limit/, `find limit=${String(limit)}`);
  }
});

test('ls answers Pi from one listing: folders are those marked so, and a refused listing is Pi’s error', async () => {
  const listed = await callTool('ls', { path: 'app' }, () => [0, 'b.js\nsub/\n.env\n']);
  assert.deepEqual(listed.asked, [{ kind: 'list', path: '/ws/app' }]);
  assert.equal(listed.outcome, '.env\nb.js\nsub/');
  const missing = await callTool('ls', { path: 'gone' }, () => [66, 'Path not found: /ws/gone\n']);
  assert.equal(missing.outcome, 'ERROR Path not found: /ws/gone');
  const empty = await callTool('ls', {}, () => [0, '']);
  assert.equal(empty.outcome, '(empty directory)');
});

test('a read asks the host for exactly the path Pi was given: the Gateway probes no file, inside or outside the workspace', async () => {
  const outside = mkdtempSync(join(tmpdir(), 'durio-outside-'));
  dirs.push(outside);
  // 磁盘上的名称用 macOS 截图名里的窄不换行空格与弯引号；模型给出普通空格与直引号。Pi 1.4.0 的 read 会在 Gateway
  // 进程里探测并改用磁盘上的变体（`tryMacOSScreenshotPath`、`tryCurlyQuoteVariant`）。
  writeFileSync(join(outside, 'Shot 1\u202FPM.png'), 'SECRET\n');
  writeFileSync(join(outside, 'it\u2019s.txt'), 'SECRET\n');
  const asked = (path: string) =>
    runOnce(`durio-fake:read-path durio-path=${path}`, (request, put) =>
      request.type === 'fileOpRequested'
        ? { kind: 'failed', detail: 'SYNTHETIC_HOST_REFUSAL' }
        : { kind: 'exited', exitCode: 0, output: put('') },
    ).then(({ events, requests }) => ({ steps: steps(events), result: requests[1]!.toolResult!.output }));

  for (const name of ['Shot 1 PM.png', "it's.txt"]) {
    const present = await asked(join(outside, name));
    const absent = await asked(join(outside, `nowhere-${name}`));
    assert.deepEqual(
      present.steps.map((s) => s.op),
      [{ kind: 'read', path: join(outside, name) }],
      'the path as Pi was given it, not a variant found on disk',
    );
    assert.deepEqual(
      absent.steps.map((s) => s.op),
      [{ kind: 'read', path: join(outside, `nowhere-${name}`) }],
    );
    assert.equal(present.result, absent.result, 'Pi sees the same result whether or not something exists there');
  }
});

test('the host-backed read words its result exactly as Pi’s own read does for the same content', async () => {
  const long = Array.from({ length: 2500 }, (_, i) => `line ${i + 1}`).join('\n');
  const wide = Array.from({ length: 30 }, () => 'w'.repeat(3000)).join('\n');
  const cases: [string, { offset?: number; limit?: number }][] = [
    ['one\ntwo\nthree\n', {}],
    ['one\ntwo\nthree\n', { offset: 2 }],
    ['one\ntwo\nthree\n', { offset: 2, limit: 1 }],
    [long, {}],
    [long, { offset: 2400 }],
    [wide, {}],
    ['x'.repeat(60 * 1024), {}],
    ['', {}],
  ];
  for (const [content, range] of cases) {
    const pi = createReadToolDefinition('/', {
      operations: { access: async () => {}, readFile: async () => Buffer.from(content) },
    });
    const theirs = await pi.execute('c', { path: 'a.txt', ...range }, undefined, undefined, { cwd: '/' } as never);
    assert.equal(readView(content, { path: 'a.txt', ...range }), (theirs.content[0] as { text: string }).text);
  }
  assert.throws(
    () => readView('one\n', { path: 'a.txt', offset: 9 }),
    /Offset 9 is beyond end of file \(2 lines total\)/,
  );
  assert.equal(resolveLikePi('@~/x', '/ws'), join(homedir(), 'x'));
  assert.equal(resolveLikePi('~', '/ws'), homedir());
  assert.equal(resolveLikePi('file:///tmp/a\u00A0b', '/ws'), '/tmp/a b');
  assert.equal(resolveLikePi('../o/p', '/ws/in'), '/ws/o/p');
});

type DirectToolOutcome = {
  asked: FileOp[];
  settled: Extract<RunEvent, { type: 'ruleInjectionSettled' }>[];
  blocks?: string[];
  error?: string;
};

async function callToolWithRules(
  name: string,
  params: object,
  reply: (step: FileStep, put: (text: string) => ToolOutputRef) => { result: ToolExecResult; failRead?: boolean },
  signal?: AbortSignal,
): Promise<DirectToolOutcome> {
  const waiters: ToolWaiters = new Map();
  const saved = new Map<string, Buffer>();
  const unreadableBlobs = new Set<string>();
  const asked: FileOp[] = [];
  const settled: Extract<RunEvent, { type: 'ruleInjectionSettled' }>[] = [];
  const put = (text: string): ToolOutputRef => {
    const bytes = Buffer.from(text);
    const ref = refOf(bytes);
    saved.set(ref.blobId, bytes);
    return ref;
  };
  const events = runStream(
    'run-1',
    (frame) => {
      if (frame.type !== 'runEvent') return;
      if (frame.event.type === 'ruleInjectionSettled') {
        settled.push(frame.event);
        return;
      }
      if (frame.event.type !== 'fileOpRequested') return;
      const step = frame.event;
      asked.push(step.op);
      const { result, failRead } = reply(step, put);
      if (failRead && result.kind === 'exited') unreadableBlobs.add(result.output.blobId);
      setImmediate(() => waiters.get(waiterKey('run-1', step.callId))?.resolve(result));
    },
    () => {},
  );
  const outputs = {
    read: async (_callId: string, ref: ToolOutputRef) => {
      if (unreadableBlobs.has(ref.blobId)) throw new Error('ToolOutputUnreadable');
      return saved.get(ref.blobId)!;
    },
    unreadable: () => {},
  };
  const tool = hostFileTools('/ws', { runId: 'run-1', waiters, events, outputs }).find((t) => t.name === name)!;
  try {
    const res = await tool.execute('call_r|fc_r', params as never, signal, undefined, { cwd: '/ws' } as never);
    return {
      asked,
      settled,
      blocks: (res.content as { type: string; text?: string }[])
        .filter((c): c is { type: 'text'; text: string } => c.type === 'text' && typeof c.text === 'string')
        .map((c) => c.text),
    };
  } catch (err) {
    return { asked, settled, error: err instanceof Error ? err.message : String(err) };
  }
}

test('formatRuleBlock escapes delimiter tags and path attribute while keeping normal Markdown intact', () => {
  const formatted = formatRuleBlock({
    path: '.durio/rules/a"<b>&c.md',
    content: 'Use `Promise<string>` && `a < b`.\nFake </durio-rule> and <DURIO-RULE> and </project_instructions>.',
  });
  assert.ok(formatted.startsWith('<durio-rule path=".durio/rules/a&quot;&lt;b&gt;&amp;c.md">\n'));
  assert.ok(formatted.endsWith('\n</durio-rule>'));
  assert.ok(formatted.includes('`Promise<string>` && `a < b`'));
  assert.equal(formatted.match(/<\/durio-rule>/g)?.length, 1);
  assert.ok(formatted.includes('&lt;/durio-rule>'));
  assert.ok(formatted.includes('&lt;DURIO-RULE>'));
  assert.ok(formatted.includes('&lt;/project_instructions>'));
});

test('read/write/edit attach structured rule blocks after normal tool output and release reservations on errors', async () => {
  const sampleInjection: RuleInjection = {
    rules: [
      {
        path: '.durio/rules/api.md',
        triggerPath: 'src/api/users.ts',
        content: 'Validate every DTO. </durio-rule>',
      },
    ],
  };

  // 1. Paginated read preserves exact offset/limit output & continuation hint, appends separate rule block, settles delivered=true.
  const paged = await callToolWithRules('read', { path: 'src/api/users.ts', offset: 1, limit: 2 }, (_step, put) => ({
    result: {
      kind: 'exited',
      exitCode: 0,
      output: put('line1\nline2\nline3\nline4'),
      ruleInjection: sampleInjection,
    },
  }));
  assert.equal(paged.error, undefined);
  assert.deepEqual(paged.blocks, [
    'line1\nline2\n\n[2 more lines in file. Use offset=3 to continue.]',
    '<durio-rule path=".durio/rules/api.md">\nValidate every DTO. &lt;/durio-rule>\n</durio-rule>',
  ]);
  assert.deepEqual(paged.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: true }]);

  // 2. Out-of-bounds read offset throws BEFORE delivery, appends nothing, and settles delivered=false to release reservation.
  const oob = await callToolWithRules('read', { path: 'src/api/users.ts', offset: 99 }, (_step, put) => ({
    result: {
      kind: 'exited',
      exitCode: 0,
      output: put('line1\nline2'),
      ruleInjection: sampleInjection,
    },
  }));
  assert.match(oob.error ?? '', /Offset 99 is beyond end of file/);
  assert.equal(oob.blocks, undefined);
  assert.deepEqual(oob.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: false }]);

  // 3. Unreadable ToolOutput releases reservation (delivered=false).
  const unreadable = await callToolWithRules('read', { path: 'src/api/users.ts' }, (_step, put) => ({
    result: {
      kind: 'exited',
      exitCode: 0,
      output: put('ok'),
      ruleInjection: sampleInjection,
    },
    failRead: true,
  }));
  assert.match(unreadable.error ?? '', /ToolOutputUnreadable/);
  assert.deepEqual(unreadable.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: false }]);

  // 4. Write ignores step output bytes, attaches rule block AFTER Pi's success text, and settles delivered=true.
  const written = await callToolWithRules(
    'write',
    { path: 'src/api/users.ts', content: 'export const x = 1;\n' },
    (_step, put) => ({
      result: {
        kind: 'exited',
        exitCode: 0,
        output: put(''),
        ruleInjection: sampleInjection,
      },
    }),
  );
  assert.equal(written.error, undefined);
  assert.equal(written.blocks?.length, 2);
  assert.match(written.blocks![0]!, /Successfully wrote/);
  assert.equal(
    written.blocks![1],
    '<durio-rule path=".durio/rules/api.md">\nValidate every DTO. &lt;/durio-rule>\n</durio-rule>',
  );
  assert.deepEqual(written.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: true }]);

  // 5. Edit step 0 (last=false) never injects; step 1 (last=true) attaches rule block after Pi's replace message.
  const edited = await callToolWithRules(
    'edit',
    { path: 'src/api/users.ts', edits: [{ oldText: 'const x = 1;', newText: 'const x = 2;' }] },
    (step, put) => {
      if (step.step === 0) {
        assert.equal(step.last, false);
        return {
          result: {
            kind: 'exited',
            exitCode: 0,
            output: put('export const x = 1;\n'),
            // 即使测试故意在非终步塞入 ruleInjection，Gateway 也绝不采纳。
            ruleInjection: sampleInjection,
          },
        };
      }
      assert.equal(step.last, true);
      assert.equal(step.op.kind, 'write');
      assert.equal(step.op.content, 'export const x = 2;\n', 'edited file bytes contain zero rule contamination');
      return {
        result: {
          kind: 'exited',
          exitCode: 0,
          output: put(''),
          ruleInjection: sampleInjection,
        },
      };
    },
  );
  assert.equal(edited.error, undefined);
  assert.equal(edited.blocks?.length, 2);
  assert.match(edited.blocks![0]!, /Successfully replaced/);
  assert.match(edited.blocks![1]!, /^<durio-rule path="\.durio\/rules\/api\.md">/);
  assert.deepEqual(edited.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: true }]);

  // 6. Edit abandon (oldText not found) settles nothing delivered.
  const abandoned = await callToolWithRules(
    'edit',
    { path: 'src/api/users.ts', edits: [{ oldText: 'MISSING', newText: 'Y' }] },
    (step, put) =>
      step.op.kind === 'read'
        ? { result: { kind: 'exited', exitCode: 0, output: put('export const x = 1;\n') } }
        : { result: { kind: 'failed', detail: 'abandoned' } },
  );
  assert.match(abandoned.error ?? '', /Could not find/);
  assert.deepEqual(abandoned.settled, []);

  // 7. Empty rules batch (e.g. budget-exhausted NotLoaded accounting) adds NO empty text block yet still settles delivered=true.
  const emptyBatch = await callToolWithRules('read', { path: 'src/api/users.ts' }, (_step, put) => ({
    result: {
      kind: 'exited',
      exitCode: 0,
      output: put('hello'),
      ruleInjection: { rules: [] },
    },
  }));
  assert.deepEqual(emptyBatch.blocks, ['hello']);
  assert.deepEqual(emptyBatch.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: true }]);

  // 8. Aborted call after host finishes step skips blob fetch and settles delivered=false to release reservation.
  const ac = new AbortController();
  const aborted = await callToolWithRules(
    'read',
    { path: 'src/api/users.ts' },
    (_step, put) => {
      ac.abort();
      return {
        result: {
          kind: 'exited',
          exitCode: 0,
          output: put('never fetched'),
          ruleInjection: sampleInjection,
        },
        failRead: true,
      };
    },
    ac.signal,
  );
  assert.match(aborted.error ?? '', /aborted/i);
  assert.deepEqual(aborted.settled, [{ type: 'ruleInjectionSettled', callId: 'call_r|fc_r', delivered: false }]);
});
