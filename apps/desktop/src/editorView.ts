// 编辑器的展示规则与打开／保存流程（票 50）。文件内容、版本与保存结果全部来自宿主；
// 缓冲是否未保存只按 Monaco 模型的修订号与行尾判断。
import type {
  FileContent,
  FileProblem,
  FileRefusal,
  FileVersion,
  LineEnding,
  OpenFile,
  OpenedFile,
  ReadOnly,
  SaveFile,
  SaveOutcome,
  TextEncoding,
} from '@durio/protocol';
import type { Tone } from './runView.ts';
import { problemText } from './workspaceView.ts';

/** 同时打开的标签上限（票 23 默认值）。 */
export const MAX_TABS = 50;

/** 编辑缓冲此刻的内容：文本、行尾与模型修订号（撤销回到同一内容时修订号也回到原值）。 */
export type Snapshot = { text: string; eol: LineEnding; revision: number };
export type BufferMark = { revision: number; eol: LineEnding };
export type SaveAction = 'overwrite' | 'reload';
/** 最近一次没有成功的保存：说明、可选的操作，以及「覆盖」所依据的那个磁盘版本。 */
export type SaveProblem = { tone: Tone; text: string; actions: SaveAction[]; overwriteBase?: string };

export type Tab = {
  /** 真实路径：同一个文件只有一个标签。 */
  key: string;
  file: OpenedFile;
  /** 内容从磁盘替换（重新读取、以文本打开）时加一，组件据此重建模型。 */
  generation: number;
  /** 缓冲所依据的磁盘版本。 */
  base: FileVersion;
  /** 与 `base` 内容相同的缓冲状态；模型报告载入前为空。 */
  saved?: BufferMark;
  current?: BufferMark;
  saving: boolean;
  /** 本次打开后成功保存过。 */
  savedHere: boolean;
  problem?: SaveProblem;
};

export type Notice = { tone: Tone; text: string };
export type EditorState = { tabs: Tab[]; active?: string; opening: boolean; closing?: string; notice?: Notice };

export type EditorHost = {
  open: (path: string, asText: boolean) => Promise<OpenFile>;
  save: (request: SaveFile) => Promise<SaveOutcome>;
};

export function isDirty(tab: Tab): boolean {
  const { saved, current } = tab;
  return !!saved && !!current && (saved.revision !== current.revision || saved.eol !== current.eol);
}

function editable(tab: Tab): boolean {
  return tab.file.content.kind === 'text' && tab.file.content.readOnly === null;
}

const short = (version: FileVersion | string) => (typeof version === 'string' ? version : version.sha256).slice(0, 8);

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function fileProblemText(problem: FileProblem): string {
  switch (problem.kind) {
    case 'missing':
      return `文件不存在（${problem.detail}）`;
    case 'osDenied':
      return `macOS 拒绝访问（${problem.detail}）`;
    case 'permissionDenied':
      return `没有文件权限（${problem.detail}）`;
    case 'other':
      return `读写失败（${problem.detail}）`;
  }
}

export function refusalText(reason: FileRefusal): string {
  switch (reason.kind) {
    case 'noWorkspace':
      return '还没有打开文件夹。';
    case 'workspaceUnavailable':
      return `当前 Workspace 的目录不可用：${problemText(reason.problem)}`;
    case 'invalidPath':
      return '路径无效。';
    case 'controlData':
      return '这是 durio 应用数据区或系统凭证库中的文件，不打开也不读取。';
    case 'notAFile':
      return '这不是普通文件（可能是文件夹）。';
    case 'tooLarge':
      return `文件有 ${formatSize(reason.size)}，超过可打开的上限 ${formatSize(reason.limit)}，请用外部应用打开。`;
    case 'unreadable':
      return `${fileProblemText(reason.problem)}。`;
  }
}

export function readOnlyText(reason: ReadOnly): string {
  switch (reason.kind) {
    case 'outsideWorkspace':
      return '不在工作目录内';
    case 'undecodable':
      return '无法可靠解码，可用外部应用打开';
    case 'large':
      return { bytes: '超过 20 MB', lines: '超过 300,000 行', lineLength: '有超过 20,000 字符的行' }[reason.limit];
    case 'binary':
      return '二进制内容以文本显示';
  }
}

const KEPT = '你的修改仍在编辑器中，未写入磁盘。';

