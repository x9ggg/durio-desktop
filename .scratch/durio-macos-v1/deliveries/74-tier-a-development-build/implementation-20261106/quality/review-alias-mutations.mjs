import { readFileSync, readdirSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createHash } from 'node:crypto';
const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../../../../..');
const { failureDiagnostics, compareMutation } = await import(pathToFileURL(join(root, 'scripts/agent-checks/evidence.mjs')).href);
const runs = join(here, 'mutator-alias-runs');
const rows = readdirSync(runs).map((folder) => ({ folder, ...JSON.parse(readFileSync(join(runs, folder, 'result.json'), 'utf8')) }));
const baselines = rows.filter((row) => row.phase === 'green' && row.verdict === 'PASS');
if (baselines.length !== 1) throw new Error('expected the single actual alias baseline');
const baseline = join(baselines[0].evidence, 'receipt.json');
const comparisons = join(here, 'alias-comparisons'); mkdirSync(comparisons);
const reviewed = [];
for (const row of rows.filter((row) => row.phase === 'mutant')) {
  const receipt = JSON.parse(readFileSync(join(row.evidence, 'receipt.json')));
  if (row.verdict !== 'TEST_FAILED' || receipt.process.timedOut || receipt.process.signal) {
    reviewed.push({ ...row, review: 'INVALID', reason: 'not a completed expected TAP failure' }); continue;
  }
  const failures = failureDiagnostics(readFileSync(join(row.evidence, 'stdout.txt'), 'utf8'), 'tap');
  const positive = failures['resource staging supports spaces and verifies the exact Helpers, Frameworks and UI files'] ?? '';
  const alias = failures['an output parent alias into source assets is rejected before creating staging work'] ?? '';
  const expected = positive.includes('staging output overlaps source assets:') ? 'staging output overlaps source assets:' : positive.includes('ENOENT: no such file or directory, lstat') ? 'ENOENT: no such file or directory, lstat' : alias.includes('EACCES: permission denied, mkdtemp') ? 'EACCES: permission denied, mkdtemp' : null;
  if (!expected) throw new Error(`unreviewed actual failure for ${row.folder}`);
  const config = { baseline, mutant: join(row.evidence, 'receipt.json'), changedInputs: row.changedInputs, failureContains: [expected] };
  writeFileSync(join(comparisons, `${row.folder}.comparison.json`), `${JSON.stringify(config, null, 2)}\n`);
  const result = await compareMutation({ ...config, out: join(comparisons, `${row.folder}.report.json`) });
  reviewed.push({ ...row, review: result.verdict, reason: result.reason, expectedDiagnostic: expected, killedBy: result.killedBy });
}
const counts = reviewed.reduce((result, row) => { result[row.review] = (result[row.review] ?? 0) + 1; return result; }, {});
const before = JSON.parse(readFileSync(join(runs, baselines[0].folder, 'source.json'))).sourceSha256;
const after = Object.fromEntries(Object.keys(before).map((file) => [file, createHash('sha256').update(readFileSync(join(root, file))).digest('hex')]));
const restored = Object.entries(after).every(([file, hash]) => hash === before[file]);
if (!restored) throw new Error('source differs from passing alias baseline');
const result = { baseline, counts, rows: reviewed, selectedSites: 5, uncoveredSelectedSites: 0, sourceRestored: { before, after, restored }, policy: 'Only the changed output validator and new physical ancestor resolver were executed. Prior byte-identical bodies reuse the linked scope-applicability evidence. Actual TAP failures are compared; no timeout or compile failure is a kill.' };
writeFileSync(join(here, 'mutation-alias-review.json'), `${JSON.stringify(result, null, 2)}\n`);
writeFileSync(join(here, 'mutator-alias.edn'), readFileSync(join(root, '.metrics/mutate/scripts.tier-a.stage.edn')));
console.log(JSON.stringify({ counts, restored }));
if (counts.KILLED !== 5 || Object.keys(counts).length !== 1) process.exitCode = 1;
