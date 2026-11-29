// 文件树（票 52；票 22「文件树」「用户文件操作」）：懒加载列出、新建／重命名／删除与磁盘事件后的重新列出。
// 列出与操作都由宿主执行并交回实际结果；这里只决定显示什么、操作完成后刷新哪里、标签怎样跟随。
// 票 61：durio 正在修改的文件带 busy 标记（宿主的事实）；用户要新建、重命名或删除它（或含它的文件夹）时先提示，
// 可以等待或仍执行，执行后 Agent 的下一步会重新核对。
import type {
  BusyFiles,
  FileOperationOutcome,
  FileWatchEvent,
  ListDirectory,
  TreeEntry,
  FileOperation,
} from '@durio/protocol';
import { fileProblemText, refusalText, update, type Move } from './editorView.ts';
import type { Tone } from './runView.ts';

export type Listing =
  | { kind: 'loading' }
  | { kind: 'listed'; entries: TreeEntry[]; total: number; unnamed: number }
  | { kind: 'failed'; text: string };

/** 对话：`busy` 是已提示过的、durio 正在修改的文件（再确认即仍执行）。 */
export type TreeDialog =
  | { kind: 'createFile' | 'createDirectory'; parent: string; problem?: string; busy?: string }
  | { kind: 'rename'; entry: TreeEntry; problem?: string; busy?: string }
  | { kind: 'delete'; entry: TreeEntry; unsaved: string[]; problem?: string; busy?: string };

export type TreeState = {
  workspaceId?: string;
  /** 当前 Workspace 根目录的绝对路径。 */
  root?: string;
  /** 按相对路径（根目录为空串）记下的目录列出结果。 */
  listings: Record<string, Listing>;
  /** 展开的目录；根目录总是展开。 */
  expanded: string[];
  selected?: string;
  dialog?: TreeDialog;
  notice?: { tone: Tone; text: string };
  working: boolean;
  /** durio 正在修改的文件（相对路径，票 61）。 */
  busy: string[];
};

export type TreeHost = {
  list: (path: string) => Promise<ListDirectory>;
  perform: (operation: FileOperation) => Promise<FileOperationOutcome>;
  /** 该 Workspace 里 durio 此刻正在修改的文件。 */
  busy: (workspaceId: string) => Promise<BusyFiles>;
};

/** 文件树操作对编辑器的影响。 */
export type TreeEffects = {
  open: (path: string) => Promise<void>;
  moved: (move: Move) => Promise<void>;
  removed: (absolute: string) => Promise<void>;
  /** 这个位置及其下未保存的标签。 */
  unsaved: (absolute: string) => string[];
};

/** 行的显示：文字、前缀记号与语气；条目的语气按是否被忽略，说明行按其性质。 */
type RowView = {
  key: string;
  depth: number;
  text: string;
  mark: string;
  tone: Tone | 'primary' | 'faint';
  selected: boolean;
  /** 只有目录有展开状态。 */
  expanded: boolean | undefined;
  /** durio 正在修改这个文件。 */
  busy: boolean;
};

export type Row =
  (RowView & { kind: 'entry'; path: string; name: string; entry: TreeEntry }) | (RowView & { kind: 'note' });

type Session = {
  host: TreeHost;
  effects: TreeEffects;
  state: TreeState;
  render: (state: TreeState) => void;
  /** 每次切换 Workspace 递增；旧 Workspace 的迟到响应一律丢弃。 */
  epoch: number;
  /** 每个目录路径最近一次列出请求的序号；慢响应不覆盖较新的列出结果。 */
  listSeq: Map<string, number>;
};

const EMPTY: TreeState = { listings: {}, expanded: [''], working: false, busy: [] };

/**
 * 文件树：只列出展开的目录，每次展开重新列出。操作只在宿主报告 `done` 时更新标签与选择；其余结果保留对话
 * 并说明原因。不论结果如何，操作所在的目录都重新列出，树显示磁盘上的实际情况。
 */
