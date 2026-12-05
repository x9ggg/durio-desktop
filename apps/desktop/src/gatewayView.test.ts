import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { AgentProvider, GatewayFailure, GatewayStatus } from '@durio/protocol';
import { describeGatewayObservation, viewGateway } from './gatewayView.ts';

const pi: AgentProvider = {
  id: 'pi-sdk',
  sdkPackage: '@earendil-works/pi-coding-agent',
  sdkVersion: '1.4.0',
  adapterVersion: '0.1.0',
};
const connected = (agentProviders: AgentProvider[]): GatewayStatus => ({
  state: 'connected',
  gatewayInstanceId: 'i-1',
  pid: 42,
  protocolVersion: 1,
  nodeVersion: 'v26.13.0',
  capabilities: { agentProviders },
});
const failed = (failure: GatewayFailure): GatewayStatus => ({ state: 'failed', failure });

test('the gateway panel never claims Run dispatch by itself; it names what the gateway declared', () => {
  const statuses: GatewayStatus[] = [
    { state: 'starting' },
    failed({ kind: 'rejected', reason: { kind: 'authFailed' } }),
    { state: 'disconnected', detail: '控制通道已关闭' },
    { state: 'restarting', detail: '退出码 3', attempt: 1, delayMs: 1000 },
  ];
  for (const status of statuses) {
    assert.equal(viewGateway(status).agent, '不可派发 Run：Gateway 未连接', status.state);
  }
  assert.match(viewGateway(connected([])).agent, /^不可派发 Run：Gateway 未声明任何 Agent Provider/);
  const declared = viewGateway(connected([pi])).agent;
  assert.match(declared, /pi-sdk/);
  assert.match(declared, /@earendil-works\/pi-coding-agent 1\.4\.0/);
  assert.match(declared, /adapter 0\.1\.0/);
  assert.doesNotMatch(declared, /^可派发/);
});

test('a connection shows what the host observed about the gateway process', () => {
  const view = viewGateway(connected([]));
  assert.equal(view.tone, 'ok');
  assert.deepEqual(view.facts, [
    ['实例', 'i-1'],
    ['进程', 'pid 42'],
    ['Node', 'v26.13.0'],
    ['协议', 'v1'],
  ]);
});

test('each failure names its cause with the observed details', () => {
  const cases: [GatewayFailure, RegExp][] = [
    [{ kind: 'controlChannel', detail: 'EADDRINUSE' }, /控制通道.*EADDRINUSE/],
    [{ kind: 'runtimeMissing', path: '/x/node' }, /Node.*\/x\/node/],
    [{ kind: 'spawnFailed', detail: 'EACCES' }, /无法启动.*EACCES/],
    [{ kind: 'exitedBeforeHandshake', exit: '退出码 7' }, /握手前退出.*退出码 7/],
    [{ kind: 'handshakeTimeout', seconds: 5 }, /5 秒内未完成握手/],
    [{ kind: 'rejected', reason: { kind: 'authFailed' } }, /认证失败/],
    [
      {
        kind: 'rejected',
        reason: { kind: 'protocolIncompatible', hostProtocolVersion: 1, gatewayProtocolVersion: 999 },
      },
      /协议不兼容.*v1.*v999/,
    ],
    [
      {
        kind: 'rejected',
        reason: { kind: 'protocolIncompatible', hostProtocolVersion: 1, gatewayProtocolVersion: null },
      },
      /协议不兼容.*未声明版本/,
    ],
    [{ kind: 'rejected', reason: { kind: 'malformedHello', detail: 'EOF' } }, /首帧.*EOF/],
    [
      { kind: 'restartsExhausted', crashes: 6, windowMinutes: 5, last: '信号 9' },
      /5 分钟内崩溃 6 次.*不再重启.*信号 9/,
    ],
  ];
  for (const [failure, expected] of cases) {
    const view = viewGateway(failed(failure));
    assert.equal(view.tone, 'err');
    assert.match(view.detail, expected);
  }
});

test('a restart after a crash says when it comes and that the earlier runs are not resumed by it', () => {
  const view = viewGateway({ state: 'restarting', detail: 'Gateway 进程已退出（信号 9）', attempt: 2, delayMs: 2000 });

  assert.equal(view.tone, 'active');
  assert.equal(view.label, '重启中');
  assert.match(view.detail, /信号 9/);
  assert.match(view.detail, /2 秒后以新实例重启（第 2 次崩溃）/);
  assert.match(view.detail, /断开时执行中的 Run 已结束，重启后不会恢复/);
});

test('票 175: observingDisconnected, sleeping, and rechecking preserve live facts and stay distinct from fatal disconnect or paused/stopped', () => {
  const observing: GatewayStatus = {
    state: 'observingDisconnected',
    gatewayInstanceId: 'i-1',
    pid: 42,
    protocolVersion: 19,
    nodeVersion: 'v26.13.0',
    capabilities: { agentProviders: [pi] },
    connectionEpoch: 3,
    missedHeartbeats: 3,
    detail: 'Gateway 连续 3 次心跳未应答',
  };
  const sleeping: GatewayStatus = {
    state: 'sleeping',
    gatewayInstanceId: 'i-1',
    pid: 42,
    protocolVersion: 19,
    nodeVersion: 'v26.13.0',
    capabilities: { agentProviders: [pi] },
    powerEpoch: 4,
  };
  const rechecking: GatewayStatus = {
    state: 'rechecking',
    gatewayInstanceId: 'i-1',
    pid: 42,
    protocolVersion: 19,
    nodeVersion: 'v26.13.0',
    capabilities: { agentProviders: [pi] },
    powerEpoch: 5,
    connectionEpoch: 4,
    detail: '正在核验连接、进程与授权',
  };

  const obsView = viewGateway(observing);
  assert.equal(obsView.tone, 'active');
  assert.equal(obsView.label, '失联观测态');
  assert.equal(obsView.facts.length, 4);
  assert.match(obsView.detail, /连续未应答 3 次/);
  assert.match(obsView.detail, /epoch 3/);

  const sleepView = viewGateway(sleeping);
  assert.equal(sleepView.tone, 'active');
  assert.equal(sleepView.label, '系统休眠中');
  assert.equal(sleepView.facts.length, 4);

  const recheckView = viewGateway(rechecking);
  assert.equal(recheckView.tone, 'active');
  assert.equal(recheckView.label, '唤醒核对中');
  assert.equal(recheckView.facts.length, 4);

  const obsBanner = describeGatewayObservation(observing);
  assert.ok(obsBanner);
  assert.equal(obsBanner.badge, '失联观测态');
  assert.match(obsBanner.summary, /未按崩溃终止/);
  assert.match(obsBanner.summary, /不同于已暂停或已停止/);

  const recheckBanner = describeGatewayObservation(rechecking);
  assert.ok(recheckBanner);
  assert.equal(recheckBanner.badge, '唤醒核对中');
  assert.match(recheckBanner.summary, /已暂停／已停止／已挂起/);

  const sleepBanner = describeGatewayObservation(sleeping);
  assert.ok(sleepBanner);
  assert.equal(sleepBanner.badge, '系统休眠中');

  assert.equal(describeGatewayObservation(connected([pi])), null);
  assert.equal(describeGatewayObservation({ state: 'disconnected', detail: 'EOF' }), null);
  assert.equal(describeGatewayObservation({ state: 'starting' }), null);
  assert.equal(describeGatewayObservation(null), null);
});
