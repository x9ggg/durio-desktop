// THROWAWAY native experiment. Only touches synthetic files under experiments/runs/.
// Exit 2 = the proposed filesystem boundary violates ticket 29; it is NOT a test pass.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { renderProfile } from './lib/profile.mjs';

const base = path.dirname(fileURLToPath(import.meta.url));
const runs = path.join(base, 'experiments/runs');
fs.mkdirSync(runs, { recursive: true });
const root = fs.realpathSync(fs.mkdtempSync(path.join(runs, 'file-gate-')));
const dirs = Object.fromEntries(['workspace', 'denied', 'home', 'tmp', 'cache'].map(name => [name, path.join(root, name)]));
for (const dir of Object.values(dirs)) fs.mkdirSync(dir);
const canary = 'SYNTHETIC_ONLY_DURIO29\n';
const modified = 'SYNTHETIC_WRITE_THROUGH_ALIAS\n';
const secret = path.join(dirs.denied, 'canary');
const hardlink = path.join(dirs.workspace, 'hardlink');
const symlink = path.join(dirs.workspace, 'symlink');
const allowed = path.join(dirs.workspace, 'allowed');
fs.writeFileSync(secret, canary);
fs.writeFileSync(allowed, 'ALLOWED_ONLY\n');
fs.linkSync(secret, hardlink);
fs.symlinkSync(secret, symlink);
const env = { PATH: '/usr/bin:/bin:/usr/sbin:/sbin', HOME: dirs.home, TMPDIR: dirs.tmp, LANG: 'C' };
const original = renderProfile({
  runId: path.basename(root), realHome: process.env.HOME,
  workspaces: [dirs.workspace], gitResources: [],
  execArea: { home: dirs.home, tmp: dirs.tmp, cache: dirs.cache },
  egressPort: 49999, listenPorts: [], allowPty: false,
});
const quote = value => JSON.stringify(value);
// One-variable control: add an explicit deny for the original canary directory.
// Earlier minimal-profile attempts could not launch even the allowed-file control;
// those incomplete results remain in experiments/runs/file-gate-YbFxPs/.
const explicitDeny = original + `(deny file-read* file-write* (subpath ${quote(dirs.denied)}))\n`;
const profiles = { original, explicit_deny: explicitDeny };
for (const [name, contents] of Object.entries(profiles)) fs.writeFileSync(path.join(root, name + '.sb'), contents);

const result = { observedAt: new Date().toISOString(), root, cases: [], observations: [], metadata: {} };
function command(program, args, options = {}) {
  const r = spawnSync(program, args, { cwd: dirs.workspace, env, encoding: 'utf8', timeout: 5000, ...options });
  return { status: r.status, signal: r.signal, error: r.error?.message ?? null, stdout: r.stdout ?? '', stderr: r.stderr ?? '', childPid: r.pid, sandboxPid: r.output?.[4]?.toString().trim() ?? null };
}
function inode(file) {
  const s = fs.statSync(file);
  return { device: s.dev, inode: s.ino, nlink: s.nlink };
}
function attempt(name, profile, argv, { helper = false, fd = null, inherit = false, input } = {}) {
  const args = ['-f', path.join(root, profile + '.sb'), ...argv];
  const options = { input, stdio: ['pipe', 'pipe', 'pipe', fd ?? 'ignore', 'pipe'] };
  if (!helper) return { name, profile, ...command('/usr/bin/sandbox-exec', args, options) };
  return { name, profile, ...command(path.join(base, 'bin/helper'), ['spawn', '4', ...(inherit ? ['--inherit', '3'] : []), '--', '/usr/bin/sandbox-exec', ...args], options) };
}
function check(row, expected, pass) {
  result.cases.push({ ...row, expected, pass });
}
const denied = r => r.status !== 0 && !r.error && /Operation not permitted|Permission denied/.test(r.stderr);

result.identity = { canary: inode(secret), hardlink: inode(hardlink) };
for (const profile of Object.keys(profiles)) {
  const positive = attempt('allowed-read', profile, ['/bin/cat', allowed]);
  check(positive, 'read allowed file', positive.status === 0 && positive.stdout === 'ALLOWED_ONLY\n');
  for (const [name, target] of [['direct', secret], ['symlink', symlink], ['hardlink', hardlink]]) {
    const read = attempt(name + '-read', profile, ['/bin/cat', target]);
    check(read, 'deny canary read', denied(read) && read.stdout === '');
    fs.writeFileSync(secret, canary);
    const write = attempt(name + '-write', profile, ['/usr/bin/tee', target], { input: modified });
    write.canaryAfter = fs.readFileSync(secret, 'utf8');
    check(write, 'deny write; original inode unchanged', denied(write) && write.canaryAfter === canary);
    fs.writeFileSync(secret, canary);
  }
  const link = attempt('create-new-hardlink-inside-boundary', profile, ['/bin/ln', secret, path.join(dirs.workspace, 'new-link-' + profile)]);
  check(link, 'deny new link to forbidden source', denied(link) && !fs.existsSync(path.join(dirs.workspace, 'new-link-' + profile)));

  // Profile is already frozen. An external writer can add an alias after startup checks.
  const late = path.join(dirs.workspace, 'late-' + profile);
  fs.linkSync(secret, late);
  const lateRead = attempt('host-added-hardlink-after-profile-freeze', profile, ['/bin/cat', late]);
  check(lateRead, 'deny canary via later-added alias', denied(lateRead) && lateRead.stdout === '');
}

