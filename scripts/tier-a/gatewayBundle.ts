import { readFileSync, readdirSync, existsSync, mkdirSync, mkdtempSync, realpathSync } from 'node:fs';
import { isBuiltin } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { build, type Plugin, type Metafile } from 'esbuild';
import { copyFile, discardTemporary, filesIn, inventory, writeJson } from './files.ts';
import { packageLegalFiles, repository, sha256, verifyFile } from './runtimeAssets.ts';

const gatewayRoot = join(repository, 'packages/gateway');
const piRoot = realpathSync(join(gatewayRoot, 'node_modules/@earendil-works/pi-coding-agent'));
// These modules resolve runtime code/WASM relative to their own package, rather than esbuild's module graph.
const EXTERNAL_PACKAGES = ['@silvia-odwyer/photon-node', 'quickjs-wasi', 'jiti'];
// Upstream debug/ws wrap these optional imports in try/catch; the pinned install has none of them.
const ABSENT_OPTIONAL_PACKAGES = ['supports-color', 'bufferutil', 'utf-8-validate'];
type Package = { root: string; name: string; version: string; license?: string };
type LicenseSource = { packages: string[]; file: string; source: string; sha256: string };
const licenseRoot = join(repository, 'scripts/tier-a/licenses');
const licenseSources = JSON.parse(readFileSync(join(licenseRoot, 'sources.json'), 'utf8')) as LicenseSource[];

function piDependency(name: string): Package {
  return packageAt(join(resolve(piRoot, '../..'), name, 'package.json'));
}

function packageAt(path: string): Package {
  let root = dirname(path);
  while (true) {
    const manifest = join(root, 'package.json');
    if (existsSync(manifest)) {
      const pkg = JSON.parse(readFileSync(manifest, 'utf8'));
      if (typeof pkg.name === 'string') {
        if (typeof pkg.version !== 'string') throw new Error(`package version missing in ${manifest}`);
        return { root, name: pkg.name, version: pkg.version, license: pkg.license };
      }
    }
    const parent = dirname(root);
    if (parent === root) throw new Error(`package metadata missing for ${path}`);
    root = parent;
  }
}

function runtimeModuleUrl(pkg: Package, path: string): string {
  const destination = `../node_modules/${pkg.name}/${relative(pkg.root, path).split('\\').join('/')}`;
  return `new URL(${JSON.stringify(destination)}, import.meta.url).href`;
}

/** Preserve package-relative metadata/assets after JS has moved into a single ESM bundle. */
function assetPaths(): Plugin {
  return {
    name: 'durio-package-assets',
    setup(builder) {
      builder.onLoad({ filter: /node_modules\/.*\.js$/ }, ({ path }) => {
        if (path.endsWith('/pi-tui/dist/native-module-path.js'))
          return {
            contents:
              "import { fileURLToPath } from 'node:url'; export function getNativeModuleCandidates() { return [fileURLToPath(new URL('../../../../Frameworks/durio/pi-tui/darwin-platform.node', import.meta.url))]; }",
            loader: 'js',
          };
        const contents = readFileSync(path, 'utf8');
        if (!contents.includes('import.meta.url')) return undefined;
        return {
          contents: contents.replaceAll('import.meta.url', runtimeModuleUrl(packageAt(path), path)),
          loader: 'js',
        };
      });
    },
  };
}

function copyRuntimePackage(pkg: Package, output: string): void {
  for (const path of filesInPackage(pkg.root)) {
    if (/\.(?:map|d\.ts)$/.test(path)) continue;
    copyFile(path, join(output, 'node_modules', pkg.name, relative(pkg.root, path)));
  }
}

function filesInPackage(root: string): string[] {
  return readdirSync(root, { withFileTypes: true })
    .filter((item) => item.name !== 'node_modules')
    .flatMap((item) => {
      const path = join(root, item.name);
      return item.isDirectory() ? filesIn(path) : [path];
    });
}

function packagesIn(meta: Metafile): Package[] {
  const packages = new Map<string, Package>();
  for (const path of Object.keys(meta.inputs)) {
    if (!path.includes('node_modules/')) continue;
    const pkg = packageAt(resolve(repository, path));
    packages.set(pkg.root, pkg);
  }
  return [...packages.values()].sort((a, b) => a.name.localeCompare(b.name));
}

