import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import type {
  AddWorkspace,
  GitTreeStatus,
  NotOpenedReason,
  Project,
  ProjectView,
  ProjectWorkspaceView,
  RelocateWorkspace,
  RelocateWorkspacePreview,
  Workspace,
} from '@durio/protocol';
import { notOpenedReasonText, openNotice } from './workspaceView.ts';
import {
  describeAddWorkspaceOutcome,
  describeInstructionsToggle,
  describeProjectWorkspace,
  describeRelocateOutcome,
  describeRelocatePreview,
  describeWorkspaceGitSummary,
  describeWorkspaceWatchState,
  duplicateProjectDisclosure,
  initialWorkspaceManagementState,
  reduceWorkspaceManagement,
  workspaceDisplayName,
} from './workspaceManagementView.ts';

function project(overrides: Partial<Project> = {}): Project {
  return {
    id: '01950000-0000-7000-8000-000000000001',
    name: '全栈工作台',
    createdAt: 100,
    pinnedAt: null,
    archivedAt: null,
    lastOpenedAt: 200,
    activeWorkspaceId: '01950000-0000-7000-8000-000000000010',
    ...overrides,
  };
}

function workspace(overrides: Partial<Workspace> = {}): Workspace {
  return {
    id: '01950000-0000-7000-8000-000000000010',
    projectId: '01950000-0000-7000-8000-000000000001',
    rootPath: '/Users/dev/repos/frontend',
    registeredAt: 100,
    ...overrides,
  };
}

function projectView(p: Project, ws: Workspace): ProjectView {
  const view = { workspace: ws, directory: { state: 'available' as const, empty: false } };
  return { project: p, workspaces: [view], activeWorkspace: view };
}

test('workspaceDisplayName extracts readable basename and never exposes internal UUID', () => {
  assert.equal(workspaceDisplayName('/Users/dev/repos/backend/'), 'backend');
  assert.equal(workspaceDisplayName('/Users/dev/repos/frontend'), 'frontend');
  const row = describeProjectWorkspace({
    workspace: workspace(),
    directory: { state: 'available', empty: false },
    active: true,
    instructionsDisabled: false,
    relocation: null,
  });
  assert.equal(row.name, 'frontend');
  assert.equal(row.canRelocate, false);
  assert.equal(row.relocationBadge, undefined);
  assert.ok(!row.name.includes('01950000'), 'UI display name must not expose UUID');
});

test('describeProjectWorkspace enables relocate only when unavailable and shows Q3 continuity badges', () => {
  const unavailableRow = describeProjectWorkspace({
    workspace: workspace(),
    directory: { state: 'unavailable', problem: { kind: 'missing', detail: 'No such file or directory' } },
    active: false,
    instructionsDisabled: true,
    relocation: null,
  });
  assert.equal(unavailableRow.canRelocate, true);
  assert.equal(unavailableRow.status.label, '目录不可用');

  const preservedRow = describeProjectWorkspace({
    workspace: workspace({ rootPath: '/Users/dev/moved/frontend' }),
    directory: { state: 'available', empty: false },
    active: true,
    instructionsDisabled: false,
    relocation: {
      relocatedAt: 500,
      identityChangedAt: null,
      batchRestoreContinuity: 'preserved',
      readOnlyBatchCount: 0,
    },
  });
  assert.equal(preservedRow.canRelocate, false);
  assert.equal(preservedRow.relocationBadge?.tone, 'ok');
  assert.match(preservedRow.relocationBadge?.label ?? '', /同一目录对象/);
  assert.match(preservedRow.relocationBadge?.detail ?? '', /保持可核对恢复/);

  const brokenRow = describeProjectWorkspace({
    workspace: workspace({ rootPath: '/Users/dev/copied/frontend' }),
    directory: { state: 'available', empty: false },
    active: true,
    instructionsDisabled: false,
    relocation: {
      relocatedAt: 600,
      identityChangedAt: 600,
      batchRestoreContinuity: 'readOnlyBeforeBreak',
      readOnlyBatchCount: 3,
    },
  });
  assert.equal(brokenRow.relocationBadge?.tone, 'active');
  assert.match(brokenRow.relocationBadge?.label ?? '', /目录对象已变更/);
  assert.match(brokenRow.relocationBadge?.detail ?? '', /3 个历史改动批次仅保留只读审阅/);
});

