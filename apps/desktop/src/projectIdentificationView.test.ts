import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import type { FileWatchEvent, ProjectIdentification, ProjectView, WatchState } from '@durio/protocol';
import {
  aggregateProjectWatchStatuses,
  applyFileWatchEventToResyncCauses,
  buildProjectIdentificationView,
  clearRecoveredFailedResyncCauses,
  clearSettledResyncCauses,
  createProjectIdentificationFeed,
  describeProjectWorkspaces,
  describeWatchStatus,
  isIdentificationManifestPath,
  MAX_PROJECT_NAME_CHARS,
  mergeWorkspaceWatchStatus,
  PACKAGE_MANAGER_DEFAULT_NOTE,
  resolveProjectWatchStatuses,
  shouldRefreshIdentification,
  submitProjectRename,
  TRUNCATED_SCAN_LABEL,
  UNIDENTIFIED_LABEL,
  validateProjectNameDraft,
  watchStatusesByWorkspaceFromSync,
  watchStatusesFromProjectWatch,
  watchStatusFromState,
  watchStatusFromSync,
} from './projectIdentificationView.ts';
import { WATCH_COALESCE_MS } from './watchCoalesce.ts';

function sampleProjectView(): ProjectView {
  return {
    project: {
      id: 'proj-1',
      name: 'durio-web',
      createdAt: 1_700_000_000_000,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 1_700_000_000_000,
      activeWorkspaceId: 'ws-1',
    },
    workspaces: [
      {
        workspace: {
          id: 'ws-1',
          projectId: 'proj-1',
          rootPath: '/Users/dev/durio-web',
          registeredAt: 1_700_000_000_000,
        },
        directory: { state: 'available', empty: false },
      },
    ],
    activeWorkspace: {
      workspace: {
        id: 'ws-1',
        projectId: 'proj-1',
        rootPath: '/Users/dev/durio-web',
        registeredAt: 1_700_000_000_000,
      },
      directory: { state: 'available', empty: false },
    },
  };
}

