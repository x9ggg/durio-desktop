import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import { buildGateway } from './gatewayBundle.ts';
import { copyFile } from './files.ts';
import { stageResources, verifyStaged, type StageInput } from './stage.ts';

const work = mkdtempSync('/private/tmp/durio-stage-');
const bundle = join(work, 'Gateway with spaces');
const frontend = join(work, 'UI with spaces');
const supervisor = join(work, 'supervisor fixture');
const node = resolve('apps/desktop/sidecars/node/bin/node');
before(async () => {
  await buildGateway(bundle);
  mkdirSync(join(frontend, 'assets'), { recursive: true });
  writeFileSync(join(frontend, 'index.html'), '<html><body>synthetic frontend fixture</body></html>');
  for (const worker of ['editor', 'css', 'html', 'json', 'ts'])
    writeFileSync(join(frontend, `assets/${worker}.worker-fixture.js`), 'export {};');
  copyFile(
    resolve('apps/desktop/public/fonts/GeistMono-Variable.woff2'),
    join(frontend, 'fonts/GeistMono-Variable.woff2'),
  );
  copyFile(resolve('apps/desktop/public/fonts/OFL.txt'), join(frontend, 'fonts/OFL.txt'));
  const header = Buffer.alloc(32);
  header.writeUInt32LE(0xfeedfacf, 0);
  header.writeUInt32LE(0x0100000c, 4);
  header.writeUInt32LE(2, 12);
  writeFileSync(supervisor, header);
  chmodSync(supervisor, 0o755);
});
after(() => rmSync(work, { recursive: true, force: true }));

function stage(output: string, gateway = bundle) {
  return command([
    '--target',
    'aarch64-apple-darwin',
    '--gateway',
    gateway,
    '--frontend',
    frontend,
    '--supervisor',
    supervisor,
    '--output',
    output,
  ]);
}

function command(args: string[]) {
  const moduleFlags = process.execArgv.filter((flag) => flag.startsWith('--preserve-symlinks'));
  return spawnSync(process.execPath, [...moduleFlags, resolve('scripts/tier-a/stage.ts'), ...args], {
    encoding: 'utf8',
    env: { PATH: '/usr/bin:/bin', HOME: work },
  });
}

