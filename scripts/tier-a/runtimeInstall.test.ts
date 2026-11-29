import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { test } from 'node:test';
import { fetchRuntimes, verifyRuntimes, type AssetTransport } from './runtimeAssets.ts';
import { assetServer, binary, digest, license, notice } from './fixtures/assets.ts';

test('verified local archives install executable bytes and licenses, repair replacement, and reuse cache offline', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'path with spaces/nested/sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  try {
    fetchRuntimes(sidecars, undefined, source);
    const installed = join(sidecars, 'fixture');
    assert.equal(readFileSync(join(installed, 'bin/node'), 'utf8'), 'SYNTHETIC_RUNTIME_BYTES\n');
    assert.equal(readFileSync(join(installed, 'LICENSE'), 'utf8'), 'SYNTHETIC_RUNTIME_LICENSE\n');
    assert.equal(readFileSync(join(installed, 'NOTICE'), 'utf8'), 'SYNTHETIC_RUNTIME_NOTICE\n');
    assert.ok(statSync(join(installed, 'bin/node')).mode & 0o111);
    assert.equal(statSync(join(installed, 'LICENSE')).mode & 0o111, 0);
    const provenance = JSON.parse(readFileSync(join(sidecars, 'runtime-provenance.json'), 'utf8'));
    assert.equal(provenance.archives[0].version, '1.0.0');
    writeFileSync(join(installed, 'bin/node'), 'replaced bytes');
    fetchRuntimes(sidecars, undefined, source);
    assert.deepEqual(readFileSync(join(installed, 'bin/node')), binary);
    assert.deepEqual(fixture.requests(), ['/archive', '/notice', '/archive', '/notice']);
    await fixture.stop();
    fetchRuntimes(sidecars, undefined, source);
    verifyRuntimes(sidecars, undefined, fixture.catalog);
  } finally {
    await fixture.close();
  }
});

test('HTTP errors, truncated transfers, wrong digests and invalid archives leave no installed or temporary runtime', async () => {
  const fixture = await assetServer();
  try {
    const badArchive = Buffer.from('not a tar archive');
    const cases = [
      { body: fixture.archive, status: 500, truncated: 0, expected: /500/ },
      {
        body: fixture.archive.subarray(0, 20),
        status: 200,
        truncated: fixture.archive.length - 20,
        expected: /transfer closed|bytes.*remaining/,
      },
      { body: Buffer.from('changed bytes'), status: 200, truncated: 0, expected: /sha256 mismatch/ },
      {
        body: badArchive,
        status: 200,
        truncated: 0,
        expected: /Unrecognized archive format/,
        archiveDigest: digest(badArchive),
      },
      {
        body: fixture.archive,
        status: 200,
        truncated: 0,
        expected: /extracted runtime: sha256 mismatch/,
        binaryDigest: '0'.repeat(64),
      },
    ];
    for (const [index, item] of cases.entries()) {
      const sidecars = join(fixture.work, `failure-${index}`);
      const catalog = structuredClone(fixture.catalog);
      if (item.archiveDigest) catalog.archives[0]!.sha256 = item.archiveDigest;
      if (item.binaryDigest) catalog.archives[0]!.files[0]!.sha256 = item.binaryDigest;
      fixture.update('/archive', item.body, item.status, item.truncated);
      assert.throws(() => fetchRuntimes(sidecars, undefined, { catalog, transport: fixture.transport }), item.expected);
      assert.deepEqual(
        readdirSync(sidecars),
        [],
        'a failed attempt cannot leave an installed runtime or partial download',
      );
    }
  } finally {
    await fixture.close();
  }
});

