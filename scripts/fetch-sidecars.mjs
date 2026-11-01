#!/usr/bin/env node
// 拉取随包运行时到 apps/desktop/sidecars/（不入 git）。来源 URL 与 SHA-256 钉在本文件，校验失败即中止（票 21）。
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const NODE = {
  version: 'v26.13.0',
  url: 'https://nodejs.org/dist/v26.13.0/node-v26.13.0-darwin-arm64.tar.gz',
  sha256: 'd38bd5e5a2ddce6bbb5ce45e46e208337da4d51fffe611e567fd32073d6439f6',
};

const sidecars = join(dirname(fileURLToPath(import.meta.url)), '..', 'apps', 'desktop', 'sidecars');
const target = join(sidecars, 'node');
const binary = join(target, 'bin', 'node');

if (existsSync(binary) && execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim() === NODE.version) {
  console.log(`node ${NODE.version} already at ${target}`);
  process.exit(0);
}

const response = await fetch(NODE.url);
if (!response.ok) throw new Error(`download failed: ${response.status} ${NODE.url}`);
const archive = Buffer.from(await response.arrayBuffer());
const actual = createHash('sha256').update(archive).digest('hex');
if (actual !== NODE.sha256) throw new Error(`sha256 mismatch for ${NODE.url}: expected ${NODE.sha256}, got ${actual}`);

mkdirSync(sidecars, { recursive: true });
const work = mkdtempSync(join(sidecars, '.download-'));
try {
  const tarball = join(work, 'node.tar.gz');
  writeFileSync(tarball, archive);
  execFileSync('tar', [
    '-xzf',
    tarball,
    '-C',
    work,
    '--strip-components',
    '1',
    '--exclude',
    '*/include',
    '--exclude',
    '*/share',
  ]);
  rmSync(tarball);
  rmSync(target, { recursive: true, force: true });
  renameSync(work, target);
} catch (error) {
  rmSync(work, { recursive: true, force: true });
  throw error;
}
console.log(`node ${NODE.version} installed at ${target}`);
