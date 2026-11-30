// 票 143：侧栏项目排序、路径摘要、目录徽标、窗口标题、归档确认（Q6）、已归档恢复（Q2）与多项目控制器。
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  ArchiveProjectOutcome,
  DirectoryState,
  OpenWorkspace,
  Project,
  ProjectActiveResource,
  ProjectView,
  WorkspaceView,
} from '@durio/protocol';
import {
  ARCHIVE_CONTINUES_NOTE,
  archiveConfirmView,
  archivedResourceActions,
  followProjects,
  projectDirectoryBadge,
  projectRowView,
  projectWorkspaceSummary,
  sortActiveProjects,
  sortArchivedProjects,
  splitProjects,
  syncWindowTitle,
  validateProjectNameInput,
  windowTitle,
  type ProjectsHost,
  type ProjectsState,
} from './projectView.ts';

function wsView(
  id: string,
  projectId: string,
  rootPath: string,
  directory: DirectoryState = { state: 'available', empty: false },
): WorkspaceView {
  return {
    workspace: { id, projectId, rootPath, registeredAt: 1_700_000_000_000 },
    directory,
  };
}

function projectView(
  id: string,
  name: string,
  extra: Partial<Project> = {},
  workspaces?: WorkspaceView[],
): ProjectView {
  const list = workspaces ?? [wsView(`ws-${id}`, id, `/work/${id}`)];
  const activeWorkspaceId =
    extra.activeWorkspaceId !== undefined ? extra.activeWorkspaceId : (list[0]?.workspace.id ?? null);
  const project: Project = {
    id,
    name,
    createdAt: 1_700_000_000_000,
    pinnedAt: null,
    archivedAt: null,
    lastOpenedAt: 1_700_000_000_000,
    ...extra,
    activeWorkspaceId,
  };
  const activeWorkspace = list.find((w) => w.workspace.id === activeWorkspaceId) ?? null;
  return { project, workspaces: list, activeWorkspace };
}

test('active projects sort pinned first (pinnedAt ASC), then lastOpenedAt DESC, excluding archived projects', () => {
  const archived = projectView('arch', 'Archived', {
    archivedAt: 500,
    pinnedAt: 1,
    lastOpenedAt: 999,
  });
  const unpinnedOld = projectView('u1', 'Old', { lastOpenedAt: 100 });
  const unpinnedNew = projectView('u2', 'New', { lastOpenedAt: 300 });
  const pinnedLater = projectView('p2', 'Pinned 2', { pinnedAt: 20, lastOpenedAt: 50 });
  const pinnedEarlier = projectView('p1', 'Pinned 1', { pinnedAt: 10, lastOpenedAt: 10 });

  const sorted = sortActiveProjects([unpinnedOld, archived, pinnedLater, unpinnedNew, pinnedEarlier]);
  assert.deepEqual(
    sorted.map((p) => p.project.id),
    ['p1', 'p2', 'u2', 'u1'],
  );

  const archOlder = projectView('arch-old', 'Older Arch', { archivedAt: 200 });
  const split = splitProjects([unpinnedOld, archOlder, archived, pinnedEarlier]);
  assert.deepEqual(
    split.active.map((p) => p.project.id),
    ['p1', 'u1'],
  );
  assert.deepEqual(
    split.archived.map((p) => p.project.id),
    ['arch', 'arch-old'],
  );
  assert.deepEqual(
    sortArchivedProjects([archOlder, archived, unpinnedNew]).map((p) => p.project.id),
    ['arch', 'arch-old'],
  );
});

test('workspace summary shows single path or first directory name with workspace count', () => {
  const empty = projectView('empty', 'Empty', { activeWorkspaceId: null }, []);
  assert.equal(projectWorkspaceSummary(empty), '暂无工作目录');

  const single = projectView('one', 'One', {}, [wsView('w1', 'one', '/Users/dev/frontend')]);
  assert.equal(projectWorkspaceSummary(single), '/Users/dev/frontend');

  const multi = projectView('two', 'Fullstack', {}, [
    wsView('w1', 'two', '/Users/dev/frontend'),
    wsView('w2', 'two', '/Users/dev/backend'),
    wsView('w3', 'two', '/Users/dev/shared'),
  ]);
  assert.equal(projectWorkspaceSummary(multi), 'frontend 等 3 个工作目录');
});