function sampleTsJsIdentification(): ProjectIdentification {
  return {
    projectId: 'proj-1',
    projectName: 'durio-web',
    identifiedAt: 1_700_000_000_000,
    workspaces: [
      {
        workspaceId: 'ws-1',
        rootPath: '/Users/dev/durio-web',
        label: 'durio-web',
        identifiedAt: 1_700_000_000_000,
        status: {
          state: 'identified',
          ecosystem: 'tsJs',
          packageName: { value: 'durio-web', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
          scripts: [
            { name: 'build', value: 'vite build', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
            { name: 'test', value: 'vitest run', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
          ],
          frameworks: [
            { value: 'React', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
            { value: 'Vite', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
          ],
          packageManager: {
            state: 'identified',
            value: 'pnpm',
            sourceFile: 'package.json',
            declared: 'pnpm@12.16.1',
            lockfiles: [],
            identifiedAt: 1_700_000_000_000,
          },
          jsConfigs: [
            { value: 'TypeScript (tsconfig.json)', sourceFile: 'tsconfig.json', identifiedAt: 1_700_000_000_000 },
          ],
          runtimeConstraints: [
            { value: 'node >=20', sourceFile: 'package.json', identifiedAt: 1_700_000_000_000 },
            { value: 'Node 20.11.0', sourceFile: '.nvmrc', identifiedAt: 1_700_000_000_000 },
          ],
          gitRemotes: [
            {
              name: 'origin',
              value: 'https://example.com/org/durio-web.git',
              sourceFile: '.git/config',
              identifiedAt: 1_700_000_000_000,
            },
          ],
          languages: {
            scannedFiles: 12,
            recognizedFiles: 10,
            languages: [
              {
                value: 'TypeScript',
                files: 7,
                permille: 700,
                sourceFile: '目录文件扩展名扫描',
                identifiedAt: 1_700_000_000_000,
              },
              {
                value: 'CSS',
                files: 3,
                permille: 300,
                sourceFile: '目录文件扩展名扫描',
                identifiedAt: 1_700_000_000_000,
              },
            ],
            truncated: null,
            maxFiles: 20_000,
            maxDurationMs: 5_000,
            unreadableEntries: 0,
            sourceFile: '目录文件扩展名扫描',
            identifiedAt: 1_700_000_000_000,
          },
          issues: [],
        },
      },
    ],
  };
}

test('buildProjectIdentificationView surfaces TS/JS provenance, default PM note, and never leaks UUIDs', () => {
  const view = buildProjectIdentificationView(sampleTsJsIdentification());
  assert.equal(view.ready, true);
  assert.equal(view.packageManagerNote, PACKAGE_MANAGER_DEFAULT_NOTE);
  assert.match(view.packageManagerNote, /识别出的包管理器将作为 Agent 安装依赖的默认选择/);

  assert.equal(view.workspaces.length, 1);
  const ws = view.workspaces[0];
  assert.ok(ws);
  assert.equal(ws.available, true);
  if (!ws.available) return;

  assert.equal(ws.packageManager.tone, 'ok');
  assert.equal(ws.packageManager.label, 'pnpm（pnpm@12.16.1）');
  assert.equal(ws.packageManager.sourceFile, 'package.json');
  assert.equal(ws.frameworks.length, 2);
  assert.equal(ws.frameworks[0]?.sourceFile, 'package.json');
  assert.equal(ws.scripts.length, 2);
  assert.equal(ws.gitRemotes[0]?.sourceFile, '.git/config');
  assert.equal(ws.languages.items[0]?.percentText, '70.0%');
  assert.equal(ws.languages.truncationNotice, null);
});

test('non-TS/JS ecosystem honestly renders 未识别 for frameworks and package manager without guessing', () => {
  const identification: ProjectIdentification = {
    projectId: 'proj-rust',
    projectName: 'rust-cli',
    identifiedAt: 1_700_000_000_000,
    workspaces: [
      {
        workspaceId: 'ws-rust',
        rootPath: '/Users/dev/rust-cli',
        label: 'rust-cli',
        identifiedAt: 1_700_000_000_000,
        status: {
          state: 'identified',
          ecosystem: 'other',
          packageName: null,
          scripts: [],
          frameworks: [],
          packageManager: { state: 'unidentified', identifiedAt: 1_700_000_000_000 },
          jsConfigs: [],
          runtimeConstraints: [],
          gitRemotes: [
            {
              name: 'origin',
              value: 'https://example.com/org/rust-cli.git',
              sourceFile: '.git/config',
              identifiedAt: 1_700_000_000_000,
            },
          ],
          languages: {
            scannedFiles: 4,
            recognizedFiles: 4,
            languages: [
              {
                value: 'Rust',
                files: 3,
                permille: 750,
                sourceFile: '目录文件扩展名扫描',
                identifiedAt: 1_700_000_000_000,
              },
              {
                value: 'TOML',
                files: 1,
                permille: 250,
                sourceFile: '目录文件扩展名扫描',
                identifiedAt: 1_700_000_000_000,
              },
            ],
            truncated: null,
            maxFiles: 20_000,
            maxDurationMs: 5_000,
            unreadableEntries: 0,
            sourceFile: '目录文件扩展名扫描',
            identifiedAt: 1_700_000_000_000,
          },
          issues: [],
        },
      },
    ],
  };

  const view = buildProjectIdentificationView(identification);
  const ws = view.workspaces[0];
  assert.ok(ws);
  assert.equal(ws.available, true);
  if (!ws.available) return;

  assert.equal(ws.packageManager.label, UNIDENTIFIED_LABEL);
  assert.equal(ws.packageManager.tone, 'muted');
  assert.equal(ws.frameworks.length, 0);
  assert.equal(ws.frameworksEmptyLabel, UNIDENTIFIED_LABEL);
  assert.match(ws.frameworksNote ?? '', /非 TS\/JS/);
  assert.equal(ws.gitRemotes.length, 1);
  assert.equal(ws.languages.items[0]?.value, 'Rust');
});

test('truncated scans, parse errors, ambiguous lockfiles, and unavailable workspaces are shown honestly', () => {
  const identification: ProjectIdentification = {
    projectId: 'proj-edge',
    projectName: 'edge',
    identifiedAt: 1_700_000_000_000,
    workspaces: [
      {
        workspaceId: 'ws-a',
        rootPath: '/Users/dev/edge-a',
        label: 'edge-a',
        identifiedAt: 1_700_000_000_000,
        status: {
          state: 'identified',
          ecosystem: 'tsJs',
          packageName: null,
          scripts: [],
          frameworks: [],
          packageManager: {
            state: 'ambiguous',
            lockfiles: ['package-lock.json', 'yarn.lock'],
            sourceFile: 'package-lock.json、yarn.lock',
            reason: '同时存在多种包管理器的锁文件（package-lock.json、yarn.lock），无法确定',
            identifiedAt: 1_700_000_000_000,
          },
          jsConfigs: [],
          runtimeConstraints: [],
          gitRemotes: [],
          languages: {
            scannedFiles: 20_000,
            recognizedFiles: 18_000,
            languages: [],
            truncated: 'fileLimit',
            maxFiles: 20_000,
            maxDurationMs: 5_000,
            unreadableEntries: 2,
            sourceFile: '目录文件扩展名扫描',
            identifiedAt: 1_700_000_000_000,
          },
          issues: [
            {
              sourceFile: 'package.json',
              reason: '无法解析：expected value at line 1 column 2',
              identifiedAt: 1_700_000_000_000,
            },
          ],
        },
      },
      {
        workspaceId: 'ws-b',
        rootPath: '/Users/dev/edge-b',
        label: 'edge-b',
        identifiedAt: 1_700_000_000_000,
        status: {
          state: 'identified',
          ecosystem: 'other',
          packageName: null,
          scripts: [],
          frameworks: [],
          packageManager: { state: 'unidentified', identifiedAt: 1_700_000_000_000 },
          jsConfigs: [],
          runtimeConstraints: [],
          gitRemotes: [],
          languages: {
            scannedFiles: 120,
            recognizedFiles: 120,
            languages: [],
            truncated: 'timeLimit',
            maxFiles: 20_000,
            maxDurationMs: 5_000,
            unreadableEntries: 0,
            sourceFile: '目录文件扩展名扫描',
            identifiedAt: 1_700_000_000_000,
          },
          issues: [],
        },
      },
      {
        workspaceId: 'ws-c',
        rootPath: '/Users/dev/missing',
        label: 'missing',
        identifiedAt: 1_700_000_000_000,
        status: {
          state: 'unavailable',
          problem: { kind: 'missing', detail: 'No such file or directory' },
        },
      },
    ],
  };

  const view = buildProjectIdentificationView(identification);
  const [a, b, c] = view.workspaces;
  assert.ok(a && b && c);
  assert.equal(a.available, true);
  if (a.available) {
    assert.equal(a.packageManager.tone, 'active');
    assert.match(a.packageManager.detail, /package-lock\.json/);
    assert.match(a.languages.truncationNotice ?? '', new RegExp(TRUNCATED_SCAN_LABEL));
    assert.match(a.languages.truncationNotice ?? '', /文件数上限/);
    assert.match(a.languages.unreadableNotice ?? '', /2 个目录项/);
    assert.equal(a.issues.length, 1);
    assert.equal(a.issues[0]?.sourceFile, 'package.json');
    assert.match(a.issues[0]?.reason ?? '', /无法解析/);
  }
  assert.equal(b.available, true);
  if (b.available) {
    assert.match(b.languages.truncationNotice ?? '', new RegExp(TRUNCATED_SCAN_LABEL));
    assert.match(b.languages.truncationNotice ?? '', /时间上限/);
  }
  assert.equal(c.available, false);
  if (!c.available) {
    assert.equal(c.unavailableTitle, '目录不可用');
    assert.match(c.unavailableDetail, /目录不存在/);
  }
});

test('manifest path matcher triggers only on root manifests, git config, and resync events', () => {
  const root = '/Users/dev/durio-web';
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/package.json'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/pnpm-lock.yaml'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/tsconfig.json'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/jsconfig.json'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/.nvmrc'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/.git/config'), true);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/main-repo/.git/worktrees/w1/config.worktree'), true);

  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/src/App.tsx'), false);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/durio-web/packages/sub/package.json'), false);
  assert.equal(isIdentificationManifestPath(root, '/Users/dev/other/package.json'), false);

  const project = sampleProjectView();
  assert.equal(
    shouldRefreshIdentification(project, {
      kind: 'changed',
      workspaceId: 'ws-other',
      paths: ['/Users/dev/durio-web/package.json'],
    }),
    false,
    'events from other projects do not trigger refresh',
  );
  assert.equal(
    shouldRefreshIdentification(project, {
      kind: 'changed',
      workspaceId: 'ws-1',
      paths: ['/Users/dev/durio-web/src/App.tsx'],
    }),
    false,
  );
  assert.equal(
    shouldRefreshIdentification(project, {
      kind: 'changed',
      workspaceId: 'ws-1',
      paths: ['/Users/dev/durio-web/src/App.tsx', '/Users/dev/durio-web/yarn.lock'],
    }),
    true,
  );
  assert.equal(
    shouldRefreshIdentification(project, {
      kind: 'resync',
      workspaceId: 'ws-1',
      cause: { kind: 'dropped', detail: 'MustScanSubDirs' },
    }),
    true,
  );
});

test('identification feed coalesces manifest FileWatch bursts and tracks watch status transitions', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const project = sampleProjectView();
  const updates: ProjectIdentification[] = [];
  const statuses: string[] = [];
  let calls = 0;

  const feed = createProjectIdentificationFeed({
    project,
    initialWatchState: { state: 'watching', workspaceId: 'ws-1' },
    identify: async () => {
      calls += 1;
      return { ...sampleTsJsIdentification(), identifiedAt: 1_700_000_000_000 + calls };
    },
    onUpdate: (value) => updates.push(value),
    onError: (err) => assert.fail(`unexpected error: ${String(err)}`),
    onWatchStatus: (status) => statuses.push(describeWatchStatus(status).label),
  });

  // Unrelated source edit does not schedule a re-identification.
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/src/index.ts'] });
  t.mock.timers.tick(WATCH_COALESCE_MS + 50);
  await setImmediate();
  assert.equal(calls, 0);

  // Rapid burst of manifest changes coalesces into a single identify call.
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/package.json'] });
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/pnpm-lock.yaml'] });
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/tsconfig.json'] });
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 1);
  assert.equal(updates.length, 1);

  // Resync event marks status 正在重新同步, triggers re-identification, then settles back to 监听中.
  const resync: FileWatchEvent = {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'dropped', detail: 'MustScanSubDirs' },
  };
  feed.fileEvent(resync);
  assert.equal(statuses.at(-1), '正在重新同步');
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 2);
  assert.equal(statuses.at(-1), '监听中');

  // Watch unavailable state displays reason honestly and is NEVER wiped to 监听中 by Changed or Started resync
  // (file_watch.rs keeps the root watcher alive when metadata watch fails, so Changed/Started still fire).
  const unavailable: WatchState = { state: 'unavailable', workspaceId: 'ws-1', detail: 'EMFILE: too many open files' };
  feed.watchState(unavailable);
  assert.equal(statuses.at(-1), '监听不可用');
  const badge = describeWatchStatus(watchStatusFromState(unavailable));
  assert.equal(badge.label, '监听不可用');
  assert.match(badge.detail, /EMFILE/);

  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/package.json'] });
  assert.equal(statuses.at(-1), '监听不可用', 'Changed must not clear unavailable status');
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 3, 'manifest Changed still triggers re-identification while watch is degraded');
  assert.equal(statuses.at(-1), '监听不可用');

  feed.fileEvent({ kind: 'resync', workspaceId: 'ws-1', cause: { kind: 'started' } });
  assert.equal(statuses.at(-1), '监听不可用', 'Started resync must not override authoritative unavailable');
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 4);
  assert.equal(statuses.at(-1), '监听不可用');

  // Authoritative host recovery via watching WatchState restores 监听中 cleanly.
  feed.watchState({ state: 'watching', workspaceId: 'ws-1' });
  assert.equal(statuses.at(-1), '监听中');

  feed.cancel();
});

