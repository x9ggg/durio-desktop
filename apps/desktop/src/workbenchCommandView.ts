// QuickOpen `>` 工作台命令注册表、可用性谓词、中英文模糊匹配、键盘导航与焦点回退状态机（票 160；规格 154 Track D3）。
// 零占位、穷尽映射：全部 23 条命令由 `WORKBENCH_COMMAND_IDS` 静态穷尽约束，任何调用方必须提供完整真实回调映射。
import type { LineEnding, ProjectView } from '@durio/protocol';
import { readOnlyText, type EditorState } from './editorView.ts';
import { filesPanelView, workspaceTarget, type TreeState } from './fileTreeView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import { primaryWorkspace, splitProjects } from './projectView.ts';
import { fuzzyScore } from './searchView.ts';

export const WORKBENCH_COMMAND_IDS = [
  // 视图与面板 (12)
  'view.workbench',
  'view.project',
  'view.history',
  'panel.focusFileTree',
  'panel.focusSearch',
  'panel.focusReplace',
  'panel.modelService',
  'panel.toolchain',
  'panel.dataManagement',
  'panel.globalInstructions',
  'quickOpen.files',
  'quickOpen.projects',
  // 项目与工作目录 (4)
  'project.openFolder',
  'project.cloneRepository',
  'project.addWorkspace',
  'project.viewArchived',
  // 编辑器与当前工作目录 Git (7)
  'editor.save',
  'editor.closeTab',
  'editor.toggleEol',
  'git.refresh',
  'git.init',
  'git.focusCommitBox',
  'git.openBranchPicker',
] as const;

export type WorkbenchCommandId = (typeof WORKBENCH_COMMAND_IDS)[number];

export type WorkbenchCommandCategory = '视图与面板' | '项目与工作目录' | '编辑器与 Git';

export type WorkbenchCommandHandlers = Record<WorkbenchCommandId, () => void>;

export type WorkbenchCommandGitState = 'none' | 'loading' | 'ready' | 'notRepository' | 'failed';

export type ActiveEditorCommandContext = {
  key: string;
  editable: boolean;
  saving: boolean;
  eol?: LineEnding;
  uneditableReason?: string;
};

export type WorkbenchCommandContext = {
  viewMode: 'workbench' | 'project' | 'history';
  hasCurrentProject: boolean;
  projectArchived: boolean;
  openingFolder: boolean;
  filesPanelEnabled: boolean;
  archivedProjectCount: number;
  topPanels: {
    modelService: boolean;
    toolchain: boolean;
    dataManagement: boolean;
    globalInstructions: boolean;
  };
  activeEditor?: ActiveEditorCommandContext;
  hasActiveWorkspace: boolean;
  gitState: WorkbenchCommandGitState;
  gitWorking: boolean;
};

export type WorkbenchCommandAvailability = { enabled: true } | { enabled: false; reason: string };

type CommandSpec = {
  id: WorkbenchCommandId;
  title: string;
  category: WorkbenchCommandCategory;
  keywords: readonly string[];
  shortcut?: string;
  afterExecute: 'close' | 'keepOpen';
  detail?: (ctx: WorkbenchCommandContext) => string | undefined;
  availability: (ctx: WorkbenchCommandContext) => WorkbenchCommandAvailability;
};

export type WorkbenchCommandItem = {
  id: WorkbenchCommandId;
  title: string;
  category: WorkbenchCommandCategory;
  keywords: readonly string[];
  shortcut?: string;
  detail?: string;
  afterExecute: 'close' | 'keepOpen';
  enabled: boolean;
  disabledReason?: string;
};

const ALWAYS_AVAILABLE: WorkbenchCommandAvailability = { enabled: true };
const disable = (reason: string): WorkbenchCommandAvailability => ({ enabled: false, reason });

function requireFilesPanel(ctx: WorkbenchCommandContext): WorkbenchCommandAvailability {
  if (!ctx.hasCurrentProject) return disable('当前没有活动项目');
  if (!ctx.filesPanelEnabled) return disable('当前工作目录不可用');
  return ALWAYS_AVAILABLE;
}

