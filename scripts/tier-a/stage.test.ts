import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { after, afterEach, before, test } from 'node:test';
import { buildGateway } from './gatewayBundle.ts';
import { copyFile, sha256 } from './files.ts';
import { copyFrontendLicenses, stageResources, verifyStaged, type StageInput } from './stage.ts';

const work = mkdtempSync('/private/tmp/durio-stage-');
const candidates = join(work, 'candidates');
const bundle = join(work, 'Gateway with spaces');
const frontend = join(work, 'UI with spaces');
const frontendEntry = 'assets/index-fixture.js';
const frontendStyle = 'assets/index-fixture.css';
const frontendPreload = 'assets/chunk-fixture.js';
const frontendMarkup = `<!doctype html><html><head>
  <script type="module" crossorigin src="/${frontendEntry}"></script>
  <link rel='stylesheet' crossorigin href='./${frontendStyle}?asset=1'>
  <link rel="modulepreload" crossorigin href=/${frontendPreload}>
  <link href="ignored-favicon.ico">
</head></html>`;
const supervisor = join(work, 'supervisor fixture');
const node = resolve('apps/desktop/sidecars/node/bin/node');
before(async () => {
  await buildGateway(bundle);
  mkdirSync(join(frontend, 'assets'), { recursive: true });
  writeFileSync(join(frontend, 'index.html'), frontendMarkup);
  writeFileSync(join(frontend, frontendEntry), 'export {};');
  writeFileSync(join(frontend, frontendStyle), 'body { color: black; }');
  writeFileSync(join(frontend, frontendPreload), 'export {};');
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
afterEach(() => rmSync(candidates, { recursive: true, force: true }));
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
    env: { PATH: '/usr/bin:/bin', HOME: work, NODE_V8_COVERAGE: process.env.NODE_V8_COVERAGE },
  });
}