function writeFailedText(problem: FileProblem, disk: FileVersion | null, base: FileVersion): string {
  const cause = {
    missing: '写入时文件已不存在',
    osDenied: 'macOS 拒绝写入',
    permissionDenied: '没有写入权限',
    other: '写入未完成',
  }[problem.kind];
  const after =
    disk === null
      ? '之后也读不到磁盘上的文件。'
      : disk.sha256 === base.sha256
        ? '磁盘上仍是打开时的版本。'
        : `磁盘上现在是版本 ${short(disk)}，可能只写入了一部分。`;
  const hint = problem.kind === 'permissionDenied' ? '可在访达中检查文件权限后再保存。' : '';
  return `没有保存：${cause}（${problem.detail}）。${after}你的内容仍在编辑器中。${hint}`;
}

/** 一次没有成功的保存怎么说、可以怎么做。只有冲突提供覆盖与重新读取。 */
export function saveProblem(outcome: Exclude<SaveOutcome, { outcome: 'saved' }>, base: FileVersion): SaveProblem {
  const err = (text: string): SaveProblem => ({ tone: 'err', text, actions: [] });
  switch (outcome.outcome) {
    case 'conflict': {
      const { conflict } = outcome;
      if (conflict.kind === 'changed') {
        return {
          tone: 'err',
          text: `没有保存：磁盘上的文件已改变（打开时版本 ${short(base)}，现在 ${short(conflict.current)}）。${KEPT}可以用你的内容覆盖磁盘上的这个版本，或放弃修改、读取磁盘版本。`,
          actions: ['overwrite', 'reload'],
          overwriteBase: conflict.current.sha256,
        };
      }
      if (conflict.kind === 'deleted') return err(`没有保存：文件已在磁盘上删除或移走。${KEPT}`);
      return err(`没有保存：这个路径现在指向 ${conflict.now}，不再是打开时的文件。${KEPT}`);
    }
    case 'readOnly':
      return err(`没有保存：此文件此刻只能只读打开（${readOnlyText(outcome.reason)}）。${KEPT}`);
    case 'refused':
      return err(`没有保存：${refusalText(outcome.reason)}${KEPT}`);
    case 'writeFailed':
      return err(writeFailedText(outcome.problem, outcome.disk, base));
  }
}

const LOCAL_FEATURES = new Set(['typescript', 'javascript', 'json', 'css', 'scss', 'less', 'html']);

export type Language = { id: string; extensions?: string[]; filenames?: string[]; aliases?: string[] };

/** 按文件名找 Monaco 登记的语言；找不到为纯文本。 */
export function languageFor(path: string, languages: Language[]): { id: string; name: string } {
  const name = path.slice(path.lastIndexOf('/') + 1);
  const dot = name.lastIndexOf('.');
  const ext = dot >= 0 ? name.slice(dot).toLowerCase() : undefined;
  const found = languages.find(
    (l) => l.filenames?.includes(name) || (ext !== undefined && l.extensions?.includes(ext)),
  );
  return found ? { id: found.id, name: found.aliases?.[0] ?? found.id } : { id: 'plaintext', name: '纯文本' };
}

export type EditorMode = { language: string; readOnly: boolean; capability: string };

/** 编辑器以什么语言、是否只读打开，以及宣称的能力级别（票 22「语言能力分级」）。 */
export function editorMode(content: FileContent, language: string): EditorMode {
  const readOnly = content.kind !== 'text' || content.readOnly !== null;
  const reason = content.kind === 'text' ? content.readOnly?.kind : 'binary';
  if (reason === 'large') return { language: 'plaintext', readOnly, capability: '只读纯文本，不高亮、不补全' };
  if (reason === 'undecodable' || reason === 'binary') {
    return { language: 'plaintext', readOnly, capability: '只读纯文本' };
  }
  const capability = LOCAL_FEATURES.has(language)
    ? '编辑器本地补全与诊断'
    : language === 'plaintext'
      ? '无语言功能'
      : '仅高亮';
  return { language, readOnly, capability };
}

const ENCODING: Record<TextEncoding, string> = {
  utf8: 'UTF-8',
  utf8Bom: 'UTF-8 BOM',
  utf16LeBom: 'UTF-16 LE BOM',
  utf16BeBom: 'UTF-16 BE BOM',
};

