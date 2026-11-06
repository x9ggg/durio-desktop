import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('../plan/evidence-digest.sh', import.meta.url));
const lateOutputs = {
  directory: '/bin/mkdir "$PROBE_OUTPUT"',
  'directory-symlink': '/bin/ln -s "$PROBE_DIRECTORY" "$PROBE_OUTPUT"',
  'file-symlink': '/bin/ln -s "$PROBE_FILE" "$PROBE_OUTPUT"',
  'dangling-symlink': '/bin/ln -s "$PROBE_MISSING" "$PROBE_OUTPUT"',
};

for (const [kind, createOutput] of Object.entries(lateOutputs)) {
  test(`a ${kind} created during hashing is preserved without publishing into it`, async (t) => {
    const root = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-76-publication-'));
    t.after(() => fs.rm(root, { recursive: true, force: true }));
    const evidence = path.join(root, 'evidence');
    const records = path.join(root, 'records');
    const bin = path.join(root, 'bin');
    const destination = path.join(records, 'receipt.sha256');
    const protectedDirectory = path.join(root, 'protected-directory');
    const protectedFile = path.join(root, 'protected-file');
    const missing = path.join(root, 'missing-target');
    for (const directory of [evidence, records, bin, protectedDirectory]) await fs.mkdir(directory);
    await fs.writeFile(path.join(evidence, 'run.txt'), 'abc');
    await fs.writeFile(path.join(protectedDirectory, 'sentinel'), 'protected directory content');
    await fs.writeFile(protectedFile, 'protected file content');
    await fs.writeFile(path.join(bin, 'shasum'), `#!/bin/sh\nset -eu\n${createOutput}\nexec /usr/bin/shasum "$@"\n`, {
      mode: 0o755,
    });
    const result = spawnSync('/bin/bash', [script, evidence, destination], {
      encoding: 'utf8',
      env: {
        ...process.env,
        PATH: `${bin}:${process.env.PATH}`,
        PROBE_OUTPUT: destination,
        PROBE_DIRECTORY: protectedDirectory,
        PROBE_FILE: protectedFile,
        PROBE_MISSING: missing,
      },
    });
    const output = await fs.lstat(destination);
    console.log(
      JSON.stringify({ kind, status: result.status, stderr: result.stderr, records: await fs.readdir(records) }),
    );
    assert.notEqual(result.status, 0, 'LATE_DIRECTORY_MUST_REFUSE_PUBLICATION');
    if (kind === 'directory') {
      assert.equal(output.isDirectory(), true);
      assert.deepEqual(await fs.readdir(destination), [], 'LATE_DIRECTORY_MUST_NOT_GAIN_STAGING_FILE');
    } else {
      assert.equal(output.isSymbolicLink(), true);
      const targets = {
        'directory-symlink': protectedDirectory,
        'file-symlink': protectedFile,
        'dangling-symlink': missing,
      };
      assert.equal(await fs.readlink(destination), targets[kind]);
    }
    assert.deepEqual(await fs.readdir(records), ['receipt.sha256'], 'PUBLICATION_FAILURE_MUST_CLEAN_STAGING_FILE');
    assert.deepEqual(await fs.readdir(protectedDirectory), ['sentinel']);
    assert.equal(await fs.readFile(path.join(protectedDirectory, 'sentinel'), 'utf8'), 'protected directory content');
    assert.equal(await fs.readFile(protectedFile, 'utf8'), 'protected file content');
    await assert.rejects(fs.lstat(missing), { code: 'ENOENT' });
    assert.deepEqual(await fs.readdir(evidence), ['run.txt']);
    assert.equal(await fs.readFile(path.join(evidence, 'run.txt'), 'utf8'), 'abc');
  });
}
