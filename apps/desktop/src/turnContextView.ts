// 下一 Turn 的附件、继续的任务与 Turn 上下文记录的展示规则（票 60、票 148，纯函数）。附件的内容与版本只由宿主在发送时
// 读取并记录；这里只决定加入什么、怎样显示宿主记下的事实。
import type {
  AttachmentRequest,
  ContextItem,
  ProjectWorkspaceView,
  RunSummary,
  TurnView,
  WorkspaceView,
} from '@durio/protocol';
import type { Tone } from './runView.ts';
import { isDirty, type EditorState, type Tab } from './editorView.ts';
import { isMultiRootTree, selectedEntry, workspaceRootLabels, type TreeState } from './fileTreeView.ts';
import { CLEARED } from './contentCleanupView.ts';
import { estimateTokensFromBytes } from './globalInstructionsView.ts';
import { workspaceDirName } from './projectView.ts';

/** 下一 Turn 的附件及其操作（工作台持有，文件树、编辑器与发送框共用）。 */
export type TurnDraft = { input: string; attachments: AttachmentRequest[] };

/** 只准备下一条可编辑输入，保留用户已写的内容与附件；发送与 Task 选择仍由发送框负责。 */
export function prefillDraft(current: TurnDraft, incoming: TurnDraft): TurnDraft {
  return {
    input: [current.input, incoming.input].filter(Boolean).join('\n\n'),
    attachments: incoming.attachments.reduce(addAttachment, current.attachments),
  };
}

export type NextTurn = TurnDraft & {
  edit: (input: string) => void;
  prefill: (draft: TurnDraft) => void;
  attach: (attachment: AttachmentRequest | undefined) => void;
  remove: (index: number) => void;
  clear: () => void;
};

/** 编辑器里的一段选区（行列从 1 开始，结束列不含）。 */
export type Selection = { generation: number; startLine: number; endLine: number; endColumn: number; text: string };

const same = (a: AttachmentRequest, b: AttachmentRequest) => JSON.stringify(a) === JSON.stringify(b);

/** 加入下一 Turn：按加入顺序；同一文件或同一选区只加一次；没有可加入的（undefined）时不变。 */
export function addAttachment(list: AttachmentRequest[], item: AttachmentRequest | undefined): AttachmentRequest[] {
  if (item === undefined || list.some((existing) => same(existing, item))) return list;
  return [...list, item];
}

export function removeAttachment(list: AttachmentRequest[], index: number): AttachmentRequest[] {
  return list.filter((_, i) => i !== index);
}

const linesText = (start: number, end: number) => (start === end ? `第 ${start} 行` : `第 ${start}–${end} 行`);

export function attachmentLabel(item: AttachmentRequest, workspaceLabels?: ReadonlyMap<string, string>): string {
  if (item.kind === 'gitConflicts') return 'Git 合并冲突（发送时快照）';
  const base = item.kind === 'file' ? item.path : `${item.path} ${linesText(item.startLine, item.endLine)}`;
  const wsLabel = item.workspaceId ? workspaceLabels?.get(item.workspaceId) : undefined;
  return wsLabel ? `[${wsLabel}] ${base}` : base;
}

/** Monaco 选区的最小形状（便于在没有 Monaco 的环境里测试）。 */
export type EditorRange = { startLineNumber: number; endLineNumber: number; endColumn: number; isEmpty(): boolean };

/** Monaco 的选区与选中的文本；没有选区或选区为空时为 undefined。 */
export function selectionFrom<R extends EditorRange>(
  range: R | null | undefined,
  text: (range: R) => string,
): Omit<Selection, 'generation'> | undefined {
  if (!range || range.isEmpty()) return undefined;
  return {
    startLine: range.startLineNumber,
    endLine: range.endLineNumber,
    endColumn: range.endColumn,
    text: text(range),
  };
}

/** 把当前标签的选区加入下一 Turn：没有打开的标签时说明。多 Workspace 项目始终记录来源 `workspaceId`。 */
export function pickSelection(
  state: Pick<EditorState, 'tabs' | 'active' | 'workspaceId'>,
  selection: Selection | undefined,
  multiWorkspace = false,
): { attachment?: AttachmentRequest; problem?: string } {
  const tab = state.tabs.find((t) => t.key === state.active);
  if (!tab) return { problem: '没有打开的文件' };
  const includeWorkspaceId = multiWorkspace || (tab.workspaceId !== undefined && tab.workspaceId !== state.workspaceId);
  return selectionAttachment(tab, selection, includeWorkspaceId);
}

