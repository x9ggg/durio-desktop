import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { QuitResource } from '@durio/protocol';
import { quitResourceStateLabel, summarizeQuitResources } from './quitController.ts';

test('quitResourceStateLabel distinguishes paused runs from active and stopping runs', () => {
  assert.equal(quitResourceStateLabel('active'), '运行中');
  assert.equal(quitResourceStateLabel('paused'), '已暂停');
  assert.equal(quitResourceStateLabel('stopping'), '正在停止');
  assert.equal(quitResourceStateLabel('ended'), '已结束');
  assert.equal(quitResourceStateLabel('unresolved'), '未决');
});

test('summarizeQuitResources counts running and paused runs separately while ignoring terminals', () => {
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
      kind: 'terminal',
      id: 't1',
      label: '终端',
      workspaceRoot: '/ws',
      state: 'active',
      detail: '仍在运行',
    },
  ];
  assert.deepEqual(summarizeQuitResources(resources), { runningRuns: 1, pausedRuns: 1 });
});
