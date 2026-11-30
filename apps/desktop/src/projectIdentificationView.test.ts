import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import type { FileWatchEvent, ProjectIdentification, ProjectView, WatchState } from '@durio/protocol';
import {
  buildProjectIdentificationView,
  createProjectIdentificationFeed,
  describeProjectWorkspaces,
  describeWatchStatus,
  isIdentificationManifestPath,
  MAX_PROJECT_NAME_CHARS,
  mergeWorkspaceWatchStatus,
  PACKAGE_MANAGER_DEFAULT_NOTE,
  shouldRefreshIdentification,
  submitProjectRename,
  TRUNCATED_SCAN_LABEL,
  UNIDENTIFIED_LABEL,
  validateProjectNameDraft,
  watchStatusAfterEvent,
  watchStatusAfterRefreshSettled,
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

  // Watch unavailable state displays reason honestly.
  const unavailable: WatchState = { state: 'unavailable', workspaceId: 'ws-1', detail: 'EMFILE: too many open files' };
  feed.watchState(unavailable);
  const badge = describeWatchStatus(watchStatusFromState(unavailable));
  assert.equal(badge.label, '监听不可用');
  assert.match(badge.detail, /EMFILE/);

  // Recovery after unavailable via non-failed resync settles cleanly to 监听中 (not stale 监听不可用).
  feed.fileEvent({ kind: 'resync', workspaceId: 'ws-1', cause: { kind: 'started' } });
  assert.equal(statuses.at(-1), '正在重新同步');
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 3);
  assert.equal(statuses.at(-1), '监听中');

  // Recovery after unavailable via changed event also settles cleanly to 监听中.
  feed.watchState(unavailable);
  assert.equal(statuses.at(-1), '监听不可用');
  feed.fileEvent({ kind: 'changed', workspaceId: 'ws-1', paths: ['/Users/dev/durio-web/package.json'] });
  assert.equal(statuses.at(-1), '监听中');
  t.mock.timers.tick(WATCH_COALESCE_MS);
  await setImmediate();
  assert.equal(calls, 4);
  assert.equal(statuses.at(-1), '监听中');

  feed.cancel();
});

test('watch status helpers handle all three states (监听中 / 正在重新同步 / 不可用原因)', () => {
  const project = sampleProjectView();
  const watching = watchStatusFromState({ state: 'watching', workspaceId: 'ws-1' });
  assert.equal(describeWatchStatus(watching).label, '监听中');

  const resyncing = watchStatusAfterEvent(watching, project, {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'rootChanged' },
  });
  assert.equal(describeWatchStatus(resyncing).label, '正在重新同步');

  const settled = watchStatusAfterRefreshSettled(resyncing, { state: 'watching', workspaceId: 'ws-1' });
  assert.equal(describeWatchStatus(settled).label, '监听中');

  const failed = watchStatusAfterEvent(watching, project, {
    kind: 'resync',
    workspaceId: 'ws-1',
    cause: { kind: 'failed', detail: 'network volume unsupported' },
  });
  const failedBadge = describeWatchStatus(failed);
  assert.equal(failedBadge.label, '监听不可用');
  assert.match(failedBadge.detail, /network volume unsupported/);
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

test('Fix 3: ProjectPage uses watch_project (never legacy watch_workspace) and App preserves SyncState losslessly', () => {
  const projectPageSource = readFileSync(new URL('./ProjectPage.tsx', import.meta.url), 'utf8');
  assert.doesNotMatch(
    projectPageSource,
    /invoke[^(]*\(\s*['"]watch_workspace['"]/,
    'ProjectPage must never invoke legacy watch_workspace that drops sibling watchers',
  );
  assert.match(projectPageSource, /invoke<ProjectWatchState>\(\s*['"]watch_project['"]/);

  const appSource = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8');
  assert.match(appSource, /watchStatusFromSync\(editor\.state\.sync\)/);
  assert.match(appSource, /watchStatusesByWorkspaceFromSync\(editor\.state\.syncByWorkspace\)/);
});