/** 文件树中选中的文件作为附件；多根树自动附带来源 `workspaceId`，单根保持省略（默认目标 Workspace）。 */
export function treeAttachment(state: TreeState): AttachmentRequest | undefined {
  const entry = selectedEntry(state);
  if (entry?.kind !== 'file') return undefined;
  const workspaceId = isMultiRootTree(state) ? state.selectedWorkspaceId : undefined;
  return workspaceId ? { kind: 'file', path: entry.path, workspaceId } : { kind: 'file', path: entry.path };
}

/**
 * 编辑器选区作为附件：只取已保存缓冲中 Workspace 内文件的非空选区，绑定缓冲所依据的磁盘版本（宿主发送时据此核对）。
 * 选到下一行行首时那一行没有选中字符，不计入范围。
 */
export function selectionAttachment(
  tab: Tab,
  selection: Selection | undefined,
  includeWorkspaceId = false,
): { attachment?: AttachmentRequest; problem?: string } {
  const path = tab.file.inWorkspace;
  if (path === null) return { problem: '不在当前 Workspace 内的文件不能加入下一 Turn' };
  if (isDirty(tab)) return { problem: '选区来自未保存的修改：保存后再加入，任务只读取磁盘上的版本' };
  if (!selection || selection.text === '') return { problem: '先在编辑器中选中一段文字' };
  if (selection.generation !== tab.generation) return { problem: '标签内容已变化，请重新选择要加入的文字' };
  // 非空选区结束在第 1 列时一定跨到了下一行。
  const atLineStart = selection.endColumn === 1;
  const endLine = atLineStart ? selection.endLine - 1 : selection.endLine;
  const text = atLineStart ? selection.text.replace(/\r?\n$/, '') : selection.text;
  return {
    attachment: {
      kind: 'selection',
      path,
      ...(includeWorkspaceId && tab.workspaceId ? { workspaceId: tab.workspaceId } : {}),
      startLine: selection.startLine,
      endLine,
      text,
      base: tab.base.sha256,
    },
  };
}

/**
 * 发送框说明下一输入继续哪个任务（第几轮），或开始新目标。`runs` 按宿主列出的顺序：最近受理的在前。
 * 刚受理、列表尚未重读的 Task 还没有 Run 可读，但下一输入照样续作它（票 84）。
 */
export function composerTask(runs: RunSummary[], taskId: string | null): { line: string; continuing: boolean } {
  if (taskId === null) return { line: '新任务：发送后开始新的 Session／Task', continuing: false };
  const turns = runs.filter((r) => r.taskId === taskId);
  if (turns.length === 0) return { line: '继续刚受理的任务', continuing: true };
  const [latest, first] = [turns[0]!, turns.at(-1)!];
  return { line: `继续任务「${first.input}」· 这次是第 ${latest.turnSeq + 1} 轮`, continuing: true };
}

/** 用户选中或刚受理的 Run、下一输入续作的 Task（「新任务」清除后为 null），以及二者所属的 Workspace／Project。 */
export type Picked = { workspaceId: string; projectId?: string; task: string | null; run?: string };

export function resetTaskSelection(picked: Picked | undefined): Picked | undefined {
  return picked && { ...picked, task: null };
}

/**
 * 当前 Workspace 的 Run，以及属于它的续作 Task 与选中 Run（票 77）：别的 Workspace 的选择不作默认续作目标，
 * 切回原 Workspace 后原选择重新生效；刚受理、列表尚未重读的 Run 也照样生效。
 */
export function inWorkspace(
  runs: RunSummary[],
  workspaceId: string | undefined,
  picked: Picked | undefined,
): { runs: RunSummary[]; task: string | null; run?: string } {
  const here = runs.filter((r) => r.workspaceId === workspaceId);
  const mine = picked?.workspaceId === workspaceId ? picked : undefined;
  return { runs: here, task: mine?.task ?? null, run: mine?.run };
}

/**
 * 票 148：多 Workspace 项目的 Run 与续作选择：
 * - 同一 Project 内切换 Composer 目标 Workspace 保留当前续作 Task（Turn 1 在 Repo A → Turn 2 切到 Repo B 续作同一 Task）；
 * - 切换至另一 Project 时不沿用旧项目的选择；
 * - Run 列表支持全部 Workspace 或单 Workspace 筛选。
 */
