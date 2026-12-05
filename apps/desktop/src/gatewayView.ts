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

export type GatewayObservationBanner = {
  kind: 'observingDisconnected' | 'rechecking' | 'sleeping';
  tone: 'warn' | 'info';
  badge: string;
  title: string;
  summary: string;
  detail: string;
  ariaLabel: string;
};

const NOT_CONNECTED = '不可派发 Run：Gateway 未连接';

function liveProcessFacts(status: {
  gatewayInstanceId: string;
  pid: number;
  nodeVersion: string;
  protocolVersion: number;
}): [string, string][] {
  return [
    ['实例', status.gatewayInstanceId],
    ['进程', `pid ${status.pid}`],
    ['Node', status.nodeVersion],
    ['协议', `v${status.protocolVersion}`],
  ];
}

/** 面向顶栏横幅、RunBar 与对话流的连接观测态投影；严格区分「失联观测态／唤醒核对中／系统休眠中」与「已暂停／已停止」。 */
export function describeGatewayObservation(status: GatewayStatus | null | undefined): GatewayObservationBanner | null {
  if (!status) return null;
  switch (status.state) {
    case 'observingDisconnected':
      return {
        kind: 'observingDisconnected',
        tone: 'warn',
        badge: '失联观测态',
        title: 'Gateway 失联观测态（已暂停新派发）',
        summary:
          '控制通道心跳连续未应答，未按崩溃终止在途 Run，已保留写入占用与并发槽位；核对恢复前暂不开启新派发（不同于已暂停或已停止）',
        detail: `${status.detail} · 连续未应答 ${status.missedHeartbeats} 次 · epoch ${status.connectionEpoch}`,
        ariaLabel: 'Gateway 失联观测态',
      };
    case 'rechecking':
      return {
        kind: 'rechecking',
        tone: 'warn',
        badge: '唤醒核对中',
        title: '唤醒核对中（5 秒核对窗）',
        summary:
          '正在核验 Gateway、执行监督器进程身份、事件上界连续性与授权有效期；核对通过前暂不开启新派发，并保持休眠前的已暂停／已停止／已挂起意图',
        detail: `${status.detail} · power epoch ${status.powerEpoch} · connection epoch ${status.connectionEpoch}`,
        ariaLabel: '唤醒核对中',
      };
    case 'sleeping':
      return {
        kind: 'sleeping',
        tone: 'info',
        badge: '系统休眠中',
        title: '系统休眠中（已暂停新派发）',
        summary: '已冻结新步骤派发、队列出队与心跳计分，不强杀在途进程，亦不写入假的用户暂停或改写已停止意图',
        detail: `电源代次 power epoch ${status.powerEpoch}`,
        ariaLabel: '系统休眠中',
      };
    default:
      return null;
  }
}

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
        facts: liveProcessFacts(status),
        agent: describeProviders(status.capabilities.agentProviders),
      };
    case 'observingDisconnected':
      return {
        tone: 'active',
        label: '失联观测态',
        detail: `${status.detail}（连续未应答 ${status.missedHeartbeats} 次，epoch ${status.connectionEpoch}；在途 Run 未按崩溃终止，核对一致后恢复）`,
        facts: liveProcessFacts(status),
        agent: '暂停新派发：Gateway 处于失联观测态，等待心跳与事件上界核对',
      };
    case 'sleeping':
      return {
        tone: 'active',
        label: '系统休眠中',
        detail: `系统即将或正在休眠（power epoch ${status.powerEpoch}）；已冻结新派发与心跳计分，保留既有执行意图`,
        facts: liveProcessFacts(status),
        agent: '暂停新派发：系统休眠中',
      };
    case 'rechecking':
      return {
        tone: 'active',
        label: '唤醒核对中',
        detail: `${status.detail}（power epoch ${status.powerEpoch}，connection epoch ${status.connectionEpoch}；核对通过后恢复调度）`,
        facts: liveProcessFacts(status),
        agent: '暂停新派发：系统唤醒核对中',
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

export function describeFailure(failure: GatewayFailure): string {
  switch (failure.kind) {
    case 'controlChannel':
      return `控制通道无法建立：${failure.detail}`;
    case 'runtimeMissing':
      return `找不到钉住的 Node：${failure.path}`;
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