test('watch status helpers handle all three states (监听中 / 正在重新同步 / 不可用原因) from one per-workspace source', () => {
  const project = sampleProjectView();
  const baseByWorkspace = { 'ws-1': watchStatusFromState({ state: 'watching', workspaceId: 'ws-1' }) };
  assert.equal(describeWatchStatus(aggregateProjectWatchStatuses(baseByWorkspace)).label, '监听中');

  const resyncCauses = applyFileWatchEventToResyncCauses({}, project, {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'rootChanged' },
  });
  const resyncing = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1'],
    baseByWorkspace,
    resyncCauseByWorkspace: resyncCauses,
  });
  assert.equal(describeWatchStatus(resyncing.status).label, '正在重新同步');
  assert.equal(describeWatchStatus(resyncing.byWorkspace['ws-1']!).label, '正在重新同步');

  const settled = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1'],
    baseByWorkspace,
    resyncCauseByWorkspace: clearSettledResyncCauses(resyncCauses),
  });
  assert.equal(describeWatchStatus(settled.status).label, '监听中');

  const failedCauses = applyFileWatchEventToResyncCauses({}, project, {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'failed', detail: 'network volume unsupported' },
  });
  const failed = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1'],
    baseByWorkspace,
    resyncCauseByWorkspace: failedCauses,
  });
  const failedBadge = describeWatchStatus(failed.status);
  assert.equal(failedBadge.label, '监听不可用');
  assert.match(failedBadge.detail, /network volume unsupported/);
  assert.equal(describeWatchStatus(failed.byWorkspace['ws-1']!).label, '监听不可用');
});

