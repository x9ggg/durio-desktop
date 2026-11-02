// 取回宿主已保存的完整工具输出（票 21 补充：大对象只以 Blob 引用出现在控制帧里）。
// 在控制 socket 的同一地址上另开短连接：首帧 readToolOutput，宿主回一行头，成功时随后是 Blob 的原始字节。
// 只有头、长度与内容哈希都与引用一致时才算取回；其余一律失败，不返回部分内容。
import { createHash } from 'node:crypto';
import { connect } from 'node:net';
import { PROTOCOL_VERSION, type GatewayFrame, type ToolOutputRef } from '@durio/protocol';

/** 读取一个 Run 的工具输出所需的宿主地址与身份；`readToken` 来自该 Run 的 startRun。 */
export type ToolOutputSource = { socketPath: string; instanceId: string; runId: string; readToken: string };

export function readToolOutput(source: ToolOutputSource, callId: string, ref: ToolOutputRef): Promise<Buffer> {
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
    const chunks: Buffer[] = [];
    let failed: Error | undefined;
    socket.once('connect', () => socket.write(`${JSON.stringify(request)}\n`));
    socket.on('data', (chunk: Buffer) => chunks.push(chunk));
    socket.once('error', (error) => (failed = new Error(`读取连接失败：${error.message}`)));
    socket.once('close', () => {
      if (failed) return reject(failed);
      try {
        resolve(verified(Buffer.concat(chunks), ref));
      } catch (error) {
        reject(error);
      }
    });
  });
}

/** 宿主的完整回复（头＋字节）→ 与引用完全一致的内容；否则抛出原因。 */
function verified(received: Buffer, ref: ToolOutputRef): Buffer {
  const end = received.indexOf(0x0a);
  if (end < 0) throw new Error('读取连接在回复头之前结束');
  checkHeader(received.subarray(0, end), ref);
  const body = received.subarray(end + 1);
  if (body.length !== ref.byteLen) throw new Error(`内容长度不符：收到 ${body.length} 字节，应为 ${ref.byteLen}`);
  if (createHash('sha256').update(body).digest('hex') !== ref.blobId) throw new Error('内容哈希与 Blob 标识不符');
  return body;
}

/** 回复头必须是宿主对这个引用的 ok；refused 带出宿主的原因。 */
function checkHeader(line: Buffer, ref: ToolOutputRef) {
  let header: unknown;
  try {
    header = JSON.parse(line.toString('utf8'));
  } catch {
    throw new Error('回复头不是合法 JSON');
  }
  const h = (typeof header === 'object' && header !== null ? header : {}) as Record<string, unknown>;
  if (h.kind === 'refused') throw new Error(`宿主拒绝读取：${String(h.detail)}`);
  if (h.kind !== 'ok' || h.blobId !== ref.blobId || h.byteLen !== ref.byteLen) throw new Error('回复头与引用不符');
}
