import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { QuitResource } from '@durio/protocol';
import { partitionQuitResources, quitResourceStateLabel, summarizeQuitResources } from './quitController.ts';

test('quitResourceStateLabel distinguishes paused, queued, active, and stopping runs', () => {
  assert.equal(quitResourceStateLabel('active'), '运行中');
  assert.equal(quitResourceStateLabel('paused'), '已暂停');
  assert.equal(quitResourceStateLabel('queued'), '排队中');
  assert.equal(quitResourceStateLabel('stopping'), '正在停止');
  assert.equal(quitResourceStateLabel('ended'), '已结束');
  assert.equal(quitResourceStateLabel('unresolved'), '未决');
});

test('summarizeQuitResources and partitionQuitResources separate queued runs from active/paused runs', () => {
  const resources: QuitResource[] = [
    {
      kind: 'run',
      id: 'r1',
      label: 'Run r1',
      workspaceRoot: '/ws',
      state: 'active',
      detail: 'Run 尚未结束',
    },
    {
      kind: 'run',
      id: 'r2',
      label: 'Run r2',
      workspaceRoot: '/ws',
      state: 'paused',
      detail: 'Run 已暂停；确认退出后会协调停止',
    },
    {
      kind: 'queuedRun',
      id: 'q1',
      label: '排队：后续任务',
      workspaceRoot: '/ws',
      state: 'queued',
      detail: '已达并发上限（当前 2/2），等待空闲槽位',
    },
    {
      kind: 'terminal',
      id: 't1',
      label: '终端',
      workspaceRoot: '/ws',
      state: 'active',
      detail: '仍在运行',
    },
  ];
  assert.deepEqual(summarizeQuitResources(resources), { runningRuns: 1, pausedRuns: 1, queuedRuns: 1 });
  const parts = partitionQuitResources(resources);
  assert.equal(parts.activeResources.length, 3);
  assert.deepEqual(
    parts.queuedResources.map((r) => r.id),
    ['q1'],
  );
});