test('validateProjectNameDraft and submitProjectRename enforce boundary validation before host call', async () => {
  assert.equal(validateProjectNameDraft('   ').valid, false);
  assert.equal(validateProjectNameDraft('bad\nname').valid, false);
  assert.equal(validateProjectNameDraft('bad\u0085name').valid, false);
  assert.equal(validateProjectNameDraft('a'.repeat(MAX_PROJECT_NAME_CHARS + 1)).valid, false);
  assert.deepEqual(validateProjectNameDraft('  Durio Web  '), { valid: true, normalized: 'Durio Web' });

  let called = 0;
  const rejected = await submitProjectRename(
    async () => {
      called += 1;
      return sampleProjectView();
    },
    'proj-1',
    '   ',
  );
  assert.equal(rejected.ok, false);
  assert.equal(called, 0, 'invalid name must not call rename_project');

  let receivedName = '';
  const updated = sampleProjectView();
  updated.project.name = 'Durio Web';
  const accepted = await submitProjectRename(
    async (_id, name) => {
      receivedName = name;
      return updated;
    },
    'proj-1',
    '  Durio Web  ',
  );
  assert.equal(accepted.ok, true);
  assert.equal(receivedName, 'Durio Web');
});

test('describeProjectWorkspaces projects active workspaces without exposing raw UUIDs in labels', () => {
  const rows = describeProjectWorkspaces(sampleProjectView());
  assert.equal(rows.length, 1);
  const first = rows[0];
  assert.ok(first);
  assert.equal(first.label, 'durio-web');
  assert.equal(first.rootPath, '/Users/dev/durio-web');
  assert.equal(first.isActive, true);
  assert.equal(first.status.label, '可用');
});

