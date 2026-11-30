import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { PROTOCOL_VERSION } from '@durio/protocol';
import { MAX_HEADER_BYTES, readToolOutput } from '../src/toolOutput.ts';
import { OUTPUT_TOKEN, header, refOf, startOutputHost, type Answer } from './fakeOutputHost.ts';

const OUTPUT = 'line 1\nline 2 — 完整输出\n';

async function readWith(answer?: Answer, token = OUTPUT_TOKEN) {
  const host = await startOutputHost(answer);
  try {
    const ref = host.put(OUTPUT);
    const source = { socketPath: host.socketPath, instanceId: 'gateway-1', runId: 'run-1', readToken: token };
    const read = await readToolOutput(source, 'call_1|fc_1', ref).then(
      (bytes) => ({ ok: true as const, text: bytes.toString('utf8') }),
      (error: Error) => ({ ok: false as const, error: error.message }),
    );
    return { read, requests: host.requests, ref };
  } finally {
    await host.close();
  }
}

test('the full output is read back over a short connection that names the run, call, blob and read token', async () => {
  const { read, requests, ref } = await readWith();

  assert.deepEqual(read, { ok: true, text: OUTPUT });
  assert.deepEqual(requests, [
    {
      type: 'readToolOutput',
      protocolVersion: PROTOCOL_VERSION,
      gatewayInstanceId: 'gateway-1',
      runId: 'run-1',
      callId: 'call_1|fc_1',
      blobId: ref.blobId,
      readToken: OUTPUT_TOKEN,
    },
  ]);
});

test('a refused read fails with the host reason and yields no content', async () => {
  const { read } = await readWith(undefined, 'wrong-token');
  assert.deepEqual(read, { ok: false, error: '宿主拒绝读取：读取资格无效或已撤销' });
});

test('anything short of the exact referenced bytes is a failure, never partial content', async () => {
  const bytes = Buffer.from(OUTPUT);
  const cases: [string, Answer, RegExp][] = [
    [
      'the connection ends early',
      (r, s) => {
        header(s, { kind: 'ok', blobId: r.blobId, byteLen: bytes.length });
        s.end(bytes.subarray(0, 4));
      },
      /长度不符/,
    ],
    [
      'more bytes than referenced',
      (r, s) => {
        header(s, { kind: 'ok', blobId: r.blobId, byteLen: bytes.length });
        s.end(Buffer.concat([bytes, Buffer.from('x')]));
      },
      /长度不符/,
    ],
    [
      'the same length but other content',
      (r, s) => {
        header(s, { kind: 'ok', blobId: r.blobId, byteLen: bytes.length });
        s.end(Buffer.from(OUTPUT.replace('1', '9')));
      },
      /哈希/,
    ],
    [
      'another blob, whatever the header says',
      (_r, s) => {
        header(s, { kind: 'ok', ...refOf(Buffer.from('other')) });
        s.end(Buffer.from('other'));
      },
      /长度不符/,
    ],
    ['a header of an unknown kind', (_r, s) => void s.end('{"kind":"maybe"}\n'), /既不是 ok 也不是 refused/],
    ['a header that is not an object', (_r, s) => void s.end('null\n'), /既不是 ok 也不是 refused/],
    ['a header that is an array', (_r, s) => void s.end('[]\n'), /既不是 ok 也不是 refused/],
    ['a refused header missing detail', (_r, s) => void s.end('{"kind":"refused"}\n'), /detail/],
    [
      'a refused header with non-string detail',
      (_r, s) => void s.end('{"kind":"refused","detail":{"toString":null}}\n'),
      /detail/,
    ],
    ['an ok header missing fields', (_r, s) => void s.end('{"kind":"ok"}\n'), /blobId|byteLen/],
    [
      'an ok header with negative byteLen',
      (r, s) => void s.end(`${JSON.stringify({ kind: 'ok', blobId: r.blobId, byteLen: -1 })}\n`),
      /blobId|byteLen/,
    ],
    ['no header at all', (_r, s) => void s.end(), /回复头之前/],
    ['an empty header line', (_r, s) => void s.end('\n'), /回复头不是合法 JSON/],
    ['a header that is not JSON', (_r, s) => void s.end('not json\n'), /回复头/],
  ];
  for (const [name, answer, expected] of cases) {
    const { read } = await readWith(answer);
    assert.equal(read.ok, false, name);
    assert.match((read as { error: string }).error, expected, name);
  }
});

