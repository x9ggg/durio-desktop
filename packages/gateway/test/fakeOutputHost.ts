// 宿主读取接缝的替身：在临时目录的 Unix socket 上按协议应答 readToolOutput（只用合成内容）。
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer, type Socket } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { GatewayFrame, ToolOutputRef } from '@durio/protocol';

type ReadRequest = Extract<GatewayFrame, { type: 'readToolOutput' }>;
/** 对一次读取的应答方式；默认按已保存的内容如实回复。 */
export type Answer = (request: ReadRequest, socket: Socket, saved: Buffer | undefined) => void;

export const OUTPUT_TOKEN = 'synthetic-tool-output-token';

export const refOf = (bytes: Buffer): ToolOutputRef => ({
  blobId: createHash('sha256').update(bytes).digest('hex'),
  byteLen: bytes.length,
});

export function header(socket: Socket, value: unknown) {
  socket.write(`${JSON.stringify(value)}\n`);
}

const honest: Answer = (request, socket, saved) => {
  if (request.readToken !== OUTPUT_TOKEN || !saved) {
    header(socket, { kind: 'refused', detail: '读取资格无效或已撤销' });
    return void socket.end();
  }
  header(socket, { kind: 'ok', blobId: request.blobId, byteLen: saved.length });
  socket.end(saved);
};

export async function startOutputHost(answer: Answer = honest) {
  const dir = mkdtempSync(join(tmpdir(), 'durio-out-'));
  const socketPath = join(dir, 'gateway.sock');
  const blobs = new Map<string, Buffer>();
  const requests: ReadRequest[] = [];
  const server = createServer((socket) => {
    let line = '';
    socket.on('data', (chunk) => {
      line += chunk.toString('utf8');
      if (!line.includes('\n')) return;
      const request = JSON.parse(line.slice(0, line.indexOf('\n'))) as ReadRequest;
      requests.push(request);
      answer(request, socket, blobs.get(request.blobId));
    });
  });
  await new Promise<void>((resolve) => server.listen(socketPath, resolve));
  return {
    socketPath,
    requests,
    /** 保存一段输出，返回它的引用。 */
    put(text: string): ToolOutputRef {
      const bytes = Buffer.from(text);
      const ref = refOf(bytes);
      blobs.set(ref.blobId, bytes);
      return ref;
    },
    async close() {
      await new Promise((resolve) => server.close(resolve));
      rmSync(dir, { recursive: true, force: true });
    },
  };
}