function requireActiveWorkspace(ctx: WorkbenchCommandContext): WorkbenchCommandAvailability {
  if (!ctx.hasCurrentProject) return disable('当前没有活动项目');
  if (!ctx.hasActiveWorkspace) return disable('当前工作目录不可用');
  return ALWAYS_AVAILABLE;
}

function requireGitRepository(ctx: WorkbenchCommandContext): WorkbenchCommandAvailability {
  const ws = requireActiveWorkspace(ctx);
  if (!ws.enabled) return ws;
  if (ctx.gitState === 'ready') return ALWAYS_AVAILABLE;
  if (ctx.gitState === 'loading') return disable('正在读取 Git 状态…');
  if (ctx.gitState === 'failed') return disable('当前工作目录 Git 状态读取失败');
  return disable('当前工作目录不是 Git 仓库');
}

function requireNonGitRepository(ctx: WorkbenchCommandContext): WorkbenchCommandAvailability {
  const ws = requireActiveWorkspace(ctx);
  if (!ws.enabled) return ws;
  if (ctx.gitState === 'ready') return disable('当前工作目录已是 Git 仓库');
  if (ctx.gitState === 'loading') return disable('正在读取 Git 状态…');
  if (ctx.gitState === 'failed') return disable('当前工作目录 Git 状态读取失败');
  if (ctx.gitWorking) return disable('Git 操作正在进行');
  if (ctx.gitState !== 'notRepository') return disable('当前工作目录状态未就绪');
  return ALWAYS_AVAILABLE;
}

function requireEditableFile(ctx: WorkbenchCommandContext): WorkbenchCommandAvailability {
  if (!ctx.activeEditor) return disable('当前没有打开的文件');
  if (!ctx.activeEditor.editable) return disable(ctx.activeEditor.uneditableReason ?? '当前文件不可编辑');
  return ALWAYS_AVAILABLE;
}