test('add_workspace projection handles active/archived duplicate-project switch disclosures and in-project focus', () => {
  const activeOwner = project({ id: 'p-other', name: '其他活动项目', archivedAt: null });
  const archivedOwner = project({ id: 'p-arch', name: '旧归档项目', archivedAt: 333 });
  const ws = workspace({ rootPath: '/Users/dev/repos/shared' });

  const dupActive: AddWorkspace = {
    outcome: 'belongsToOtherProject',
    workspace: ws,
    ownerProject: activeOwner,
    ownerArchived: false,
    notice: '该目录已登记在项目 其他活动项目 中，不能重复添加到当前项目',
  };
  const projActive = describeAddWorkspaceOutcome(dupActive);
  assert.equal(projActive.notice?.tone, 'err');
  assert.equal(projActive.duplicateOwner?.ownerProjectId, 'p-other');
  assert.equal(projActive.duplicateOwner?.ownerArchived, false);
  assert.equal(projActive.duplicateOwner?.actionKind, 'switchProject');
  assert.equal(projActive.duplicateOwner?.actionLabel, '切换到该项目');
  assert.match(projActive.duplicateOwner?.title ?? '', /其他活动项目/);

  const dupArchived: AddWorkspace = {
    outcome: 'belongsToOtherProject',
    workspace: ws,
    ownerProject: archivedOwner,
    ownerArchived: true,
    notice: '该目录已归属已归档项目 旧归档项目，请先恢复并切换到该项目，不重复登记',
  };
  const projArchived = describeAddWorkspaceOutcome(dupArchived);
  assert.equal(projArchived.duplicateOwner?.ownerArchived, true);
  assert.equal(projArchived.duplicateOwner?.actionKind, 'unarchiveAndSwitch');
  assert.equal(projArchived.duplicateOwner?.actionLabel, '恢复并切换到该项目');
  assert.match(projArchived.duplicateOwner?.description ?? '', /无法重复添加/);

  const alreadyHere: AddWorkspace = {
    outcome: 'alreadyInProject',
    view: { workspace: ws, directory: { state: 'available', empty: false } },
    project: projectView(project(), ws),
    notice: '工作目录 /Users/dev/repos/shared 已在当前项目中，已定位到该目录',
  };
  const projHere = describeAddWorkspaceOutcome(alreadyHere);
  assert.equal(projHere.notice?.tone, 'active');
  assert.equal(projHere.focusedWorkspaceId, ws.id);
  assert.equal(projHere.duplicateOwner, undefined);

  const cancelled = describeAddWorkspaceOutcome({ outcome: 'cancelled' });
  assert.deepEqual(cancelled, {});

  const refused = describeAddWorkspaceOutcome({
    outcome: 'notAdded',
    selected: '/Users/dev/link',
    resolved: '/Users/dev',
    reason: { kind: 'notOpened', reason: { kind: 'homeDirectory' } },
  });
  assert.equal(refused.notice?.tone, 'err');
  assert.match(refused.notice?.text ?? '', /实际位置 \/Users\/dev/);
  assert.match(refused.notice?.text ?? '', /用户主目录/);
});

