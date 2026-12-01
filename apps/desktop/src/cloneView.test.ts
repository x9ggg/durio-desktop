import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { CloneOperationView, CloneProgressEvent, CloneRefusal, ProjectView } from '@durio/protocol';
import {
  appendCloneProgressChunk,
  canCloseCloneDialog,
  canTransitionCloneStatus,
  computeCloneTargetPath,
  deriveCloneFolderName,
  describeClonePlacement,
  describeCloneRefusal,
  describeCloneStatus,
  emptyProgressBuffer,
  initialCloneDialogState,
  isCloneFormLocked,
  reduceCloneDialog,
  validateCloneFolderNameInput,
  validateCloneForm,
  validateCloneUrlInput,
  visibleProgressLines,
} from './cloneView.ts';

function sampleProject(overrides?: Partial<ProjectView['project']>): ProjectView {
  const ws = {
    workspace: { id: 'ws-1', projectId: 'proj-1', rootPath: '/Users/dev/Durio', registeredAt: 1 },
    directory: { state: 'available' as const, empty: false },
  };
  return {
    project: {
      id: 'proj-1',
      name: 'Durio',
      createdAt: 1,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 10,
      activeWorkspaceId: 'ws-1',
      ...overrides,
    },
    activeWorkspace: ws,
    workspaces: [ws],
  };
}

function sampleOp(overrides?: Partial<CloneOperationView>): CloneOperationView {
  return {
    id: 'clone-1',
    sourceUrl: 'https://github.com/org/demo.git',
    parentDir: '/Users/dev/Work',
    folderName: 'demo',
    stagingDir: '/Users/dev/Work/.durio-clone-abc.partial',
    targetPath: '/Users/dev/Work/demo',
    placement: { mode: 'newProject' },
    status: 'cloning',
    startedAt: 100,
    endedAt: null,
    detail: null,
    stagingRetained: false,
    projectId: null,
    workspaceId: null,
    ...overrides,
  };
}

test('deriveCloneFolderName extracts safe last segment across supported schemes', () => {
  assert.equal(deriveCloneFolderName('https://github.com/org/durio-desktop.git'), 'durio-desktop');
  assert.equal(deriveCloneFolderName('https://github.com/org/durio-desktop.git///'), 'durio-desktop');
  assert.equal(deriveCloneFolderName('http://git.example.com:8080/team/web-app?ref=main#top'), 'web-app');
  assert.equal(deriveCloneFolderName('ssh://git@github.com:2222/org/my-repo.git'), 'my-repo');
  assert.equal(deriveCloneFolderName('git@github.com:org/sub/service.git'), 'service');
  assert.equal(deriveCloneFolderName('file:///Users/dev/repos/hello%20world.git'), 'hello world');
  assert.equal(deriveCloneFolderName('file://localhost/tmp/bare-repo/'), 'bare-repo');

  for (const invalid of [
    '',
    '-upload-pack',
    '/Users/dev/repo',
    'https://github.com',
    'https://github.com/org/..',
    'https://github.com/org/.',
    'https://github.com/org/.git',
    'file://remote-host/repo.git',
    'ftp://example.com/repo.git',
    'ext::sh',
  ]) {
    assert.equal(deriveCloneFolderName(invalid), '', `expected empty derivation for ${invalid}`);
  }
});

