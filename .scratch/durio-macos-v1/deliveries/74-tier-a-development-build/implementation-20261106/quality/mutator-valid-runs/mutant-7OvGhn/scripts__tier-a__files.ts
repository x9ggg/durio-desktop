import { constants, copyFileSync, lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { sha256 } from './runtimeAssets.ts';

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
