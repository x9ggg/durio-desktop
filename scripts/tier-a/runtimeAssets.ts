import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
} from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { discardTemporary, sha256, writeJson } from './files.ts';
export { sha256 } from './files.ts';

type LockedFile = { entry: string; path: string; sha256: string; executable: boolean };
type Archive = {
  id: string;
  label: string;
  version: string;
  url: string;
  source: string;
  sha256: string;
  files: LockedFile[];
};
type Document = { id: string; label: string; url: string; path: string; sha256: string };
export type RuntimeCatalog = { schemaVersion: number; target: string; archives: Archive[]; documents: Document[] };
export type AssetTransport = { downloadTo(url: string, path: string): void };
type AssetSource = { catalog: RuntimeCatalog; transport: AssetTransport };
export const repository = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const runtimeLock = JSON.parse(
  readFileSync(new URL('./runtime-lock.json', import.meta.url), 'utf8'),
) as RuntimeCatalog & {
  font: { path: string; sha256: string; licensePath: string; licenseSha256: string };
};

/** Only pinned regular files qualify; never run a cached executable to establish its identity. */
export function verifyFile(path: string, expected: string, label: string): void {
  if (!existsSync(path)) throw new Error(`${label}: missing asset ${path}`);
  if (!lstatSync(path).isFile()) throw new Error(`${label}: asset is not a regular file: ${path}`);
  const actual = sha256(readFileSync(path));
  if (actual !== expected)
    throw new Error(`${label}: sha256 mismatch for ${path}; expected ${expected}, got ${actual}`);
}

function verifyArchive(sidecars: string, archive: Archive): void {
  const root = join(sidecars, archive.id);
  for (const file of archive.files) {
    const path = join(root, file.path);
    verifyFile(path, file.sha256, archive.label);
    if (relative(realpathSync(sidecars), realpathSync(path)).startsWith('..'))
      throw new Error(`${archive.label}: asset escapes sidecars: ${path}`);
    if (file.executable && !(lstatSync(path).mode & 0o111))
      throw new Error(`${archive.label}: asset is not executable: ${path}`);
  }
}

export function verifyRuntimes(sidecars: string, only?: string, catalog: RuntimeCatalog = runtimeLock): void {
  for (const archive of selectedArchives(only, catalog)) verifyArchive(sidecars, archive);
  for (const doc of selectedDocuments(only, catalog))
    verifyFile(join(sidecars, doc.id, doc.path), doc.sha256, doc.label);
}

function selectedArchives(only: string | undefined, catalog: RuntimeCatalog): Archive[] {
  if (only && !catalog.archives.some((archive) => archive.id === only)) throw new Error(`unknown runtime: ${only}`);
  return catalog.archives.filter((archive) => !only || archive.id === only);
}

function selectedDocuments(only: string | undefined, catalog: RuntimeCatalog): Document[] {
  return catalog.documents.filter((doc) => !only || doc.id === only);
}

/** Downloads do not read curl configuration or execute installer scripts. */
function downloadHttps(url: string, path: string): void {
  execFileSync(
    '/usr/bin/curl',
    [
      '--disable',
      '--fail',
      '--silent',
      '--show-error',
      '--location',
      '--proto',
      '=https',
      '--max-time',
      '240',
      url,
      '--output',
      path,
    ],
    { stdio: 'pipe' },
  );
}

const officialTransport: AssetTransport = { downloadTo: downloadHttps };

function download(url: string, path: string, expected: string, label: string, transport: AssetTransport): void {
  transport.downloadTo(url, path);
  verifyFile(path, expected, label);
}

function copyExtracted(work: string, incoming: string, file: LockedFile): void {
  const source = join(work, file.entry);
  verifyFile(source, file.sha256, 'extracted runtime');
  const target = join(incoming, file.path);
  mkdirSync(dirname(target), { recursive: true });
  copyFileSync(source, target);
  chmodSync(target, file.executable ? 0o755 : 0o644);
}

function withRuntimeWork(directory: string, run: (work: string) => void): void {
  const work = mkdtempSync(join(directory, '.download-'));
  try {
    run(work);
  } catch (error) {
    discardTemporary(work, error);
    throw error;
  }
  discardTemporary(work);
}

function installArchive(sidecars: string, archive: Archive, transport: AssetTransport): void {
  withRuntimeWork(sidecars, (work) => {
    const tarball = join(work, 'archive.tar.gz');
    download(archive.url, tarball, archive.sha256, archive.label, transport);
    execFileSync('/usr/bin/tar', ['-xzf', tarball, '-C', work, ...archive.files.map((file) => file.entry)], {
      stdio: 'pipe',
    });
    const incoming = join(work, 'incoming');
    for (const file of archive.files) copyExtracted(work, incoming, file);
    const target = join(sidecars, archive.id);
    rmSync(target, { recursive: true, force: true });
    renameSync(incoming, target);
  });
}

function publishFile(path: string, write: (incoming: string) => void): void {
  withRuntimeWork(dirname(path), (work) => {
    const incoming = join(work, basename(path));
    write(incoming);
    renameSync(incoming, path);
  });
}

function ensureArchive(sidecars: string, archive: Archive, transport: AssetTransport): void {
  try {
    verifyArchive(sidecars, archive);
  } catch {
    installArchive(sidecars, archive, transport);
  }
}

function ensureDocument(sidecars: string, doc: Document, transport: AssetTransport): void {
  const path = join(sidecars, doc.id, doc.path);
  try {
    verifyFile(path, doc.sha256, doc.label);
  } catch {
    publishFile(path, (incoming) => download(doc.url, incoming, doc.sha256, doc.label, transport));
  }
}

/** The CLI always uses the official lock/HTTPS transport; the library also supports controlled build fixtures. */
export function fetchRuntimes(sidecars: string, only?: string, source: Partial<AssetSource> = {}): void {
  const { catalog = runtimeLock, transport = officialTransport } = source;
  mkdirSync(sidecars, { recursive: true });
  ensureArchives(sidecars, only, catalog, transport);
  ensureDocuments(sidecars, only, catalog, transport);
  verifyRuntimes(sidecars, only, catalog);
  publishFile(join(sidecars, 'runtime-provenance.json'), (incoming) =>
    writeJson(incoming, {
      schemaVersion: catalog.schemaVersion,
      target: catalog.target,
      archives: selectedArchives(only, catalog),
      documents: selectedDocuments(only, catalog),
    }),
  );
}

function ensureArchives(
  sidecars: string,
  only: string | undefined,
  catalog: RuntimeCatalog,
  transport: AssetTransport,
): void {
  for (const archive of selectedArchives(only, catalog)) ensureArchive(sidecars, archive, transport);
}

function ensureDocuments(
  sidecars: string,
  only: string | undefined,
  catalog: RuntimeCatalog,
  transport: AssetTransport,
): void {
  for (const doc of selectedDocuments(only, catalog)) ensureDocument(sidecars, doc, transport);
}

export function verifyFont(root = repository): void {
  const font = runtimeLock.font;
  verifyFile(join(root, font.path), font.sha256, 'Geist Mono');
  verifyFile(join(root, font.licensePath), font.licenseSha256, 'Geist Mono OFL');
}
