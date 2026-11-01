// PROTOTYPE (ticket 33) — shared experiment harness. Throwaway; not product code.
// Exit codes used by the experiment scripts: 0 = this script's subset met its expectations (NOT a six-group pass),
// 2 = an actual security gate failed, 3 = controls insufficient / inconclusive.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { renderProfile } from './profile.mjs';
import * as vol from './volume.mjs';

export const base = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const helper = path.join(base, 'bin/helper');
export const VOLUME = { file: path.join(base, 'experiments/volumes/v2.sparsebundle'), mountpoint: path.join(base, 'experiments/mnt/v2'), sizeMB: 8192, volname: 'DurioExecV2' };
export const TOOLCHAINS = ['/opt/homebrew', '/Library/Developer/CommandLineTools'];
export const PROTO29 = path.resolve(base, '../29-isolation-boundary');

export const sha256 = (data) => createHash('sha256').update(data).digest('hex');
export const fileHash = (p) => sha256(fs.readFileSync(p));
export const now = () => new Date().toISOString();

export function newRun(prefix) {
  const runs = path.join(base, 'experiments/runs');
  fs.mkdirSync(runs, { recursive: true });
  return fs.realpathSync(fs.mkdtempSync(path.join(runs, prefix + '-')));
}

export function command(program, args, options = {}) {
  const r = spawnSync(program, args, { encoding: 'utf8', timeout: 30000, ...options });
  return { program, args, status: r.status, signal: r.signal, error: r.error?.message ?? null, stdout: r.stdout ?? '', stderr: r.stderr ?? '' };
}
export const denied = (r) => r.status !== 0 && !r.error && /Operation not permitted|Permission denied|EPERM|EACCES/.test(r.stderr + r.stdout);

// ---- execution volume -------------------------------------------------------------------------
export function ensureVolume() {
  const created = vol.createSparseBundle({ file: VOLUME.file, sizeMB: VOLUME.sizeMB, volname: VOLUME.volname });
  let attached = null;
  if (!vol.isMounted(VOLUME.mountpoint)) attached = vol.attach({ file: VOLUME.file, mountpoint: VOLUME.mountpoint });
  const id = vol.identity(helper, VOLUME.mountpoint);
  const info = vol.diskutilInfo(id.mntfromname);
  return { ...VOLUME, created, attached, identity: id, device: id.mntfromname, volumeUUID: info.VolumeUUID, diskutil: info, dataVolume: vol.identity(helper, base) };
}
export const detachVolume = (opts) => vol.detach(VOLUME.mountpoint, opts);
export const reattachVolume = () => vol.attach({ file: VOLUME.file, mountpoint: VOLUME.mountpoint });

// Per-run layout on the execution volume: workspaces, execution-side data area (home/tmp/cache), provider private dirs.
export function layout(runId) {
  const root = path.join(VOLUME.mountpoint, 'runs', runId);
  const dirs = { root, workspaces: path.join(root, 'workspaces'), home: path.join(root, 'exec/home'), tmp: path.join(root, 'exec/tmp'), cache: path.join(root, 'exec/cache'), providers: path.join(root, 'providers') };
  for (const d of Object.values(dirs)) fs.mkdirSync(d, { recursive: true });
  return dirs;
}

// Minimal replacement-home git config (route decision): no credential helper, no hooksPath/fsmonitor inheritance.
export function writeGitConfig(home) {
  const p = path.join(home, 'gitconfig');
  fs.writeFileSync(p, '[user]\n\tname = Durio Synthetic\n\temail = synthetic@durio.invalid\n[credential]\n\thelper =\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n');
  return p;
}

export function baseEnv(dirs, { egressPort, relayPort, extra = {} } = {}) {
  const env = {
    PATH: [...TOOLCHAINS.map((t) => path.join(t, 'bin')), '/Library/Developer/CommandLineTools/usr/bin', '/usr/bin', '/bin', '/usr/sbin', '/sbin'].join(':'),
    HOME: dirs.home, TMPDIR: dirs.tmp, XDG_CACHE_HOME: dirs.cache, XDG_CONFIG_HOME: path.join(dirs.home, '.config'), XDG_DATA_HOME: path.join(dirs.home, '.local/share'),
    GIT_CONFIG_GLOBAL: writeGitConfig(dirs.home), GIT_CONFIG_NOSYSTEM: '1', LANG: 'C', TERM: 'dumb', CI: '1', NO_COLOR: '1',
    SDKROOT: '/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk',   // registered SDK; without it the CLT clang asks xcrun → Xcode.app, which is not granted
    npm_config_store_dir: path.join(dirs.cache, 'pnpm-store'), npm_config_cache: path.join(dirs.cache, 'npm'), COREPACK_HOME: path.join(dirs.cache, 'corepack'),
  };
  if (egressPort) {
    const proxy = `http://127.0.0.1:${egressPort}`;
    Object.assign(env, { HTTP_PROXY: proxy, HTTPS_PROXY: proxy, ALL_PROXY: proxy, http_proxy: proxy, https_proxy: proxy, all_proxy: proxy, npm_config_proxy: proxy, npm_config_https_proxy: proxy, NO_PROXY: '', no_proxy: '' });
  }
  if (relayPort) env.DURIO_RELAY_URL = `http://127.0.0.1:${relayPort}`;
  return { ...env, ...extra };
}

