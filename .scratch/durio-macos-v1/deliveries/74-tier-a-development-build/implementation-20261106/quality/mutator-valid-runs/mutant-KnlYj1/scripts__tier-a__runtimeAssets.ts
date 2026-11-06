import { createHash } from 'node:crypto';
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
  writeFileSync,
} from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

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
export const repository = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const runtimeLock = JSON.parse(readFileSync(new URL('./runtime-lock.json', import.meta.url), 'utf8')) as {
  schemaVersion: number;
  target: string;
  archives: Archive[];
  documents: Document[];
  font: { path: string; sha256: string; licensePath: string; licenseSha256: string };
};

export function sha256(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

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

export function verifyRuntimes(sidecars: string, only?: string): void {
  for (const archive of selectedArchives(only)) verifyArchive(sidecars, archive);
  for (const doc of selectedDocuments(only)) verifyFile(join(sidecars, doc.id, doc.path), doc.sha256, doc.label);
}

function selectedArchives(only?: string): Archive[] {
  if (only && !runtimeLock.archives.some((archive) => archive.id === only)) throw new Error(`unknown runtime: ${only}`);
  return runtimeLock.archives.filter((archive) => !only || archive.id === only);
}

function selectedDocuments(only?: string): Document[] {
  return runtimeLock.documents.filter((doc) => !only && doc.id === only);
}

/** Downloads do not read curl configuration or execute installer scripts. */
function download(url: string, path: string, expected: string, label: string): void {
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

function installArchive(sidecars: string, archive: Archive): void {
  const work = mkdtempSync(join(sidecars, '.download-'));
  try {
    const tarball = join(work, 'archive.tar.gz');
    download(archive.url, tarball, archive.sha256, archive.label);
    execFileSync('/usr/bin/tar', ['-xzf', tarball, '-C', work, ...archive.files.map((file) => file.entry)], {
      stdio: 'pipe',
    });
    const incoming = join(work, 'incoming');
    for (const file of archive.files) copyExtracted(work, incoming, file);
    const target = join(sidecars, archive.id);
    rmSync(target, { recursive: true, force: true });
    renameSync(incoming, target);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function ensureArchive(sidecars: string, archive: Archive): void {
  try {
    verifyArchive(sidecars, archive);
  } catch {
    installArchive(sidecars, archive);
  }
}

function ensureDocument(sidecars: string, doc: Document): void {
  const path = join(sidecars, doc.id, doc.path);
  try {
    verifyFile(path, doc.sha256, doc.label);
  } catch {
    const temporary = `${path}.download`;
    try {
      download(doc.url, temporary, doc.sha256, doc.label);
      renameSync(temporary, path);
    } finally {
      rmSync(temporary, { force: true });
    }
  }
}

export function fetchRuntimes(sidecars: string, only?: string): void {
  mkdirSync(sidecars, { recursive: true });
  ensureArchives(sidecars, only);
  ensureDocuments(sidecars, only);
  verifyRuntimes(sidecars, only);
  writeFileSync(
    join(sidecars, 'runtime-provenance.json'),
    `${JSON.stringify(
      {
        schemaVersion: runtimeLock.schemaVersion,
        target: runtimeLock.target,
        archives: selectedArchives(only),
        documents: selectedDocuments(only),
      },
      null,
      2,
    )}\n`,
  );
}

function ensureArchives(sidecars: string, only?: string): void {
  for (const archive of selectedArchives(only)) ensureArchive(sidecars, archive);
}

function ensureDocuments(sidecars: string, only?: string): void {
  for (const doc of selectedDocuments(only)) ensureDocument(sidecars, doc);
}

export function verifyFont(root = repository): void {
  const font = runtimeLock.font;
  verifyFile(join(root, font.path), font.sha256, 'Geist Mono');
  verifyFile(join(root, font.licensePath), font.licenseSha256, 'Geist Mono OFL');
}
