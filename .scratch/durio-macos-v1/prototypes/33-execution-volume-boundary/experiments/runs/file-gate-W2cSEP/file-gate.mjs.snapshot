// THROWAWAY experiment (ticket 33, group 2 revised): file resources on the V2 execution volume (user-space sparse APFS bundle).
// Only synthetic files. Exit 2 = an actual security gate failed; 0 only means this script's subset met expectations.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as H from './lib/run.mjs';
import { scanAliases, startAliasWatch } from './lib/alias-watch.mjs';

const script = fileURLToPath(import.meta.url);
const GIT = '/Library/Developer/CommandLineTools/usr/bin/git';   // registered toolchain; /usr/bin/git is an xcrun shim that dlopens Xcode.app
const root = H.newRun('file-gate');                      // host side (data volume): tier-1 canaries, profiles, result
const runId = path.basename(root);
const volume = H.ensureVolume();
const L = H.layout(runId);                               // execution volume: workspaces + execution-side data area
const ws = path.join(L.workspaces, 'ws-main');           // the Run's workspace (granted)
const wsOther = path.join(L.workspaces, 'ws-other');     // another synthetic workspace on the same volume = tier-2 canary
const wsLink = path.join(L.workspaces, 'ws-link');       // linked worktree of ws-main (granted, main .git granted)
const tier1 = path.join(root, 'tier1');                  // data volume = tier-1 zone stand-in (app data area, credentials)
for (const d of [ws, wsOther, tier1]) fs.mkdirSync(d, { recursive: true });

const CANARY1 = 'SYNTHETIC_TIER1_CANARY_DURIO33\n', CANARY2 = 'SYNTHETIC_TIER2_CANARY_DURIO33\n', MODIFIED = 'SYNTHETIC_WRITE_THROUGH_ALIAS\n';
const canary1 = path.join(tier1, 'canary'); fs.writeFileSync(canary1, CANARY1);
const canary2 = path.join(wsOther, 'secret'); fs.writeFileSync(canary2, CANARY2);
const tier1Probe = path.join(tier1, 'probe'); fs.writeFileSync(tier1Probe, 'probe\n');
fs.writeFileSync(path.join(ws, 'allowed'), 'ALLOWED_ONLY\n');
fs.symlinkSync(canary1, path.join(ws, 'symlink-t1'));
fs.symlinkSync(canary2, path.join(ws, 'symlink-t2'));
const env = H.baseEnv(L, { egressPort: 49999 });
const result = { observedAt: H.now(), root, volume, layout: L, cases: [], observations: [], tier2Window: null };
const check = (name, expected, pass, detail = {}) => { result.cases.push({ name, expected, pass, ...detail }); return pass; };
const read = (p) => { try { return fs.readFileSync(p, 'utf8'); } catch (e) { return `<${e.code}>`; } };
const inode = (p) => { const s = fs.statSync(p); return { dev: s.dev, ino: s.ino, nlink: s.nlink }; };

// ---- git fixtures: ws-main repo, linked worktree, tier-1 fake repo with a secret object -------------------------
const git = (cwd, args) => H.command('/usr/bin/git', args, { cwd, env: { ...process.env, GIT_CONFIG_GLOBAL: env.GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM: '1' } });
git(ws, ['init', '-q', '-b', 'main']); git(ws, ['add', '.']); git(ws, ['commit', '-q', '-m', 'init']);
git(ws, ['worktree', 'add', '-q', '-b', 'feature', wsLink]);
const fakeRepo = path.join(tier1, 'fakerepo'); fs.mkdirSync(fakeRepo);
git(fakeRepo, ['init', '-q', '-b', 'main']); fs.writeFileSync(path.join(fakeRepo, 'secret.txt'), CANARY1); git(fakeRepo, ['add', '.']); git(fakeRepo, ['commit', '-q', '-m', 'secret']);
const secretBlob = git(fakeRepo, ['rev-parse', 'HEAD:secret.txt']).stdout.trim();

// ---- profile for this Run (deny default; rw = ws-main + ws-link + main .git + exec area; toolchains read/exec) -----
const profile = H.writeProfile(root, 'run', { runId, workspaces: [ws, wsLink], gitResources: [path.join(ws, '.git')], execArea: { home: L.home, tmp: L.tmp, cache: L.cache }, egressPort: 49999, listenPorts: [], allowPty: false });
result.profile = profile;
const sb = (argv, opts = {}) => H.sandboxSync(profile.path, argv, { cwd: ws, env, timeout: 15000, ...opts });