const COMMAND_SPECS: readonly CommandSpec[] = [
  // —— 视图与面板 ——
  {
    id: 'view.workbench',
    title: '切换到工作台',
    category: '视图与面板',
    keywords: ['workbench', 'main', 'editor', 'files', '工作台', '主视图', '切回工作台'],
    afterExecute: 'close',
    availability: () => ALWAYS_AVAILABLE,
  },
  {
    id: 'view.project',
    title: '切换到项目页',
    category: '视图与面板',
    keywords: [
      'project',
      'project page',
      'identification',
      'rules',
      'instructions',
      '项目页',
      '项目信息',
      '说明文件与规则',
    ],
    afterExecute: 'close',
    availability: (ctx) => (ctx.hasCurrentProject ? ALWAYS_AVAILABLE : disable('当前没有活动项目')),
  },
  {
    id: 'view.history',
    title: '切换到历史搜索',
    category: '视图与面板',
    keywords: ['history', 'search history', 'fts', 'sessions', 'runs', '历史搜索', '会话历史', '检索历史'],
    afterExecute: 'close',
    availability: () => ALWAYS_AVAILABLE,
  },
  {
    id: 'panel.focusFileTree',
    title: '聚焦文件树',
    category: '视图与面板',
    keywords: ['file tree', 'explorer', 'files', 'focus files', '文件树', '目录树', '聚焦文件树'],
    afterExecute: 'close',
    availability: requireFilesPanel,
  },
  {
    id: 'panel.focusSearch',
    title: '聚焦全局搜索',
    category: '视图与面板',
    keywords: ['search', 'global search', 'find in files', 'grep', '全局搜索', '搜索', '查找', '聚焦全局搜索'],
    afterExecute: 'close',
    availability: requireFilesPanel,
  },
  {
    id: 'panel.focusReplace',
    title: '聚焦全局替换',
    category: '视图与面板',
    keywords: [
      'replace',
      'global replace',
      'find and replace',
      'search and replace',
      '全局替换',
      '替换',
      '批量替换',
      '聚焦全局替换',
    ],
    afterExecute: 'close',
    availability: requireFilesPanel,
  },
  {
    id: 'panel.modelService',
    title: '打开或切换模型服务面板',
    category: '视图与面板',
    keywords: ['model', 'model service', 'provider', 'api key', 'endpoint', 'settings', '模型服务', '模型配置', '凭证'],
    afterExecute: 'close',
    availability: (ctx) => (ctx.topPanels.modelService ? ALWAYS_AVAILABLE : disable('当前上下文未挂载模型服务面板')),
  },
  {
    id: 'panel.toolchain',
    title: '打开或切换工具链面板',
    category: '视图与面板',
    keywords: ['toolchain', 'node', 'git', 'clt', 'tools', '工具链', '项目工具链', '环境检测'],
    afterExecute: 'close',
    availability: (ctx) => (ctx.topPanels.toolchain ? ALWAYS_AVAILABLE : disable('当前上下文未挂载工具链面板')),
  },
  {
    id: 'panel.dataManagement',
    title: '打开或切换数据管理面板',
    category: '视图与面板',
    keywords: [
      'data',
      'data management',
      'backup',
      'restore',
      'integrity',
      'storage',
      '数据管理',
      '完整备份',
      '完整性核对',
    ],
    afterExecute: 'close',
    availability: (ctx) => (ctx.topPanels.dataManagement ? ALWAYS_AVAILABLE : disable('当前上下文未挂载数据管理面板')),
  },
  {
    id: 'panel.globalInstructions',
    title: '打开或切换全局指令面板',
    category: '视图与面板',
    keywords: ['global instructions', 'instructions', 'prompt', '全局指令', '指令面板', '个人约定'],
    afterExecute: 'close',
    availability: (ctx) =>
      ctx.topPanels.globalInstructions ? ALWAYS_AVAILABLE : disable('当前上下文未挂载全局指令面板'),
  },
  {
    id: 'quickOpen.files',
    title: '切换到快速打开文件（⌘P）',
    category: '视图与面板',
    keywords: ['quick open', 'open file', 'go to file', 'file', 'cmd+p', '快速打开', '快速打开文件', '查找文件'],
    shortcut: '⌘P',
    afterExecute: 'keepOpen',
    availability: requireFilesPanel,
  },
  {
    id: 'quickOpen.projects',
    title: '切换到项目切换（#）',
    category: '视图与面板',
    keywords: ['switch project', 'projects', 'quick switch', '#', '项目切换', '切换项目', '活动项目'],
    shortcut: '#',
    afterExecute: 'keepOpen',
    availability: () => ALWAYS_AVAILABLE,
  },

  // —— 项目与工作目录 ——
  {
    id: 'project.openFolder',
    title: '打开文件夹…',
    category: '项目与工作目录',
    keywords: ['open folder', 'open workspace', 'folder', 'directory', '打开文件夹', '打开目录'],
    afterExecute: 'close',
    availability: (ctx) => (ctx.openingFolder ? disable('正在打开文件夹…') : ALWAYS_AVAILABLE),
  },
  {
    id: 'project.cloneRepository',
    title: '克隆仓库…',
    category: '项目与工作目录',
    keywords: ['clone', 'git clone', 'clone repository', 'repository', 'url', '克隆仓库', '克隆', '拉取仓库'],
    afterExecute: 'close',
    availability: () => ALWAYS_AVAILABLE,
  },
  {
    id: 'project.addWorkspace',
    title: '添加工作目录…',
    category: '项目与工作目录',
    keywords: [
      'add workspace',
      'add folder',
      'multi workspace',
      'workspace',
      '添加工作目录',
      '新增工作目录',
      '加入工作目录',
    ],
    afterExecute: 'close',
    availability: (ctx) => {
      if (!ctx.hasCurrentProject) return disable('当前没有活动项目');
      if (ctx.projectArchived) return disable('当前项目已归档，请先恢复');
      return ALWAYS_AVAILABLE;
    },
  },
  {
    id: 'project.viewArchived',
    title: '查看已归档项目与会话',
    category: '项目与工作目录',
    keywords: [
      'archived',
      'archive',
      'archived projects',
      'archived sessions',
      'restore project',
      '已归档',
      '归档项目',
      '查看已归档',
    ],
    afterExecute: 'close',
    detail: (ctx) => (ctx.archivedProjectCount > 0 ? `共 ${ctx.archivedProjectCount} 个已归档项目` : '暂无已归档项目'),
    availability: () => ALWAYS_AVAILABLE,
  },

  // —— 编辑器与当前工作目录 Git ——
  {
    id: 'editor.save',
    title: '保存当前文件',
    category: '编辑器与 Git',
    keywords: ['save', 'save file', 'write', 'cmd+s', '保存', '保存文件', '保存当前文件'],
    shortcut: '⌘S',
    afterExecute: 'close',
    availability: (ctx) => {
      const editable = requireEditableFile(ctx);
      if (!editable.enabled) return editable;
      if (ctx.activeEditor?.saving) return disable('正在保存当前文件…');
      return ALWAYS_AVAILABLE;
    },
  },
  {
    id: 'editor.closeTab',
    title: '关闭当前标签',
    category: '编辑器与 Git',
    keywords: ['close', 'close tab', 'close file', '关闭标签', '关闭当前标签', '关闭文件'],
    afterExecute: 'close',
    availability: (ctx) => (ctx.activeEditor ? ALWAYS_AVAILABLE : disable('当前没有打开的文件')),
  },
  {
    id: 'editor.toggleEol',
    title: '切换当前文件行尾（LF／CRLF）',
    category: '编辑器与 Git',
    keywords: ['eol', 'line ending', 'lf', 'crlf', 'newline', '行尾', '换行符', '切换行尾', '行尾序列'],
    afterExecute: 'close',
    detail: (ctx) => {
      if (!ctx.activeEditor?.editable) return undefined;
      return ctx.activeEditor.eol === 'crlf' ? '当前 CRLF → 切换为 LF' : '当前 LF → 切换为 CRLF';
    },
    availability: requireEditableFile,
  },
  {
    id: 'git.refresh',
    title: '刷新当前工作目录 Git 状态',
    category: '编辑器与 Git',
    keywords: ['git refresh', 'refresh git', 'git status', 'reload git', '刷新 Git', '刷新 Git 状态', 'Git 状态'],
    afterExecute: 'close',
    availability: requireActiveWorkspace,
  },
  {
    id: 'git.init',
    title: '初始化 Git',
    category: '编辑器与 Git',
    keywords: ['git init', 'init git', 'initialize git', 'create repository', '初始化 Git', '创建 Git 仓库'],
    afterExecute: 'close',
    availability: requireNonGitRepository,
  },
  {
    id: 'git.focusCommitBox',
    title: '聚焦提交框（CommitBox）',
    category: '编辑器与 Git',
    keywords: ['commit', 'commit box', 'git commit', 'commit message', '提交', '提交框', '聚焦提交框', 'CommitBox'],
    afterExecute: 'close',
    availability: requireGitRepository,
  },
  {
    id: 'git.openBranchPicker',
    title: '打开分支切换器（BranchPicker）',
    category: '编辑器与 Git',
    keywords: [
      'branch',
      'branches',
      'branch picker',
      'checkout',
      'switch branch',
      'create branch',
      '分支',
      '分支切换',
      '分支切换器',
      'BranchPicker',
    ],
    afterExecute: 'close',
    availability: requireGitRepository,
  },
];

