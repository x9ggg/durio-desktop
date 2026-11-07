import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { copyFile, discardTemporary, filesIn, inventory, writeJson } from './files.ts';
import { repository, runtimeLock, verifyFile, verifyFont, verifyRuntimes } from './runtimeAssets.ts';

type Identity = { path: string; sha256: string };
export type StageInput = {
  target: string;
  sidecars: string;
  gateway: string;
  frontend: string;
  supervisor: string;
  output: string;
};

const gatewayEntrypoint = 'gateway/dist/main.mjs';
const gatewayNativeModule = 'durio/pi-tui/darwin-platform.node';
const codexArchive = runtimeLock.archives.find((archive) => archive.id === 'codex')!;
const requiredStagedFiles = [
  'Contents/Helpers/node',
  ...[...codexArchive.files, ...runtimeLock.documents].map((file) => `Contents/Helpers/codex/${file.path}`),
  `Contents/Resources/durio/${gatewayEntrypoint}`,
  `Contents/Frameworks/${gatewayNativeModule}`,
  'Contents/Resources/durio/gateway-build.json',
  'Contents/Resources/durio/runtime-sources.json',
  'Contents/Resources/durio/licenses/node-LICENSE',
  'Contents/Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json',
  `external-bin/durio-supervisor-${runtimeLock.target}`,
  'frontend/index.html',
  'tauri.tier-a.json',
];

function copyDirectory(source: string, target: string): void {
  for (const file of filesIn(source)) copyFile(file, join(target, relative(source, file)));
}

function assertArm64Executable(path: string): void {
  const bytes = readFileSync(path);
  if (
    bytes.length < 32 ||
    bytes.readUInt32LE(0) !== 0xfeedfacf ||
    bytes.readUInt32LE(4) !== 0x0100000c ||
    bytes.readUInt32LE(12) !== 2
  ) {
    throw new Error(`supervisor is not an arm64 Mach-O executable: ${path}`);
  }
}

function validateFrontend(frontend: string): void {
  const paths = filesIn(frontend).map((path) => relative(frontend, path));
  if (!paths.includes('index.html')) throw new Error(`frontend: missing asset index.html in ${frontend}`);
  verifyFile(join(frontend, 'fonts/GeistMono-Variable.woff2'), runtimeLock.font.sha256, 'frontend Geist Mono');
  verifyFile(join(frontend, 'fonts/OFL.txt'), runtimeLock.font.licenseSha256, 'frontend Geist Mono OFL');
  for (const worker of ['editor', 'css', 'html', 'json', 'ts']) {
    if (!paths.some((path) => path.startsWith(`assets/${worker}.worker-`) && path.endsWith('.js'))) {
      throw new Error(`frontend: missing Monaco ${worker} worker in ${frontend}`);
    }
  }
}

function safeFile(root: string, path: string): string {
  if (isAbsolute(path) || path.split(/[\\/]/).includes('..')) throw new Error(`invalid asset manifest path: ${path}`);
  return join(root, path);
}

function verifyFiles(root: string, files: Identity[], label: string): void {
  for (const file of files) verifyFile(safeFile(root, file.path), file.sha256, label);
}

function verifyInventory(root: string, files: Identity[], manifest: string, label: string, required: string[]): void {
  verifyFiles(root, files, label);
  const expected = new Set(files.map((file) => file.path));
  expected.add(manifest);
  for (const file of filesIn(root))
    if (!expected.has(relative(root, file))) throw new Error(`unlisted ${label}: ${file}`);
  for (const path of required) if (!expected.has(path)) throw new Error(`missing ${label}: ${join(root, path)}`);
}

function validateOutputLocation(input: StageInput): void {
  const roots = [
    input.frontend,
    input.gateway,
    ...runtimeLock.archives.map((archive) => join(input.sidecars, archive.id)),
  ];
  const output = physicalLocation(input.output);
  for (const source of roots) {
    const path = relative(physicalLocation(source), output);
    if (path.split(sep)[0] !== '..' && !isAbsolute(path))
      throw new Error(`staging output overlaps source assets: ${source}`);
  }
}

/** Resolve existing ancestors before appending a new suffix, so an alias cannot hide overlap. */
function physicalLocation(path: string): string {
  let existing = resolve(path);
  const suffix: string[] = [];
  while (!existsSync(existing)) {
    suffix.unshift(basename(existing));
    existing = dirname(existing);
  }
  return join(realpathSync(existing), ...suffix);
}

function validateInputs(input: StageInput): void {
  if (input.target !== runtimeLock.target)
    throw new Error(`unsupported Tier A target: ${input.target}; expected ${runtimeLock.target}`);
  if (existsSync(input.output)) throw new Error(`staging output already exists: ${input.output}`);
  validateOutputLocation(input);
  verifyRuntimes(input.sidecars);
  verifyFont();
  const gateway = JSON.parse(readFileSync(join(input.gateway, 'gateway-build.json'), 'utf8'));
  if (gateway.format !== 'esm' || gateway.entrypoint !== gatewayEntrypoint)
    throw new Error('Gateway build is not the production ESM layout');
  verifyInventory(input.gateway, gateway.files, 'gateway-build.json', 'Gateway build', [
    gatewayEntrypoint,
    `frameworks/${gatewayNativeModule}`,
  ]);
  validateFrontend(input.frontend);
  assertArm64Executable(input.supervisor);
}