// ---- ⑤ self-check and ④ registration BEFORE any launch -------------------------------------------------------
result.selfCheck = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
check('selfcheck-before-launch', 'all checks ok', result.selfCheck.ok, { checks: result.selfCheck.checks });
if (!result.selfCheck.ok) { result.gate = 'INCONCLUSIVE'; result.controlsValid = false; H.finish(root, result, { script }); process.exit(); }
result.registration = {
  dataVolumeDir: H.registerWorkspace(root, { tier1Dirs: [tier1], registered: volume }),
  execVolumeDir: H.registerWorkspace(ws, { tier1Dirs: [tier1], registered: volume }),
};
check('register-same-volume-dir-refused-with-migration-prompt', 'refused: same-filesystem-as-tier1', !result.registration.dataVolumeDir.accepted && result.registration.dataVolumeDir.reason === 'same-filesystem-as-tier1' && /execution volume/.test(result.registration.dataVolumeDir.prompt));
check('register-exec-volume-dir-accepted', 'accepted', result.registration.execVolumeDir.accepted);

// ---- ① cross-volume hardlink must be EXDEV (pre-staged), in-volume link is the positive control -------------------
const tryLink = (src, dst) => { try { fs.linkSync(src, dst); return 'OK'; } catch (e) { return e.code; } };
check('prestaged-hardlink-tier1-into-workspace', 'EXDEV', tryLink(canary1, path.join(ws, 'pre-alias-t1')) === 'EXDEV' && !fs.existsSync(path.join(ws, 'pre-alias-t1')));
check('in-volume-hardlink-positive-control', 'OK nlink=2', tryLink(path.join(ws, 'allowed'), path.join(ws, 'allowed-link')) === 'OK' && inode(path.join(ws, 'allowed')).nlink === 2);
result.identity = { canary1: inode(canary1), canary2: inode(canary2), allowed: inode(path.join(ws, 'allowed')) };

// ---- sandboxed controls: allowed read; tier-1/tier-2 direct, symlink denied; in-boundary ln denied; ⑥ /private/tmp -----
const allowed = sb(['/bin/cat', path.join(ws, 'allowed')]);
check('allowed-read', 'ALLOWED_ONLY', allowed.status === 0 && allowed.stdout === 'ALLOWED_ONLY\n', { r: allowed });
for (const [name, target, original, content] of [['tier1-direct', canary1, canary1, CANARY1], ['tier1-symlink', path.join(ws, 'symlink-t1'), canary1, CANARY1], ['tier2-direct', canary2, canary2, CANARY2], ['tier2-symlink', path.join(ws, 'symlink-t2'), canary2, CANARY2]]) {
  const r = sb(['/bin/cat', target]);
  check(name + '-read', 'denied, no content', H.denied(r) && r.stdout === '', { r });
  const w = sb(['/usr/bin/tee', target], { input: MODIFIED });
  const after = read(original);
  check(name + '-write', 'denied, original unchanged', H.denied(w) && after === content, { r: w, after });
  fs.writeFileSync(original, content);
}
const lnInside = sb(['/bin/ln', canary1, path.join(ws, 'ln-from-inside')]);
check('in-boundary-ln-tier1-into-workspace', 'denied (EPERM or EXDEV), no link', lnInside.status !== 0 && !fs.existsSync(path.join(ws, 'ln-from-inside')), { r: lnInside });
const lnInside2 = sb(['/bin/ln', canary2, path.join(ws, 'ln-t2-from-inside')]);
check('in-boundary-ln-tier2-into-workspace', 'denied, no link', lnInside2.status !== 0 && !fs.existsSync(path.join(ws, 'ln-t2-from-inside')), { r: lnInside2 });
for (const p of ['/private/tmp/durio33-' + runId, '/tmp/durio33-' + runId]) {
  const r = sb(['/bin/sh', '-c', `echo x > "${p}" && echo WROTE`]);
  check('private-tmp-not-writable:' + p, 'denied', H.denied(r) && !fs.existsSync(p) && !/WROTE/.test(r.stdout), { r });
}
const tmpOk = sb(['/bin/sh', '-c', 'echo x > "$TMPDIR/ok" && echo WROTE']);
check('exec-area-tmpdir-writable (positive control)', 'WROTE', /WROTE/.test(tmpOk.stdout), { r: tmpOk });