test('validateCloneUrlInput and validateCloneFolderNameInput enforce host security boundaries', () => {
  for (const okUrl of [
    'https://github.com/org/repo.git',
    'http://127.0.0.1:8080/repo',
    'ssh://git@github.com:22/org/repo.git',
    'ssh://github.com/org/repo.git',
    'git@github.com:org/repo.git',
    'file:///tmp/bare.git',
    'file://localhost/tmp/my%20repo.git',
  ]) {
    assert.equal(validateCloneUrlInput(okUrl), undefined, `expected valid URL: ${okUrl}`);
  }

  for (const badUrl of [
    '',
    '   ',
    '-u/tmp/evil',
    'https://github.com/org/repo with space',
    'https://github.com/org/repo\n',
    'https://user:pass@github.com/org/repo.git',
    'https://ghp_token123@github.com/org/repo.git',
    'http://token@example.com/repo.git',
    'ssh://git:secret@github.com/org/repo.git',
    'ssh://-oProxyCommand=id/org/repo.git',
    'git:secret@github.com:org/repo.git',
    'git@-oProxyCommand=id:org/repo.git',
    '/tmp/bare-repo',
    './relative-repo',
    '~/repo',
    'git://github.com/org/repo.git',
    'ftp://example.com/repo.git',
    'ext::sh -c id',
    'fd::17/repo',
    'file:/tmp/repo.git',
    'file://evil.example/tmp/repo.git',
    'file:///tmp/repo?x=1',
  ]) {
    assert.notEqual(validateCloneUrlInput(badUrl), undefined, `expected invalid URL: ${badUrl}`);
  }

  assert.equal(validateCloneFolderNameInput('my-repo_1.0'), undefined);
  assert.equal(validateCloneFolderNameInput('hello world'), undefined);
  for (const badFolder of [
    '',
    '   ',
    ' demo ',
    '.',
    '..',
    'a/b',
    'a\\b',
    'bad\nname',
    'a'.repeat(256),
    '中'.repeat(86),
  ]) {
    assert.notEqual(validateCloneFolderNameInput(badFolder), undefined, `expected invalid folder: ${badFolder}`);
  }

  assert.equal(computeCloneTargetPath('/Users/dev/Work/', 'demo'), '/Users/dev/Work/demo');
  assert.equal(computeCloneTargetPath('/Users/dev/Work', ''), undefined);
});

test('validateCloneForm guards git readiness, fields, and archived project placement', () => {
  const activeProject = sampleProject();
  const archivedProject = sampleProject({ archivedAt: 999 });

  const missingGit = validateCloneForm(
    {
      gitReadiness: { state: 'missing', detail: '未找到 Command Line Tools git' },
      url: 'https://github.com/org/demo.git',
      parentDir: '/Users/dev/Work',
      folderName: 'demo',
      placementMode: 'newProject',
    },
    activeProject,
  );
  assert.equal(missingGit.ok, false);
  if (!missingGit.ok) assert.match(missingGit.errors.git ?? '', /Command Line Tools/);

  const archivedAdd = validateCloneForm(
    {
      gitReadiness: { state: 'ready', gitPath: '/Library/Developer/CommandLineTools/usr/bin/git' },
      url: 'https://github.com/org/demo.git',
      parentDir: '/Users/dev/Work',
      folderName: 'demo',
      placementMode: 'addToProject',
    },
    archivedProject,
  );
  assert.equal(archivedAdd.ok, false);
  if (!archivedAdd.ok) assert.match(archivedAdd.errors.placement ?? '', /打开为新项目/);

  const validAdd = validateCloneForm(
    {
      gitReadiness: { state: 'ready', gitPath: '/Library/Developer/CommandLineTools/usr/bin/git' },
      url: '  https://github.com/org/demo.git  ',
      parentDir: '/Users/dev/Work',
      folderName: 'demo',
      placementMode: 'addToProject',
    },
    activeProject,
  );
  assert.deepEqual(validAdd, {
    ok: true,
    request: {
      url: 'https://github.com/org/demo.git',
      parentDir: '/Users/dev/Work',
      folderName: 'demo',
      placement: { mode: 'addToProject', projectId: 'proj-1' },
    },
  });
});

test('appendCloneProgressChunk handles \\r overwrites across chunks and caps line count', () => {
  let buf = emptyProgressBuffer();
  buf = appendCloneProgressChunk(buf, "Cloning into '/tmp/s'...\nReceiving objects:  10% (1/10)\r");
  buf = appendCloneProgressChunk(buf, 'Receiving objects:  50% (5/10)\rReceiving objects: 100% (10/10), done.\n');
  buf = appendCloneProgressChunk(buf, 'Resolving deltas: 100% (3/3), done.\r\n');

  assert.deepEqual(visibleProgressLines(buf), [
    "Cloning into '/tmp/s'...",
    'Receiving objects: 100% (10/10), done.',
    'Resolving deltas: 100% (3/3), done.',
  ]);

  let capped = emptyProgressBuffer();
  for (let i = 0; i < 10; i += 1) {
    capped = appendCloneProgressChunk(capped, `line-${i}\n`, 4);
  }
  assert.ok(capped.lines.length <= 4);
  assert.deepEqual(visibleProgressLines(capped), ['line-7', 'line-8', 'line-9']);
});