function stateText(tab: Tab): string {
  const version = `磁盘版本 ${short(tab.base)}`;
  if (tab.saving) return `保存中… · 依据${version}`;
  if (isDirty(tab)) return `未保存 · 依据${version}`;
  return `${tab.savedHere ? '已保存 · ' : ''}${version} · ${formatSize(tab.base.size)}`;
}

function encodingText(content: Extract<FileContent, { kind: 'text' }>): string {
  if (content.encoding) return ENCODING[content.encoding];
  return content.readOnly?.kind === 'binary' ? '二进制内容（只读）' : '无法可靠解码（只读，可用外部应用打开）';
}

/** 状态栏：语言与能力级别、编码、行尾、磁盘版本与是否已保存，只读时附原因。只用于文本标签。 */
export function statusItems(tab: Tab, languageName: string, language: string): string[] {
  const { content } = tab.file;
  if (content.kind !== 'text') return [stateText(tab)];
  const mode = editorMode(content, language);
  const name = mode.language === language ? languageName : '纯文本';
  const encoding = encodingText(content);
  const eol = (tab.current?.eol ?? content.eol).toUpperCase();
  const items = [
    `${name} · ${mode.capability}`,
    encoding,
    content.mixedEol ? `${eol}（原文件混用行尾，保存时统一）` : eol,
    stateText(tab),
  ];
  return content.readOnly ? [...items, `只读：${readOnlyText(content.readOnly)}`] : items;
}

export type Marker = {
  severity: number;
  message: string;
  startLineNumber: number;
  startColumn: number;
  source: string | undefined;
  code: string | undefined;
};

const SEVERITY: Record<number, string> = { 8: '错误', 4: '警告', 2: '信息', 1: '提示' };

/** 问题面板中编辑器本地诊断一栏：来源标为「编辑器本地」，与验证命令的结果分开（票 22「问题面板」）。 */
export function problemsView(markers: Marker[]) {
  return {
    heading: '问题 · 编辑器本地诊断',
    note: '只来自当前缓冲与 Monaco 内建语言功能，不含项目类型检查；验证命令的问题结果不在此列。',
    items: markers.map((m, i) => ({
      key: String(i),
      severity: SEVERITY[m.severity] ?? '提示',
      where: `${m.startLineNumber}:${m.startColumn}`,
      message: m.message,
      source: m.source ? `编辑器本地 · ${[m.source, m.code].filter(Boolean).join(' ')}` : '编辑器本地',
    })),
  };
}

function fresh(file: OpenedFile, generation: number): Omit<Tab, 'key'> {
  return { file, generation, base: file.version, saving: false, savedHere: false };
}

/** 编辑器状态的唯一写入处：宿主替身或 Tauri 调用由 `host` 提供，每次变化交给 `render`。 */
type Session = { host: EditorHost; state: EditorState; render: (state: EditorState) => void };

function update(s: Session, change: Partial<EditorState>) {
  s.state = { ...s.state, ...change };
  s.render(s.state);
}

const find = (s: Session, key: string) => s.state.tabs.find((t) => t.key === key);

function patch(s: Session, key: string, change: Partial<Tab>) {
  update(s, { tabs: s.state.tabs.map((t) => (t.key === key ? { ...t, ...change } : t)) });
}

const fail = (s: Session, text: string) => update(s, { opening: false, notice: { tone: 'err', text } });

/** 向宿主读取文件；没有打开时给出原因并返回 undefined。 */
async function read(s: Session, path: string, asText: boolean): Promise<OpenedFile | undefined> {
  try {
    const outcome = await s.host.open(path, asText);
    if (outcome.outcome === 'opened') return outcome.file;
    fail(s, `没有打开 ${outcome.path ?? path}：${refusalText(outcome.reason)}`);
  } catch (error) {
    fail(s, `无法打开 ${path}：${String(error)}`);
  }
  return undefined;
}

async function openFile(s: Session, path: string, asText: boolean) {
  update(s, { opening: true, notice: undefined });
  const file = await read(s, path, asText);
  if (file) admit(s, file, asText);
}

/** 宿主读到的文件进入标签：已打开的只切换过去、不替换缓冲（二进制信息卡上的「以文本打开」除外）。 */
function admit(s: Session, file: OpenedFile, asText: boolean) {
  const existing = find(s, file.target);
  if (existing && asText && existing.file.content.kind === 'binary') {
    patch(s, file.target, fresh(file, existing.generation + 1));
  }
  if (existing) return update(s, { opening: false, active: file.target });
  if (s.state.tabs.length >= MAX_TABS) return fail(s, `最多同时打开 ${MAX_TABS} 个标签，请先关闭一些标签。`);
  update(s, { opening: false, tabs: [...s.state.tabs, { key: file.target, ...fresh(file, 1) }], active: file.target });
}

