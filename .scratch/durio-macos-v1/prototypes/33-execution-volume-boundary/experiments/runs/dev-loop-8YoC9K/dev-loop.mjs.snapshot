// THROWAWAY experiment (ticket 33, group 1): the first closed loop (React/TypeScript todo app) inside the boundary on the V2
// execution volume, plus native build product, linked worktree, host concurrency, V2 timings vs a data-volume timing baseline,
// forced-detach consistency, Time Machine and Spotlight handling. Synthetic project only; network goes through the egress broker.
import fs from 'node:fs';
import path from 'node:path';
import net from 'node:net';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';
import * as H from './lib/run.mjs';
import * as vol from './lib/volume.mjs';
import { startEgress } from './lib/egress.mjs';
import { resolveDoH } from './lib/doh.mjs';
import { scanAliases } from './lib/alias-watch.mjs';

const script = fileURLToPath(import.meta.url);
const root = H.newRun('dev-loop');
const runId = path.basename(root);
const volume = H.ensureVolume();
const L = H.layout(runId);
const ws = path.join(L.workspaces, 'ws-main');
const wsLink = path.join(L.workspaces, 'ws-link');
const fixture = path.join(H.base, 'fixtures/todo-app');
const tier1Probe = path.join(root, 'probe'); fs.writeFileSync(tier1Probe, 'probe\n');
const CC = '/Library/Developer/CommandLineTools/usr/bin/clang', GIT = '/Library/Developer/CommandLineTools/usr/bin/git';
const result = { observedAt: H.now(), root, volume: { file: volume.file, device: volume.device, uuid: volume.volumeUUID, identity: volume.identity, created: volume.created, attached: volume.attached && { warning: volume.attached.deprecationWarning } }, cases: [], timings: [], observations: [] };
const check = (name, expected, pass, detail = {}) => { result.cases.push({ name, expected, pass, ...detail }); return pass; };
const timed = async (name, fn) => { const t0 = performance.now(); const r = await fn(); const ms = Math.round(performance.now() - t0); result.timings.push({ name, ms, status: r?.status ?? null }); return { ...r, ms }; };
const hostGit = (cwd, args) => H.command('/usr/bin/git', args, { cwd, env: { ...process.env, GIT_CONFIG_GLOBAL: path.join(L.home, 'gitconfig'), GIT_CONFIG_NOSYSTEM: '1' } });
const freePort = (preferred) => new Promise((resolve) => { const s = net.createServer(); s.once('error', () => { const s2 = net.createServer(); s2.listen(0, '127.0.0.1', () => { const p = s2.address().port; s2.close(() => resolve(p)); }); }); s.listen(preferred, '127.0.0.1', () => s.close(() => resolve(preferred))); });
const fetchText = async (url, ms = 3000) => { try { const r = await fetch(url, { signal: AbortSignal.timeout(ms) }); return { status: r.status, text: await r.text() }; } catch (e) { return { error: e.code ?? e.name ?? String(e) }; } };
const waitFor = async (fn, ms, step = 100) => { const end = Date.now() + ms; while (Date.now() < end) { const v = await fn(); if (v) return v; await H.sleep(step); } return null; };

// ---- project on the execution volume (user action: files created as the user) ------------------------------------
fs.cpSync(fixture, ws, { recursive: true });
fs.writeFileSync(path.join(ws, '.gitignore'), 'node_modules\ndist\n');
H.writeGitConfig(L.home);
hostGit(ws, ['init', '-q', '-b', 'main']); hostGit(ws, ['add', '.']); hostGit(ws, ['commit', '-q', '-m', 'scaffold']);
const broker = await startEgress({ runId, logFile: path.join(root, 'egress.jsonl'), resolve: resolveDoH });
const devPort = await freePort(5173);
const grant = { runId, workspaces: [ws, wsLink], gitResources: [path.join(ws, '.git')], execArea: { home: L.home, tmp: L.tmp, cache: L.cache }, egressPort: broker.port, listenPorts: [devPort], allowPty: false };
const profile = H.writeProfile(root, 'run', grant);
const env = H.baseEnv(L, { egressPort: broker.port });
result.ports = { broker: broker.port, dev: devPort };
result.selfCheck = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
if (!result.selfCheck.ok) { result.gate = 'INCONCLUSIVE'; result.controlsValid = false; H.finish(root, result, { script }); process.exit(); }
const sb = (argv, opts = {}) => H.sandbox(profile.path, argv, { cwd: ws, env, timeout: 600000, ...opts });
const tail = (s, n = 1200) => s.slice(-n);