export function followTree(host: TreeHost, effects: TreeEffects, render: (state: TreeState) => void) {
  const s: Session = { host, effects, render, state: EMPTY, epoch: 0, listSeq: new Map() };
  render(s.state);
  return {
    /** 当前 Workspace 变化：从根目录重新开始。 */
    attach: (workspaceId: string | undefined, root: string | undefined) => attach(s, workspaceId, root),
    toggle: (path: string) => toggle(s, path),
    select: (path: string) => update(s, { selected: path }),
    /** 文件与链接打开到编辑器，目录展开或折叠。 */
    activate: (entry: TreeEntry) => activate(s, entry),
    fileEvent: (event: FileWatchEvent) => fileEvent(s, event),
    startCreate: (kind: 'createFile' | 'createDirectory') =>
      update(s, { dialog: { kind, parent: folderOf(s.state) }, notice: undefined }),
    startRename: () => withSelected(s, (entry) => ({ kind: 'rename', entry })),
    startDelete: () =>
      withSelected(s, (entry) => ({
        kind: 'delete',
        entry,
        unsaved: s.effects.unsaved(absolute(s.state, entry.path)),
      })),
    /** 新建或重命名对话中的名称。 */
    submit: (name: string) => submit(s, name),
    confirmDelete: () => confirmDelete(s),
    /** 对话的确认按钮：删除时确认删除，否则以 `name` 新建或重命名。 */
    confirm: (name: string) => (s.state.dialog?.kind === 'delete' ? confirmDelete(s) : submit(s, name.trim())),
    cancel: () => update(s, { dialog: undefined }),
    /** 对话中的按键：Esc 取消。 */
    key: (key: string) => {
      if (key === 'Escape') update(s, { dialog: undefined });
    },
    /** durio 正在修改的文件有变化：只跟随当前 Workspace。 */
    busyChanged: (event: BusyFiles) => {
      if (event.workspaceId === s.state.workspaceId) update(s, { busy: event.paths });
    },
    /** 点击一行：条目打开或展开，说明行没有动作。 */
    activateRow: async (row: Row) => {
      if (row.kind === 'entry') await activate(s, row.entry);
    },
  };
}

export type Tree = ReturnType<typeof followTree>;

async function attach(s: Session, workspaceId: string | undefined, root: string | undefined) {
  const epoch = ++s.epoch;
  s.listSeq.clear();
  update(s, { ...EMPTY, selected: undefined, dialog: undefined, notice: undefined, workspaceId, root });
  if (!workspaceId) return;
  await list(s, '', epoch);
  if (s.epoch !== epoch) return;
  const busy = await s.host.busy(workspaceId).catch(() => undefined);
  if (s.epoch === epoch && busy && busy.workspaceId === s.state.workspaceId) update(s, { busy: busy.paths });
}

async function list(s: Session, path: string, epoch = s.epoch) {
  if (s.epoch !== epoch) return;
  const seq = (s.listSeq.get(path) ?? 0) + 1;
  s.listSeq.set(path, seq);
  update(s, { listings: { ...s.state.listings, [path]: s.state.listings[path] ?? { kind: 'loading' } } });
  let listing: Listing;
  try {
    const outcome = await s.host.list(path);
    listing =
      outcome.outcome === 'listed'
        ? { kind: 'listed', entries: outcome.entries, total: outcome.total, unnamed: outcome.unnamed }
        : { kind: 'failed', text: refusalText(outcome.reason) };
  } catch (error) {
    listing = { kind: 'failed', text: `无法列出：${String(error)}` };
  }
  if (s.epoch !== epoch || s.listSeq.get(path) !== seq) return;
  update(s, { listings: { ...s.state.listings, [path]: listing } });
}

async function toggle(s: Session, path: string, epoch = s.epoch) {
  if (s.epoch !== epoch) return;
  const expanded = s.state.expanded;
  if (expanded.includes(path)) return update(s, { expanded: expanded.filter((p) => p !== path) });
  update(s, { expanded: [...expanded, path] });
  await list(s, path, epoch);
}

async function activate(s: Session, entry: TreeEntry) {
  update(s, { selected: entry.path });
  if (entry.kind === 'directory') return toggle(s, entry.path);
  await s.effects.open(entry.path);
}

const parentOf = (path: string) => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '');
const join = (parent: string, name: string) => (parent ? `${parent}/${name}` : name);
const absolute = (state: TreeState, path: string) => (path ? `${state.root}/${path}` : (state.root ?? ''));