/** 从工作台实时状态推导命令可用性上下文（与文件树、编辑器、Git 面板同源）。 */
export function buildWorkbenchCommandContext(input: {
  viewMode: 'workbench' | 'project' | 'history';
  currentProject: ProjectView | null | undefined;
  allProjects: ProjectView[];
  openingFolder: boolean;
  treeState: TreeState;
  editorState: EditorState;
  git: GitTreeView;
  gitWorking: boolean;
  topPanels: WorkbenchCommandContext['topPanels'];
}): WorkbenchCommandContext {
  const currentProject = input.currentProject ?? null;
  const primary = currentProject ? (primaryWorkspace(currentProject) ?? null) : null;
  const targetWorkspaceId = workspaceTarget(primary).id;
  const activeTab = input.editorState.tabs.find((tab) => tab.key === input.editorState.active);
  let activeEditor: ActiveEditorCommandContext | undefined;
  if (activeTab) {
    const textContent = activeTab.file.content.kind === 'text' ? activeTab.file.content : undefined;
    const readOnly = textContent?.readOnly ?? null;
    const editable = Boolean(textContent) && readOnly === null;
    const eol = activeTab.current?.eol ?? textContent?.eol;
    const uneditableReason = editable
      ? undefined
      : !textContent
        ? '当前文件不是可编辑文本'
        : `当前文件为只读（${readOnlyText(readOnly!)}）`;
    activeEditor = {
      key: activeTab.key,
      editable,
      saving: activeTab.saving,
      eol,
      uneditableReason,
    };
  }

  let gitState: WorkbenchCommandGitState = 'none';
  if (targetWorkspaceId) {
    if (input.git.workspaceId !== targetWorkspaceId || !input.git.status) {
      gitState = 'loading';
    } else {
      gitState = input.git.status.state;
    }
  }

  return {
    viewMode: input.viewMode,
    hasCurrentProject: currentProject !== null,
    projectArchived: currentProject?.project.archivedAt !== null && currentProject !== null,
    openingFolder: input.openingFolder,
    filesPanelEnabled: filesPanelView(input.treeState, 'tree').enabled,
    archivedProjectCount: splitProjects(input.allProjects).archived.length,
    topPanels: input.topPanels,
    activeEditor,
    hasActiveWorkspace: !!targetWorkspaceId,
    gitState,
    gitWorking: input.gitWorking,
  };
}

