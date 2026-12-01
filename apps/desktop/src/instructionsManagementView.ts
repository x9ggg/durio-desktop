// 项目页「说明文件与规则」管理分节视图模型（票 155、票 156，纯函数）。
// 与宿主统一说明文件与规则解析入口保持一致，展示全局指令摘要与直达入口、Workspace 总开关、
// 根说明文件加载顺序／覆盖关系／单文件启停／截断与预览估算、按需说明文件清单，以及顶层 `.durio/rules/*.md` 规则文件子区。
import type {
  FileWatchEvent,
  OnDemandInstructionFile,
  RootInstructionEffectiveState,
  RootInstructionFileView,
  RuleFileEffectiveState,
  RuleFileView,
  WorkspaceInstructionsView,
} from '@durio/protocol';
import { estimateTokensFromBytes, formatBytesAndKnownTokens } from './globalInstructionsView.ts';
import type { ViewTone } from './projectIdentificationView.ts';

function normalizeSlashPath(path: string): string {
  const unified = path.replace(/\\/g, '/');
  return unified.length > 1 ? unified.replace(/\/+$/, '') : unified;
}

function isInstructionFilePath(path: string, workspaceRoot?: string): boolean {
  const normalized = normalizeSlashPath(path);
  let rel: string;
  if (workspaceRoot) {
    const root = normalizeSlashPath(workspaceRoot);
    if (normalized === root) return false;
    if (normalized.startsWith(`${root}/`)) {
      rel = normalized.slice(root.length + 1);
    } else if (normalized.startsWith('/')) {
      // 绝对路径不属于目标 Workspace，绝不触发刷新。
      return false;
    } else {
      rel = normalized;
    }
  } else {
    rel = normalized;
  }

  const segments = rel.split('/').filter(Boolean);
  const name = segments.at(-1);
  if (!name) return false;
  if (name === 'AGENTS.md' || name === 'CLAUDE.md' || name.toLowerCase() === 'readme.md') {
    return true;
  }
  // 票 156：仅监听目标 Workspace 顶层 `.durio`、`.durio/rules` 及顶层 `.durio/rules/<非空>.md`（不递归子目录）。
  if (!workspaceRoot && normalized.startsWith('/')) return false;
  if (segments.length === 1 && segments[0] === '.durio') return true;
  if (segments.length === 2 && segments[0] === '.durio' && segments[1] === 'rules') return true;
  return (
    segments.length === 3 &&
    segments[0] === '.durio' &&
    segments[1] === 'rules' &&
    segments[2]!.length > 3 &&
    segments[2]!.toLowerCase().endsWith('.md')
  );
}

/** 仅当文件监听事件属于目标 Workspace 且涉及根／子目录说明文件、README、顶层规则文件或 resync 时才触发重新扫描。 */
export function isInstructionWatchEvent(event: FileWatchEvent, workspaceId: string, workspaceRoot?: string): boolean {
  if (event.workspaceId !== workspaceId) return false;
  if (event.kind === 'resync') return true;
  return event.paths.some((path) => isInstructionFilePath(path, workspaceRoot));
}

export type RootInstructionRow = {
  relPath: string;
  loadOrderLabel: string;
  present: boolean;
  enabled: boolean;
  canToggle: boolean;
  effectiveState: RootInstructionEffectiveState;
  stateLabel: string;
  tone: ViewTone;
  reason: string;
  sizeSummary?: string;
  truncatedBadge?: string;
};

export type OnDemandInstructionRow = {
  relPath: string;
  note: string;
  sizeText?: string;
};

export type RuleFileRow = {
  relPath: string;
  patterns: string[];
  enabled: boolean;
  toggleable: boolean;
  canToggle: boolean;
  effectiveState: RuleFileEffectiveState;
  stateLabel: string;
  tone: ViewTone;
  reason: string;
  sizeSummary?: string;
  truncatedBadge?: string;
};

export type WorkspaceInstructionsProjection = {
  workspaceId: string;
  workspaceLabel: string;
  workspaceRoot: string;
  available: boolean;
  masterEnabled: boolean;
  masterStatusText: string;
  masterDetailText: string;
  globalInstructions: {
    badge: string;
    tone: ViewTone;
    statusNote: string;
    estimateText?: string;
    secretWarning?: string;
  };
  rootFiles: RootInstructionRow[];
  onDemandFiles: OnDemandInstructionRow[];
  onDemandTruncated: boolean;
  scanWarnings: string[];
  rulesSlot: {
    title: string;
    description: string;
    budgetSummary: string;
    files: RuleFileRow[];
    truncated: boolean;
    candidateLimit: number;
  };
};

const STATE_BADGE: Record<RootInstructionEffectiveState, { label: string; tone: ViewTone }> = {
  willLoad: { label: '将注入', tone: 'ok' },
  notLoaded: { label: '未加载', tone: 'active' },
  absent: { label: '未发现', tone: 'muted' },
  missing: { label: '读取缺口', tone: 'err' },
};

const RULE_STATE_BADGE: Record<RuleFileEffectiveState, { label: string; tone: ViewTone }> = {
  active: { label: '按需生效', tone: 'ok' },
  disabled: { label: '已停用', tone: 'active' },
  invalid: { label: '无效规则', tone: 'err' },
  missing: { label: '安全／读取拦截', tone: 'err' },
};

