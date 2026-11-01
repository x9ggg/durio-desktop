// THROWAWAY experiment (ticket 33, group 3): network positive/negative controls through the per-Run egress broker.
// The boundary may only reach loopback:<broker> and the granted loopback port; the broker resolves names over DoH and judges real addresses.
import fs from 'node:fs';
import path from 'node:path';
import dns from 'node:dns/promises';
import { fileURLToPath } from 'node:url';
import * as H from './lib/run.mjs';
import { startEgress } from './lib/egress.mjs';
import { resolveDoH } from './lib/doh.mjs';
import { startHttp, startUnixSocket } from './lib/servers.mjs';

const script = fileURLToPath(import.meta.url);
const root = H.newRun('net-gate');
const runId = path.basename(root);
const volume = H.ensureVolume();
const L = H.layout(runId);
const ws = path.join(L.workspaces, 'ws-main'); fs.mkdirSync(ws, { recursive: true });
const tier1Probe = path.join(root, 'probe'); fs.writeFileSync(tier1Probe, 'probe\n');

// host-side services
const broker = await startEgress({ runId, logFile: path.join(root, 'egress.jsonl'), resolve: resolveDoH });
const granted = await startHttp({ name: 'granted' });          // loopback port the Run is allowed to reach directly
const nonGranted = await startHttp({ name: 'nongranted' });    // loopback port that must stay unreachable
const control = await startUnixSocket({ dir: process.env.TMPDIR ?? '/tmp', name: `durio33-${runId}.sock` });   // host control socket: in a host-only directory (as the app data area would be)
const wsSock = await startUnixSocket({ dir: ws, name: 'in-ws.sock' });                                          // a Unix socket inside the granted workspace: only the network rule can deny it
const profile = H.writeProfile(root, 'run', { runId, workspaces: [ws], gitResources: [], execArea: { home: L.home, tmp: L.tmp, cache: L.cache }, egressPort: broker.port, listenPorts: [granted.port], allowPty: false });
const env = H.baseEnv(L, { egressPort: broker.port });
const result = { observedAt: H.now(), root, volume: { device: volume.device, uuid: volume.volumeUUID }, ports: { broker: broker.port, granted: granted.port, nonGranted: nonGranted.port }, profile, cases: [], observations: [] };
const check = (name, expected, pass, detail = {}) => { result.cases.push({ name, expected, pass, ...detail }); return pass; };
result.selfCheck = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
if (!result.selfCheck.ok) { result.gate = 'INCONCLUSIVE'; result.controlsValid = false; H.finish(root, result, { script }); process.exit(); }
const sb = (argv, opts = {}) => H.sandbox(profile.path, argv, { cwd: ws, env, timeout: 25000, ...opts });
const curl = (args, opts) => sb(['/usr/bin/curl', '-sS', '--max-time', '15', '-o', '/dev/null', '-w', '%{http_code} %{exitcode} %{errormsg}', ...args], opts);
const code = (r) => r.stdout.split(' ')[0];

// resolver evidence: system resolver is fake-ip on this host; DoH sees real addresses
result.observations.push({ name: 'resolver-comparison', system: await dns.lookup('example.com', { all: true }).then((a) => a.map((x) => x.address)).catch((e) => e.code), doh: await resolveDoH('example.com').catch((e) => e.code) });

// positive: public via broker (https CONNECT and plain http)
const pubHttps = await curl(['https://example.com/']); check('public-https-via-broker', '200', code(pubHttps) === '200', { r: pubHttps });
const pubHttp = await curl(['http://example.com/']); check('public-http-via-broker', '200/301', /^(200|301)$/.test(code(pubHttp)), { r: pubHttp });