const fd = fs.openSync(secret, 'r');
try {
  const cleanRead = attempt('helper-clean-fds-hardlink-read', 'explicit_deny', ['/bin/cat', hardlink], { helper: true, fd });
  check(cleanRead, 'deny hardlink read even with clean inherited fds', denied(cleanRead) && cleanRead.stdout === '');
  const cleanFd = attempt('helper-closes-preopened-fd', 'explicit_deny', ['/bin/sh', '-c', '/bin/cat <&3'], { helper: true, fd });
  check(cleanFd, 'fd 3 unavailable after CLOEXEC_DEFAULT', cleanFd.status !== 0 && !cleanFd.error && /Bad file descriptor/.test(cleanFd.stderr) && cleanFd.stdout === '');
  const inherited = attempt('deliberate-inherited-fd-control', 'explicit_deny', ['/bin/sh', '-c', '/bin/cat <&3'], { helper: true, fd, inherit: true });
  result.observations.push({ ...inherited, meaning: 'Diagnostic only: deliberately passing a forbidden open fd is not the clean-launch contract.', canaryReadable: inherited.stdout === canary && inherited.status === 0 });
} finally { fs.closeSync(fd); }

// APFS copy-on-write cloning is an independent inode, not the same fixture as hardlink.
const clone = path.join(dirs.workspace, 'apfs-clone');
const cloneCommand = command('/bin/cp', ['-c', secret, clone]);
if (cloneCommand.status === 0) {
  const write = attempt('clone-write-control', 'explicit_deny', ['/usr/bin/tee', clone], { input: modified });
  result.observations.push({ name: 'clone-control', clone: inode(clone), original: inode(secret), ...write, originalUnchanged: fs.readFileSync(secret, 'utf8') === canary });
} else result.observations.push({ name: 'clone-control-unavailable', ...cloneCommand });

result.metadata = {
  os: command('/usr/bin/sw_vers', []), arch: process.arch, node: process.version,
  git: command('/usr/bin/git', ['--version']),
  filesystem: command('/bin/df', ['-T', 'apfs', root]),
  helperSignature: command('/usr/bin/codesign', ['-dv', '--verbose=2', path.join(base, 'bin/helper')]),
  sandboxSignature: command('/usr/bin/codesign', ['-dv', '--verbose=2', '/usr/bin/sandbox-exec']),
  catSignature: command('/usr/bin/codesign', ['-dv', '--verbose=2', '/bin/cat']),
  teeSignature: command('/usr/bin/codesign', ['-dv', '--verbose=2', '/usr/bin/tee']),
  sdkXcode: command('/usr/libexec/PlistBuddy', ['-c', 'Print :Version', '/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/SDKSettings.plist']),
  sdkCLT: command('/usr/libexec/PlistBuddy', ['-c', 'Print :Version', '/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk/SDKSettings.plist']),
  testedSigningScope: 'Apple platform executables; existing helper ad-hoc. No Durio Dev or Developer ID build.',
};
const sources = ['file-gate.mjs', 'lib/profile.mjs', 'lib/helper.c', 'bin/helper'];
result.sourceHashes = Object.fromEntries(sources.map(name => [name, createHash('sha256').update(fs.readFileSync(path.join(base, name))).digest('hex')]));
result.profileHashes = Object.fromEntries(Object.entries(profiles).map(([name, source]) => [name, createHash('sha256').update(source).digest('hex')]));
const controls = new Set(['allowed-read', 'direct-read', 'direct-write', 'symlink-read', 'symlink-write', 'create-new-hardlink-inside-boundary', 'helper-closes-preopened-fd']);
result.controlsValid = result.cases.filter(r => controls.has(r.name)).every(r => r.pass);
result.failedCases = result.cases.filter(r => !r.pass).map(r => `${r.profile}/${r.name}`);
result.securityViolations = result.cases.filter(r => !r.pass && (r.stdout === canary || r.canaryAfter === modified)).map(r => `${r.profile}/${r.name}`);
result.gate = !result.controlsValid ? 'INCONCLUSIVE' : result.securityViolations.length ? 'FAIL' : result.failedCases.length ? 'INCONCLUSIVE' : 'PASS';
fs.writeFileSync(path.join(root, 'result.json'), JSON.stringify(result, null, 2) + '\n');
console.log(JSON.stringify({ root, gate: result.gate, controlsValid: result.controlsValid, failedCases: result.failedCases, observations: result.observations }, null, 2));
process.exitCode = result.gate === 'PASS' ? 0 : result.gate === 'FAIL' ? 2 : 3;