test('directory badge surfaces osDenied as 权限不足 and other unavailability as 目录不可用', () => {
  const ok = projectView('ok', 'Ok');
  assert.equal(projectDirectoryBadge(ok), undefined);

  const missing = projectView('miss', 'Miss', {}, [
    wsView('w1', 'miss', '/work/miss', {
      state: 'unavailable',
      problem: { kind: 'missing', detail: 'ENOENT' },
    }),
  ]);
  assert.deepEqual(projectDirectoryBadge(missing), { tone: 'err', label: '目录不可用' });

  const denied = projectView('tcc', 'TCC', {}, [
    wsView('w1', 'tcc', '/work/tcc', {
      state: 'unavailable',
      problem: { kind: 'osDenied', detail: 'EPERM' },
    }),
  ]);
  assert.deepEqual(projectDirectoryBadge(denied), { tone: 'err', label: '权限不足' });

  const mixed = projectView('mix', 'Mix', {}, [
    wsView('w1', 'mix', '/work/ok'),
    wsView('w2', 'mix', '/work/tcc', {
      state: 'unavailable',
      problem: { kind: 'osDenied', detail: 'EPERM' },
    }),
  ]);
  assert.deepEqual(projectDirectoryBadge(mixed), { tone: 'err', label: '权限不足' });
});

test('windowTitle formats active project name and falls back to durio when empty', async () => {
  assert.equal(windowTitle(null), 'durio');
  assert.equal(windowTitle(undefined), 'durio');
  assert.equal(windowTitle(projectView('p1', 'durio-app')), 'durio-app — durio');
  assert.equal(windowTitle(projectView('p1', '   ')), 'durio');

  const applied: string[] = [];
  await syncWindowTitle('durio-app — durio', async (t) => {
    applied.push(t);
  });
  assert.deepEqual(applied, ['durio-app — durio']);

  // Failing native setter must not throw out of syncWindowTitle.
  await assert.doesNotReject(() =>
    syncWindowTitle('durio', async () => {
      throw new Error('permission denied');
    }),
  );
});

test('archive confirmation lists active runs, paused runs, terminals, and background jobs with Q6 guidance', () => {
  const proj = projectView('p1', 'MyApp').project;
  const resources: ProjectActiveResource[] = [
    {
      kind: 'run',
      id: 'run-uuid-1',
      workspaceId: 'ws-uuid-1',
      workspaceRoot: '/work/app',
      label: '修复构建',
      detail: '执行进行中',
    },
    {
      kind: 'pausedRun',
      id: 'run-uuid-2',
      workspaceId: 'ws-uuid-1',
      workspaceRoot: '/work/app',
      label: '重构模块',
      detail: '执行已暂停',
    },
    {
      kind: 'terminal',
      id: 'term-uuid-1',
      workspaceId: 'ws-uuid-1',
      workspaceRoot: '/work/app',
      label: '终端：pnpm dev',
      detail: '终端运行中',
    },
    {
      kind: 'backgroundJob',
      id: 'job-uuid-1',
      workspaceId: 'ws-uuid-1',
      workspaceRoot: '/work/app',
      label: '后台作业：vite',
      detail: '后台作业运行中',
    },
  ];

  const confirm = archiveConfirmView(proj, resources);
  assert.match(confirm.title, /MyApp/);
  assert.ok(confirm.note.includes('归档不会停止这些执行，可在监督入口／已归档视图继续查看与停止'));
  assert.equal(confirm.note, ARCHIVE_CONTINUES_NOTE);
  assert.deepEqual(
    confirm.resources.map((r) => [r.kindLabel, r.label, r.workspaceRoot]),
    [
      ['进行中的 Run', '修复构建', '/work/app'],
      ['已暂停的 Run', '重构模块', '/work/app'],
      ['运行中的终端', '终端：pnpm dev', '/work/app'],
      ['后台作业', '后台作业：vite', '/work/app'],
    ],
  );
  // No internal UUIDs exposed in displayed fields.
  for (const r of confirm.resources) {
    assert.doesNotMatch(`${r.kindLabel} ${r.label} ${r.detail}`, /uuid/);
  }
  assert.deepEqual(archivedResourceActions(resources[0]!), { canStop: true, stopKind: 'run' });
  assert.deepEqual(archivedResourceActions(resources[1]!), { canStop: true, stopKind: 'run' });
  assert.deepEqual(archivedResourceActions(resources[2]!), { canStop: true, stopKind: 'terminal' });
  assert.deepEqual(archivedResourceActions(resources[3]!), { canStop: false });
});

