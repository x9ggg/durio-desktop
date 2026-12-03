// 跨项目历史搜索命中 → 目标 Run／会话定位与 ToolCall 跳转路由决策（票 165，纯 TS，无 DOM 依赖）。
import type { HistorySearchHit, RunDetail, RunSummary } from '@durio/protocol';
import type { ShellRoute } from '../shell/shellState.ts';
import { compareRunsLatestFirst } from './sessionTree.ts';

export type HistoryJumpDeps = {
  getCurrentProjectId: () => string | undefined;
  unarchiveProject: (projectId: string) => Promise<boolean>;
  switchProject: (projectId: string) => Promise<boolean>;
  selectWorkspace: (workspaceId: string) => Promise<unknown>;
  readRunDetail: (runId: string) => Promise<RunDetail | null>;
  readTaskRuns: (taskId: string) => Promise<RunSummary[]>;
};

export type HistoryJumpResolution = {
  applied: boolean;
  projectId: string;
  taskId: string | null;
  targetRun: RunSummary | null;
};

export type HistoryJumpController = {
  open: (hit: HistorySearchHit) => Promise<HistoryJumpResolution>;
  cancel: () => void;
};

async function ensureProjectActive(
  hit: HistorySearchHit,
  deps: HistoryJumpDeps,
  isCurrent: () => boolean,
): Promise<boolean> {
  if (hit.projectArchived) {
    const unarchived = await deps.unarchiveProject(hit.projectId);
    if (!unarchived || !isCurrent()) return false;
    const switched = await deps.switchProject(hit.projectId);
    return switched && isCurrent();
  }
  if (hit.projectId !== deps.getCurrentProjectId()) {
    const switched = await deps.switchProject(hit.projectId);
    return switched && isCurrent();
  }
  return true;
}

async function ensureWorkspaceActive(
  hit: HistorySearchHit,
  deps: HistoryJumpDeps,
  isCurrent: () => boolean,
): Promise<boolean> {
  if (!hit.workspaceId || hit.workspaceRemoved) return true;
  await deps.selectWorkspace(hit.workspaceId);
  return isCurrent();
}

async function resolveTargetRun(hit: HistorySearchHit, deps: HistoryJumpDeps): Promise<RunSummary | null> {
  if (hit.runId) {
    const detail = await deps.readRunDetail(hit.runId);
    const run = detail?.run ?? null;
    return run && run.projectId === hit.projectId ? run : null;
  }
  if (!hit.taskId) return null;
  const runs = await deps.readTaskRuns(hit.taskId);
  const matching = runs.filter((run) => run.projectId === hit.projectId).sort(compareRunsLatestFirst);
  return matching[0] ?? null;
}

/**
 * 历史搜索命中跳转控制器：
 * - 完整处理已归档项目解档、跨项目切换、未软移除工作目录切换；
 * - 优先按 `hit.runId` 直查 `run_detail`（覆盖不在首页分页与已软移除 Workspace），无 `runId` 时按 `task_runs` 取该任务最新 Run；
 * - 每次 `open` 递增序列号并复核当前激活项目，迟到的跨项目回包一律丢弃。
 */
export function createHistoryHitResolver(
  deps: HistoryJumpDeps,
  onApply: (resolution: HistoryJumpResolution) => void,
): HistoryJumpController {
  let seq = 0;

  const open = async (hit: HistorySearchHit): Promise<HistoryJumpResolution> => {
    const mySeq = ++seq;
    const isCurrent = () => mySeq === seq;
    const projectOk = await ensureProjectActive(hit, deps, isCurrent);
    if (!projectOk || !(await ensureWorkspaceActive(hit, deps, isCurrent))) {
      return { applied: false, projectId: hit.projectId, taskId: null, targetRun: null };
    }
    const targetRun = await resolveTargetRun(hit, deps);
    if (!isCurrent() || deps.getCurrentProjectId() !== hit.projectId) {
      return { applied: false, projectId: hit.projectId, taskId: null, targetRun: null };
    }
    const resolution: HistoryJumpResolution = {
      applied: true,
      projectId: hit.projectId,
      taskId: targetRun?.taskId ?? hit.taskId,
      targetRun,
    };
    onApply(resolution);
    return resolution;
  };

  return {
    open,
    cancel: () => {
      seq += 1;
    },
  };
}

/** `durio:focus-tool-call` 触发时路由目标：已在追踪页则留在该页聚焦 ToolCall，否则切回工作台对话流。 */
export function resolveToolCallJumpRoute(currentRoute: ShellRoute): 'workbench' | 'trace' {
  return currentRoute === 'trace' ? 'trace' : 'workbench';
}

export type ActiveProjectTracker = {
  syncProp: (projectId: string | undefined) => void;
  markSwitched: (projectId: string) => void;
  current: () => string | undefined;
};

/**
 * 跨项目历史跳转期间跟踪当前激活项目：
 * 仅在外部 `projectId` prop 自身发生变化时覆写当前值，避免 `switchProject(B)` 刚完成但 React 尚未渲染出 `B`
 * 时的中间重渲染把 `active` 回写为旧项目 `A` 而误丢弃跨项目跳转。
 */
export function createActiveProjectTracker(initialProjectId: string | undefined): ActiveProjectTracker {
  let lastProp = initialProjectId;
  let active = initialProjectId;
  return {
    syncProp: (projectId) => {
      if (projectId === lastProp) return;
      lastProp = projectId;
      active = projectId;
    },
    markSwitched: (projectId) => {
      active = projectId;
    },
    current: () => active,
  };
}

export type SelectedTaskOverride = {
  readonly projectId?: string;
  readonly taskId: string | null;
};

/** 同步宿主 `selectedTaskId`：切项目后若宿主暂无选中 Run（如历史命中了已被彻底清除 Run 的任务），保留同项目的显式任务选择。 */
export function reconcileSelectedTask(
  current: SelectedTaskOverride,
  projectId: string | undefined,
  hostTaskId: string | null,
): SelectedTaskOverride {
  if (hostTaskId !== null) {
    return current.projectId === projectId && current.taskId === hostTaskId
      ? current
      : { projectId, taskId: hostTaskId };
  }
  if (current.projectId === projectId) return current;
  return { projectId, taskId: null };
}