test('relocate preview explicitly differentiates same-object move vs different-object copy vs unverified per Q3', () => {
  const basePreview: RelocateWorkspacePreview = {
    workspace: workspace({ rootPath: '/Users/dev/old/api' }),
    problem: { kind: 'missing', detail: 'ENOENT' },
    oldPath: '/Users/dev/old/api',
    newPath: '/Users/dev/new/api',
    sameDirectoryObject: true,
    originalIdentityKnown: true,
    historicalBatchCount: 2,
    confirmation: { newPath: '/Users/dev/new/api', identityFingerprint: '01:42' },
  };

  const sameMove = describeRelocatePreview(basePreview);
  assert.equal(sameMove.identityStatus, 'sameObject');
  assert.equal(sameMove.identityBadge, '同一目录对象');
  assert.match(sameMove.continuityNote, /延续原 Workspace 身份、会话历史与权限规则/);
  assert.match(sameMove.restoreSemanticsNote, /2 个历史改动批次/);
  assert.match(sameMove.restoreSemanticsNote, /保持可核对与可恢复能力/);
  assert.doesNotMatch(sameMove.restoreSemanticsNote, /禁止自动写回恢复/);

  const diffCopy = describeRelocatePreview({
    ...basePreview,
    sameDirectoryObject: false,
    originalIdentityKnown: true,
  });
  assert.equal(diffCopy.identityStatus, 'differentObject');
  assert.match(diffCopy.identityBadge, /不同目录对象/);
  assert.match(diffCopy.restoreSemanticsNote, /2 个历史改动批次/);
  assert.match(diffCopy.restoreSemanticsNote, /仅保留只读审阅、禁止自动写回恢复/);
  assert.match(diffCopy.restoreSemanticsNote, /重新定位后新产生的批次可正常恢复/);

  const unknownOrig = describeRelocatePreview({
    ...basePreview,
    problem: { kind: 'unverified' },
    sameDirectoryObject: false,
    originalIdentityKnown: false,
    historicalBatchCount: 0,
  });
  assert.equal(unknownOrig.identityStatus, 'originalIdentityUnknown');
  assert.equal(unknownOrig.identityBadge, '原记录缺少目录身份');
  assert.match(unknownOrig.restoreSemanticsNote, /未保存目录对象身份/);
  assert.match(unknownOrig.restoreSemanticsNote, /仅保留只读审阅、禁止自动写回恢复/);
});

test('relocate refusal discloses already-registered owner project and targetChanged', () => {
  const owner = project({ id: 'p2', name: '项目乙' });
  const conflict: RelocateWorkspace = {
    outcome: 'notRelocated',
    selected: '/Users/dev/other',
    resolved: '/Users/dev/other',
    reason: {
      kind: 'alreadyRegistered',
      workspace: workspace({ projectId: 'p2', rootPath: '/Users/dev/other' }),
      ownerProject: owner,
      ownerArchived: false,
    },
  };
  const projected = describeRelocateOutcome(conflict);
  assert.equal(projected.notice?.tone, 'err');
  assert.equal(projected.duplicateOwner?.ownerProjectId, 'p2');
  assert.equal(projected.duplicateOwner?.actionKind, 'switchProject');

  const swapped = describeRelocateOutcome({
    outcome: 'notRelocated',
    selected: '/Users/dev/new/api',
    resolved: '/Users/dev/new/api',
    reason: { kind: 'targetChanged', expectedPath: '/Users/dev/new/api' },
  });
  assert.equal(swapped.notice?.tone, 'err');
  assert.match(swapped.notice?.text ?? '', /发生了变化/);
  assert.equal(swapped.duplicateOwner, undefined);

  // Verify standalone disclosure helper consistency
  const direct = duplicateProjectDisclosure('/Users/dev/other', owner, false);
  assert.deepEqual(projected.duplicateOwner, direct);
});

