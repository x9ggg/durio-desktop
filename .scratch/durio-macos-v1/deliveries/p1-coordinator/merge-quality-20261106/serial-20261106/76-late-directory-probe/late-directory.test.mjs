import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const script = fileURLToPath(new URL('./evidence-digest.sh', import.meta.url));
for (const kind of ['directory', 'directory-symlink']) {
  test(`a ${kind} created during hashing is preserved without publishing into it`, async (t) => {
    const root = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-merge76-probe-'));
    t.after(() => fs.rm(root, {recursive: true, force: true}));
    const evidence = path.join(root, 'evidence');
    const records = path.join(root, 'records');
    const shimdir = path.join(root, 'bin');
    const destination = path.join(records, 'receipt.sha256');
    const protectedDir = path.join(root, 'protected-dir');
    await Promise.all([evidence, records, shimdir, protectedDir].map(p => fs.mkdir(p)));
    await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
    const shim = path.join(shimdir, 'shasum');
    const change = kind === 'directory' ? '/bin/mkdir "$PROBE_OUTPUT"' : '/bin/ln -s "$PROBE_DIRECTORY" "$PROBE_OUTPUT"';
    await fs.writeFile(shim, '#!/bin/sh\n' + change + '\nexec /usr/bin/shasum "$@"\n', {mode: 0o755});
    const result = spawnSync('/bin/bash', [script, evidence, destination], {
      encoding: 'utf8',
      env: {...process.env, PATH: `${shimdir}:${process.env.PATH}`, PROBE_OUTPUT: destination, PROBE_DIRECTORY: protectedDir},
    });
    const target = kind === 'directory' ? destination : protectedDir;
    const facts = {status: result.status, stderr: result.stderr, entries: await fs.readdir(target)};
    console.log(JSON.stringify({kind,...facts}));
    assert.notEqual(result.status, 0, 'LATE_DIRECTORY_MUST_REFUSE_PUBLICATION');
    assert.deepEqual(facts.entries, [], 'LATE_DIRECTORY_MUST_NOT_GAIN_STAGING_FILE');
  });
}
