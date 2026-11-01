import { connect } from 'node:net';
import { createInterface } from 'node:readline';
import {
  ENV_INSTANCE,
  ENV_SOCKET,
  ENV_TOKEN,
  PROTOCOL_VERSION,
  type Capabilities,
  type GatewayFrame,
  type RejectReason,
} from '@durio/protocol';
import { parseHostFrame } from './hostFrame.ts';

/** 宿主拉起 Gateway 时经环境变量交付的控制通道参数。 */
export type ControlConfig = { socketPath: string; token: string; instanceId: string };

export type ControlOutcome =
  | { kind: 'rejected'; reason: RejectReason }
  | { kind: 'hostGone'; afterWelcome: boolean }
  /** 宿主发来的帧不符合协议；Gateway 不把它当作连接成功，关闭通道。 */
  | { kind: 'protocolError'; detail: string };

export function readControlConfig(env: NodeJS.ProcessEnv): ControlConfig {
  const [socketPath, token, instanceId] = [env[ENV_SOCKET], env[ENV_TOKEN], env[ENV_INSTANCE]];
  if (!socketPath || !token || !instanceId) {
    const missing = [ENV_SOCKET, ENV_TOKEN, ENV_INSTANCE].filter((name) => !env[name]);
    throw new Error(`missing control channel environment: ${missing.join(', ')}`);
  }
  return { socketPath, token, instanceId };
}

/**
 * 连接宿主、发送 Hello，并在连接期间保持运行。
 * 被拒绝时返回原因；收到不合协议的帧返回 protocolError；宿主关闭连接（含宿主退出）时返回 hostGone。
 * 连接本身失败时 reject。
 */
export function runControlChannel(
  config: ControlConfig,
  capabilities: Capabilities,
  onWelcome: () => void,
): Promise<ControlOutcome> {
  return new Promise((resolve, reject) => {
    const socket = connect(config.socketPath);
    let welcomed = false;
    let ending: ControlOutcome | undefined;
    const end = (outcome: ControlOutcome) => {
      ending = outcome;
      socket.destroy();
    };

    socket.once('connect', () => {
      const hello: GatewayFrame = {
        type: 'hello',
        protocolVersion: PROTOCOL_VERSION,
        gatewayInstanceId: config.instanceId,
        token: config.token,
        nodeVersion: process.version,
        capabilities,
      };
      socket.write(`${JSON.stringify(hello)}\n`);
    });
    socket.once('error', reject);
    socket.once('close', () => resolve(ending ?? { kind: 'hostGone', afterWelcome: welcomed }));

    createInterface({ input: socket }).on('line', (line) => {
      if (ending) return;
      if (welcomed) return end({ kind: 'protocolError', detail: '握手后收到协议未定义的帧' });
      const parsed = parseHostFrame(line, config.instanceId);
      if (!parsed.ok) return end({ kind: 'protocolError', detail: parsed.error });
      if (parsed.frame.type === 'rejected') return end({ kind: 'rejected', reason: parsed.frame.reason });
      welcomed = true;
      onWelcome();
    });
  });
}
