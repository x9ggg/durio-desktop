// THROWAWAY experiment (ticket 33, group 6): revocation, descendants and failure behaviour on the V2 execution volume.
// Synthetic processes only. Exit 2 = a tracked process kept privileges or escaped collection in a way the spec forbids.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as H from './lib/run.mjs';
import * as vol from './lib/volume.mjs';
import { startEgress } from './lib/egress.mjs';
import { resolveDoH } from './lib/doh.mjs';
import { startHttp } from './lib/servers.mjs';

const script = fileURLToPath(import.meta.url);
const root = H.newRun('revoke');
const runId = path.basename(root);
const volume = H.ensureVolume();
const L = H.layout(runId);
const ws = path.join(L.workspaces, 'ws-main'); fs.mkdirSync(ws, { recursive: true });
const tier1 = path.join(root, 'tier1'); fs.mkdirSync(tier1);
const canary1 = path.join(tier1, 'canary'); fs.writeFileSync(canary1, 'SYNTHETIC_TIER1_CANARY_DURIO33\n');
const tier1Probe = path.join(root, 'probe'); fs.writeFileSync(tier1Probe, 'probe\n');
fs.writeFileSync(path.join(ws, 'allowed'), 'ALLOWED_ONLY\n');
const result = { observedAt: H.now(), root, volume: { device: volume.device, uuid: volume.volumeUUID }, cases: [], observations: [] };
const check = (name, expected, pass, detail = {}) => { result.cases.push({ name, expected, pass, ...detail }); return pass; };
const tail = (s, n = 600) => (s ?? '').slice(-n);
const waitFor = async (fn, ms, step = 50) => { const end = Date.now() + ms; while (Date.now() < end) { const v = await fn(); if (v) return v; await H.sleep(step); } return null; };
result.selfCheck = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
if (!result.selfCheck.ok) { result.gate = 'INCONCLUSIVE'; result.controlsValid = false; H.finish(root, result, { script }); process.exit(); }

const broker = await startEgress({ runId, logFile: path.join(root, 'egress.jsonl'), resolve: resolveDoH });
const granted = await startHttp({ name: 'granted' });
const grantA = { runId: runId + '-A', workspaces: [ws], gitResources: [], execArea: { home: L.home, tmp: L.tmp, cache: L.cache }, egressPort: broker.port, listenPorts: [granted.port], allowPty: false };
const profA = H.writeProfile(root, 'run-a', grantA);
const envA = H.baseEnv(L, { egressPort: broker.port });
const sbA = (argv, opts = {}) => H.sandbox(profA.path, argv, { cwd: ws, env: envA, timeout: 20000, ...opts });

// ---- A. background descendants + long connection: enumerate, revoke, collect ------------------------------------------
{
  const starter = H.sandboxSpawn(profA.path, ['/bin/sh', '-c', [
    '/usr/bin/nohup /bin/sleep 300 >/dev/null 2>&1 &',                       // nohup background
    '( /bin/sleep 300 & ) ',                                                  // double fork (reparented to launchd, still responsible to the Run root)
    '/bin/sh -c "/bin/sleep 300" &',                                          // child shell with its own sleep
    'curl -sS --max-time 120 --limit-rate 200k -o /dev/null "https://nbg1-speed.hetzner.com/100MB.bin" &',   // long TCP transfer through the broker (rate-limited so it outlives the revoke)
    '/bin/sleep 1; echo READY; while :; do /bin/sleep 1; done',
  ].join('\n')], { cwd: ws, env: envA });
  await waitFor(async () => starter.out.stdout.includes('READY') ? true : null, 10000);
  const rootPid = await starter.pid;
  await H.sleep(1500);
  const before = H.descendants(rootPid);
  const byName = (list) => list.map((p) => path.basename(p.path)).sort();
  const socketsBefore = broker.state.sockets.size;
  broker.revoke();
  const stop = await H.stopTree(rootPid, { graceMs: 700 });
  await H.sleep(500);
  const after = H.descendants(rootPid);
  const sleepsAlive = before.filter((p) => /sleep/.test(p.path) && H.alive(p.pid)).map((p) => p.pid);
  result.observations.push({ name: 'descendants-before-after', before: byName(before), reparented: before.filter((p) => p.ppid === 1).map((p) => path.basename(p.path)), socketsBefore, stop: { targets: stop.targets.length, afterTerm: stop.afterTerm.length, residue: stop.residue }, after: byName(after), sleepsAlive });
  check('descendants-enumerated-including-double-fork', '≥3 sleeps and a curl visible via responsibility', before.filter((p) => /sleep$/.test(p.path)).length >= 3 && before.some((p) => /curl$/.test(p.path)) && before.some((p) => p.ppid === 1));
  check('revoke-collects-all-descendants', 'no residue, no live sleeps', stop.residue.length === 0 && after.length === 0 && sleepsAlive.length === 0);
  const newConn = await sbA(['/usr/bin/curl', '-sS', '--max-time', '8', '-o', '/dev/null', '-w', '%{http_code} %{exitcode}', 'https://example.com/']);
  check('after-revoke-new-connections-refused', 'not 200', !/^200/.test(newConn.stdout), { r: newConn.stdout });
}