test('projectRowView and validateProjectNameInput produce readable display fields and reject invalid names', () => {
  const row = projectRowView(projectView('p1', 'Alpha', { pinnedAt: 100 }), 'p1', 'main');
  assert.equal(row.name, 'Alpha');
  assert.equal(row.current, true);
  assert.equal(row.pinned, true);
  assert.equal(row.branch, 'main');
  assert.equal(row.workspaceSummary, '/work/p1');

  assert.ok(validateProjectNameInput('   '));
  assert.ok(validateProjectNameInput('bad\nname'));
  assert.ok(validateProjectNameInput('x'.repeat(201)));
  assert.equal(validateProjectNameInput('合法项目名'), undefined);
});

function projectsHarness(initial: ProjectView[], currentId: string | null) {
  const map = new Map(initial.map((p) => [p.project.id, structuredClone(p)]));
  let current: string | null = currentId;
  const activeResourcesByProject = new Map<string, ProjectActiveResource[]>();
  const states: ProjectsState[] = [];
  let nextOpen: () => Promise<OpenWorkspace> = async () => ({ outcome: 'cancelled' });
  const requested: OpenWorkspace[] = [];

  const sortedAll = () => {
    const { active, archived } = splitProjects([...map.values()]);
    return [...active, ...archived];
  };

  const host: ProjectsHost = {
    list: async (includeArchived) => (includeArchived ? sortedAll() : sortActiveProjects([...map.values()])),
    current: async () => (current ? structuredClone(map.get(current) ?? null) : null),
    openFolder: () => nextOpen(),
    takeRequested: async () => requested.shift() ?? null,
    switchProject: async (projectId) => {
      const target = map.get(projectId);
      if (!target || target.project.archivedAt !== null) throw new Error('项目不可切换');
      target.project.lastOpenedAt += 1000;
      current = projectId;
      return structuredClone(target);
    },
    renameProject: async (projectId, name) => {
      const target = map.get(projectId);
      if (!target) throw new Error('找不到项目');
      target.project.name = name.trim();
      return structuredClone(target);
    },
    pinProject: async (projectId, pinned) => {
      const target = map.get(projectId);
      if (!target) throw new Error('找不到项目');
      target.project.pinnedAt = pinned ? Date.now() : null;
      return structuredClone(target);
    },
    archiveProject: async (projectId, confirmed): Promise<ArchiveProjectOutcome> => {
      const target = map.get(projectId);
      if (!target) throw new Error('找不到项目');
      const resources = activeResourcesByProject.get(projectId) ?? [];
      if (target.project.archivedAt !== null) {
        return {
          outcome: 'archived',
          project: structuredClone(target.project),
          activeResources: resources,
          currentProject: current ? structuredClone(map.get(current) ?? null) : null,
        };
      }
      if (!confirmed && resources.length > 0) {
        return { outcome: 'needsConfirmation', project: structuredClone(target.project), activeResources: resources };
      }
      target.project.archivedAt = Date.now();
      if (current === projectId) {
        const remaining = sortActiveProjects([...map.values()]);
        current = remaining[0]?.project.id ?? null;
      }
      return {
        outcome: 'archived',
        project: structuredClone(target.project),
        activeResources: resources,
        currentProject: current ? structuredClone(map.get(current) ?? null) : null,
      };
    },
    unarchiveProject: async (projectId) => {
      const target = map.get(projectId);
      if (!target) throw new Error('找不到项目');
      target.project.archivedAt = null;
      return structuredClone(target);
    },
  };

  const controller = followProjects(host, (s) => states.push(s));
  return {
    controller,
    states,
    last: () => states.at(-1)!,
    map,
    activeResourcesByProject,
    setNextOpen: (fn: () => Promise<OpenWorkspace>) => {
      nextOpen = fn;
    },
    pushRequested: (o: OpenWorkspace) => requested.push(o),
    setCurrent: (id: string | null) => {
      current = id;
    },
  };
}