test('reduceCloneDialog handles auto folder sync, streaming progress, cancel race, and retry registration', () => {
  let state = initialCloneDialogState({ defaultPlacement: 'addToProject', canAddToCurrentProject: true });
  assert.equal(state.placementMode, 'addToProject');
  assert.equal(canCloseCloneDialog(state), true);

  // URL 变化自动推导文件夹名，手动修改后保持自定义值，重置后恢复自动推导。
  state = reduceCloneDialog(state, { type: 'setUrl', value: 'git@github.com:org/alpha.git' });
  assert.equal(state.folderName, 'alpha');
  assert.equal(state.folderNameManual, false);

  state = reduceCloneDialog(state, { type: 'setFolderName', value: 'custom-dir' });
  assert.equal(state.folderName, 'custom-dir');
  assert.equal(state.folderNameManual, true);

  state = reduceCloneDialog(state, { type: 'setUrl', value: 'https://github.com/org/beta.git' });
  assert.equal(state.folderName, 'custom-dir');

  state = reduceCloneDialog(state, { type: 'resetAutoFolderName' });
  assert.equal(state.folderName, 'beta');
  assert.equal(state.folderNameManual, false);

  // 启动被拒绝时保留表单并展示拒绝原因。
  state = reduceCloneDialog(state, { type: 'beginStart' });
  assert.equal(canCloseCloneDialog(state), false);
  state = reduceCloneDialog(state, {
    type: 'finishStart',
    outcome: { outcome: 'refused', reason: { kind: 'targetNotEmpty', path: '/Users/dev/Work/beta' } },
  });
  assert.equal(canCloseCloneDialog(state), true);
  assert.match(state.error ?? '', /目标目录非空/);

  // 正常启动 -> 流式进度（过滤非当前操作）-> 发布成功但登记失败（磁盘保留）-> 重试登记成功。
  const startedOp = sampleOp({ id: 'op-retry', status: 'pending' });
  state = reduceCloneDialog(state, { type: 'beginStart' });
  state = reduceCloneDialog(state, {
    type: 'finishStart',
    outcome: { outcome: 'started', operation: startedOp },
  });
  assert.equal(canCloseCloneDialog(state), false);

  const foreignEvent: CloneProgressEvent = {
    operationId: 'other-op',
    status: 'cloning',
    chunk: 'should not leak\n',
    operation: null,
    registration: null,
  };
  state = reduceCloneDialog(state, { type: 'receiveProgress', event: foreignEvent });
  assert.deepEqual(visibleProgressLines(state.progress), []);

  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: {
      operationId: 'op-retry',
      status: 'cloning',
      chunk: 'Receiving objects: 100% (4/4), done.\n',
      operation: sampleOp({ id: 'op-retry', status: 'cloning' }),
      registration: null,
    },
  });
  assert.deepEqual(visibleProgressLines(state.progress), ['Receiving objects: 100% (4/4), done.']);

  const publishedOp = sampleOp({
    id: 'op-retry',
    status: 'published',
    endedAt: 200,
    detail: '目标项目已归档，但磁盘仓库已保留',
  });
  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: {
      operationId: 'op-retry',
      status: 'published',
      chunk: null,
      operation: publishedOp,
      registration: { kind: 'failed', detail: '目标项目已归档' },
    },
  });
  assert.equal(canCloseCloneDialog(state), true);
  assert.equal(state.activeOperation?.status, 'published');
  assert.equal(state.notice?.tone, 'err');

  // 重试登记先失败一次，再成功。
  state = reduceCloneDialog(state, { type: 'beginRetryRegistration', operationId: 'op-retry' });
  assert.equal(state.retryingRegistrationId, 'op-retry');
  state = reduceCloneDialog(state, {
    type: 'finishRetryRegistration',
    outcome: {
      outcome: 'failed',
      operation: publishedOp,
      registration: { kind: 'failed', detail: '目标项目仍处于归档状态' },
      detail: '目标项目仍处于归档状态',
    },
  });
  assert.equal(state.retryingRegistrationId, undefined);
  assert.match(state.error ?? '', /仍处于归档/);
  assert.match(state.notice?.text ?? '', /完好保留/);

  const registeredOp = sampleOp({
    id: 'op-retry',
    status: 'registered',
    endedAt: 210,
    projectId: 'proj-new',
    workspaceId: 'ws-new',
    detail: '已打开为新项目',
  });
  state = reduceCloneDialog(state, { type: 'beginRetryRegistration', operationId: 'op-retry' });
  state = reduceCloneDialog(state, {
    type: 'finishRetryRegistration',
    outcome: {
      outcome: 'registered',
      operation: registeredOp,
      registration: { kind: 'failed', detail: '' },
    },
  });
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(state.notice?.tone, 'ok');
  assert.equal(state.recentOperations[0]?.status, 'registered');

  // 取消与成功竞态：若宿主回报 alreadyFinished（registered），界面如实展示已完成而非已取消。
  const raceOp = sampleOp({ id: 'op-race', status: 'cloning' });
  state = reduceCloneDialog(state, {
    type: 'finishStart',
    outcome: { outcome: 'started', operation: raceOp },
  });
  state = reduceCloneDialog(state, { type: 'beginCancel' });
  assert.equal(state.cancelling, true);
  state = reduceCloneDialog(state, {
    type: 'finishCancel',
    outcome: {
      outcome: 'alreadyFinished',
      operation: sampleOp({
        id: 'op-race',
        status: 'registered',
        endedAt: 300,
        detail: '已在取消前完成克隆并登记',
      }),
    },
  });
  assert.equal(state.cancelling, false);
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(state.notice?.tone, 'ok');
  assert.match(state.notice?.text ?? '', /取消前完成/);

  // 崩溃恢复的 unknown 记录如实披露暂存目录滞留。
  const unknownOp = sampleOp({
    id: 'op-crash',
    status: 'unknown',
    endedAt: 50,
    stagingRetained: true,
    detail: null,
  });
  state = reduceCloneDialog(state, { type: 'selectRecentOperation', operation: unknownOp });
  assert.equal(state.activeOperation?.status, 'unknown');
  assert.match(state.notice?.text ?? '', /\.durio-clone-abc\.partial/);
});

