import assert from 'node:assert/strict';
import { test } from 'node:test';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const { itemRows, reportView } = await import(pathToFileURL(resolve('apps/desktop/src/verificationView.ts')));

test('the requirement plan row agrees with the current confirmed requirement judgment', () => {
  const item = {
    key: 'requirement', kind: 'requirement', command: null, necessity: 'required',
    reason: '需求符合度需要用户验收', sources: [], adjustment: null,
  };
  const judgment = {
    itemKey: 'requirement', kind: 'requirement', necessity: 'required', conclusion: 'passed',
    basis: '用户确认：checked the requested behavior', evidence: 'confirmation-1', stale: [], held: null,
  };
  const view = {
    taskId: 'task-confirmed', runId: 'run-confirmed',
    plan: { planId: 'plan-1', taskId: 'task-confirmed', version: 1,
      origin: { kind: 'discovered', turnId: 'turn-1' }, createdAt: 1000, items: [item] },
    selection: [], latest: [], problems: [], acceptances: [],
    report: { planVersion: 1, conclusion: 'passed', items: [judgment], gaps: [], unsaved: [], judgedAt: 2000 },
    repair: { startedAt: null, limit: { rounds: 3, minutes: 30, modelRequests: 20 },
      used: { rounds: 0, minutes: 0, modelRequests: 0 }, stalled: 0, stop: null, grants: [] },
  };
  const report = reportView(view);
  const row = itemRows(view)[0];
  assert.equal(report.rows[0].conclusion, '通过');
  assert.equal(row.evidence.conclusion, report.rows[0].conclusion,
    'requirement plan row must reflect the same current requirement judgment shown by VerifyReport');
});