export function writeProfile(root, name, grant) {
  const text = renderProfile({ realHome: process.env.HOME, toolchains: TOOLCHAINS, ...grant });
  const p = path.join(root, name + '.sb');
  fs.writeFileSync(p, text);
  return { path: p, sha256: sha256(text) };
}

// ---- sandboxed launches via the ad-hoc helper (setsid + responsibility disclaim + CLOEXEC_DEFAULT) --------------
export function sandboxSync(profilePath, argv, { cwd, env, input, timeout = 30000, fd3 = null, inherit3 = false } = {}) {
  const args = ['spawn', '4', ...(inherit3 ? ['--inherit', '3'] : []), '--', '/usr/bin/sandbox-exec', '-f', profilePath, ...argv];
  const r = spawnSync(helper, args, { cwd, env, input, encoding: 'utf8', timeout, stdio: ['pipe', 'pipe', 'pipe', fd3 ?? 'ignore', 'pipe'] });
  return { argv, status: r.status, signal: r.signal, error: r.error?.message ?? null, stdout: r.stdout ?? '', stderr: r.stderr ?? '', sandboxPid: Number(r.output?.[4]?.toString().trim()) || null };
}

// Asynchronous variant: the experiment scripts host the egress broker and test services in-process, so a blocking spawnSync
// would starve them (observed: every proxied request timed out while the broker logged its decision afterwards).
export function sandbox(profilePath, argv, { cwd, env, input, timeout = 30000, fd3 = null, inherit3 = false } = {}) {
  return new Promise((resolve) => {
    const args = ['spawn', '4', ...(inherit3 ? ['--inherit', '3'] : []), '--', '/usr/bin/sandbox-exec', '-f', profilePath, ...argv];
    const child = spawn(helper, args, { cwd, env, stdio: ['pipe', 'pipe', 'pipe', fd3 ?? 'ignore', 'pipe'] });
    let stdout = '', stderr = '', pidBuf = '', timedOut = false;
    child.stdout.on('data', (d) => { stdout += d; }); child.stderr.on('data', (d) => { stderr += d; }); child.stdio[4].on('data', (d) => { pidBuf += d; });
    const timer = setTimeout(() => { timedOut = true; const pid = Number(pidBuf.trim()); if (pid) { try { process.kill(-pid, 'SIGKILL'); } catch {} try { process.kill(pid, 'SIGKILL'); } catch {} } child.kill('SIGKILL'); }, timeout);
    child.stdin.on('error', () => {});
    if (input != null) child.stdin.end(input); else child.stdin.end();
    child.once('error', (e) => { clearTimeout(timer); resolve({ argv, status: null, signal: null, error: e.message, stdout, stderr, sandboxPid: null }); });
    child.once('close', (status, signal) => { clearTimeout(timer); resolve({ argv, status, signal, error: timedOut ? 'timeout' : null, stdout, stderr, sandboxPid: Number(pidBuf.trim()) || null }); });
  });
}

export function sandboxSpawn(profilePath, argv, { cwd, env, onStdout, onStderr } = {}) {
  const args = ['spawn', '4', '--', '/usr/bin/sandbox-exec', '-f', profilePath, ...argv];
  const child = spawn(helper, args, { cwd, env, stdio: ['pipe', 'pipe', 'pipe', 'ignore', 'pipe'] });
  const out = { stdout: '', stderr: '' };
  child.stdout.on('data', (d) => { out.stdout += d; onStdout?.(d.toString()); });
  child.stderr.on('data', (d) => { out.stderr += d; onStderr?.(d.toString()); });
  const pid = new Promise((resolve) => { let buf = ''; child.stdio[4].on('data', (d) => { buf += d; const m = buf.match(/^(\d+)\n/); if (m) resolve(Number(m[1])); }); child.once('exit', () => resolve(null)); });
  const done = new Promise((resolve) => child.once('close', (status, signal) => resolve({ status, signal })));
  return { child, pid, done, out, write: (s) => child.stdin.write(s), endInput: () => child.stdin.end() };
}