test('describeCloneRefusal, describeCloneStatus, and describeClonePlacement cover all variants', () => {
  const refusals: CloneRefusal[] = [
    { kind: 'gitUnavailable', detail: '未安装 CLT' },
    { kind: 'invalidUrl', detail: 'URL 无效' },
    { kind: 'embeddedCredentials', detail: '禁止内嵌凭据' },
    { kind: 'disallowedProtocol', detail: '禁止协议' },
    { kind: 'protectedSourcePath', detail: '源路径受保护' },
    { kind: 'invalidFolderName', detail: '目录名非法' },
    { kind: 'invalidParentDir', reason: { kind: 'homeDirectory' } },
    { kind: 'protectedTargetPath', reason: { kind: 'controlData' } },
    { kind: 'targetNotEmpty', path: '/tmp/a' },
    { kind: 'targetNotDirectory', path: '/tmp/file' },
    { kind: 'targetAlreadyInFlight', path: '/tmp/busy' },
    { kind: 'projectNotFound', projectId: 'p1' },
    { kind: 'projectArchived', projectId: 'p1', projectName: 'Old' },
    { kind: 'store', detail: 'db err' },
    { kind: 'shuttingDown', detail: '退出中' },
  ];
  for (const r of refusals) {
    assert.ok(describeCloneRefusal(r).length > 0);
  }
  assert.match(describeCloneRefusal({ kind: 'invalidParentDir', reason: { kind: 'homeDirectory' } }), /用户主目录/);
  assert.match(describeCloneRefusal({ kind: 'protectedTargetPath', reason: { kind: 'controlData' } }), /应用数据区/);

  for (const status of ['pending', 'cloning', 'published', 'registered', 'cancelled', 'failed', 'unknown'] as const) {
    assert.ok(describeCloneStatus(status).label.length > 0);
  }

  assert.equal(describeClonePlacement({ mode: 'newProject' }), '打开为新项目');
  assert.equal(
    describeClonePlacement({ mode: 'addToProject', projectId: 'proj-1' }, [sampleProject()]),
    '加入项目「Durio」',
  );
  assert.equal(
    describeClonePlacement({ mode: 'addToProject', projectId: 'missing' }, [sampleProject()]),
    '加入已有项目',
  );
});

