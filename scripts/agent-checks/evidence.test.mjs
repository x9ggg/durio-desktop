import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { compareMutation, failureDiagnostics, observedTests, runEvidence } from './evidence.mjs';

async function fixture(t) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-evidence-'));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  await fs.writeFile(path.join(root, 'value.txt'), 'correct');
  await fs.writeFile(
    path.join(root, 'contract.test.mjs'),
    `
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
test('preserves the contract', () => assert.equal(readFileSync('value.txt', 'utf8'), 'correct', 'CONTRACT_VALUE_MISMATCH'));
`,
  );
  const plan = {
    argv: [process.execPath, '--test', '--test-reporter=tap', 'contract.test.mjs'],
    parser: 'tap',
    phase: 'green',
    inputs: ['value.txt', 'contract.test.mjs'],
    expectedTests: ['preserves the contract'],
    timeoutMs: 10000,
    environment: 'synthetic Node fixture',
  };
  const run = (name, overrides = {}) => runEvidence({ ...plan, ...overrides }, { root, out: path.join(root, name) });
  const receipt = (name) => path.join(root, name, 'receipt.json');
  return { root, plan, run, receipt };
}

test('a real failing mutant requires a passing baseline and the expected assertion', async (t) => {
  const { root, run, receipt } = await fixture(t);
  assert.equal((await run('baseline')).verdict, 'PASS');
  await fs.writeFile(path.join(root, 'value.txt'), 'broken');
  const failed = await run('mutant', { phase: 'mutant' });
  assert.equal(failed.verdict, 'TEST_FAILED');
  assert.equal(failed.tests['preserves the contract'], 'failed');
  const options = {
    baseline: receipt('baseline'),
    mutant: receipt('mutant'),
    changedInputs: ['value.txt'],
    failureContains: ['CONTRACT_VALUE_MISMATCH'],
  };
  assert.equal((await compareMutation({ ...options, out: path.join(root, 'comparison.json') })).verdict, 'KILLED');
  assert.equal(
    (
      await compareMutation({
        ...options,
        failureContains: ['a different assertion'],
        out: path.join(root, 'wrong-reason.json'),
      })
    ).verdict,
    'INVALID',
  );
  await fs.appendFile(path.join(root, 'mutant', 'stdout.txt'), 'tampered');
  await assert.rejects(compareMutation({ ...options, out: path.join(root, 'tampered.json') }), /artifact changed/);
});

test('unmatched and skipped targets never count as a successful test run', async (t) => {
  const { run } = await fixture(t);
  assert.equal((await run('missing', { expectedTests: ['not present'] })).verdict, 'INCOMPLETE');
  assert.equal(
    (
      await run('zero', {
        argv: [
          process.execPath,
          '--test',
          '--test-reporter=tap',
          '--test-name-pattern=does-not-match',
          'contract.test.mjs',
        ],
      })
    ).verdict,
    'INCOMPLETE',
  );
  assert.deepEqual(observedTests('test module::case ... ignored, fixture unavailable\n', 'cargo'), {
    'module::case': 'skipped',
  });
  assert.deepEqual(observedTests('ok 1 - selected # SKIP not applicable\n', 'tap'), { selected: 'skipped' });
  assert.deepEqual(observedTests('ok 1 - same name\nnot ok 2 - same name\n', 'tap'), { 'same name': 'ambiguous' });
});

test('compiler errors, timeouts and launch errors retain distinct evidence', async (t) => {
  const { root, run } = await fixture(t);
  const compile = await run('compile', {
    parser: 'cargo',
    argv: [process.execPath, '-e', "process.stderr.write('error[E0308]: mismatched types\\n');process.exit(1)"],
  });
  assert.equal(compile.verdict, 'COMPILE_ERROR');
  const failing = await run('failing', {
    parser: 'cargo',
    expectedTests: ['m::case'],
    argv: [
      process.execPath,
      '-e',
      "process.stdout.write('test m::case ... FAILED\\n');process.stderr.write('error: test failed, to rerun pass `-p x --bin x`\\n');process.exit(101)",
    ],
  });
  assert.equal(failing.verdict, 'TEST_FAILED', 'cargo names failing tests on stderr after running them');
  assert.equal(await fs.readFile(path.join(root, 'compile', 'stderr.txt'), 'utf8'), 'error[E0308]: mismatched types\n');
  assert.equal(
    (await run('timeout', { timeoutMs: 50, argv: [process.execPath, '-e', 'setInterval(()=>{},1000)'] })).verdict,
    'TIMEOUT',
  );
  assert.equal((await run('launch', { argv: ['/no-such-durio-check-command'] })).verdict, 'RUNNER_ERROR');
});

