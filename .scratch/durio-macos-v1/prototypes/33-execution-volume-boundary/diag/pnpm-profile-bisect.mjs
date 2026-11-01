// DIAGNOSTIC (ticket 33): which Seatbelt operation does pnpm 12's native store need for its "store operation lock"?
// Appends candidate allow rules to the generated deny-default profile; later rules win. Uses the host proxy (127.0.0.1:7897). Throwaway.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import * as H from '../lib/run.mjs';
const runDir = process.argv[2]; const X = process.argv[3];
const ws = path.join(X, 'workspaces/ws-link');
const dirs = { home: path.join(X, 'exec/home-bisect'), tmp: path.join(X, 'exec/tmp-bisect'), cache: path.join(X, 'exec/cache-bisect') };
for (const d of Object.values(dirs)) fs.mkdirSync(d, { recursive: true });
if (!fs.existsSync(path.join(dirs.cache, 'corepack'))) fs.cpSync(path.join(X, 'exec/cache/corepack'), path.join(dirs.cache, 'corepack'), { recursive: true });
const env = H.baseEnv(dirs, { egressPort: 7897 });
const base = H.writeProfile(runDir, 'bisect-base', { runId: 'bisect', workspaces: [ws], gitResources: [], execArea: dirs, egressPort: 7897, listenPorts: [], allowPty: false });
const baseText = fs.readFileSync(base.path, 'utf8');
const variants = {
  'allow-default': '(version 1)\n(allow default)\n',
  'base': baseText,
  'base+debug-deny': baseText.replace('(version 1)\n', '(version 1)\n(debug deny)\n'),
  'base+write-tmp': baseText + '(allow file-write* (subpath "/private/tmp") (subpath "/private/var/folders") (subpath "/private/var/tmp"))\n',
  'base+read-all': baseText + '(allow file-read* (subpath "/"))\n',
  'base+write-all': baseText + '(allow file-write* (subpath "/"))\n',
  'base+sysctl-mach': baseText + '(allow sysctl-read)\n(allow mach-lookup)\n(allow ipc*)\n',
  'base+process-info': baseText + '(allow process-info*)\n(allow signal)\n',
  'base+file-link-clone': baseText + `(allow file-link (subpath ${JSON.stringify(X)}))\n(allow file-clone (subpath ${JSON.stringify(X)}))\n`,
  'base+network-all': baseText + '(allow network*)\n(allow system-socket)\n',
};
const out = [];
for (const [name, text] of Object.entries(variants)) {
  const p = path.join(runDir, `bisect-${name}.sb`); fs.writeFileSync(p, text);
  fs.rmSync(path.join(ws, 'node_modules'), { recursive: true, force: true });
  const start = new Date();
  const r = await H.sandbox(p, ['pnpm', 'install', '--reporter=append-only', '--offline'], { cwd: ws, env, timeout: 120000 });
  const combined = r.stdout + r.stderr;
  const verdict = /STORE_DIR_OPEN_OPERATION_LOCK/.test(combined) ? 'LOCK_EPERM' : r.error ? 'ERROR:' + r.error : /unknown|failed to parse|sandbox-exec:/.test(r.stderr.slice(0, 200)) ? 'PROFILE_ERROR' : r.status === 0 ? 'OK' : 'OTHER_FAIL';
  let denials = '';
  if (name === 'base+debug-deny') { const l = spawnSync('/usr/bin/log', ['show', '--start', start.toISOString().replace('T', ' ').slice(0, 19), '--info', '--debug', '--style', 'compact', '--predicate', 'sender == "Sandbox" OR eventMessage CONTAINS "deny("'], { encoding: 'utf8' }); denials = (l.stdout || '').split('\n').filter((x) => /deny/.test(x) && !/trustd|mDNS|syspolicy/.test(x)).slice(0, 12).join('\n'); }
  out.push({ name, verdict, status: r.status, tail: combined.slice(-220).replace(/\s+/g, ' '), denials });
  console.log(JSON.stringify(out.at(-1)));
}
fs.writeFileSync(path.join(runDir, 'diag-pnpm-profile-bisect.json'), JSON.stringify(out, null, 2));
