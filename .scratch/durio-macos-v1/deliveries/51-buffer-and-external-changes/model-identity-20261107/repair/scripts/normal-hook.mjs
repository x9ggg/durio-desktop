// Invoke the normal Git hook only after the coordinator grants the Rust window.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync, spawn } from 'node:child_process';

const [planFile, output] = process.argv.slice(2);
const plan = JSON.parse(fs.readFileSync(planFile));
const git = (...args) => execFileSync('git', args, { cwd: plan.cwd, encoding: 'utf8' }).trim();
if (git('write-tree') !== plan.expectedStagedTree) throw Error('staged tree changed before hook');
fs.mkdirSync(output, { recursive: false });
const stdout = fs.openSync(path.join(output, 'stdout.txt'), 'wx');
const stderr = fs.openSync(path.join(output, 'stderr.txt'), 'wx');
const before = { head: git('rev-parse', 'HEAD'), tree: git('write-tree') };
const hash = (file) => crypto.createHash('sha256').update(fs.readFileSync(path.join(plan.cwd, file))).digest('hex');
const node = 'apps/desktop/sidecars/node/bin/node';
const startedAt = new Date().toISOString();
const child = spawn(plan.argv[0], plan.argv.slice(1), {
  cwd: plan.cwd, env: { ...process.env, ...plan.environmentOverrides }, stdio: ['ignore', stdout, stderr],
});
const result = await new Promise((resolve) => {
  child.once('error', (error) => resolve({ exitCode: null, signal: null, error: error.message }));
  child.once('exit', (exitCode, signal) => resolve({ exitCode, signal, error: null }));
});
fs.closeSync(stdout);
fs.closeSync(stderr);
const record = {
  startedAt, finishedAt: new Date().toISOString(), ...result, argv: plan.argv,
  environmentOverrides: plan.environmentOverrides, before,
  after: { head: git('rev-parse', 'HEAD'), tree: git('write-tree'), status: git('status', '--short') },
  node: { version: process.version, sha256: hash(node) },
  hooksPath: git('config', '--get', 'core.hooksPath'),
};
fs.writeFileSync(path.join(output, 'result.json'), JSON.stringify(record, null, 2) + '\n');
console.log(JSON.stringify({ ...result, before: before.head, after: record.after.head }));
process.exitCode = result.exitCode ?? 1;
