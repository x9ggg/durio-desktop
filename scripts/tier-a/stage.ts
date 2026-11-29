import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  renameSync,
  symlinkSync,
} from 'node:fs';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { copyFile, discardTemporary, filesIn, inventory, writeJson, type Identity } from './files.ts';
import { packageLegalFiles, repository, runtimeLock, verifyFile, verifyFont, verifyRuntimes } from './runtimeAssets.ts';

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
const runtimeSources = 'Contents/Resources/durio/runtime-sources.json';
const stagedRuntimes = [
  ...runtimeLock.archives.flatMap((archive) =>
    archive.files.map((file) => ({ ...file, id: archive.id, label: archive.label })),
  ),
  ...runtimeLock.documents.map((document) => ({ ...document, executable: false })),
].map(({ id, path, sha256, executable, label }) => ({
  source: `${id}/${path}`,
  staged: stagedRuntimePath(id, path, executable),
  sha256,
  executable,
  label,
}));
const codexManifest = `vendor/${runtimeLock.target}/codex-package.json`;
/** Codex finds `codex-path/rg` through the manifest beside `bin/`, but codesign allows only code in Helpers. */
const codexManifestLink = `Contents/Helpers/codex/${codexManifest}`;
const codexManifestTarget = relative(dirname(codexManifestLink), stagedRuntimePath('codex', codexManifest, false));
const requiredStagedFiles = [
  ...stagedRuntimes.map((file) => file.staged),
  `Contents/Resources/durio/${gatewayEntrypoint}`,
  `Contents/Frameworks/${gatewayNativeModule}`,
  'Contents/Resources/durio/gateway-build.json',
  runtimeSources,
  'Contents/Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json',
  `external-bin/durio-supervisor-${runtimeLock.target}`,
  'frontend/index.html',
  'tauri.tier-a.json',
];

function stagedRuntimePath(id: string, path: string, executable: boolean): string {
  if (id === 'codex') return `Contents/${executable ? 'Helpers' : 'Resources/durio'}/codex/${path}`;
  if (path === 'bin/node') return 'Contents/Helpers/node';
  return 'Contents/Resources/durio/licenses/node-LICENSE';
}

function copyDirectory(source: string, target: string): void {
  for (const file of filesIn(source)) copyFile(file, join(target, relative(source, file)));
}

function assertArm64Executable(path: string, label: string): void {
  const bytes = readFileSync(path);
  if (
    bytes.length < 32 ||
    bytes.readUInt32LE(0) !== 0xfeedfacf ||
    bytes.readUInt32LE(4) !== 0x0100000c ||
    bytes.readUInt32LE(12) !== 2
  ) {
    throw new Error(`${label} is not an arm64 Mach-O executable: ${path}`);
  }
}

function validateFrontend(frontend: string): void {
  const paths = filesIn(frontend).map((path) => relative(frontend, path));
  if (!paths.includes('index.html')) throw new Error(`frontend: missing asset index.html in ${frontend}`);
  const html = readFileSync(join(frontend, 'index.html'), 'utf8');
  for (const path of frontendEntryAssets(html)) {
    if (!paths.includes(path)) throw new Error(`frontend: missing asset ${join(frontend, path)}`);
  }
  verifyFile(join(frontend, 'fonts/GeistMono-Variable.woff2'), runtimeLock.font.sha256, 'frontend Geist Mono');
  verifyFile(join(frontend, 'fonts/OFL.txt'), runtimeLock.font.licenseSha256, 'frontend Geist Mono OFL');
  for (const worker of ['editor', 'css', 'html', 'json', 'ts']) {
    if (!paths.some((path) => path.startsWith(`assets/${worker}.worker-`) && path.endsWith('.js'))) {
      throw new Error(`frontend: missing Monaco ${worker} worker in ${frontend}`);
    }
  }
}

