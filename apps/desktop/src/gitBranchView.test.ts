import assert from 'node:assert/strict';
import test from 'node:test';
import type { GitBranches } from '@durio/protocol';
import {
  branchFlow,
  branchPickerView,
  createBranchAction,
  latestOnly,
  switchRefusalView,
  type BranchRead,
} from './gitBranchView.ts';

test('BranchPicker distinguishes current, remote and occupied choices and explains unavailable switching', () => {
  const choices = {
    head: { kind: 'branch' as const, name: 'main' },
    unavailable: null,
    branches: [
      { name: 'main', kind: 'local' as const, current: true, occupiedAt: null, unavailable: '「main」已是当前分支' },
      {
        name: 'topic',
        kind: 'local' as const,
        current: false,
        occupiedAt: '/other-worktree',
        unavailable: '分支「topic」已在其他 worktree 打开：/other-worktree',
      },
      { name: 'origin/feature', kind: 'remote' as const, current: false, occupiedAt: null, unavailable: null },
    ],
  };
  const view = branchPickerView(choices);
  assert.equal(view.title, 'main', 'the picker must show the current branch');
  assert.deepEqual(
    view.rows.map(({ label, disabled }) => ({ label, disabled })),
    [
      { label: 'main · 当前分支', disabled: true },
      { label: 'topic · 已在其他 worktree 打开：/other-worktree', disabled: true },
      { label: 'origin/feature · 远端跟踪分支', disabled: false },
    ],
  );
  const detached = branchPickerView({ ...choices, head: { kind: 'detached', sha: '1234567890abcdef' } });
  assert.equal(detached.createLabel, '从这里创建分支');
  assert.equal(detached.title, '游离 HEAD @12345678', 'a detached HEAD shows its short SHA');
  const held = branchPickerView({ ...choices, unavailable: '有未收束的写入 Run' });
  assert.equal(held.disabled, true);
  assert.equal(held.reason, '有未收束的写入 Run');
  assert(held.rows.every((row) => row.disabled));
  assert.equal(branchPickerView(choices, true).disabled, true);
  assert.equal(branchPickerView(undefined).disabled, true, 'no stale choices before a successful read');
});

test('a row the host cannot switch to is disabled and says why, so it is never clicked only to be refused', () => {
  const view = branchPickerView({
    head: { kind: 'branch', name: 'main' },
    unavailable: null,
    branches: [
      {
        name: 'origin/feature',
        kind: 'remote',
        current: false,
        occupiedAt: null,
        unavailable: '分支「feature」已存在',
      },
      { name: 'origin/fresh', kind: 'remote', current: false, occupiedAt: null, unavailable: null },
    ],
  });
  assert.deepEqual(
    view.rows.map(({ label, disabled }) => ({ label, disabled })),
    [
      { label: 'origin/feature · 分支「feature」已存在', disabled: true },
      { label: 'origin/fresh · 远端跟踪分支', disabled: false },
    ],
  );
});

test('choosing a branch row asks to switch locally or to track a remote branch, and creation needs a name', () => {
  const view = branchPickerView({
    head: { kind: 'branch', name: 'main' },
    unavailable: null,
    branches: [
      { name: 'topic', kind: 'local', current: false, occupiedAt: null, unavailable: null },
      { name: 'origin/feature', kind: 'remote', current: false, occupiedAt: null, unavailable: null },
    ],
  });
  assert.deepEqual(
    view.rows.map((row) => row.action),
    [
      { kind: 'switchBranch', name: 'topic' },
      { kind: 'trackBranch', remote: 'origin/feature' },
    ],
  );
  assert.deepEqual(createBranchAction('  feature/x '), { kind: 'createBranch', name: 'feature/x' });
  assert.equal(createBranchAction('   '), undefined, 'an empty name submits nothing');
});

test('a refused switch lists the blocking files and offers only cancel and go commit', () => {
  const refused = switchRefusalView({ workspaceId: 'w', working: false, blocked: ['a.txt', 'new.txt'] });
  assert.equal(refused.hidden, false);
  assert.deepEqual(refused.files, ['a.txt', 'new.txt']);
  assert.deepEqual(refused.actions, ['取消', '先去提交']);
  assert.match(refused.text, /未提交/);
  assert.match(refused.text, /工作区与暂存区未改动/);
  assert.equal(switchRefusalView({ working: false }).hidden, true);
});

test('a branch list read after the picker moved on is not shown', () => {
  const shown: string[] = [];
  const first = latestOnly<string>((value) => shown.push(value));
  first.show('current read');
  first.cancel();
  first.show('late read for the previous Workspace');
  assert.deepEqual(shown, ['current read']);
});

function branchList(name: string): GitBranches {
  return {
    head: { kind: 'branch', name },
    unavailable: null,
    branches: [{ name, kind: 'local', current: true, occupiedAt: null, unavailable: `「${name}」已是当前分支` }],
  };
}

function pendingBranches() {
  const reads: Array<{ resolve: (value: GitBranches) => void; reject: (error: Error) => void }> = [];
  const views: BranchRead[] = [];
  const flow = branchFlow(
    () => new Promise<GitBranches>((resolve, reject) => reads.push({ resolve, reject })),
    (view) => views.push(view),
  );
  const at = (index: number) => {
    const read = reads[index];
    assert.ok(read, `branch read ${index} must be in flight`);
    return read;
  };
  return { flow, views, at };
}

test('a reread after a status or panel change keeps the shown branches until the new list arrives (ticket 108)', async () => {
  const { flow, views, at } = pendingBranches();
  const first = flow.refresh();
  assert.equal(branchPickerView(views.at(-1)?.branches).title, '分支读取中…', 'nothing read yet still says loading');
  at(0).resolve(branchList('main'));
  await first;
  assert.deepEqual(views.at(-1), { branches: branchList('main') });
  const again = flow.refresh();
  assert.deepEqual(
    views.at(-1),
    { branches: branchList('main') },
    'the picker keeps the shown branches while it rereads',
  );
  const during = branchPickerView(views.at(-1)?.branches, true);
  assert.deepEqual([during.title, during.disabled], ['main', true], 'a panel operation keeps the list, disabled');
  at(1).resolve(branchList('topic'));
  await again;
  assert.deepEqual(views.at(-1), { branches: branchList('topic') }, 'the new list replaces the shown one');
});

test('a failed branch reread shows the reason without the previous choices, and an older read never wins (ticket 108)', async () => {
  const { flow, views, at } = pendingBranches();
  const first = flow.refresh();
  at(0).resolve(branchList('main'));
  await first;
  const failed = flow.refresh();
  at(1).reject(new Error('仓库不可读'));
  await failed;
  assert.deepEqual(views.at(-1), { error: '分支读取失败：Error: 仓库不可读' });
  assert.equal(branchPickerView(views.at(-1)?.branches).title, '分支读取中…');
  const stale = flow.refresh();
  const fresh = flow.refresh();
  at(3).resolve(branchList('fresh'));
  await fresh;
  at(2).resolve(branchList('stale'));
  await stale;
  assert.deepEqual(views.at(-1), { branches: branchList('fresh') }, 'an older read cannot overwrite a newer one');
  const late = flow.refresh();
  flow.dispose();
  const count = views.length;
  at(4).resolve(branchList('late'));
  await late;
  assert.equal(views.length, count, 'a disposed picker receives no late list');
});