test('Fix 3: watchStatusFromSync & watchStatusesByWorkspaceFromSync preserve resyncing, partial, and sibling unavailable states', () => {
  const partialSync = {
    kind: 'partial' as const,
    watching: 1,
    unavailable: 1,
    detail: 'FSEvents 失败',
  };
  const partialStatus = watchStatusFromSync(partialSync);
  assert.deepEqual(partialStatus, partialSync);
  const partialBadge = describeWatchStatus(partialStatus);
  assert.equal(partialBadge.tone, 'active');
  assert.match(partialBadge.label, /部分监听中/);
  assert.match(partialBadge.label, /1 个监听中/);
  assert.match(partialBadge.label, /1 个不可用/);
  assert.match(partialBadge.detail, /FSEvents 失败/);

  const resyncStatus = watchStatusFromSync({ kind: 'resyncing' });
  assert.deepEqual(resyncStatus, { kind: 'resyncing' });
  assert.equal(describeWatchStatus(resyncStatus).label, '正在重新同步');

  const mapped = watchStatusesByWorkspaceFromSync({
    'ws-a': { kind: 'resyncing' },
    'ws-b': { kind: 'unavailable', detail: '权限不足' },
    'ws-c': { kind: 'watching' },
  });
  assert.deepEqual(mapped, {
    'ws-a': { kind: 'resyncing' },
    'ws-b': { kind: 'unavailable', detail: '权限不足' },
    'ws-c': { kind: 'watching' },
  });

  // watch_project projection aggregates healthy + degraded sibling into partial while keeping each row accurate.
  const projected = watchStatusesFromProjectWatch({
    projectId: 'proj-1',
    workspaces: [
      { workspaceId: 'ws-a', state: { state: 'watching', workspaceId: 'ws-a' } },
      { workspaceId: 'ws-b', state: { state: 'unavailable', workspaceId: 'ws-b', detail: '目录卸载' } },
    ],
  });
  assert.equal(projected.status.kind, 'partial');
  assert.equal(projected.byWorkspace['ws-a']?.kind, 'watching');
  assert.deepEqual(projected.byWorkspace['ws-b'], { kind: 'unavailable', detail: '目录卸载' });

  // mergeWorkspaceWatchStatus preserves resyncing over watching, while unavailable wins over resyncing.
  assert.equal(
    mergeWorkspaceWatchStatus({ kind: 'watching' }, { kind: 'dropped', detail: 'overflow' }).kind,
    'resyncing',
  );
  assert.deepEqual(mergeWorkspaceWatchStatus({ kind: 'unavailable', detail: 'lost' }, { kind: 'started' }), {
    kind: 'unavailable',
    detail: 'lost',
  });
});