test('resource staging supports spaces and verifies the exact Helpers, Frameworks and UI files', () => {
  const output = join(candidates, 'resource candidate with spaces');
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
  assert.ok(existsSync(join(output, 'Contents/Resources/durio/codex/NOTICE')));
  assert.ok(existsSync(join(output, 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/bin/codex')));
  assert.ok(!existsSync(join(output, 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-resources/voice')));
  assert.ok(existsSync(join(output, 'external-bin/durio-supervisor-aarch64-apple-darwin')));
  assert.equal(statSync(join(output, 'Contents/Helpers/node')).size, 147346864, 'Node is staged at its launch path');
  writeFileSync(join(output, 'Contents/Helpers/node'), 'replaced after staging');
  const rejected = command(['--verify', output]);
  assert.notEqual(rejected.status, 0);
  assert.match(rejected.stderr, /staged resource: sha256 mismatch.*Helpers\/node/);
  assert.throws(() => verifyStaged(output), /staged resource: sha256 mismatch.*Helpers\/node/);
  assert.equal(readFileSync(node).length, 147346864, 'staging must not mutate the source runtime');
});

test('Codex keeps only code in Helpers, ships its other files from Resources and still resolves its package manifest', () => {
  const output = join(candidates, 'codex layout');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const helpers = join(output, 'Contents/Helpers');
  const helperEntries = readdirSync(helpers, { recursive: true, withFileTypes: true }).filter(
    (entry) => !entry.isDirectory(),
  );
  assert.ok(helperEntries.length >= 5);
  for (const entry of helperEntries) {
    const path = join(entry.parentPath, entry.name);
    if (entry.isSymbolicLink()) {
      const target = readlinkSync(path);
      assert.ok(!isAbsolute(target), `${path} links to an absolute path`);
      assert.ok(!relative(output, resolve(dirname(path), target)).startsWith('..'), `${path} leaves the candidate`);
    } else {
      assert.equal(readFileSync(path).readUInt32LE(0), 0xfeedfacf, `${path} is not Mach-O code`);
    }
  }
  const resources = join(output, 'Contents/Resources/durio/codex');
  for (const name of ['LICENSE', 'NOTICE', 'RIPGREP-LICENSE-MIT', 'package.json'])
    assert.ok(statSync(join(resources, name)).isFile(), `${name} missing from Resources`);
  const packageRoot = join(helpers, 'codex/vendor/aarch64-apple-darwin');
  assert.equal(JSON.parse(readFileSync(join(packageRoot, 'codex-package.json'), 'utf8')).pathDir, 'codex-path');
  assert.equal(
    realpathSync(join(packageRoot, 'codex-package.json')),
    realpathSync(join(resources, 'vendor/aarch64-apple-darwin/codex-package.json')),
  );
  assert.ok(statSync(join(packageRoot, 'codex-path/rg')).mode & 0o111);
  verifyStaged(output);
});

test('the Codex package manifest link must name the Resources manifest, even when the manifest agrees', () => {
  const output = join(candidates, 'candidate with redirected links');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const link = 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json';
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  const relink = (path: string, target: string) => {
    rmSync(join(output, path), { force: true });
    symlinkSync(target, join(output, path));
    manifest.files = manifest.files.filter((file: { path: string }) => file.path !== path);
    manifest.files.push({ path, link: target });
    writeFileSync(manifestPath, JSON.stringify(manifest));
  };
  const outside = join(candidates, 'outside codex-package.json');
  writeFileSync(outside, '{}');
  for (const target of [
    '../../../../Resources/durio/codex/package.json',
    '../../../../../frontend/index.html',
    outside,
    '../../../../../../outside codex-package.json',
    '../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/missing.json',
    'bin',
  ]) {
    relink(link, target);
    assert.throws(() => verifyStaged(output), /Codex package manifest link/, target);
  }
});

test('no link other than the Codex package manifest is accepted in a candidate or its sources, even when the manifest agrees', () => {
  const output = join(candidates, 'candidate with extra links');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  const relink = (path: string, target: string) => {
    rmSync(join(output, path), { force: true });
    symlinkSync(target, join(output, path));
    manifest.files = manifest.files.filter((file: { path: string }) => file.path !== path);
    manifest.files.push({ path, link: target });
    writeFileSync(manifestPath, JSON.stringify(manifest));
  };
  const gatewayEntry = 'Contents/Resources/durio/gateway/dist/main.mjs';
  const entry = readFileSync(join(output, gatewayEntry));
  const entryRecord = manifest.files.find((file: { path: string }) => file.path === gatewayEntry);
  relink(gatewayEntry, '../../gateway-build.json');
  assert.throws(() => verifyStaged(output), /staged resource: unexpected link .*main\.mjs/);
  rmSync(join(output, gatewayEntry));
  writeFileSync(join(output, gatewayEntry), entry);
  manifest.files = manifest.files.filter((file: { path: string }) => file.path !== gatewayEntry);
  manifest.files.push(entryRecord);

  relink('Contents/Helpers/codex/frontend-index', '../../../frontend/index.html');
  assert.throws(() => verifyStaged(output), /staged resource: unexpected link .*frontend-index/);

  const alias = join(frontend, 'assets/alias.js');
  symlinkSync('index-fixture.js', alias);
  try {
    const rejected = stage(join(candidates, 'candidate from a linked source'));
    assert.equal(rejected.status, 1, 'staging dereferenced a source link');
    assert.match(rejected.stderr, /asset is not a regular file: .*alias\.js/);
  } finally {
    rmSync(alias);
  }
});

test('resource verification refuses non-code files in Helpers even when the manifest lists them', () => {
  const output = join(candidates, 'candidate with a document in Helpers');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  const notes = 'Contents/Helpers/codex/NOTES.txt';
  writeFileSync(join(output, notes), 'not code');
  manifest.files.push({ path: notes, sha256: sha256(Buffer.from('not code')) });
  writeFileSync(manifestPath, JSON.stringify(manifest));
  const rejected = command(['--verify', output]);
  assert.equal(rejected.status, 1, 'verification accepted a document that codesign refuses in Helpers');
  assert.match(rejected.stderr, /Helpers code is not an arm64 Mach-O executable: .*NOTES\.txt/);
});

test('resource verification refuses manifest entries that are neither exactly a file digest nor exactly a link', () => {
  const output = join(candidates, 'candidate with ambiguous entries');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const manifestPath = join(output, 'resource-manifest.json');
  const original = readFileSync(manifestPath, 'utf8');
  const link = 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json';
  const entry = 'Contents/Resources/durio/codex/NOTICE';
  for (const [path, change] of [
    [link, { sha256: '0'.repeat(64) }],
    [entry, { link: 'LICENSE' }],
    [entry, { sha256: undefined }],
  ] as const) {
    const manifest = JSON.parse(original);
    Object.assign(
      manifest.files.find((file: { path: string }) => file.path === path),
      change,
    );
    writeFileSync(manifestPath, JSON.stringify(manifest));
    assert.throws(
      () => verifyStaged(output),
      /invalid resource-manifest\.json entry/,
      `${path} ${JSON.stringify(change)}`,
    );
  }
});

test('a missing or flattened Codex package manifest link is reported with its asset label', () => {
  const output = join(candidates, 'candidate with a flattened link');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const manifestPath = join(output, 'resource-manifest.json');
  const original = readFileSync(manifestPath, 'utf8');
  const link = 'Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json';
  const resource = join(output, 'Contents/Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json');
  const record = (entry?: object) => {
    const manifest = JSON.parse(original);
    manifest.files = manifest.files.filter((file: { path: string }) => file.path !== link);
    if (entry) manifest.files.push({ path: link, ...entry });
    writeFileSync(manifestPath, JSON.stringify(manifest));
  };
  rmSync(join(output, link));
  writeFileSync(manifestPath, original);
  assert.throws(() => verifyStaged(output), /staged resource: missing asset .*codex-package\.json/);
  record();
  assert.throws(() => verifyStaged(output), /Codex package manifest link: missing asset .*codex-package\.json/);
  copyFile(resource, join(output, link));
  writeFileSync(manifestPath, original);
  assert.throws(() => verifyStaged(output), /staged resource: link target mismatch .*codex-package\.json/);
  record({ sha256: sha256(readFileSync(resource)) });
  assert.throws(() => verifyStaged(output), /Codex package manifest link: link target mismatch .*codex-package\.json/);
});

test('staging refuses unsupported targets, reused output, non-ESM Gateway and incompatible supervisor before copying', () => {
  const input: StageInput = {
    target: 'aarch64-apple-darwin',
    sidecars: resolve('apps/desktop/sidecars'),
    gateway: bundle,
    frontend,
    supervisor,
    output: join(candidates, 'rejected inputs'),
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
  const output = join(candidates, 'manifest validation');
  mkdirSync(output, { recursive: true });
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
  const output = join(candidates, 'manifest only');
  mkdirSync(output, { recursive: true });
  writeFileSync(join(output, 'resource-manifest.json'), JSON.stringify({ schemaVersion: 1, files: [] }));
  const result = command(['--verify', output]);
  assert.notEqual(result.status, 0, result.stdout.trim());
  assert.match(result.stderr, /missing staged resource/);
});

test('resource verification rejects a candidate missing its Gateway entrypoint even when the manifest agrees', () => {
  const output = join(candidates, 'candidate with incomplete manifest');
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

test('resource verification refuses a redirected Node bundle source even with an updated manifest', () => {
  const output = join(candidates, 'candidate with redirected Node');
  const staged = stage(output);
  assert.equal(staged.status, 0, staged.stderr);
  const verified = command(['--verify', output]);
  assert.equal(verified.status, 0, verified.stderr);

  const configName = 'tauri.tier-a.json';
  const configPath = join(output, configName);
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  config.bundle.macOS.files['Helpers/node'] = join(output, 'external-bin/durio-supervisor-aarch64-apple-darwin');
  const rewritten = JSON.stringify(config);
  writeFileSync(configPath, rewritten);
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  manifest.files.find((file: { path: string }) => file.path === configName).sha256 = sha256(Buffer.from(rewritten));
  writeFileSync(manifestPath, JSON.stringify(manifest));

  const rejected = command(['--verify', output]);
  assert.equal(rejected.status, 1, 'verification accepted a config that would bundle a different Node');
  assert.match(rejected.stderr, /Tauri configuration differs from the unsigned bundle layout/);
});

test('staging rejects a missing HTML entrypoint without publishing a partial candidate', () => {
  const output = join(candidates, 'candidate without an HTML entrypoint');
  rmSync(join(frontend, frontendEntry));
  try {
    const result = stage(output);
    assert.equal(result.status, 1, 'staging accepted an HTML document with a missing entrypoint');
    assert.match(result.stderr, /frontend: missing asset .*assets\/index-fixture\.js/);
    assert.equal(existsSync(output), false);
  } finally {
    writeFileSync(join(frontend, frontendEntry), 'export {};');
  }
});

test('resource verification rejects a missing HTML entrypoint even when the manifest agrees', () => {
  const output = join(candidates, 'staged candidate without an HTML entrypoint');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const entrypoint = `frontend/${frontendEntry}`;
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  rmSync(join(output, entrypoint));
  manifest.files = manifest.files.filter((file: { path: string }) => file.path !== entrypoint);
  writeFileSync(manifestPath, JSON.stringify(manifest));

  const rejected = command(['--verify', output]);
  assert.equal(rejected.status, 1, 'verification accepted an HTML document with a missing entrypoint');
  assert.match(rejected.stderr, /frontend: missing asset .*assets\/index-fixture\.js/);
});

test('resource verification rejects a replaced locked runtime even when the manifest agrees', () => {
  const output = join(candidates, 'staged candidate with a replaced runtime');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const runtime = 'Contents/Helpers/node';
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  const replacement = Buffer.from('replacement masquerading as the pinned Node runtime');
  writeFileSync(join(output, runtime), replacement);
  manifest.files.find((file: { path: string }) => file.path === runtime).sha256 = sha256(replacement);
  writeFileSync(manifestPath, JSON.stringify(manifest));

  const rejected = command(['--verify', output]);
  assert.equal(rejected.status, 1, 'verification accepted a replacement with a rewritten runtime digest');
  assert.match(rejected.stderr, /Node: sha256 mismatch.*Helpers\/node/);
  rmSync(join(output, runtime));
  copyFile(node, join(output, runtime));
  manifest.files.find((file: { path: string }) => file.path === runtime).sha256 = sha256(readFileSync(node));

  const provenance = 'Contents/Resources/durio/runtime-sources.json';
  const replacementSources = Buffer.from(
    JSON.stringify({ archives: [{ id: 'node', url: 'https://example.invalid' }] }),
  );
  writeFileSync(join(output, provenance), replacementSources);
  manifest.files.find((file: { path: string }) => file.path === provenance).sha256 = sha256(replacementSources);
  writeFileSync(manifestPath, JSON.stringify(manifest));
  assert.throws(() => verifyStaged(output), /staged runtime provenance differs from runtime-lock.json/);
  chmodSync(join(output, runtime), 0o644);
  assert.throws(() => verifyStaged(output), /Node: asset is not executable.*Helpers\/node/);
});

test('frontend entry validation refuses missing styles and unusable module references', () => {
  const index = join(frontend, 'index.html');
  const output = join(candidates, 'unusable frontend');
  for (const linked of [frontendStyle, frontendPreload]) {
    const asset = join(frontend, linked);
    const original = readFileSync(asset);
    rmSync(asset);
    try {
      assert.match(stage(output).stderr, /frontend: missing asset/);
      assert.equal(existsSync(output), false);
    } finally {
      writeFileSync(asset, original);
    }
  }
  const script = (src: string) => `<script type=module src="${src}"></script>`;
  const cases = [
    [`<!--${script(`/${frontendEntry}`)}-->`, /has no external module entrypoint/],
    [script('https://durio.invalid/assets/index-fixture.js'), /invalid local entry asset https:\/\/durio\.invalid/],
    [script('//durio.invalid/assets/index-fixture.js'), /invalid local entry asset/],
    [script('\\\\example.invalid/assets/index-fixture.js'), /invalid local entry asset/],
    [script('#entry'), /invalid local entry asset/],
    ['<script type=module>window.onload = () => {};</script>', /invalid local entry asset \(missing reference\)/],
    [`<script src=/${frontendEntry}></script>`, /has no external module entrypoint/],
    [`<script type=module src=/missing.js src=/${frontendEntry}></script>`, /missing asset .*missing\.js/],
  ] as const;
  try {
    for (const [markup, reason] of cases) {
      writeFileSync(index, markup);
      assert.match(stage(output).stderr, reason, markup);
      assert.equal(existsSync(output), false);
    }
  } finally {
    writeFileSync(index, frontendMarkup);
  }
});

test('staging rejects a Gateway build that omits its declared ESM entrypoint', () => {
  const input = join(work, 'Gateway with missing entrypoint');
  mkdirSync(join(input, 'gateway'), { recursive: true });
  mkdirSync(join(input, 'frameworks'), { recursive: true });
  writeFileSync(
    join(input, 'gateway-build.json'),
    JSON.stringify({ format: 'esm', entrypoint: 'gateway/dist/main.mjs', files: [] }),
  );
  const output = join(candidates, 'candidate without Gateway');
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
  const output = join(candidates, 'missing worker candidate');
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
  const output = join(candidates, 'tampered gateway candidate');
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
  const parent = join(candidates, 'publication race');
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
  const parent = join(candidates, 'publication permissions');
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

test('staging collects monaco-editor ThirdPartyNotices.txt and transitive frontend runtime licenses', () => {
  const output = join(candidates, 'frontend legal notices');
  const result = stage(output);
  assert.equal(result.status, 0, result.stderr);
  const noticesPath = join(output, 'Contents/Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json');
  const notices = JSON.parse(readFileSync(noticesPath, 'utf8')) as { name: string; files: string[] }[];
  const byName = new Map(notices.map((entry) => [entry.name, entry.files]));
  assert.ok(byName.get('monaco-editor')?.includes('LICENSE'));
  assert.ok(
    byName.get('monaco-editor')?.includes('ThirdPartyNotices.txt'),
    'monaco-editor ThirdPartyNotices.txt must be collected alongside LICENSE',
  );
  for (const pkg of ['marked', 'dompurify', 'scheduler', 'react', 'react-dom', '@xterm/xterm', '@tauri-apps/api']) {
    assert.ok(byName.get(pkg)?.length, `transitive/direct frontend runtime package ${pkg} must have legal files`);
  }
  assert.ok(existsSync(join(output, 'Contents/Resources/durio/licenses/frontend/monaco-editor/ThirdPartyNotices.txt')));

  // Removing a declared frontend notice must fail verifyStaged even when resource-manifest.json omits it.
  const noticeRel = 'Contents/Resources/durio/licenses/frontend/monaco-editor/ThirdPartyNotices.txt';
  const manifestPath = join(output, 'resource-manifest.json');
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  rmSync(join(output, noticeRel));
  manifest.files = manifest.files.filter((file: { path: string }) => file.path !== noticeRel);
  writeFileSync(manifestPath, JSON.stringify(manifest));
  assert.throws(() => verifyStaged(output), /missing staged frontend license: .*ThirdPartyNotices\.txt/);
});

test('copyFrontendLicenses walks transitive runtime dependencies and fails when a dependency lacks license text', () => {
  const sandbox = mkdtempSync('/private/tmp/durio-frontend-legal-');
  try {
    const appRoot = join(sandbox, 'app');
    const depA = join(appRoot, 'node_modules/pkg-a');
    const depB = join(appRoot, 'node_modules/pkg-b');
    mkdirSync(join(depA, 'LICENSES'), { recursive: true });
    mkdirSync(depB, { recursive: true });
    writeFileSync(
      join(appRoot, 'package.json'),
      JSON.stringify({ name: 'fixture-app', dependencies: { 'pkg-a': '1.0.0' } }),
    );
    writeFileSync(
      join(depA, 'package.json'),
      JSON.stringify({ name: 'pkg-a', version: '1.0.0', license: 'MIT', dependencies: { 'pkg-b': '2.0.0' } }),
    );
    writeFileSync(join(depA, 'LICENSE'), 'pkg-a MIT\n');
    writeFileSync(join(depA, 'ThirdPartyNotices.txt'), 'vendored notice\n');
    writeFileSync(join(depA, 'LICENSES/sub.txt'), 'nested notice\n');
    writeFileSync(join(depB, 'package.json'), JSON.stringify({ name: 'pkg-b', version: '2.0.0', license: '0BSD' }));
    writeFileSync(join(depB, 'CopyrightNotice.txt'), 'pkg-b copyright\n');

    const contents = join(sandbox, 'out/Contents');
    copyFrontendLicenses(contents, appRoot);
    const notices = JSON.parse(
      readFileSync(join(contents, 'Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json'), 'utf8'),
    ) as { name: string; files: string[] }[];
    assert.deepEqual(
      notices.map((n) => [n.name, n.files]),
      [
        ['pkg-a', ['LICENSE', 'LICENSES/sub.txt', 'ThirdPartyNotices.txt']],
        ['pkg-b', ['CopyrightNotice.txt']],
      ],
    );

    rmSync(join(depB, 'CopyrightNotice.txt'));
    assert.throws(
      () => copyFrontendLicenses(join(sandbox, 'out2/Contents'), appRoot),
      /frontend license text missing for pkg-b/,
    );
  } finally {
    rmSync(sandbox, { recursive: true, force: true });
  }
});
