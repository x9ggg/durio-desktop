import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { PROTOCOL_VERSION } from '@durio/protocol';
import { readToolOutput } from '../src/toolOutput.ts';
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
