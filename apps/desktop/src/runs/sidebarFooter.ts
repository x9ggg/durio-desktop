import tauriConfig from '../../src-tauri/tauri.conf.json' with { type: 'json' };
import type { ShellRoute } from '../shell/index.ts';
import type { IconName, StatusDotState } from '../ui/index.ts';
import type { SessionStatusBadge, SessionSummary } from './sessionTree.ts';

export type SidebarFooterRoute = Extract<ShellRoute, 'settings' | 'trace' | 'history'>;

export type SidebarFooterEntry = {
  readonly route: SidebarFooterRoute;
  readonly label: string;
  readonly ariaLabel: string;
  readonly icon: IconName;
};

/** 票 164 / A2 零占位裁剪：侧栏最底部仅固定 3 个真实入口，绝不虚构记忆／技能／MCP／全局任务占位按钮。 */
export const SIDEBAR_FOOTER_ENTRIES: readonly SidebarFooterEntry[] = [
  { route: 'settings', label: '设置', ariaLabel: '设置', icon: 'settings' },
  { route: 'trace', label: '追踪', ariaLabel: '追踪', icon: 'activity' },
  { route: 'history', label: '历史搜索', ariaLabel: '历史搜索', icon: 'search' },
] as const;

export const DEFAULT_SIDEBAR_VERSION = `v${tauriConfig.version}`;

/** 仅基于当前项目已加载会话判定底栏「追踪」入口是否显示待处理空心橙环（零 N+1 请求）。 */
export function hasSidebarPendingAttention(sessions: readonly Pick<SessionSummary, 'status'>[]): boolean {
  return sessions.some((session) => session.status.hasPendingApproval || session.status.hasUnsettledStop);
}

/** 折叠态当前项目行指示器：待处理优先于运行中。 */
export function projectCollapsedIndicator(
  sessions: readonly Pick<SessionSummary, 'status'>[],
): { state: 'waiting' | 'running'; label: string } | null {
  if (hasSidebarPendingAttention(sessions)) {
    return { state: 'waiting', label: '有待处理事项' };
  }
  if (sessions.some((session) => session.status.kind === 'running' || session.status.kind === 'pausing')) {
    return { state: 'running', label: '运行中' };
  }
  return null;
}

const SESSION_DOT_STATE: Record<SessionStatusBadge['kind'], StatusDotState | null> = {
  pendingApproval: 'waiting',
  stopPending: 'waiting',
  running: 'running',
  pausing: 'running',
  failed: 'failed',
  aborted: 'failed',
  paused: 'idle',
  completed: null,
};

/** 单行会话左侧状态点映射：待审批/停止未决为 8px 空心橙环，已完成保持安静无点。 */
export function sessionRowDotState(status: Pick<SessionStatusBadge, 'kind'>): StatusDotState | null {
  return SESSION_DOT_STATE[status.kind];
}

/** 合成单行会话的 `title` 与 `aria-label`，保留状态、次状态、起始轮提示、刚受理、工作目录移除与轮次数。 */
export function formatSessionRowMeta(
  session: Pick<
    SessionSummary,
    'title' | 'loadedRunCount' | 'status' | 'hasStartTurn' | 'titleHint' | 'pendingListSync' | 'hasRemovedWorkspace'
  >,
): { tooltip: string; ariaLabel: string } {
  const parts: string[] = [session.status.label, ...session.status.secondaryLabels];
  if (!session.hasStartTurn) parts.push(session.titleHint || '未读至起始轮');
  if (session.pendingListSync) parts.push('刚受理');
  if (session.hasRemovedWorkspace) parts.push('Workspace 已移除');
  parts.push(`${session.loadedRunCount} 条`);
  return {
    tooltip: `${session.title} — ${parts.join(' · ')}`,
    ariaLabel: `${session.title}，${parts.join('，')}`,
  };
}