test('license download and rename failures preserve verified runtime bytes and remove the temporary license', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  try {
    fetchRuntimes(sidecars, undefined, source);
    const installed = join(sidecars, 'fixture');
    const target = join(installed, 'NOTICE');
    rmSync(target);
    fixture.update('/notice', notice, 500);
    assert.throws(() => fetchRuntimes(sidecars, undefined, source), /500/);
    assert.deepEqual(readdirSync(installed).sort(), ['LICENSE', 'bin']);
    fixture.update('/notice', Buffer.from('wrong notice'));
    assert.throws(() => fetchRuntimes(sidecars, undefined, source), /Fixture NOTICE: sha256 mismatch/);
    assert.deepEqual(readdirSync(installed).sort(), ['LICENSE', 'bin']);
    mkdirSync(target);
    writeFileSync(join(target, 'owner'), 'keep this existing directory');
    fixture.update('/notice', notice);
    assert.throws(() => fetchRuntimes(sidecars, undefined, source), /EISDIR|ENOTDIR|ENOTEMPTY/);
    assert.deepEqual(readdirSync(installed).sort(), ['LICENSE', 'NOTICE', 'bin']);
    assert.equal(readFileSync(join(target, 'owner'), 'utf8'), 'keep this existing directory');
    assert.deepEqual(readFileSync(join(installed, 'bin/node')), binary);
    assert.deepEqual(readFileSync(join(installed, 'LICENSE')), license);
    rmSync(target, { recursive: true });
    fetchRuntimes(sidecars, undefined, source);
    assert.deepEqual(readFileSync(target), notice);
  } finally {
    await fixture.close();
  }
});

test('repairing a missing runtime notice preserves the file linked from the old temporary path', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  try {
    fetchRuntimes(sidecars, undefined, source);
    const target = join(sidecars, 'fixture/NOTICE');
    const legacyTemporary = `${target}.download`;
    const sentinel = join(fixture.work, 'neighbor.txt');
    rmSync(target);
    writeFileSync(sentinel, 'preserve neighboring file');
    symlinkSync(sentinel, legacyTemporary);

    try {
      fetchRuntimes(sidecars, undefined, source);
    } finally {
      assert.equal(readFileSync(sentinel, 'utf8'), 'preserve neighboring file', 'NOTICE download changed linked bytes');
    }
    assert.deepEqual(readFileSync(target), notice);
    assert.equal(readlinkSync(legacyTemporary), sentinel);
    assert.deepEqual(fixture.requests(), ['/archive', '/notice', '/notice']);
    assert.deepEqual(readdirSync(dirname(target)).sort(), ['LICENSE', 'NOTICE', 'NOTICE.download', 'bin']);
  } finally {
    await fixture.close();
  }
});

test('updating cached runtime provenance replaces a symlink without modifying its target', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  try {
    fetchRuntimes(sidecars, undefined, source);
    const provenance = join(sidecars, 'runtime-provenance.json');
    const before = readFileSync(provenance);
    const sentinel = join(fixture.work, 'neighbor.txt');
    rmSync(provenance);
    writeFileSync(sentinel, 'preserve neighboring file');
    symlinkSync(sentinel, provenance);

    fetchRuntimes(sidecars, undefined, source);
    assert.equal(readFileSync(sentinel, 'utf8'), 'preserve neighboring file', 'provenance write changed linked bytes');
    assert.ok(lstatSync(provenance).isFile(), 'provenance must be a regular file after publication');
    assert.deepEqual(readFileSync(provenance), before);
    assert.deepEqual(fixture.requests(), ['/archive', '/notice']);
    assert.deepEqual(readdirSync(sidecars).sort(), ['fixture', 'runtime-provenance.json']);
  } finally {
    await fixture.close();
  }
});

