// Run the real fixture through the evidence API in each isolated Mutator worker.
import { strict as assert } from 'node:assert';
import {
  cpSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const delivery = dirname(fileURLToPath(import.meta.url));
const root = resolve(delivery, '../../../../..');
const work = realpathSync(process.cwd());
const relative = 'scripts/tier-a';
const source = join(root, relative);
const { runEvidence } = await import(pathToFileURL(join(root, 'scripts/agent-checks/evidence.mjs')));
const scope = process.argv[2];
const byScope = {
  stage: { tests: ['stage.test.ts'], changed: 'stage.ts' },
  runtime: { tests: ['runtimeAssets.test.ts', 'runtimeInstall.test.ts'], changed: 'runtimeAssets.ts' },
};
const { tests, changed } = byScope[scope];
const sourceFile = join(relative, changed);
const mutant = readFileSync(join(work, sourceFile));
const baseline = readFileSync(join(root, sourceFile));
const phase = mutant.equals(baseline) ? 'green' : 'mutant';

function materialize(path) {
  const stat = lstatSync(path);
  if (stat.isSymbolicLink()) {
    const original = realpathSync(path);
    assert.ok(original.startsWith(source + sep), `unexpected overlay target: ${original}`);
    unlinkSync(path);
    cpSync(original, path, { recursive: true, force: false, errorOnExist: true });
  } else if (stat.isDirectory()) {
    for (const name of readdirSync(path)) materialize(join(path, name));
  }
}

if (work !== root) {
  assert.ok(
    work.startsWith(join(root, 'target/mutation-workers') + sep) ||
      work.startsWith(join(root, 'target/manual-assets-mutants') + sep),
  );
  assert.ok(lstatSync(join(work, relative)).isDirectory());
  materialize(join(work, relative));
}
const outRoot = join(delivery, 'raw', 'mutations', scope);
mkdirSync(outRoot, { recursive: true });
const run = mkdtempSync(join(outRoot, `${phase}-`));
if (phase === 'mutant') writeFileSync(join(run, `${changed}.txt`), mutant);
const testFiles = tests.map((file) => join(relative, file));
const expectedTests = testFiles.flatMap((file) =>
  [...readFileSync(join(work, file), 'utf8').matchAll(/test\(\s*'([^']+)'/g)].map((match) => match[1]),
);
const plan = {
  argv: ['apps/desktop/sidecars/node/bin/node', '--test', '--test-reporter=tap', ...testFiles],
  parser: 'tap',
  phase,
  inputs: [relative],
  expectedTests,
  timeoutMs: 90000,
  environment:
    'macOS arm64; private Node 26.13.0, lock-matched pnpm dependencies and verified runtime bytes; isolated worker changes only source under test; synthetic local fixtures',
};
const receipt = await runEvidence(plan, { root: work, out: join(run, 'evidence') });
console.log(JSON.stringify({ run, verdict: receipt.verdict }));
if (phase === 'green') process.exitCode = receipt.verdict === 'PASS' ? 0 : 2;
else process.exitCode = receipt.verdict === 'TEST_FAILED' ? 1 : 0;
