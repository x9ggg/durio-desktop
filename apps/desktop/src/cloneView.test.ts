import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { CloneOperationView, CloneProgressEvent, CloneRefusal, ProjectView } from '@durio/protocol';
import {
  appendCloneProgressChunk,
  canCloseCloneDialog,
  computeCloneTargetPath,
  deriveCloneFolderName,
  describeClonePlacement,
  describeCloneRefusal,
  describeCloneStatus,
  emptyProgressBuffer,
  initialCloneDialogState,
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
  for (const badFolder of ['', '   ', '.', '..', 'a/b', 'a\\b', 'bad\nname', 'a'.repeat(256), '中'.repeat(86)]) {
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