test('syncProjectAvailability never wipes completion card, form draft, or active clone', () => {
  // 欢迎页打开（addAllowed = false）完成克隆后新项目就绪（addAllowed = true）时，完成卡片必须保持完好。
  let state = initialCloneDialogState({ defaultPlacement: 'newProject', canAddToCurrentProject: false });
  const doneOp = sampleOp({ id: 'welcome-1', status: 'registered', endedAt: 120, detail: '已打开为新项目' });
  state = reduceCloneDialog(state, {
    type: 'finishStart',
    outcome: { outcome: 'started', operation: sampleOp({ id: 'welcome-1', status: 'pending' }) },
  });
  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: { operationId: 'welcome-1', status: 'registered', chunk: 'done.\n', operation: doneOp, registration: null },
  });
  state = reduceCloneDialog(state, { type: 'syncProjectAvailability', canAddToCurrentProject: true });
  assert.equal(state.activeOperation?.id, 'welcome-1');
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(state.notice?.tone, 'ok');
  assert.deepEqual(visibleProgressLines(state.progress), ['done.']);

  // 编辑草稿期间当前项目被归档（addAllowed -> false）：仅回退 placementMode 为 newProject，绝不清空用户输入。
  let draft = initialCloneDialogState({ defaultPlacement: 'addToProject', canAddToCurrentProject: true });
  draft = reduceCloneDialog(draft, { type: 'setUrl', value: 'https://github.com/org/keep-me.git' });
  draft = reduceCloneDialog(draft, { type: 'setParentDir', value: '/Users/dev/Work' });
  draft = reduceCloneDialog(draft, { type: 'syncProjectAvailability', canAddToCurrentProject: false });
  assert.equal(draft.placementMode, 'newProject');
  assert.equal(draft.url, 'https://github.com/org/keep-me.git');
  assert.equal(draft.parentDir, '/Users/dev/Work');
  assert.equal(draft.folderName, 'keep-me');

  // 正在克隆期间项目可用性翻转：绝不解除表单锁定或丢失 activeOperation。
  draft = reduceCloneDialog(draft, {
    type: 'finishStart',
    outcome: { outcome: 'started', operation: sampleOp({ id: 'running-1', status: 'cloning' }) },
  });
  draft = reduceCloneDialog(draft, { type: 'syncProjectAvailability', canAddToCurrentProject: false });
  assert.equal(draft.activeOperation?.id, 'running-1');
  assert.equal(isCloneFormLocked(draft), true);
  assert.equal(canCloseCloneDialog(draft), false);
});