async function saveTab(s: Session, key: string, snapshot: Snapshot, base?: string): Promise<boolean> {
  const tab = find(s, key);
  if (!tab || !editable(tab) || tab.saving) return false;
  patch(s, key, { saving: true });
  const request: SaveFile = {
    path: tab.file.path,
    target: tab.file.target,
    base: base ?? tab.base.sha256,
    text: snapshot.text,
    eol: snapshot.eol,
  };
  const problem = await send(s, request, tab.base, snapshot.revision);
  if (problem) patch(s, key, { saving: false, problem });
  return !problem;
}

/** 把一次保存交给宿主；成功时记下依据的新版本与保存时的修订号，否则返回说明。 */
async function send(
  s: Session,
  request: SaveFile,
  base: FileVersion,
  revision: number,
): Promise<SaveProblem | undefined> {
  try {
    const outcome = await s.host.save(request);
    if (outcome.outcome !== 'saved') return saveProblem(outcome, base);
    const saved = { revision, eol: request.eol };
    patch(s, request.target, { saving: false, base: outcome.version, saved, savedHere: true, problem: undefined });
    return undefined;
  } catch (error) {
    return { tone: 'err', text: `没有保存：无法联系宿主（${String(error)}）。${KEPT}`, actions: [] };
  }
}

function removeTab(s: Session, key: string) {
  const index = s.state.tabs.findIndex((t) => t.key === key);
  const tabs = s.state.tabs.filter((t) => t.key !== key);
  const active = s.state.active === key ? tabs[Math.min(index, tabs.length - 1)]?.key : s.state.active;
  update(s, { tabs, active });
}

async function reloadTab(s: Session, key: string) {
  const tab = find(s, key);
  const file = tab && (await read(s, tab.file.path, false));
  if (!tab || !file) return;
  if (file.target !== key) return fail(s, `${tab.file.path} 现在指向 ${file.target}，没有替换这个标签的内容。`);
  patch(s, key, { ...fresh(file, tab.generation + 1), saved: undefined, current: undefined, problem: undefined });
  update(s, { opening: false });
}

function closeTab(s: Session, key: string) {
  const tab = find(s, key);
  if (tab && isDirty(tab)) update(s, { closing: key });
  else removeTab(s, key);
}

async function resolveClose(s: Session, choice: 'save' | 'discard' | 'cancel', snapshot: Snapshot) {
  const key = s.state.closing;
  update(s, { closing: undefined });
  if (!key || choice === 'cancel') return;
  if (choice === 'discard' || (await saveTab(s, key, snapshot))) removeTab(s, key);
}

function loaded(s: Session, key: string, generation: number, mark: BufferMark) {
  const tab = find(s, key);
  if (tab?.generation === generation && !tab.saved) patch(s, key, { saved: mark, current: mark });
}

/**
 * 编辑器的打开、保存与关闭。只有宿主报告 `saved` 时才更新缓冲依据的磁盘版本并记下保存时的修订号；
 * 冲突、拒绝、写入失败与宿主错误都保留缓冲与原依据，并给出说明。保存期间的编辑仍是未保存。
 */
export function followEditor(host: EditorHost, render: (state: EditorState) => void) {
  const s: Session = { host, render, state: { tabs: [], opening: false } };
  const save = (key: string, snapshot: Snapshot, base?: string) => saveTab(s, key, snapshot, base);
  return {
    open: (path: string, asText = false) => openFile(s, path, asText),
    /** 组件为某一代内容建好模型后报告其初始状态；这就是与依据版本相同的缓冲。 */
    loaded: (key: string, generation: number, mark: BufferMark) => loaded(s, key, generation, mark),
    edited: (key: string, revision: number, eol: LineEnding) =>
      find(s, key) && patch(s, key, { current: { revision, eol } }),
    save: (key: string, snapshot: Snapshot) => save(key, snapshot),
    /** 冲突后用户选择覆盖：以冲突时看到的磁盘版本为依据再保存。 */
    overwrite: async (key: string, snapshot: Snapshot) => {
      const base = find(s, key)?.problem?.overwriteBase;
      if (base) await save(key, snapshot, base);
    },
    /** 放弃缓冲，重新读取磁盘版本。 */
    reload: (key: string) => reloadTab(s, key),
    activate: (key: string) => update(s, { active: key }),
    /** 关闭标签；未保存时先询问（保存／不保存／取消）。 */
    close: (key: string) => closeTab(s, key),
    resolveClose: (choice: 'save' | 'discard' | 'cancel', snapshot: Snapshot) => resolveClose(s, choice, snapshot),
  };
}