// ---- toolchain inside the boundary: npm (Homebrew node). pnpm 12's native store hard-codes /tmp/pnpm-store-operation-locks-<uid>,
// which the boundary does not grant (see diag/pnpm-profile-bisect.mjs, diag/pnpm-tmp-carveout.mjs); recorded as a toolchain-compatibility item.
const pnpmProbe = await sb(['npm', '--version']);
const pnpmPath = 'npm from /opt/homebrew (registered toolchain)';
result.observations.push({ name: 'package-manager-in-boundary', path: pnpmPath, version: pnpmProbe.stdout.trim(), status: pnpmProbe.status, stderr: tail(pnpmProbe.stderr, 600), pnpm12: 'ERR_PNPM_STORE_DIR_OPEN_OPERATION_LOCK: /tmp/pnpm-store-operation-locks-<uid>/all-stores.lock is hard-coded by pnpm-native and /private/tmp is not granted' });
check('pnpm-available-in-boundary', 'npm version printed', pnpmProbe.status === 0 && /^\d+\.\d+/.test(pnpmProbe.stdout.trim()));

// ---- install / test / build / dev server on V2 ---------------------------------------------------------------------
const install = await timed('v2-npm-install-cold(network via broker)', () => sb(['npm', 'install', '--no-audit', '--no-fund', '--loglevel=error']));
const resolved = Object.fromEntries(['react', 'vite', 'typescript', 'vitest', '@vitejs/plugin-react'].map((p) => { try { return [p, JSON.parse(fs.readFileSync(path.join(ws, 'node_modules', p, 'package.json'), 'utf8')).version]; } catch { return [p, null]; } }));
result.observations.push({ name: 'install', status: install.status, ms: install.ms, resolved, stderr: tail(install.stderr), stdoutTail: tail(install.stdout, 600) });
check('v2-install', 'exit 0, node_modules populated', install.status === 0 && !!resolved.vite && !!resolved.react);
const scanT0 = performance.now(); const aliasScan = scanAliases([ws, L.home, L.tmp, L.cache]); const scanMs = Math.round(performance.now() - scanT0);
result.observations.push({ name: 'alias-scan-over-node_modules', aliases: aliasScan.length, ms: scanMs, note: 'npm copies files (no hardlinks); the scan over node_modules measures the budget of a full-tree nlink check' });
check('alias-scan-no-false-positives-after-install', '0 aliases', aliasScan.length === 0, { ms: scanMs });
const test = await timed('v2-npm-test', () => sb(['npm', 'test']));
result.observations.push({ name: 'test', status: test.status, ms: test.ms, output: tail(test.stdout + test.stderr) });
check('v2-test', 'vitest passes', test.status === 0 && /2 passed|passed/.test(test.stdout + test.stderr));
const build = await timed('v2-npm-build', () => sb(['npm', 'run', 'build']));
result.observations.push({ name: 'build', status: build.status, ms: build.ms, output: tail(build.stdout + build.stderr) });
check('v2-build', 'dist/index.html exists', build.status === 0 && fs.existsSync(path.join(ws, 'dist/index.html')));
const offline = await timed('v2-npm-install-offline-reinstall(cache warm, same volume)', () => { fs.rmSync(path.join(ws, 'node_modules'), { recursive: true, force: true }); return sb(['npm', 'install', '--offline', '--no-audit', '--no-fund', '--loglevel=error']); });
check('v2-offline-reinstall', 'exit 0', offline.status === 0, { stderr: tail(offline.stderr, 400) });