test('argv remains literal and attempts cannot overwrite previous evidence', async (t) => {
  const { root, run } = await fixture(t);
  const literal = 'two words; $(touch SHOULD_NOT_EXIST) `touch ALSO_NOT`';
  const record = await run('literal', {
    phase: 'check',
    parser: 'command',
    expectedTests: [],
    argv: [process.execPath, '-e', 'process.stdout.write(process.argv[1])', literal],
  });
  assert.equal(record.verdict, 'PASS');
  assert.equal(await fs.readFile(path.join(root, 'literal', 'stdout.txt'), 'utf8'), literal);
  await assert.rejects(fs.stat(path.join(root, 'SHOULD_NOT_EXIST')), { code: 'ENOENT' });
  await assert.rejects(run('literal'), { code: 'EEXIST' });
});

test('source changes during execution invalidate the receipt', async (t) => {
  const { run } = await fixture(t);
  const result = await run('drift', {
    phase: 'check',
    parser: 'command',
    argv: [process.execPath, '-e', "require('node:fs').writeFileSync('value.txt','drift')"],
  });
  assert.equal(result.verdict, 'SOURCE_CHANGED');
});

test('an unmodified or surviving mutant is never reported killed', async (t) => {
  const { root, run, receipt } = await fixture(t);
  await run('base');
  await run('unchanged', { phase: 'mutant' });
  const options = {
    baseline: receipt('base'),
    changedInputs: ['contract.test.mjs'],
    failureContains: ['CONTRACT_VALUE_MISMATCH'],
  };
  assert.equal(
    (await compareMutation({ ...options, mutant: receipt('unchanged'), out: path.join(root, 'unchanged.json') }))
      .verdict,
    'INVALID',
  );
  await fs.appendFile(path.join(root, 'contract.test.mjs'), '\n// a harmless mutation\n');
  await run('survivor', { phase: 'mutant' });
  assert.equal(
    (await compareMutation({ ...options, mutant: receipt('survivor'), out: path.join(root, 'survivor.json') })).verdict,
    'SURVIVED',
  );
});

test('a passing test cannot supply diagnostics for an unrelated failing target', async (t) => {
  const { root, run, receipt } = await fixture(t);
  await fs.writeFile(
    path.join(root, 'contract.test.mjs'),
    `
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
test('preserves the contract', () => { if (readFileSync('value.txt','utf8') !== 'correct') throw new Error('UNRELATED_SETUP_ERROR'); });
test('other passing test', () => console.log('CONTRACT_VALUE_MISMATCH'));
`,
  );
  assert.equal((await run('base')).verdict, 'PASS');
  await fs.writeFile(path.join(root, 'value.txt'), 'broken');
  assert.equal((await run('mutant', { phase: 'mutant' })).verdict, 'TEST_FAILED');
  const result = await compareMutation({
    baseline: receipt('base'),
    mutant: receipt('mutant'),
    changedInputs: ['value.txt'],
    failureContains: ['CONTRACT_VALUE_MISMATCH'],
    out: path.join(root, 'comparison.json'),
  });
  assert.equal(result.verdict, 'INVALID', 'only the failing target can supply its failure diagnostic');
});

test('Rust comparison diagnostics come from the named failed test panic, not other output', () => {
  const output = `test contract::target ... FAILED
test other ... ok
EXPECTED_ASSERTION
failures:
---- contract::target stdout ----
EXPECTED_ASSERTION printed before the panic
thread 'contract::target' (123) panicked at contract.rs:3:1:
UNRELATED_SETUP_ERROR
note: run with RUST_BACKTRACE=1
failures:
    contract::target
`;
  assert.equal(failureDiagnostics(output, 'cargo')['contract::target'], 'UNRELATED_SETUP_ERROR');
  assert.deepEqual(
    failureDiagnostics("thread 'contract::target' panicked at x.rs:1:1:\nEXPECTED_ASSERTION\n", 'cargo'),
    {},
  );
  const tap =
    "not ok 1 - target\n  ---\n  location: '/EXPECTED_ASSERTION/file.mjs'\n  error: 'UNRELATED_SETUP_ERROR'\n  stack: |-\n    EXPECTED_ASSERTION\n  ...\n";
  assert.equal(failureDiagnostics(tap, 'tap').target, "'UNRELATED_SETUP_ERROR'");
});
