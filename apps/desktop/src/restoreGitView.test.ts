import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RestoreChanges, RestoreGitCheck } from '@durio/protocol';
import { restoreGitNotice, restorePrecheckFlow } from './restoreGitView.ts';

test('restore precheck names the captured and current Git positions before continuing', () => {
  const notice = restoreGitNotice({
    state: 'changed',
    headChanged: true,
    captured: { branch: 'main', head: 'abcdef0123456789' },
    current: { branch: 'feature', head: '1234567890abcdef' },
  });
  assert.equal(
    notice,
    '捕获时：main @abcdef01；当前：feature @12345678。HEAD 与捕获时不同。恢复仅还原所选工作文件，保留当前 index；文件版本冲突仍默认整批暂缓。',
  );
});

test('a same-commit branch switch is disclosed without claiming that HEAD changed', () => {
  assert.equal(
    restoreGitNotice({
      state: 'changed',
      headChanged: false,
      captured: { branch: 'main', head: 'abcdef0123456789' },
      current: { branch: 'feature', head: 'abcdef0123456789' },
    }),
    '捕获时：main @abcdef01；当前：feature @abcdef01。分支与捕获时不同（HEAD 相同）。恢复仅还原所选工作文件，保留当前 index；文件版本冲突仍默认整批暂缓。',
  );
});

test('restore waits for the Git warning decision and continues the selected request only once', async () => {
  const restored: RestoreChanges[] = [];
  let shown: string | undefined;
  const request: RestoreChanges = { batchId: 'batch', scope: 'file', paths: ['file.txt'], onConflict: 'holdBatch' };
  const flow = restorePrecheckFlow(
    {
      precheck: async (batchId) => {
        assert.equal(batchId, 'batch');
        return { state: 'changed', headChanged: true, captured: { branch: 'main', head: 'aaaaaaaa' }, current: null };
      },
      restore: (request) => restored.push(request),
    },
    (text) => {
      shown = text;
    },
  );
  await flow.request(request);
  assert.match(shown!, /HEAD 与捕获时不同/, 'the warning must be shown before execution');
  assert.equal(restored.length, 0);
  flow.continue();
  flow.continue();
  assert.deepEqual(restored, [request]);
  assert.equal(shown, undefined);
});

test('cancelled or superseded prechecks cannot restore a stale batch', async () => {
  const restored: RestoreChanges[] = [];
  const reads: Array<(check: RestoreGitCheck) => void> = [];
  const flow = restorePrecheckFlow(
    {
      precheck: () => new Promise((resolve) => reads.push(resolve)),
      restore: (request) => restored.push(request),
    },
    () => {},
  );
  const request: RestoreChanges = { batchId: 'old', scope: 'batch', paths: [], onConflict: 'holdBatch' };
  const old = flow.request(request);
  const fresh = flow.request({ ...request, batchId: 'fresh' });
  assert.equal(reads.length, 2, 'each request must read current HEAD');
  reads[0]!({ state: 'unchanged' });
  await old;
  assert.equal(restored.length, 0);
  reads[1]!({ state: 'unchanged' });
  await fresh;
  assert.equal(restored[0]?.batchId, 'fresh');
  const pending = flow.request(request);
  flow.cancel();
  reads[2]!({ state: 'unchanged' });
  await pending;
  assert.equal(restored.length, 1);
});

test('a cancelled precheck failure stays silent while a current failure remains visible', async () => {
  const rejected: Array<(error: Error) => void> = [];
  const flow = restorePrecheckFlow(
    {
      precheck: () => new Promise((_, reject) => rejected.push(reject)),
      restore: () => assert.fail('a failed precheck cannot start restoring'),
    },
    () => {},
  );
  const request: RestoreChanges = { batchId: 'old', scope: 'batch', paths: [], onConflict: 'holdBatch' };
  const old = flow.request(request);
  flow.cancel();
  rejected[0]!(new Error('late old Workspace failure'));
  await assert.doesNotReject(old, 'a cancelled Workspace must not publish its late error');
  const current = flow.request(request);
  rejected[1]!(new Error('current failure'));
  await assert.rejects(current, /current failure/);
});

test('restore precheck distinguishes unavailable Git information from unchanged HEAD', () => {
  assert.equal(
    restoreGitNotice({ state: 'unavailable', detail: 'HEAD 损坏' }),
    '无法比较捕获时与当前的 HEAD：HEAD 损坏。可以继续按文件版本预检恢复。',
  );
  assert.equal(restoreGitNotice({ state: 'unrecorded' }), undefined);
  assert.equal(restoreGitNotice({ state: 'unchanged' }), undefined);
});

test('restore precheck labels detached, unborn, and removed repositories accurately', () => {
  assert.match(
    restoreGitNotice({
      state: 'changed',
      headChanged: true,
      captured: { branch: 'new', head: null },
      current: { branch: null, head: '1234567890abcdef' },
    })!,
    /^捕获时：new（尚无提交）；当前：游离 HEAD @12345678。/,
  );
  assert.match(
    restoreGitNotice({
      state: 'changed',
      headChanged: true,
      captured: { branch: 'main', head: 'abcdef0123456789' },
      current: null,
    })!,
    /^捕获时：main @abcdef01；当前：不是 Git 仓库。/,
  );
});