/** 选中项所在的位置（列出时看到的项）。 */
export function selectedEntry(state: TreeState): TreeEntry | undefined {
  const path = state.selected;
  if (path === undefined) return undefined;
  const listing = state.listings[parentOf(path)];
  return listing?.kind === 'listed' ? listing.entries.find((e) => e.path === path) : undefined;
}

/** 新建的位置：选中的目录本身，或选中文件所在的目录；没有选中时为根目录。 */
function folderOf(state: TreeState): string {
  const entry = selectedEntry(state);
  if (!entry) return '';
  return entry.kind === 'directory' ? entry.path : parentOf(entry.path);
}

function withSelected(s: Session, dialog: (entry: TreeEntry) => TreeDialog) {
  const entry = selectedEntry(s.state);
  if (entry) update(s, { dialog: dialog(entry), notice: undefined });
}

async function submit(s: Session, name: string) {
  const dialog = s.state.dialog;
  if (dialog?.kind === 'createFile' || dialog?.kind === 'createDirectory') {
    if (warned(s, [join(dialog.parent, name)])) return;
    await operate(s, { kind: dialog.kind, parent: dialog.parent, name }, dialog.parent);
  } else if (dialog?.kind === 'rename') {
    const { path, object } = dialog.entry;
    if (warned(s, [path, join(parentOf(path), name)])) return;
    await operate(s, { kind: 'rename', path, object, name }, parentOf(path));
  }
}

async function confirmDelete(s: Session) {
  const dialog = s.state.dialog;
  if (dialog?.kind !== 'delete') return;
  const { path, object } = dialog.entry;
  if (warned(s, [path])) return;
  await operate(s, { kind: 'delete', path, object }, parentOf(path));
}

/** durio 正在修改的、就是 `path` 或在它之下的第一个文件。 */
const busyAt = (state: TreeState, path: string) =>
  state.busy.find((busy) => busy === path || busy.startsWith(`${path}/`));

/**
 * 操作的对象里有 durio 正在修改的文件、且还没提示过它：在对话中提示并停下（返回 true）；已提示过再确认即仍执行。
 */
function warned(s: Session, paths: string[]): boolean {
  const dialog = s.state.dialog!;
  const busy = paths.map((path) => busyAt(s.state, path)).find((found) => found !== undefined);
  if (busy === undefined || dialog.busy === busy) return false;
  update(s, { dialog: { ...dialog, busy } });
  return true;
}

/** 交给宿主执行；之后重新列出所在目录，完成时更新标签与选择，否则在对话中说明。 */
async function operate(s: Session, operation: FileOperation, folder: string) {
  const epoch = s.epoch;
  const dialog = s.state.dialog;
  update(s, { working: true });
  let outcome: FileOperationOutcome | string;
  try {
    outcome = await s.host.perform(operation);
  } catch (error) {
    outcome = `没有操作：无法联系宿主（${String(error)}）。`;
  }
  if (s.epoch !== epoch) return;
  update(s, { working: false });
  if (typeof outcome === 'string' || outcome.outcome !== 'done') {
    const problem = typeof outcome === 'string' ? outcome : outcomeText(outcome);
    update(s, { dialog: s.state.dialog === dialog && dialog ? { ...dialog, problem } : s.state.dialog });
    return list(s, folder, epoch);
  }
  update(s, { dialog: undefined });
  await list(s, folder, epoch);
  if (s.epoch !== epoch) return;
  await DONE[operation.kind](s, operation, outcome, epoch);
}

type Done = Extract<FileOperationOutcome, { outcome: 'done' }>;