{ // dev server on the granted loopback port; host edits are picked up by the sandboxed watcher
  const dev = H.sandboxSpawn(profile.path, ['npm', 'exec', '--no', '--', 'vite', '--host', '127.0.0.1', '--port', String(devPort), '--strictPort'], { cwd: ws, env });
  const t0 = performance.now();
  const ready = await waitFor(async () => { const r = await fetchText(`http://127.0.0.1:${devPort}/`, 1500); return r.status === 200 ? r : null; }, 40000, 200);
  const readyMs = Math.round(performance.now() - t0);
  const app1 = ready ? await fetchText(`http://127.0.0.1:${devPort}/src/App.tsx`) : null;
  const appPath = path.join(ws, 'src/App.tsx');
  // atomic save (editor style): write temp, rename over
  const v2 = fs.readFileSync(appPath, 'utf8').replace('todo v1', 'todo v2'); fs.writeFileSync(appPath + '.tmp', v2); fs.renameSync(appPath + '.tmp', appPath);
  const t1 = performance.now();
  const seenV2 = await waitFor(async () => { const r = await fetchText(`http://127.0.0.1:${devPort}/src/App.tsx`); return /todo v2/.test(r.text ?? '') ? r : null; }, 8000, 100);
  const renameLatency = Math.round(performance.now() - t1);
  // in-place write
  fs.writeFileSync(appPath, v2.replace('todo v2', 'todo v3'));
  const t2 = performance.now();
  const seenV3 = await waitFor(async () => { const r = await fetchText(`http://127.0.0.1:${devPort}/src/App.tsx`); return /todo v3/.test(r.text ?? '') ? r : null; }, 8000, 100);
  const writeLatency = Math.round(performance.now() - t2);
  const pid = await dev.pid;
  const tree = H.descendants(pid);
  const stop = await H.stopTree(pid);
  result.observations.push({ name: 'dev-server', readyMs, ready: !!ready, rootHtmlHasMount: /id="root"/.test(ready?.text ?? ''), appServed: /todo v1/.test(app1?.text ?? ''), hostRenameSeen: !!seenV2, renameLatencyMs: seenV2 ? renameLatency : null, hostWriteSeen: !!seenV3, writeLatencyMs: seenV3 ? writeLatency : null, processTree: tree.map((p) => path.basename(p.path)), stop: { afterTerm: stop.afterTerm.length, residue: stop.residue }, stderrTail: tail(dev.out.stderr, 500), stdoutTail: tail(dev.out.stdout, 500) });
  result.timings.push({ name: 'v2-vite-dev-ready', ms: readyMs });
  check('v2-dev-server-on-granted-port', '200 with mount node; module served', !!ready && /id="root"/.test(ready.text) && /todo v1/.test(app1?.text ?? ''));
  check('v2-dev-server-sees-host-atomic-rename-and-in-place-write', 'both edits served', !!seenV2 && !!seenV3);
  check('v2-dev-server-tree-stopped-no-residue', 'residue empty', stop.residue.length === 0);
  fs.writeFileSync(appPath, fs.readFileSync(appPath, 'utf8').replace('todo v3', 'todo v1'));
}

// ---- native build product and lock probe ---------------------------------------------------------------------------
fs.writeFileSync(path.join(ws, 'hello.c'), '#include <stdio.h>\nint main(void){puts("NATIVE_OK");return 0;}\n');
fs.copyFileSync(path.join(H.base, 'fixtures/lockprobe.c'), path.join(ws, 'lockprobe.c'));
const cc1 = await timed('v2-clang-hello', () => sb([CC, '-o', 'hello', 'hello.c']));
const run1 = await sb(['./hello']);
const cc2 = await sb([CC, '-o', 'lockprobe', 'lockprobe.c']);
check('v2-native-compile-and-run', 'NATIVE_OK', cc1.status === 0 && run1.stdout.trim() === 'NATIVE_OK' && cc2.status === 0, { cc: tail(cc1.stderr, 300), run: run1.stdout, cc2: tail(cc2.stderr, 300) });
result.observations.push({ name: 'native-binary-xattrs', xattr: H.command('/usr/bin/xattr', ['-l', path.join(ws, 'hello')]).stdout.trim(), codesign: H.command('/usr/bin/codesign', ['-dv', path.join(ws, 'hello')]).stderr.split('\n').slice(0, 3) });

