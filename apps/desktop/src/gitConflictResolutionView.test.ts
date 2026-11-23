import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { GitTreeStatus } from '@durio/protocol';
import { gitChangesView, changesPresentation } from './gitChangesView.ts';
import { attachmentLabel, addAttachment, removeAttachment, prefillDraft } from './turnContextView.ts';

const conflict = {
  state: 'ready',
  repository: {
    root: '/ws',
    rootAboveWorkspace: false,
    writesUnavailable: null,
    commitUnavailable: null,
    linkedWorktree: false,
    head: { kind: 'branch', name: 'main' },
    branchCommit: '1111111111111111111111111111111111111111',
    upstream: null,
    operation: 'merge',
    indexLocked: false,
  },
  nested: [],
  entries: [],
  changes: {
    staged: [],
    unstaged: [],
    untracked: [],
    conflicts: [{ path: 'conflict.txt', kind: 'bothModified', binary: false }],
  },
} satisfies GitTreeStatus;

test('a merge conflict group offers an editable ordinary Turn with a removable conflict attachment', () => {
  const group = gitChangesView(conflict, []).groups[0]!;
  assert.equal(group.label, '合并冲突');
  assert.ok(group.resolve, 'the conflict group must offer a resolution draft, without sending it');
  assert.match(group.resolve.input, /解决.*合并冲突/);
  assert.deepEqual(group.resolve.attachments, [{ kind: 'gitConflicts' }]);
  assert.equal(attachmentLabel(group.resolve.attachments[0]!), 'Git 合并冲突（发送时快照）');
  const attachments = addAttachment([{ kind: 'file', path: 'notes.md' }], group.resolve.attachments[0]);
  assert.deepEqual(removeAttachment(attachments, 1), [{ kind: 'file', path: 'notes.md' }]);
});

test('no resolution entry is offered for empty conflicts, unreadable Git, or a previous Workspace', () => {
  const clean = { ...conflict, changes: { ...conflict.changes, conflicts: [] } };
  const states: Array<GitTreeStatus | undefined> = [
    clean,
    { state: 'notRepository', nested: [] },
    { state: 'failed', detail: 'broken' },
    undefined,
  ];
  for (const state of states) {
    assert.ok(gitChangesView(state, []).groups.every((group) => group.resolve === undefined));
  }
  const stale = changesPresentation({ workspaceId: 'old', status: conflict }, 'current', [], '仓库未提交改动');
  assert.equal(stale.groups.length, 0);
});

test('prefilling a resolution preserves the user draft and existing attachments without sending or changing its task', () => {
  const current = { input: '保留我的说明', attachments: [{ kind: 'file' as const, path: 'notes.md' }] };
  const added = { input: '解决合并冲突', attachments: [{ kind: 'gitConflicts' as const }] };
  const filled = prefillDraft(current, added);
  assert.deepEqual(
    prefillDraft({ input: '', attachments: [] }, added),
    added,
    'an empty composer gets just the prepared draft',
  );
  assert.deepEqual(filled, {
    input: '保留我的说明\n\n解决合并冲突',
    attachments: [...current.attachments, ...added.attachments],
  });
  assert.equal(current.input, '保留我的说明', 'prefilling does not mutate the original draft');
  assert.equal(prefillDraft(filled, added).attachments.length, 2, 'the same metadata attachment is not duplicated');
});
