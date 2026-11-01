import { test } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import net from 'node:net';
import { startEgress } from './egress.mjs';

// A fake "public" origin: an HTTP server on loopback that the fake resolver maps to a public-looking name.
// decideTarget only sees the resolved addresses, so we resolve 'pub.test' to 127.0.0.1 but override policy via a resolver trick:
// we cannot (loopback is denied by design), so this test instead verifies deny paths and the revoke behaviour against real sockets.
test('CONNECT to loopback literal is denied with 403 and recorded; plain http to private name denied; revoke destroys sockets', async () => {
  const resolve = async (h) => ({ 'private.test': ['10.0.0.9'], 'ok.test': ['93.184.216.34'] }[h] ?? []);
  const eg = await startEgress({ runId: 'r-test', resolve });
  // CONNECT loopback literal
  const status = await new Promise((res) => {
    const s = net.connect(eg.port, '127.0.0.1', () => s.write('CONNECT 127.0.0.1:22 HTTP/1.1\r\nHost: 127.0.0.1:22\r\n\r\n'));
    s.once('data', (d) => { res(d.toString().split('\r\n')[0]); s.destroy(); });
  });
  assert.match(status, /403/);
  // plain http to a name resolving private
  const code = await new Promise((res) => {
    http.get({ host: '127.0.0.1', port: eg.port, path: 'http://private.test/x', headers: { host: 'private.test' } }, (r) => { res(r.statusCode); r.resume(); });
  });
  assert.equal(code, 403);
  assert.deepEqual(eg.state.decisions.map((d) => d.verdict), ['deny', 'deny']);
  // revoke: an idle client socket gets destroyed, and new connections are refused
  const idle = net.connect(eg.port, '127.0.0.1');
  await new Promise((r) => idle.on('connect', r));
  const closed = new Promise((r) => idle.on('close', r));
  eg.revoke();
  await closed;
  const after = await new Promise((res) => { const s = net.connect(eg.port, '127.0.0.1'); s.on('close', () => res('closed')); s.on('error', () => res('error')); });
  assert.ok(after === 'closed' || after === 'error');
  await eg.close();
});
