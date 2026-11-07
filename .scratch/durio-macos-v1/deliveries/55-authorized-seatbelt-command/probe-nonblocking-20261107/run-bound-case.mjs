// A thin binding guard around the repository's evidence runner; no Gateway/Pi dependencies.
import { createHash } from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const allowedTests = new Set([
  'supervisor::tests::probe::a_queued_loopback_connection_fails_the_real_isolation_self_check',
  'supervisor::tests::the_self_check_passes_through_the_real_boundary_and_leaves_nothing_behind',
]);

async function regular(file) {
  const absolute = path.resolve(file);
  if (!(await fs.lstat(absolute)).isFile() || (await fs.realpath(absolute)) !== absolute)
    throw new Error(`binding requires a real regular file: ${absolute}`);
  return fs.readFile(absolute);
}

async function pinned(file, expected) {
  if (!/^[a-f0-9]{64}$/.test(expected ?? '') || sha256(await regular(file)) !== expected)
    throw new Error(`unbound or changed input: ${file}`);
}

const [bindingFile, planFile, out] = process.argv.slice(2);
if (!bindingFile || !planFile || !out) throw new Error('usage: run-bound-case.mjs BINDING.json PLAN.json NEW_OUT');
const binding = JSON.parse(await regular(bindingFile));
const plan = JSON.parse(await regular(planFile));
const root = await fs.realpath(process.cwd());
const head = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
if (binding.repositoryRoot !== root || binding.gitHead !== head || plan.preparationOnly)
  throw new Error('binding root/HEAD differs or the plan is still a preparation template');
if (plan.parser !== 'cargo' || plan.phase !== 'green' || plan.argv[0] !== binding.desktopTest.path)
  throw new Error('this entry only accepts the exact bound BEFORE/AFTER desktop test binary');
if (plan.expectedTests.length !== 1 || !allowedTests.has(plan.expectedTests[0])
  || !plan.argv.includes('--exact') || !plan.argv.includes(plan.expectedTests[0]))
  throw new Error('expected one approved exact FQN');
if (!Object.keys(binding.sourceInputs ?? {}).length) throw new Error('missing source binding');
for (const [relative, expected] of Object.entries(binding.sourceInputs)) {
  const file = path.resolve(root, relative);
  if (!file.startsWith(`${root}${path.sep}`)) throw new Error('source binding escapes this project');
  await pinned(file, expected);
}
for (const [entry, name, source] of [
  [binding.desktopTest, 'durio-desktop', 'apps/desktop/src-tauri/src/main.rs'],
  [binding.supervisor, 'durio-supervisor', 'crates/supervisor/src/main.rs'],
]) {
  if (!path.resolve(entry.path).startsWith(`${root}${path.sep}`)
    || !path.resolve(entry.compilerArtifact.path).startsWith(`${root}${path.sep}`))
    throw new Error('built binary and compiler-artifact copies must belong to this worktree');
  await pinned(entry.path, entry.sha256);
  await pinned(entry.compilerArtifact.path, entry.compilerArtifact.sha256);
  const artifact = JSON.parse(await regular(entry.compilerArtifact.path));
  if (artifact.reason !== 'compiler-artifact' || artifact.target.name !== name
    || artifact.target.src_path !== path.join(root, source) || !artifact.executable
    || !artifact.target.kind.includes('bin') || artifact.profile.test !== (name === 'durio-desktop'))
    throw new Error(`compiler artifact does not identify this project's ${name}`);
}
if (process.env.DURIO_TEST_SUPERVISOR && process.env.DURIO_TEST_SUPERVISOR !== binding.supervisor.path)
  throw new Error('refusing an inherited, differently bound DURIO_TEST_SUPERVISOR');
process.env.DURIO_TEST_SUPERVISOR = binding.supervisor.path;
process.env.PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN = 'error';
const { runEvidence } = await import(pathToFileURL(path.join(root, 'scripts/agent-checks/evidence.mjs')));
const receipt = await runEvidence(plan, { root, out });
await pinned(binding.desktopTest.path, binding.desktopTest.sha256);
await pinned(binding.supervisor.path, binding.supervisor.sha256);
console.log(JSON.stringify({ verdict: receipt.verdict, out: path.resolve(out) }));
if (receipt.verdict !== 'PASS') process.exitCode = 1;