export function inProjectScope(
  runs: RunSummary[],
  projectId: string | undefined,
  workspaceFilter: string | null,
  picked: Picked | undefined,
  projectWorkspaceIds?: ReadonlySet<string>,
): { runs: RunSummary[]; task: string | null; run?: string } {
  const inProject = (r: RunSummary) =>
    projectId !== undefined
      ? r.projectId
        ? r.projectId === projectId
        : (projectWorkspaceIds?.has(r.workspaceId) ?? true)
      : false;
  const visible = runs.filter((r) => inProject(r) && (workspaceFilter === null || r.workspaceId === workspaceFilter));
  const mine =
    picked &&
    projectId !== undefined &&
    (picked.projectId !== undefined
      ? picked.projectId === projectId
      : (projectWorkspaceIds?.has(picked.workspaceId) ?? false))
      ? picked
      : undefined;
  return { runs: visible, task: mine?.task ?? null, run: mine?.run };
}

/** 票 148：Composer 目标 Workspace 选择器模型（单 Workspace 隐藏，多 Workspace 展示；切换只作用于下一 Run）。 */
export type ComposerWorkspaceOption = {
  id: string;
  label: string;
  rootPath: string;
  available: boolean;
};

export type ComposerWorkspaceSelector = {
  visible: boolean;
  target: WorkspaceView | null | undefined;
  options: ComposerWorkspaceOption[];
  labels: ReadonlyMap<string, string>;
};

export function composerWorkspaceSelector(
  workspaces: WorkspaceView[],
  selectedWorkspaceId: string | undefined,
  fallbackWorkspace: WorkspaceView | null | undefined,
): ComposerWorkspaceSelector {
  if (workspaces.length === 0) {
    return { visible: false, target: fallbackWorkspace, options: [], labels: new Map() };
  }
  const labels = workspaceRootLabels(workspaces.map((w) => ({ id: w.workspace.id, rootPath: w.workspace.rootPath })));
  const options: ComposerWorkspaceOption[] = workspaces.map((w) => ({
    id: w.workspace.id,
    label: labels.get(w.workspace.id) ?? workspaceDirName(w.workspace.rootPath),
    rootPath: w.workspace.rootPath,
    available: w.directory.state === 'available',
  }));
  const chosen =
    workspaces.find((w) => w.workspace.id === selectedWorkspaceId) ??
    workspaces.find((w) => w.workspace.id === fallbackWorkspace?.workspace.id) ??
    workspaces.find((w) => w.directory.state === 'available') ??
    workspaces[0];
  return {
    visible: workspaces.length > 1,
    target: chosen,
    options,
    labels,
  };
}

/** 票 148：Run 列表的 Workspace 筛选选项（全部工作目录 / 单个工作目录，含历史已移除目录）。 */
export type RunFilterOption = { value: string; label: string; removed: boolean };

export function runWorkspaceFilterOptions(
  workspaces: WorkspaceView[],
  runs: RunSummary[],
): { shown: boolean; options: RunFilterOption[] } {
  const labels = workspaceRootLabels(workspaces.map((w) => ({ id: w.workspace.id, rootPath: w.workspace.rootPath })));
  const seen = new Set<string>();
  const options: RunFilterOption[] = [{ value: '', label: '全部工作目录', removed: false }];
  for (const w of workspaces) {
    seen.add(w.workspace.id);
    options.push({
      value: w.workspace.id,
      label: labels.get(w.workspace.id) ?? workspaceDirName(w.workspace.rootPath),
      removed: false,
    });
  }
  for (const run of runs) {
    if (seen.has(run.workspaceId)) continue;
    seen.add(run.workspaceId);
    const base = run.workspaceLabel || workspaceDirName(run.workspaceRoot);
    options.push({
      value: run.workspaceId,
      label: run.workspaceRemoved ? `${base}（已移除）` : base,
      removed: run.workspaceRemoved,
    });
  }
  return { shown: options.length > 2, options };
}

/** 票 148：TurnContext 区域内按 Workspace 切换 `AGENTS.md`/`CLAUDE.md` 加载开关的视图模型。 */
export type InstructionsToggleView = {
  shown: boolean;
  workspaceId?: string;
  label: string;
  enabled: boolean;
  busy: boolean;
  statusText: string;
  note: string;
  error?: string;
};