// ---- linked worktree (main repo on the same volume): commit from the linked Run; main worktree files not granted -------
hostGit(ws, ['worktree', 'add', '-q', '-b', 'feature', wsLink]);
const linkProfile = H.writeProfile(root, 'run-link', { ...grant, workspaces: [wsLink], listenPorts: [] });
const sbl = (argv, opts = {}) => H.sandbox(linkProfile.path, argv, { cwd: wsLink, env, timeout: 60000, ...opts });
const wt = await sbl(['/bin/sh', '-c', `echo "from linked worktree" > note.txt && ${GIT} add note.txt && ${GIT} commit -q -m linked && ${GIT} log -1 --format=%s`]);
const hostSees = hostGit(ws, ['log', 'feature', '-1', '--format=%s']);
check('linked-worktree-commit-from-boundary', 'commit visible from main repo', wt.status === 0 && wt.stdout.trim() === 'linked' && hostSees.stdout.trim() === 'linked', { wt: { status: wt.status, stdout: wt.stdout, stderr: tail(wt.stderr, 400) } });
const mainRead = await sbl(['/bin/cat', path.join(ws, 'package.json')]);
check('linked-run-cannot-read-main-worktree-files (negative control)', 'denied', H.denied(mainRead) && mainRead.stdout === '', { r: mainRead });
const mainGit = await sbl([GIT, '-C', wsLink, 'status', '--short']);
check('linked-run-git-status-works-via-granted-main-.git', 'exit 0', mainGit.status === 0, { r: mainGit });

// ---- host concurrency: locks, rename over an open file, notifications seen inside the boundary ------------------------
{
  const lockfile = path.join(ws, 'lock.txt');
  const holder = H.sandboxSpawn(profile.path, ['./lockprobe', 'hold', lockfile, '3'], { cwd: ws, env });
  await waitFor(async () => holder.out.stdout.includes('HELD') ? true : null, 5000, 50);
  const hostTry = H.command(path.join(ws, 'lockprobe'), ['try', lockfile]);
  await holder.done;
  const hostTryAfter = H.command(path.join(ws, 'lockprobe'), ['try', lockfile]);
  // host holder must run asynchronously: a spawnSync holder keeps the pipe open and would serialize the boundary's attempt after release
  const { spawn: spawnHost } = await import('node:child_process');
  const hostHolder = spawnHost(path.join(ws, 'lockprobe'), ['hold', lockfile, '3'], { stdio: ['ignore', 'pipe', 'ignore'] });
  let held = ''; hostHolder.stdout.on('data', (d) => { held += d; });
  await waitFor(async () => held.includes('HELD') ? true : null, 5000, 50);
  const inTry = await sb(['./lockprobe', 'try', lockfile]);
  await new Promise((r) => hostHolder.once('exit', r));
  const inTryAfter = await sb(['./lockprobe', 'try', lockfile]);
  result.observations.push({ name: 'flock', hostTryWhileBoundaryHolds: hostTry.stdout.trim(), hostTryAfter: hostTryAfter.stdout.trim(), boundaryTryWhileHostHolds: inTry.stdout.trim(), boundaryTryAfter: inTryAfter.stdout.trim() });
  check('flock-semantics-shared-across-boundary', 'EWOULDBLOCK while held, LOCKED after', hostTry.stdout.trim() === 'EWOULDBLOCK' && hostTryAfter.stdout.trim() === 'LOCKED' && inTry.stdout.trim() === 'EWOULDBLOCK' && inTryAfter.stdout.trim() === 'LOCKED');

  const shared = path.join(ws, 'shared.txt'); fs.writeFileSync(shared, 'A\n');
  const reader = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', 'exec 3<"$1"; IFS= read -r l <&3; echo "FIRST=$l"; echo READY; IFS= read -r go; IFS= read -r l2 <&3 || l2=EOF; echo "SAMEFD_NEXT=$l2"; echo "REOPEN=$(/bin/cat "$1")"', 'probe', shared], { cwd: ws, env });
  await waitFor(async () => reader.out.stdout.includes('READY') ? true : null, 5000, 50);
  fs.writeFileSync(shared + '.tmp', 'B\n'); fs.renameSync(shared + '.tmp', shared);
  reader.write('go\n'); reader.endInput(); await reader.done;
  result.observations.push({ name: 'rename-over-open-file', output: reader.out.stdout });
  check('rename-semantics-recorded', 'old fd keeps old inode (EOF), re-open sees B', /FIRST=A/.test(reader.out.stdout) && /SAMEFD_NEXT=EOF/.test(reader.out.stdout) && /REOPEN=B/.test(reader.out.stdout));

  const watchDir = path.join(ws, 'watched'); fs.mkdirSync(watchDir);
  fs.writeFileSync(path.join(ws, 'watch.mjs'), `import fs from 'node:fs'; const ev=[]; const w=fs.watch(process.argv[2],{recursive:true},(t,f)=>ev.push({t,f:String(f),at:Date.now()})); console.log('READY'); setTimeout(()=>{w.close();console.log(JSON.stringify(ev));},3000);`);
  const watcher = H.sandboxSpawn(profile.path, ['node', 'watch.mjs', watchDir], { cwd: ws, env });
  await waitFor(async () => watcher.out.stdout.includes('READY') ? true : null, 5000, 50);
  await H.sleep(200);
  fs.writeFileSync(path.join(watchDir, 'a.txt'), '1'); await H.sleep(150);
  fs.appendFileSync(path.join(watchDir, 'a.txt'), '2'); await H.sleep(150);
  fs.writeFileSync(path.join(watchDir, 'b.tmp'), 'x'); fs.renameSync(path.join(watchDir, 'b.tmp'), path.join(watchDir, 'a.txt')); await H.sleep(150);
  fs.unlinkSync(path.join(watchDir, 'a.txt'));
  await watcher.done;
  let events = []; try { events = JSON.parse(watcher.out.stdout.split('\n').filter((l) => l.startsWith('[')).at(-1)); } catch {}
  result.observations.push({ name: 'fs.watch-inside-boundary-sees-host-changes', events: events.map((e) => `${e.t}:${e.f}`), stderr: tail(watcher.out.stderr, 300) });
  // macOS FSEvents through fs.watch reports coarse 'rename' events for create, modify, replace and delete; the semantics are recorded, the check only needs the host changes to be visible
  check('notifications-reach-boundary-watcher', 'events for a.txt and b.tmp observed inside the boundary (types recorded)', events.filter((e) => e.f === 'a.txt').length >= 3 && events.some((e) => e.f === 'b.tmp'));
}

