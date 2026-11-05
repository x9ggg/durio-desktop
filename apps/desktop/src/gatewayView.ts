import type { AgentProvider, GatewayFailure, GatewayStatus, RejectReason } from '@durio/protocol';

export type GatewayView = {
  tone: 'ok' | 'err' | 'active';
  label: string;
  detail: string;
  /** 宿主观测到的进程事实，只在已连接时有。 */
  facts: [string, string][];
  /** Gateway 声明的 Agent Provider。能否派发 Run 由宿主综合模型服务配置判定（见 Run 面板），这里不宣称可派发。 */
  agent: string;
};

const NOT_CONNECTED = '不可派发 Run：Gateway 未连接';

export function viewGateway(status: GatewayStatus): GatewayView {
  switch (status.state) {
    case 'starting':
      return {
        tone: 'active',
        label: '启动中',
        detail: '宿主已拉起 Gateway，等待握手',
        facts: [],
        agent: NOT_CONNECTED,
      };
    case 'connected':
      return {
        tone: 'ok',
        label: '已连接',
        detail: '控制通道握手成功',
        facts: [
          ['实例', status.gatewayInstanceId],
          ['进程', `pid ${status.pid}`],
          ['Node', status.nodeVersion],
          ['协议', `v${status.protocolVersion}`],
        ],
        agent: describeProviders(status.capabilities.agentProviders),
      };
    case 'failed':
      return {
        tone: 'err',
        label: '连接失败',
        detail: describeFailure(status.failure),
        facts: [],
        agent: NOT_CONNECTED,
      };
    case 'disconnected':
      return { tone: 'err', label: '已断开', detail: status.detail, facts: [], agent: NOT_CONNECTED };
    case 'restarting':
      return {
        tone: 'active',
        label: '重启中',
        detail:
          `${status.detail}；${Math.round(status.delayMs / 1000)} 秒后以新实例重启（第 ${status.attempt} 次崩溃）。` +
          '断开时执行中的 Run 已结束，重启后不会恢复',
        facts: [],
        agent: NOT_CONNECTED,
      };
  }
}

function describeProviders(providers: AgentProvider[]): string {
  if (providers.length === 0) return '不可派发 Run：Gateway 未声明任何 Agent Provider';
  const declared = providers.map((p) => `${p.id}（${p.sdkPackage} ${p.sdkVersion}，adapter ${p.adapterVersion}）`);
  return `已声明 ${declared.join('、')}；能否派发见 Run 面板`;
}

function describeFailure(failure: GatewayFailure): string {
  switch (failure.kind) {
    case 'controlChannel':
      return `控制通道无法建立：${failure.detail}`;
    case 'runtimeMissing':
      return `找不到钉住的 Node：${failure.path}（先运行 pnpm sidecars:fetch）`;
    case 'spawnFailed':
      return `Gateway 无法启动：${failure.detail}`;
    case 'exitedBeforeHandshake':
      return `Gateway 在握手前退出（${failure.exit}）`;
    case 'handshakeTimeout':
      return `Gateway ${failure.seconds} 秒内未完成握手`;
    case 'rejected':
      return describeRejection(failure.reason);
    case 'restartsExhausted':
      return `${failure.windowMinutes} 分钟内崩溃 ${failure.crashes} 次，不再重启（最后一次：${failure.last}）`;
  }
}

function describeRejection(reason: RejectReason): string {
  switch (reason.kind) {
    case 'authFailed':
      return '认证失败：Gateway 出示的一次性 token 或实例身份与本次拉起不符';
    case 'protocolIncompatible': {
      const gateway = reason.gatewayProtocolVersion === null ? '未声明版本' : `v${reason.gatewayProtocolVersion}`;
      return `协议不兼容：宿主 v${reason.hostProtocolVersion}，Gateway ${gateway}`;
    }
    case 'malformedHello':
      return `握手首帧无法解析：${reason.detail}`;
  }
}
