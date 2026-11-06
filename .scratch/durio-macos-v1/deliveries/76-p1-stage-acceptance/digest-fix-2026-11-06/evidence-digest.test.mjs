import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('../plan/evidence-digest.sh', import.meta.url));
const digest = (value) => createHash('sha256').update(value).digest('hex');

async function fixture(t) {
  const root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'durio-76-digest-')));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  const evidence = path.join(root, 'evidence tree');
  const records = path.join(root, 'records');
  await fs.mkdir(evidence);
  await fs.mkdir(records);
  const run = (out, { evidenceDir = evidence, ...options } = {}) =>
    spawnSync('/bin/bash', [script, evidenceDir, out], {
      cwd: root,
      encoding: 'utf8',
      input: 'unrelated stdin must not be hashed',
      ...options,
    });
  return { root, evidence, records, run };
}

async function commandShim(root, name, body) {
  const bin = path.join(root, 'bin');
  await fs.mkdir(bin, { recursive: true });
  await fs.writeFile(path.join(bin, name), `#!/bin/bash\nset -eu\n${body}\n`, { mode: 0o755 });
  return { ...process.env, PATH: `${bin}:${process.env.PATH}` };
}

async function manifest(out, evidence) {
  const [root, generated, ...entries] = (await fs.readFile(out, 'utf8')).trimEnd().split('\n');
  assert.equal(root, `# root: ${await fs.realpath(evidence)}`);
  assert.match(generated, /^# generated_at: \d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
  return entries;
}

test('an external receipt keeps evidence files with matching basenames', async (t) => {
  const { evidence, records, run } = await fixture(t);
  await fs.writeFile(path.join(evidence, 'receipt.sha256'), 'abc');
  await fs.writeFile(path.join(evidence, 'run.txt'), 'run');
  const out = path.join(records, 'receipt.sha256');
  const result = run(out);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(
    await manifest(out, evidence),
    [`${digest('abc')}  ./receipt.sha256`, `${digest('run')}  ./run.txt`],
    'EXTERNAL_SAME_BASENAME_MUST_BE_HASHED',
  );
});

test('an in-tree receipt preserves an existing partial-named evidence file', async (t) => {
  const { evidence, run } = await fixture(t);
  const partial = path.join(evidence, 'receipt.sha256.partial');
  await fs.writeFile(partial, 'original evidence');
  const out = path.join(evidence, 'receipt.sha256');
  const result = run(out);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(
    await fs.readFile(partial, 'utf8').catch(() => null),
    'original evidence',
    'PARTIAL_NAMED_EVIDENCE_MUST_SURVIVE',
  );
  assert.deepEqual(await manifest(out, evidence), [`${digest('original evidence')}  ./receipt.sha256.partial`]);
});

test('a nested receipt excludes only its staging file and keeps sorted same-named inputs', async (t) => {
  const { evidence, run } = await fixture(t);
  await fs.mkdir(path.join(evidence, 'records'));
  await fs.mkdir(path.join(evidence, 'copies'));
  const files = {
    '[receipt]*?.sha256': 'root receipt',
    'a file.txt': 'space name',
    'copies/[receipt]*?.sha256': 'copy receipt',
    'records/[receipt]*?.sha256.partial': 'existing partial',
    'z-中文.txt': 'unicode name',
  };
  for (const [file, contents] of Object.entries(files)) await fs.writeFile(path.join(evidence, file), contents);
  const out = path.join(evidence, 'records', '[receipt]*?.sha256');
  const result = run(out);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(
    await manifest(out, evidence),
    Object.entries(files).map(([file, contents]) => `${digest(contents)}  ./${file}`),
    'NESTED_RECEIPT_MUST_EXCLUDE_ONLY_ITSELF',
  );
  for (const [file, contents] of Object.entries(files))
    assert.equal(await fs.readFile(path.join(evidence, file), 'utf8'), contents);
  assert.deepEqual((await fs.readdir(path.dirname(out))).sort(), ['[receipt]*?.sha256', '[receipt]*?.sha256.partial']);
});

test('relative paths and an output directory alias exclude the actual in-tree staging file', async (t) => {
  const { root, evidence, run } = await fixture(t);
  const nested = path.join(evidence, 'records');
  await fs.mkdir(nested);
  await fs.symlink(nested, path.join(root, 'records alias'), 'dir');
  await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
  const result = run(path.join('records alias', 'receipt.sha256'), { evidenceDir: 'evidence tree' });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(await manifest(path.join(nested, 'receipt.sha256'), evidence), [`${digest('abc')}  ./run.txt`]);
});

test('empty evidence produces headers without a stdin digest', async (t) => {
  const { evidence, records, run } = await fixture(t);
  for (const directory of [records, evidence]) {
    const out = path.join(directory, 'receipt.sha256');
    const result = run(out);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(await manifest(out, evidence), [], 'EMPTY_TREE_MUST_NOT_HASH_STDIN');
  }
  assert.deepEqual(await fs.readdir(records), ['receipt.sha256']);
  assert.deepEqual(await fs.readdir(evidence), ['receipt.sha256']);
});

test('existing output files and directories are refused without changing them', async (t) => {
  const { evidence, records, run } = await fixture(t);
  await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
  const existing = path.join(records, 'receipt.sha256');
  await fs.writeFile(existing, 'valid existing receipt');
  assert.equal(run(existing).status, 2);
  assert.equal(await fs.readFile(existing, 'utf8'), 'valid existing receipt');
  const directory = path.join(records, 'existing-directory');
  await fs.mkdir(directory);
  assert.equal(run(directory).status, 2);
  assert.deepEqual(await fs.readdir(directory), []);
  assert.deepEqual((await fs.readdir(records)).sort(), ['existing-directory', 'receipt.sha256']);
});

test('a hash failure after one valid entry leaves no receipt or staging debris', async (t) => {
  const { root, evidence, records, run } = await fixture(t);
  await fs.writeFile(path.join(evidence, 'a.txt'), 'first file');
  await fs.writeFile(path.join(evidence, 'b.txt'), 'second file');
  const env = await commandShim(
    root,
    'shasum',
    'if [ "$3" = "./b.txt" ]; then echo SYNTHETIC_HASH_FAILURE >&2; exit 17; fi\nexec /usr/bin/shasum "$@"',
  );
  const result = run(path.join(records, 'receipt.sha256'), { env });
  assert.notEqual(result.status, 0, 'HASH_FAILURE_MUST_ABORT');
  assert.match(result.stderr, /SYNTHETIC_HASH_FAILURE/);
  assert.deepEqual(await fs.readdir(records), [], 'FAILED_HASH_MUST_NOT_LEAVE_A_RECEIPT');
  assert.equal(await fs.readFile(path.join(evidence, 'a.txt'), 'utf8'), 'first file');
  assert.equal(await fs.readFile(path.join(evidence, 'b.txt'), 'utf8'), 'second file');
});

for (const command of ['find', 'sort']) {
  test(`a ${command} failure cannot publish a complete-looking receipt`, async (t) => {
    const { root, evidence, records, run } = await fixture(t);
    await fs.writeFile(path.join(evidence, 'a.txt'), 'first file');
    await fs.writeFile(path.join(evidence, 'b.txt'), 'second file');
    const env = await commandShim(
      root,
      command,
      `printf './a.txt\\0'\necho SYNTHETIC_${command.toUpperCase()}_FAILURE >&2\nexit 23`,
    );
    const result = run(path.join(records, 'receipt.sha256'), { env });
    assert.notEqual(result.status, 0, 'UPSTREAM_FAILURE_MUST_ABORT');
    assert.match(result.stderr, new RegExp(`SYNTHETIC_${command.toUpperCase()}_FAILURE`));
    assert.deepEqual(await fs.readdir(records), [], 'UPSTREAM_FAILURE_MUST_NOT_LEAVE_A_RECEIPT');
  });
}

test('an existing dangling output symlink is refused and preserved', async (t) => {
  const { evidence, records, run } = await fixture(t);
  await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
  const out = path.join(records, 'receipt.sha256');
  await fs.symlink('missing-target', out);
  const result = run(out);
  assert.equal(result.status, 2, 'DANGLING_OUTPUT_MUST_NOT_BE_REPLACED');
  assert.equal(await fs.readlink(out), 'missing-target');
  assert.deepEqual(await fs.readdir(records), ['receipt.sha256']);
});

test('an output file created during hashing is preserved instead of overwritten', async (t) => {
  const { root, evidence, records, run } = await fixture(t);
  await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
  const out = path.join(records, 'receipt.sha256');
  const env = await commandShim(
    root,
    'shasum',
    'printf "%s" "valid existing receipt" > "$DIGEST_TEST_OUTPUT"\nexec /usr/bin/shasum "$@"',
  );
  const result = run(out, { env: { ...env, DIGEST_TEST_OUTPUT: out } });
  assert.notEqual(result.status, 0, 'LATE_OUTPUT_MUST_NOT_BE_OVERWRITTEN');
  assert.equal(await fs.readFile(out, 'utf8'), 'valid existing receipt');
  assert.deepEqual(await fs.readdir(records), ['receipt.sha256']);
});

test('unavailable input or output parent fails without leaving a receipt', async (t) => {
  const { root, evidence, records, run } = await fixture(t);
  const invalidInput = run(path.join(records, 'receipt.sha256'), { evidenceDir: 'missing-evidence' });
  assert.notEqual(invalidInput.status, 0);
  assert.deepEqual(await fs.readdir(records), []);
  const invalidOutput = run(path.join(root, 'missing-parent', 'receipt.sha256'));
  assert.notEqual(invalidOutput.status, 0);
  assert.deepEqual((await fs.readdir(root)).sort(), ['evidence tree', 'records']);
  assert.deepEqual(await fs.readdir(evidence), []);
});