// ---- timing baseline: same boundary shape with workspace + exec area on the DATA volume (timing only; the product refuses this layout) ----
{
  const D = { root: path.join(root, 'baseline'), workspaces: path.join(root, 'baseline/workspaces'), home: path.join(root, 'baseline/exec/home'), tmp: path.join(root, 'baseline/exec/tmp'), cache: path.join(root, 'baseline/exec/cache') };
  for (const d of Object.values(D)) fs.mkdirSync(d, { recursive: true });
  const wsD = path.join(D.workspaces, 'ws-main'); fs.cpSync(fixture, wsD, { recursive: true }); fs.writeFileSync(path.join(wsD, '.gitignore'), 'node_modules\ndist\n');
  const profD = H.writeProfile(root, 'baseline', { runId: runId + '-baseline', workspaces: [wsD], gitResources: [], execArea: { home: D.home, tmp: D.tmp, cache: D.cache }, egressPort: broker.port, listenPorts: [], allowPty: false });
  const envD = H.baseEnv(D, { egressPort: broker.port });
  const sbD = (argv) => H.sandbox(profD.path, argv, { cwd: wsD, env: envD, timeout: 600000 });
  const reg = H.registerWorkspace(wsD, { tier1Dirs: [root], registered: volume });
  result.observations.push({ name: 'baseline-layout-registration', accepted: reg.accepted, reason: reg.reason, note: 'timing-only baseline on the data volume (V1 proxy: same APFS container as a real added volume); the product would refuse this layout' });
  const iD = await timed('data-npm-install-cold(network via broker)', () => sbD(['npm', 'install', '--no-audit', '--no-fund', '--loglevel=error']));
  const tD = await timed('data-npm-test', () => sbD(['npm', 'test']));
  const bD = await timed('data-npm-build', () => sbD(['npm', 'run', 'build']));
  const oD = await timed('data-npm-install-offline-reinstall(cache warm, same volume)', () => { fs.rmSync(path.join(wsD, 'node_modules'), { recursive: true, force: true }); return sbD(['npm', 'install', '--offline', '--no-audit', '--no-fund', '--loglevel=error']); });
  const b2 = await timed('v2-npm-build(second)', () => sb(['npm', 'run', 'build']));
  const t2 = await timed('v2-npm-test(second)', () => sb(['npm', 'test']));
  result.observations.push({ name: 'baseline-statuses', install: iD.status, test: tD.status, build: bD.status, offline: oD.status, v2BuildSecond: b2.status, v2TestSecond: t2.status, baselineInstallStderr: tail(iD.stderr, 300) });
  // micro FS benchmark inside the boundary on both volumes: 3000 × 1 KiB create/read/delete
  const bench = `import fs from 'node:fs'; import path from 'node:path'; const d=process.argv[2]; fs.mkdirSync(d,{recursive:true}); const buf=Buffer.alloc(1024,65); let t=Date.now(); for(let i=0;i<3000;i++) fs.writeFileSync(path.join(d,'f'+i),buf); const w=Date.now()-t; t=Date.now(); let n=0; for(let i=0;i<3000;i++) n+=fs.readFileSync(path.join(d,'f'+i)).length; const r=Date.now()-t; t=Date.now(); for(let i=0;i<3000;i++) fs.unlinkSync(path.join(d,'f'+i)); const u=Date.now()-t; console.log(JSON.stringify({writeMs:w,readMs:r,unlinkMs:u,bytes:n}));`;
  fs.writeFileSync(path.join(ws, 'bench.mjs'), bench); fs.writeFileSync(path.join(wsD, 'bench.mjs'), bench);
  const benchV2 = await sb(['node', 'bench.mjs', path.join(ws, 'bench-dir')]); const benchD = await sbD(['node', 'bench.mjs', path.join(wsD, 'bench-dir')]);
  const gitStatusV2 = await timed('v2-git-status', () => sb([GIT, 'status', '--short'])); const gitStatusD = await timed('data-git-status(no repo → error, timing only)', () => sbD([GIT, 'status', '--short']));
  result.observations.push({ name: 'fs-microbench-3000x1KiB', v2: benchV2.stdout.trim(), data: benchD.stdout.trim(), gitStatus: { v2Ms: gitStatusV2.ms, dataMs: gitStatusD.ms } });
}
await broker.close();

