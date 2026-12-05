import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { ProcessRecovery } from '@durio/protocol';
import { releaseCard, releaseLines, releaseRequest, savingLabel } from './recoveryReleaseView.ts';

export const recovery: ProcessRecovery = {
  id: 'recovery-1',
  runId: 'r1',
  target: { kind: 'toolCall', toolCallId: 'tool-1' },
  command: 'synthetic; never executed',
  workspaceRoot: '/synthetic/workspace',
  processLeader: null,
  processStarted: null,
  collection: { state: 'pending', running: [], detail: '身份不明' },
  recordedAt: 10,
  canConfirm: true,
  release: null,
};

test('an explicit stopped confirmation and explanation bind the release to the displayed Run and object', () => {
  assert.deepEqual(releaseRequest(recovery, true, '  我已检查相关进程已停止  '), {
    recoveryId: 'recovery-1',
    runId: 'r1',
    target: { kind: 'toolCall', toolCallId: 'tool-1' },
    processesStopped: true,
    note: '我已检查相关进程已停止',
  });
});

test('an explanation alone, an unchecked stop assertion, and a stale object cannot release a writer', () => {
  assert.equal(releaseRequest(recovery, false, '已停止'), null);
  assert.equal(releaseRequest(recovery, true, '已停止', true), null);
  assert.equal(releaseRequest(recovery, true, '  '), null);
  assert.equal(releaseRequest(recovery, true, '字'.repeat(1001)), null);
  assert.equal(releaseRequest(recovery, true, '字'.repeat(1000))?.note.length, 1000);
  assert.equal(releaseRequest({ ...recovery, canConfirm: false }, true, '已停止'), null);
});

test('only an available pending object exposes the two-step confirmation flow', () => {
  assert.deepEqual(releaseCard(recovery, false), {
    title: '原收束记录待核对',
    subject: 'Run r1 · ToolCall tool-1',
    canOpen: true,
    canSubmit: false,
  });
  assert.equal(releaseCard(recovery, true).canSubmit, true);
  const unavailable = { ...recovery, canConfirm: false };
  assert.equal(releaseCard(unavailable, false).canOpen, false);
  assert.equal(releaseCard(unavailable, true).canSubmit, false);
  assert.equal(
    releaseCard(
      {
        ...unavailable,
        target: { kind: 'instance', instanceId: 'i1', sessionId: 's1' },
        release: { confirmedAt: 20, note: '已停止', applies: true },
      },
      false,
    ).title,
    '用户确认、未经核对',
  );
  assert.equal(
    releaseCard({ ...recovery, target: { kind: 'instance', instanceId: 'i1', sessionId: 's1' } }, false).subject,
    'Run r1 · 实例 i1（终端 s1）',
  );
  assert.equal(savingLabel(true), '正在保存确认…');
  assert.equal(savingLabel(false), '保存用户确认并解除此对象占用');
});

test('the view keeps a user confirmation distinct from the original unknown process facts', () => {
  const lines = releaseLines({
    ...recovery,
    canConfirm: false,
    release: { confirmedAt: 20, note: '人工已核实停止', applies: true },
  });
  assert.match(lines.join('\n'), /用户确认、未经核对/);
  assert.match(lines.join('\n'), /说明：人工已核实停止/);
  assert.match(lines.join('\n'), /已存 PID：未记录/);
  assert.match(lines.join('\n'), /没有已存成员 PID/);
  assert.doesNotMatch(lines.join('\n'), /OS 核对成功|已核对收束|exit 0/);
});

test('a historical confirmation that no longer matches the object remains visibly inapplicable', () => {
  assert.match(
    releaseLines({ ...recovery, release: { confirmedAt: 20, note: '旧说明', applies: false } }).join('\n'),
    /历史确认不适用于当前对象/,
  );
});

test('visible recorded process clues remain clues and an unavailable object has no confirmation action', () => {
  const recorded = releaseLines({
    ...recovery,
    processLeader: 42,
    processStarted: 123456,
    collection: { state: 'pending', running: [42, 43], detail: '原记录' },
  }).join('\n');
  assert.match(recorded, /已存 PID：42；启动时刻（微秒）：123456/);
  assert.match(recorded, /原进程组已存成员 PID（历史记录）：42、43/);
  assert.match(
    releaseLines({ ...recovery, processLeader: 0, processStarted: 0 }).join('\n'),
    /已存 PID：0；启动时刻（微秒）：0/,
  );
  assert.match(releaseLines({ ...recovery, canConfirm: false }).join('\n'), /不能沿用此确认入口/);
  assert.match(
    releaseLines({ ...recovery, collection: { state: 'collected', forced: false }, canConfirm: false }).join('\n'),
    /没有已存成员 PID/,
  );
});

test('票 176: standalone background job with runId=null renders job identity and binds null runId cleanly', () => {
  const standalone: ProcessRecovery = {
    ...recovery,
    id: 'rec-standalone',
    runId: null,
    jobId: 'job-solo',
    target: { kind: 'instance', instanceId: 'i-solo', sessionId: 's-solo' },
  };
  const card = releaseCard(standalone, false);
  assert.equal(card.subject, '独立后台作业 job-solo · 实例 i-solo（终端 s-solo）');
  assert.equal(card.canOpen, true);
  assert.deepEqual(releaseRequest(standalone, true, '确认旧进程已停止'), {
    recoveryId: 'rec-standalone',
    runId: null,
    target: { kind: 'instance', instanceId: 'i-solo', sessionId: 's-solo' },
    processesStopped: true,
    note: '确认旧进程已停止',
  });
});
