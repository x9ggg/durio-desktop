// PROTOTYPE (ticket 29) — egress broker: HTTP CONNECT + plain HTTP forward proxy on a per-Run loopback port.
// Resolves DNS itself, judges every connection by resolved address (lib/net.mjs), records, and can revoke. Throwaway.
import http from 'node:http';
import net from 'node:net';
import dns from 'node:dns/promises';
import { appendFileSync } from 'node:fs';
import { decideTarget } from './net.mjs';

const resolveAll = async (host) => (await dns.lookup(host, { all: true, verbatim: true })).map((r) => r.address);

export function startEgress({ runId, logFile, resolve = resolveAll, host = '127.0.0.1' }) {
  const state = { runId, revoked: false, sockets: new Set(), decisions: [] };
  const record = (entry) => {
    const line = { ts: new Date().toISOString(), run: runId, ...entry };
    state.decisions.push(line);
    if (logFile) appendFileSync(logFile, JSON.stringify(line) + '\n');
  };
  // every tracked socket gets a no-op error listener: a client reset (ECONNRESET) must never take the broker down (ticket 33 fix)
  const track = (s) => { if (!s || state.sockets.has(s)) return; state.sockets.add(s); s.on('error', () => {}); s.on('close', () => state.sockets.delete(s)); };

  const server = http.createServer(async (req, res) => {
    // plain HTTP forward proxy: absolute-form request line
    track(req.socket);
    let url;
    try { url = new URL(req.url); } catch { res.writeHead(400); return res.end('egress: absolute URL required'); }
    const port = Number(url.port || 80);
    const d = await decideTarget(url.hostname, port, state, resolve);
    record({ kind: 'http', method: req.method, host: url.hostname, port, verdict: d.allow ? 'allow' : 'deny', reason: d.reason, resolved: d.resolved?.map((r) => r.addr), denied: d.denied });
    if (!d.allow) { res.writeHead(403, { 'x-egress-reason': d.reason }); return res.end(`egress deny: ${d.reason}`); }
    const headers = { ...req.headers }; delete headers['proxy-connection'];
    const up = http.request({ host: d.connectTo, port, method: req.method, path: url.pathname + url.search, headers, setHost: false }, (ur) => {
      res.writeHead(ur.statusCode, ur.headers); ur.on('error', () => {}); ur.pipe(res);
    });
    req.on('error', () => up.destroy()); res.on('error', () => {});
    track(up.socket ?? up); up.on('socket', (s) => track(s));
    up.on('error', (e) => { if (!res.headersSent) res.writeHead(502); res.end(`egress upstream error: ${e.code}`); });
    req.pipe(up);
  });

  server.on('connect', async (req, clientSocket, head) => {
    track(clientSocket);
    clientSocket.on('error', () => {});
    const [hostPart, portPart] = req.url.lastIndexOf(':') > req.url.lastIndexOf(']') ? [req.url.slice(0, req.url.lastIndexOf(':')), req.url.slice(req.url.lastIndexOf(':') + 1)] : [req.url, '443'];
    const port = Number(portPart);
    const d = await decideTarget(hostPart, port, state, resolve);
    record({ kind: 'connect', host: hostPart, port, verdict: d.allow ? 'allow' : 'deny', reason: d.reason, resolved: d.resolved?.map((r) => r.addr), denied: d.denied });
    if (!d.allow) { clientSocket.end(`HTTP/1.1 403 Forbidden\r\nX-Egress-Reason: ${d.reason}\r\nConnection: close\r\n\r\n`); return; }
    const up = net.connect({ host: d.connectTo, port }, () => {
      clientSocket.write('HTTP/1.1 200 Connection Established\r\n\r\n');
      if (head?.length) up.write(head);
      up.pipe(clientSocket); clientSocket.pipe(up);
    });
    track(up);
    up.on('error', (e) => { try { clientSocket.end(`HTTP/1.1 502 Bad Gateway\r\nX-Egress-Reason: upstream-${e.code}\r\n\r\n`); } catch {} });
    clientSocket.on('error', () => up.destroy());
  });

  server.on('connection', (s) => { s.on('error', () => {}); if (state.revoked) s.destroy(); else track(s); });
  server.on('clientError', (e, s) => { try { s.destroy(); } catch {} });

  const revoke = () => {
    state.revoked = true;
    record({ kind: 'revoke', open: state.sockets.size });
    for (const s of state.sockets) s.destroy();
  };
  const close = () => new Promise((r) => { revoke(); server.close(() => r()); });

  return new Promise((resolveStart) => {
    server.listen(0, host, () => resolveStart({ port: server.address().port, host, state, revoke, close, server }));
  });
}
