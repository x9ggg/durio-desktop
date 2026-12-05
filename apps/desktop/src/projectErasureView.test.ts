import assert from 'node:assert/strict';
import test from 'node:test';
import type {
  EraseProjectOutcome,
  ExecutionBlocker,
  ExecutionBlockerKind,
  InAppCopy,
  Project,
  ProjectErasurePreview,
  ProjectWorkspaceView,
  RemoveWorkspace,
  StorageUsage,
  Workspace,
} from '@durio/protocol';
import {
  BLOCKER_KIND_LABEL,
  confirmProjectErasure,
  confirmWorkspaceRemoval,
  describeEraseProjectOutcome,
  describeExecutionBlocker,
  describeRemoveWorkspaceOutcome,
  describeStorageUsage,
  formatBytes,
  HONEST_EXTERNAL_COPIES_NOTE,
  HONEST_NOT_SECURE_ERASE_NOTE,
  initialProjectErasureState,
  projectCopyChoice,
  reduceProjectErasure,
} from './projectErasureView.ts';

function sampleProject(overrides: Partial<Project> = {}): Project {
  return {
    id: '01960000-0000-7000-8000-000000000001',
    name: '项目甲',
    createdAt: 1_700_000_000_000,
    pinnedAt: null,
    archivedAt: null,
    lastOpenedAt: 1_700_000_050_000,
    activeWorkspaceId: '01960000-0000-7000-8000-000000000010',
    ...overrides,
  };
}

function sampleWorkspace(overrides: Partial<Workspace> = {}): Workspace {
  return {
    id: '01960000-0000-7000-8000-000000000010',
    projectId: '01960000-0000-7000-8000-000000000001',
    rootPath: '/Users/dev/repos/service-a',
    registeredAt: 1_700_000_000_000,
    ...overrides,
  };
}

function sampleCopies(): InAppCopy[] {
  return [
    {
      kind: 'snapshot',
      path: '/Users/dev/Library/Application Support/durio/backups/core-v54-0196.db',
      savedAt: 1_700_000_100_000,
      outcome: null,
    },
    {
      kind: 'failedSnapshot',
      path: '/Users/dev/Library/Application Support/durio/backups/core-v54-0197.db.partial',
      savedAt: 1_700_000_200_000,
      outcome: null,
    },
    {
      kind: 'replaced',
      path: '/Users/dev/Library/Application Support/durio/replaced/core-1700000300000',
      savedAt: 1_700_000_300_000,
      outcome: null,
    },
  ];
}

function samplePreview(overrides: Partial<ProjectErasurePreview> = {}): ProjectErasurePreview {
  return {
    project: sampleProject(),
    activeWorkspaceCount: 2,
    removedWorkspaceCount: 1,
    workspacePaths: ['/Users/dev/repos/service-a', '/Users/dev/repos/service-b'],
    rowCounts: {
      workspaces: 3,
      runs: 5,
      sessions: 2,
      tasks: 4,
      changeBatches: 3,
      codeCheckpoints: 6,
      terminals: 2,
      gitOperations: 1,
      drafts: 1,
      totalRows: 48,
    },
    coreDbEstimatedBytes: 12_288,
    exclusiveBlobBytes: 4_096,
    exclusiveBlobCount: 2,
    sharedBlobBytes: 2_048,
    sharedBlobCount: 1,
    sharedBlobPaths: ['shared-guide.md'],
    derivedDirs: ['/data/providers.noindex/pi-sdk/ws-1', '/data/index.noindex/ws-1'],
    derivedBytes: 8_192,
    copies: sampleCopies(),
    copiesUnverified: null,
    warnings: [],
    blockers: [],
    ...overrides,
  };
}

