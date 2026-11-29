import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { execFile, execFileSync } from 'node:child_process';
import { promisify } from 'node:util';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

// A real pre-commit may export routing variables; the fixture repository owns its own lock.
for (const name of Object.keys(process.env)) if (name.startsWith('GIT_')) delete process.env[name];

const heavy = path.join(path.dirname(fileURLToPath(import.meta.url)), 'heavy.sh');
const run = promisify(execFile);

async function repository(t) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-heavy-'));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  execFileSync('git', ['init', '-q'], { cwd: root });
  return root;
}

test('heavy commands in one repository run one at a time', async (t) => {
  const cwd = await repository(t);
  const hold = 'console.log(Date.now()); setTimeout(() => console.log(Date.now()), 400)';
  const spans = (await Promise.all([1, 2].map(() => run(heavy, [process.execPath, '-e', hold], { cwd })))).map(
    ({ stdout }) => stdout.trim().split('\n').map(Number),
  );
  const [first, second] = spans.sort((a, b) => a[0] - b[0]);
  assert.ok(second[0] >= first[1], `second started at ${second[0]} before the first ended at ${first[1]}`);
});

test('a heavy command builds in its own tree without incremental state', async (t) => {
  const cwd = await repository(t);
  const show = 'console.log(JSON.stringify([process.env.CARGO_TARGET_DIR ?? null, process.env.CARGO_INCREMENTAL]))';
  const { stdout } = await run(heavy, [process.execPath, '-e', show], {
    cwd,
    env: { ...process.env, CARGO_TARGET_DIR: '/shared/target', CARGO_INCREMENTAL: '1' },
  });
  assert.deepEqual(JSON.parse(stdout), [null, '0']);
});

test('nested heavy commands in the same repository re-enter without deadlocking while distinct repositories keep separate locks', async (t) => {
  const repoA = await repository(t);
  const repoB = await repository(t);
  const show =
    'console.log(JSON.stringify([process.env.CARGO_TARGET_DIR ?? null, process.env.CARGO_INCREMENTAL, process.env.DURIO_HEAVY_LOCK]))';
  const { stdout } = await run(heavy, [heavy, process.execPath, '-e', show], {
    cwd: repoA,
    timeout: 5000,
    env: { ...process.env, CARGO_TARGET_DIR: '/shared/target', CARGO_INCREMENTAL: '1' },
  });
  const [targetDir, incremental, lockPath] = JSON.parse(stdout);
  assert.equal(targetDir, null);
  assert.equal(incremental, '0');
  assert.equal(lockPath, path.join(await fs.realpath(repoA), '.git', 'durio-heavy.lock'));

  const hold = 'console.log(Date.now()); setTimeout(() => console.log(Date.now()), 300)';
  const spans = (
    await Promise.all(
      [1, 2].map(() =>
        run(heavy, [process.execPath, '-e', hold], {
          cwd: repoB,
          env: { ...process.env, DURIO_HEAVY_LOCK: lockPath },
        }),
      ),
    )
  ).map(({ stdout: out }) => out.trim().split('\n').map(Number));
  const [first, second] = spans.sort((a, b) => a[0] - b[0]);
  assert.ok(second[0] >= first[1], `repoB lock was bypassed by repoA lock env: ${JSON.stringify(spans)}`);
});
