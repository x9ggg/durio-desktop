import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { GIT_MAX_BUFFER, checkDocuments, gitFiles } from './documents.mjs';
import { installHook, preCommit } from './pre-commit.mjs';

// Each test file runs in its own Node worker. A real pre-commit may export routing variables;
// temporary Git fixtures must never inherit the caller's repository or index.
for (const name of Object.keys(process.env)) if (name.startsWith('GIT_')) delete process.env[name];

async function fixture(t) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-doc-check-'));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  git('init', '-q');
  async function write(name, contents) {
    await fs.mkdir(path.dirname(path.join(root, name)), { recursive: true });
    await fs.writeFile(path.join(root, name), contents);
  }
  return { root, git, write };
}

test('maintained Markdown is checked even when the legacy ignore file excludes it', async (t) => {
  const { root, write } = await fixture(t);
  await write('.prettierignore', '*.md\ndocs/\n.scratch/\n');
  await write('docs/current.md', '# Heading\n-   bad spacing\n');
  await write('.scratch/topic/issues/48-example.md', '# Ticket\n-   bad spacing\n');
  await write('.scratch/topic/deliveries/old/README.md', 'unchanged  raw bytes\n');
  const result = await checkDocuments({ root });
  assert.equal(result.status, 'FAIL');
  assert.deepEqual(result.checked, ['.scratch/topic/issues/48-example.md', 'docs/current.md']);
  assert.deepEqual(result.failed, result.checked);
  await checkDocuments({ root, write: true });
  assert.equal((await checkDocuments({ root })).status, 'PASS');
  assert.equal(
    await fs.readFile(path.join(root, '.scratch/topic/deliveries/old/README.md'), 'utf8'),
    'unchanged  raw bytes\n',
  );
  await assert.rejects(
    checkDocuments({ root, files: ['.scratch/topic/deliveries/old/README.md'] }),
    /no maintained Markdown/,
  );
});

test('a formatted working copy cannot hide malformed staged Markdown', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('README.md', '# Heading\n-   bad spacing\n');
  git('add', 'README.md');
  await checkDocuments({ root, files: ['README.md'], write: true });
  const indexBefore = git('write-tree');
  assert.equal(
    (
      await preCommit({
        root,
        runCheck: () => {
          throw new Error('docs-only commit must not run product tests');
        },
      })
    ).status,
    'FAIL',
  );
  assert.equal(git('write-tree'), indexBefore, 'the check never rewrites the index');
  git('add', 'README.md');
  assert.equal(
    (
      await preCommit({
        root,
        runCheck: () => {
          throw new Error('unexpected full check');
        },
      })
    ).status,
    'PASS',
  );
});

test('product changes run the existing check and partial staging cannot mask failures', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('app.mjs', 'export const value = 1;\n');
  git('add', 'app.mjs');
  let called = 0;
  assert.equal(
    (
      await preCommit({
        root,
        runCheck: () => {
          called++;
          return 2;
        },
      })
    ).status,
    'FAIL',
  );
  assert.equal(called, 1);
  await write('app.mjs', 'export const value = 2;\n');
  const result = await preCommit({
    root,
    runCheck: () => {
      throw new Error('must reject partial staging first');
    },
  });
  assert.equal(result.status, 'FAIL');
  assert.deepEqual(result.unstaged, ['app.mjs']);
});

test('no selected documents is an explicit skip, not a zero-file pass', async (t) => {
  const { root } = await fixture(t);
  assert.equal((await checkDocuments({ root })).status, 'SKIP');
  await assert.rejects(checkDocuments({ root, files: [] }), /no maintained Markdown/);
});

test('hook installation preserves existing hook ownership', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('.githooks/pre-commit', '#!/bin/sh\nexit 0\n');
  git('config', '--local', 'core.hooksPath', 'custom-hooks');
  await assert.rejects(installHook(root), /existing core.hooksPath retained/);
  assert.equal(git('config', '--get', 'core.hooksPath'), 'custom-hooks');
  git('config', '--local', '--unset', 'core.hooksPath');
  await write('.git/hooks/pre-commit', '#!/bin/sh\nexit 0\n');
  await assert.rejects(installHook(root), /existing hooks retained/);
  await fs.unlink(path.join(root, '.git/hooks/pre-commit'));
  assert.equal((await installHook(root)).status, 'installed');
  assert.equal(git('config', '--get', 'core.hooksPath'), '.githooks');
});

test('path aliases cannot format original archives or follow a document symlink', async (t) => {
  const { root, write } = await fixture(t);
  await write('.scratch/topic/deliveries/old/README.md', 'original  bytes\n');
  await write('docs/current.md', '# Current\n');
  await assert.rejects(
    checkDocuments({ root, files: ['docs/../.scratch/topic/deliveries/old/README.md'], write: true }),
    /no maintained Markdown/,
  );
  await fs.symlink('../.scratch/topic/deliveries/old/README.md', path.join(root, 'docs/linked.md'));
  await assert.rejects(checkDocuments({ root, files: ['docs/linked.md'], write: true }), /symlink/);
  assert.equal(
    await fs.readFile(path.join(root, '.scratch/topic/deliveries/old/README.md'), 'utf8'),
    'original  bytes\n',
  );
});

