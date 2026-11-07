import { strict as assert } from 'node:assert';
import { lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, unlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const delivery = dirname(fileURLToPath(import.meta.url));
const root = resolve(delivery, '../../../../..');
const work = realpathSync(process.cwd());
const source = 'apps/desktop/src/startupView.ts';
const test = 'apps/desktop/src/startupView.test.ts';
const inputs = [source, test, 'apps/desktop/src/gatewayView.ts', 'apps/desktop/src/toolchainView.ts'];

if (work !== root) {
  assert.ok(work.startsWith(join(root, 'target/mutation-workers') + sep));
  for (const path of inputs) {
    const overlay = join(work, path);
    if (!lstatSync(overlay).isSymbolicLink()) continue;
    assert.equal(realpathSync(overlay), join(root, path));
    const bytes = readFileSync(overlay);
    unlinkSync(overlay);
    writeFileSync(overlay, bytes, { flag: 'wx' });
  }
}

const mutant = readFileSync(join(work, source));
const phase = mutant.equals(readFileSync(join(root, source))) ? 'green' : 'mutant';
const parent = join(delivery, 'raw/mutations/startup');
mkdirSync(parent, { recursive: true });
const output = mkdtempSync(join(parent, `${phase}-`));
if (phase === 'mutant') writeFileSync(join(output, 'startupView.ts.txt'), mutant);
const { runEvidence } = await import(pathToFileURL(join(root, 'scripts/agent-checks/evidence.mjs')));
const receipt = await runEvidence(
  {
    argv: ['apps/desktop/sidecars/node/bin/node', '--test', '--test-reporter=tap', test],
    parser: 'tap',
    phase,
    inputs,
    expectedTests: [...readFileSync(join(work, test), 'utf8').matchAll(/test\(\s*'([^']+)'/g)].map((match) => match[1]),
    timeoutMs: 10000,
    environment: 'macOS arm64, pinned Node v26.13.0, synthetic host report through the real startup view projection',
  },
  { root: work, out: join(output, 'evidence') },
);
console.log(JSON.stringify({ output, verdict: receipt.verdict }));
process.exitCode = phase === 'green' ? Number(receipt.verdict !== 'PASS') : Number(receipt.verdict === 'TEST_FAILED');
