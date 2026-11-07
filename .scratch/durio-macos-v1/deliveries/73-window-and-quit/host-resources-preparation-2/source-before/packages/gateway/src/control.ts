import { connect } from 'node:net';
import { createInterface } from 'node:readline';
import {
  ENV_INSTANCE,
  ENV_SOCKET,
  ENV_TOKEN,
  PROTOCOL_VERSION,
  type Capabilities,
  type GatewayFrame,
  type HostFrame,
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

/** 握手后宿主发来的 Run 命令（含宿主对 ToolCall 的回复与对事件的确认）。 */
export type RunCommand = Extract<HostFrame, { type: 'startRun' | 'abortRun' | 'toolExecFinished' | 'runEventsAcked' }>;
/** Gateway 在握手后经控制连接发给宿主的帧：Run 事件（hello 与 readToolOutput 只作连接首帧）。 */
export type GatewayEvent = Exclude<GatewayFrame, { type: 'hello' | 'readToolOutput' }>;
export type SendEvent = (event: GatewayEvent) => void;

export type ChannelHandlers = {
  onWelcome?: () => void;
  onCommand?: (command: RunCommand, send: SendEvent) => void;
};

export function readControlConfig(env: NodeJS.ProcessEnv): ControlConfig {
  const [socketPath, token, instanceId] = [env[ENV_SOCKET], env[ENV_TOKEN], env[ENV_INSTANCE]];
  if (!socketPath || !token || !instanceId) {
    const missing = [ENV_SOCKET, ENV_TOKEN, ENV_INSTANCE].filter((name) => !env[name]);
    throw new Error(`missing control channel environment: ${missing.join(', ')}`);
  }
  return { socketPath, token, instanceId };
}

/**
 * 连接宿主、发送 Hello，并在连接期间保持运行；握手后把宿主的 Run 命令交给 `onCommand`。
 * 被拒绝时返回原因；收到不合协议的帧返回 protocolError；宿主关闭连接（含宿主退出）时返回 hostGone。
 * 连接本身失败时 reject。
 */
export function runControlChannel(
  config: ControlConfig,
  capabilities: Capabilities,
  handlers: ChannelHandlers,
): Promise<ControlOutcome> {
  return new Promise((resolve, reject) => {
    const socket = connect(config.socketPath);
    let welcomed = false;
    let ending: ControlOutcome | undefined;
    const end = (outcome: ControlOutcome) => {
      ending = outcome;
      socket.destroy();
    };
    const send: SendEvent = (event) => {
      if (!ending && !socket.destroyed) socket.write(`${JSON.stringify(event)}\n`);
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
      const parsed = parseHostFrame(line, config.instanceId, welcomed ? 'connected' : 'handshake');
      if (!parsed.ok) return end({ kind: 'protocolError', detail: parsed.error });
      const outcome = dispatch(parsed.frame, handlers, send);
      if (outcome === 'welcomed') welcomed = true;
      else if (outcome) end(outcome);
    });
  });
}

/** 把一帧已校验的宿主帧交给对应的处理者；返回握手结果或需要结束通道的结论。 */
function dispatch(
  frame: HostFrame,
  handlers: ChannelHandlers,
  send: SendEvent,
): 'welcomed' | ControlOutcome | undefined {
  switch (frame.type) {
    case 'rejected':
      return { kind: 'rejected', reason: frame.reason };
    case 'welcome':
      handlers.onWelcome?.();
      return 'welcomed';
    default:
      handlers.onCommand?.(frame, send);
      return undefined;
  }
}