test('formatBytes and describeStorageUsage project both project-level and global app-data breakdowns', () => {
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(-5), '0 B');
  assert.equal(formatBytes(512), '512 B');
  assert.equal(formatBytes(2048), '2.0 KiB');
  assert.equal(formatBytes(150 * 1024 * 1024), '150 MiB');

  const usage: StorageUsage = {
    project: {
      projectId: '01960000-0000-7000-8000-000000000001',
      projectName: '项目甲',
      coreDbEstimatedBytes: 24_576,
      rowCounts: {
        workspaces: 2,
        runs: 3,
        sessions: 1,
        tasks: 2,
        changeBatches: 1,
        codeCheckpoints: 2,
        terminals: 1,
        gitOperations: 1,
        drafts: 1,
        totalRows: 30,
      },
      exclusiveBlobBytes: 10_240,
      exclusiveBlobCount: 4,
      sharedBlobBytes: 3_072,
      sharedBlobCount: 2,
      providersBytes: 5_120,
      indexBytes: 1_024,
      copiesBytes: 512,
    },
    global: {
      dataArea: '/Users/dev/Library/Application Support/durio',
      coreDbBytes: 102_400,
      blobsBytes: 51_200,
      providersBytes: 20_480,
      backupsBytes: 30_720,
      backupsCount: 2,
      replacedBytes: 15_360,
      replacedCount: 1,
      totalBytes: 220_160,
    },
    warnings: ['无法读取部分派生目录元数据'],
  };

  const view = describeStorageUsage(usage);
  assert.equal(view.projectName, '项目甲');
  assert.equal(view.projectRows.length, 4);
  assert.equal(view.projectRows[0]?.value, '24.0 KiB');
  assert.match(view.projectRows[0]?.detail ?? '', /共 30 条记录/);
  assert.match(view.projectRows[0]?.detail ?? '', /2 个工作目录/);
  assert.equal(view.projectRows[1]?.value, '10.0 KiB');
  assert.match(view.projectRows[1]?.detail ?? '', /4 份独占对象/);
  assert.equal(view.projectRows[2]?.value, '3.0 KiB');
  assert.match(view.projectRows[2]?.detail ?? '', /2 份共享对象/);
  assert.match(view.projectRows[3]?.detail ?? '', /providers\.noindex\/ 5\.0 KiB/);
  assert.match(view.projectRows[3]?.detail ?? '', /index\.noindex\/ 1\.0 KiB/);
  assert.match(view.projectRows[3]?.detail ?? '', /copies\/ 512 B/);

  assert.equal(view.globalRows.length, 6);
  assert.equal(view.globalRows[0]?.value, '100 KiB');
  assert.equal(view.globalRows[3]?.detail, '共 2 份文件');
  assert.equal(view.globalRows[4]?.detail, '共 1 项');
  assert.equal(view.globalRows[5]?.detail, usage.global.dataArea);
  assert.deepEqual(view.warnings, ['无法读取部分派生目录元数据']);
});