test('reduceWorkspaceManagement drives add, duplicate disclosure, and two-step relocate confirm cleanly', () => {
  const ws = workspace();
  const item: ProjectWorkspaceView = {
    workspace: ws,
    directory: { state: 'unavailable', problem: { kind: 'replaced' } },
    active: true,
    instructionsDisabled: false,
    relocation: null,
  };
  let state = initialWorkspaceManagementState([item]);

  state = reduceWorkspaceManagement(state, { type: 'beginAdd' });
  assert.equal(state.busy, 'adding');

  state = reduceWorkspaceManagement(state, {
    type: 'finishAdd',
    outcome: {
      outcome: 'belongsToOtherProject',
      workspace: ws,
      ownerProject: project({ id: 'p-owner', name: '项目甲' }),
      ownerArchived: false,
      notice: '该目录已登记在项目 项目甲 中，不能重复添加到当前项目',
    },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.duplicateOwner?.ownerProjectName, '项目甲');

  state = reduceWorkspaceManagement(state, { type: 'dismissDuplicateOwner' });
  assert.equal(state.duplicateOwner, undefined);

  state = reduceWorkspaceManagement(state, { type: 'beginRelocatePreview' });
  assert.equal(state.busy, 'previewingRelocate');

  state = reduceWorkspaceManagement(state, {
    type: 'finishRelocatePreview',
    outcome: {
      outcome: 'needsConfirmation',
      preview: {
        workspace: ws,
        problem: { kind: 'replaced' },
        oldPath: ws.rootPath,
        newPath: '/Users/dev/repos/frontend-moved',
        sameDirectoryObject: true,
        originalIdentityKnown: true,
        historicalBatchCount: 1,
        confirmation: { newPath: '/Users/dev/repos/frontend-moved', identityFingerprint: 'aa:7' },
      },
    },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.relocateDialog?.identityStatus, 'sameObject');
  assert.equal(state.relocateDialog?.confirming, false);

  state = reduceWorkspaceManagement(state, { type: 'beginRelocateConfirm' });
  assert.equal(state.busy, 'confirmingRelocate');
  assert.equal(state.relocateDialog?.confirming, true);

  state = reduceWorkspaceManagement(state, {
    type: 'finishRelocateConfirm',
    outcome: {
      outcome: 'relocated',
      view: {
        workspace: { ...ws, rootPath: '/Users/dev/repos/frontend-moved' },
        directory: { state: 'available', empty: false },
      },
      oldPath: ws.rootPath,
      sameDirectoryObject: true,
      relocation: {
        relocatedAt: 999,
        identityChangedAt: null,
        batchRestoreContinuity: 'preserved',
        readOnlyBatchCount: 0,
      },
      notice:
        '已重新定位工作目录到 /Users/dev/repos/frontend-moved（同一目录对象，定位前的历史改动批次保持可核对恢复）',
    },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.relocateDialog, undefined);
  assert.equal(state.notice?.tone, 'ok');
  assert.match(state.notice?.text ?? '', /同一目录对象/);
});

test('describeInstructionsToggle, describeWorkspaceGitSummary, and describeWorkspaceWatchState render ProjectPage facts', () => {
  const on = describeInstructionsToggle(false);
  assert.equal(on.enabled, true);
  assert.match(on.label, /AGENTS\.md \/ CLAUDE\.md/);
  assert.match(on.detail, /已开启/);

  const off = describeInstructionsToggle(true);
  assert.equal(off.enabled, false);
  assert.match(off.detail, /已关闭/);
  assert.match(off.detail, /已在途 Run 不受影响/);

  assert.match(describeWorkspaceGitSummary(false, undefined), /目录不可用/);
  assert.match(describeWorkspaceGitSummary(true, undefined, 'git 不可用'), /Git 读取失败：git 不可用/);
  const gitStatus: GitTreeStatus = {
    state: 'ready',
    repository: {
      root: '/Users/dev/repos/frontend',
      rootAboveWorkspace: false,
      writesUnavailable: null,
      commitUnavailable: null,
      linkedWorktree: false,
      head: { kind: 'branch', name: 'feat/b5' },
      branchCommit: 'abc1234',
      upstream: { name: 'origin/feat/b5', ahead: 1, behind: 0 },
      operation: null,
      indexLocked: false,
    },
    entries: [],
    changes: { staged: [], unstaged: [], untracked: [], conflicts: [] },
    nested: [],
  };
  assert.match(describeWorkspaceGitSummary(true, gitStatus), /feat\/b5/);

  const unavailableWatch = describeWorkspaceWatchState(false, { state: 'watching', workspaceId: 'ws-1' });
  assert.equal(unavailableWatch.tone, 'muted');
  assert.equal(unavailableWatch.label, '未监听');

  const watching = describeWorkspaceWatchState(true, { state: 'watching', workspaceId: 'ws-1' });
  assert.equal(watching.tone, 'ok');
  assert.equal(watching.label, '监听中');

  const resyncing = describeWorkspaceWatchState(
    true,
    { state: 'watching', workspaceId: 'ws-1' },
    { kind: 'resyncing' },
  );
  assert.equal(resyncing.tone, 'active');
  assert.equal(resyncing.label, '正在重新同步');
});

test('reduceWorkspaceManagement drives instructions toggle and workspace removal with active-blocker refusal', () => {
  const ws = workspace();
  const item: ProjectWorkspaceView = {
    workspace: ws,
    directory: { state: 'available', empty: false },
    active: true,
    instructionsDisabled: false,
    relocation: null,
  };
  let state = initialWorkspaceManagementState([item]);

  // 说明文件开关切换
  state = reduceWorkspaceManagement(state, { type: 'beginToggleInstructions', workspaceId: ws.id });
  assert.equal(state.busy, 'togglingInstructions');
  assert.equal(state.togglingWorkspaceId, ws.id);

  state = reduceWorkspaceManagement(state, {
    type: 'finishToggleInstructions',
    updated: { ...item, instructionsDisabled: true },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.togglingWorkspaceId, undefined);
  assert.equal(state.workspaces[0]?.instructionsDisabled, true);
  assert.match(state.notice?.text ?? '', /关闭说明文件/);

  // 打开移除确认框 -> 活跃执行拒绝 -> 展示逐项阻塞弹窗
  state = reduceWorkspaceManagement(state, { type: 'openRemoveConfirm', workspace: item });
  assert.equal(state.removeDialog?.workspaceId, ws.id);
  assert.equal(state.removeDialog?.removing, false);

  state = reduceWorkspaceManagement(state, { type: 'beginRemove' });
  assert.equal(state.busy, 'removing');
  assert.equal(state.removeDialog?.removing, true);

  state = reduceWorkspaceManagement(state, {
    type: 'finishRemove',
    outcome: {
      outcome: 'refused',
      reason: {
        kind: 'activeExecutions',
        blockers: [
          {
            kind: 'run',
            id: '01950000-0000-7000-8000-000000000088',
            workspaceId: ws.id,
            workspaceRoot: ws.rootPath,
            label: 'Run：运行测试',
            detail: 'Run 尚未结束，请先等待完成或取消',
          },
        ],
      },
    },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.removeDialog, undefined);
  assert.equal(state.removeBlockers?.workspaceName, 'frontend');
  assert.equal(state.removeBlockers?.blockers.length, 1);

  state = reduceWorkspaceManagement(state, { type: 'dismissRemoveBlockers' });
  assert.equal(state.removeBlockers, undefined);

  // 空闲时重试移除成功并保留清理告警
  state = reduceWorkspaceManagement(state, { type: 'openRemoveConfirm', workspace: item });
  state = reduceWorkspaceManagement(state, { type: 'beginRemove' });
  state = reduceWorkspaceManagement(state, {
    type: 'finishRemove',
    outcome: {
      outcome: 'removed',
      workspace: ws,
      removedAt: 1234,
      project: projectView(project({ activeWorkspaceId: null }), ws),
      deletedDrafts: 1,
      cleanedDirs: ['/data/providers.noindex/pi-sdk/ws-1'],
      cleanupWarnings: ['目录含符号链接，已跳过'],
      notice: '已从项目移除工作目录 frontend',
    },
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.notice?.tone, 'ok');
  assert.deepEqual(state.removeWarnings, ['目录含符号链接，已跳过']);
});

test('Fix 1: reduceWorkspaceManagement tracks active workspace switch and UI exposes switch controls', () => {
  const wsA = workspace({ id: 'ws-a', rootPath: '/Users/dev/repos/frontend' });
  const wsB = workspace({ id: 'ws-b', rootPath: '/Users/dev/repos/backend' });
  const items: ProjectWorkspaceView[] = [
    {
      workspace: wsA,
      directory: { state: 'available', empty: false },
      active: true,
      instructionsDisabled: false,
      relocation: null,
    },
    {
      workspace: wsB,
      directory: { state: 'available', empty: false },
      active: false,
      instructionsDisabled: false,
      relocation: null,
    },
  ];
  let state = initialWorkspaceManagementState(items);

  state = reduceWorkspaceManagement(state, { type: 'beginSelectWorkspace', workspaceId: wsB.id });
  assert.equal(state.busy, 'selectingWorkspace');
  assert.equal(state.selectingWorkspaceId, wsB.id);

  state = reduceWorkspaceManagement(state, {
    type: 'finishSelectWorkspace',
    workspaceId: wsB.id,
    workspaceName: 'backend',
  });
  assert.equal(state.busy, 'idle');
  assert.equal(state.selectingWorkspaceId, undefined);
  assert.equal(state.workspaces.find((w) => w.workspace.id === wsA.id)?.active, false);
  assert.equal(state.workspaces.find((w) => w.workspace.id === wsB.id)?.active, true);
  assert.equal(state.notice?.tone, 'ok');
  assert.match(state.notice?.text ?? '', /backend/);

  state = reduceWorkspaceManagement(state, { type: 'beginSelectWorkspace', workspaceId: wsA.id });
  state = reduceWorkspaceManagement(state, { type: 'failSelectWorkspace', error: '该工作目录已从项目移除' });
  assert.equal(state.busy, 'idle');
  assert.equal(state.notice?.tone, 'err');
  assert.match(state.notice?.text ?? '', /已从项目移除/);

  const projectPageSource = readFileSync(new URL('./ProjectPage.tsx', import.meta.url), 'utf8');
  assert.match(projectPageSource, /设为当前目录/);
  const filesPanelSource = readFileSync(new URL('./FilesPanel.tsx', import.meta.url), 'utf8');
  assert.match(filesPanelSource, /设为当前工作目录/);
});

test('Fix 3: describeWorkspaceWatchState preserves ProjectWatchStatus resyncing, partial, and unavailable directly', () => {
  const resync = describeWorkspaceWatchState(true, { kind: 'resyncing', cause: { kind: 'dropped', detail: 'queue' } });
  assert.equal(resync.tone, 'active');
  assert.equal(resync.label, '正在重新同步');
  assert.match(resync.detail, /queue/);

  const partial = describeWorkspaceWatchState(true, {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'sibling broken',
  });
  assert.equal(partial.tone, 'active');
  assert.match(partial.label, /部分监听中/);
  assert.match(partial.detail, /sibling broken/);

  const unavail = describeWorkspaceWatchState(true, { kind: 'unavailable', detail: 'no fd' });
  assert.equal(unavail.tone, 'err');
  assert.equal(unavail.label, '监听不可用');
  assert.match(unavail.detail, /no fd/);
});

test('Fix 6: all 10 NotOpenedReason variants share a single text source across workspaceView and workspaceManagementView', () => {
  const allReasons: NotOpenedReason[] = [
    { kind: 'rootVolume' },
    { kind: 'homeDirectory' },
    { kind: 'systemDirectory' },
    { kind: 'controlData' },
    { kind: 'invalidPath' },
    { kind: 'busy' },
    { kind: 'directory', problem: { kind: 'missing', detail: 'ENOENT' } },
    { kind: 'unidentifiableVolume', fileSystem: 'exfat' },
    { kind: 'store', detail: 'SQLITE_BUSY' },
    { kind: 'panelFailed', detail: 'dialog closed' },
  ];
  for (const reason of allReasons) {
    const canonical = notOpenedReasonText(reason);
    const openMsg = openNotice({ outcome: 'notOpened', selected: null, resolved: null, reason })?.text ?? '';
    const addMsg =
      describeAddWorkspaceOutcome({
        outcome: 'notAdded',
        selected: null,
        resolved: null,
        reason: { kind: 'notOpened', reason },
      }).notice?.text ?? '';
    const relocateMsg =
      describeRelocateOutcome({
        outcome: 'notRelocated',
        selected: null,
        resolved: null,
        reason: { kind: 'notOpened', reason },
      }).notice?.text ?? '';
    assert.ok(openMsg.endsWith(canonical), `openNotice mismatch for ${reason.kind}: ${openMsg}`);
    assert.ok(addMsg.endsWith(canonical), `addWorkspace mismatch for ${reason.kind}: ${addMsg}`);
    assert.ok(relocateMsg.endsWith(canonical), `relocateWorkspace mismatch for ${reason.kind}: ${relocateMsg}`);
  }
});