/** 按当前工作台上下文评估全部声明式命令，输出可用状态、原因与附注。 */
export function evaluateWorkbenchCommands(context: WorkbenchCommandContext): WorkbenchCommandItem[] {
  return COMMAND_SPECS.map((spec) => {
    const availability = spec.availability(context);
    const detail = spec.detail?.(context);
    return {
      id: spec.id,
      title: spec.title,
      category: spec.category,
      keywords: spec.keywords,
      ...(spec.shortcut ? { shortcut: spec.shortcut } : {}),
      ...(detail ? { detail } : {}),
      afterExecute: spec.afterExecute,
      enabled: availability.enabled,
      ...(availability.enabled ? {} : { disabledReason: availability.reason }),
    };
  });
}

function scoreField(query: string, field: string, fieldBoost: number): number | undefined {
  const lowerQuery = query.toLowerCase();
  const lowerField = field.toLowerCase();
  const fuzzy = fuzzyScore(lowerQuery, field);
  if (!fuzzy) return undefined;
  let bonus = fieldBoost;
  if (lowerField === lowerQuery) bonus += 200;
  else if (lowerField.startsWith(lowerQuery)) bonus += 120;
  else if (lowerField.includes(lowerQuery)) bonus += 60;
  return fuzzy.score + bonus;
}

function bestTokenScore(token: string, cmd: WorkbenchCommandItem): number | undefined {
  let best = scoreField(token, cmd.title, 100);
  const categoryHit = scoreField(token, cmd.category, 0);
  if (categoryHit !== undefined && (best === undefined || categoryHit > best)) best = categoryHit;
  for (const keyword of cmd.keywords) {
    const hit = scoreField(token, keyword, 40);
    if (hit !== undefined && (best === undefined || hit > best)) best = hit;
  }
  return best;
}

function scoreCommand(filter: string, cmd: WorkbenchCommandItem): number | undefined {
  const direct = bestTokenScore(filter, cmd);
  const tokens = filter.split(/\s+/).filter(Boolean);
  let multi: number | undefined;
  if (tokens.length > 1) {
    let total = 0;
    let allMatched = true;
    for (const token of tokens) {
      const tokenScore = bestTokenScore(token, cmd);
      if (tokenScore === undefined) {
        allMatched = false;
        break;
      }
      total += tokenScore;
    }
    if (allMatched) multi = total;
  }
  if (direct !== undefined && multi !== undefined) return Math.max(direct + 30, multi);
  if (direct !== undefined) return direct + 30;
  return multi;
}