test('confirmProjectErasure covers delete/preserve scopes, shared blobs, unchecked copies, and honest disclosures', () => {
  const preview = samplePreview();
  const dialog = confirmProjectErasure(preview);

  assert.equal(dialog.canConfirm, true);
  assert.match(dialog.title, /彻底清除项目「项目甲」/);
  assert.ok(!dialog.title.includes('01960000'), 'title must never leak internal UUID');

  // 删除范围
  assert.ok(dialog.deleteScope.some((line) => line.includes('活动 2 个、已移除 1 个')));
  assert.ok(dialog.deleteScope.some((line) => line.includes('2 份') && line.includes('4.0 KiB')));
  assert.ok(dialog.deleteScope.some((line) => line.includes('providers.noindex/')));
  assert.ok(dialog.deleteScope.some((line) => line.includes('ProjectErasure')));

  // 保留范围（磁盘、全局配置、其他项目）
  assert.ok(dialog.preserveScope.some((line) => line.includes('磁盘上的项目文件夹')));
  assert.ok(dialog.preserveScope.some((line) => line.includes('模型服务配置') && line.includes('价格簿')));
  assert.ok(dialog.preserveScope.some((line) => line.includes('其他项目')));

  // 共享附件提示
  assert.match(dialog.sharedBlobNotice, /1 份附件或内容对象/);
  assert.match(dialog.sharedBlobNotice, /shared-guide\.md/);
  assert.match(dialog.sharedBlobNotice, /自动保留/);

  // 应用内副本逐份默认全部不勾选
  assert.equal(dialog.copies.length, 3);
  for (const copy of dialog.copies) {
    assert.equal(copy.defaultChecked, false);
  }
  assert.match(dialog.copiesNote ?? '', /默认全部不勾选/);

  // 诚实披露：外部副本、Time Machine、普通文件删除
  assert.deepEqual(dialog.honestDisclosures, [HONEST_EXTERNAL_COPIES_NOTE, HONEST_NOT_SECURE_ERASE_NOTE]);
  assert.match(HONEST_EXTERNAL_COPIES_NOTE, /外部副本/);
  assert.match(HONEST_EXTERNAL_COPIES_NOTE, /Time Machine/);
  assert.match(HONEST_NOT_SECURE_ERASE_NOTE, /不是密码学意义上的安全擦除/);

  // 无共享附件时的提示、副本未核实说明与派生目录读取告警（绝不假称「当前无残留」）
  const noShared = confirmProjectErasure(
    samplePreview({
      sharedBlobCount: 0,
      sharedBlobBytes: 0,
      sharedBlobPaths: [],
      derivedDirs: [],
      derivedBytes: 0,
      copies: [],
      copiesUnverified: '无法读取 backups/ 目录：权限不足',
      warnings: ['无法读取 /data/providers.noindex/pi-sdk：Permission denied'],
    }),
  );
  assert.match(noShared.sharedBlobNotice, /当前没有与其他项目共享的附件/);
  assert.equal(noShared.copies.length, 0);
  assert.equal(noShared.copiesNote, null);
  assert.equal(noShared.copiesUnverified, '无法读取 backups/ 目录：权限不足');
  assert.deepEqual(noShared.warnings, ['无法读取 /data/providers.noindex/pi-sdk：Permission denied']);
  assert.ok(noShared.deleteScope.some((line) => line.includes('部分目录无法读取')));
  assert.ok(!noShared.deleteScope.some((line) => line.includes('当前无残留')));
});

test('projectCopyChoice sends only copies both shown in preview and explicitly ticked', () => {
  const preview = samplePreview();
  const none = projectCopyChoice(preview, []);
  assert.equal(none.shown.length, 3);
  assert.deepEqual(none.delete, []);

  const partial = projectCopyChoice(preview, [preview.copies[1]!.path, '/unshown/new-snapshot-appeared-later.db']);
  assert.equal(partial.shown.length, 3);
  assert.deepEqual(partial.delete, [preview.copies[1]!.path]);
});

test('blocker formatting covers all 8 Q6 ExecutionBlockerKind variants without leaking UUIDs and disables confirm', () => {
  const kinds: ExecutionBlockerKind[] = [
    'run',
    'pausedRun',
    'queuedRun',
    'terminal',
    'backgroundJob',
    'gitOperation',
    'unsettledProcess',
    'restoringBatch',
  ];
  const blockers: ExecutionBlocker[] = kinds.map((kind, index) => ({
    kind,
    id: `01960000-0000-7000-8000-00000000009${index}`,
    workspaceId: '01960000-0000-7000-8000-000000000010',
    workspaceRoot: '/Users/dev/repos/service-a',
    label: `资源-${index}`,
    detail: `阻断原因-${index}`,
  }));

  for (const blocker of blockers) {
    const formatted = describeExecutionBlocker(blocker);
    assert.equal(formatted.kindLabel, BLOCKER_KIND_LABEL[blocker.kind]);
    assert.equal(formatted.workspaceName, 'service-a');
    assert.match(formatted.summaryLine, new RegExp(`^\\[${BLOCKER_KIND_LABEL[blocker.kind]}\\]`));
    assert.ok(!formatted.summaryLine.includes('01960000'), 'summary line must never leak internal UUID');
  }

  const blockedDialog = confirmProjectErasure(samplePreview({ blockers }));
  assert.equal(blockedDialog.canConfirm, false);
  assert.match(blockedDialog.title, /无法彻底清除/);
  assert.equal(blockedDialog.blockers.length, 8);
});