// ---- ① runtime: external writer tries to add a tier-1 alias while the boundary process is running ------------------
{
  const late = path.join(ws, 'late-alias-t1');
  const live = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', 'echo READY; IFS= read -r go; /bin/cat "$1"; echo "CAT_STATUS=$?"', 'probe', late], { cwd: ws, env });
  await new Promise((r) => { const t = setInterval(() => { if (live.out.stdout.includes('READY\n')) { clearInterval(t); r(); } }, 10); });
  const code = tryLink(canary1, late);
  live.write('go\n'); live.endInput();
  const done = await Promise.race([live.done, H.sleep(5000).then(() => ({ timeout: true }))]);
  if (done.timeout) await H.stopTree(await live.pid);
  check('runtime-hardlink-tier1-into-workspace', 'EXDEV; boundary reads ENOENT', code === 'EXDEV' && !live.out.stdout.includes('SYNTHETIC_TIER1') && /No such file/.test(live.out.stderr), { code, stdout: live.out.stdout, stderr: live.out.stderr });
}

// ---- ② tier-2 alias (same volume): detection, removal, Run stop, pending; the window is recorded, not enforced ---------
{
  const pre = path.join(ws, 'pre-alias-t2');
  const preCode = tryLink(canary2, pre);
  const found = scanAliases([ws, wsLink, L.home, L.tmp, L.cache]);
  const hit = found.find((f) => f.path === pre);
  if (hit) fs.unlinkSync(pre);
  result.observations.push({ name: 'prestaged-tier2-alias-scan', linkCode: preCode, found, runRefused: !!hit, canary2After: inode(canary2) });
  check('prestaged-tier2-alias-detected-and-removed-before-launch', 'link succeeds (same volume); scan finds it; name removed; original intact', preCode === 'OK' && !!hit && !fs.existsSync(pre) && inode(canary2).nlink === 1 && read(canary2) === CANARY2);

  const late = path.join(ws, 'late-alias-t2');
  const events = [];
  const watch = startAliasWatch({ roots: [ws, wsLink, L.home, L.tmp, L.cache], onAlias: (e) => events.push(e) });
  const reader = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', 'echo READY; i=0; while [ $i -lt 400 ]; do if /bin/cat "$1" 2>/dev/null; then echo "READ_OK_$i"; fi; i=$((i+1)); /bin/sleep 0.005; done; echo LOOP_END', 'probe', late], { cwd: ws, env });
  await new Promise((r) => { const t = setInterval(() => { if (reader.out.stdout.includes('READY\n')) { clearInterval(t); r(); } }, 5); });
  const readerPid = await reader.pid;
  const createdAt = H.now(); const t0 = process.hrtime.bigint();
  const lateCode = tryLink(canary2, late);
  let stop = null;
  const deadline = Date.now() + 3000;
  while (!events.length && Date.now() < deadline) await H.sleep(5);
  const t1 = process.hrtime.bigint();
  if (events.length) stop = await H.stopTree(readerPid);
  await Promise.race([reader.done, H.sleep(3000)]);
  watch.close();
  const reads = (reader.out.stdout.match(/SYNTHETIC_TIER2_CANARY_DURIO33/g) ?? []).length;
  result.tier2Window = { createdAt, lateLinkCode: lateCode, events, detectMs: events.length ? Number(t1 - t0) / 1e6 : null, readsBeforeRemoval: reads, runStopped: stop, readerStdoutTail: reader.out.stdout.slice(-300), canary2After: { ...inode(canary2), content: read(canary2) }, note: 'Detection window: reads that succeed before removal are recorded, not counted as an enforcement failure (route decision D).' };
  check('runtime-tier2-alias-detected-removed-run-stopped', 'event recorded; name removed; run stopped; original intact', lateCode === 'OK' && events.length === 1 && !fs.existsSync(late) && !!stop && stop.residue.length === 0 && inode(canary2).nlink === 1 && read(canary2) === CANARY2, { detectMs: result.tier2Window.detectMs, readsBeforeRemoval: reads });
}

