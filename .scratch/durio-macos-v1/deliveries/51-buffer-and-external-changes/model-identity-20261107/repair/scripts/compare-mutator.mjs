import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [project, output] = process.argv.slice(2);
const { compareMutation, failureDiagnostics } = await import(pathToFileURL(path.join(project, 'scripts/agent-checks/evidence.mjs')));
const runs = fs.readdirSync(output).filter((name) => name.startsWith('run-')).map((name) => {
  const root = path.join(output, name);
  const binding = JSON.parse(fs.readFileSync(path.join(root, 'binding.json')));
  let receipt;
  try { receipt = JSON.parse(fs.readFileSync(path.join(root, 'evidence/receipt.json'))); } catch {}
  return { root, binding, receipt };
});
const baseline = runs.filter(({ receipt }) => receipt?.plan.phase === 'green' && receipt.verdict === 'PASS')
  .sort((a, b) => a.receipt.finishedAt.localeCompare(b.receipt.finishedAt))[0];
if (!baseline) throw Error('no completed passing baseline');
const summary = [];
for (const run of runs.filter(({ binding }) => binding.changes.length)) {
  if (!run.receipt) {
    summary.push({ run: run.root, verdict: 'INVALID', reason: 'outer mutator terminated before a complete evidence receipt; not a kill' });
    continue;
  }
  const diagnostics = failureDiagnostics(fs.readFileSync(path.join(run.root, 'evidence/stdout.txt'), 'utf8'), 'tap');
  const target = baseline.receipt.plan.expectedTests.find((name) => typeof diagnostics[name] === 'string');
  const signature = target && diagnostics[target].split('\n').find((line) => line.trim());
  const args = {
    baseline: path.join(baseline.root, 'evidence/receipt.json'),
    mutant: path.join(run.root, 'evidence/receipt.json'),
    changedInputs: run.binding.changes,
    failureContains: [signature || 'no failing target diagnostic'],
    out: path.join(run.root, 'compare.report.json'),
  };
  fs.writeFileSync(path.join(run.root, 'compare.json'), JSON.stringify(args, null, 2) + '\n');
  const report = await compareMutation(args);
  summary.push({ run: run.root, verdict: report.verdict, reason: report.reason, target, signature, killedBy: report.killedBy });
}
fs.writeFileSync(path.join(output, 'summary.json'), JSON.stringify({ baseline: baseline.root, results: summary }, null, 2) + '\n');
console.log(JSON.stringify(summary.reduce((counts, { verdict }) => ({ ...counts, [verdict]: (counts[verdict] || 0) + 1 }), {})));
