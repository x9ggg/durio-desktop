import { createHash } from 'node:crypto';
import {
  constants,
  copyFileSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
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

export function filesIn(root: string): string[] {
  return readdirSync(root)
    .sort()
    .flatMap((name) => {
      const path = join(root, name);
      const stat = lstatSync(path);
      if (stat.isDirectory()) return filesIn(path);
      if (!stat.isFile()) throw new Error(`asset is not a regular file: ${path}`);
      return [path];
    });
}

export function copyFile(source: string, target: string): void {
  mkdirSync(dirname(target), { recursive: false });
  copyFileSync(source, target, constants.COPYFILE_FICLONE);
}

export function writeJson(path: string, value: unknown): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

export function inventory(root: string): { path: string; sha256: string }[] {
  return filesIn(root).map((path) => ({ path: relative(root, path), sha256: sha256(readFileSync(path)) }));
}