export function instructionsToggleView(
  target: WorkspaceView | null | undefined,
  projectWorkspaces: ProjectWorkspaceView[],
  busy: boolean,
  error?: string,
  labels?: ReadonlyMap<string, string>,
): InstructionsToggleView {
  if (!target) {
    return { shown: false, label: '', enabled: true, busy: false, statusText: '', note: '', error };
  }
  const entry = projectWorkspaces.find((w) => w.workspace.id === target.workspace.id);
  const enabled = entry ? !entry.instructionsDisabled : true;
  const label = labels?.get(target.workspace.id) ?? workspaceDirName(target.workspace.rootPath);
  return {
    shown: true,
    workspaceId: target.workspace.id,
    label,
    enabled,
    busy,
    statusText: enabled
      ? '说明文件加载：已开启（AGENTS.md 优先，回退 CLAUDE.md）'
      : '说明文件加载：已关闭（下一 Run 不注入，记为未加载）',
    note: '仅作用于目标工作目录与下一 Run，不修改已在途的 Run；非目标工作目录绝不注入。',
    error,
  };
}

export type ContextRow = { ordinal: number; title: string; detail: string; tone: Tone; viewable: boolean };

/** 票 155：单条上下文记录的附加展示元数据（实际注入 `≈` token 估算与按路径触发来源）。 */
export type ContextRowMeta = {
  role: ContextItem['role'];
  roleLabel: string;
  injectedBytes?: number;
  estimatedTokens?: number;
  triggerPath?: string;
};

/** 票 155：按角色分类的实际注入上下文分解（全局指令／说明文件／规则文件／项目事实／附件）。 */
export type ContextBreakdownRole =
  'globalInstructions' | 'instructionFile' | 'ruleFile' | 'projectFacts' | 'attachment';

export type ContextBreakdownBucket = {
  role: ContextBreakdownRole;
  label: string;
  count: number;
  bytes: number;
  estimatedTokens: number;
};

export type ContextBreakdown = {
  shown: boolean;
  cleared: boolean;
  totalBytes: number;
  totalEstimatedTokens: number;
  buckets: ContextBreakdownBucket[];
  summaryText: string;
};

const ROLE: Record<ContextItem['role'], string> = {
  globalInstructions: '全局指令',
  instructionFile: '说明文件',
  ruleFile: '规则文件',
  projectManifest: '项目清单',
  projectFacts: '项目事实',
  attachment: '附件',
};

const BREAKDOWN_ORDER: ContextBreakdownRole[] = [
  'globalInstructions',
  'instructionFile',
  'ruleFile',
  'projectFacts',
  'attachment',
];

const GATE: Partial<Record<NonNullable<TurnView['gateChoice']>, string>> = {
  save: '发送前未保存门控：全部保存后发送',
  diskOnly: '发送前未保存门控：只用磁盘版发送，未保存的修改没有包含在内',
};

/** 角色、来源 Workspace（多根或跨根项）、路径与选区行范围，没有的部分略去。 */
function itemTitle(
  { role, workspaceId, workspaceLabel, path, lines }: ContextItem,
  targetWorkspaceId?: string,
): string {
  const showWorkspace =
    role !== 'globalInstructions' &&
    Boolean(workspaceLabel) &&
    (targetWorkspaceId === undefined ||
      workspaceId !== targetWorkspaceId ||
      role === 'instructionFile' ||
      role === 'ruleFile' ||
      role === 'attachment');
  const target = [showWorkspace ? `[${workspaceLabel}]` : '', path ?? ''].filter(Boolean).join(' ');
  const range = lines && linesText(lines.start, lines.end);
  return [[ROLE[role], target].filter(Boolean).join(' · '), range].filter(Boolean).join(' ');
}

function itemState(item: ContextItem): { detail: string; tone: Tone } {
  const version =
    item.version === null ? '' : ` · 版本 ${item.version.sha256.slice(0, 8)}（${item.version.size} 字节）`;
  const trigger = item.triggerPath ? ` · 触发路径 ${item.triggerPath}` : '';
  const state = item.state;
  switch (state.state) {
    case 'sent': {
      const cut = state.truncated ? ' · 已按注入上限截断' : '';
      return { detail: `已交给模型 · ${state.bytes} 字节${cut}${trigger}${version}`, tone: 'ok' };
    }
    case 'read':
      return { detail: `已读取（用于项目事实），内容未交给模型${version}`, tone: 'ok' };
    case 'notLoaded':
      return { detail: `未加载：${state.reason}${trigger}${version}`, tone: 'active' };
    case 'absent':
      return { detail: 'Workspace 根目录没有这个文件', tone: 'active' };
    case 'missing':
      return { detail: `缺口：${state.reason}${trigger}${version}`, tone: 'err' };
  }
}

