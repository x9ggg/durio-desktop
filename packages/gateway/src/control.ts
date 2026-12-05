import { connect } from 'node:net';
import { createInterface, type Interface } from 'node:readline';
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

/** 单条控制帧的字节上限：足以承载含多轮上下文的 `startRun`，同时防止无换行畸形流撑爆内存。 */
export const MAX_CONTROL_FRAME_BYTES = 16 * 1024 * 1024;

/** 宿主拉起 Gateway 时经环境变量交付的控制通道参数。 */
export type ControlConfig = { socketPath: string; token: string; instanceId: string };
export type ControlOptions = { maxFrameBytes?: number };

export type ControlOutcome =
  | { kind: 'rejected'; reason: RejectReason }
  | { kind: 'hostGone'; afterWelcome: boolean }
  /** 宿主发来的帧不符合协议；Gateway 不把它当作连接成功，关闭通道。 */
  | { kind: 'protocolError'; detail: string };

/** 握手后宿主发来的 Run 与控制／心跳命令（含暂停／继续步边界控制、在途追加、宿主对 ToolCall 的回复、事件确认、单向心跳与电源状态）。 */
export type RunCommand = Extract<
  HostFrame,
  {
    type:
      | 'startRun'
      | 'abortRun'
      | 'pauseRun'
      | 'resumeRun'
      | 'followUp'
      | 'toolExecFinished'
      | 'runEventsAcked'
      | 'ping'
      | 'powerState';
  }
>;
/** Gateway 在握手后经控制连接发给宿主的帧：Run 事件（hello 与 readToolOutput 只作连接首帧）。 */
export type GatewayEvent = Exclude<GatewayFrame, { type: 'hello' | 'readToolOutput' }>;
/** 发送一条控制事件；返回 `false` 表示底层的写缓冲触发背压或通道已不可写。 */
export type SendEvent = (event: GatewayEvent) => unknown;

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
 * 被拒绝时返回原因；收到不合协议的帧返回 protocolError；宿主关闭连接（含宿主退出或连接后断管）时返回 hostGone。
 * 连接本身建立失败时 reject。
 */
export function runControlChannel(
  config: ControlConfig,
  capabilities: Capabilities,
  handlers: ChannelHandlers,
  { maxFrameBytes = MAX_CONTROL_FRAME_BYTES }: ControlOptions = {},
): Promise<ControlOutcome> {
  return new Promise((resolve, reject) => {
    const socket = connect(config.socketPath);
    let connected = false;
    let welcomed = false;
    let ending: ControlOutcome | undefined;
    let settled = false;
    let lineBytes = 0;
    let rl: Interface | undefined;

    const end = (outcome: ControlOutcome) => {
      if (ending) return;
      ending = outcome;
      rl?.close();
      socket.destroy();
    };
    const send: SendEvent = (event) => {
      if (ending || socket.destroyed || !socket.writable) return false;
      return socket.write(`${JSON.stringify(event)}\n`);
    };

    socket.once('connect', () => {
      connected = true;
      const hello: GatewayFrame = {
        type: 'hello',
        protocolVersion: PROTOCOL_VERSION,
        gatewayInstanceId: config.instanceId,
        token: config.token,
        nodeVersion: process.version,
        capabilities,
      };
      if (!ending && !socket.destroyed) socket.write(`${JSON.stringify(hello)}\n`);
    });
    socket.on('error', (error) => {
      if (!connected) {
        if (settled) return;
        settled = true;
        rl?.close();
        socket.destroy();
        reject(error);
        return;
      }
      // 连接建立后的 EPIPE / ECONNRESET 视为宿主断开，干净退出而不让进程异常崩溃。
      end({ kind: 'hostGone', afterWelcome: welcomed });
    });
    socket.once('close', () => {
      rl?.close();
      if (settled) return;
      settled = true;
      resolve(ending ?? { kind: 'hostGone', afterWelcome: welcomed });
    });

    // 在 readline 缓存之前按字节核对当前行长度，阻止无换行超大流占满内存。
    socket.on('data', (chunk: Buffer | string) => {
      if (ending) return;
      const buf = typeof chunk === 'string' ? Buffer.from(chunk) : chunk;
      let offset = 0;
      while (offset < buf.length) {
        const nl = buf.indexOf(0x0a, offset);
        if (nl < 0) {
          lineBytes += buf.length - offset;
          if (lineBytes > maxFrameBytes) {
            end({ kind: 'protocolError', detail: `控制帧超过长度上限（${maxFrameBytes} 字节）` });
          }
          return;
        }
        lineBytes += nl - offset;
        if (lineBytes > maxFrameBytes) {
          end({ kind: 'protocolError', detail: `控制帧超过长度上限（${maxFrameBytes} 字节）` });
          return;
        }
        lineBytes = 0;
        offset = nl + 1;
      }
    });

    rl = createInterface({ input: socket });
    rl.on('error', () => {});
    rl.on('line', (line) => {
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
