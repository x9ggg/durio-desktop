// 票 65：宿主内置工具 `dev_server`。真实 Pi 对假上游运行（假上游提出 `dev_server` 调用），宿主替身回复；Gateway
// 只把请求原样交给宿主、把宿主的结果交给 Pi，不自己启动或停止任何进程。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { requestOf } from '../src/devServer.ts';
import { runOnce } from './piHarness.ts';

const READY = 'dev_server 实例 SYNTHETIC_INSTANCE 已就绪：http://127.0.0.1:4173/';

test('dev_server is declared with its background semantics and its actions', async () => {
  const { requests } = await runOnce('hello pi');
  const tools = JSON.parse(requests[0]!.body).tools as {
    name: string;
    description: string;
    parameters: { properties: Record<string, { enum?: string[] }>; required?: string[] };
  }[];
  const devServer = tools.find((t) => t.name === 'dev_server')!;
  assert.deepEqual(devServer.parameters.properties.action!.enum, ['start', 'stop', 'status', 'keep']);
  assert.deepEqual(Object.keys(devServer.parameters.properties).sort(), [
    'action',
    'command',
    'instanceId',
    'port',
    'purpose',
  ]);
  assert.deepEqual(devServer.parameters.required, ['action']);
  for (const said of ['background', 'run ends', 'approve', 'ready', '60', 'keep', 'background job']) {
    assert.match(devServer.description, new RegExp(said, 'i'), said);
  }
});

test('a start is handed to the host as a service request and Pi goes on from the host’s result', async () => {
  const { events, requests } = await runOnce('durio-fake:dev-server durio-port=4173', (request, put) => {
    assert.equal(request.type, 'serviceRequested');
    return { kind: 'exited', exitCode: 0, output: put(`${READY}\n`) };
  });

  const asked = events.filter((e) => e.type === 'serviceRequested');
  assert.deepEqual(asked, [
    {
      type: 'serviceRequested',
      callId: 'call_synthetic_dev-server|fc_synthetic_1',
      modelCallId: 'call_synthetic_dev-server',
      request: {
        action: 'start',
        command: 'exec /usr/bin/perl serve.pl 127.0.0.1 4173',
        port: 4173,
        purpose: 'Serve the app so it can be opened in a browser.',
      },
    },
  ]);
  assert.equal(events.filter((e) => e.type === 'toolExecRequested').length, 0, 'not a shell command');
  assert.match(requests[1]!.toolResult!.output, /SYNTHETIC_INSTANCE 已就绪/);
  assert.deepEqual(events.at(-1), {
    type: 'finished',
    outcome: { kind: 'completed', text: 'SYNTHETIC_DEV_SERVER_READY' },
  });
});

test('a start the host could not confirm and a host failure both reach Pi as failed results', async () => {
  const unready = await runOnce('durio-fake:unready-dev-server durio-port=4173', (_request, put) => ({
    kind: 'exited',
    exitCode: 2,
    output: put('dev_server 实例 SYNTHETIC_INSTANCE 未确认：监听超出本机例外\n'),
  }));
  const failed = await runOnce('durio-fake:unready-dev-server durio-port=4173', () => ({
    kind: 'failed',
    detail: 'SYNTHETIC_HOST_REFUSAL: the user denied the listen exception',
  }));

  const outcome = (run: typeof unready) => run.events.at(-1);
  assert.deepEqual(outcome(unready), {
    type: 'finished',
    outcome: {
      kind: 'completed',
      text: 'SYNTHETIC_DEV_SERVER_RESULT dev_server 实例 SYNTHETIC_INSTANCE 未确认：监听超出本机例外',
    },
  });
  assert.match(failed.requests[1]!.toolResult!.output, /SYNTHETIC_HOST_REFUSAL/);
  const body = JSON.parse(unready.requests[1]!.body) as { input: { type: string; output?: string }[] };
  assert.ok(
    body.input.some((i) => i.type === 'function_call_output'),
    'the result went back to the model as the call’s output',
  );
});

test('each action takes only its own arguments, and a call missing one is refused before the host', () => {
  assert.deepEqual(requestOf({ action: 'start', command: 'pnpm dev', port: 5173 }), {
    action: 'start',
    command: 'pnpm dev',
    port: 5173,
    purpose: '',
  });
  assert.deepEqual(requestOf({ action: 'stop', instanceId: 'i1', port: 5173 }), { action: 'stop', instanceId: 'i1' });
  assert.deepEqual(requestOf({ action: 'status', instanceId: 'i1' }), { action: 'status', instanceId: 'i1' });
  assert.equal(requestOf({ action: 'start', command: 'pnpm dev' }), 'start needs `command` and `port`');
  assert.equal(requestOf({ action: 'start', port: 5173 }), 'start needs `command` and `port`');
  assert.equal(requestOf({ action: 'stop' }), 'stop needs `instanceId`');
  assert.equal(requestOf({ action: 'status' }), 'status needs `instanceId`');
  assert.equal(requestOf({ action: 'restart' }), 'unknown action restart');
  // 票 66 裁定 Q1：Agent 请求把本 Run 的服务保留为后台作业，由用户在宿主审批。
  assert.deepEqual(requestOf({ action: 'keep', instanceId: 'i1', port: 5173 }), { action: 'keep', instanceId: 'i1' });
  assert.equal(requestOf({ action: 'keep' }), 'keep needs `instanceId`');
});

test('start rejects invalid ports (non-integer, out-of-range, non-finite) at the boundary', () => {
  assert.deepEqual(requestOf({ action: 'start', command: 'pnpm dev', port: 1 }), {
    action: 'start',
    command: 'pnpm dev',
    port: 1,
    purpose: '',
  });
  assert.deepEqual(requestOf({ action: 'start', command: 'pnpm dev', port: 65535 }), {
    action: 'start',
    command: 'pnpm dev',
    port: 65535,
    purpose: '',
  });
  for (const port of [0, -1, 1.5, 65536, Number.NaN, Number.POSITIVE_INFINITY, '3000' as unknown as number]) {
    const res = requestOf({ action: 'start', command: 'pnpm dev', port });
    assert.equal(typeof res, 'string', `port=${String(port)} must be refused`);
    assert.match(res as string, /port/, `port=${String(port)}`);
  }
});
