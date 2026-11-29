import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  renameSync,
} from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { discardTemporary, filesIn, sha256, writeJson } from './files.ts';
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
type AssetSource = { catalog: RuntimeCatalog; transport: AssetTransport; rename?: typeof renameSync };
type Provenance = { schemaVersion: number; target: string; archives: Archive[]; documents: Document[] };

const PRIMARY_LICENSE_FILE = /^(licen[sc]e|copying|copyright(?:[-_ ]?notice)?)(\.|$|-)/i;
const NOTICE_FILE = /^(notice|third[-_ ]?party[-_ ]?notices?(?:text)?)(\.|$|-)/i;
const LEGAL_DIRECTORY = /^(licen[sc]es?|notices?)$/i;

/** Collect package-root license/notice files and nested LICENSES/NOTICE directory files once for all Tier A bundlers. */
export function packageLegalFiles(root: string): { primary: string[]; all: string[] } {
  const primary: string[] = [];
  const all: string[] = [];
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    const name = entry.name;
    const full = join(root, name);
    if (entry.isDirectory()) {
      if (LEGAL_DIRECTORY.test(name)) {
        for (const nested of filesIn(full)) {
          all.push(relative(root, nested).split('\\').join('/'));
        }
      }
      continue;
    }
    const isPrimary = PRIMARY_LICENSE_FILE.test(name);
    const isNotice = NOTICE_FILE.test(name);
    if (!isPrimary && !isNotice) continue;
    if (!entry.isFile()) throw new Error(`asset is not a regular file: ${full}`);
    if (isPrimary) primary.push(name);
    all.push(name);
  }
  primary.sort();
  all.sort();
  return { primary, all };
}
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

function replaceDirectoryAtomically(
  sidecars: string,
  incoming: string,
  target: string,
  id: string,
  rename: typeof renameSync,
): void {
  const existing = lstatSync(target, { throwIfNoEntry: false });
  if (!existing) {
    rename(incoming, target);
    return;
  }
  const backupRoot = mkdtempSync(join(sidecars, '.backup-'));
  const backup = join(backupRoot, id);
  let movedOriginal = false;
  let publishedNew = false;
  try {
    rename(target, backup);
    movedOriginal = true;
    rename(incoming, target);
    publishedNew = true;
  } catch (error) {
    if (movedOriginal && !publishedNew) {
      try {
        rename(backup, target);
      } catch (rollback) {
        const first = error instanceof Error ? error.message : String(error);
        const second = rollback instanceof Error ? rollback.message : String(rollback);
        throw new Error(`${first}; rollback failed for ${target}: ${second}`, { cause: error });
      }
    }
    discardTemporary(backupRoot, error);
    throw error;
  }
  discardTemporary(backupRoot);
}

function installArchive(
  sidecars: string,
  archive: Archive,
  transport: AssetTransport,
  rename: typeof renameSync,
): void {
  withRuntimeWork(sidecars, (work) => {
    const tarball = join(work, 'archive.tar.gz');
    download(archive.url, tarball, archive.sha256, archive.label, transport);
    execFileSync('/usr/bin/tar', ['-xzf', tarball, '-C', work, ...archive.files.map((file) => file.entry)], {
      stdio: 'pipe',
    });
    const incoming = join(work, 'incoming');
    for (const file of archive.files) copyExtracted(work, incoming, file);
    const target = join(sidecars, archive.id);
    replaceDirectoryAtomically(sidecars, incoming, target, archive.id, rename);
  });
}

function publishFile(path: string, write: (incoming: string) => void): void {
  withRuntimeWork(dirname(path), (work) => {
    const incoming = join(work, basename(path));
    write(incoming);
    renameSync(incoming, path);
  });
}

function ensureArchive(sidecars: string, archive: Archive, transport: AssetTransport, rename: typeof renameSync): void {
  try {
    verifyArchive(sidecars, archive);
  } catch {
    installArchive(sidecars, archive, transport, rename);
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

function readExistingProvenance(path: string, catalog: RuntimeCatalog): Provenance | undefined {
  const stat = lstatSync(path, { throwIfNoEntry: false });
  if (!stat || !stat.isFile()) return undefined;
  const parsed = JSON.parse(readFileSync(path, 'utf8')) as Partial<Provenance>;
  if (
    typeof parsed !== 'object' ||
    parsed === null ||
    parsed.schemaVersion !== catalog.schemaVersion ||
    parsed.target !== catalog.target ||
    !Array.isArray(parsed.archives) ||
    !Array.isArray(parsed.documents) ||
    !parsed.archives.every((item) => item && typeof item.id === 'string') ||
    !parsed.documents.every((item) => item && typeof item.id === 'string' && typeof item.path === 'string')
  ) {
    throw new Error(`incompatible runtime provenance at ${path}`);
  }
  return parsed as Provenance;
}

function mergeEntries<T extends { id: string }>(
  existing: T[],
  updated: T[],
  only: string,
  catalogOrder: T[],
  keyOf: (entry: T) => string,
): T[] {
  const order = new Map<string, number>();
  catalogOrder.forEach((entry, index) => {
    const key = keyOf(entry);
    if (!order.has(key)) order.set(key, index);
  });
  const merged = [...existing.filter((entry) => entry.id !== only), ...updated];
  return merged.sort((a, b) => {
    const ak = keyOf(a);
    const bk = keyOf(b);
    const ai = order.get(ak) ?? Number.MAX_SAFE_INTEGER;
    const bi = order.get(bk) ?? Number.MAX_SAFE_INTEGER;
    return ai !== bi ? ai - bi : ak.localeCompare(bk);
  });
}

function mergeProvenance(sidecars: string, only: string | undefined, catalog: RuntimeCatalog): Provenance {
  const archives = selectedArchives(only, catalog);
  const documents = selectedDocuments(only, catalog);
  if (!only) {
    return { schemaVersion: catalog.schemaVersion, target: catalog.target, archives, documents };
  }
  const existing = readExistingProvenance(join(sidecars, 'runtime-provenance.json'), catalog);
  if (!existing) {
    return { schemaVersion: catalog.schemaVersion, target: catalog.target, archives, documents };
  }
  return {
    schemaVersion: catalog.schemaVersion,
    target: catalog.target,
    archives: mergeEntries(existing.archives, archives, only, catalog.archives, (item) => item.id),
    documents: mergeEntries(
      existing.documents,
      documents,
      only,
      catalog.documents,
      (item) => `${item.id}\0${item.path}`,
    ),
  };
}

/** The CLI always uses the official lock/HTTPS transport; the library also supports controlled build fixtures. */
export function fetchRuntimes(sidecars: string, only?: string, source: Partial<AssetSource> = {}): void {
  const { catalog = runtimeLock, transport = officialTransport, rename = renameSync } = source;
  mkdirSync(sidecars, { recursive: true });
  ensureArchives(sidecars, only, catalog, transport, rename);
  ensureDocuments(sidecars, only, catalog, transport);
  verifyRuntimes(sidecars, only, catalog);
  const provenance = mergeProvenance(sidecars, only, catalog);
  publishFile(join(sidecars, 'runtime-provenance.json'), (incoming) => writeJson(incoming, provenance));
}

function ensureArchives(
  sidecars: string,
  only: string | undefined,
  catalog: RuntimeCatalog,
  transport: AssetTransport,
  rename: typeof renameSync,
): void {
  for (const archive of selectedArchives(only, catalog)) ensureArchive(sidecars, archive, transport, rename);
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