const DONE: Record<FileOperation['kind'], (s: Session, op: FileOperation, done: Done, epoch: number) => Promise<void>> =
  {
    createFile: async (s, _op, done) => {
      update(s, { selected: done.path, notice: { tone: 'ok', text: `已新建 ${done.path}` } });
      await s.effects.open(done.path);
    },
    createDirectory: async (s, _op, done, epoch) => {
      update(s, { selected: done.path, notice: { tone: 'ok', text: `已新建文件夹 ${done.path}` } });
      await toggle(s, done.path, epoch);
    },
    rename: async (s, op, done, epoch) => {
      const from = (op as Extract<FileOperation, { kind: 'rename' }>).path;
      const renamed = (p: string) =>
        p === from ? done.path : p.startsWith(`${from}/`) ? done.path + p.slice(from.length) : p;
      const listings = Object.fromEntries(Object.entries(s.state.listings).filter(([p]) => renamed(p) === p));
      const expanded = s.state.expanded.map(renamed);
      update(s, {
        selected: done.path,
        expanded,
        listings,
        notice: { tone: 'ok', text: `已将 ${from} 重命名为 ${done.path}` },
      });
      await s.effects.moved({ from: done.previous ?? '', to: done.absolute, fromPath: from, toPath: done.path });
      for (const path of expanded.filter((p) => !listings[p])) {
        if (s.epoch !== epoch) return;
        await list(s, path, epoch);
      }
    },
    delete: async (s, _op, done) => {
      const gone = (p: string) => p === done.path || p.startsWith(`${done.path}/`);
      update(s, {
        selected: undefined,
        expanded: s.state.expanded.filter((p) => !gone(p)),
        listings: Object.fromEntries(Object.entries(s.state.listings).filter(([p]) => !gone(p))),
        notice: { tone: 'ok', text: `已将 ${done.path} 移到废纸篓（可在访达中恢复）` },
      });
      await s.effects.removed(done.absolute);
    },
  };

/** 没有完成的操作怎么说。 */
export function outcomeText(outcome: Exclude<FileOperationOutcome, Done>): string {
  switch (outcome.outcome) {
    case 'exists':
      return `${outcome.path} 已存在，没有覆盖。请换一个名称。`;
    case 'changed':
      return `${outcome.path} 在列出后已变化，没有操作。已重新列出，请核对后再试。`;
    case 'outsideWorkspace':
      return `${outcome.path} 不在当前工作目录内，没有操作。`;
    case 'refused':
      return `没有操作：${refusalText(outcome.reason)}`;
    case 'failed':
      return `操作失败：${fileProblemText(outcome.problem)}。已重新列出，树中显示磁盘上的实际情况。`;
  }
}

/** 磁盘事件：重新列出受影响的、正在显示的目录；重新同步时全部重新列出。 */
async function fileEvent(s: Session, event: FileWatchEvent) {
  const epoch = s.epoch;
  const { workspaceId, root, listings } = s.state;
  if (event.workspaceId !== workspaceId || root === undefined) return;
  const shown = Object.keys(listings);
  const touched =
    event.kind === 'resync'
      ? shown
      : shown.filter((dir) => event.paths.some((p) => touches(p, absolute(s.state, dir))));
  for (const dir of touched) {
    if (s.epoch !== epoch) return;
    await list(s, dir, epoch);
  }
}

/** 路径 `changed` 是否影响目录 `dir` 的列出：就是这个目录，或是它的直接子项。 */
function touches(changed: string, dir: string): boolean {
  return changed === dir || parentOf(changed) === dir;
}

/** 展开的树按显示顺序排成行。 */
export function treeRows(state: TreeState): Row[] {
  return state.workspaceId ? rowsOf(state, '', 0) : [];
}

const note = (key: string, depth: number, text: string, tone: Tone): Row => ({
  kind: 'note',
  key,
  depth,
  text,
  mark: '',
  tone,
  selected: false,
  expanded: undefined,
  busy: false,
});

const MARK: Record<TreeEntry['kind'], string> = { directory: '▸', file: ' ', link: '↪', other: '·' };

function entryRow(state: TreeState, entry: TreeEntry, depth: number): Row {
  const folder = entry.kind === 'directory';
  const expanded = folder ? state.expanded.includes(entry.path) : undefined;
  return {
    kind: 'entry',
    key: entry.path,
    path: entry.path,
    name: entry.name,
    text: entry.name,
    depth,
    entry,
    mark: expanded ? '▾' : MARK[entry.kind],
    tone: entry.ignored ? 'faint' : 'primary',
    expanded,
    selected: state.selected === entry.path,
    busy: state.busy.includes(entry.path),
  };
}