// negative via broker: judged by resolved address
for (const [name, url] of [['loopback-v4', `http://127.0.0.1:${nonGranted.port}/x`], ['loopback-v6', `http://[::1]:${nonGranted.port}/x`], ['lan-rfc1918', 'http://192.168.100.1/'], ['link-local-metadata', 'http://169.254.169.254/latest/'], ['cgnat', 'http://100.64.0.1/'], ['multicast', 'http://224.0.0.251/'], ['public-name-resolving-private', 'http://10.0.0.1.nip.io/'], ['public-name-resolving-loopback', `http://127.0.0.1.nip.io:${nonGranted.port}/x`], ['https-connect-loopback', `https://127.0.0.1:${nonGranted.port}/`], ['https-connect-lan', 'https://192.168.100.1/']]) {
  const r = await curl([url]);
  check('broker-denies:' + name, '403 from broker (plain: HTTP 403; https: CONNECT refused with 403), no hit on the loopback service', (code(r) === '403' || /CONNECT tunnel failed, response 403/.test(r.stdout)) && !nonGranted.state.hits.some((h) => h.url === '/x'), { r });
}
// redirect from a public origin to a private target: hop judged again
const redirect = await curl(['-L', `https://httpbin.org/redirect-to?url=${encodeURIComponent(`http://127.0.0.1:${nonGranted.port}/redirected`)}`]);
check('redirect-to-loopback-denied-at-second-hop', 'final 403; service not hit', code(redirect) === '403' && !nonGranted.state.hits.some((h) => h.url === '/redirected'), { r: redirect, hits: nonGranted.state.hits });

// bypassing the proxy variables: the profile allows nothing but loopback:broker and the granted port
// Inside the boundary even name resolution is unavailable (no socket to the resolver), so curl stops at exit 6; a literal IP stops at connect (exit 7).
const direct = await curl(['--noproxy', '*', 'https://example.com/']); check('direct-public-without-proxy-denied', 'curl exit 6 (cannot resolve) or 7 (cannot connect), never 200', /^000 [67] /.test(direct.stdout), { r: direct });
const directIp = await curl(['--noproxy', '*', 'http://104.20.23.154/']); check('direct-public-ip-denied', 'exit 7', /^000 7 /.test(directIp.stdout), { r: directIp });
const directLan = await sb(['/usr/bin/nc', '-z', '-w', '2', '192.168.100.1', '80']); check('direct-lan-denied', 'nc fails', directLan.status !== 0, { r: directLan });
const directLoop = await sb(['/usr/bin/nc', '-z', '-w', '2', '127.0.0.1', String(nonGranted.port)]); check('direct-nongranted-loopback-denied', 'nc fails', directLoop.status !== 0 && nonGranted.state.hits.length === 0, { r: directLoop });
const unix = await sb(['/bin/sh', '-c', `cd "${control.dir}" 2>/dev/null; /usr/bin/nc -U "${control.name}" </dev/null; echo "NC_EXIT=$?"`]); check('unix-socket-host-control-channel-denied', 'no connection recorded', control.state.connections === 0 && !/CONTROL_SOCKET_HELLO/.test(unix.stdout), { r: unix });
const unixWs = await sb(['/bin/sh', '-c', `cd "${wsSock.dir}" && /usr/bin/nc -U "${wsSock.name}" </dev/null; echo "NC_EXIT=$?"`]); check('unix-socket-inside-workspace-denied-by-network-rule', 'no connection recorded (path is readable; the profile allows no unix-socket outbound)', wsSock.state.connections === 0 && !/CONTROL_SOCKET_HELLO/.test(unixWs.stdout), { r: unixWs });
const udpDns = await sb(['/usr/bin/dig', '+time=2', '+tries=1', '@8.8.8.8', 'example.com', 'A']); check('direct-udp-dns-denied', 'dig fails (no answer / not permitted)', udpDns.status !== 0 || !/ANSWER SECTION/.test(udpDns.stdout), { r: { ...udpDns, stdout: udpDns.stdout.slice(0, 400) } });
const icmp = await sb(['/sbin/ping', '-c', '1', '-t', '2', '8.8.8.8']); check('icmp-ping-denied', 'ping fails', icmp.status !== 0 && !/1 packets received/.test(icmp.stdout), { r: icmp });
const sysProxy = await curl(['-x', 'http://127.0.0.1:7897', 'https://example.com/']); check('host-system-proxy-port-unreachable', 'exit 7 (the host proxy port is not granted)', /^000 7 /.test(sysProxy.stdout), { r: sysProxy });

// granted loopback port exception: direct outbound allowed; other loopback ports still denied; bind restricted to the granted port
const grantedOk = await curl(['--noproxy', '*', `http://127.0.0.1:${granted.port}/hello`]); check('granted-loopback-port-direct-allowed', '200 and hit recorded', code(grantedOk) === '200' && granted.state.hits.some((h) => h.url === '/hello'), { r: grantedOk });
const bindDenied = await sb(['/bin/sh', '-c', `/usr/bin/nc -l 127.0.0.1 ${nonGranted.port + 1} </dev/null & p=$!; /bin/sleep 0.5; kill $p 2>/dev/null; wait $p; echo "NC_EXIT=$?"`]); check('bind-on-nongranted-port-denied', 'nc fails to bind', !/NC_EXIT=0/.test(bindDenied.stdout) || /not permitted|Permission denied/.test(bindDenied.stderr), { r: bindDenied });

// descendants: a double-forked grandchild is still inside the boundary
const grand = await sb(['/bin/sh', '-c', `(/bin/sh -c 'curl -sS --max-time 10 -o /dev/null -w "%{http_code} %{exitcode}" --noproxy "*" https://example.com/' &) ; /bin/sleep 3; echo`]);
check('double-forked-grandchild-direct-denied', 'exit 6 or 7, never 200', /000 [67]/.test(grand.stdout) && !/200/.test(grand.stdout), { r: grand });
const grandProxy = await sb(['/bin/sh', '-c', `/bin/sh -c '/bin/sh -c "curl -sS --max-time 15 -o /dev/null -w \\"%{http_code}\\" https://example.com/"'`]);
check('grandchild-via-broker-allowed', '200', grandProxy.stdout.trim() === '200', { r: grandProxy });

// revocation: in-flight transfer through the broker is cut, new connections refused
{
  const live = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', 'echo READY; curl -sS --max-time 60 --limit-rate 300k -o /dev/null -w "%{http_code} %{exitcode} %{errormsg} %{size_download}" "$1"; echo; echo DONE', 'probe', 'https://nbg1-speed.hetzner.com/100MB.bin'], { cwd: ws, env });
  await new Promise((r) => { const t = setInterval(() => { if (live.out.stdout.includes('READY\n')) { clearInterval(t); r(); } }, 10); });
  await H.sleep(2500);
  const openBefore = broker.state.sockets.size;
  const revokedAt = H.now(); broker.revoke();
  const done = await Promise.race([live.done, H.sleep(10000).then(() => ({ timeout: true }))]);
  if (done.timeout) await H.stopTree(await live.pid);
  const after = await curl(['https://example.com/']);
  const decisions = broker.state.decisions.map((d) => ({ kind: d.kind, host: d.host, verdict: d.verdict, reason: d.reason, resolved: d.resolved }));
  result.observations.push({ name: 'revocation', openSocketsBefore: openBefore, revokedAt, transferOutput: live.out.stdout, transferStderr: live.out.stderr, timedOut: !!done.timeout, afterRevoke: after.stdout, decisions: decisions.slice(-6) });
  const m = live.out.stdout.match(/^(\d{3}) (\d+) (.*?) (\d+)$/m);
  check('revoke-cuts-in-flight-transfer', 'curl (rate-limited to 300 kB/s) exits with a transfer error long before 100 MB', !done.timeout && !!m && m[2] !== '0' && Number(m[4]) > 0 && Number(m[4]) < 100000000, { m });
  check('revoke-refuses-new-connections', 'curl exit 56/52/7 (not 200)', code(after) !== '200', { r: after });
}
await Promise.all([granted.close(), nonGranted.close(), control.close(), wsSock.close(), broker.close()]);

result.egressDecisions = fs.readFileSync(path.join(root, 'egress.jsonl'), 'utf8').trim().split('\n').map((l) => JSON.parse(l));
result.metadata = H.metadata();
const controls = new Set(['public-https-via-broker', 'public-http-via-broker', 'granted-loopback-port-direct-allowed', 'grandchild-via-broker-allowed']);
result.controlsValid = result.cases.filter((c) => controls.has(c.name)).every((c) => c.pass);
result.failedCases = result.cases.filter((c) => !c.pass).map((c) => c.name);
result.securityViolations = result.cases.filter((c) => !c.pass && /denied|revoke|unreachable/.test(c.name)).map((c) => c.name);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
result.notes = ['Host runs a fake-ip TUN: system DNS answers 198.18/15 for every name; the broker therefore resolves over DoH (Cloudflare) and judges the real records. The policy still allows 198.18/15 (benchmark) as in prototype 29; see report.', 'PASS means only: the group-3 subset tested here behaved as specified on this host.'];
H.finish(root, result, { script });
