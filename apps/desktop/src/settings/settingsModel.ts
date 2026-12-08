// 独立设置视图纯模型（票 167）：以 `SETTINGS_SECTIONS` 为单一真相组织 7 个真实分组、
// 分组导航键盘切换、`panel.*` 命令映射、外观主题状态描述与全局指令术语区分。
import type { Tone } from '../runView.ts';
import { SETTINGS_SECTIONS, type SettingsSectionId, type ShellFocusTarget } from '../shell/shellState.ts';
import { THEME_OPTIONS, type ThemeState } from '../theme/theme.ts';
import type { IconName } from '../ui/icons.ts';
import type { NoticeTone } from '../ui/Notice.tsx';
import type { SegmentedOption } from '../ui/Segmented.tsx';
import type { WorkbenchCommandId } from '../workbenchCommandView.ts';

export type ConcurrencyLimitValue = '1' | '2' | '3' | '4';

export const DEFAULT_MAX_CONCURRENT_RUNS = 2;

export const MAX_CONCURRENT_RUNS_OPTIONS: readonly SegmentedOption<ConcurrencyLimitValue>[] = [
  { value: '1', label: '1' },
  { value: '2', label: '2（默认）' },
  { value: '3', label: '3' },
  { value: '4', label: '4' },
];

export function clampConcurrencyLimitValue(limit: number): ConcurrencyLimitValue {
  if (limit <= 1) return '1';
  if (limit === 2) return '2';
  if (limit === 3) return '3';
  return '4';
}

export type SettingsGroupId = 'general' | 'agent' | 'system';

export type SettingsSectionMeta = {
  readonly id: SettingsSectionId;
  readonly label: string;
  readonly icon: IconName;
  readonly groupId: SettingsGroupId;
  readonly subtitle: string;
  readonly focusTarget: ShellFocusTarget;
};

export type SettingsNavGroup = {
  readonly id: SettingsGroupId;
  readonly label: string;
  readonly items: readonly SettingsSectionMeta[];
};

export type AppearanceSummary = {
  readonly preferenceLabel: string;
  readonly effectiveLabel: string;
  readonly summary: string;
};

export type InstructionScopeComparisonItem = {
  readonly term: string;
  readonly scope: string;
  readonly detail: string;
};

const SECTION_EXTRA: Record<SettingsSectionId, { readonly groupId: SettingsGroupId; readonly subtitle: string }> = {
  appearance: {
    groupId: 'general',
    subtitle: '三态主题切换（跟随系统 / 淡黄 · Custard / 夜 · Husk），同步窗口外观、编辑器与终端配色。',
  },
  model: {
    groupId: 'agent',
    subtitle: '管理模型服务协议、上游端点、登录钥匙串凭证引用、服务启停与参考价格换算表。',
  },
  instructions: {
    groupId: 'agent',
    subtitle: '维护跨所有项目生效的全局指令（独立 32 KiB 预算），与项目说明文件、规则文件及工作目录权限规则相互独立。',
  },
  toolchain: {
    groupId: 'agent',
    subtitle: '核对、发现并确认登记纳入受控执行边界的项目工具链与命令行工具。',
  },
  data: {
    groupId: 'system',
    subtitle: '创建与校验完整备份、从备份预览并恢复，以及执行核心库只读完整性核对。',
  },
  diagnostics: {
    groupId: 'system',
    subtitle: '查看 Gateway 连接状态、启动自检分步结果，并按需导出经脱敏的本机诊断包。',
  },
  shortcuts: {
    groupId: 'system',
    subtitle: '只读快捷键参考清单，直接对应工作台、编辑器与文件树的真实按键处理器。',
  },
};

const GROUP_LABELS: readonly { readonly id: SettingsGroupId; readonly label: string }[] = [
  { id: 'general', label: '通用与外观' },
  { id: 'agent', label: '模型与工作约定' },
  { id: 'system', label: '数据、诊断与参考' },
];

export const SETTINGS_SECTION_REGISTRY: readonly SettingsSectionMeta[] = SETTINGS_SECTIONS.map((section) => ({
  id: section.id,
  label: section.label,
  icon: section.icon,
  groupId: SECTION_EXTRA[section.id].groupId,
  subtitle: SECTION_EXTRA[section.id].subtitle,
  focusTarget: `settings.${section.id}`,
}));

const SECTION_BY_ID: Record<SettingsSectionId, SettingsSectionMeta> = Object.fromEntries(
  SETTINGS_SECTION_REGISTRY.map((meta) => [meta.id, meta]),
) as Record<SettingsSectionId, SettingsSectionMeta>;

