import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { TaskStopReport } from '@durio/protocol';
import { summarizeTaskStopReport, taskStopKindLabel } from './taskStopView.ts';

function emptyReport(over: Partial<TaskStopReport> = {}): TaskStopReport {
  return {
    taskId: 'task-1',
    includeBackgroundJobs: false,
    stopped: [],
    stopping: [],
    cancelledQueued: [],
    pendingUnsettled: [],
    skipped: [],
    failed: [],
    associatedBackgroundJobs: [],
    ...over,
  };
}

test('summarizeTaskStopReport formats idle task cleanly without fabricating stopped items', () => {
  const summary = summarizeTaskStopReport(emptyReport());
  assert.equal(summary.tone, 'ok');
  assert.match(summary.headline, /没有活跃 Run/);
  assert.deepEqual(summary.sections, []);
  assert.deepEqual(summary.associatedJobs, []);
});

test('summarizeTaskStopReport lists skipped associated jobs separately when includeBackgroundJobs is false', () => {
  const summary = summarizeTaskStopReport(
    emptyReport({
      stopping: [{ kind: 'run', id: 'r1', label: 'fix tests', reason: '已请求停止' }],
      cancelledQueued: [{ kind: 'queuedRun', id: 'q1', label: 'follow up', reason: '已取消排队项' }],
      skipped: [{ kind: 'backgroundJob', id: 'j1', label: 'pnpm dev', reason: '默认不连带停止关联后台作业' }],
      associatedBackgroundJobs: [
        {
          jobId: 'j1',
          instanceId: 'i1',
          sessionId: 's1',
          command: 'pnpm dev',
          workspaceLabel: 'app',
          state: 'suspended',
          readOnlyVerified: false,
        },
      ],
    }),
  );
  assert.equal(summary.tone, 'active');
  assert.match(summary.headline, /正在停止 1 项/);
  assert.match(summary.headline, /已取消排队 1 项/);
  assert.match(summary.headline, /另有 1 个关联后台作业保持运行/);
  assert.deepEqual(
    summary.sections.map((s) => s.key),
    ['stopping', 'cancelledQueued', 'skipped'],
  );
  assert.deepEqual(summary.associatedJobs, [
    {
      jobId: 'j1',
      command: 'pnpm dev',
      workspaceLabel: 'app',
      stateLabel: '进程组已挂起',
      accessBadge: '可写（持写锁）',
    },
  ]);
  assert.equal(taskStopKindLabel('backgroundJob'), '后台作业');
  assert.equal(taskStopKindLabel('queuedRun'), '排队 Run');
});

test('summarizeTaskStopReport elevates tone to err when pendingUnsettled or failed items exist', () => {
  const summary = summarizeTaskStopReport(
    emptyReport({
      includeBackgroundJobs: true,
      pendingUnsettled: [{ kind: 'unsettledProcess', id: 'c1', label: 'sleep 99', reason: '收束未确认' }],
      associatedBackgroundJobs: [
        {
          jobId: 'j2',
          instanceId: 'i2',
          sessionId: 's2',
          command: 'tail -f app.log',
          workspaceLabel: 'docs',
          state: 'running',
          readOnlyVerified: true,
        },
      ],
    }),
  );
  assert.equal(summary.tone, 'err');
  assert.equal(summary.associatedJobs[0]?.accessBadge, '已核实只读');
  assert.match(summary.headline, /收束未决 1 项/);
  assert.doesNotMatch(summary.headline, /保持运行/);
});

test('summarizeTaskStopReport handles single-item tone and headline boundaries for every bucket', () => {
  const item = { kind: 'run' as const, id: 'r1', label: 'cmd', reason: 'reason' };

  const onlyStopped = summarizeTaskStopReport(emptyReport({ stopped: [item] }));
  assert.equal(onlyStopped.tone, 'ok');
  assert.equal(onlyStopped.headline, '已停止 1 项');

  const onlyStopping = summarizeTaskStopReport(emptyReport({ stopping: [item] }));
  assert.equal(onlyStopping.tone, 'active');
  assert.equal(onlyStopping.headline, '正在停止 1 项');

  const onlySkipped = summarizeTaskStopReport(emptyReport({ skipped: [item] }));
  assert.equal(onlySkipped.tone, 'active');
  assert.equal(onlySkipped.headline, '已跳过 1 项');

  const onlyFailed = summarizeTaskStopReport(emptyReport({ failed: [item] }));
  assert.equal(onlyFailed.tone, 'err');
  assert.equal(onlyFailed.headline, '失败 1 项');
});