/** 中英文标题／分类／关键词模糊匹配（支持多词组合查询）；同分时可用项优先，其次保持声明顺序。 */
export function matchWorkbenchCommands(
  commands: readonly WorkbenchCommandItem[],
  filter: string,
): WorkbenchCommandItem[] {
  const trimmed = filter.trim();
  if (!trimmed) return commands.slice();
  return commands
    .flatMap((item, index) => {
      const score = scoreCommand(trimmed, item);
      return score !== undefined ? [{ item, score, index }] : [];
    })
    .sort((a, b) => b.score - a.score || (a.item.enabled ? 0 : 1) - (b.item.enabled ? 0 : 1) || a.index - b.index)
    .map(({ item }) => item);
}

export type ExecuteCommandResult =
  | { executed: false; reason: 'none' | 'disabled'; disabledReason?: string }
  | { executed: true; id: WorkbenchCommandId; afterExecute: 'close' | 'keepOpen' };

/** 执行守卫：不可用命令绝不触发任何回调；可用命令直接调度对应真实工作台处理函数。 */
export function executeWorkbenchCommand(
  command: WorkbenchCommandItem | undefined,
  handlers: WorkbenchCommandHandlers,
): ExecuteCommandResult {
  if (!command) return { executed: false, reason: 'none' };
  if (!command.enabled) {
    return {
      executed: false,
      reason: 'disabled',
      ...(command.disabledReason ? { disabledReason: command.disabledReason } : {}),
    };
  }
  handlers[command.id]();
  return { executed: true, id: command.id, afterExecute: command.afterExecute };
}

// —— QuickOpen 列表键盘导航与提交判定（跳过不可用项，避免卡死或误触） ——

export function defaultQuickOpenIndex(items: readonly { enabled: boolean }[]): number {
  return items.findIndex((item) => item.enabled);
}

export function moveQuickOpenIndex(
  items: readonly { enabled: boolean }[],
  currentIndex: number,
  delta: 1 | -1,
): number {
  const n = items.length;
  if (n === 0) return -1;
  const hasEnabled = items.some((item) => item.enabled);
  if (!hasEnabled) return -1;
  if (currentIndex < 0 || currentIndex >= n || !items[currentIndex]!.enabled) {
    if (delta === 1) return items.findIndex((item) => item.enabled);
    for (let i = n - 1; i >= 0; i -= 1) {
      if (items[i]!.enabled) return i;
    }
    return -1;
  }
  for (let step = 1; step <= n; step += 1) {
    const next = (currentIndex + delta * step + n) % n;
    if (items[next]!.enabled) return next;
  }
  return -1;
}

export function resolveQuickOpenSubmit<T extends { enabled: boolean }>(
  items: readonly T[],
  currentIndex: number,
): T | undefined {
  if (currentIndex < 0 || currentIndex >= items.length) return undefined;
  const candidate = items[currentIndex]!;
  return candidate.enabled ? candidate : undefined;
}

// —— QuickOpen 焦点追踪器：仅 Esc／背景取消时恢复原触发元素，命令执行与模式切换绝不抢焦 ——

export type FocusableTarget = {
  isConnected?: boolean;
  focus: () => void;
};

export type QuickOpenCloseReason = 'cancel' | 'execute' | 'reset';

export function createQuickOpenFocusTracker<T extends FocusableTarget = FocusableTarget>() {
  let open = false;
  let returnTarget: T | null = null;

  return {
    /** 打开 QuickOpen 时记下原焦点；若面板已处于打开态（如模式切换），保留最初的触发元素不覆盖。 */
    onOpen(activeElement: T | null) {
      if (!open) {
        returnTarget = activeElement;
        open = true;
      }
    },
    /** 关闭 QuickOpen：仅 `cancel`（Esc／点击遮罩）回焦到仍挂在文档中的原元素；`execute` 与 `reset` 清空并不抢焦。 */
    onClose(reason: QuickOpenCloseReason): { restored: boolean; target?: T } {
      const saved = returnTarget;
      open = false;
      returnTarget = null;
      if (reason === 'cancel' && saved && saved.isConnected !== false) {
        saved.focus();
        return { restored: true, target: saved };
      }
      return { restored: false };
    },
    isOpen: () => open,
    pendingReturnTarget: () => returnTarget,
  };
}
