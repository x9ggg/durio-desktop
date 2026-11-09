import { createHash } from 'node:crypto';
import {
  constants,
  copyFileSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, relative } from 'node:path';
export function sha256(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Cleanup must never replace the first build/download failure with a less useful filesystem error. */
export function discardTemporary(path: string, original?: unknown): void {
  try {
    rmSync(path, { recursive: true, force: true });
  } catch (cleanup) {
    const hasOriginal = original !== undefined;
    const first = hasOriginal ? `${errorText(original)}; ` : '';
    throw new Error(`${first}cleanup failed for ${path}: ${errorText(cleanup)}`, {
      cause: hasOriginal ? original : cleanup,
    });
  }
}

/** Regular files under `root`; `link` names the one relative path that may instead be a symbolic link. */
export function filesIn(root: string, link?: string): string[] {
  const visit = (directory: string): string[] =>
    readdirSync(directory)
      .sort()
      .flatMap((name) => {
        const path = join(directory, name);
        const stat = lstatSync(path);
        if (stat.isDirectory()) return visit(path);
        if (!stat.isFile() && !(stat.isSymbolicLink() && relative(root, path) === link))
          throw new Error(`asset is not a regular file: ${path}`);
        return [path];
      });
  return visit(root);
}

export function copyFile(source: string, target: string): void {
  mkdirSync(dirname(target), { recursive: true });
  copyFileSync(source, target, constants.COPYFILE_FICLONE);
}

export function writeJson(path: string, value: unknown): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

export type Identity = { path: string; sha256: string } | { path: string; link: string };

export function inventory(root: string, link?: string): Identity[] {
  return filesIn(root, link).map((path) =>
    lstatSync(path).isSymbolicLink()
      ? { path: relative(root, path), link: readlinkSync(path) }
      : { path: relative(root, path), sha256: sha256(readFileSync(path)) },
  );
}