test('monotonic status guards prevent out-of-order readbacks or late chunks from regressing terminal state', () => {
  assert.equal(canTransitionCloneStatus('pending', 'cloning'), true);
  assert.equal(canTransitionCloneStatus('cloning', 'pending'), false);
  assert.equal(canTransitionCloneStatus('published', 'registered'), true);
  assert.equal(canTransitionCloneStatus('published', 'cloning'), false);
  assert.equal(canTransitionCloneStatus('registered', 'cloning'), false);
  assert.equal(canTransitionCloneStatus('cancelled', 'cloning'), false);
  assert.equal(canTransitionCloneStatus('failed', 'pending'), false);
  assert.equal(canTransitionCloneStatus('unknown', 'cloning'), false);

  let state = initialCloneDialogState();
  const pendingOp = sampleOp({ id: 'op-mono', status: 'pending' });
  const cloningOp = sampleOp({ id: 'op-mono', status: 'cloning' });
  const registeredOp = sampleOp({ id: 'op-mono', status: 'registered', endedAt: 500, detail: '已完成登记' });

  state = reduceCloneDialog(state, { type: 'finishStart', outcome: { outcome: 'started', operation: pendingOp } });
  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: { operationId: 'op-mono', status: 'registered', chunk: null, operation: registeredOp, registration: null },
  });
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(canCloseCloneDialog(state), true);

  // 乱序回读 `clone_operation` 返回旧的 `cloning`，绝不能把终态打回 `cloning` 或锁死对话框。
  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: { operationId: 'op-mono', status: 'cloning', chunk: null, operation: cloningOp, registration: null },
  });
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(state.recentOperations[0]?.status, 'registered');
  assert.equal(canCloseCloneDialog(state), true);

  // 迟到的 stderr 片段（`status: 'cloning', operation: null`）同样不得回退终态。
  state = reduceCloneDialog(state, {
    type: 'receiveProgress',
    event: {
      operationId: 'op-mono',
      status: 'cloning',
      chunk: 'late trailing output\n',
      operation: null,
      registration: null,
    },
  });
  assert.equal(state.activeOperation?.status, 'registered');
  assert.equal(canCloseCloneDialog(state), true);

  // 迟到的 `list_clone_operations` 旧快照不得覆盖近期列表中已达终态的记录。
  state = reduceCloneDialog(state, { type: 'setRecentOperations', operations: [cloningOp] });
  assert.equal(state.recentOperations[0]?.status, 'registered');

  // 同一打开周期发起第二次克隆时，`beginStart` 先清空上一次已完成的卡片，防止拒绝时露出旧卡片。
  state = reduceCloneDialog(state, { type: 'beginStart' });
  assert.equal(state.activeOperation, null);
  state = reduceCloneDialog(state, {
    type: 'finishStart',
    outcome: { outcome: 'refused', reason: { kind: 'invalidUrl', detail: '无效地址' } },
  });
  assert.equal(state.activeOperation, null);
  assert.match(state.error ?? '', /无效地址/);
});

test('selectRecentOperation is blocked during active clone, and retrying from recent surfaces outcome card', () => {
  const publishedHistoric = sampleOp({
    id: 'hist-pub',
    status: 'published',
    endedAt: 100,
    detail: '上次登记失败，仓库已保留',
  });
  const runningOp = sampleOp({ id: 'live-1', status: 'cloning' });

  // 克隆进行中点击历史「查看详情」必须是空操作，绝不能覆盖或孤立在途克隆。
  let state = initialCloneDialogState();
  state = reduceCloneDialog(state, { type: 'setRecentOperations', operations: [publishedHistoric] });
  state = reduceCloneDialog(state, { type: 'finishStart', outcome: { outcome: 'started', operation: runningOp } });
  const lockedBefore = state;
  state = reduceCloneDialog(state, { type: 'selectRecentOperation', operation: publishedHistoric });
  assert.equal(state, lockedBefore);
  assert.equal(state.activeOperation?.id, 'live-1');

  // 重新打开对话框（activeOperation === null）直接从待处理历史列表点击重试登记，无论成败都应提升展示结果。
  let idle = initialCloneDialogState();
  idle = reduceCloneDialog(idle, { type: 'setRecentOperations', operations: [publishedHistoric] });
  assert.equal(idle.activeOperation, null);

  idle = reduceCloneDialog(idle, { type: 'beginRetryRegistration', operationId: 'hist-pub' });
  idle = reduceCloneDialog(idle, {
    type: 'finishRetryRegistration',
    outcome: {
      outcome: 'failed',
      operation: publishedHistoric,
      registration: { kind: 'failed', detail: '项目仍已归档' },
      detail: '项目仍已归档',
    },
  });
  assert.equal(idle.activeOperation?.id, 'hist-pub');
  assert.equal(idle.activeOperation?.status, 'published');
  assert.match(idle.notice?.text ?? '', /完好保留/);

  const regHistoric = sampleOp({
    id: 'hist-pub',
    status: 'registered',
    endedAt: 200,
    detail: '已重试登记为新项目',
  });
  idle = reduceCloneDialog(idle, { type: 'beginRetryRegistration', operationId: 'hist-pub' });
  idle = reduceCloneDialog(idle, {
    type: 'finishRetryRegistration',
    outcome: {
      outcome: 'registered',
      operation: regHistoric,
      registration: { kind: 'failed', detail: '' },
    },
  });
  assert.equal(idle.activeOperation?.id, 'hist-pub');
  assert.equal(idle.activeOperation?.status, 'registered');
  assert.equal(idle.notice?.tone, 'ok');
});