test('a host that cannot be reached is a failure', async () => {
  const source = { socketPath: '/nonexistent/durio.sock', instanceId: 'g', runId: 'r', readToken: 't' };
  await assert.rejects(readToolOutput(source, 'c', refOf(Buffer.from(''))), /读取连接失败/);
});

test('streaming output aborts immediately when body exceeds ref.byteLen even before EOF', async () => {
  const bytes = Buffer.from(OUTPUT);
  const openSockets: import('node:net').Socket[] = [];
  const host = await startOutputHost((r, s) => {
    openSockets.push(s);
    header(s, { kind: 'ok', blobId: r.blobId, byteLen: bytes.length });
    // Send more bytes than ref.byteLen and deliberately keep the socket open.
    s.write(Buffer.concat([bytes, Buffer.alloc(64, 0x78)]));
  });
  try {
    const ref = host.put(OUTPUT);
    const source = { socketPath: host.socketPath, instanceId: 'gateway-1', runId: 'run-1', readToken: OUTPUT_TOKEN };
    const deadline = new Promise<never>((_, reject) =>
      setTimeout(() => reject(new Error('readToolOutput waited for EOF instead of capping bytes')), 300),
    );
    await assert.rejects(Promise.race([readToolOutput(source, 'call_1|fc_1', ref), deadline]), /长度不符/);
  } finally {
    for (const s of openSockets) s.destroy();
    await host.close();
  }
});

test('negative or unsafe ref.byteLen is rejected before opening a socket', async () => {
  const source = { socketPath: '/nonexistent/durio.sock', instanceId: 'g', runId: 'r', readToken: 't' };
  for (const byteLen of [-1, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 1]) {
    await assert.rejects(readToolOutput(source, 'c', { blobId: 'a'.repeat(64), byteLen }), /长度/);
  }
});

test('a stalled output peer times out cleanly instead of hanging forever', async () => {
  const openSockets: import('node:net').Socket[] = [];
  const host = await startOutputHost((_r, s) => {
    openSockets.push(s);
    // Deliberately never write or close.
  });
  try {
    const ref = host.put(OUTPUT);
    const source = { socketPath: host.socketPath, instanceId: 'gateway-1', runId: 'run-1', readToken: OUTPUT_TOKEN };
    await assert.rejects(readToolOutput(source, 'call_1|fc_1', ref, { timeoutMs: 50 }), /超时/);
  } finally {
    for (const s of openSockets) s.destroy();
    await host.close();
  }
});

test('an oversized header without newline is rejected immediately and chunked valid responses stream cleanly', async () => {
  const openSockets: import('node:net').Socket[] = [];
  const oversized = await startOutputHost((_r, s) => {
    openSockets.push(s);
    s.write(Buffer.alloc(MAX_HEADER_BYTES + 16, 0x61));
  });
  try {
    const ref = oversized.put(OUTPUT);
    const source = {
      socketPath: oversized.socketPath,
      instanceId: 'gateway-1',
      runId: 'run-1',
      readToken: OUTPUT_TOKEN,
    };
    const deadline = new Promise<never>((_, reject) => setTimeout(() => reject(new Error('header cap hung')), 300));
    await assert.rejects(Promise.race([readToolOutput(source, 'call_1|fc_1', ref), deadline]), /回复头超过长度上限/);
  } finally {
    for (const s of openSockets) s.destroy();
    await oversized.close();
  }

  // Chunked header + chunked body across multiple writes verifies incremental hashing.
  const bytes = Buffer.from(OUTPUT);
  const { read } = await readWith((r, s) => {
    const line = `${JSON.stringify({ kind: 'ok', blobId: r.blobId, byteLen: bytes.length })}\n`;
    s.write(line.slice(0, 12));
    setTimeout(() => {
      s.write(line.slice(12));
      s.write(bytes.subarray(0, 7));
      setTimeout(() => s.end(bytes.subarray(7)), 10);
    }, 10);
  });
  assert.deepEqual(read, { ok: true, text: OUTPUT });
});
