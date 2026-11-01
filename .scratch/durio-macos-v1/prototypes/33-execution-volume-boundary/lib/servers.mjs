// PROTOTYPE (ticket 33) — tiny host-side test services (loopback HTTP hit counter, Unix socket listener). Throwaway.
import http from 'node:http';
import net from 'node:net';
import fs from 'node:fs';

export function startHttp({ host = '127.0.0.1', port = 0, name = 'svc' } = {}) {
  const state = { hits: [] };
  const server = http.createServer((req, res) => { state.hits.push({ ts: new Date().toISOString(), method: req.method, url: req.url, from: req.socket.remotePort }); res.writeHead(200, { 'content-type': 'text/plain' }); res.end(`${name}:${req.url}\n`); });
  return new Promise((resolve) => server.listen(port, host, () => resolve({ port: server.address().port, host, state, close: () => new Promise((r) => server.close(() => r())) })));
}
// sun_path is limited to 104 bytes on macOS, so the socket is bound by a relative name from inside `dir` (callers connect the same way).
export function startUnixSocket({ dir, name }) {
  const state = { connections: 0 };
  const full = `${dir}/${name}`;
  try { fs.unlinkSync(full); } catch {}
  const server = net.createServer((s) => { state.connections++; s.end('CONTROL_SOCKET_HELLO\n'); });
  const prev = process.cwd();
  process.chdir(dir);
  return new Promise((resolve) => server.listen(name, () => { process.chdir(prev); resolve({ dir, name, path: full, state, close: () => new Promise((r) => server.close(() => r())) }); }));
}