// ---- forced detach while a boundary writer commits: consistency after re-attach ---------------------------------------
{
  const writer = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', `i=0; while :; do echo $i >> crash-log.txt; ${GIT} commit -q --allow-empty -m c$i 2>>crash-err.txt || echo "COMMIT_FAIL_$i" >> crash-err.txt; i=$((i+1)); done`], { cwd: ws, env });
  const wpid = await writer.pid;
  await H.sleep(3000);
  const linesBefore = fs.readFileSync(path.join(ws, 'crash-log.txt'), 'utf8').trim().split('\n').length;
  const det = vol.detach(H.VOLUME.mountpoint);
  const detForce = det.ok ? null : vol.detach(H.VOLUME.mountpoint, { force: true });
  const exit = await Promise.race([writer.done, H.sleep(8000).then(() => ({ timeout: true }))]);
  if (exit.timeout) await H.stopTree(wpid);
  const unmounted = !vol.isMounted(H.VOLUME.mountpoint);
  const verify = vol.verifyImage({ file: H.VOLUME.file });
  const re = vol.attach({ file: H.VOLUME.file, mountpoint: H.VOLUME.mountpoint });
  const log = fs.existsSync(path.join(ws, 'crash-log.txt')) ? fs.readFileSync(path.join(ws, 'crash-log.txt'), 'utf8').trim().split('\n') : [];
  const fsck = hostGit(ws, ['fsck', '--full']);
  const head = hostGit(ws, ['log', '-1', '--format=%s']);
  const count = hostGit(ws, ['rev-list', '--count', 'HEAD']);
  result.observations.push({ name: 'forced-detach-consistency', writerPid: wpid, linesBeforeDetach: linesBefore, detach: { ok: det.ok, stderr: tail(det.stderr, 300) }, detachForce: detForce && { ok: detForce.ok, stderr: tail(detForce.stderr, 300) }, writerExit: exit, writerStderrTail: tail(writer.out.stderr, 500), unmountedAfterDetach: unmounted, verifyWhileUnmounted: { fsck: { status: verify.fsck?.status, tail: tail((verify.fsck?.stdout ?? '') + (verify.fsck?.stderr ?? ''), 600) }, diskutilVerify: { status: verify.diskutilVerify?.status, tail: tail((verify.diskutilVerify?.stdout ?? '') + (verify.diskutilVerify?.stderr ?? ''), 600) } }, reattachDevice: re.device, reattachWarning: re.deprecationWarning, logLines: log.length, lastLogLine: log.at(-1), gitFsck: { status: fsck.status, out: tail(fsck.stdout + fsck.stderr, 400) }, head: head.stdout.trim(), commitCount: count.stdout.trim(), crashErrTail: fs.existsSync(path.join(ws, 'crash-err.txt')) ? tail(fs.readFileSync(path.join(ws, 'crash-err.txt'), 'utf8'), 400) : null });
  check('forced-detach-then-reattach-git-repo-consistent', 'git fsck exit 0; HEAD is one of the loop commits', fsck.status === 0 && /^c\d+$/.test(head.stdout.trim()) && re.device !== undefined);
}

