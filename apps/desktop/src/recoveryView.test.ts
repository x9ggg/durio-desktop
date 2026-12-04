import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunSummary } from '@durio/protocol';
import { reconciledNote } from './recoveryView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  projectId: 'p1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  input: 'hi',
  status: { state: 'failed', stage: 'gateway', detail: '宿主已重新启动' },
  output: null,
  traceGap: null,
  acceptedAt: 1,
  endedAt: 2,
  modelRequestCount: 1,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: 2,
  lastAttemptUnreachable: false,
  contentClearedAt: null,
  followupCount: 0,
  pendingFollowupCount: 0,
  pause: null,
  ...over,
});

test('a run the host ended on restart says its execution is gone and how to rebuild it with a new run', () => {
  const note = reconciledNote(run(), false);

  assert.ok(note);
  assert.match(note, /宿主重新启动时仍未结束/);
  assert.match(note, /不会重连、重放工具或恢复旧批准/);
  assert.match(note, /选中后在发送框继续本任务，发送即创建新 Run/);
});

test('once selected the note says the composer is continuing this task with a new run', () => {
  assert.match(reconciledNote(run(), true) ?? '', /发送框正在继续本任务：发送即以新 Run 重建/);
});

test('a run that ended on its own has no rebuild note', () => {
  assert.equal(reconciledNote(run({ reconciledAt: null, status: { state: 'completed' } }), false), null);
});