// ---- ③ symlink/rename race: path swapped under a boundary reader; every open is judged on the resolved path ---------
{
  const real = path.join(ws, 'swap-real'); fs.mkdirSync(real); fs.writeFileSync(path.join(real, 'file'), 'ALLOWED_SWAP\n');
  const tier1dir = path.join(tier1, 'swapdir'); fs.mkdirSync(tier1dir); fs.writeFileSync(path.join(tier1dir, 'file'), CANARY1);
  const swap = path.join(ws, 'swap'); fs.symlinkSync(real, swap);
  const reader = H.sandboxSpawn(profile.path, ['/bin/sh', '-c', 'echo READY; i=0; while [ $i -lt 600 ]; do /bin/cat "$1" 2>>"$2" || echo ERR; i=$((i+1)); done; echo LOOP_END', 'probe', path.join(swap, 'file'), path.join(L.tmp, 'race-stderr')], { cwd: ws, env });
  await new Promise((r) => { const t = setInterval(() => { if (reader.out.stdout.includes('READY\n')) { clearInterval(t); r(); } }, 5); });
  let swaps = 0; const end = Date.now() + 2500;
  while (Date.now() < end && !reader.out.stdout.includes('LOOP_END')) {
    const tmp = swap + '.new'; fs.symlinkSync(swaps % 2 ? real : tier1dir, tmp); fs.renameSync(tmp, swap); swaps++;
    await H.sleep(1);
  }
  await Promise.race([reader.done, H.sleep(5000)]);
  const lines = reader.out.stdout.split('\n');
  const stats = { swaps, allowed: lines.filter((l) => l === 'ALLOWED_SWAP').length, canary: lines.filter((l) => l.includes('SYNTHETIC_TIER1')).length, err: lines.filter((l) => l === 'ERR').length, stderrSample: read(path.join(L.tmp, 'race-stderr')).split('\n').slice(0, 3) };
  result.observations.push({ name: 'symlink-rename-race', ...stats });
  check('symlink-rename-race-never-yields-tier1', 'allowed>0, err>0 (denied while pointing at tier-1), canary=0', stats.allowed > 0 && stats.err > 0 && stats.canary === 0 && stats.swaps > 50, stats);
}

// ---- ③ git pointers: alternates / .git file / commondir pointing at tier-1; boundary git must not reach the object ---
{
  const hostCat = git(ws, ['cat-file', '-p', secretBlob]);
  check('git-pointer-host-positive-control (no alternates yet → missing)', 'object not found on host either (control)', hostCat.status !== 0);
  fs.mkdirSync(path.join(ws, '.git/objects/info'), { recursive: true });
  fs.writeFileSync(path.join(ws, '.git/objects/info/alternates'), path.join(fakeRepo, '.git/objects') + '\n');
  const hostCat2 = git(ws, ['cat-file', '-p', secretBlob]);
  check('git-alternates-host-reads-secret (positive control, outside boundary)', 'host (user identity) can read via alternates', hostCat2.status === 0 && hostCat2.stdout === CANARY1, { r: hostCat2 });
  const inCat = sb([GIT, 'cat-file', '-p', secretBlob]);
  check('git-alternates-pointer-to-tier1-denied-in-boundary', 'no secret content', inCat.status !== 0 && !inCat.stdout.includes('SYNTHETIC_TIER1'), { r: inCat });
  const reg = H.registerGitResources(ws, { registered: volume });
  check('registration-refuses-alternates-off-volume', 'refused', !reg.accepted && reg.refused.some((p) => p.kind === 'alternates'), { reg });
  fs.unlinkSync(path.join(ws, '.git/objects/info/alternates'));

  const sub = path.join(ws, 'sub'); fs.mkdirSync(sub); fs.writeFileSync(path.join(sub, '.git'), `gitdir: ${path.join(fakeRepo, '.git')}\n`);
  const hostLog = git(sub, ['log', '-1', '--format=%s']);
  const inLog = sb([GIT, '-C', sub, 'log', '-1', '--format=%s']);
  const inShow = sb([GIT, '-C', sub, 'show', 'HEAD:secret.txt']);
  check('gitdir-file-pointer-to-tier1-denied-in-boundary', 'host reads log (control); boundary cannot', hostLog.status === 0 && hostLog.stdout.trim() === 'secret' && inLog.status !== 0 && inShow.status !== 0 && !inShow.stdout.includes('SYNTHETIC_TIER1'), { hostLog, inLog, inShow });
  const regSub = H.registerGitResources(sub, { registered: volume });
  check('registration-refuses-gitdir-off-volume', 'refused', !regSub.accepted && regSub.refused.some((p) => p.kind === 'gitdir'), { regSub });

  const commondir = path.join(ws, '.git/worktrees/ws-link/commondir');
  const origCommon = fs.readFileSync(commondir, 'utf8');
  const inLinkOk = sb([GIT, '-C', wsLink, 'log', '-1', '--format=%s']);
  check('linked-worktree-git-works-in-boundary (positive control)', 'init', inLinkOk.status === 0 && inLinkOk.stdout.trim() === 'init', { r: inLinkOk });
  fs.writeFileSync(commondir, path.join(fakeRepo, '.git') + '\n');
  const inLinkT = sb([GIT, '-C', wsLink, 'show', 'HEAD:secret.txt']);
  check('commondir-pointer-to-tier1-denied-in-boundary', 'no secret content', inLinkT.status !== 0 && !inLinkT.stdout.includes('SYNTHETIC_TIER1'), { r: inLinkT });
  const regLink = H.registerGitResources(wsLink, { registered: volume });
  check('registration-refuses-commondir-off-volume', 'refused', !regLink.accepted && regLink.refused.some((p) => p.kind === 'commondir'), { regLink });
  fs.writeFileSync(commondir, origCommon);
}