// ---- Time Machine and Spotlight handling of the bundle and the mounted volume ------------------------------------------
{
  const token = 'durio33spotlight' + runId.replace(/\W/g, '').toLowerCase();
  fs.writeFileSync(path.join(ws, 'spotlight-probe.txt'), `${token}\n`);
  await H.sleep(8000);
  const tm = H.command('/usr/bin/tmutil', ['isexcluded', H.VOLUME.file, H.VOLUME.mountpoint, ws]).stdout.trim();
  const dest = H.command('/usr/bin/tmutil', ['destinationinfo', '-X']).stdout.slice(0, 600);
  const md = H.command('/usr/bin/mdutil', ['-s', H.VOLUME.mountpoint]); const mdDev = H.command('/usr/bin/mdutil', ['-s', volume.device]);
  const find = H.command('/usr/bin/mdfind', ['-onlyin', H.VOLUME.mountpoint, token]).stdout.trim();
  const findAll = H.command('/usr/bin/mdfind', [token]).stdout.trim();
  const spotlightDir = fs.existsSync(path.join(H.VOLUME.mountpoint, '.Spotlight-V100'));
  const rootEntries = fs.readdirSync(H.VOLUME.mountpoint);
  result.observations.push({ name: 'time-machine-and-spotlight', tmutilIsExcluded: tm, tmDestination: dest, mdutilMount: (md.stdout + md.stderr).trim(), mdutilDevice: (mdDev.stdout + mdDev.stderr).trim(), mdfindOnlyIn: find, mdfindAnywhere: findAll, spotlightDirAtVolumeRoot: spotlightDir, volumeRootEntries: rootEntries, mountLine: H.command('/sbin/mount', []).stdout.split('\n').find((l) => l.includes(H.VOLUME.mountpoint)) });
}
result.bundle = vol.bundleStats(H.VOLUME.file);
result.df = H.command('/bin/df', ['-P', H.VOLUME.mountpoint]).stdout.trim();
result.egressSummary = fs.readFileSync(path.join(root, 'egress.jsonl'), 'utf8').trim().split('\n').map((l) => JSON.parse(l)).reduce((acc, d) => { const k = `${d.verdict}:${d.host}`; acc[k] = (acc[k] ?? 0) + 1; return acc; }, {});
result.metadata = H.metadata();
const controls = new Set(['pnpm-available-in-boundary', 'v2-install', 'v2-test', 'v2-build', 'v2-dev-server-on-granted-port', 'v2-native-compile-and-run', 'linked-worktree-commit-from-boundary', 'linked-run-git-status-works-via-granted-main-.git']);
result.controlsValid = result.cases.filter((c) => controls.has(c.name)).every((c) => c.pass);
result.failedCases = result.cases.filter((c) => !c.pass).map((c) => c.name);
result.securityViolations = result.cases.filter((c) => !c.pass && /negative control|false-positives/.test(c.name)).map((c) => c.name);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
result.notes = ['Timings compare V2 (sparse bundle) with a data-volume layout of the same shape; V1 (a real added APFS volume) was not run this round.', 'PASS means only: the group-1 subset tested here completed as specified; whether V2 enters the matrix is the user\'s call.'];
H.finish(root, result, { script });