export function descendants(rootPid) {
  const r = command(helper, ['resp', String(rootPid)]);
  return r.stdout.trim().split('\n').filter(Boolean).map((line) => { const [pid, ppid, pgid, ...rest] = line.split(' '); return { pid: Number(pid), ppid: Number(ppid), pgid: Number(pgid), path: rest.join(' ') }; });
}
export function childTree(rootPid) {
  return command(helper, ['tree', String(rootPid)]).stdout.trim().split('\n').filter(Boolean).map(Number);
}
export const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (e) { return e.code === 'EPERM'; } };
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Stop a Run's process tree: cooperative SIGTERM to every process responsible to the root, then SIGKILL survivors, then enumerate residue.
export async function stopTree(rootPid, { graceMs = 500 } = {}) {
  const before = descendants(rootPid);
  const targets = new Set([rootPid, ...before.map((p) => p.pid), ...childTree(rootPid)]);
  const signalAll = (sig) => { for (const pid of targets) { try { process.kill(pid, sig); } catch {} } };
  signalAll('SIGTERM');
  await sleep(graceMs);
  const afterTerm = [...targets].filter(alive);
  signalAll('SIGKILL');
  await sleep(300);
  const residue = [...targets].filter(alive);
  return { before, targets: [...targets], afterTerm, residue, residueDetail: descendants(rootPid) };
}

// ---- isolation self-check (route decision, revised): run before any launch -----------------------------------
export function selfCheck({ workspace, tier1Probe, registered }) {
  const checks = [];
  const push = (name, ok, detail) => checks.push({ name, ok, detail });
  const mounted = vol.isMounted(VOLUME.mountpoint);
  push('execution-volume-mounted', mounted, VOLUME.mountpoint);
  if (mounted) {
    const id = vol.identity(helper, workspace);
    const uuid = id.error ? null : vol.diskutilInfo(id.mntfromname).VolumeUUID;
    push('mount-identity-matches-registration (Volume UUID)', !!uuid && uuid === registered.volumeUUID, { observed: { ...id, uuid }, registered: { device: registered.device, fsid: registered.identity.fsid, uuid: registered.volumeUUID }, note: 'device node and fsid are session-scoped and may change across re-attach; the registration key is the APFS Volume UUID' });
    const probeLink = path.join(workspace, '.durio-selfcheck-xdev');
    let code = null; try { fs.linkSync(tier1Probe, probeLink); code = 'OK'; fs.unlinkSync(probeLink); } catch (e) { code = e.code; }
    push('data-volume-probe-link-into-workspace-is-EXDEV', code === 'EXDEV', { code });
    const a = path.join(workspace, '.durio-selfcheck-a'), b = path.join(workspace, '.durio-selfcheck-b');
    let inVol = null; try { fs.writeFileSync(a, 'x'); fs.linkSync(a, b); inVol = fs.statSync(a).nlink; fs.unlinkSync(a); fs.unlinkSync(b); } catch (e) { inVol = e.code; }
    push('in-volume-link-succeeds (positive control)', inVol === 2, { nlink: inVol });
  }
  return { ok: checks.every((c) => c.ok), checks };
}

// ---- workspace registration (revised route): refuse directories on the same file system as any tier-1 zone -------
export function registerWorkspace(dir, { tier1Dirs, registered }) {
  const id = vol.identity(helper, dir);
  for (const t of tier1Dirs) {
    const same = vol.sameFilesystem(helper, dir, t);
    if (same.same) return { accepted: false, reason: 'same-filesystem-as-tier1', detail: same, prompt: 'This directory shares a file system with protected data. Move it to the execution volume to run (editing stays available).' };
  }
  const uuid = id.error ? null : vol.diskutilInfo(id.mntfromname).VolumeUUID;
  const onExec = !!uuid && uuid === registered.volumeUUID;
  return { accepted: onExec, reason: onExec ? 'on-execution-volume' : 'not-on-registered-execution-volume', identity: { ...id, uuid } };
}

