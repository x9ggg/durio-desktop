import tauriConfig from '../../src-tauri/tauri.conf.json' with { type: 'json' };
import type { ShellRoute } from '../shell/index.ts';
import type { IconName } from '../ui/index.ts';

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
