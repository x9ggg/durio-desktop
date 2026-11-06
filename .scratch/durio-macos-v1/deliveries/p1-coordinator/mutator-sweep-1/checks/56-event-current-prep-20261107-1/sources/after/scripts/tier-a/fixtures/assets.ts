import { strict as assert } from 'node:assert';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { gzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { AssetTransport, RuntimeCatalog } from '../runtimeAssets.ts';

export const binary = Buffer.from('SYNTHETIC_RUNTIME_BYTES\n');
export const license = Buffer.from('SYNTHETIC_RUNTIME_LICENSE\n');
export const notice = Buffer.from('SYNTHETIC_RUNTIME_NOTICE\n');
export const digest = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex');

/** Minimal POSIX tar fixture, unpacked by the real system tar in the production installer. */
function tarEntry(name: string, bytes: Uint8Array, mode: number): Buffer[] {
  const header = Buffer.alloc(512);
  header.write(name, 0, 100);
  const octal = (value: number, offset: number, length: number) =>
    header.write(`${value.toString(8).padStart(length - 1, '0')}\0`, offset, length);
  octal(mode, 100, 8);
  octal(0, 108, 8);
  octal(0, 116, 8);
  octal(bytes.length, 124, 12);
  octal(0, 136, 12);
  header.fill(0x20, 148, 156);
  header.write('0', 156);
  header.write('ustar\0', 257);
  header.write('00', 263);
  const sum = header.reduce((total, byte) => total + byte, 0);
  header.write(`${sum.toString(8).padStart(6, '0')}\0 `, 148, 8);
  return [header, Buffer.from(bytes), Buffer.alloc((512 - (bytes.length % 512)) % 512)];
}

export function runtimeArchive(): Buffer {
  return gzipSync(
    Buffer.concat([
      ...tarEntry('fixture/bin/node', binary, 0o755),
      ...tarEntry('fixture/LICENSE', license, 0o644),
      Buffer.alloc(1024),
    ]),
  );
}

type Route = { status: number; body: string; truncatedBytes?: number };
export async function assetServer() {
  const work = mkdtempSync('/private/tmp/durio-assets-');
  const configPath = join(work, 'routes.json');
  const requestsPath = join(work, 'requests.txt');
  writeFileSync(configPath, '{}');
  writeFileSync(requestsPath, '');
  const child = spawn(
    process.execPath,
    [fileURLToPath(new URL('./asset-server.mjs', import.meta.url)), configPath, requestsPath],
    {
      stdio: ['ignore', 'pipe', 'pipe'],
      env: { PATH: '/usr/bin:/bin', HOME: work },
    },
  );
  const line = await new Promise<string>((accept, reject) => {
    createInterface({ input: child.stdout }).once('line', accept);
    child.once('error', reject);
  });
  const baseUrl = `http://127.0.0.1:${JSON.parse(line).port}`;
  const archive = runtimeArchive();
  const catalog: RuntimeCatalog = {
    schemaVersion: 1,
    target: 'synthetic-arm64',
    archives: [
      {
        id: 'fixture',
        label: 'Fixture runtime',
        version: '1.0.0',
        url: `${baseUrl}/archive`,
        source: 'synthetic fixed catalog',
        sha256: digest(archive),
        files: [
          { entry: 'fixture/bin/node', path: 'bin/node', sha256: digest(binary), executable: true },
          { entry: 'fixture/LICENSE', path: 'LICENSE', sha256: digest(license), executable: false },
        ],
      },
    ],
    documents: [
      { id: 'fixture', label: 'Fixture NOTICE', path: 'NOTICE', url: `${baseUrl}/notice`, sha256: digest(notice) },
    ],
  };
  const route = (body: Uint8Array, status = 200, truncatedBytes = 0): Route => ({
    status,
    body: Buffer.from(body).toString('base64'),
    truncatedBytes,
  });
  const routes: Record<string, Route> = { '/archive': route(archive), '/notice': route(notice) };
  const update = (path: string, body: Uint8Array, status = 200, truncatedBytes = 0) => {
    routes[path] = route(body, status, truncatedBytes);
    writeFileSync(configPath, JSON.stringify(routes));
  };
  writeFileSync(configPath, JSON.stringify(routes));
  const transport: AssetTransport = {
    downloadTo(url, path) {
      const parsed = new URL(url);
      assert.equal(parsed.origin, baseUrl, 'fixture transport is loopback-only');
      execFileSync(
        '/usr/bin/curl',
        [
          '--disable',
          '--fail',
          '--silent',
          '--show-error',
          '--noproxy',
          '*',
          '--proto',
          '=http',
          '--max-time',
          '5',
          url,
          '--output',
          path,
        ],
        { stdio: 'pipe', env: { PATH: '/usr/bin:/bin', HOME: work } },
      );
    },
  };
  let stopped: Promise<unknown> | undefined;
  const stop = () => {
    if (!stopped) {
      child.kill();
      stopped = once(child, 'exit');
    }
    return stopped;
  };
  return {
    work,
    catalog,
    transport,
    archive,
    update,
    requests: () => readFileSync(requestsPath, 'utf8').trim().split('\n').filter(Boolean),
    stop,
    close: async () => {
      await stop();
      rmSync(work, { recursive: true, force: true });
    },
  };
}
