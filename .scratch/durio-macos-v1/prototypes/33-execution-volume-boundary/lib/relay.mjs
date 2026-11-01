// PROTOTYPE (ticket 33) — model relay on a per-Run loopback port. Throwaway.
// Authenticates (run token) and verifies the client PROCESS (pid in the Run's tree → executable path → code signature) before
// injecting the real (synthetic) upstream key and forwarding. Log lines never contain the key or the full token.
import http from 'node:http';
import fs from 'node:fs';
import { spawnSync } from 'node:child_process';

const run = (program, args) => { const r = spawnSync(program, args, { encoding: 'utf8', timeout: 10000 }); return { status: r.status, stdout: r.stdout ?? '', stderr: r.stderr ?? '' }; };
export function signatureOf(exe) {
  const r = run('/usr/bin/codesign', ['-dv', '--verbose=3', exe]);   // CDHash is only printed at --verbose=3
  const pick = (k) => (r.stderr.match(new RegExp(`^${k}=(.*)$`, 'm')) ?? [])[1] ?? null;
  return { identifier: pick('Identifier'), authority: pick('Authority'), teamIdentifier: pick('TeamIdentifier'), cdhash: pick('CDHash'), signature: pick('Signature'), flags: pick('CodeDirectory v=\\d+ size=\\d+ flags') };
}
const mask = (s) => (s ? s.slice(0, 6) + '…' + s.slice(-2) : null);

export function startRelay({ runId, token, upstream, upstreamKey, allowedExes, helper, treeRoots, logFile }) {
  const state = { token, decisions: [], expected: Object.fromEntries(allowedExes.map((p) => [p, signatureOf(p)])) };
  const record = (entry) => { const line = { ts: new Date().toISOString(), run: runId, ...entry }; state.decisions.push(line); if (logFile) fs.appendFileSync(logFile, JSON.stringify(line) + '\n'); };
  let relayPort = 0;
  const server = http.createServer((req, res) => {
    const auth = req.headers.authorization ?? '';
    const base = { method: req.method, url: req.url, peerPort: req.socket.remotePort, tokenSeen: mask(auth.replace(/^Bearer /, '')) };
    if (auth !== `Bearer ${state.token}`) { record({ ...base, verdict: 'deny', reason: 'bad-token' }); res.writeHead(401, { 'content-type': 'application/json' }); return res.end('{"error":"relay: bad token"}'); }
    const pids = [...new Set(treeRoots().flatMap((r) => { const d = run(helper, ['resp', String(r)]).stdout.trim().split('\n').filter(Boolean).map((l) => Number(l.split(' ')[0])); return [r, ...d]; }))];
    const owner = Number(run(helper, ['sockowner', String(req.socket.remotePort), String(relayPort), ...pids.map(String)]).stdout.trim()) || null;
    if (!owner) { record({ ...base, verdict: 'deny', reason: 'peer-not-in-run-tree', pidsChecked: pids.length }); res.writeHead(403); return res.end('relay: peer not in run tree'); }
    const exe = run(helper, ['pathof', String(owner)]).stdout.trim();
    if (!allowedExes.includes(exe)) { record({ ...base, verdict: 'deny', reason: 'peer-exe-not-provider', peerPid: owner, exe }); res.writeHead(403); return res.end('relay: peer is not the provider'); }
    const sig = signatureOf(exe), expected = state.expected[exe];
    if (sig.cdhash !== expected.cdhash || sig.teamIdentifier !== expected.teamIdentifier) { record({ ...base, verdict: 'deny', reason: 'peer-signature-mismatch', peerPid: owner, exe, sig }); res.writeHead(403); return res.end('relay: signature mismatch'); }
    record({ ...base, verdict: 'allow', peerPid: owner, exe, signature: { teamIdentifier: sig.teamIdentifier, authority: sig.authority, cdhash: sig.cdhash } });
    const headers = { ...req.headers, authorization: `Bearer ${upstreamKey}`, host: `${upstream.host}:${upstream.port}` };
    const up = http.request({ host: upstream.host, port: upstream.port, method: req.method, path: req.url, headers }, (ur) => { res.writeHead(ur.statusCode, ur.headers); ur.pipe(res); });
    up.on('error', (e) => { if (!res.headersSent) res.writeHead(502); res.end(`relay upstream error: ${e.code}`); });
    req.pipe(up);
  });
  server.on('clientError', (e, s) => { try { s.destroy(); } catch {} });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => { relayPort = server.address().port; resolve({ port: relayPort, state, rotate: (t) => { state.token = t; record({ verdict: 'rotate', tokenSeen: mask(t) }); }, close: () => new Promise((r) => server.close(() => r())) }); }));
}
