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
  const run = (out) => spawnSync('/bin/bash', [script, evidence, out], { encoding: 'utf8' });
  return { evidence, records, run };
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
