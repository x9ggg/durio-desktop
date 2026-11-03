// 下一 Turn 的附件、继续的任务与 Turn 上下文记录的展示规则（票 60，纯函数）。附件的内容与版本只由宿主在发送时
// 读取并记录；这里只决定加入什么、怎样显示宿主记下的事实。
import type { AttachmentRequest, ContextItem, RunSummary, TurnView } from '@durio/protocol';
import type { Tone } from './runView.ts';
import { isDirty, type Tab } from './editorView.ts';
import { selectedEntry, type TreeState } from './fileTreeView.ts';

/** 下一 Turn 的附件及其操作（工作台持有，文件树、编辑器与发送框共用）。 */
export type NextTurn = {
  attachments: AttachmentRequest[];
  attach: (attachment: AttachmentRequest) => void;
  remove: (index: number) => void;
  clear: () => void;
};

/** 编辑器里的一段选区（行列从 1 开始，结束列不含）。 */
export type Selection = { startLine: number; endLine: number; endColumn: number; text: string };

const same = (a: AttachmentRequest, b: AttachmentRequest) => JSON.stringify(a) === JSON.stringify(b);

/** 加入下一 Turn：按加入顺序；同一文件或同一选区只加一次。 */
export function addAttachment(list: AttachmentRequest[], item: AttachmentRequest): AttachmentRequest[] {
  return list.some((existing) => same(existing, item)) ? list : [...list, item];
}

export function removeAttachment(list: AttachmentRequest[], index: number): AttachmentRequest[] {
  return list.filter((_, i) => i !== index);
}

const linesText = (start: number, end: number) => (start === end ? `第 ${start} 行` : `第 ${start}–${end} 行`);

export function attachmentLabel(item: AttachmentRequest): string {
  return item.kind === 'file' ? item.path : `${item.path} ${linesText(item.startLine, item.endLine)}`;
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
  const atLineStart = selection.endColumn === 1 && selection.endLine > selection.startLine;
  const endLine = atLineStart ? selection.endLine - 1 : selection.endLine;
  const text = atLineStart ? selection.text.replace(/\r?\n$/, '') : selection.text;
  return {
    attachment: { kind: 'selection', path, startLine: selection.startLine, endLine, text, base: tab.base.sha256 },
  };
}

/** 发送框说明下一输入继续哪个任务（第几轮），或开始新目标。 */
export function composerTask(runs: RunSummary[], taskId: string | null): { line: string; continuing: boolean } {
  const turns = runs.filter((r) => r.taskId === taskId);
  if (taskId === null || turns.length === 0) return { line: '新任务：发送后开始新的 Session／Task', continuing: false };
  const first = turns.reduce((a, b) => (a.turnSeq <= b.turnSeq ? a : b));
  const next = Math.max(...turns.map((r) => r.turnSeq)) + 1;
  return { line: `继续任务「${first.input}」· 这次是第 ${next} 轮`, continuing: true };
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

function itemTitle(item: ContextItem): string {
  const where = item.path === null ? '' : ` · ${item.path}`;
  const lines = item.lines === null ? '' : ` ${linesText(item.lines.start, item.lines.end)}`;
  return `${ROLE[item.role]}${where}${lines}`;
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

/** Turn 的上下文记录：来源、版本，以及内容是否交给了模型；没有记录时如实说明。 */
export function turnContextView(turn: TurnView): { notes: string[]; rows: ContextRow[] } {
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
    ...itemState(item),
    viewable: item.state.state === 'sent',
  }));
  return { notes, rows };
}

/** 读回的快照内容；Blob 不存在时说明缺失，不显示为空内容。 */
export function contentText(content: string | null): string {
  return content ?? '快照内容缺失（Blob 不存在），无法显示当时交给模型的内容';
}