/**
 * 票 155：基于 `turn_context` 实际交给模型（`state === 'sent'`）的字节数汇总 ContextBreakdown，
 * 显式区分「全局指令」「说明文件」「规则文件」「项目事实」与「附件」并计算 `≈` token 估算。
 */
export function contextBreakdown(turn: TurnView, cleared = false): ContextBreakdown {
  if (turn.context === null) {
    return {
      shown: false,
      cleared,
      totalBytes: 0,
      totalEstimatedTokens: 0,
      buckets: [],
      summaryText: '',
    };
  }
  if (cleared) {
    return {
      shown: true,
      cleared: true,
      totalBytes: 0,
      totalEstimatedTokens: 0,
      buckets: [],
      summaryText: '内容已清理，实际注入字节与 ≈ token 估算不再展示',
    };
  }
  const totals = new Map<ContextBreakdownRole, { count: number; bytes: number }>();
  for (const item of turn.context) {
    if (item.state.state !== 'sent') continue;
    if (item.role === 'projectManifest') continue;
    const prev = totals.get(item.role) ?? { count: 0, bytes: 0 };
    totals.set(item.role, { count: prev.count + 1, bytes: prev.bytes + item.state.bytes });
  }
  const buckets: ContextBreakdownBucket[] = [];
  let totalBytes = 0;
  for (const role of BREAKDOWN_ORDER) {
    const entry = totals.get(role);
    if (!entry) continue;
    totalBytes += entry.bytes;
    buckets.push({
      role,
      label: ROLE[role],
      count: entry.count,
      bytes: entry.bytes,
      estimatedTokens: estimateTokensFromBytes(entry.bytes),
    });
  }
  const totalEstimatedTokens = estimateTokensFromBytes(totalBytes);
  return {
    shown: buckets.length > 0,
    cleared: false,
    totalBytes,
    totalEstimatedTokens,
    buckets,
    summaryText:
      buckets.length > 0
        ? `实际注入合计 ${totalBytes.toLocaleString('en-US')} 字节 · 约 ≈ ${totalEstimatedTokens.toLocaleString('en-US')} tokens（实际注入估算）`
        : '',
  };
}

/**
 * Turn 的上下文记录：来源、版本，以及内容是否交给了模型；没有记录时如实说明。内容已清理（票 129）时来源与版本
 * 照常列出，交给模型的内容不能再查看。
 */
export function turnContextView(
  turn: TurnView,
  cleared = false,
  targetWorkspaceId?: string,
): {
  notes: string[];
  rows: ContextRow[];
  breakdown: ContextBreakdown;
  rowMeta: Record<number, ContextRowMeta>;
} {
  const notes: string[] = [];
  const gate = turn.gateChoice === null ? undefined : GATE[turn.gateChoice];
  if (gate) notes.push(gate);
  const breakdown = contextBreakdown(turn, cleared);
  if (turn.context === null) {
    notes.push('此 Turn 受理时未记录上下文（早于票 60）：交给模型的只有输入本身');
    return { notes, rows: [], breakdown, rowMeta: {} };
  }
  const rowMeta: Record<number, ContextRowMeta> = {};
  const rows = turn.context.map((item) => {
    rowMeta[item.ordinal] = {
      role: item.role,
      roleLabel: ROLE[item.role],
      ...(!cleared && item.state.state === 'sent'
        ? {
            injectedBytes: item.state.bytes,
            estimatedTokens: estimateTokensFromBytes(item.state.bytes),
          }
        : {}),
      ...(!cleared && item.triggerPath ? { triggerPath: item.triggerPath } : {}),
    };
    return {
      ordinal: item.ordinal,
      title: itemTitle(item, targetWorkspaceId),
      ...(cleared ? { detail: CLEARED, tone: 'active' as Tone } : itemState(item)),
      viewable: !cleared && item.state.state === 'sent',
    };
  });
  return { notes, rows, breakdown, rowMeta };
}

/** 读回的快照内容；Blob 不存在时说明缺失，不显示为空内容。 */
export function contentText(content: string | null): string {
  return content ?? '快照内容缺失（Blob 不存在），无法显示当时交给模型的内容';
}