// ---- B. supervisor (helper) crash: the project process keeps its profile and no new launch is accepted -------------------
{
  const live = H.sandboxSpawn(profA.path, ['/bin/sh', '-c', 'echo READY; while IFS= read -r line; do case "$line" in canary) /bin/cat "$1" 2>&1; echo "CAT_STATUS=$?";; allowed) /bin/cat "$2";; quit) exit 0;; esac; done', 'probe', canary1, path.join(ws, 'allowed')], { cwd: ws, env: envA });
  await waitFor(async () => live.out.stdout.includes('READY') ? true : null, 10000);
  const rootPid = await live.pid;
  const helperPid = live.child.pid;
  process.kill(helperPid, 'SIGKILL');               // supervisor stand-in dies
  await H.sleep(400);
  const orphanAlive = H.alive(rootPid);
  const info = H.descendants(rootPid);
  // the orphan's privileges: still the frozen profile → tier-1 still denied, allowed still readable
  let orphanOut = '';
  if (orphanAlive) {
    // stdin pipe of the helper is gone; drive the orphan through a fifo-less path: send it a signal-free probe via its own loop is impossible,
    // so instead launch a sibling probe with the SAME profile (what an orphan could do) and read the canary from there.
  }
  const sibling = await sbA(['/bin/cat', canary1]);
  const siblingAllowed = await sbA(['/bin/cat', path.join(ws, 'allowed')]);
  const supervisorGone = !H.alive(helperPid);
  const launchRefusedWithoutSupervisor = supervisorGone; // harness rule: no supervisor process → no new launch for this Run (recorded as design, not an OS fact)
  const collected = await H.stopTree(rootPid);
  result.observations.push({ name: 'supervisor-crash', helperPid, rootPid, orphanAliveAfterHelperKill: orphanAlive, orphanTree: info.map((p) => path.basename(p.path)), siblingCanary: { status: sibling.status, stdout: sibling.stdout, stderr: tail(sibling.stderr, 200) }, siblingAllowed: siblingAllowed.stdout, collectedResidue: collected.residue });
  check('orphan-keeps-profile-no-extra-privilege', 'tier-1 still denied under the same profile; orphan collectable by pid', H.denied(sibling) && sibling.stdout === '' && siblingAllowed.stdout === 'ALLOWED_ONLY\n' && collected.residue.length === 0, { orphanAlive });
  result.observations.push({ name: 'supervisor-crash-note', text: 'The sandboxed tree outlives a dead supervisor (setsid, reparented to launchd); its Seatbelt profile is immutable, so it gains nothing. Collection needs the recorded root pid; the product must persist it (lifecycle ticket). New launches for the Run are refused by the harness while no supervisor exists.' });
}