/** Vite emits external module scripts, stylesheets and modulepreloads in index.html. */
function frontendEntryAssets(html: string): string[] {
  const markup = html.replace(/<!--[\s\S]*?-->/g, '');
  const tags = /<(script|link)\s+((?:"[^"]*"|'[^']*'|[^"'<>])*)>/gi;
  const scripts: string[] = [];
  const links: string[] = [];
  for (const [, name = '', attributes = ''] of markup.matchAll(tags)) {
    const attrs = htmlAttributes(attributes);
    if (name.toLowerCase() === 'script') {
      if (attrs.get('type')?.toLowerCase() !== 'module') continue;
      scripts.push(frontendAssetPath(attrs.get('src')));
    } else {
      const rel = attrs.get('rel')?.toLowerCase();
      if (rel === 'stylesheet' || rel === 'modulepreload') links.push(frontendAssetPath(attrs.get('href')));
    }
  }
  if (!scripts.length) throw new Error('frontend: index.html has no external module entrypoint');
  return [...scripts, ...links];
}

function htmlAttributes(attributes: string): Map<string, string> {
  const matches = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
  return new Map(
    [...attributes.matchAll(matches)]
      .reverse()
      .map(([, name = '', double, single, plain]) => [name.toLowerCase(), double || single || plain || '']),
  );
}

function frontendAssetPath(reference: string | undefined): string {
  const origin = 'https://durio.invalid';
  const path = reference?.trim() || '';
  const url = new URL(path, origin);
  if (URL.canParse(path) || path.startsWith('//') || url.origin !== origin || url.pathname === '/')
    throw new Error(`frontend: invalid local entry asset ${reference || '(missing reference)'}`);
  return decodeURIComponent(url.pathname.slice(1));
}

function safeFile(root: string, path: string): string {
  if (isAbsolute(path) || path.split(/[\\/]/).includes('..')) throw new Error(`invalid asset manifest path: ${path}`);
  return join(root, path);
}

function verifyLink(path: string, target: string, label: string): void {
  const stat = lstatSync(path, { throwIfNoEntry: false });
  if (!stat) throw new Error(`${label}: missing asset ${path}`);
  if (!stat.isSymbolicLink() || readlinkSync(path) !== target)
    throw new Error(`${label}: link target mismatch for ${path}; expected ${target}`);
}

function verifyFiles(root: string, files: Identity[], label: string, link?: string): void {
  for (const file of files) {
    const path = safeFile(root, file.path);
    if (!('link' in file)) verifyFile(path, file.sha256, label);
    else if (file.path !== link) throw new Error(`${label}: unexpected link ${path}`);
    else verifyLink(path, file.link, label);
  }
}

/** Manifest JSON is outside data: each entry is exactly a file digest or exactly a link. */
function parseIdentity(entry: { path?: unknown; sha256?: unknown; link?: unknown }, manifest: string): Identity {
  const { path, sha256, link } = entry;
  if (typeof path === 'string' && typeof sha256 === 'string' && link === undefined) return { path, sha256 };
  if (typeof path === 'string' && typeof link === 'string' && sha256 === undefined) return { path, link };
  throw new Error(`invalid ${manifest} entry: ${JSON.stringify(entry)}`);
}

function verifyInventory(
  root: string,
  entries: { path?: unknown; sha256?: unknown; link?: unknown }[],
  manifest: string,
  label: string,
  required: string[],
  link?: string,
): Map<string, string> {
  const files = entries.map((entry) => parseIdentity(entry, manifest));
  verifyFiles(root, files, label, link);
  const expected = new Map(files.map((file) => [file.path, 'link' in file ? file.link : file.sha256]));
  for (const file of filesIn(root, link)) {
    const path = relative(root, file);
    if (path !== manifest && !expected.has(path)) throw new Error(`unlisted ${label}: ${file}`);
  }
  for (const path of required) if (!expected.has(path)) throw new Error(`missing ${label}: ${join(root, path)}`);
  return expected;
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
  assertArm64Executable(input.supervisor, 'supervisor');
}

function verifyStagedRuntimes(output: string, checked: Map<string, string>): void {
  for (const file of stagedRuntimes) {
    const path = join(output, file.staged);
    // The inventory has already verified these digests against the files on disk.
    if (checked.get(file.staged) !== file.sha256)
      throw new Error(`${file.label}: sha256 mismatch for ${path}; expected pinned digest ${file.sha256}`);
    if (file.executable && !(lstatSync(path).mode & 0o111))
      throw new Error(`${file.label}: asset is not executable: ${path}`);
  }
  verifyLink(join(output, codexManifestLink), codexManifestTarget, 'Codex package manifest link');
  const sources = JSON.parse(readFileSync(join(output, runtimeSources), 'utf8'));
  if (JSON.stringify(sources) !== JSON.stringify(runtimeLock))
    throw new Error('staged runtime provenance differs from runtime-lock.json');
}

function resolveDependency(fromDir: string, name: string): string | undefined {
  let current = fromDir;
  while (true) {
    const candidate = join(current, 'node_modules', name, 'package.json');
    if (existsSync(candidate)) return dirname(realpathSync(candidate));
    const parent = dirname(current);
    if (parent === current) return undefined;
    current = parent;
  }
}

export function frontendRuntimePackages(desktopRoot = join(repository, 'apps/desktop')): string[] {
  const seen = new Map<string, string>();
  const visitedWorkspaces = new Set<string>();
  const visit = (packageDir: string, includeWorkspaceDeps: boolean): void => {
    const manifest = JSON.parse(readFileSync(join(packageDir, 'package.json'), 'utf8')) as {
      dependencies?: Record<string, string>;
      optionalDependencies?: Record<string, string>;
    };
    for (const [name, spec] of Object.entries(manifest.dependencies ?? {})) {
      if (spec.startsWith('workspace:')) {
        if (includeWorkspaceDeps) {
          const wsRoot = resolveDependency(packageDir, name);
          if (!wsRoot) throw new Error(`frontend dependency missing: ${name}`);
          if (visitedWorkspaces.has(wsRoot)) continue;
          visitedWorkspaces.add(wsRoot);
          visit(wsRoot, true);
        }
        continue;
      }
      const resolved = resolveDependency(packageDir, name);
      if (!resolved) throw new Error(`frontend dependency missing: ${name} (from ${packageDir})`);
      if (seen.has(resolved)) continue;
      seen.set(resolved, name);
      visit(resolved, false);
    }
    for (const name of Object.keys(manifest.optionalDependencies ?? {})) {
      const resolved = resolveDependency(packageDir, name);
      if (!resolved || seen.has(resolved)) continue;
      seen.set(resolved, name);
      visit(resolved, false);
    }
  };
  const rootDir = realpathSync(desktopRoot);
  visitedWorkspaces.add(rootDir);
  visit(rootDir, true);
  return [...seen.keys()].sort((a, b) => seen.get(a)!.localeCompare(seen.get(b)!));
}

export function copyFrontendLicenses(contents: string, desktopRoot = join(repository, 'apps/desktop')): void {
  const notices = frontendRuntimePackages(desktopRoot).map((root) => {
    const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
    const { primary, all } = packageLegalFiles(root);
    if (!primary.length && !all.some((name) => /^licen[sc]es?\//i.test(name)))
      throw new Error(`frontend license text missing for ${pkg.name}`);
    for (const name of all)
      copyFile(join(root, name), join(contents, 'Resources/durio/licenses/frontend', pkg.name, name));
    return { name: pkg.name, version: pkg.version, license: pkg.license, files: all };
  });
  writeJson(join(contents, 'Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json'), notices);
}

function verifyFrontendLicenses(output: string, checked: Map<string, string>): void {
  const indexPath = join(output, 'Contents/Resources/durio/licenses/frontend/THIRD-PARTY-NOTICES.json');
  const notices = JSON.parse(readFileSync(indexPath, 'utf8')) as { name?: unknown; files?: unknown }[];
  if (!Array.isArray(notices) || !notices.length)
    throw new Error(`staged frontend notices missing entries: ${indexPath}`);
  for (const entry of notices) {
    if (
      !entry ||
      typeof entry !== 'object' ||
      typeof entry.name !== 'string' ||
      !Array.isArray(entry.files) ||
      !entry.files.length
    )
      throw new Error(`invalid frontend notice entry: ${JSON.stringify(entry)}`);
    for (const file of entry.files) {
      if (typeof file !== 'string') throw new Error(`invalid frontend notice file: ${JSON.stringify(entry)}`);
      const stagedPath = `Contents/Resources/durio/licenses/frontend/${entry.name}/${file}`;
      if (!checked.has(stagedPath)) throw new Error(`missing staged frontend license: ${join(output, stagedPath)}`);
    }
  }
}

function tauriConfig(output: string): unknown {
  const stage = resolve(output);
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
    for (const file of stagedRuntimes) copyFile(join(input.sidecars, file.source), join(work, file.staged));
    symlinkSync(codexManifestTarget, join(work, codexManifestLink));
    copyFrontendLicenses(contents);
    copyDirectory(join(input.gateway, 'gateway'), join(contents, 'Resources/durio/gateway'));
    copyDirectory(join(input.gateway, 'frameworks'), join(contents, 'Frameworks'));
    copyDirectory(input.frontend, join(work, 'frontend'));
    copyFile(input.supervisor, join(work, `external-bin/durio-supervisor-${input.target}`));
    writeJson(join(work, runtimeSources), runtimeLock);
    copyFile(join(input.gateway, 'gateway-build.json'), join(contents, 'Resources/durio/gateway-build.json'));
    writeJson(join(work, 'tauri.tier-a.json'), tauriConfig(input.output));
    writeJson(join(work, 'resource-manifest.json'), {
      schemaVersion: 1,
      target: input.target,
      signing: 'unsigned resources; no application executable',
      files: inventory(work, codexManifestLink),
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
  const checked = verifyInventory(
    output,
    manifest.files,
    'resource-manifest.json',
    'staged resource',
    requiredStagedFiles,
    codexManifestLink,
  );
  verifyStagedRuntimes(output, checked);
  verifyFrontendLicenses(output, checked);
  // codesign seals the outer app only when Helpers holds nothing but code.
  for (const path of filesIn(join(output, 'Contents/Helpers'), relative('Contents/Helpers', codexManifestLink)))
    if (path !== join(output, codexManifestLink)) assertArm64Executable(path, 'Helpers code');
  const configPath = join(output, 'tauri.tier-a.json');
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  if (!isDeepStrictEqual(config, tauriConfig(output)))
    throw new Error(`staged Tauri configuration differs from the unsigned bundle layout: ${configPath}`);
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