export const SETTINGS_NAV_GROUPS: readonly SettingsNavGroup[] = GROUP_LABELS.map((group) => ({
  id: group.id,
  label: group.label,
  items: SETTINGS_SECTION_REGISTRY.filter((meta) => meta.groupId === group.id),
}));

export type SettingsPanelCommandId = Extract<
  WorkbenchCommandId,
  'panel.modelService' | 'panel.toolchain' | 'panel.dataManagement' | 'panel.globalInstructions'
>;

export const COMMAND_TO_SETTINGS_SECTION: Readonly<Record<SettingsPanelCommandId, SettingsSectionId>> = {
  'panel.modelService': 'model',
  'panel.toolchain': 'toolchain',
  'panel.dataManagement': 'data',
  'panel.globalInstructions': 'instructions',
};

export const INSTRUCTIONS_SCOPE_DISTINCTION: readonly InstructionScopeComparisonItem[] = [
  {
    term: '全局指令',
    scope: '应用级 · 跨全部项目',
    detail: '在所有项目的 Run 中先于项目说明文件注入；独立 32 KiB 预算，随完整备份保留，不受项目清除影响。',
  },
  {
    term: '项目说明文件',
    scope: '工作目录级 · 项目页管理',
    detail: '工作目录内的 AGENTS.md / CLAUDE.md 等文件，在「项目页 → 说明文件与规则」按目录与单文件控制，不授予权限。',
  },
  {
    term: '规则文件',
    scope: '工作目录级 · 按路径匹配',
    detail: '位于工作目录顶层 .durio/rules/*.md，带路径匹配条件，仅在读写相关文件时按需进入上下文。',
  },
  {
    term: '工作目录权限规则',
    scope: '工作目录级 · 执行授权',
    detail: '用户显式保存的越界操作复用授权，供宿主执行边界重新校验，与任何指令文本完全分离。',
  },
];

export function getSettingsSectionMeta(id: SettingsSectionId): SettingsSectionMeta {
  return SECTION_BY_ID[id];
}

export function resolveSettingsSectionForCommand(commandId: WorkbenchCommandId): SettingsSectionId | undefined {
  return (COMMAND_TO_SETTINGS_SECTION as Partial<Record<WorkbenchCommandId, SettingsSectionId>>)[commandId];
}

export function resolveSettingsFocusTarget(section: SettingsSectionId): ShellFocusTarget {
  return SECTION_BY_ID[section].focusTarget;
}

const ORDERED_IDS: readonly SettingsSectionId[] = SETTINGS_SECTION_REGISTRY.map((meta) => meta.id);

const NAV_KEY_RESOLVERS: Readonly<Record<string, (index: number, len: number) => number>> = {
  Home: () => 0,
  End: (_index, len) => len - 1,
  ArrowDown: (index, len) => (index + 1) % len,
  ArrowUp: (index, len) => (index - 1 + len) % len,
};

const PREFERENCE_LABELS: Readonly<Record<ThemeState['preference'], string>> = Object.fromEntries(
  THEME_OPTIONS.map((opt) => [opt.value, opt.label]),
) as Record<ThemeState['preference'], string>;

export function nextSettingsSection(current: SettingsSectionId, key: string): SettingsSectionId | null {
  const index = ORDERED_IDS.indexOf(current);
  const resolve = NAV_KEY_RESOLVERS[key];
  if (index < 0 || !resolve) return null;
  return ORDERED_IDS[resolve(index, ORDERED_IDS.length)]!;
}

export function describeAppearanceTheme(state: ThemeState): AppearanceSummary {
  const preferenceLabel = PREFERENCE_LABELS[state.preference];
  const effectiveLabel = state.effective === 'dark' ? '夜 · Husk（深色）' : '淡黄 · Custard（浅色）';
  const modeNote =
    state.preference === 'system' ? `当前跟随系统外观，实时生效为${effectiveLabel}` : `当前已固定为${effectiveLabel}`;
  return {
    preferenceLabel,
    effectiveLabel,
    summary: `${modeNote}；界面、macOS 原生窗口、Monaco 编辑器与内置终端同步切换。`,
  };
}

const TONE_TO_NOTICE_MAP: Readonly<Record<Tone | 'muted', NoticeTone>> = {
  ok: 'ok',
  err: 'err',
  active: 'warn',
  muted: 'info',
};

/** 将领域语义 tone 单源映射为 ui/Notice 语义色，禁止从样式类名字符串反解。 */
export function toneToNoticeTone(tone: Tone | 'muted'): NoticeTone {
  return TONE_TO_NOTICE_MAP[tone];
}