test('an installation replacement failure is explicit, cleans incoming files and can be retried after permission repair', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  const locked = join(sidecars, 'fixture/locked');
  let backupLocked: string | undefined;
  try {
    fetchRuntimes(sidecars, undefined, source);
    writeFileSync(join(sidecars, 'fixture/bin/node'), 'replaced bytes');
    mkdirSync(join(locked, 'child'), { recursive: true });
    writeFileSync(join(locked, 'child/bytes'), 'old temporary bytes');
    chmodSync(locked, 0o000);
    assert.throws(
      () => fetchRuntimes(sidecars, undefined, source),
      /cleanup failed.*\.backup-.*(ENOTEMPTY|EACCES|EPERM)/,
    );
    assert.ok(readdirSync(sidecars).every((path) => !path.startsWith('.download-')));
    // Atomic swap published the verified runtime before old-backup removal failed.
    assert.deepEqual(readFileSync(join(sidecars, 'fixture/bin/node')), binary);
    assert.equal(existsSync(locked), false);
    const residual = readdirSync(sidecars).find((path) => path.startsWith('.backup-'));
    assert.ok(residual, 'failed backup cleanup must retain the identifiable residual backup directory');
    backupLocked = join(sidecars, residual, 'fixture/locked');
    chmodSync(backupLocked, 0o755);
    rmSync(join(sidecars, residual), { recursive: true, force: true });
    fetchRuntimes(sidecars, undefined, source);
    assert.deepEqual(readFileSync(join(sidecars, 'fixture/bin/node')), binary);
    assert.ok(readdirSync(sidecars).every((path) => !path.startsWith('.backup-')));
  } finally {
    if (existsSync(locked)) chmodSync(locked, 0o755);
    if (backupLocked && existsSync(backupLocked)) chmodSync(backupLocked, 0o755);
    await fixture.close();
  }
});

test('a mid-swap rename failure rolls back the previous runtime intact without leaving temp directories', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const source = { catalog: fixture.catalog, transport: fixture.transport };
  try {
    fetchRuntimes(sidecars, undefined, source);
    writeFileSync(join(sidecars, 'fixture/bin/node'), 'previous bytes');
    const target = join(sidecars, 'fixture');
    assert.throws(
      () =>
        fetchRuntimes(sidecars, undefined, {
          ...source,
          rename(from, to) {
            if (String(to) === target && String(from).includes('.download-')) {
              throw new Error('simulated swap failure');
            }
            renameSync(from, to);
          },
        }),
      /simulated swap failure/,
    );
    assert.equal(readFileSync(join(sidecars, 'fixture/bin/node'), 'utf8'), 'previous bytes');
    assert.deepEqual(readFileSync(join(sidecars, 'fixture/LICENSE')), license);
    assert.deepEqual(readFileSync(join(sidecars, 'fixture/NOTICE')), notice);
    assert.deepEqual(readdirSync(sidecars).sort(), ['fixture', 'runtime-provenance.json']);
  } finally {
    await fixture.close();
  }
});

test('--only merges runtime-provenance.json instead of wiping untouched runtimes', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  const secondArchive = structuredClone(fixture.catalog.archives[0]!);
  secondArchive.id = 'secondary';
  secondArchive.label = 'Secondary runtime';
  secondArchive.version = '2.0.0';
  const secondDoc = {
    ...fixture.catalog.documents[0]!,
    id: 'secondary',
    label: 'Secondary NOTICE',
  };
  const catalog = {
    ...fixture.catalog,
    archives: [fixture.catalog.archives[0]!, secondArchive],
    documents: [fixture.catalog.documents[0]!, secondDoc],
  };
  try {
    // 1. Sequential --only fetches build up a merged provenance containing both runtimes.
    fetchRuntimes(sidecars, 'fixture', { catalog, transport: fixture.transport });
    let provenance = JSON.parse(readFileSync(join(sidecars, 'runtime-provenance.json'), 'utf8'));
    assert.deepEqual(
      provenance.archives.map((a: { id: string }) => a.id),
      ['fixture'],
    );
    assert.deepEqual(
      provenance.documents.map((d: { id: string }) => d.id),
      ['fixture'],
    );

    fetchRuntimes(sidecars, 'secondary', { catalog, transport: fixture.transport });
    provenance = JSON.parse(readFileSync(join(sidecars, 'runtime-provenance.json'), 'utf8'));
    assert.deepEqual(
      provenance.archives.map((a: { id: string; version: string }) => [a.id, a.version]),
      [
        ['fixture', '1.0.0'],
        ['secondary', '2.0.0'],
      ],
    );
    assert.deepEqual(
      provenance.documents.map((d: { id: string }) => d.id),
      ['fixture', 'secondary'],
    );

    // 2. Updating only 'fixture' preserves 'secondary' provenance untouched even when catalog changes 'secondary'.
    const updatedCatalog = structuredClone(catalog);
    updatedCatalog.archives[0]!.version = '1.1.0';
    updatedCatalog.archives[1]!.version = '9.9.9';
    fetchRuntimes(sidecars, 'fixture', { catalog: updatedCatalog, transport: fixture.transport });
    provenance = JSON.parse(readFileSync(join(sidecars, 'runtime-provenance.json'), 'utf8'));
    assert.deepEqual(
      provenance.archives.map((a: { id: string; version: string }) => [a.id, a.version]),
      [
        ['fixture', '1.1.0'],
        ['secondary', '2.0.0'],
      ],
    );
    assert.deepEqual(
      provenance.documents.map((d: { id: string }) => d.id),
      ['fixture', 'secondary'],
    );
  } finally {
    await fixture.close();
  }
});