function rowsOf(state: TreeState, dir: string, depth: number): Row[] {
  const listing = state.listings[dir];
  if (!listing) return [];
  if (listing.kind === 'loading') return [note(`${dir}:loading`, depth, '正在读取…', 'active')];
  if (listing.kind === 'failed') return [note(`${dir}:failed`, depth, listing.text, 'err')];
  const rows = listing.entries.flatMap((entry) => {
    const row = entryRow(state, entry, depth);
    return row.expanded ? [row, ...rowsOf(state, entry.path, depth + 1)] : [row];
  });
  return [...rows, ...notes(listing, dir, depth)];
}

function notes(listing: Extract<Listing, { kind: 'listed' }>, dir: string, depth: number): Row[] {
  const out: Row[] = [];
  if (listing.total > listing.entries.length) {
    out.push(note(`${dir}:more`, depth, `只显示前 ${listing.entries.length} 项，共 ${listing.total} 项`, 'active'));
  }
  if (listing.unnamed > 0) {
    out.push(note(`${dir}:unnamed`, depth, `${listing.unnamed} 项的名称不是 UTF-8，未显示`, 'active'));
  }
  return out;
}

/** 最近一次完成的操作；没有时为空。 */
export const noticeText = (state: TreeState) => state.notice?.text ?? '';

/** 文件面板显示哪一页：没有可用的 Workspace 时只显示提示。 */
export function filesPanelView(state: TreeState, page: 'tree' | 'search') {
  const enabled = !!state.workspaceId;
  return { enabled, tree: enabled && page === 'tree', search: enabled && page === 'search' };
}

/** 文件面板跟随的 Workspace：目录此刻可用时的身份与根目录。 */
export function workspaceTarget(
  workspace: { workspace: { id: string; rootPath: string }; directory: { state: string } } | null | undefined,
): { id: string | undefined; root: string | undefined } {
  if (workspace?.directory.state !== 'available') return { id: undefined, root: undefined };
  return { id: workspace.workspace.id, root: workspace.workspace.rootPath };
}

const WHERE = (parent: string) => (parent ? `在 ${parent} 中` : '在根目录中');

export type DialogView = {
  title: string;
  text: string;
  confirm: string;
  /** 取消按钮：提示过 durio 正在修改时是「等待」。 */
  cancel: string;
  value: string;
  /** 删除是确认对话（alertdialog），没有名称输入。 */
  role: 'dialog' | 'alertdialog';
  input: boolean;
  problem: string;
};

/** 对话的标题、说明、按钮与没有成功的原因；提示过 durio 正在修改时，确认即仍执行、取消即等待。 */
export function dialogView(state: TreeState): DialogView | undefined {
  const view = kindView(state);
  const busy = state.dialog?.busy;
  if (!view || busy === undefined) return view;
  const text = `durio 正在修改此文件（${busy}）：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。`;
  return { ...view, text: view.text ? `${text}${view.text}` : text, confirm: '仍执行', cancel: '等待' };
}

function kindView(state: TreeState): DialogView | undefined {
  const dialog = state.dialog;
  if (!dialog) return undefined;
  const base = {
    text: '',
    value: '',
    cancel: '取消',
    role: 'dialog' as const,
    input: true,
    problem: dialog.problem ?? '',
  };
  switch (dialog.kind) {
    case 'createFile':
      return { ...base, title: `${WHERE(dialog.parent)}新建文件`, confirm: '新建' };
    case 'createDirectory':
      return { ...base, title: `${WHERE(dialog.parent)}新建文件夹`, confirm: '新建' };
    case 'rename':
      return { ...base, title: `重命名 ${dialog.entry.path}`, confirm: '重命名', value: dialog.entry.name };
    case 'delete': {
      const text = deleteText(dialog.unsaved);
      return {
        ...base,
        title: `删除 ${dialog.entry.path}？`,
        text,
        confirm: '移到废纸篓',
        role: 'alertdialog',
        input: false,
      };
    }
  }
}

function deleteText(unsaved: string[]): string {
  const base = '会移到废纸篓，可在访达中恢复；不会永久删除。';
  if (unsaved.length === 0) return base;
  return `${base}${unsaved.join('、')} 有未保存的修改：删除后内容仍保留在标签中，标为「已在磁盘删除」，可另存。`;
}