export type Editor = ReturnType<typeof followEditor>;

const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** 标签栏：名称、是否当前、是否未保存，以及关闭按钮的可读标签。 */
export function tabsView(state: EditorState) {
  return state.tabs.map((tab) => ({
    key: tab.key,
    name: baseName(tab.key),
    selected: tab.key === state.active,
    dirty: isDirty(tab),
    closeLabel: `关闭 ${baseName(tab.key)}`,
  }));
}

/** 只读原因里需要外部应用的：不能可靠解码、超出可编辑上限、二进制以文本显示。 */
const EXTERNAL = new Set(['undecodable', 'large', 'binary']);

const textOf = (content: FileContent) => (content.kind === 'text' ? content : undefined);

/** 当前文件的标题行、状态栏与可做的操作。 */
export function headerView(tab: Tab, languages: Language[]) {
  const { file } = tab;
  return {
    title: file.inWorkspace ?? file.target,
    via: file.path === file.target ? '' : `（经链接 ${file.path} 打开）`,
    outside: file.inWorkspace === null,
    editable: editable(tab),
    nextEol: (tab.current?.eol === 'crlf' ? 'lf' : 'crlf') as LineEnding,
    external: EXTERNAL.has(textOf(file.content)?.readOnly?.kind ?? ''),
    status: statusOf(tab, languages),
    problem: tab.problem,
  };
}

function statusOf(tab: Tab, languages: Language[]): string[] {
  const language = languageFor(tab.key, languages);
  return textOf(tab.file.content) ? statusItems(tab, language.name, language.id) : [];
}

/** 图片预览或二进制信息卡（票 22「二进制与图片」）。 */
export function nonTextView(file: OpenedFile) {
  const image = file.content.kind === 'image' ? file.content : undefined;
  const size = `${formatSize(file.version.size)} · 磁盘版本 ${short(file.version)}`;
  return {
    preview: image && `data:${image.mime};base64,${image.data}`,
    message: image ? undefined : '二进制文件，不在编辑器中打开。',
    facts: `${image?.mime ?? '二进制'} · ${size}`,
    asText: !image,
  };
}

export type ModelSpec = { key: string; generation: number; text: string; eol: LineEnding; language: string };

/** 编辑器模型跟随标签：已有模型的代数与标签不同或标签不再是文本时释放，缺少的文本模型新建。 */
export function modelPlan(tabs: Tab[], existing: ReadonlyMap<string, number>, languages: Language[]) {
  const wanted = new Map(tabs.filter((t) => t.file.content.kind === 'text').map((t) => [t.key, t]));
  const dispose = [...existing].filter(([key, generation]) => wanted.get(key)?.generation !== generation);
  const create = [...wanted.values()]
    .filter((t) => existing.get(t.key) !== t.generation)
    .map((t) => spec(t, languages));
  return { dispose: dispose.map(([key]) => key), create };
}

function spec(tab: Tab, languages: Language[]): ModelSpec {
  const content = tab.file.content as Extract<FileContent, { kind: 'text' }>;
  const language = editorMode(content, languageFor(tab.key, languages).id).language;
  return { key: tab.key, generation: tab.generation, text: content.text, eol: content.eol, language };
}

/** 编辑器显示哪个标签、是否只读。没有文本标签时编辑器隐藏。 */
export function activeView(state: EditorState, languages: Language[]) {
  const tab = state.tabs.find((t) => t.key === state.active);
  const shown = tab?.file.content.kind === 'text';
  const mode = tab && editorMode(tab.file.content, languageFor(tab.key, languages).id);
  return {
    key: tab?.key ?? '',
    shown,
    readOnly: mode?.readOnly ?? true,
    ariaLabel: tab ? `编辑器：${tab.key}` : '编辑器',
  };
}
