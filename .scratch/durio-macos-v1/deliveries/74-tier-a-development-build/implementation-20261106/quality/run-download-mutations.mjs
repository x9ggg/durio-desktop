import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const quote = (value) => `'${value.replaceAll("'", "'\\''")}'`;
const rows = [];
for (const scope of ['files', 'runtimeAssets', 'gatewayBundle', 'stage']) {
  const test = [process.execPath, join(here, 'mutator-download-driver.mjs'), scope].map(quote).join(' ');
  const argv = ['--mutate-all', '--use-existing-coverage', '--max-workers', '1', '--timeout-factor', '30', '--test-command', test, `scripts/tier-a/${scope}.ts`];
  let status = 0, stdout = '', stderr = '';
  try { stdout = execFileSync('/Users/nineofour/.local/bin/mutator', argv, { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 }); }
  catch (error) { status = error.status ?? 1; stdout = error.stdout ?? ''; stderr = error.stderr ?? String(error); }
  writeFileSync(join(here, `mutator-download-${scope}.stdout.txt`), stdout);
  writeFileSync(join(here, `mutator-download-${scope}.stderr.txt`), stderr);
  console.log(JSON.stringify({ scope, status }));
  rows.push({ scope, status, argv });
}
writeFileSync(join(here, 'mutator-download-processes.json'), `${JSON.stringify(rows, null, 2)}\n`);
process.exitCode = rows.every((row) => row.status === 0) ? 0 : 1;