function projectRuleFile(file: RuleFileView, masterEnabled: boolean, ruleBudgetLimit: number): RuleFileRow {
  const badge = RULE_STATE_BADGE[file.effectiveState];
  let sizeSummary: string | undefined;
  if (file.effectiveState === 'active' && file.injectedBytes !== null) {
    const tokens = file.estimatedTokens ?? estimateTokensFromBytes(file.injectedBytes);
    const base = formatBytesAndKnownTokens(file.injectedBytes, tokens, 'preview');
    sizeSummary =
      file.truncated && file.bytes !== null
        ? `原正文 ${file.bytes.toLocaleString('en-US')} 字节 → 命中时预计注入 ${base}`
        : `命中时预计注入 ${base}`;
  } else if (file.bytes !== null) {
    sizeSummary = `文件大小 ${file.bytes.toLocaleString('en-US')} 字节（当前不注入）`;
  }

  return {
    relPath: file.relPath,
    patterns: Array.from(new Set(file.patterns)),
    enabled: file.enabled,
    toggleable: file.toggleable,
    canToggle: masterEnabled && file.toggleable,
    effectiveState: file.effectiveState,
    stateLabel: badge.label,
    tone: badge.tone,
    reason: file.reason,
    sizeSummary,
    truncatedBadge: file.truncated
      ? `超出 ${(ruleBudgetLimit / 1024).toFixed(0)} KiB 规则预算上限，将截断注入`
      : undefined,
  };
}

function projectRootFile(file: RootInstructionFileView, masterEnabled: boolean, byteLimit: number): RootInstructionRow {
  const badge = STATE_BADGE[file.effectiveState];
  let sizeSummary: string | undefined;
  if (file.effectiveState === 'willLoad' && file.injectedBytes !== null) {
    const tokens = file.estimatedTokens ?? estimateTokensFromBytes(file.injectedBytes);
    const base = formatBytesAndKnownTokens(file.injectedBytes, tokens, 'preview');
    sizeSummary =
      file.truncated && file.bytes !== null
        ? `原文件 ${file.bytes.toLocaleString('en-US')} 字节 → 预计注入 ${base}`
        : `预计注入 ${base}`;
  } else if (file.bytes !== null) {
    sizeSummary = `文件大小 ${file.bytes.toLocaleString('en-US')} 字节（当前不注入）`;
  }

  return {
    relPath: file.relPath,
    loadOrderLabel: `优先级 #${file.loadOrder}`,
    present: file.present,
    enabled: file.enabled,
    canToggle: masterEnabled && file.present,
    effectiveState: file.effectiveState,
    stateLabel: badge.label,
    tone: badge.tone,
    reason: file.reason,
    sizeSummary,
    truncatedBadge: file.truncated ? `超出 ${(byteLimit / 1024).toFixed(0)} KiB 上限，将截断注入` : undefined,
  };
}

function projectOnDemandFile(file: OnDemandInstructionFile): OnDemandInstructionRow {
  return {
    relPath: file.relPath,
    note: file.note,
    sizeText: file.bytes !== null ? `${file.bytes.toLocaleString('en-US')} 字节` : undefined,
  };
}

export function projectWorkspaceInstructions(view: WorkspaceInstructionsView): WorkspaceInstructionsProjection {
  const available = view.directory.state === 'available';
  const g = view.globalInstructions;
  let globalBadge: string;
  let globalTone: ViewTone;
  if (g.containsKnownSecret) {
    globalBadge = '命中秘密（已拦截）';
    globalTone = 'err';
  } else if (!g.enabled) {
    globalBadge = '已停用';
    globalTone = 'muted';
  } else if (!g.hasContent) {
    globalBadge = '未填写';
    globalTone = 'muted';
  } else {
    globalBadge = '将优先注入';
    globalTone = 'ok';
  }

  const estimateText =
    g.enabled && g.hasContent && !g.containsKnownSecret
      ? `预计注入 ${formatBytesAndKnownTokens(g.bytes, g.estimatedTokens, 'preview')}`
      : undefined;

  return {
    workspaceId: view.workspaceId,
    workspaceLabel: view.workspaceLabel,
    workspaceRoot: view.workspaceRoot,
    available,
    masterEnabled: view.masterEnabled,
    masterStatusText: view.masterEnabled
      ? '工作目录说明文件总开关：已开启'
      : '工作目录说明文件总开关：已关闭（下一 Run 跳过本项目根说明文件与规则文件）',
    masterDetailText: view.masterEnabled
      ? '按存在优先顺序加载 AGENTS.md，仅在不存在 AGENTS.md 时检查 CLAUDE.md；停用 AGENTS.md 时绝不静默回退到 CLAUDE.md，且 Verification Plan 同步不读取已停用文件。'
      : '总开关关闭时跳过本工作目录全部根说明文件与 .durio/rules/*.md 规则文件；应用顶层全局指令仍照常生效。',
    globalInstructions: {
      badge: globalBadge,
      tone: globalTone,
      statusNote: g.statusNote,
      estimateText,
      secretWarning: g.secretWarning ?? undefined,
    },
    rootFiles: view.rootFiles.map((file) => projectRootFile(file, view.masterEnabled, view.byteLimit)),
    onDemandFiles: view.onDemandFiles.map(projectOnDemandFile),
    onDemandTruncated: view.onDemandTruncated,
    scanWarnings: view.scanWarnings,
    rulesSlot: {
      title: '规则文件（.durio/rules/*.md）',
      description: view.masterEnabled
        ? '仅扫描工作目录顶层 .durio/rules/*.md（不递归子目录）；Run 启动时建立内存快照，命中目标工作目录路径时按需单次注入。'
        : '工作目录说明文件总开关已关闭，下一 Run 跳过全部规则文件（单文件开关设置保留）。',
      budgetSummary: `单 Run 独立规则总预算 ${(view.ruleBudgetLimit / 1024).toFixed(0)} KiB · 顶层候选上限 ${view.ruleCandidateLimit} 份`,
      files: view.ruleFiles.map((file) => projectRuleFile(file, view.masterEnabled, view.ruleBudgetLimit)),
      truncated: view.rulesTruncated,
      candidateLimit: view.ruleCandidateLimit,
    },
  };
}
