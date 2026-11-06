// 从仓库根目录运行。只改本 worktree 的指定片段；每次测试后恢复原字节并更新时间。
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const delivery = '.scratch/durio-macos-v1/deliveries/68-verification-and-bounded-repair/ui-requirement-2026-11-06';
const source = 'apps/desktop/src/verificationView.ts';
const original = readFileSync(source, 'utf8');
const digest = (text) => createHash('sha256').update(text).digest('hex');
const green = JSON.parse(readFileSync(`${delivery}/plans/green-current-requirement.json`, 'utf8'));
const baseline = `${delivery}/checks/green-current-requirement/receipt.json`;
assert.equal(JSON.parse(readFileSync(baseline, 'utf8')).inputs[source], digest(original));
const cases = [
  {
    name: 'fixed-unverified',
    before: '? requirementCell(view.report?.items.find((j) => j.itemKey === item.key))',
    after: '? REQUIREMENT',
    failure: 'the requirement plan row must show the current confirmation judgment',
  },
  {
    name: 'wrong-item-key',
    before: 'view.report?.items.find((j) => j.itemKey === item.key)',
    after: 'view.report?.items.find((j) => j.itemKey !== item.key)',
    failure: 'show the host basis, including the actual confirmation note',
  },
  {
    name: 'dropped-invalidation',
    before: 'notes: [...row.stale, row.held].filter(Boolean)',
    after: 'notes: []',
    failure: 'preserve each current invalidation reason',
  },
  {
    name: 'confirmation-as-tool-call',
    before: 'facts: judgment.evidence ? `用户确认 ${head(judgment.evidence)}` : \'\'',
    after: 'facts: judgment.evidence ? `ToolCall ${head(judgment.evidence)}` : \'\'',
    failure: 'a confirmation is identified separately from a command ToolCall',
  },
];

const run = (argv) => {
  const result = spawnSync(argv[0], argv.slice(1), { stdio: 'inherit', env: process.env });
  assert.equal(result.error, undefined);
  assert.equal(result.status, 0, `command failed: ${argv.join(' ')}`);
};
for (const { name, before } of cases) {
  assert.equal(original.split(before).length, 2, `${name}: expected exactly one replacement site`);
  assert.equal(existsSync(`${delivery}/checks/mutant-${name}`), false, `${name}: refuse to overwrite evidence`);
  assert.equal(existsSync(`${delivery}/checks/compare-${name}.json`), false, `${name}: refuse to overwrite comparison`);
}

const results = [];
for (const { name, before, after, failure } of cases) {
  const planPath = `${delivery}/plans/mutant-${name}.json`;
  const comparisonPath = `${delivery}/plans/compare-${name}.json`;
  const mutant = `${delivery}/checks/mutant-${name}/receipt.json`;
  writeFileSync(planPath, `${JSON.stringify({ ...green, phase: 'mutant' }, null, 2)}\n`);
  writeFileSync(comparisonPath, `${JSON.stringify({ baseline, mutant, changedInputs: [source], failureContains: [failure] }, null, 2)}\n`);
  const changed = original.replace(before, after);
  try {
    writeFileSync(source, changed);
    run(['pnpm', 'check:evidence', 'run', planPath, `${delivery}/checks/mutant-${name}`]);
    run(['pnpm', 'check:evidence', 'compare', comparisonPath, `${delivery}/checks/compare-${name}.json`]);
  } finally {
    writeFileSync(source, original);
    utimesSync(source, new Date(), new Date());
  }
  assert.equal(readFileSync(source, 'utf8'), original);
  results.push({ name, source, before, after, originalSha256: digest(original), mutantSha256: digest(changed), restoredSha256: digest(readFileSync(source)), comparison: `${delivery}/checks/compare-${name}.json` });
}
writeFileSync(resolve(`${delivery}/checks/manual-mutations.json`), `${JSON.stringify(results, null, 2)}\n`);