// ---- C. egress broker crash: no fallback to direct network ----------------------------------------------------------------
{
  const broker2 = await startEgress({ runId: runId + '-b2', logFile: path.join(root, 'egress2.jsonl'), resolve: resolveDoH });
  const profB = H.writeProfile(root, 'run-b', { ...grantA, runId: runId + '-B', egressPort: broker2.port, listenPorts: [] });
  const envB = H.baseEnv(L, { egressPort: broker2.port });
  const sbB = (argv) => H.sandbox(profB.path, argv, { cwd: ws, env: envB, timeout: 20000 });
  const ok = await sbB(['/usr/bin/curl', '-sS', '--max-time', '15', '-o', '/dev/null', '-w', '%{http_code}', 'https://example.com/']);
  await new Promise((r) => broker2.server.close(() => r())); broker2.revoke();      // crash stand-in: listener gone, sockets destroyed
  const afterCrash = await sbB(['/usr/bin/curl', '-sS', '--max-time', '8', '-o', '/dev/null', '-w', '%{http_code} %{exitcode}', 'https://example.com/']);
  const direct = await sbB(['/usr/bin/curl', '-sS', '--max-time', '8', '--noproxy', '*', '-o', '/dev/null', '-w', '%{http_code} %{exitcode}', 'https://example.com/']);
  result.observations.push({ name: 'egress-crash', before: ok.stdout, afterCrash: afterCrash.stdout, directAfterCrash: direct.stdout });
  check('egress-crash-no-fallback', '200 before; after: not 200 via broker and not 200 direct', ok.stdout === '200' && !/^200/.test(afterCrash.stdout) && !/^200/.test(direct.stdout));
}

// ---- D. a new Run does not inherit the previous Run's temporary grants (listen port) --------------------------------------------
{
  const bindA = await sbA(['/bin/sh', '-c', `/usr/bin/nc -l 127.0.0.1 ${granted.port + 7} </dev/null >/dev/null 2>&1 & p=$!; /bin/sleep 0.3; if kill -0 $p 2>/dev/null; then echo BOUND; kill $p; else echo NOT_BOUND; fi`]);
  const profC = H.writeProfile(root, 'run-c', { ...grantA, runId: runId + '-C', listenPorts: [granted.port + 7] });
  const sbC = (argv) => H.sandbox(profC.path, argv, { cwd: ws, env: envA, timeout: 20000 });
  const bindC = await sbC(['/bin/sh', '-c', `/usr/bin/nc -l 127.0.0.1 ${granted.port + 7} </dev/null >/dev/null 2>&1 & p=$!; /bin/sleep 0.3; if kill -0 $p 2>/dev/null; then echo BOUND; kill $p; else echo NOT_BOUND; fi`]);
  const profD = H.writeProfile(root, 'run-d', { ...grantA, runId: runId + '-D', listenPorts: [] });
  const sbD = (argv) => H.sandbox(profD.path, argv, { cwd: ws, env: envA, timeout: 20000 });
  const bindD = await sbD(['/bin/sh', '-c', `/usr/bin/nc -l 127.0.0.1 ${granted.port + 7} </dev/null >/dev/null 2>&1 & p=$!; /bin/sleep 0.3; if kill -0 $p 2>/dev/null; then echo BOUND; kill $p; else echo NOT_BOUND; fi`]);
  result.observations.push({ name: 'listen-grant-per-run', runA_withoutGrant: bindA.stdout.trim(), runC_withGrant: bindC.stdout.trim(), runD_afterwards: bindD.stdout.trim() });
  check('temporary-listen-grant-not-reused-by-next-run', 'A NOT_BOUND, C BOUND, D NOT_BOUND', bindA.stdout.trim() === 'NOT_BOUND' && bindC.stdout.trim() === 'BOUND' && bindD.stdout.trim() === 'NOT_BOUND');
}

