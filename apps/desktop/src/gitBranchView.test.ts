import assert from 'node:assert/strict';
import test from 'node:test';
import { branchPickerView, createBranchAction, latestOnly, switchRefusalView } from './gitBranchView.ts';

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
