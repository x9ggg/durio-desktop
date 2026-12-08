// 票 143：侧栏项目排序、路径摘要、目录徽标、窗口标题、归档确认（Q6）、已归档恢复（Q2）与多项目控制器。
import { strict as assert } from 'node:assert';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import type {
  ArchiveProjectOutcome,
  DirectoryState,
  OpenWorkspace,
  Project,
  ProjectActiveResource,
  ProjectView,
  RunSummary,
  WorkspaceView,
} from '@durio/protocol';
import {
  MAX_PROJECT_NAME_CHARS as ID_MAX_PROJECT_NAME_CHARS,
  validateProjectNameDraft as idValidateProjectNameDraft,
} from './projectIdentificationView.ts';
import {
  ARCHIVE_CONTINUES_NOTE,
  MAX_PROJECT_NAME_CHARS,
  archiveConfirmView,
  archivedResourceActions,
  archivedRunRow,
  archivedRunStopResult,
  archivedTerminalStopResult,
  buildProjectMenuItems,
  clampMenuPosition,
  followProjects,
  loadArchivedProjectRuns,
  nextProjectMenuState,
  projectDirectoryBadge,
  projectRowTooltip,
  projectRowView,
  projectWorkspaceSummary,
  reconcileProjectMenuState,
  sortActiveProjects,
  sortArchivedProjects,
  splitProjects,
  syncWindowTitle,
  validateProjectNameDraft,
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
  assert.equal(confirm.title, '归档项目「MyApp」？');
  assert.equal(confirm.confirmLabel, '确认归档项目');
  assert.ok(!confirm.title.includes('从列表里移除'));
  assert.ok(!confirm.confirmLabel.includes('从列表里移除'));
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
    selectWorkspace: async (workspaceId) => {
      for (const proj of map.values()) {
        const ws = proj.workspaces.find((w) => w.workspace.id === workspaceId);
        if (!ws) continue;
        if (proj.project.archivedAt !== null) throw new Error('该项目已归档，请先恢复后再切换工作目录');
        proj.project.activeWorkspaceId = workspaceId;
        proj.activeWorkspace = structuredClone(ws);
        return structuredClone(proj);
      }
      throw new Error(`找不到工作目录 ${workspaceId}`);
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
  assert.equal(h.last().notice?.text, '已归档项目「Beta」，可在「已归档的项目与会话」中查看或恢复。');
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

test('refreshArchivedResources never touches active projects and serializes against unarchive and openFolder', async () => {
  const active = projectView('p-active', 'ActiveApp');
  const events: string[] = [];
  const readGate = Promise.withResolvers<void>();
  let holdNextArchiveCall = false;
  let archivedFlag: number | null = 500;
  let activeResources: ProjectActiveResource[] = [
    {
      kind: 'terminal',
      id: 'inst-1',
      workspaceId: 'ws-p-arch',
      workspaceRoot: '/work/p-arch',
      label: '终端：dev',
      detail: '终端运行中',
    },
  ];
  const states: ProjectsState[] = [];

  const currentProjectView = (): ProjectView => projectView('p-arch', 'ArchivedApp', { archivedAt: archivedFlag });

  const host: ProjectsHost = {
    list: async () => [active, currentProjectView()],
    current: async () => active,
    openFolder: async () => {
      events.push('openFolder:start');
      archivedFlag = null;
      return {
        outcome: 'opened',
        view: currentProjectView().workspaces[0]!,
        reused: true,
        project: currentProjectView().project,
        unarchived: true,
        notice: '已从归档恢复项目 ArchivedApp',
      };
    },
    switchProject: async () => active,
    selectWorkspace: async () => active,
    renameProject: async () => active,
    pinProject: async () => active,
    archiveProject: async (projectId, confirmed) => {
      events.push(`archiveProject:${projectId}:${confirmed}`);
      if (holdNextArchiveCall) {
        holdNextArchiveCall = false;
        await readGate.promise;
      }
      // Mirror real #142 SQLite behavior: calling archiveProject(id, false) on an unarchived project with 0 active resources re-archives it!
      if (projectId === 'p-arch' && archivedFlag === null && activeResources.length === 0) {
        archivedFlag = 999;
      }
      return {
        outcome: 'archived',
        project: currentProjectView().project,
        activeResources: [...activeResources],
        currentProject: active,
      };
    },
    unarchiveProject: async (projectId) => {
      events.push(`unarchiveProject:${projectId}`);
      archivedFlag = null;
      return currentProjectView();
    },
  };

  const controller = followProjects(host, (s) => states.push(s));
  await controller.refresh();

  // 1. Active project must never invoke archiveProject.
  await controller.refreshArchivedResources('p-active');
  assert.equal(events.length, 0, 'refreshArchivedResources must not call archiveProject on an active project');

  // 2. While refreshArchivedResources('p-arch') is in flight, unarchiveProject waits for it first and blocks concurrent reads.
  activeResources = [];
  holdNextArchiveCall = true;
  const reading = controller.refreshArchivedResources('p-arch');
  const unarchiving = controller.unarchiveProject('p-arch');
  // Attempting a second read while unarchive is transitioning must be ignored.
  await controller.refreshArchivedResources('p-arch');
  assert.deepEqual(
    events,
    ['archiveProject:p-arch:false'],
    'unarchive must wait for in-flight archived read before mutating',
  );
  readGate.resolve();
  await Promise.all([reading, unarchiving]);
  assert.deepEqual(events, ['archiveProject:p-arch:false', 'unarchiveProject:p-arch']);
  assert.equal(archivedFlag, null, 'project must remain unarchived and never be silently re-archived');
  assert.equal(
    states.at(-1)?.archivedActive['p-arch'],
    undefined,
    'stale archivedActive must not remain after unarchive',
  );

  // 3. Same protection for openFolder (Q2 auto-unarchive): waits for in-flight archived read first.
  archivedFlag = 600;
  activeResources = [
    {
      kind: 'run',
      id: 'r1',
      workspaceId: 'ws-p-arch',
      workspaceRoot: '/work/p-arch',
      label: 'Run',
      detail: '执行进行中',
    },
  ];
  await controller.refresh();
  events.length = 0;
  const openGate = Promise.withResolvers<void>();
  let holdSecond = true;
  const origArchive = host.archiveProject;
  host.archiveProject = async (id, confirmed) => {
    events.push(`archive2:${id}`);
    if (holdSecond) {
      holdSecond = false;
      await openGate.promise;
    }
    return origArchive(id, confirmed);
  };
  const reading2 = controller.refreshArchivedResources('p-arch');
  const opening = controller.openFolder();
  await controller.refreshArchivedResources('p-arch');
  assert.deepEqual(events, ['archive2:p-arch'], 'openFolder must wait for in-flight archived read');
  openGate.resolve();
  await Promise.all([reading2, opening]);
  assert.equal(archivedFlag, null);
  assert.equal(states.at(-1)?.archivedActive['p-arch'], undefined);
});

test('archived stop outcome helpers surface terminal refusals as errors and distinguish run stop kinds', () => {
  assert.deepEqual(archivedTerminalStopResult('pnpm dev', { kind: 'accepted' }), {
    ok: true,
    tone: 'ok',
    text: '已请求停止终端：pnpm dev',
  });
  const refused = archivedTerminalStopResult('pnpm dev', { kind: 'refused', detail: '终端已结束' });
  assert.equal(refused.ok, false);
  assert.equal(refused.tone, 'err');
  assert.match(refused.text, /终端已结束/);

  const dummyRun = {} as RunSummary;
  assert.deepEqual(archivedRunStopResult('构建', { kind: 'stopping', run: dummyRun }), {
    ok: true,
    tone: 'ok',
    text: '构建：已停止派发，正在收束在途工作',
  });
  assert.equal(archivedRunStopResult('构建', { kind: 'repeated', run: dummyRun }).tone, 'ok');
  const ended = archivedRunStopResult('构建', { kind: 'ended', run: dummyRun });
  assert.equal(ended.tone, 'active');
  assert.match(ended.text, /已结束/);
});

test('unarchiveProject returns false on host failure without losing error and true on success', async () => {
  const h = projectsHarness([projectView('p1', '已归档项目', { archivedAt: 100 })], null);
  await h.controller.refresh();

  const failed = await h.controller.unarchiveProject('missing-project');
  assert.equal(failed, false);
  assert.match(h.last().error ?? '', /无法恢复项目/);

  const ok = await h.controller.unarchiveProject('p1');
  assert.equal(ok, true);
  assert.equal(h.last().error, undefined);
});

test('Fix 1: followProjects.selectWorkspace switches active workspace, refreshes projects, and surfaces refusals', async () => {
  const wsA = wsView('ws-a', 'p1', '/work/frontend');
  const wsB = wsView('ws-b', 'p1', '/work/backend');
  const p1 = projectView('p1', 'Fullstack', { activeWorkspaceId: 'ws-a' }, [wsA, wsB]);
  const h = projectsHarness([p1], 'p1');
  await h.controller.refresh();

  assert.equal(h.last().current?.project.activeWorkspaceId, 'ws-a');
  assert.equal(h.last().current?.activeWorkspace?.workspace.id, 'ws-a');

  const ok = await h.controller.selectWorkspace('ws-b');
  assert.equal(ok, true);
  assert.equal(h.last().current?.project.activeWorkspaceId, 'ws-b');
  assert.equal(h.last().current?.activeWorkspace?.workspace.id, 'ws-b');
  assert.equal(h.last().projects[0]?.project.activeWorkspaceId, 'ws-b');
  assert.match(h.last().notice?.text ?? '', /backend/);

  const missing = await h.controller.selectWorkspace('ws-removed');
  assert.equal(missing, false);
  assert.match(h.last().error ?? '', /无法切换当前工作目录/);
  assert.equal(h.last().current?.project.activeWorkspaceId, 'ws-b');
});

test('Fix 4: archived history inspector queries projectId (retaining soft-removed workspaces) and labels Workspace 已移除', async () => {
  const calls: Array<{ projectId: string; workspaceId: null; after: null }> = [];
  const activeRun: RunSummary = {
    id: 'run-active',
    taskId: 't1',
    sessionId: 's1',
    turnId: 'u1',
    turnSeq: 1,
    projectId: 'p-arch',
    workspaceId: 'ws-active',
    workspaceRoot: '/work/frontend',
    workspaceLabel: 'frontend',
    workspaceRemoved: false,
    input: '构建前端',
    status: { state: 'completed' },
    output: 'ok',
    traceGap: null,
    acceptedAt: 1_700_000_000_000,
    endedAt: 1_700_000_001_000,
    modelRequestCount: 1,
    pause: null,
    stopRequest: null,
    unsettledProcesses: 0,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
  };
  const removedRun: RunSummary = {
    ...activeRun,
    id: 'run-removed',
    turnSeq: 2,
    workspaceId: 'ws-soft-removed',
    workspaceRoot: '/work/legacy-api',
    workspaceLabel: 'legacy-api',
    workspaceRemoved: true,
    input: '迁移接口',
  };

  const runs = await loadArchivedProjectRuns(async (args) => {
    calls.push(args);
    return { runs: [removedRun, activeRun], next: null };
  }, 'p-arch');

  assert.deepEqual(calls, [{ projectId: 'p-arch', workspaceId: null, after: null }]);
  assert.equal(runs.length, 2);

  const removedRow = archivedRunRow(removedRun);
  assert.equal(removedRow.workspaceLabel, 'legacy-api');
  assert.equal(removedRow.workspaceRemoved, true);
  assert.equal(removedRow.removedBadge, 'Workspace 已移除');
  assert.equal(removedRow.turnLabel, '第 2 轮');

  const activeRow = archivedRunRow(activeRun);
  assert.equal(activeRow.workspaceLabel, 'frontend');
  assert.equal(activeRow.workspaceRemoved, false);
  assert.equal(activeRow.removedBadge, undefined);

  const sidebarSource = readFileSync(new URL('./ProjectSidebar.tsx', import.meta.url), 'utf8');
  assert.match(sidebarSource, /loadArchivedProjectRuns\(/);
  assert.match(sidebarSource, /archivedRunRow\(/);
  assert.doesNotMatch(sidebarSource, /workspaceIds\.map\(/);
});

test('Fix 5: projectView and projectIdentificationView share the single project name validator', () => {
  assert.equal(ID_MAX_PROJECT_NAME_CHARS, MAX_PROJECT_NAME_CHARS);
  assert.equal(idValidateProjectNameDraft, validateProjectNameDraft);
  assert.equal(validateProjectNameInput('bad\u0085name'), '项目名称不能包含控制字符');
  assert.equal(
    validateProjectNameInput('a'.repeat(MAX_PROJECT_NAME_CHARS + 1)),
    `项目名称不能超过 ${MAX_PROJECT_NAME_CHARS} 个字符`,
  );
});

test('票 180: projectRowTooltip, buildProjectMenuItems, and clampMenuPosition project single-line SessionNav actions', () => {
  const pinnedRow = projectRowView(
    projectView('p1', 'Alpha', { pinnedAt: 10 }, [
      wsView('w1', 'p1', '/work/alpha', { state: 'unavailable', problem: { kind: 'missing', detail: 'ENOENT' } }),
    ]),
    'p1',
  );
  assert.equal(projectRowTooltip(pinnedRow), 'Alpha · 已置顶 · 目录不可用 · /work/alpha');

  const plainRow = projectRowView(projectView('p2', 'Beta'), 'p1');
  assert.equal(projectRowTooltip(plainRow), 'Beta · /work/p2');

  const called: string[] = [];
  const withOpen = buildProjectMenuItems(pinnedRow, {
    onOpenProject: () => called.push('open'),
    onTogglePin: () => called.push('pin'),
    onStartRename: () => called.push('rename'),
    onArchive: () => called.push('archive'),
  });
  assert.deepEqual(
    withOpen.map((item) => (item.kind === 'separator' ? '---' : `${item.label}:${item.icon}:${Boolean(item.danger)}`)),
    ['打开项目页:external:false', '取消置顶:star:false', '重命名:pencil:false', '---', '归档项目:archive:true'],
  );
  for (const item of withOpen) {
    if (item.kind !== 'separator') item.onSelect();
  }
  assert.deepEqual(called, ['open', 'pin', 'rename', 'archive']);

  const withoutOpen = buildProjectMenuItems(plainRow, {
    onTogglePin: () => {},
    onStartRename: () => {},
    onArchive: () => {},
  });
  assert.deepEqual(
    withoutOpen.map((item) => (item.kind === 'separator' ? '---' : item.label)),
    ['置顶', '重命名', '---', '归档项目'],
  );

  // Viewport clamping: normal, overflow right/bottom, negative coordinates, and narrow viewport.
  assert.deepEqual(clampMenuPosition(120, 80, 184, 160, 1280, 820), { left: 120, top: 80 });
  assert.deepEqual(clampMenuPosition(1250, 790, 184, 160, 1280, 820), { left: 1088, top: 652 });
  assert.deepEqual(clampMenuPosition(-20, -10, 184, 160, 1280, 820), { left: 8, top: 8 });
  assert.deepEqual(clampMenuPosition(50, 50, 184, 160, 150, 120), { left: 8, top: 8 });
});

test('票 180 Fix Round 1: project action menu toggle, busy/renaming lifecycle, and disabled menu items', () => {
  const viewport = { width: 1280, height: 820 };
  const baseTrigger = {
    x: 120,
    y: 80,
    menuWidth: 184,
    menuHeight: 172,
    viewport,
    busy: false,
    renaming: false,
  };

  // Opening via ⋯ sets source='more'; clicking ⋯ again toggles it closed.
  const openedMore = nextProjectMenuState(null, { ...baseTrigger, source: 'more' });
  assert.deepEqual(openedMore, { source: 'more', left: 120, top: 80 });
  assert.equal(nextProjectMenuState(openedMore, { ...baseTrigger, source: 'more' }), null);

  // Right-click opens with source='context'; repeated right-click repositions; clicking ⋯ switches to source='more'.
  const openedContext = nextProjectMenuState(null, { ...baseTrigger, source: 'context', x: 1250, y: 790 });
  assert.deepEqual(openedContext, { source: 'context', left: 1088, top: 640 });
  assert.deepEqual(nextProjectMenuState(openedContext, { ...baseTrigger, source: 'context', x: 200, y: 150 }), {
    source: 'context',
    left: 200,
    top: 150,
  });
  assert.deepEqual(nextProjectMenuState(openedContext, { ...baseTrigger, source: 'more', x: 140, y: 90 }), {
    source: 'more',
    left: 140,
    top: 90,
  });

  // busy or renaming prevents opening and reconciles an open menu to null.
  assert.equal(nextProjectMenuState(null, { ...baseTrigger, source: 'more', busy: true }), null);
  assert.equal(nextProjectMenuState(null, { ...baseTrigger, source: 'context', renaming: true }), null);
  assert.equal(reconcileProjectMenuState(null, { busy: false, renaming: false }), null);
  assert.deepEqual(reconcileProjectMenuState(openedContext, { busy: false, renaming: false }), openedContext);
  assert.equal(reconcileProjectMenuState(openedContext, { busy: true, renaming: false }), null);
  assert.equal(reconcileProjectMenuState(openedMore, { busy: false, renaming: true }), null);

  // buildProjectMenuItems reflects disabled: busy on all actionable items.
  const plainRow = projectRowView(projectView('p2', 'Beta'), 'p1');
  const busyItems = buildProjectMenuItems(
    plainRow,
    {
      onOpenProject: () => {},
      onTogglePin: () => {},
      onStartRename: () => {},
      onArchive: () => {},
    },
    { disabled: true },
  );
  assert.deepEqual(
    busyItems.map((item) => (item.kind === 'separator' ? '---' : item.disabled)),
    [true, true, true, '---', true],
  );
  const idleItems = buildProjectMenuItems(plainRow, {
    onTogglePin: () => {},
    onStartRename: () => {},
    onArchive: () => {},
  });
  assert.deepEqual(
    idleItems.map((item) => (item.kind === 'separator' ? '---' : item.disabled)),
    [false, false, '---', false],
  );
});

test('票 180: production UI never refers to project archiving as 从列表里移除', () => {
  const srcRoot = fileURLToPath(new URL('./', import.meta.url));
  const hits: string[] = [];
  const walk = (dir: string) => {
    for (const entry of readdirSync(dir)) {
      const full = join(dir, entry);
      if (statSync(full).isDirectory()) {
        walk(full);
      } else if ((entry.endsWith('.ts') || entry.endsWith('.tsx')) && !entry.endsWith('.test.ts')) {
        const text = readFileSync(full, 'utf8');
        if (text.includes('从列表里移除')) hits.push(full);
      }
    }
  };
  walk(srcRoot);
  assert.deepEqual(hits, [], `found obsolete archive wording in production UI: ${hits.join(', ')}`);
});