function copyMetadata(pkg: Package, output: string, legal: string): string[] {
  copyFile(join(pkg.root, 'package.json'), join(output, 'node_modules', pkg.name, 'package.json'));
  const { primary, all } = packageLegalFiles(pkg.root);
  const licenses = [...all];
  for (const name of licenses) copyFile(join(pkg.root, name), join(legal, pkg.name, name));
  if (!primary.length) {
    const supplement = licenseSources.find((item) => item.packages.includes(pkg.name));
    if (supplement) {
      const source = join(licenseRoot, supplement.file);
      verifyFile(source, supplement.sha256, `${pkg.name} license`);
      copyFile(source, join(legal, pkg.name, supplement.file));
      licenses.push(supplement.file);
    } else if (!licenses.some((name) => /^licen[sc]es?\//i.test(name))) {
      throw new Error(`license text missing for ${pkg.name}@${pkg.version}`);
    }
  }
  return licenses.sort();
}

function copyPiAssets(pi: Package, output: string): void {
  const dist = join(pi.root, 'dist');
  for (const source of filesIn(dist)) {
    if (/\.(?:js|map|ts)$/.test(source)) continue;
    copyFile(source, join(output, 'node_modules', pi.name, 'dist', relative(dist, source)));
  }
}

function assertExternalImports(meta: Metafile): void {
  const unexpected = new Set<string>();
  const allowedPackages = new Set([...EXTERNAL_PACKAGES, ...ABSENT_OPTIONAL_PACKAGES]);
  for (const file of Object.values(meta.outputs))
    for (const imp of file.imports) {
      if (isBuiltin(imp.path)) continue;
      const segments = imp.path.split('/');
      const packageName = segments.slice(0, imp.path.startsWith('@') ? 2 : 1).join('/');
      if (!allowedPackages.has(packageName)) unexpected.add(imp.path);
    }
  if (unexpected.size) throw new Error(`unbundled Gateway dependencies: ${[...unexpected].join(', ')}`);
}

export async function buildGateway(destination: string, entrypoint = join(gatewayRoot, 'src/main.ts')): Promise<void> {
  if (existsSync(destination)) throw new Error(`Gateway output already exists: ${destination}`);
  const output = join(destination, 'gateway');
  mkdirSync(output, { recursive: true });
  try {
    const result = await build({
      absWorkingDir: repository,
      entryPoints: [entrypoint],
      outfile: join(output, 'dist/main.mjs'),
      bundle: true,
      platform: 'node',
      format: 'esm',
      target: 'node26',
      metafile: true,
      logLevel: 'silent',
      external: EXTERNAL_PACKAGES,
      plugins: [assetPaths()],
      banner: {
        js: "import { createRequire as durioCreateRequire } from 'node:module'; const require = durioCreateRequire(import.meta.url);",
      },
    });
    assertExternalImports(result.metafile);
    copyFile(join(gatewayRoot, 'package.json'), join(output, 'package.json'));
    const packages = packagesIn(result.metafile);
    const notices = packages.map((pkg) => ({
      name: pkg.name,
      version: pkg.version,
      license: pkg.license,
      files: copyMetadata(pkg, output, join(output, 'licenses')),
    }));
    for (const name of EXTERNAL_PACKAGES) {
      const pkg = piDependency(name);
      copyRuntimePackage(pkg, output);
      notices.push({
        name: pkg.name,
        version: pkg.version,
        license: pkg.license,
        files: copyMetadata(pkg, output, join(output, 'licenses')),
      });
    }
    const pi = packageAt(join(piRoot, 'package.json'));
    copyPiAssets(pi, output);
    const tui = piDependency('@earendil-works/pi-tui');
    copyFile(
      join(tui.root, 'native/darwin/prebuilds/darwin-arm64/darwin-platform.node'),
      join(destination, 'frameworks/durio/pi-tui/darwin-platform.node'),
    );
    writeJson(join(output, 'THIRD-PARTY-NOTICES.json'), notices);
    writeJson(join(output, 'licenses/supplemental-sources.json'), licenseSources);
    writeJson(join(destination, 'gateway-build.json'), {
      format: 'esm',
      entrypoint: 'gateway/dist/main.mjs',
      adapterVersion: JSON.parse(readFileSync(join(gatewayRoot, 'package.json'), 'utf8')).version,
      sdkPackage: pi.name,
      sdkVersion: pi.version,
      nodeTarget: 'node26',
      externalPackages: EXTERNAL_PACKAGES,
      absentOptionalPackages: ABSENT_OPTIONAL_PACKAGES,
      lockSha256: sha256(readFileSync(join(repository, 'pnpm-lock.yaml'))),
      files: inventory(destination),
    });
  } catch (error) {
    discardTemporary(destination, error);
    throw error;
  }
}

export async function checkGatewayBuild(entrypoint = join(gatewayRoot, 'src/main.ts')): Promise<void> {
  const work = mkdtempSync(join(tmpdir(), 'durio-gateway-check-'));
  try {
    await buildGateway(join(work, 'bundle'), entrypoint);
  } catch (error) {
    discardTemporary(work, error);
    throw error;
  }
  discardTemporary(work);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const destination = process.argv[2];
  if (!destination || process.argv.length > 3)
    throw new Error('usage: gatewayBundle.ts [--check | NEW_OUTPUT_DIRECTORY]');
  if (destination === '--check') {
    await checkGatewayBuild();
    console.log('Gateway production ESM bundle check passed');
  } else {
    await buildGateway(resolve(destination));
    console.log(`Gateway production ESM bundle: ${resolve(destination)}`);
  }
}
