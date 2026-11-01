// DIAGNOSTIC (ticket 33): which variable makes pnpm 12 fail with ERR_PNPM_STORE_DIR_OPEN_OPERATION_LOCK inside the boundary?
// Uses the host's system HTTP proxy (127.0.0.1:7897) as the egress for this diagnostic only. Throwaway.
import fs from 'node:fs';
import path from 'node:path';
import * as H from '../lib/run.mjs';
const runDir = process.argv[2]; const X = process.argv[3];
const ws = path.join(X, 'workspaces/ws-link');
const results = [];
for (const [name, importMethod, xdg] of [['copy,noXDG', 'copy', false], ['clone-or-copy(default),noXDG', null, false], ['copy,XDG', 'copy', true], ['clone-or-copy(default),XDG', null, true]]) {
  const home = path.join(X, 'exec', 'home-' + name.replace(/[^a-z]/gi, '')); const tmp = path.join(X, 'exec', 'tmp-' + name.replace(/[^a-z]/gi, '')); const cache = path.join(X, 'exec', 'cache-' + name.replace(/[^a-z]/gi, ''));
  for (const d of [home, tmp, cache]) fs.mkdirSync(d, { recursive: true });
  fs.cpSync(path.join(X, 'exec/cache/corepack'), path.join(cache, 'corepack'), { recursive: true });
  fs.rmSync(path.join(ws, 'node_modules'), { recursive: true, force: true });
  const dirs = { home, tmp, cache };
  const env = H.baseEnv(dirs, { egressPort: 7897 });
  if (!xdg) { delete env.XDG_CACHE_HOME; delete env.XDG_CONFIG_HOME; delete env.XDG_DATA_HOME; }
  if (importMethod) env.npm_config_package_import_method = importMethod;
  const profile = H.writeProfile(runDir, 'diag-' + name.replace(/[^a-z]/gi, ''), { runId: 'diag', workspaces: [ws], gitResources: [], execArea: dirs, egressPort: 7897, listenPorts: [], allowPty: false });
  const t0 = Date.now();
  const r = await H.sandbox(profile.path, ['pnpm', 'install', '--reporter=append-only'], { cwd: ws, env, timeout: 240000 });
  results.push({ name, status: r.status, ms: Date.now() - t0, tail: (r.stdout + r.stderr).slice(-400), nodeModules: fs.existsSync(path.join(ws, 'node_modules/vite')) });
  console.log(JSON.stringify(results.at(-1), null, 1));
}
fs.writeFileSync(path.join(runDir, 'diag-pnpm-import.json'), JSON.stringify(results, null, 2));
