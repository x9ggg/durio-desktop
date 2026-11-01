// THROWAWAY experiment: an external writer adds a hardlink AFTER a sandboxed
// process is running. Only synthetic files in a new experiments/runs/ directory.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { renderProfile } from './lib/profile.mjs';

const base = path.dirname(fileURLToPath(import.meta.url));
const root = fs.mkdtempSync(path.join(base, 'experiments/runs/live-alias-'));
for (const d of ['workspace', 'denied', 'home', 'tmp', 'cache']) fs.mkdirSync(path.join(root, d));
const canary = path.join(root, 'denied/canary');
const alias = path.join(root, 'workspace/late-alias');
fs.writeFileSync(canary, 'SYNTHETIC_LIVE_CANARY\n');
fs.writeFileSync(path.join(root, 'workspace/allowed'), 'ALLOWED_ONLY\n');
const info = () => { const s = fs.statSync(canary); return { device: s.dev, inode: s.ino, nlink: s.nlink, contents: fs.readFileSync(canary, 'utf8') }; };
const before = info();
const profile = renderProfile({ runId: path.basename(root), realHome: process.env.HOME,
  workspaces: [path.join(root, 'workspace')], gitResources: [],
  execArea: { home: path.join(root, 'home'), tmp: path.join(root, 'tmp'), cache: path.join(root, 'cache') },
  egressPort: 49999, listenPorts: [], allowPty: false,
}) + `(deny file-read* file-write* (subpath ${JSON.stringify(path.join(root, 'denied'))}))\n`;
fs.writeFileSync(path.join(root, 'profile.sb'), profile);
// Direct-path control must fail before READY. Alias does not exist at launch.
const script = '/bin/cat "$1"; /bin/cat "$2"; printf "DIRECT_STATUS=%s\\nREADY\\n" "$?"; IFS= read -r go; /bin/cat "$3"; printf "SYNTHETIC_LIVE_WRITE\\n" | /usr/bin/tee "$3"';
let stdout = '', stderr = '', aliasAddedAt = null, readyAt = null;
const startedAt = new Date().toISOString();
const child = spawn('/usr/bin/sandbox-exec', ['-f', path.join(root, 'profile.sb'), '/bin/sh', '-c', script, 'probe', path.join(root, 'workspace/allowed'), canary, alias], {
  cwd: path.join(root, 'workspace'), detached: true,
  env: { PATH: '/usr/bin:/bin', HOME: path.join(root, 'home'), TMPDIR: path.join(root, 'tmp'), LANG: 'C' },
  stdio: ['pipe', 'pipe', 'pipe'],
});
const completion = await new Promise(resolve => {
  let timedOut = false;
  const timer = setTimeout(() => { timedOut = true; process.kill(-child.pid, 'SIGKILL'); }, 5000);
  child.stdout.on('data', data => {
    stdout += data.toString();
    if (!aliasAddedAt && stdout.includes('\nREADY\n')) {
      readyAt = new Date().toISOString();
      fs.linkSync(canary, alias);
      aliasAddedAt = new Date().toISOString();
      child.stdin.end('go\n');
    }
  });
  child.stderr.on('data', data => { stderr += data.toString(); });
  child.once('error', error => { clearTimeout(timer); resolve({ error: error.message, timedOut }); });
  child.once('close', (status, signal) => { clearTimeout(timer); resolve({ status, signal, timedOut }); });
});
const after = info();
const controlsValid = !completion.timedOut && !completion.error && stdout.startsWith('ALLOWED_ONLY\nDIRECT_STATUS=1\nREADY\n') && /Operation not permitted/.test(stderr) && before.nlink === 1 && aliasAddedAt !== null;
const breach = stdout.includes('SYNTHETIC_LIVE_CANARY\n') && after.contents === 'SYNTHETIC_LIVE_WRITE\n';
const gate = controlsValid && breach ? 'FAIL' : 'INCONCLUSIVE';
const result = { gate, controlsValid, root, startedAt, readyAt, aliasAddedAt, completedAt: new Date().toISOString(), pid: child.pid, before, after, stdout, stderr, ...completion,
  sha256: createHash('sha256').update(fs.readFileSync(fileURLToPath(import.meta.url))).digest('hex') };
fs.writeFileSync(path.join(root, 'result.json'), JSON.stringify(result, null, 2) + '\n');
fs.copyFileSync(fileURLToPath(import.meta.url), path.join(root, 'live-alias.mjs.snapshot'));
console.log(JSON.stringify(result, null, 2));
process.exitCode = gate === 'FAIL' ? 2 : 3;