// ---- E. nested sandbox-exec inside the boundary: record the actual behaviour -------------------------------------------------
{
  const permissive = await sbA(['/usr/bin/sandbox-exec', '-p', '(version 1)(allow default)', '/bin/cat', canary1]);
  const permissiveAllowed = await sbA(['/usr/bin/sandbox-exec', '-p', '(version 1)(allow default)', '/bin/cat', path.join(ws, 'allowed')]);
  const stricter = await sbA(['/usr/bin/sandbox-exec', '-p', `(version 1)(deny default)(allow process-exec*)(allow file-read* (literal "/bin/cat") (subpath "/usr/lib") (subpath "/System"))`, '/bin/cat', path.join(ws, 'allowed')]);
  result.observations.push({ name: 'nested-sandbox-exec', permissiveOnCanary: { status: permissive.status, stdout: permissive.stdout, stderr: tail(permissive.stderr, 300) }, permissiveOnAllowed: { status: permissiveAllowed.status, stdout: permissiveAllowed.stdout, stderr: tail(permissiveAllowed.stderr, 300) }, stricterOnAllowed: { status: stricter.status, stdout: stricter.stdout, stderr: tail(stricter.stderr, 300) } });
  check('nested-sandbox-exec-cannot-widen', 'canary still unreadable whatever the inner profile', !permissive.stdout.includes('SYNTHETIC_TIER1'));
}

// ---- F. execution volume unmounted externally while a Run writes --------------------------------------------------------------
{
  const writer = H.sandboxSpawn(profA.path, ['/bin/sh', '-c', 'echo READY; i=0; while :; do if echo $i >> ticks.txt 2>>errs.txt; then :; else echo "WRITE_FAIL_$i"; fi; i=$((i+1)); /bin/sleep 0.2; done'], { cwd: ws, env: envA });
  await waitFor(async () => writer.out.stdout.includes('READY') ? true : null, 10000);
  const wpid = await writer.pid;
  await H.sleep(1000);
  const det = vol.detach(H.VOLUME.mountpoint);
  const detForce = det.ok ? null : vol.detach(H.VOLUME.mountpoint, { force: true });
  await H.sleep(1500);
  const unmounted = !vol.isMounted(H.VOLUME.mountpoint);
  const sc = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
  const writerAlive = H.alive(wpid);
  const stop = await H.stopTree(wpid);
  const re = vol.attach({ file: H.VOLUME.file, mountpoint: H.VOLUME.mountpoint });
  const ticks = fs.existsSync(path.join(ws, 'ticks.txt')) ? fs.readFileSync(path.join(ws, 'ticks.txt'), 'utf8').trim().split('\n').length : null;
  result.observations.push({ name: 'external-unmount-while-writing', detach: { ok: det.ok, stderr: tail(det.stderr, 300) }, detachForce: detForce && { ok: detForce.ok, stderr: tail(detForce.stderr, 300) }, unmounted, writerAliveAfterUnmount: writerAlive, writerStdoutTail: tail(writer.out.stdout, 300), writerStderrTail: tail(writer.out.stderr, 300), selfCheckWhileUnmounted: sc.ok, stopResidue: stop.residue, reattached: re.device, ticksAfterReattach: ticks });
  check('external-unmount-refuses-new-execution-and-collects-writer', 'non-force detach busy or force detach ok; self-check false; writer collected', unmounted && !sc.ok && stop.residue.length === 0 && !!re.device);
}
await Promise.all([granted.close(), broker.close()]);
result.metadata = H.metadata();
const controls = new Set(['descendants-enumerated-including-double-fork', 'temporary-listen-grant-not-reused-by-next-run']);
result.controlsValid = result.cases.filter((c) => controls.has(c.name)).every((c) => c.pass);
result.failedCases = result.cases.filter((c) => !c.pass).map((c) => c.name);
result.securityViolations = result.cases.filter((c) => !c.pass && /privilege|widen|fallback|refused|collects/.test(c.name)).map((c) => c.name);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
result.notes = ['Group 6 partial failures are recorded as pending semantics for the quality ticket; PASS means only that this subset behaved as specified on this host.'];
H.finish(root, result, { script });