test('confirmWorkspaceRemoval and describeRemoveWorkspaceOutcome project soft removal, warnings, and Q6 refusals', () => {
  const ws = sampleWorkspace();
  const item: ProjectWorkspaceView = {
    workspace: ws,
    directory: { state: 'available', empty: false },
    active: true,
    instructionsDisabled: false,
    relocation: null,
  };
  const dialog = confirmWorkspaceRemoval(item);
  assert.equal(dialog.workspaceName, 'service-a');
  assert.ok(!dialog.title.includes('01960000'));
  assert.ok(dialog.deleteScope.some((line) => line.includes('草稿')));
  assert.ok(dialog.deleteScope.some((line) => line.includes('providers.noindex/')));
  assert.ok(dialog.preserveScope.some((line) => line.includes('Workspace 已移除')));
  assert.ok(dialog.preserveScope.some((line) => line.includes('绝不触碰磁盘')));

  const removed: RemoveWorkspace = {
    outcome: 'removed',
    workspace: ws,
    removedAt: 1_700_000_500_000,
    project: { project: sampleProject({ activeWorkspaceId: null }), workspaces: [], activeWorkspace: null },
    deletedDrafts: 2,
    cleanedDirs: ['/data/providers.noindex/pi-sdk/ws-1'],
    cleanupWarnings: ['符号链接已跳过'],
    notice: '已从项目移除工作目录 service-a',
  };
  const okProj = describeRemoveWorkspaceOutcome(removed);
  assert.equal(okProj.ok, true);
  assert.equal(okProj.tone, 'ok');
  assert.deepEqual(okProj.warnings, ['符号链接已跳过']);

  const refused: RemoveWorkspace = {
    outcome: 'refused',
    reason: {
      kind: 'activeExecutions',
      blockers: [
        {
          kind: 'pausedRun',
          id: '01960000-0000-7000-8000-000000000099',
          workspaceId: ws.id,
          workspaceRoot: ws.rootPath,
          label: 'Run：修复测试',
          detail: 'Run 处于已暂停状态，请先恢复结束或取消',
        },
      ],
    },
  };
  const refusedProj = describeRemoveWorkspaceOutcome(refused);
  assert.equal(refusedProj.ok, false);
  assert.equal(refusedProj.tone, 'err');
  assert.equal(refusedProj.blockers?.length, 1);
  assert.match(refusedProj.blockers?.[0]?.summaryLine ?? '', /\[已暂停的 Run\]/);

  const already = describeRemoveWorkspaceOutcome({
    outcome: 'refused',
    reason: { kind: 'alreadyRemoved', workspaceId: ws.id },
  });
  assert.equal(already.ok, false);
  assert.equal(already.tone, 'active');

  const missing = describeRemoveWorkspaceOutcome({
    outcome: 'refused',
    reason: { kind: 'workspaceNotFound', workspaceId: ws.id },
  });
  assert.equal(missing.ok, false);
  assert.equal(missing.tone, 'err');
});

test('describeEraseProjectOutcome formats per-copy outcomes and active-execution refusals', () => {
  const erased: EraseProjectOutcome = {
    outcome: 'erased',
    projectId: 'p1',
    projectName: '项目甲',
    erasedAt: 1_700_000_900_000,
    currentProject: null,
    deletedWorkspaces: 2,
    releasedBlobCount: 3,
    sharedBlobsKeptCount: 1,
    cleanedDirs: ['/data/providers.noindex/pi-sdk/ws-1'],
    copies: [
      { kind: 'snapshot', path: '/data/backups/a.db', savedAt: 1, outcome: { kind: 'deleted' } },
      { kind: 'snapshot', path: '/data/backups/b.db', savedAt: 2, outcome: { kind: 'kept' } },
      { kind: 'failedSnapshot', path: '/data/backups/c.db.partial', savedAt: 3, outcome: { kind: 'notConfirmed' } },
      {
        kind: 'replaced',
        path: '/data/replaced/core-4',
        savedAt: 4,
        outcome: { kind: 'failed', reason: 'EACCES' },
      },
    ],
    copiesUnverified: null,
    cleanupWarnings: ['保留符号链接'],
    notice: '已彻底清除项目「项目甲」的应用内数据',
  };
  const ok = describeEraseProjectOutcome(erased);
  assert.equal(ok.ok, true);
  assert.equal(ok.tone, 'ok');
  assert.ok(ok.details.some((d) => d.includes('已删除应用内副本 /data/backups/a.db')));
  assert.ok(ok.details.some((d) => d.includes('保留 /data/backups/b.db（未勾选）')));
  assert.ok(ok.details.some((d) => d.includes('确认之后才出现')));
  assert.ok(ok.details.some((d) => d.includes('EACCES')));
  assert.ok(ok.details.includes('保留符号链接'));

  const blocked = describeEraseProjectOutcome({
    outcome: 'refused',
    reason: {
      kind: 'activeExecutions',
      blockers: [
        {
          kind: 'gitOperation',
          id: 'git-1',
          workspaceId: 'ws-1',
          workspaceRoot: '/Users/dev/repos/service-a',
          label: 'Git 面板操作：提交',
          detail: 'Git 面板操作仍在进行中，请等待其完成',
        },
      ],
    },
  });
  assert.equal(blocked.ok, false);
  assert.equal(blocked.tone, 'err');
  assert.equal(blocked.blockers?.length, 1);
  assert.match(blocked.blockers?.[0]?.summaryLine ?? '', /在途 Git 面板操作/);

  const missing = describeEraseProjectOutcome({
    outcome: 'refused',
    reason: { kind: 'projectNotFound', projectId: 'p1' },
  });
  assert.equal(missing.ok, false);
  assert.match(missing.text, /找不到要彻底清除的项目/);
});