test('resource staging supports spaces and verifies the exact Helpers, Frameworks and UI files', () => {
  const output = join(work, 'resource candidate with spaces');
  stageResources({
    target: 'aarch64-apple-darwin',
    sidecars: resolve('apps/desktop/sidecars'),
    gateway: bundle,
    frontend,
    supervisor,
    output,
  });
  verifyStaged(output);
  assert.equal(JSON.parse(readFileSync(join(output, 'resource-manifest.json'), 'utf8')).schemaVersion, 1);
  assert.equal(command(['--verify', output]).status, 0);
  assert.ok(existsSync(join(output, 'Contents/Frameworks/durio/pi-tui/darwin-platform.node')));
  assert.ok(existsSync(join(output, 'Contents/Helpers/codex/NOTICE')));
  assert.ok(existsSync(join(output, 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/bin/codex')));
  assert.ok(!existsSync(join(output, 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-resources/voice')));
  assert.ok(existsSync(join(output, 'external-bin/durio-supervisor-aarch64-apple-darwin')));
  writeFileSync(join(output, 'Contents/Helpers/node'), 'replaced after staging');
  const rejected = command(['--verify', output]);
  assert.notEqual(rejected.status, 0);
  assert.match(rejected.stderr, /staged resource: sha256 mismatch.*Helpers\/node/);
  assert.throws(() => verifyStaged(output), /staged resource: sha256 mismatch.*Helpers\/node/);
  assert.equal(readFileSync(node).length, 147346864, 'staging must not mutate the source runtime');
});

test('staging refuses unsupported targets, reused output, non-ESM Gateway and incompatible supervisor before copying', () => {
  const input: StageInput = {
    target: 'aarch64-apple-darwin',
    sidecars: resolve('apps/desktop/sidecars'),
    gateway: bundle,
    frontend,
    supervisor,
    output: join(work, 'rejected inputs'),
  };
  assert.throws(() => stageResources({ ...input, target: 'x86_64-apple-darwin' }), /unsupported Tier A target/);
  assert.throws(() => stageResources({ ...input, output: frontend }), /staging output already exists/);
  assert.throws(() => stageResources({ ...input, output: join(frontend, 'nested output') }), /overlaps source assets/);
  const manifest = join(bundle, 'gateway-build.json');
  const original = readFileSync(manifest);
  try {
    for (const fields of [{ format: 'cjs' }, { entrypoint: 'src/main.ts' }]) {
      writeFileSync(manifest, JSON.stringify({ ...JSON.parse(original.toString()), ...fields }));
      assert.throws(() => stageResources(input), /not the production ESM layout/);
    }
  } finally {
    writeFileSync(manifest, original);
  }
  const header = readFileSync(supervisor);
  try {
    writeFileSync(supervisor, 'not an executable');
    assert.throws(() => stageResources(input), /not an arm64 Mach-O/);
    const wrongCpu = Buffer.from(header);
    wrongCpu.writeUInt32LE(0x01000007, 4);
    writeFileSync(supervisor, wrongCpu);
    assert.throws(() => stageResources(input), /not an arm64 Mach-O/);
    writeFileSync(supervisor, header.subarray(0, 16));
    assert.throws(() => stageResources(input), /not an arm64 Mach-O/);
  } finally {
    writeFileSync(supervisor, header);
  }
  assert.equal(existsSync(input.output), false);
});

test('resource verification rejects unknown schemas, escaped manifest paths and unlisted files', () => {
  const output = join(work, 'manifest validation');
  mkdirSync(output);
  const manifest = join(output, 'resource-manifest.json');
  writeFileSync(manifest, JSON.stringify({ schemaVersion: 0, files: [] }));
  assert.throws(() => verifyStaged(output), /unsupported resource manifest schema/);
  const outside = join(work, 'outside');
  writeFileSync(outside, 'hello');
  const hash = '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824';
  for (const path of ['../outside', outside]) {
    writeFileSync(manifest, JSON.stringify({ schemaVersion: 1, files: [{ path, sha256: hash }] }));
    assert.throws(() => verifyStaged(output), /invalid asset manifest path/);
  }
  writeFileSync(manifest, JSON.stringify({ schemaVersion: 1, files: [] }));
  writeFileSync(join(output, 'injected.js'), 'export {};');
  assert.throws(() => verifyStaged(output), /unlisted staged resource/);
});

test('resource verification rejects a manifest with no staged resources', () => {
  const output = join(work, 'manifest only');
  mkdirSync(output);
  writeFileSync(join(output, 'resource-manifest.json'), JSON.stringify({ schemaVersion: 1, files: [] }));
  const result = command(['--verify', output]);
  assert.notEqual(result.status, 0, result.stdout.trim());
  assert.match(result.stderr, /missing staged resource/);
});

test('resource verification rejects a candidate missing its Gateway entrypoint even when the manifest agrees', () => {
  const output = join(work, 'candidate with incomplete manifest');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const entrypoint = 'Contents/Resources/durio/gateway/dist/main.mjs';
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  rmSync(join(output, entrypoint));
  manifest.files = manifest.files.filter((file: { path: string }) => file.path !== entrypoint);
  writeFileSync(manifestPath, JSON.stringify(manifest));
  assert.throws(() => verifyStaged(output), /missing staged resource: .*gateway\/dist\/main\.mjs/);
});

test('staging rejects a Gateway build that omits its declared ESM entrypoint', () => {
  const input = join(work, 'Gateway with missing entrypoint');
  mkdirSync(join(input, 'gateway'), { recursive: true });
  mkdirSync(join(input, 'frameworks'), { recursive: true });
  writeFileSync(
    join(input, 'gateway-build.json'),
    JSON.stringify({ format: 'esm', entrypoint: 'gateway/dist/main.mjs', files: [] }),
  );
  const output = join(work, 'candidate without Gateway');
  const result = stage(output, input);
  assert.notEqual(result.status, 0, result.stdout.trim());
  assert.match(result.stderr, /missing Gateway build: .*gateway\/dist\/main\.mjs/);
  assert.equal(existsSync(output), false);
});

test('an output parent alias into source assets is rejected before creating staging work', () => {
  for (const [index, source] of [frontend, bundle].entries()) {
    const alias = join(work, `source alias ${index}`);
    symlinkSync(source, alias, 'dir');
    const mode = statSync(source).mode & 0o777;
    const before = readdirSync(source).sort();
    // Keep the original implementation finite: an owned read-only root stops it at mkdtemp, before any copy.
    chmodSync(source, 0o555);
    try {
      const input: StageInput = {
        target: 'aarch64-apple-darwin',
        sidecars: resolve('apps/desktop/sidecars'),
        gateway: bundle,
        frontend,
        supervisor,
        output: join(alias, 'nested candidate'),
      };
      assert.throws(() => stageResources(input), /staging output overlaps source assets/);
      assert.deepEqual(readdirSync(source).sort(), before);
    } finally {
      chmodSync(source, mode);
    }
  }
});

test('missing frontend workers abort staging without leaving a partial candidate', () => {
  const worker = join(frontend, 'assets/ts.worker-fixture.js');
  rmSync(worker);
  const output = join(work, 'missing worker candidate');
  try {
    const result = stage(output);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /missing Monaco ts worker/);
    assert.equal(existsSync(output), false);
  } finally {
    writeFileSync(worker, 'export {};');
  }
});

test('tampered Gateway assets abort staging with the exact failed hash', () => {
  const entry = join(bundle, 'gateway/dist/main.mjs');
  const original = readFileSync(entry);
  writeFileSync(entry, `${original.toString()}\n// replaced\n`);
  const output = join(work, 'tampered gateway candidate');
  try {
    const result = stage(output);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /Gateway build: sha256 mismatch.*dist\/main.mjs/);
    assert.equal(existsSync(output), false);
  } finally {
    writeFileSync(entry, original);
  }
  const injected = join(bundle, 'gateway/injected.mjs');
  writeFileSync(injected, 'export {};');
  try {
    const result = stage(output);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /unlisted Gateway build/);
    assert.equal(existsSync(output), false);
  } finally {
    rmSync(injected);
  }
});

test('a destination created at atomic publication is preserved and the losing staging directory is discarded', () => {
  const parent = join(work, 'publication race');
  const output = join(parent, 'candidate');
  const input: StageInput = {
    target: 'aarch64-apple-darwin',
    sidecars: resolve('apps/desktop/sidecars'),
    gateway: bundle,
    frontend,
    supervisor,
    output,
  };
  assert.throws(
    () =>
      stageResources(input, (source, target) => {
        mkdirSync(target);
        writeFileSync(join(target, 'owner'), 'other candidate');
        renameSync(source, target);
      }),
    /ENOTEMPTY|EEXIST/,
  );
  assert.equal(readFileSync(join(output, 'owner'), 'utf8'), 'other candidate');
  assert.deepEqual(readdirSync(parent), ['candidate'], 'the abandoned staging tree must be removed');
});

test('publication and cleanup permission failures retain the first rename failure and identify residual files', () => {
  const parent = join(work, 'publication permissions');
  const output = join(parent, 'candidate');
  const input: StageInput = {
    target: 'aarch64-apple-darwin',
    sidecars: resolve('apps/desktop/sidecars'),
    gateway: bundle,
    frontend,
    supervisor,
    output,
  };
  try {
    assert.throws(
      () =>
        stageResources(input, (source, target) => {
          chmodSync(parent, 0o555);
          renameSync(source, target);
        }),
      (error: Error) => {
        assert.match(error.message, /rename/);
        assert.match(error.message, /cleanup failed.*\.tier-a-stage-/);
        assert.ok(error.cause instanceof Error);
        assert.match(error.cause.message, /rename/);
        return true;
      },
    );
    assert.equal(existsSync(output), false);
  } finally {
    chmodSync(parent, 0o755);
    rmSync(parent, { recursive: true, force: true });
  }
});