test('Fix 3: FileWatchEvent::Resync stays 正在重新同步 until identification settles and is not wiped by early watching update', async () => {
  const project: ProjectView = {
    ...sampleProjectView(),
    workspaces: [
      ...sampleProjectView().workspaces,
      {
        workspace: {
          id: 'ws-2',
          projectId: 'proj-1',
          rootPath: '/Users/dev/durio-api',
          registeredAt: 1_700_000_000_000,
        },
        directory: { state: 'available', empty: false },
      },
    ],
  };

  let resolveIdentify!: (value: ProjectIdentification) => void;
  const statuses: string[] = [];
  let settledCount = 0;
  const feed = createProjectIdentificationFeed({
    project,
    delayMs: 0,
    identify: () =>
      new Promise<ProjectIdentification>((resolve) => {
        resolveIdentify = resolve;
      }),
    onUpdate: () => {},
    onError: () => {},
    onWatchStatus: (next) => statuses.push(describeWatchStatus(next).label),
    onRefreshSettled: () => {
      settledCount += 1;
    },
    initialWatchStatus: { kind: 'watching' },
  });

  feed.fileEvent({
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'dropped', detail: 'kernel queue full' },
  });
  assert.equal(statuses.at(-1), '正在重新同步');

  // External watching update arriving before identification settles must NOT wipe 正在重新同步 back to 监听中.
  feed.watchStatus({ kind: 'watching' });
  assert.equal(statuses.at(-1), '正在重新同步');

  // Let debounce trigger identify_project, then settle.
  await new Promise((r) => setTimeout(r, 15));
  assert.equal(statuses.at(-1), '正在重新同步');
  resolveIdentify(sampleTsJsIdentification());
  await setImmediate();
  assert.equal(settledCount, 1);
  assert.equal(statuses.at(-1), '监听中');

  // If a sibling is unavailable (partial), settling after resync restores partial instead of flattening to 监听中.
  feed.watchStatus({ kind: 'partial', watching: 1, unavailable: 1, detail: 'ws-2 failed' });
  assert.match(statuses.at(-1) ?? '', /部分监听中/);
  feed.fileEvent({ kind: 'resync', workspaceId: 'ws-1', cause: { kind: 'rootChanged' } });
  assert.equal(statuses.at(-1), '正在重新同步');
  await new Promise((r) => setTimeout(r, 15));
  resolveIdentify(sampleTsJsIdentification());
  await setImmediate();
  assert.match(statuses.at(-1) ?? '', /部分监听中/);

  feed.cancel();
});

