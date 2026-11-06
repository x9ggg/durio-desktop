// The actual mutator calls this for its baseline and each worker overlay.
// Materialize ordinary files so evidence.mjs hashes the source really executed.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

const [project, output, scope] = process.argv.slice(2);
const node = path.join(project, 'apps/desktop/sidecars/node/bin/node');
const { runEvidence } = await import(pathToFileURL(path.join(project, 'scripts/agent-checks/evidence.mjs')));
const sha = (bytes) => crypto.createHash('sha256').update(bytes).digest('hex');
fs.mkdirSync(output, { recursive: true });
const run = fs.mkdtempSync(path.join(output, 'run-'));
const working = path.join(project, 'target/51-model-identity-mutator', path.basename(output), path.basename(run));
fs.mkdirSync(working, { recursive: true });
for (const name of ['apps/desktop/src', 'packages/protocol/src', 'package.json', 'apps/desktop/package.json']) {
  fs.cpSync(path.join(process.cwd(), name), path.join(working, name), { recursive: true, dereference: true });
}
fs.symlinkSync(path.join(project, 'node_modules'), path.join(working, 'node_modules'));
const runtime = { node: process.version, path: node, sha256: sha(fs.readFileSync(node)) };
fs.writeFileSync(path.join(working, 'runtime-binding.json'), JSON.stringify(runtime, null, 2) + '\n');
const original = JSON.parse(fs.readFileSync(path.join(project, '.scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/checks/15-final-frontend.plan.json')));
const files = ['apps/desktop/src/editorView.ts', 'apps/desktop/src/monacoBinding.ts', 'apps/desktop/src/turnContextView.ts'];
const changes = files.filter((name) => !fs.readFileSync(path.join(working, name)).equals(fs.readFileSync(path.join(project, name))));
const focused = scope === 'focused' && JSON.parse(fs.readFileSync(path.join(project, '.scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/checks/20-focused.plan.json')));
const plan = {
  argv: focused ? [node, ...focused.argv.slice(1)] : [node, '--test', '--test-reporter=tap', 'apps/desktop/src/**/*.test.ts'],
  parser: 'tap', phase: changes.length ? 'mutant' : 'green',
  inputs: ['apps/desktop/src', 'packages/protocol/src', 'package.json', 'apps/desktop/package.json', 'runtime-binding.json'],
  expectedTests: focused ? focused.expectedTests : original.expectedTests, timeoutMs: 30000,
  environment: 'macOS arm64; private ordinary source materialization of actual mutator overlay; fixed Node26.13.0/Pi1.4.0; identical declared argv/targets for baseline and mutants; scope=' + (scope || 'full') + '; no Rust/native/real data/credentials/models',
};
fs.writeFileSync(path.join(run, 'binding.json'), JSON.stringify({ overlay: process.cwd(), working, changes, runtime }, null, 2) + '\n');
if (!changes.length) {
  execFileSync('/usr/bin/tar', ['-czf', path.join(run, 'source-baseline.tgz'), ...plan.inputs], { cwd: working });
} else {
  for (const name of changes) {
    const destination = path.join(run, 'source', name);
    fs.mkdirSync(path.dirname(destination), { recursive: true });
    fs.copyFileSync(path.join(working, name), destination);
  }
}
const receipt = await runEvidence(plan, { root: working, out: path.join(run, 'evidence') });
process.stdout.write(fs.readFileSync(path.join(run, 'evidence/stdout.txt')));
process.stderr.write(fs.readFileSync(path.join(run, 'evidence/stderr.txt')));
process.exit(receipt.verdict === 'PASS' ? 0 : 1);