function copyRuntimes(input: StageInput, contents: string): void {
  copyFile(join(input.sidecars, 'node/bin/node'), join(contents, 'Helpers/node'));
  copyFile(join(input.sidecars, 'node/LICENSE'), join(contents, 'Resources/durio/licenses/node-LICENSE'));
  const codex = join(contents, 'Helpers/codex');
  for (const file of codexArchive.files) {
    copyFile(join(input.sidecars, 'codex', file.path), join(codex, file.path));
  }
  for (const doc of runtimeLock.documents) copyFile(join(input.sidecars, doc.id, doc.path), join(codex, doc.path));
}

function copyFrontendLicenses(contents: string): void {
  const modules = join(repository, 'apps/desktop/node_modules');
  const packages = ['monaco-editor', '@xterm/xterm', 'react', 'react-dom', '@tauri-apps/api'].map((name) =>
    join(modules, name),
  );
  packages.push(join(dirname(realpathSync(join(modules, 'react-dom'))), 'scheduler'));
  const notices = packages.map((root) => {
    const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
    const licenses = readdirSync(root).filter((name) => /^(licen[sc]e|notice|copying)(\.|$|-)/i.test(name));
    if (!licenses.length) throw new Error(`frontend license text missing for ${pkg.name}`);
    for (const name of licenses)
      copyFile(join(root, name), join(contents, 'Resources/durio/licenses/frontend', pkg.name, name));
    return { name: pkg.name, version: pkg.version, license: pkg.license, files: licenses };
  });
  writeJson(join(contents, 'Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json'), notices);
}

function tauriConfig(input: StageInput): unknown {
  const stage = resolve(input.output);
  return {
    build: { beforeBuildCommand: '', frontendDist: join(stage, 'frontend') },
    bundle: {
      externalBin: [join(stage, 'external-bin/durio-supervisor')],
      macOS: {
        infoPlist: join(repository, 'apps/desktop/src-tauri/Info.plist'),
        entitlements: join(repository, 'apps/desktop/src-tauri/entitlements/host.plist'),
        files: {
          'Helpers/node': join(stage, 'Contents/Helpers/node'),
          'Helpers/codex': join(stage, 'Contents/Helpers/codex'),
          'Resources/durio': join(stage, 'Contents/Resources/durio'),
          'Frameworks/durio': join(stage, 'Contents/Frameworks/durio'),
        },
      },
    },
  };
}

/** Creates an unsigned resource candidate atomically. Signing is a separate, explicitly authorized action. */
export function stageResources(
  input: StageInput,
  publish: (source: string, target: string) => void = renameSync,
): void {
  validateInputs(input);
  mkdirSync(dirname(input.output), { recursive: true });
  const work = mkdtempSync(join(dirname(input.output), '.tier-a-stage-'));
  try {
    const contents = join(work, 'Contents');
    copyRuntimes(input, contents);
    copyFrontendLicenses(contents);
    copyDirectory(join(input.gateway, 'gateway'), join(contents, 'Resources/durio/gateway'));
    copyDirectory(join(input.gateway, 'frameworks'), join(contents, 'Frameworks'));
    copyDirectory(input.frontend, join(work, 'frontend'));
    copyFile(input.supervisor, join(work, `external-bin/durio-supervisor-${input.target}`));
    writeJson(join(contents, 'Resources/durio/runtime-sources.json'), runtimeLock);
    copyFile(join(input.gateway, 'gateway-build.json'), join(contents, 'Resources/durio/gateway-build.json'));
    writeJson(join(work, 'tauri.tier-a.json'), tauriConfig(input));
    writeJson(join(work, 'resource-manifest.json'), {
      schemaVersion: 1,
      target: input.target,
      signing: 'unsigned resources; no application executable',
      files: inventory(work),
    });
    publish(work, input.output);
  } catch (error) {
    discardTemporary(work, error);
    throw error;
  }
}

export function verifyStaged(output: string): void {
  const manifest = JSON.parse(readFileSync(join(output, 'resource-manifest.json'), 'utf8'));
  if (manifest.schemaVersion !== 1) throw new Error(`unsupported resource manifest schema: ${manifest.schemaVersion}`);
  verifyInventory(output, manifest.files, 'resource-manifest.json', 'staged resource', requiredStagedFiles);
  validateFrontend(join(output, 'frontend'));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  try {
    const { values } = parseArgs({
      options: {
        target: { type: 'string' },
        sidecars: { type: 'string', default: join(repository, 'apps/desktop/sidecars') },
        gateway: { type: 'string' },
        frontend: { type: 'string', default: join(repository, 'apps/desktop/dist') },
        supervisor: { type: 'string' },
        output: { type: 'string' },
        verify: { type: 'string' },
      },
    });
    if (values.verify) verifyStaged(resolve(values.verify));
    else {
      for (const key of ['target', 'gateway', 'supervisor', 'output'] as const)
        if (!values[key]) throw new Error(`missing --${key}`);
      stageResources({
        target: values.target!,
        sidecars: resolve(values.sidecars),
        gateway: resolve(values.gateway!),
        frontend: resolve(values.frontend),
        supervisor: resolve(values.supervisor!),
        output: resolve(values.output!),
      });
    }
    console.log('Tier A resource verification passed');
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
