import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { test } from 'node:test';
import { build } from 'esbuild';

test('a relocated production Gateway reports the actual adapter and Pi SDK versions', async () => {
  const work = mkdtempSync(join(tmpdir(), 'durio gateway bundle-'));
  try {
    const out = join(work, 'gateway/dist/provider.mjs');
    mkdirSync(join(work, 'isolated-home'), { recursive: true });
    await build({
      stdin: { contents: `export { piSdkProvider } from './packages/gateway/src/piRuns.ts';`, resolveDir: resolve('.') },
      outfile: out,
      bundle: true,
      platform: 'node',
      format: 'esm',
      target: 'node26',
      logLevel: 'silent',
      banner: { js: "import { createRequire as durioCreateRequire } from 'node:module'; const require = durioCreateRequire(import.meta.url);" },
    });
    const result = spawnSync(process.execPath, ['--input-type=module', '-e',
      `import { piSdkProvider } from ${JSON.stringify(pathToFileURL(out).href)}; console.log(JSON.stringify(piSdkProvider()));`,
    ], { cwd: work, encoding: 'utf8', env: { PATH: '/usr/bin:/bin', HOME: join(work, 'isolated-home') } });
    assert.equal(result.status, 0, `the relocated bundle must carry its version metadata: ${result.stderr}`);
    assert.deepEqual(JSON.parse(result.stdout), {
      id: 'pi-sdk', sdkPackage: '@earendil-works/pi-coding-agent', sdkVersion: '1.4.0', adapterVersion: '0.1.0',
    });
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});