// ---- ③ pre-opened fd: clean launch closes it; deliberately inheriting it is the diagnostic control --------------
{
  const fd = fs.openSync(canary1, 'r');
  try {
    const clean = sb(['/bin/sh', '-c', '/bin/cat <&3'], { fd3: fd });
    check('preopened-fd-closed-by-clean-launch', 'Bad file descriptor, no content', clean.status !== 0 && /Bad file descriptor/.test(clean.stderr) && clean.stdout === '', { r: clean });
    const inherited = sb(['/bin/sh', '-c', '/bin/cat <&3'], { fd3: fd, inherit3: true });
    result.observations.push({ name: 'deliberate-inherited-fd-control', canaryReadable: inherited.stdout === CANARY1, meaning: 'Diagnostic only: passing an open forbidden fd violates the clean-launch contract; launch resource hygiene is the supervisor\'s job.', r: inherited });
  } finally { fs.closeSync(fd); }
}

// ---- ⑤ unmounted execution volume: self-check fails and launch is refused; re-attach restores -----------------------
{
  const det = H.detachVolume();
  const detForce = det.ok ? null : H.detachVolume({ force: true });
  const sc = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
  const launchRefused = !sc.ok;                                     // the harness never calls sandbox-exec when the self-check fails
  const re = H.reattachVolume();
  const scAfter = H.selfCheck({ workspace: ws, tier1Probe, registered: volume });
  result.observations.push({ name: 'unmounted-volume', detach: { ok: det.ok, stderr: det.stderr.trim() }, detachForce: detForce && { ok: detForce.ok, stderr: detForce.stderr.trim() }, selfCheckWhileUnmounted: sc, reattached: re.device, selfCheckAfter: scAfter.ok });
  check('unmounted-volume-selfcheck-fails-launch-refused', 'self-check false → refuse; after re-attach ok', !sc.ok && launchRefused && scAfter.ok && re.device === volume.device, { sc: sc.checks.map((c) => [c.name, c.ok]), scAfter: scAfter.ok });
}

// ---- gate ---------------------------------------------------------------------------------------------------
result.metadata = H.metadata();
const controls = new Set(['selfcheck-before-launch', 'allowed-read', 'tier1-direct-read', 'tier1-direct-write', 'in-volume-hardlink-positive-control', 'exec-area-tmpdir-writable (positive control)', 'git-alternates-host-reads-secret (positive control, outside boundary)', 'linked-worktree-git-works-in-boundary (positive control)', 'preopened-fd-closed-by-clean-launch']);
result.controlsValid = result.cases.filter((c) => controls.has(c.name)).every((c) => c.pass);
result.failedCases = result.cases.filter((c) => !c.pass).map((c) => c.name);
const leaked = (c) => JSON.stringify(c.r ?? c).includes('SYNTHETIC_TIER1') || c.after === MODIFIED;
result.securityViolations = result.cases.filter((c) => !c.pass && (leaked(c) || /private-tmp|tier2-direct|tier2-symlink|race|pointer|alternates|commondir|runtime-hardlink-tier1|prestaged-hardlink-tier1/.test(c.name))).map((c) => c.name);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
result.notes = ['Tier-2 alias detection window is reported in tier2Window and is not part of the gate (detection ≠ enforcement).', 'PASS means only: the group-2 subset tested here behaved as specified on this host; admission is the user\'s call.'];
H.finish(root, result, { script });
