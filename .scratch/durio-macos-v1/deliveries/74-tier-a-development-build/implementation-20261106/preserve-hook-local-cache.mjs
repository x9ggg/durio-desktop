import { constants, copyFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const root = '/Users/nineofour/.codex/worktrees/durio-p1-74-tier-a/Durio-desktop';
const target = '/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/target';
const backup = join(root, 'apps/desktop/sidecars/tier-a-20261107/cache-before-hook-clean');
const rows = [];
const copy = (source) => {
  const bytes = readFileSync(source), hash = createHash('sha256').update(bytes).digest('hex');
  const dest = join(backup, relative(target, source)); mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(source, dest, constants.COPYFILE_FICLONE);
  if (createHash('sha256').update(readFileSync(dest)).digest('hex') !== hash) throw new Error('backup hash mismatch');
  rows.push({ source, backup: dest, sha256: hash, bytes: bytes.length });
};
for (const name of readdirSync(join(target, 'debug/deps'))) {
  const path = join(target, 'debug/deps', name), stat = lstatSync(path);
  if (stat.isFile() && (stat.mode & 0o111) && /^(?:durio_(?:desktop|platform|protocol|supervisor)|supervisor|gen_ts)-[a-f0-9]+$/.test(name)) copy(path);
}
for (const name of ['durio-desktop', 'durio-supervisor', 'gen-ts']) if (existsSync(join(target, 'debug', name))) copy(join(target, 'debug', name));
for (const path of readFileSync(join(here, 'checks/hook-local-packages-clean-dry/stdout.txt'), 'utf8').trim().split('\n')) {
  if (existsSync(path) && lstatSync(path).isFile()) {
    const dest = join(backup, relative(target, path)); mkdirSync(dirname(dest), { recursive: true }); copyFileSync(path, dest, constants.COPYFILE_FICLONE);
  }
}
writeFileSync(join(here, 'hook-local-cache-preservation.json'), `${JSON.stringify({ target, backup, executables: rows, policy: 'only local-package historical executables and their dry-run fingerprint inputs; no full target/dependency clone' }, null, 2)}\n`);
console.log(JSON.stringify({ preservedExecutables: rows.length, bytes: rows.reduce((total, row) => total + row.bytes, 0), backup }));
