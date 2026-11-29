import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { packageLegalFiles, runtimeLock, verifyFile, verifyRuntimes } from './runtimeAssets.ts';
import { copyFile } from './files.ts';
const moduleFlags = process.execArgv.filter((flag) => flag.startsWith('--preserve-symlinks'));

test('runtime verification refuses a replaced Node even when it reports the pinned version', () => {
  const work = mkdtempSync(join(tmpdir(), 'durio-runtime assets-'));
  try {
    const binary = join(work, 'node/bin/node');
    mkdirSync(join(work, 'node/bin'), { recursive: true });
    writeFileSync(binary, '#!/bin/sh\nprintf "v26.13.0\\n"\n');
    chmodSync(binary, 0o755);
    const result = spawnSync(
      process.execPath,
      [...moduleFlags, resolve('scripts/fetch-sidecars.mjs'), '--verify-only', '--sidecars', work],
      { encoding: 'utf8', env: { PATH: '/usr/bin:/bin', HOME: work } },
    );
    assert.notEqual(result.status, 0, 'a version string must not substitute for the pinned executable hash');
    assert.match(result.stderr, /Node.*sha256 mismatch/);
    assert.throws(() => verifyRuntimes(work, 'node'), /Node.*sha256 mismatch/);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test('runtime identity requires regular executable files and the complete license layout', () => {
  const work = mkdtempSync(join(tmpdir(), 'durio-asset-kind-'));
  try {
    const expected = '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824';
    const source = join(work, 'source');
    writeFileSync(source, 'hello');
    verifyFile(source, expected, 'fixture');
    const link = join(work, 'alias');
    symlinkSync(source, link);
    assert.throws(() => verifyFile(link, expected, 'fixture'), /not a regular file/);
    assert.throws(() => verifyFile(join(work, 'missing'), expected, 'fixture'), /missing asset/);
    verifyRuntimes(resolve('apps/desktop/sidecars'));
    assert.throws(() => verifyRuntimes(work, 'unknown'), /unknown runtime/);
    const binary = join(work, 'node/bin/node');
    copyFile(resolve('apps/desktop/sidecars/node/bin/node'), binary);
    chmodSync(binary, 0o644);
    assert.throws(() => verifyRuntimes(work, 'node'), /not executable/);
    chmodSync(binary, 0o755);
    copyFile(resolve('apps/desktop/sidecars/node/LICENSE'), join(work, 'node/LICENSE'));
    for (const file of runtimeLock.archives.find((archive) => archive.id === 'codex')!.files) {
      copyFile(resolve('apps/desktop/sidecars/codex', file.path), join(work, 'codex', file.path));
    }
    assert.throws(() => verifyRuntimes(work, 'codex'), /Codex LICENSE: missing asset/);
    assert.throws(() => verifyRuntimes(work), /Codex LICENSE: missing asset/);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test('packageLegalFiles collects root licenses, notices, CopyrightNotice.txt and nested LICENSES files', () => {
  const work = mkdtempSync(join(tmpdir(), 'durio-legal-files-'));
  try {
    mkdirSync(join(work, 'LICENSES'), { recursive: true });
    writeFileSync(join(work, 'LICENSE'), 'mit');
    writeFileSync(join(work, 'ThirdPartyNotices.txt'), 'third party');
    writeFileSync(join(work, 'CopyrightNotice.txt'), 'copyright');
    writeFileSync(join(work, 'LICENSES/sdk.txt'), 'sdk');
    writeFileSync(join(work, 'README.md'), 'ignore me');
    const result = packageLegalFiles(work);
    assert.deepEqual(result.primary, ['CopyrightNotice.txt', 'LICENSE']);
    assert.deepEqual(result.all, ['CopyrightNotice.txt', 'LICENSE', 'LICENSES/sdk.txt', 'ThirdPartyNotices.txt']);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});
