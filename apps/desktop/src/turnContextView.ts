// 下一 Turn 的附件、继续的任务与 Turn 上下文记录的展示规则（票 60，纯函数）。附件的内容与版本只由宿主在发送时
// 读取并记录；这里只决定加入什么、怎样显示宿主记下的事实。
import type { AttachmentRequest, ContextItem, RunSummary, TurnView } from '@durio/protocol';
import type { Tone } from './runView.ts';
import { isDirty, type EditorState, type Tab } from './editorView.ts';
import { selectedEntry, type TreeState } from './fileTreeView.ts';
import { CLEARED } from './contentCleanupView.ts';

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

export function attachmentLabel(item: AttachmentRequest): string {
  if (item.kind === 'gitConflicts') return 'Git 合并冲突（发送时快照）';
  return item.kind === 'file' ? item.path : `${item.path} ${linesText(item.startLine, item.endLine)}`;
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

/** 把当前标签的选区加入下一 Turn：没有打开的标签时说明。 */
export function pickSelection(
  state: Pick<EditorState, 'tabs' | 'active'>,
  selection: Selection | undefined,
): { attachment?: AttachmentRequest; problem?: string } {
  const tab = state.tabs.find((t) => t.key === state.active);
  return tab ? selectionAttachment(tab, selection) : { problem: '没有打开的文件' };
}

/** 文件树中选中的文件作为附件；没有选中或选中的不是文件时为 undefined。 */
export function treeAttachment(state: TreeState): AttachmentRequest | undefined {
  const entry = selectedEntry(state);
  return entry?.kind === 'file' ? { kind: 'file', path: entry.path } : undefined;
}

/**
 * 编辑器选区作为附件：只取已保存缓冲中 Workspace 内文件的非空选区，绑定缓冲所依据的磁盘版本（宿主发送时据此核对）。
 * 选到下一行行首时那一行没有选中字符，不计入范围。
 */
export function selectionAttachment(
  tab: Tab,
  selection: Selection | undefined,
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
    attachment: { kind: 'selection', path, startLine: selection.startLine, endLine, text, base: tab.base.sha256 },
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

/** 用户选中或刚受理的 Run、下一输入续作的 Task（「新任务」清除后为 null），以及二者所属的 Workspace。 */
export type Picked = { workspaceId: string; task: string | null; run?: string };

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

export type ContextRow = { ordinal: number; title: string; detail: string; tone: Tone; viewable: boolean };

const ROLE: Record<ContextItem['role'], string> = {
  instructionFile: '说明文件',
  projectManifest: '项目清单',
  projectFacts: '项目事实',
  attachment: '附件',
};

const GATE: Partial<Record<NonNullable<TurnView['gateChoice']>, string>> = {
  save: '发送前未保存门控：全部保存后发送',
  diskOnly: '发送前未保存门控：只用磁盘版发送，未保存的修改没有包含在内',
};

/** 角色、路径与选区行范围，没有的部分略去。 */
function itemTitle({ role, path, lines }: ContextItem): string {
  const range = lines && linesText(lines.start, lines.end);
  return [[ROLE[role], path].filter(Boolean).join(' · '), range].filter(Boolean).join(' ');
}

function itemState(item: ContextItem): { detail: string; tone: Tone } {
  const version =
    item.version === null ? '' : ` · 版本 ${item.version.sha256.slice(0, 8)}（${item.version.size} 字节）`;
  const state = item.state;
  switch (state.state) {
    case 'sent': {
      const cut = state.truncated ? ' · 已按注入上限截断' : '';
      return { detail: `已交给模型 · ${state.bytes} 字节${cut}${version}`, tone: 'ok' };
    }
    case 'read':
      return { detail: `已读取（用于项目事实），内容未交给模型${version}`, tone: 'ok' };
    case 'notLoaded':
      return { detail: `未加载：${state.reason}${version}`, tone: 'active' };
    case 'absent':
      return { detail: 'Workspace 根目录没有这个文件', tone: 'active' };
    case 'missing':
      return { detail: `缺口：${state.reason}${version}`, tone: 'err' };
  }
}

/**
 * Turn 的上下文记录：来源、版本，以及内容是否交给了模型；没有记录时如实说明。内容已清理（票 129）时来源与版本
 * 照常列出，交给模型的内容不能再查看。
 */
export function turnContextView(turn: TurnView, cleared = false): { notes: string[]; rows: ContextRow[] } {
  const notes: string[] = [];
  const gate = turn.gateChoice === null ? undefined : GATE[turn.gateChoice];
  if (gate) notes.push(gate);
  if (turn.context === null) {
    notes.push('此 Turn 受理时未记录上下文（早于票 60）：交给模型的只有输入本身');
    return { notes, rows: [] };
  }
  const rows = turn.context.map((item) => ({
    ordinal: item.ordinal,
    title: itemTitle(item),
    ...(cleared ? { detail: CLEARED, tone: 'active' as Tone } : itemState(item)),
    viewable: !cleared && item.state.state === 'sent',
  }));
  return { notes, rows };
}

/** 读回的快照内容；Blob 不存在时说明缺失，不显示为空内容。 */
export function contentText(content: string | null): string {
  return content ?? '快照内容缺失（Blob 不存在），无法显示当时交给模型的内容';
}