test('Fix 3 (#167): single-source watch resolution never lets Changed flip unavailable or partial header back to watching', () => {
  const multiProject: ProjectView = {
    ...sampleProjectView(),
    workspaces: [
      ...sampleProjectView().workspaces,
      {
        workspace: {
          id: 'ws-2',
          projectId: 'proj-1',
          rootPath: '/Users/dev/durio-api',
          registeredAt: 1_700_000_000_000,
        },
        directory: { state: 'available', empty: false },
      },
    ],
  };

  // Case 1 (App.tsx metadata watch failure): ws-1 is unavailable while its root watcher still emits Changed.
  const singleBase = { 'ws-1': { kind: 'unavailable', detail: 'metadata watch failed' } as const };
  const resync = applyFileWatchEventToResyncCauses({}, sampleProjectView(), {
    kind: 'changed',
    workspaceId: 'ws-1',
    paths: ['/Users/dev/durio-web/package.json'],
  });
  const afterSingleChanged = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1'],
    baseByWorkspace: singleBase,
    resyncCauseByWorkspace: resync,
  });
  assert.deepEqual(afterSingleChanged.status, { kind: 'unavailable', detail: 'metadata watch failed' });
  assert.deepEqual(afterSingleChanged.byWorkspace['ws-1'], { kind: 'unavailable', detail: 'metadata watch failed' });

  // Case 2 (Multi-root ws-1 watching + ws-2 unavailable): header aggregates to partial and stays partial after Changed on ws-1 or ws-2.
  const multiBase = {
    'ws-1': { kind: 'watching' } as const,
    'ws-2': { kind: 'unavailable', detail: 'FSEvents 失败' } as const,
  };
  let multiResync = applyFileWatchEventToResyncCauses({}, multiProject, {
    kind: 'changed',
    workspaceId: 'ws-1',
    paths: ['/Users/dev/durio-web/src/App.tsx'],
  });
  multiResync = applyFileWatchEventToResyncCauses(multiResync, multiProject, {
    kind: 'changed',
    workspaceId: 'ws-2',
    paths: ['/Users/dev/durio-api/package.json'],
  });
  const afterMultiChanged = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1', 'ws-2'],
    baseByWorkspace: multiBase,
    resyncCauseByWorkspace: multiResync,
  });
  assert.deepEqual(afterMultiChanged.status, {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'FSEvents 失败',
  });
  assert.equal(afterMultiChanged.byWorkspace['ws-1']?.kind, 'watching');
  assert.deepEqual(afterMultiChanged.byWorkspace['ws-2'], { kind: 'unavailable', detail: 'FSEvents 失败' });

  // Case 3 (Standalone multi-root Resync(failed) on ws-2): header becomes partial (NOT whole-project unavailable),
  // and Changed on healthy ws-1 leaves header at partial & ws-2 at unavailable.
  const bothHealthy = {
    'ws-1': { kind: 'watching' } as const,
    'ws-2': { kind: 'watching' } as const,
  };
  let standaloneResync = applyFileWatchEventToResyncCauses({}, multiProject, {
    kind: 'resync',
    workspaceId: 'ws-2',
    cause: { kind: 'failed', detail: 'volume unmounted' },
  });
  standaloneResync = applyFileWatchEventToResyncCauses(standaloneResync, multiProject, {
    kind: 'changed',
    workspaceId: 'ws-1',
    paths: ['/Users/dev/durio-web/package.json'],
  });
  const afterOneFailed = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1', 'ws-2'],
    baseByWorkspace: bothHealthy,
    resyncCauseByWorkspace: standaloneResync,
  });
  assert.deepEqual(afterOneFailed.status, {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'volume unmounted',
  });
  assert.equal(afterOneFailed.byWorkspace['ws-1']?.kind, 'watching');
  assert.deepEqual(afterOneFailed.byWorkspace['ws-2'], { kind: 'unavailable', detail: 'volume unmounted' });

  // When all roots fail, header escalates to whole-project unavailable; explicit recovery clears only recovered failed roots.
  const bothFailedResync = applyFileWatchEventToResyncCauses(standaloneResync, multiProject, {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'failed', detail: 'EMFILE' },
  });
  const afterBothFailed = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1', 'ws-2'],
    baseByWorkspace: bothHealthy,
    resyncCauseByWorkspace: bothFailedResync,
  });
  assert.equal(afterBothFailed.status.kind, 'unavailable');
  assert.match(afterBothFailed.status.detail, /volume unmounted/);
  assert.match(afterBothFailed.status.detail, /EMFILE/);

  const recoveredWs2 = clearRecoveredFailedResyncCauses(bothFailedResync, ['ws-2']);
  const afterWs2Recovered = resolveProjectWatchStatuses({
    workspaceIds: ['ws-1', 'ws-2'],
    baseByWorkspace: bothHealthy,
    resyncCauseByWorkspace: recoveredWs2,
  });
  assert.deepEqual(afterWs2Recovered.status, {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'EMFILE',
  });
});