test('unstaged formatting configuration cannot mask a malformed staged document', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('.prettierrc.json', '{"proseWrap":"always","printWidth":20}\n');
  await write('README.md', 'This is a deliberately long paragraph that should wrap under the staged configuration.\n');
  git('add', '.prettierrc.json', 'README.md');
  const index = git('write-tree');
  await write('.prettierrc.json', '{"proseWrap":"preserve","printWidth":20}\n');
  await assert.rejects(preCommit({ root }), /format.*config|config.*format/i);
  assert.equal(git('write-tree'), index);
  git('rm', '--cached', '-f', '.prettierrc.json');
  await assert.rejects(preCommit({ root }), /format.*config|config.*format/i);
});

test('executable formatting configuration cannot import unstaged code for a document commit', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('prettier.config.mjs', "export {default} from './format-options.mjs';\n");
  await write('format-options.mjs', "export default {proseWrap:'always',printWidth:20};\n");
  await write('README.md', 'This is a deliberately long paragraph that should wrap under the staged configuration.\n');
  git('add', 'prettier.config.mjs', 'format-options.mjs', 'README.md');
  const index = git('write-tree');
  await write('format-options.mjs', "export default {proseWrap:'preserve',printWidth:20};\n");
  await assert.rejects(checkDocuments({ root, staged: true }), /self-contained JSON formatting/);
  assert.equal(git('write-tree'), index);
});

test('a JSON configuration cannot transitively load plugins for staged Markdown', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('.prettierrc.json', '{"plugins":["./untracked-plugin.mjs"]}\n');
  await write('README.md', '# Ready\n');
  await write('untracked-plugin.mjs', "throw new Error('PLUGIN_MUST_NOT_RUN');\n");
  git('add', '.prettierrc.json', 'README.md');
  await assert.rejects(checkDocuments({ root, staged: true }), /self-contained JSON formatting/);
});

test('a staged file over the size limit is refused by name before the product check', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('evidence/worker', 'x'.repeat(1025));
  await write('evidence/at-limit', 'x'.repeat(1024));
  git('add', '.');
  const result = await preCommit({
    root,
    maxBytes: 1024,
    runCheck: () => {
      throw new Error('an oversized commit must not reach the product check');
    },
  });
  assert.equal(result.status, 'FAIL');
  assert.deepEqual(result.oversized, [{ file: 'evidence/worker', bytes: 1025 }]);
});

test('default product pre-commit runs pnpm check through heavy.sh and works inside an outer heavy lock', async (t) => {
  const { root, git, write } = await fixture(t);
  await write('app.mjs', 'export const ok = true;\n');
  git('add', 'app.mjs');
  const binDir = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-fake-pnpm-'));
  const reportFile = path.join(binDir, 'report.json');
  t.after(() => fs.rm(binDir, { recursive: true, force: true }));
  const fakePnpm = path.join(binDir, 'pnpm');
  await fs.writeFile(
    fakePnpm,
    `#!/bin/sh
printf '%s' "{\\"args\\":\\"$*\\",\\"incremental\\":\\"\${CARGO_INCREMENTAL:-}\\",\\"target\\":\\"\${CARGO_TARGET_DIR:-}\\",\\"lock\\":\\"\${DURIO_HEAVY_LOCK:-}\\"}" > "${reportFile}"
exit 0
`,
    { mode: 0o755 },
  );
  const previousPath = process.env.PATH ?? '';
  const previousTarget = process.env.CARGO_TARGET_DIR;
  const previousLock = process.env.DURIO_HEAVY_LOCK;
  const expectedLock = path.join(await fs.realpath(root), '.git', 'durio-heavy.lock');
  try {
    process.env.PATH = `${binDir}:${previousPath}`;
    process.env.CARGO_TARGET_DIR = '/shared/target';
    delete process.env.DURIO_HEAVY_LOCK;
    const result = await preCommit({ root });
    assert.equal(result.status, 'PASS');
    const recorded = JSON.parse(await fs.readFile(reportFile, 'utf8'));
    assert.equal(recorded.args, 'check');
    assert.equal(recorded.incremental, '0');
    assert.equal(recorded.target, '');
    assert.equal(recorded.lock, expectedLock);

    // Re-entering pre-commit when the caller already holds this repository's heavy.sh lock must not deadlock.
    const heavy = path.join(path.dirname(fileURLToPath(import.meta.url)), 'heavy.sh');
    const preCommitScript = path.join(path.dirname(fileURLToPath(import.meta.url)), 'pre-commit.mjs');
    const nested = execFileSync(heavy, [process.execPath, preCommitScript], {
      cwd: root,
      encoding: 'utf8',
      timeout: 5000,
    });
    assert.equal(JSON.parse(nested).status, 'PASS');
  } finally {
    process.env.PATH = previousPath;
    if (previousTarget === undefined) delete process.env.CARGO_TARGET_DIR;
    else process.env.CARGO_TARGET_DIR = previousTarget;
    if (previousLock === undefined) delete process.env.DURIO_HEAVY_LOCK;
    else process.env.DURIO_HEAVY_LOCK = previousLock;
  }
});

test('gitFiles handles git output larger than Node default 1 MiB maxBuffer without ENOBUFS', async (t) => {
  assert.equal(GIT_MAX_BUFFER, 64 * 1024 * 1024);
  const { root, git, write } = await fixture(t);
  const entry = 'a'.repeat(120);
  const count = 12_000; // ~1.45 MiB > Node's default 1 MiB maxBuffer
  await write('paths.bin', `${entry}\0`.repeat(count));
  git('add', 'paths.bin');
  const entries = gitFiles(root, ['show', ':paths.bin']);
  assert.equal(entries.length, count);
  assert.equal(entries[0], entry);
  assert.equal(entries.at(-1), entry);
});