test('the production CLI rejects catalog overrides and its default curl refuses local HTTP', async () => {
  const fixture = await assetServer();
  try {
    const result = spawnSync(process.execPath, [resolve('scripts/fetch-sidecars.mjs'), '--catalog', 'synthetic.json'], {
      encoding: 'utf8',
      env: { PATH: '/usr/bin:/bin', HOME: fixture.work },
    });
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /Unknown option.*catalog/);
    assert.throws(
      () => fetchRuntimes(join(fixture.work, 'official transport'), undefined, { catalog: fixture.catalog }),
      /Protocol.*http|Unsupported protocol/,
    );
    assert.deepEqual(fixture.requests(), [], 'official HTTPS transport must reject the HTTP fixture before connecting');
  } finally {
    await fixture.close();
  }
});

test('a failed download preserves its first HTTP error when temporary cleanup also fails', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  let locked: string | undefined;
  try {
    fixture.update('/archive', Buffer.from('HTTP failure'), 500);
    const transport: AssetTransport = {
      downloadTo(url, path) {
        try {
          fixture.transport.downloadTo(url, path);
        } finally {
          locked = join(dirname(path), 'locked');
          mkdirSync(join(locked, 'child'), { recursive: true });
          writeFileSync(join(locked, 'child/bytes'), 'temporary bytes');
          chmodSync(locked, 0o000);
        }
      },
    };
    assert.throws(
      () => fetchRuntimes(sidecars, undefined, { catalog: fixture.catalog, transport }),
      (error: Error) => {
        assert.match(error.message, /500/);
        assert.match(error.message, /cleanup failed/);
        return true;
      },
    );
    assert.equal(existsSync(join(sidecars, 'fixture')), false);
  } finally {
    if (locked && existsSync(locked)) chmodSync(locked, 0o755);
    rmSync(sidecars, { recursive: true, force: true });
    await fixture.close();
  }
});

test('a successful transfer with failed cleanup is reported as incomplete and never writes completion provenance', async () => {
  const fixture = await assetServer();
  const sidecars = join(fixture.work, 'sidecars');
  let locked: string | undefined;
  try {
    const transport: AssetTransport = {
      downloadTo(url, path) {
        fixture.transport.downloadTo(url, path);
        locked = join(dirname(path), 'locked');
        mkdirSync(join(locked, 'child'), { recursive: true });
        writeFileSync(join(locked, 'child/bytes'), 'temporary bytes');
        chmodSync(locked, 0o000);
      },
    };
    assert.throws(
      () => fetchRuntimes(sidecars, undefined, { catalog: fixture.catalog, transport }),
      (error: Error) => {
        assert.match(error.message, /^cleanup failed for /);
        assert.ok(error.cause instanceof Error);
        return true;
      },
    );
    assert.deepEqual(readFileSync(join(sidecars, 'fixture/bin/node')), binary);
    assert.equal(existsSync(join(sidecars, 'runtime-provenance.json')), false);
  } finally {
    if (locked && existsSync(locked)) chmodSync(locked, 0o755);
    await fixture.close();
  }
});