test('Fix 3 (#167): feed emits consistent per-workspace and aggregated header watch statuses across multi-root events', () => {
  const multiProject: ProjectView = {
    ...sampleProjectView(),
    workspaces: [
      ...sampleProjectView().workspaces,
      {
        workspace: {
          id: 'ws-2',
          projectId: 'proj-1',
          rootPath: '/Users/dev/durio-api',
          registeredAt: 1_700_000_000_000,
        },
        directory: { state: 'available', empty: false },
      },
    ],
  };

  const emitted: Array<{ header: string; ws1: string; ws2: string }> = [];
  const feed = createProjectIdentificationFeed({
    project: multiProject,
    identify: async () => sampleTsJsIdentification(),
    onUpdate: () => {},
    onError: () => {},
    initialWatchStatusesByWorkspace: {
      'ws-1': { kind: 'watching' },
      'ws-2': { kind: 'unavailable', detail: 'metadata watch failed' },
    },
    onWatchStatuses: (resolved) => {
      emitted.push({
        header: describeWatchStatus(resolved.status).label,
        ws1: describeWatchStatus(resolved.byWorkspace['ws-1']!).label,
        ws2: describeWatchStatus(resolved.byWorkspace['ws-2']!).label,
      });
    },
  });

  // Changed on healthy ws-1 or degraded ws-2 must NOT emit a flip to watching.
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/src/index.ts'] });
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-2', paths: ['/Users/dev/durio-api/src/index.ts'] });
  assert.equal(emitted.length, 0);

  // Authoritative recovery on ws-2 lifts both ws-2 and header to 监听中 together.
  feed.watchStatusesByWorkspace({
    'ws-1': { kind: 'watching' },
    'ws-2': { kind: 'watching' },
  });
  assert.deepEqual(emitted.at(-1), { header: '监听中', ws1: '监听中', ws2: '监听中' });

  // Resync(failed) on ws-2 degrades ws-2 and header to 部分监听中 (never whole-project 监听不可用), and Changed on ws-1 keeps it partial.
  feed.fileEvent({ kind: 'resync', workspaceId: 'ws-2', cause: { kind: 'failed', detail: 'disk lost' } });
  assert.match(emitted.at(-1)?.header ?? '', /部分监听中/);
  assert.equal(emitted.at(-1)?.ws1, '监听中');
  assert.equal(emitted.at(-1)?.ws2, '监听不可用');

  const countBeforeChanged = emitted.length;
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/src/index.ts'] });
  assert.equal(emitted.length, countBeforeChanged, 'Changed on healthy sibling must not alter degraded partial state');

  feed.cancel();
});

test('Fix 3: ProjectPage uses watch_project + single-source resolveProjectWatchStatuses and App preserves SyncState losslessly', () => {
  const projectPageSource = readFileSync(new URL('./ProjectPage.tsx', import.meta.url), 'utf8');
  assert.doesNotMatch(
    projectPageSource,
    /invoke[^(]*\(\s*['"]watch_workspace['"]/,
    'ProjectPage must never invoke legacy watch_workspace that drops sibling watchers',
  );
  assert.match(projectPageSource, /invoke<ProjectWatchState>\(\s*['"]watch_project['"]/);
  assert.match(projectPageSource, /resolveProjectWatchStatuses\(/);
  assert.doesNotMatch(
    projectPageSource,
    /\bonWatchStatus\b|\bwatchState\?:|\bwatchStatesByWorkspace\?:/,
    'ProjectPage must not retain dual scalar watch status state or unused legacy WatchState props',
  );

  const appSource = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8');
  assert.match(appSource, /watchStatusFromSync\(editor\.state\.sync\)/);
  assert.match(appSource, /watchStatusesByWorkspaceFromSync\(editor\.state\.syncByWorkspace\)/);
});
