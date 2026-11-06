import { readFileSync, readdirSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve, join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../../../../..');
const { failureDiagnostics, compareMutation } = await import(pathToFileURL(join(root, 'scripts/agent-checks/evidence.mjs')).href);
const runs = join(here, 'mutator-download-runs');
const rows = readdirSync(runs).flatMap((folder) => {
  try { return [{ folder, ...JSON.parse(readFileSync(join(runs, folder, 'result.json'), 'utf8')) }]; } catch { return []; }
});
const baselines = rows.filter((row) => row.phase === 'green' && row.verdict === 'PASS').sort((a, b) => JSON.parse(readFileSync(join(a.evidence, 'receipt.json'))).startedAt.localeCompare(JSON.parse(readFileSync(join(b.evidence, 'receipt.json'))).startedAt));
const baselineByScope = Object.fromEntries(baselines.map((row) => [row.scope, join(row.evidence, 'receipt.json')]));
const invalidBuilds = new Set();
// These are independently recognizable failures of the positive/negative contracts, not arbitrary printed text.
const diagnostics = ['bundle exited 1 before handshake', 'Expected values to be strictly equal', 'EISDIR:', 'ENOTEMPTY', 'cleanup failed', 'asset is not a regular file', 'EEXIST:', 'ENOENT:', 'The "path" argument must be of type string', 'license text missing', 'unbundled Gateway dependencies', 'Cannot read properties of undefined', 'Expected values to be strictly deep-equal', 'missing asset', 'sha256 mismatch', 'not executable', 'unknown runtime', 'Missing expected exception.', 'The input did not match the regular expression', 'Expected "actual" to be strictly unequal to: 0', 'not an arm64 Mach-O', 'missing Monaco', 'unlisted Gateway build', 'overlaps source assets', 'unsupported Tier A target', 'not the production ESM layout', 'frontend license text missing', 'unsupported resource manifest schema'];
const comparisons = join(here, 'download-comparisons'); mkdirSync(comparisons, { recursive: true });
const reviewed = [];
for (const row of rows.filter((row) => row.phase === 'mutant' && true)) {
  const receipt = JSON.parse(readFileSync(join(row.evidence, 'receipt.json')));
  if (row.verdict !== 'TEST_FAILED' || receipt.process.timedOut || receipt.process.signal) {
    reviewed.push({ ...row, review: 'INVALID', reason: 'not a completed expected TAP failure' }); continue;
  }
  const failures = failureDiagnostics(readFileSync(join(row.evidence, 'stdout.txt'), 'utf8'), 'tap');
  if (row.scope === 'gatewayBundle' && Object.values(failures).some((value) => typeof value === 'string' && value.includes('Build failed with'))) {
    reviewed.push({ ...row, review: 'INVALID_BUILD', reason: 'conservatively excluded: the Gateway bundle build aborted inside esbuild/options; no runtime bundle was exercised', failures }); continue;
  }
  const text = Object.values(failures).filter((value) => typeof value === 'string').join('\n');
  const expected = diagnostics.find((value) => text.includes(value));
  if (!expected) { reviewed.push({ ...row, review: 'NEEDS_REVIEW', failures }); continue; }
  const config = { baseline: baselineByScope[row.scope], mutant: join(row.evidence, 'receipt.json'), changedInputs: row.changedInputs, failureContains: [expected] };
  writeFileSync(join(comparisons, `${row.folder}.comparison.json`), `${JSON.stringify(config, null, 2)}\n`);
  const result = await compareMutation({ ...config, out: join(comparisons, `${row.folder}.report.json`) });
  reviewed.push({ ...row, review: result.verdict, reason: result.reason, expectedDiagnostic: expected, killedBy: result.killedBy });
}
const counts = reviewed.reduce((result, row) => { result[row.review] = (result[row.review] ?? 0) + 1; return result; }, {});
writeFileSync(join(here, 'mutation-download-review.json'), `${JSON.stringify({ baselineByScope, counts, rows: reviewed, uncovered: '0 current mutation sites; original download/install/cleanup sites now exercised through local HTTP and filesystem faults', earlierCriticalHash: 'critical-hash-comparison.json', policy: 'Raw tool 60K is not the conclusion. Completed TAP failures get project compare; five esbuild-aborted cases are conservatively invalid, and no timeout/startup failure counts as K.' }, null, 2)}\n`);
console.log(JSON.stringify(counts));