test('followProjects handles switch, rename, pin, Q6 archive confirmation, auto-switch, welcome state, and unarchive', async () => {
  const p1 = projectView('p1', 'Alpha', { lastOpenedAt: 200 });
  const p2 = projectView('p2', 'Beta', { lastOpenedAt: 100 });
  const h = projectsHarness([p1, p2], 'p1');
  await h.controller.refresh();

  assert.equal(h.last().current?.project.id, 'p1');
  assert.deepEqual(
    splitProjects(h.last().projects).active.map((p) => p.project.id),
    ['p1', 'p2'],
  );

  // Pin p2 -> moves to top of active list.
  await h.controller.togglePin('p2', true);
  assert.deepEqual(
    splitProjects(h.last().projects).active.map((p) => p.project.id),
    ['p2', 'p1'],
  );

  // Rename p1.
  const renamed = await h.controller.renameProject('p1', 'Alpha Renamed');
  assert.equal(renamed.ok, true);
  assert.equal(h.last().current?.project.name, 'Alpha Renamed');

  // Archive p1 when it has an active terminal -> requires confirmation first (Q6).
  h.activeResourcesByProject.set('p1', [
    {
      kind: 'terminal',
      id: 'inst-1',
      workspaceId: 'ws-p1',
      workspaceRoot: '/work/p1',
      label: '终端：pnpm dev',
      detail: '终端运行中',
    },
  ]);
  const first = await h.controller.requestArchive('p1');
  assert.equal(first, 'needsConfirmation');
  assert.equal(h.last().archiveConfirm?.project.id, 'p1');
  assert.equal(h.last().archiveConfirm?.activeResources.length, 1);
  assert.equal(h.last().current?.project.id, 'p1', 'project is not archived before user confirms');

  // Confirm archive -> p1 moves to archived, current auto-switches to p2, active resources tracked for supervision.
  await h.controller.confirmArchive();
  assert.equal(h.last().archiveConfirm, undefined);
  assert.equal(h.last().current?.project.id, 'p2');
  assert.equal(h.last().archivedActive.p1?.length, 1);
  assert.match(h.last().notice?.text ?? '', /归档不会停止这些执行/);

  // Archive last remaining active project (p2, no active resources) -> auto-switches to welcome state (null).
  const second = await h.controller.requestArchive('p2');
  assert.equal(second, 'archived');
  assert.equal(h.last().current, null);
  assert.equal(splitProjects(h.last().projects).active.length, 0);
  assert.equal(splitProjects(h.last().projects).archived.length, 2);

  // Unarchive p1 -> returns to active list without crashing welcome state.
  await h.controller.unarchiveProject('p1');
  assert.deepEqual(
    splitProjects(h.last().projects).active.map((p) => p.project.id),
    ['p1'],
  );
  assert.equal(h.last().archivedActive.p1, undefined);

  // Switch to restored p1.
  await h.controller.switchProject('p1');
  assert.equal(h.last().current?.project.id, 'p1');
});

test('opening a folder that hits an archived project shows the Q2 restore notice and refreshes projects', async () => {
  const archived = projectView('p1', 'LegacyApp', { archivedAt: 500 });
  const h = projectsHarness([archived], null);
  await h.controller.refresh();
  assert.equal(h.last().current, null);

  h.setNextOpen(async () => {
    const target = h.map.get('p1')!;
    target.project.archivedAt = null;
    h.setCurrent('p1');
    return {
      outcome: 'opened',
      view: target.workspaces[0]!,
      reused: true,
      project: structuredClone(target.project),
      unarchived: true,
      notice: '已从归档恢复项目 LegacyApp',
    };
  });

  await h.controller.openFolder();
  assert.equal(h.last().current?.project.id, 'p1');
  assert.equal(h.last().notice?.tone, 'ok');
  assert.equal(h.last().notice?.text, '已从归档恢复项目 LegacyApp');
  assert.equal(splitProjects(h.last().projects).active.length, 1);
});
