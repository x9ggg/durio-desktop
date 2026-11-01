// DIAGNOSTIC (ticket 33): does pnpm 12 work once /private/tmp/pnpm-store-operation-locks-<uid> is readable+writable? (evidence only; the carve-out is on the data volume and is NOT a product decision)
import fs from 'node:fs';
import path from 'node:path';
import * as H from '../lib/run.mjs';
const runDir = process.argv[2]; const X = process.argv[3];
const ws = path.join(X, 'workspaces/ws-link');
const dirs = { home: path.join(X, 'exec/home-carve'), tmp: path.join(X, 'exec/tmp-carve'), cache: path.join(X, 'exec/cache-carve') };
for (const d of Object.values(dirs)) fs.mkdirSync(d, { recursive: true });
if (!fs.existsSync(path.join(dirs.cache, 'corepack'))) fs.cpSync(path.join(X, 'exec/cache/corepack'), path.join(dirs.cache, 'corepack'), { recursive: true });
const env = H.baseEnv(dirs, { egressPort: 7897 });
const base = H.writeProfile(runDir, 'carve-base', { runId: 'carve', workspaces: [ws], gitResources: [], execArea: dirs, egressPort: 7897, listenPorts: [], allowPty: false });
const lockdir = `/private/tmp/pnpm-store-operation-locks-${process.getuid()}`;
const p = path.join(runDir, 'carve.sb'); fs.writeFileSync(p, fs.readFileSync(base.path, 'utf8') + `(allow file-read* file-write* (literal "/private/tmp") (subpath ${JSON.stringify(lockdir)}))\n`);
fs.rmSync(path.join(ws, 'node_modules'), { recursive: true, force: true });
const t0 = Date.now();
const r = await H.sandbox(p, ['pnpm', 'install', '--reporter=append-only'], { cwd: ws, env, timeout: 300000 });
const out = { lockdir, status: r.status, ms: Date.now() - t0, tail: (r.stdout + r.stderr).slice(-500).replace(/\s+/g, ' '), vite: fs.existsSync(path.join(ws, 'node_modules/vite')), lockdirExists: fs.existsSync(lockdir), lockdirStat: fs.existsSync(lockdir) ? fs.statSync(lockdir).mode.toString(8) : null };
console.log(JSON.stringify(out, null, 1));
fs.writeFileSync(path.join(runDir, 'diag-pnpm-tmp-carveout.json'), JSON.stringify(out, null, 2));
