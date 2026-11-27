// 票 75：由真实 RunManager 测试传入持久历史和用户价格，使用产品前端的请求与 Task 估算入口。
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { attemptCost, attemptCostLines } from '../../../../src/costView.ts';
import { readTaskUsage, requestUsage } from '../../../../src/usageView.ts';

const { details, before, after } = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const [original, renamed, recreated] = details;
assert.equal(original.binding.serviceId, renamed.binding.serviceId);
assert.notEqual(original.binding.serviceId, recreated.binding.serviceId);
assert.equal(original.binding.modelService, recreated.binding.modelService);
assert.ok(details.every((d) => d.run.taskId === original.run.taskId));
assert.deepEqual(
  after.rules.map((r) => r.version),
  [1, 2, 1],
);

function check(detail, book, amount, version) {
  const [request] = detail.modelRequests;
  assert.equal(request.attempts.length, 1);
  const cost = attemptCost(request.attempts[0], detail.binding, book);
  assert.equal(cost.kind, 'priced');
  assert.equal(cost.amount, amount);
  assert.equal(cost.rule.version, version);
  assert.match(requestUsage(request, detail.binding, book).cost.join(' '), new RegExp(`USD ${amount}`));
  return attemptCostLines(cost);
}

assert.match(check(original, before, 0.000017, 1).join(' '), /已修订为 v2，未重估/);
check(renamed, before, 0.000022, 2);
const fresh = recreated.modelRequests[0].attempts[0];
assert.equal(
  attemptCost(fresh, recreated.binding, before).kind,
  'unknown',
  'the recreated service must remain unknown until it has its own rule',
);
check(recreated, after, 0.000057, 1);
check(original, after, 0.000017, 1);

// 使用 UI 同一个历史读取入口，而不是自行构造作用范围或把 Task 绑定到当前服务。
const call = async (command, args) =>
  command === 'task_runs' ? details.map((d) => d.run) : details.find((d) => d.run.id === args.runId);
const partial = await readTaskUsage(original.run.taskId, call, before);
assert.match(partial.cost.join(' '), /USD 已知小计 0.000039 · 另有 1 次 Attempt 无法计价/);
const complete = await readTaskUsage(original.run.taskId, call, after);
assert.deepEqual(complete.cost, ['参考费用（估算，非实际扣款）：USD 0.000096']);