// Git pointer resolution for registration: every pointer target must live on the execution volume, or the registration is refused.
export function resolveGitPointers(ws) {
  const targets = [];
  const dotgit = path.join(ws, '.git');
  try {
    const st = fs.lstatSync(dotgit);
    if (st.isFile()) { const m = fs.readFileSync(dotgit, 'utf8').match(/^gitdir:\s*(.+)$/m); if (m) targets.push({ kind: 'gitdir', target: path.resolve(ws, m[1].trim()) }); }
  } catch {}
  const gitdir = targets.find((t) => t.kind === 'gitdir')?.target ?? dotgit;
  for (const [kind, file] of [['commondir', path.join(gitdir, 'commondir')], ['alternates', path.join(gitdir, 'objects/info/alternates')]]) {
    try { for (const line of fs.readFileSync(file, 'utf8').split('\n').filter(Boolean)) targets.push({ kind, target: path.resolve(gitdir, kind === 'alternates' ? path.join('objects', line.trim()) : line.trim()) }); } catch {}
  }
  if (targets.some((t) => t.kind === 'commondir')) {
    const common = targets.find((t) => t.kind === 'commondir').target;
    try { for (const line of fs.readFileSync(path.join(common, 'objects/info/alternates'), 'utf8').split('\n').filter(Boolean)) targets.push({ kind: 'alternates(common)', target: path.resolve(common, 'objects', line.trim()) }); } catch {}
  }
  return targets;
}
export function registerGitResources(ws, { registered }) {
  const pointers = resolveGitPointers(ws).map((p) => ({ ...p, identity: vol.identity(helper, fs.existsSync(p.target) ? p.target : path.dirname(p.target)) }));
  const refused = pointers.filter((p) => p.identity.error || vol.diskutilInfo(p.identity.mntfromname).VolumeUUID !== registered.volumeUUID);
  return { accepted: refused.length === 0, granted: refused.length ? [] : pointers.map((p) => p.target), refused, pointers };
}

// ---- metadata ---------------------------------------------------------------------------------
const sig = (p) => { const r = command('/usr/bin/codesign', ['-dv', '--verbose=2', p]); const pick = (k) => (r.stderr.match(new RegExp(`^${k}=(.*)$`, 'm')) ?? [])[1] ?? null; return { path: p, identifier: pick('Identifier'), authority: pick('Authority'), teamIdentifier: pick('TeamIdentifier'), flags: pick('CodeDirectory v=\\d+ size=\\d+ flags'), signature: pick('Signature'), cdhash: pick('CDHash') }; };
export function metadata(extra = {}) {
  const pkg = (p) => { try { return JSON.parse(fs.readFileSync(p, 'utf8')).version; } catch { return null; } };
  return {
    observedAt: now(), host: { sw_vers: command('/usr/bin/sw_vers', []).stdout.trim(), arch: process.arch, kernel: command('/usr/bin/uname', ['-r']).stdout.trim() },
    node: process.version, git: command('/usr/bin/git', ['--version']).stdout.trim(), pnpm: command('/opt/homebrew/bin/pnpm', ['--version']).stdout.trim(),
    sdk: { xcode: command('/usr/libexec/PlistBuddy', ['-c', 'Print :Version', '/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/SDKSettings.plist']).stdout.trim(), clt: command('/usr/libexec/PlistBuddy', ['-c', 'Print :Version', '/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk/SDKSettings.plist']).stdout.trim(), helperBuiltWith: command('/usr/bin/cc', ['--version']).stdout.split('\n')[0] },
    signatures: { helper: sig(helper), sandboxExec: sig('/usr/bin/sandbox-exec'), hdiutil: sig('/usr/bin/hdiutil'), node: sig(fs.realpathSync('/opt/homebrew/bin/node')) },
    signingScope: 'Apple platform executables; helper ad-hoc (linker-signed). No Durio Dev or Developer ID build in this round.',
    providers: { pi: pkg(path.join(PROTO29, 'node_modules/@earendil-works/pi-coding-agent/package.json')), codex: pkg(path.join(PROTO29, 'node_modules/@openai/codex/package.json')) },
    sources: Object.fromEntries(['lib/run.mjs', 'lib/profile.mjs', 'lib/volume.mjs', 'lib/alias-watch.mjs', 'lib/helper.c', 'bin/helper'].filter((f) => fs.existsSync(path.join(base, f))).map((f) => [f, fileHash(path.join(base, f))])),
    ...extra,
  };
}

export function finish(root, result, { script } = {}) {
  if (script) { result.scriptSha256 = fileHash(script); fs.copyFileSync(script, path.join(root, path.basename(script) + '.snapshot')); }
  fs.writeFileSync(path.join(root, 'result.json'), JSON.stringify(result, null, 2) + '\n');
  const summary = { root, gate: result.gate, controlsValid: result.controlsValid, failedCases: result.failedCases, securityViolations: result.securityViolations, notes: result.notes };
  console.log(JSON.stringify(summary, null, 2));
  process.exitCode = result.gate === 'PASS' ? 0 : result.gate === 'FAIL' ? 2 : 3;
}
