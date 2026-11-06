// Records every real mutator test run with the project's evidence API. Invalid runs never become kills.
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync, lstatSync, realpathSync, readdirSync, unlinkSync, symlinkSync, copyFileSync, constants } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const originalRoot = resolve(here, '../../../../../..');
const { runEvidence } = await import(pathToFileURL(join(originalRoot, 'scripts/agent-checks/evidence.mjs')).href);
const plan = JSON.parse(readFileSync(join(here, '../plans/resources-downloads-green.json'), 'utf8'));
const scope = process.argv[2];
const testsByScope = {
  files: ['runtimeAssets.test.ts', 'runtimeInstall.test.ts', 'gatewayBundle.test.ts', 'stage.test.ts'],
  runtimeAssets: ['runtimeAssets.test.ts', 'runtimeInstall.test.ts'],
  gatewayBundle: ['gatewayBundle.test.ts'],
  stage: ['stage.test.ts'],
};
const selected = testsByScope[scope];
if (!selected) throw new Error(`unknown mutation scope: ${scope}`);
const selectedNames = new Set(selected.flatMap((file) => [...readFileSync(join(originalRoot, 'scripts/tier-a', file), 'utf8').matchAll(/test\(\s*'([^']+)'/g)].map((match) => match[1])));
plan.expectedTests = plan.expectedTests.filter((name) => selectedNames.has(name));
plan.argv = selected.map((file) => `scripts/tier-a/${file}`);
const files = ['scripts/tier-a/runtimeAssets.ts', 'scripts/tier-a/files.ts', 'scripts/tier-a/gatewayBundle.ts', 'scripts/tier-a/stage.ts'];
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
const changed = files.filter((file) => hash(readFileSync(resolve(file))) !== hash(readFileSync(join(originalRoot, file))));
const phase = changed.length ? 'mutant' : 'green';
const runs = join(here, 'mutator-download-runs');
mkdirSync(runs, { recursive: true });
const out = mkdtempSync(join(runs, phase === 'green' ? 'baseline-' : 'mutant-'));
// Evidence requires a fresh output directory; reserve a unique parent instead.
const receiptDirectory = join(out, 'evidence');
const metadata = { phase, scope, cwd: process.cwd(), originalRoot, changedInputs: changed, sourceSha256: Object.fromEntries(files.map((file) => [file, hash(readFileSync(resolve(file)))])) };
writeFileSync(join(out, 'source.json'), `${JSON.stringify(metadata, null, 2)}\n`);
for (const file of changed) writeFileSync(join(out, file.replaceAll('/', '__')), readFileSync(resolve(file)));
function materialize(relativePath) {
  const segments = relativePath.split('/');
  let current = process.cwd();
  for (const segment of segments) {
    current = join(current, segment);
    if (!lstatSync(current).isSymbolicLink()) continue;
    const source = realpathSync(current);
    const directory = lstatSync(source).isDirectory();
    unlinkSync(current);
    if (directory) {
      mkdirSync(current);
      for (const name of readdirSync(source)) symlinkSync(join(source, name), join(current, name));
    } else copyFileSync(source, current, constants.COPYFILE_FICLONE);
  }
  const full = resolve(relativePath);
  if (lstatSync(full).isDirectory()) for (const name of readdirSync(full)) materialize(join(relativePath, name));
}
try {
  if (changed.length) for (const input of plan.inputs) materialize(input);
  const result = await runEvidence({ ...plan, argv: ['apps/desktop/sidecars/node/bin/node', '--test', '--test-reporter=tap', ...plan.argv.filter((arg) => arg.endsWith('.test.ts'))], phase, timeoutMs: 30000 }, { root: process.cwd(), out: receiptDirectory });
  writeFileSync(join(out, 'result.json'), `${JSON.stringify({ verdict: result.verdict, phase, scope, changedInputs: changed, evidence: receiptDirectory }, null, 2)}\n`);
  process.stdout.write(readFileSync(join(receiptDirectory, 'stdout.txt')));
  process.stderr.write(readFileSync(join(receiptDirectory, 'stderr.txt')));
  console.log(JSON.stringify({ verdict: result.verdict, changedInputs: changed, out }));
  process.exitCode = phase === 'green' ? (result.verdict === 'PASS' ? 0 : 2) : (result.verdict === 'TEST_FAILED' ? 1 : 0);
} catch (error) {
  writeFileSync(join(out, 'result.json'), `${JSON.stringify({ verdict: 'INVALID_DRIVER', phase, scope, changedInputs: changed, error: String(error) }, null, 2)}\n`);
  console.error(String(error));
  process.exitCode = phase === 'green' ? 2 : 0;
}
