import { spawn, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const excludedDirectories = new Set(['.git', 'node_modules', 'target', 'dist', '.scratch', '.metrics', 'sidecars']);

function validatePlan(plan) {
  if (!Array.isArray(plan.argv) || !plan.argv.length || plan.argv.some((v) => typeof v !== 'string')) {
    throw new Error('argv must be a non-empty string array; shell strings are not accepted');
  }
  if (!Array.isArray(plan.inputs) || !plan.inputs.length || plan.inputs.some((v) => typeof v !== 'string' || !v)) {
    throw new Error('inputs must name the source files or directories being checked');
  }
  if (!['cargo', 'tap', 'command'].includes(plan.parser)) throw new Error('unknown parser');
  if (!['red', 'green', 'mutant', 'check'].includes(plan.phase)) throw new Error('unknown phase');
  if (plan.parser === 'command' && plan.phase !== 'check')
    throw new Error('command receipts cannot prove tests or mutants');
  if (
    plan.parser !== 'command' &&
    (!Array.isArray(plan.expectedTests) ||
      !plan.expectedTests.length ||
      plan.expectedTests.some((v) => typeof v !== 'string' || !v))
  ) {
    throw new Error('expectedTests must name at least one exact test');
  }
  if (new Set(plan.expectedTests).size !== (plan.expectedTests?.length ?? 0))
    throw new Error('duplicate expected test');
  if (!Number.isSafeInteger(plan.timeoutMs) || plan.timeoutMs < 1 || plan.timeoutMs > 2147483647)
    throw new Error('timeoutMs must be a positive 32-bit integer');
  if (typeof plan.environment !== 'string' || !plan.environment.trim())
    throw new Error('describe the non-secret test environment');
}

async function snapshot(root, inputs) {
  const files = new Map();
  async function visit(relative, explicit = false) {
    const full = path.resolve(root, relative);
    const name = path.relative(root, full);
    if (name.startsWith(`..${path.sep}`) || name === '..' || path.isAbsolute(name))
      throw new Error('input escapes root');
    const stat = await fs.lstat(full);
    if (stat.isSymbolicLink()) throw new Error(`input symlink is not a source snapshot: ${name}`);
    if ((await fs.realpath(full)) !== full) throw new Error(`input traverses a symlink: ${name}`);
    if (stat.isDirectory()) {
      if (!explicit && excludedDirectories.has(path.basename(full))) return;
      for (const entry of (await fs.readdir(full)).sort()) await visit(path.join(name, entry));
    } else if (stat.isFile()) {
      files.set(name.split(path.sep).join('/'), sha256(await fs.readFile(full)));
    } else throw new Error(`unsupported input: ${name}`);
  }
  for (const input of inputs) await visit(input, true);
  if (!files.size) throw new Error('no source files matched inputs');
  return Object.fromEntries([...files].sort(([a], [b]) => a.localeCompare(b)));
}

function gitIdentity(root) {
  function git(...args) {
    try {
      return execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
    } catch {
      return null;
    }
  }
  return { head: git('rev-parse', 'HEAD'), branch: git('branch', '--show-current') };
}

// biome-ignore lint/suspicious/noControlCharactersInRegex: strip ANSI SGR color escapes from test output
const ANSI_ESCAPE = /\x1b\[[0-9;]*m/g;

export function observedTests(output, parser) {
  const tests = new Map();
  const observe = (name, state) => tests.set(name, tests.has(name) ? 'ambiguous' : state);
  for (const raw of output.split(/\r?\n/)) {
    const line = raw.replace(ANSI_ESCAPE, '');
    const cargo = parser === 'cargo' && line.match(/^test (.+) \.\.\. (ok|FAILED|ignored.*)$/);
    const tap = parser === 'tap' && line.match(/^\s*(ok|not ok) \d+(?: -)? (.+)$/);
    if (cargo) observe(cargo[1], cargo[2] === 'ok' ? 'passed' : cargo[2] === 'FAILED' ? 'failed' : 'skipped');
    if (tap) {
      const [name] = tap[2].split(/\s+#\s*(?:SKIP|TODO)\b/i);
      observe(name, /\s+#\s*(?:SKIP|TODO)\b/i.test(tap[2]) ? 'skipped' : tap[1] === 'ok' ? 'passed' : 'failed');
    }
  }
  return Object.fromEntries(tests);
}

export function failureDiagnostics(output, parser) {
  const lines = output.replace(ANSI_ESCAPE, '').split(/\r?\n/);
  const diagnostics = {};
  const observe = (name, text) => {
    diagnostics[name] = Object.hasOwn(diagnostics, name) ? null : text;
  };
  for (let i = 0; i < lines.length; i++) {
    if (parser === 'tap') {
      const failed = lines[i].match(/^(\s*)not ok \d+(?: -)? (.+)$/);
      if (!failed || lines[i + 1] !== `${failed[1]}  ---`) continue;
      const end = lines.indexOf(`${failed[1]}  ...`, i + 2);
      if (end === -1) continue;
      const body = lines.slice(i + 2, end);
      const errorAt = body.findIndex((line) => /^\s+error:/.test(line));
      if (errorAt === -1) continue;
      const field = body[errorAt].match(/^(\s+)error:\s*(.*)$/);
      if (!/^[|>]/.test(field[2])) observe(failed[2], field[2]);
      else {
        let stop = errorAt + 1;
        while (stop < body.length && (body[stop].trim() === '' || body[stop].match(/^\s*/)[0].length > field[1].length))
          stop++;
        observe(failed[2], body.slice(errorAt + 1, stop).join('\n'));
      }
    } else if (parser === 'cargo') {
      // libtest's captured failure sections bind the panic to a named test. Interleaved --nocapture
      // stderr cannot prove ownership and deliberately supplies no comparison diagnostics.
      const section = lines[i].match(/^---- (.+) stdout ----$/);
      if (!section) continue;
      let end = i + 1;
      while (end < lines.length && !/^(?:---- .+ stdout ----|failures:|successes:|test result:)/.test(lines[end]))
        end++;
      const body = lines.slice(i + 1, end);
      const panic = body.findIndex(
        (line) => line.startsWith(`thread '${section[1]}'`) && line.includes(' panicked at '),
      );
      if (panic === -1) continue;
      const message = body.slice(panic + 1);
      const note = message.findIndex((line) => /^(?:note:|stack backtrace:)/.test(line));
      observe(section[1], (note === -1 ? message : message.slice(0, note)).join('\n'));
    }
  }
  return diagnostics;
}

function classify(plan, processResult, stdout, stderr) {
  const tests = observedTests(stdout, plan.parser);
  if (processResult.timedOut) return { verdict: 'TIMEOUT', tests };
  if (processResult.error || processResult.signal) return { verdict: 'RUNNER_ERROR', tests };
  // cargo reports failing tests on stderr as `error: test failed, …` / `error: N targets failed:`; those ran.
  if (
    plan.parser === 'cargo' &&
    /^error(?:\[E\d+\])?:(?! test failed,| \d+ targets? failed)|could not compile/m.test(stderr)
  )
    return { verdict: 'COMPILE_ERROR', tests };
  if (plan.parser === 'command') return { verdict: processResult.exitCode === 0 ? 'PASS' : 'COMMAND_FAILED', tests };
  const expected = plan.expectedTests.map((name) => tests[name]);
  if (expected.some((state) => !state || state === 'skipped' || state === 'ambiguous'))
    return { verdict: 'INCOMPLETE', tests };
  if (expected.some((state) => state === 'failed') && processResult.exitCode !== 0)
    return { verdict: 'TEST_FAILED', tests };
  if (processResult.exitCode !== 0 || Object.values(tests).some((state) => state === 'failed'))
    return { verdict: 'RUNNER_ERROR', tests };
  return { verdict: 'PASS', tests };
}

async function execute(argv, root, timeoutMs, stdoutFile, stderrFile) {
  const stdout = await fs.open(stdoutFile, 'wx', 0o600);
  const stderr = await fs.open(stderrFile, 'wx', 0o600);
  try {
    return await new Promise((resolve) => {
      const env = { ...process.env };
      // The parent may itself be a node:test worker. Inheriting this flag silently skips nested tests.
      delete env.NODE_TEST_CONTEXT;
      const child = spawn(argv[0], argv.slice(1), {
        cwd: root,
        env,
        shell: false,
        detached: process.platform !== 'win32',
        stdio: ['ignore', stdout.fd, stderr.fd],
      });
      let timedOut = false;
      let error = null;
      let escalation;
      function kill(signal) {
        try {
          process.platform === 'win32' ? child.kill(signal) : process.kill(-child.pid, signal);
        } catch (err) {
          if (err.code !== 'ESRCH') error = String(err);
        }
      }
      const timer = setTimeout(() => {
        timedOut = true;
        kill('SIGTERM');
        escalation = setTimeout(() => kill('SIGKILL'), 1000);
      }, timeoutMs);
      const interrupted = () => {
        error = 'evidence runner interrupted';
        kill('SIGKILL');
      };
      process.once('SIGINT', interrupted);
      process.once('SIGTERM', interrupted);
      child.once('error', (err) => {
        error = String(err);
      });
      child.once('close', (exitCode, signal) => {
        clearTimeout(timer);
        clearTimeout(escalation);
        process.removeListener('SIGINT', interrupted);
        process.removeListener('SIGTERM', interrupted);
        // A timed-out leader may have exited while descendants ignored SIGTERM.
        if (timedOut) kill('SIGKILL');
        resolve({ exitCode, signal, timedOut, error });
      });
    });
  } finally {
    await stdout.close();
    await stderr.close();
  }
}

export async function runEvidence(plan, { root, out }) {
  validatePlan(plan);
  root = await fs.realpath(root);
  out = path.resolve(out);
  const before = await snapshot(root, plan.inputs);
  const git = gitIdentity(root);
  await fs.mkdir(out, { mode: 0o700 }); // exclusive: an old attempt is never overwritten
  const planBytes = Buffer.from(`${JSON.stringify(plan, null, 2)}\n`);
  await fs.writeFile(path.join(out, 'plan.json'), planBytes, { flag: 'wx', mode: 0o600 });
  const startedAt = new Date().toISOString();
  const processResult = await execute(
    plan.argv,
    root,
    plan.timeoutMs,
    path.join(out, 'stdout.txt'),
    path.join(out, 'stderr.txt'),
  );
  const finishedAt = new Date().toISOString();
  const stdout = await fs.readFile(path.join(out, 'stdout.txt'));
  const stderr = await fs.readFile(path.join(out, 'stderr.txt'));
  let after;
  let snapshotError = null;
  try {
    after = await snapshot(root, plan.inputs);
  } catch (err) {
    after = null;
    snapshotError = String(err);
  }
  const result = classify(plan, processResult, stdout.toString(), stderr.toString());
  if (!same(before, after) || !same(git, gitIdentity(root))) result.verdict = 'SOURCE_CHANGED';
  const receipt = {
    schemaVersion: 1,
    root,
    git,
    node: process.version,
    omittedEnvironment: ['NODE_TEST_CONTEXT'],
    startedAt,
    finishedAt,
    plan,
    inputs: before,
    inputsAfter: after,
    snapshotError,
    process: processResult,
    ...result,
    artifacts: { 'plan.json': sha256(planBytes), 'stdout.txt': sha256(stdout), 'stderr.txt': sha256(stderr) },
  };
  await fs.writeFile(path.join(out, 'receipt.json'), `${JSON.stringify(receipt, null, 2)}\n`, {
    flag: 'wx',
    mode: 0o600,
  });
  return receipt;
}

async function readReceipt(file) {
  const bytes = await fs.readFile(file);
  const receipt = JSON.parse(bytes);
  if (receipt.schemaVersion !== 1 || !receipt.artifacts || !receipt.plan) throw new Error('invalid evidence receipt');
  for (const name of ['plan.json', 'stdout.txt', 'stderr.txt']) {
    if (sha256(await fs.readFile(path.join(path.dirname(file), name))) !== receipt.artifacts[name])
      throw new Error(`artifact changed: ${name}`);
  }
  const plan = JSON.parse(await fs.readFile(path.join(path.dirname(file), 'plan.json'), 'utf8'));
  if (!same(plan, receipt.plan)) throw new Error('receipt and archived plan differ');
  return {
    receipt,
    sha256: sha256(bytes),
    stdout: await fs.readFile(path.join(path.dirname(file), 'stdout.txt'), 'utf8'),
    stderr: await fs.readFile(path.join(path.dirname(file), 'stderr.txt'), 'utf8'),
  };
}

export async function compareMutation({ baseline, mutant, changedInputs, failureContains, out }) {
  const base = await readReceipt(baseline);
  const changed = await readReceipt(mutant);
  const b = base.receipt;
  const m = changed.receipt;
  const observedBase = classify(b.plan, b.process, base.stdout, base.stderr);
  const observedMutant = classify(m.plan, m.process, changed.stdout, changed.stderr);
  const diagnostics = failureDiagnostics(changed.stdout, m.plan.parser);
  const validSignature =
    Array.isArray(failureContains) &&
    failureContains.length > 0 &&
    failureContains.every((text) => typeof text === 'string' && text.length > 0);
  const killedBy = validSignature
    ? (m.plan.expectedTests ?? []).filter(
        (name) =>
          observedMutant.tests[name] === 'failed' &&
          typeof diagnostics[name] === 'string' &&
          failureContains.every((text) => diagnostics[name].includes(text)),
      )
    : [];
  let verdict = 'INVALID';
  let reason;
  const planKeys = ['argv', 'parser', 'expectedTests', 'inputs', 'timeoutMs', 'environment'];
  const actualChanges = [...new Set([...Object.keys(b.inputs), ...Object.keys(m.inputs)])]
    .filter((name) => b.inputs[name] !== m.inputs[name])
    .sort();
  if (
    b.verdict !== 'PASS' ||
    observedBase.verdict !== 'PASS' ||
    !same(b.inputs, b.inputsAfter) ||
    b.plan.parser === 'command'
  )
    reason = 'baseline is not a passing test run';
  else if (planKeys.some((key) => !same(b.plan[key], m.plan[key])) || b.node !== m.node || b.git.head !== m.git.head)
    reason = 'test command, scope, environment or baseline identity differs';
  else if (b.finishedAt > m.startedAt) reason = 'baseline did not precede the mutant run';
  else if (!Array.isArray(changedInputs) || !changedInputs.length || !same([...changedInputs].sort(), actualChanges))
    reason = 'source changes do not match the declared mutant';
  else if (!same(m.inputs, m.inputsAfter)) reason = 'mutant changed during execution';
  else if (m.verdict === 'PASS') {
    verdict = 'SURVIVED';
    reason = 'expected tests still passed';
  } else if (m.verdict !== 'TEST_FAILED' || observedMutant.verdict !== 'TEST_FAILED')
    reason = `mutant run is ${m.verdict}, not a test assertion failure`;
  else if (!killedBy.length)
    reason = 'expected diagnostics are absent from the failing target; Cargo comparisons require captured test output';
  else {
    verdict = 'KILLED';
    reason =
      "passing baseline, declared source mutation, expected test failure and diagnostics observed; review the failure's meaning";
  }
  const report = {
    schemaVersion: 1,
    verdict,
    reason,
    baseline: { file: path.resolve(baseline), sha256: base.sha256 },
    mutant: { file: path.resolve(mutant), sha256: changed.sha256 },
    actualChanges,
    failureContains,
    killedBy: verdict === 'KILLED' ? killedBy : [],
  };
  await fs.writeFile(out, `${JSON.stringify(report, null, 2)}\n`, { flag: 'wx', mode: 0o600 });
  return report;
}

async function main() {
  const [mode, configFile, out] = process.argv.slice(2);
  if (!['run', 'compare'].includes(mode) || !configFile || !out)
    throw new Error('usage: evidence.mjs run PLAN.json NEW_DIRECTORY | compare COMPARISON.json NEW_REPORT.json');
  const config = JSON.parse(await fs.readFile(configFile, 'utf8'));
  const result =
    mode === 'run'
      ? await runEvidence(config, { root: process.cwd(), out })
      : await compareMutation({ ...config, out });
  console.log(JSON.stringify({ verdict: result.verdict, out: path.resolve(out), reason: result.reason }));
  const valid =
    mode === 'compare'
      ? result.verdict === 'KILLED'
      : result.plan.phase === 'red'
        ? result.verdict === 'TEST_FAILED'
        : result.plan.phase === 'mutant'
          ? ['PASS', 'TEST_FAILED'].includes(result.verdict)
          : result.verdict === 'PASS';
  if (!valid) process.exitCode = 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