test('reduceProjectErasure isolates projects, always starts copies unticked, and retains blockers on refusal', () => {
  const p1 = '01960000-0000-7000-8000-000000000001';
  const p2 = '01960000-0000-7000-8000-000000000002';
  const preview = samplePreview();

  let state = initialProjectErasureState(p1);
  state = reduceProjectErasure(state, { type: 'beginPreview' });
  assert.equal(state.loadingPreview, true);
  assert.deepEqual(state.tickedCopies, []);

  // 跨项目过期预演应被忽略
  state = reduceProjectErasure(state, {
    type: 'finishPreview',
    preview: samplePreview({ project: sampleProject({ id: p2, name: '项目乙' }) }),
  });
  assert.equal(state.preview, undefined);

  // 当前项目预演送达后，副本默认全不勾选
  state = reduceProjectErasure(state, { type: 'finishPreview', preview });
  assert.equal(state.loadingPreview, false);
  assert.equal(state.preview?.project.id, p1);
  assert.deepEqual(state.tickedCopies, []);

  // 勾选与取消勾选单个副本（幂等）
  const firstPath = preview.copies[0]!.path;
  state = reduceProjectErasure(state, { type: 'toggleCopy', path: firstPath, checked: true });
  state = reduceProjectErasure(state, { type: 'toggleCopy', path: firstPath, checked: true });
  assert.deepEqual(state.tickedCopies, [firstPath]);
  state = reduceProjectErasure(state, { type: 'toggleCopy', path: firstPath, checked: false });
  assert.deepEqual(state.tickedCopies, []);

  // 再次勾选后提交清除被活跃执行拒绝：保留确认框并呈现阻塞清单
  state = reduceProjectErasure(state, { type: 'toggleCopy', path: firstPath, checked: true });
  state = reduceProjectErasure(state, { type: 'beginErase' });
  assert.equal(state.erasing, true);
  state = reduceProjectErasure(state, {
    type: 'finishErase',
    outcome: {
      outcome: 'refused',
      reason: {
        kind: 'activeExecutions',
        blockers: [
          {
            kind: 'terminal',
            id: 'term-1',
            workspaceId: 'ws-1',
            workspaceRoot: '/Users/dev/repos/service-a',
            label: '终端：pnpm dev',
            detail: '终端仍在运行，请先停止该终端',
          },
        ],
      },
    },
  });
  assert.equal(state.erasing, false);
  assert.equal(state.preview?.project.id, p1);
  assert.equal(state.refusalBlockers.length, 1);

  // 切换到另一项目时完整重置状态与勾选
  state = reduceProjectErasure(state, { type: 'attach', projectId: p2 });
  assert.equal(state.projectId, p2);
  assert.equal(state.preview, undefined);
  assert.deepEqual(state.tickedCopies, []);
  assert.deepEqual(state.refusalBlockers, []);
});
