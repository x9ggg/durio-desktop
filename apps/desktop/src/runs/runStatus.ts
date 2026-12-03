// 单一活跃／阻塞 Run 状态判定源（CODING_STANDARDS「一个结论只有一个来源」）：
// 左侧会话树（sessionTree.ts）与底部悬浮控制条（chatStreamModel.ts）共用同一优先级序列，
// 杜绝「已暂停 + 停止请求」等组合态在侧栏与悬浮条上给出互相矛盾的主状态。
import type { RunSummary } from '@durio/protocol';
import type { StatusDotState } from '../ui/index.ts';

export type LiveRunStatusKind = 'pendingApproval' | 'unsettledStop' | 'stoppingLive' | 'paused' | 'pausing' | 'running';

export type LiveRunFlags = {
  hasPendingApproval: boolean;
  hasUnsettledStop: boolean;
  isStoppingLive: boolean;
  pauseState: 'paused' | 'pausing' | null;
  hasLiveRun: boolean;
};

export type LiveRunStatusDescriptor = {
  kind: LiveRunStatusKind;
  dotState: StatusDotState;
  label: string;
};

/** Run 仍处于活跃执行阶段（已受理或运行中）。 */
export function isLiveRun(run: Pick<RunSummary, 'status'>): boolean {
  return run.status.state === 'accepted' || run.status.state === 'running';
}

export function findPauseState(runs: readonly RunSummary[]): 'paused' | 'pausing' | null {
  if (runs.some((run) => run.pause?.state === 'paused')) return 'paused';
  if (runs.some((run) => run.pause?.state === 'pausing')) return 'pausing';
  return null;
}

export function collectLiveRunFlags(runs: readonly RunSummary[], hasPendingApproval: boolean): LiveRunFlags {
  return {
    hasPendingApproval,
    hasUnsettledStop: runs.some((run) => run.unsettledProcesses > 0),
    isStoppingLive: runs.some((run) => run.stopRequest !== null && isLiveRun(run)),
    pauseState: findPauseState(runs),
    hasLiveRun: runs.some(isLiveRun),
  };
}

/**
 * 统一活跃／阻塞 Run 主状态优先级：
 * `pendingApproval` > `unsettledStop` > `stoppingLive` > `paused` > `pausing` > `running`。
 * 均不命中时返回 `null`（交由调用方按终态处理或隐藏悬浮条）。
 */
export function classifyLiveRunFlags(flags: LiveRunFlags): LiveRunStatusDescriptor | null {
  if (flags.hasPendingApproval) return { kind: 'pendingApproval', dotState: 'waiting', label: '待审批' };
  if (flags.hasUnsettledStop) return { kind: 'unsettledStop', dotState: 'failed', label: '停止未决' };
  if (flags.isStoppingLive) return { kind: 'stoppingLive', dotState: 'running', label: '正在停止' };
  if (flags.pauseState === 'paused') return { kind: 'paused', dotState: 'idle', label: '已暂停' };
  if (flags.pauseState === 'pausing') return { kind: 'pausing', dotState: 'running', label: '正在暂停' };
  if (flags.hasLiveRun) return { kind: 'running', dotState: 'running', label: '运行中' };
  return null;
}

export function classifyLiveRun(run: RunSummary, hasPendingApproval: boolean): LiveRunStatusDescriptor | null {
  return classifyLiveRunFlags(collectLiveRunFlags([run], hasPendingApproval));
}
