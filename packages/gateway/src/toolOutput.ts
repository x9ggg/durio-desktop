// 取回宿主已保存的完整工具输出（票 21 补充：大对象只以 Blob 引用出现在控制帧里）。
// 在控制 socket 的同一地址上另开短连接：首帧 readToolOutput，宿主回一行头，成功时随后是 Blob 的原始字节。
// 只有头、长度与内容哈希都与引用一致时才算取回；其余一律失败，不返回部分内容。
import { createHash } from 'node:crypto';
import { connect } from 'node:net';
import { PROTOCOL_VERSION, type GatewayFrame, type ToolOutputHeader, type ToolOutputRef } from '@durio/protocol';

/** 读取短连接的空闲超时上限（毫秒）；对端卡住时主动断开，避免 Run 永久挂起。 */
export const TOOL_OUTPUT_TIMEOUT_MS = 30_000;
/** 回复头单行字节上限，防止无换行畸形数据撑爆内存。 */
export const MAX_HEADER_BYTES = 64 * 1024;

/** 读取一个 Run 的工具输出所需的宿主地址与身份；`readToken` 来自该 Run 的 startRun。 */
export type ToolOutputSource = { socketPath: string; instanceId: string; runId: string; readToken: string };
export type ToolOutputOptions = { timeoutMs?: number };

export function readToolOutput(
  source: ToolOutputSource,
  callId: string,
  ref: ToolOutputRef,
  { timeoutMs = TOOL_OUTPUT_TIMEOUT_MS }: ToolOutputOptions = {},
): Promise<Buffer> {
  if (!Number.isSafeInteger(ref.byteLen) || ref.byteLen < 0) {
    return Promise.reject(new Error(`内容长度不合法：${String(ref.byteLen)}`));
  }
  const request: GatewayFrame = {
    type: 'readToolOutput',
    protocolVersion: PROTOCOL_VERSION,
    gatewayInstanceId: source.instanceId,
    runId: source.runId,
    callId,
    blobId: ref.blobId,
    readToken: source.readToken,
  };
  return new Promise((resolve, reject) => {
    const socket = connect(source.socketPath);
    const headerChunks: Buffer[] = [];
    let headerBytes = 0;
    let headerDone = false;
    const bodyChunks: Buffer[] = [];
    let bodyBytes = 0;
    const hash = createHash('sha256');
    let failed: Error | undefined;

    const fail = (error: Error) => {
      if (failed) return;
      failed = error;
      socket.destroy();
    };

    const appendBody = (slice: Buffer) => {
      if (slice.length === 0) return;
      bodyBytes += slice.length;
      if (bodyBytes > ref.byteLen) {
        fail(new Error(`内容长度不符：收到超过 ${ref.byteLen} 字节，应为 ${ref.byteLen}`));
        return;
      }
      hash.update(slice);
      bodyChunks.push(slice);
    };

    socket.setTimeout(timeoutMs);
    socket.once('timeout', () => fail(new Error(`读取工具输出超时（${timeoutMs} ms）`)));
    socket.once('connect', () => {
      if (!failed && !socket.destroyed) socket.write(`${JSON.stringify(request)}\n`);
    });
    socket.on('data', (chunk: Buffer) => {
      if (failed) return;
      if (headerDone) {
        appendBody(chunk);
        return;
      }
      const nl = chunk.indexOf(0x0a);
      if (nl < 0) {
        headerBytes += chunk.length;
        if (headerBytes > MAX_HEADER_BYTES) {
          fail(new Error(`回复头超过长度上限（${MAX_HEADER_BYTES} 字节）`));
          return;
        }
        headerChunks.push(chunk);
        return;
      }
      const headPart = chunk.subarray(0, nl);
      headerBytes += headPart.length;
      if (headerBytes > MAX_HEADER_BYTES) {
        fail(new Error(`回复头超过长度上限（${MAX_HEADER_BYTES} 字节）`));
        return;
      }
      headerChunks.push(headPart);
      const headerLine = headerChunks.length === 1 ? headerChunks[0]! : Buffer.concat(headerChunks, headerBytes);
      headerChunks.length = 0;
      try {
        const header = parseHeader(headerLine);
        if (header.kind === 'refused') return fail(new Error(`宿主拒绝读取：${header.detail}`));
        if (header.byteLen !== ref.byteLen) {
          return fail(new Error(`内容长度不符：回复头声明 ${header.byteLen} 字节，应为 ${ref.byteLen}`));
        }
        if (header.blobId !== ref.blobId) {
          return fail(new Error('内容哈希与 Blob 标识不符'));
        }
      } catch (error) {
        return fail(error instanceof Error ? error : new Error(String(error)));
      }
      headerDone = true;
      appendBody(chunk.subarray(nl + 1));
    });
    socket.on('error', (error) => fail(new Error(`读取连接失败：${error.message}`)));
    socket.once('close', () => {
      socket.setTimeout(0);
      if (failed) return reject(failed);
      if (!headerDone) return reject(new Error('读取连接在回复头之前结束'));
      if (bodyBytes !== ref.byteLen) {
        return reject(new Error(`内容长度不符：收到 ${bodyBytes} 字节，应为 ${ref.byteLen}`));
      }
      if (hash.digest('hex') !== ref.blobId) {
        return reject(new Error('内容哈希与 Blob 标识不符'));
      }
      resolve(Buffer.concat(bodyChunks, bodyBytes));
    });
  });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** 校验宿主的回复头形状：`ok` 须带字符串 `blobId` 与非负安全整数 `byteLen`；`refused` 须带字符串 `detail`。 */
function parseHeader(line: Buffer): ToolOutputHeader {
  let raw: unknown;
  try {
    raw = JSON.parse(line.toString('utf8'));
  } catch {
    throw new Error('回复头不是合法 JSON');
  }
  if (!isRecord(raw)) throw new Error('回复头既不是 ok 也不是 refused');
  if (raw.kind === 'refused') {
    if (typeof raw.detail !== 'string') throw new Error('回复头 refused 缺少有效的 detail 字段');
    return { kind: 'refused', detail: raw.detail };
  }
  if (raw.kind === 'ok') {
    if (typeof raw.blobId !== 'string' || !Number.isSafeInteger(raw.byteLen) || (raw.byteLen as number) < 0) {
      throw new Error('回复头 ok 缺少有效的 blobId 或 byteLen 字段');
    }
    return { kind: 'ok', blobId: raw.blobId, byteLen: raw.byteLen as number };
  }
  throw new Error('回复头既不是 ok 也不是 refused');
}
