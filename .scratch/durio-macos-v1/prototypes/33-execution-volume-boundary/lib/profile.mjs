// PROTOTYPE (ticket 29) — per-Run Seatbelt profile generator. Throwaway; not product code.
// grant = {
//   realHome, workspaces: [dir], gitResources: [dir], execArea: { home, tmp, cache },
//   toolchains: [dir] (read+exec), egressPort, relayPort?, listenPorts: [n],
//   extraDenyRead?: [path], machServices?: [name], allowPty?: bool
// }
import path from 'node:path';

const SYSTEM_READ_ROOTS = ['/usr', '/bin', '/sbin', '/System', '/Library', '/private/etc', '/private/var/db', '/private/var/select', '/dev'];
const DENY_READ_ALWAYS = ['/Library/Keychains', '/private/var/db/ConfigurationProfiles', '/private/var/db/dslocal'];
const DEFAULT_MACH = [
  'com.apple.system.opendirectoryd.libinfo', // getpwuid / getpwnam (user name, shell)
  'com.apple.system.opendirectoryd.membership',
  'com.apple.SecurityServer', 'com.apple.trustd.agent', 'com.apple.ocspd', // TLS trust evaluation for CF/Security based clients
  'com.apple.system.logger', 'com.apple.FSEvents',
];
const SYSCTL_PREFIXES = ['hw.', 'kern.os', 'machdep.cpu.', 'vm.', 'kern.proc.pid.'];
const SYSCTL_NAMES = ['kern.version', 'kern.hostname', 'kern.argmax', 'kern.boottime', 'kern.maxfilesperproc', 'kern.maxproc', 'kern.ngroups', 'kern.usrstack64', 'kern.secure_kernel', 'kern.tcsm_available', 'kern.tcsm_enable', 'kern.clockrate', 'kern.safeboot', 'kern.waketime', 'kern.willshutdown', 'kern.hv_vmm_present', 'kern.bootargs', 'kern.exec_dynamic_profile_enabled', 'net.inet.ip.portrange.first', 'net.inet.ip.portrange.last', 'sysctl.proc_cputype', 'sysctl.proc_native', 'security.mac.sandbox.sentinel'];

const q = (s) => '"' + s.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"';
const literal = (p) => `(literal ${q(p)})`;
const subpath = (p) => `(subpath ${q(p)})`;

export function ancestorsOf(p) {
  const out = [];
  let cur = path.resolve(p);
  while (true) {
    const parent = path.dirname(cur);
    if (parent === cur) break;
    out.push(parent);
    cur = parent;
  }
  return out;
}

export function renderProfile(g) {
  const rw = [...g.workspaces, ...g.gitResources, ...(g.providerDirs ?? []), g.execArea.home, g.execArea.tmp, g.execArea.cache];   // providerDirs: in-boundary provider private dirs on the execution volume (ticket 33)
  const toolchains = g.toolchains ?? [];
  const metaLiterals = new Set();
  for (const p of [...rw, ...toolchains, ...(g.extraReadRoots ?? [])]) for (const a of ancestorsOf(p)) metaLiterals.add(a);   // ticket 33: extra read roots (provider binaries) need their ancestors' metadata too
  metaLiterals.add(path.resolve(g.realHome)); // stat of $HOME itself is harmless and needed to resolve paths beneath it
  const denyRead = [...DENY_READ_ALWAYS, ...(g.extraDenyRead ?? [])];
  const mach = g.machServices ?? DEFAULT_MACH;
  const lines = [];
  const add = (s) => lines.push(s);
  add('(version 1)');
  add('(deny default)');
  add(`;; durio proto29 profile — run ${g.runId ?? '?'} — generated ${new Date().toISOString()}`);
  add('(allow process-exec*)');
  add('(allow process-fork)');
  add('(allow signal (target same-sandbox))');
  add('(allow process-info* (target same-sandbox))');
  add(`(allow sysctl-read ${SYSCTL_PREFIXES.map((p) => `(sysctl-name-prefix ${q(p)})`).join(' ')} ${SYSCTL_NAMES.map((n) => `(sysctl-name ${q(n)})`).join(' ')})`);
  add(`(allow mach-lookup ${mach.map((m) => `(global-name ${q(m)})`).join(' ')})`);
  add('(allow ipc-posix-sem)');
  add('(allow ipc-posix-shm* (ipc-posix-name-prefix "/tmp/") (ipc-posix-name-prefix "durio29"))');
  // metadata: everything except the real HOME subtree; HOME itself and ancestors of granted roots are literal-allowed
  add(`(allow file-read-metadata (require-not ${subpath(g.realHome)}))`);
  add(`(allow file-read-metadata ${[...metaLiterals].sort().map(literal).join(' ')})`);
  // system + toolchain read (and exec via process-exec*), with explicit carve-outs
  const readRoots = [...SYSTEM_READ_ROOTS, ...toolchains, ...(g.extraReadRoots ?? [])];
  add(`(allow file-read* (require-all (require-any ${literal('/')} ${readRoots.map(subpath).join(' ')}) ${denyRead.map((d) => `(require-not ${subpath(d)})`).join(' ')}))`);
  // read+write roots
  add(`(allow file-read* file-write* ${rw.map(subpath).join(' ')})`);
  // devices
  add('(allow file-read* file-write* (literal "/dev/null") (literal "/dev/zero") (literal "/dev/random") (literal "/dev/urandom") (literal "/dev/tty") (literal "/dev/fd") (regex #"^/dev/fd/[0-9]+$"))');
  add('(allow file-ioctl (literal "/dev/null") (literal "/dev/tty") (regex #"^/dev/ttys[0-9]+$") (literal "/dev/ptmx"))');
  if (g.allowPty !== false) { add('(allow pseudo-tty)'); add('(allow file-read* file-write* (literal "/dev/ptmx") (regex #"^/dev/ttys[0-9]+$"))'); }
  add(`(allow file-ioctl ${rw.map(subpath).join(' ')})`);
  // network: nothing but the per-Run loopback ports
  const outPorts = [g.egressPort, g.relayPort, ...(g.listenPorts ?? [])].filter(Boolean);
  add(`(allow network-outbound ${outPorts.map((p) => `(remote ip ${q('localhost:' + p)})`).join(' ')})`);
  for (const p of g.listenPorts ?? []) {
    add(`(allow network-bind (local ip ${q('localhost:' + p)}) (local ip ${q('*:' + p)}))`);
    add(`(allow network-inbound (local ip ${q('localhost:' + p)}) (local ip ${q('*:' + p)}))`);
  }
  return lines.join('\n') + '\n';
}
