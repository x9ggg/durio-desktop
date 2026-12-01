// 编辑器的展示规则与打开／保存流程（票 50）。文件内容、版本与保存结果全部来自宿主；
// 缓冲是否未保存只按 Monaco 模型的修订号与行尾判断。
import type {
  AttachmentRequest,
  BufferDraft,
  BufferGateEvent,
  BufferGateRequest,
  CheckFile,
  DiskState,
  EditorBufferProbe,
  EditorProbeAnswer,
  FileContent,
  FileWatchEvent,
  GateChoice,
  GateDecision,
  ProjectTab,
  ProjectTabLayout,
  ProjectView,
  ProjectWatchState,
  RecoveredDraft,
  QuitDiscard,
  SaveAs,
  SaveAsOutcome,
  SaveProjectTabs,
  WatchState,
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
export type Snapshot = { generation: number; text: string; eol: LineEnding; revision: number };
export type BufferMark = { revision: number; eol: LineEnding };
export type QuitBufferChoice = 'save' | 'discard';
type BufferVersion = BufferMark & { workspaceId: string | undefined; generation: number; file: OpenedFile };
type QuitBufferApproval = BufferVersion & { choice: QuitBufferChoice };
/** 发送一个任务；`decision` 是放行它的未保存门控决定（没有未保存缓冲时为 undefined）。 */
export type Send = (decision: string | undefined) => Promise<void>;
/** 未保存门控放行的操作：默认是发送任务；票 97 的切换分支沿用同一门控。 */
export type GatePurpose = 'switch';
/** 票 148 Q5 定向门控范围：只检查目标 Workspace 内与显式附带文件的脏缓冲，不拦无关兄弟 Workspace 的草稿。 */
export type SendGateScope = {
  targetWorkspaceId?: string;
  attachments?: AttachmentRequest[];
};
export type SaveAction = 'overwrite' | 'reload';
/** 最近一次没有成功的保存：说明、可选的操作，以及「覆盖」所依据的那个磁盘版本。 */
export type SaveProblem = { tone: Tone; text: string; actions: SaveAction[]; overwriteBase?: string };

export type Tab = {
  /** 真实路径：同一个文件只有一个标签。 */
  key: string;
  /** 打开／恢复这个缓冲的 Workspace；切换当前工作目录不改变草稿的归属。 */
  workspaceId: string | undefined;
  file: OpenedFile;
  /** 控制器内不重复的模型生命周期身份；打开、恢复与替换内容都分配新值。 */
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
  /** 票 51：磁盘此刻与依据版本不同（核对看到的事实，不说明写入者）。 */
  external?: External;
  /** 强制退出后从草稿恢复：直到保存或放弃前都是未保存。 */
  recovered?: boolean;
  /** 发送任务时选择了「只用磁盘版」：任务没有包含这个缓冲。 */
  diskOnly?: boolean;
  /** Host 已确认持久的草稿修订。 */
  drafted?: number;
  /** 最近一次已持久草稿对应的模型修订与行尾，避免重复无变化写入。 */
  draftedMark?: BufferMark;
  /** 票 52：文件在文件树中改名或移动，未保存的缓冲随标签带到新位置（模型重建）：直到保存或放弃前都是未保存。 */
  carried?: boolean;
};

/** 按项目隔离编辑器标签时的目标项目上下文（票 143）。 */
export type ProjectEditorTarget = {
  projectId: string;
  workspaceId: string | undefined;
  workspaceIds: string[];
};

/** 票 52：导航到文件中的位置（行、列从 1 开始）；`version` 是结果所依据的磁盘版本（搜索时读到的）。 */
export type Position = { line: number; column: number; version?: FileVersion };
/** 编辑器要把光标移到哪里；`seq` 每次导航递增，同一位置再次导航也会执行。 */
export type Reveal = { key: string; line: number; column: number; seq: number };
/** 票 52：文件树中的一次改名：前后的绝对路径与相对 Workspace 根目录的路径。 */
export type Move = { from: string; to: string; fromPath: string; toPath: string };

export type External =
  | { kind: 'changed'; disk: FileVersion }
  | { kind: 'deleted' }
  | { kind: 'retargeted'; now: string }
  | { kind: 'unreadable'; reason: FileRefusal };

export type SyncState =
  | { kind: 'idle' }
  | { kind: 'watching' }
  | { kind: 'resyncing' }
  | { kind: 'partial'; watching: number; unavailable: number; detail: string }
  | { kind: 'unavailable'; detail: string };

export type AnyWatchState = WatchState | ProjectWatchState;

export type Notice = { tone: Tone; text: string };
export type EditorState = {
  tabs: Tab[];
  active?: string;
  opening: boolean;
  closing?: string;
  notice?: Notice;
  projectId?: string;
  workspaceId?: string;
  sync?: SyncState;
  /** 票 146：多根监听时按 Workspace 隔离记录各自监听状态，任一根失败或 resync 不影响兄弟根。 */
  syncByWorkspace?: Record<string, SyncState>;
  comparing?: { key: string; disk: OpenedFile };
  savingAs?: { key: string; decision?: string; problem?: string };
  sendGate?: { problem?: string; purpose?: GatePurpose; scope?: SendGateScope };
  hostGate?: { request: BufferGateRequest; problem?: string };
  recovery?: { damaged: Array<{ target: string; detail: string; workspaceId?: string }>; error?: string };
  reveal?: Reveal;
  /** 本次退出中已明确处理的具体缓冲版本；不关闭标签或伪造磁盘状态。 */
  quit?: { id: string; choices: Record<string, QuitBufferApproval> };
};

export type EditorHost = {
  open: (path: string, asText: boolean, workspaceId?: string) => Promise<OpenFile>;
  save: (request: SaveFile) => Promise<SaveOutcome>;
  check: (files: CheckFile[]) => Promise<DiskState[]>;
  saveAs: (request: SaveAs) => Promise<SaveAsOutcome>;
  putDraft: (draft: BufferDraft) => Promise<number>;
  dropDraft: (workspaceId: string, target: string) => Promise<void>;
  recover: (workspaceId: string) => Promise<RecoveredDraft[]>;
  recordDecision: (decision: GateDecision) => Promise<string>;
  answerGate: (id: string, choice: GateChoice) => Promise<void>;
  answerProbe: (id: string, workspaceId: string, answer: EditorProbeAnswer) => Promise<void>;
  /** 原生 WebView 接入时先等待上一实例的在途写入；独立编辑器夹具没有跨实例宿主。 */
  waitForWrites?: () => Promise<void>;
  /** 票 143：按项目持久化与读回编辑器标签布局。 */
  saveProjectTabs?: (layout: SaveProjectTabs) => Promise<ProjectTabLayout>;
  loadProjectTabs?: (projectId: string) => Promise<ProjectTabLayout | null>;
};

/** 由当前标签集合构造发给宿主的按项目标签布局（去重、保持顺序；Workspace 外文件记 workspaceId 为 null）。 */
export function projectTabLayoutOf(
  projectId: string,
  tabs: Tab[],
  active: string | undefined,
  allowedWorkspaceIds?: ReadonlySet<string>,
): SaveProjectTabs {
  const seen = new Set<string>();
  const mapped: ProjectTab[] = [];
  for (const tab of tabs) {
    if (!tab.key.trim() || !tab.file.path.trim() || seen.has(tab.key)) continue;
    seen.add(tab.key);
    const workspaceId =
      tab.file.inWorkspace === null
        ? null
        : tab.workspaceId && (!allowedWorkspaceIds || allowedWorkspaceIds.has(tab.workspaceId))
          ? tab.workspaceId
          : null;
    mapped.push({ key: tab.key, path: tab.file.path, workspaceId });
  }
  const activeKey = active && seen.has(active) ? active : null;
  return { projectId, tabs: mapped, activeKey };
}

/** 从宿主 ProjectView 提取编辑器所需的项目与 Workspace 键。 */
export function projectEditorTarget(project: ProjectView | null | undefined): ProjectEditorTarget | undefined {
  if (!project) return undefined;
  const active = project.activeWorkspace ?? project.workspaces[0];
  return {
    projectId: project.project.id,
    workspaceId: active?.workspace.id,
    workspaceIds: project.workspaces.map((w) => w.workspace.id),
  };
}

export function isDirty(tab: Tab): boolean {
  const { saved, current } = tab;
  const edited = !!saved && !!current && (saved.revision !== current.revision || saved.eol !== current.eol);
  return edited || !!tab.recovered || !!tab.carried;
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
    case 'notRecorded':
      return `没能先登记这次写入，所以没有写入（${reason.detail}）。`;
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
  const withDiskOnly = tab.diskOnly && isDirty(tab) ? [...items, '已发送的任务只用了磁盘版本，未包含你的修改'] : items;
  return content.readOnly ? [...withDiskOnly, `只读：${readOnlyText(content.readOnly)}`] : withDiskOnly;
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

function fresh(s: Session, file: OpenedFile, workspaceId: string | undefined): Omit<Tab, 'key'> {
  return { file, generation: newGeneration(s), workspaceId, base: file.version, saving: false, savedHere: false };
}

function newGeneration(s: Session): number {
  return ++s.generation;
}

/** 编辑器状态的唯一写入处：宿主替身或 Tauri 调用由 `host` 提供，每次变化交给 `render`。 */
type Session = {
  probeSession: string;
  host: EditorHost;
  state: EditorState;
  render: (state: EditorState) => void;
  /** 一次 Workspace 选择的代数；离开再回来也不能采用上一次选择的迟到读取。 */
  workspaceEpoch: number;
  /** 已分配的模型身份；关闭标签或切换 Workspace 都不重置。 */
  generation: number;
  /** 同一文件的草稿写入与删除按受理顺序完成。 */
  drafts: Map<string, Promise<boolean>>;
  failedDrafts: Map<string, DraftOperation>;
  hostGates: Map<string, BufferGateRequest>;
  /** 真实目标与 Workspace 选择无关；undefined 表示 WebView 正在重新接入宿主。 */
  writeHolds: Map<Promise<void>, Set<string> | undefined>;
  writeChanged: () => void;
  saves: Map<string, Promise<Tab | undefined>>;
  /** 门控打开时等着发送的任务。 */
  pendingSend?: Send;
  /** 票 143：当前项目已登记的 Workspace 集合、是否发生过显式标签变更，以及按项目串行的布局写入与切换刷盘。 */
  projectWorkspaces: Set<string>;
  projectDirty: boolean;
  projectLayoutWrites: Map<string, Promise<void>>;
  projectFlushes: Map<string, Promise<void>>;
};

/** 用缓冲覆盖磁盘：依据是保存冲突时看到的磁盘版本，或外部修改时核对到的磁盘版本。 */
async function overwrite(s: Session, key: string, snapshot: Snapshot) {
  const base = overwriteBase(find(s, key));
  if (base) await saveTab(s, key, snapshot, base);
}

function overwriteBase(tab: Tab | undefined): string | undefined {
  const external = tab?.external?.kind === 'changed' ? tab.external.disk.sha256 : undefined;
  return tab?.problem?.overwriteBase ?? external;
}

/** 控制器状态的唯一写入方式：合并变化并交给渲染（编辑器与文件树共用）。 */
export function update<S>(s: { state: S; render: (state: S) => void }, change: Partial<S>) {
  s.state = { ...s.state, ...change };
  s.render(s.state);
}

const find = (s: Session, key: string) => s.state.tabs.find((t) => t.key === key);

/** 模型交回的事实只能用于创建它的那次内容生命周期。 */
function modelTab(s: Session, key: string, generation: number): Tab | undefined {
  const tab = find(s, key);
  return tab?.generation === generation ? tab : undefined;
}

/** 异步回包只属于受理时的缓冲；同路径的新标签、重新载入或改名后的内容都有独立身份。 */
function currentTab(s: Session, before: Tab): Tab | undefined {
  const now = find(s, before.key);
  return now?.workspaceId === before.workspaceId && now?.generation === before.generation && now?.file === before.file
    ? now
    : undefined;
}

function patch(s: Session, key: string, change: Partial<Tab>) {
  update(s, { tabs: s.state.tabs.map((t) => (t.key === key ? { ...t, ...change } : t)) });
}

const fail = (s: Session, text: string) => update(s, { opening: false, notice: { tone: 'err', text } });

/** 向宿主读取文件；没有打开时给出原因并返回 undefined。 */
async function read(s: Session, path: string, asText: boolean, workspaceId?: string): Promise<OpenedFile | undefined> {
  const epoch = s.workspaceEpoch;
  try {
    const outcome = await s.host.open(path, asText, workspaceId);
    if (epoch !== s.workspaceEpoch) return undefined;
    if (outcome.outcome === 'opened') return outcome.file;
    fail(s, `没有打开 ${outcome.path ?? path}：${refusalText(outcome.reason)}`);
  } catch (error) {
    if (epoch === s.workspaceEpoch) fail(s, `无法打开 ${path}：${String(error)}`);
  }
  return undefined;
}

function ownerWorkspaceOf(file: OpenedFile, fallback: string | undefined): string | undefined {
  return file.inWorkspace === null ? undefined : (file.workspaceId ?? fallback);
}

/** 打开文件；成为当前标签时返回其键，没有打开时返回 undefined（原因已写入说明）。 */
async function openFile(
  s: Session,
  path: string,
  asText: boolean,
  explicitWorkspaceId?: string,
): Promise<string | undefined> {
  const requestedWorkspaceId = explicitWorkspaceId ?? s.state.workspaceId;
  update(s, { opening: true, notice: undefined });
  const file = await read(s, path, asText, requestedWorkspaceId);
  return file && admit(s, file, asText, ownerWorkspaceOf(file, requestedWorkspaceId)) ? file.target : undefined;
}

/** 宿主读到的文件进入标签：已打开的只切换过去、不替换缓冲（二进制信息卡上的「以文本打开」除外）。 */
function admit(s: Session, file: OpenedFile, asText: boolean, workspaceId: string | undefined): boolean {
  const existing = find(s, file.target);
  if (existing && asText && existing.file.content.kind === 'binary') {
    patch(s, file.target, fresh(s, file, existing.workspaceId));
  }
  if (existing) {
    update(s, { opening: false, active: file.target });
    persistCurrentProjectTabs(s);
    return true;
  }
  if (s.state.tabs.length >= MAX_TABS) {
    fail(s, `最多同时打开 ${MAX_TABS} 个标签，请先关闭一些标签。`);
    return false;
  }
  update(s, {
    opening: false,
    tabs: [...s.state.tabs, { key: file.target, ...fresh(s, file, workspaceId) }],
    active: file.target,
  });
  persistCurrentProjectTabs(s);
  return true;
}

async function saveTab(
  s: Session,
  key: string,
  snapshot: Snapshot,
  base?: string,
  decision?: string,
): Promise<Tab | undefined> {
  const tab = modelTab(s, key, snapshot.generation);
  if (!tab || !editable(tab) || tab.saving) return undefined;
  if (!allowEditorSave(s, key)) return undefined;
  const saving = saveCurrent(s, tab, snapshot, base, decision);
  s.saves.set(key, saving);
  try {
    return await saving;
  } finally {
    if (s.saves.get(key) === saving) s.saves.delete(key);
  }
}

async function saveCurrent(s: Session, tab: Tab, snapshot: Snapshot, base?: string, decision?: string) {
  const { key } = tab;
  patch(s, key, { saving: true });
  const request = saveRequest(tab, snapshot, base, decision);
  const problem = await send(s, tab, request, snapshot.revision);
  if (!currentTab(s, tab)) return undefined;
  if (problem) {
    patch(s, key, { saving: false, problem });
    return undefined;
  }
  return completeSave(s, tab);
}

async function completeSave(s: Session, tab: Tab): Promise<Tab | undefined> {
  if (s.state.comparing?.key === tab.key) update(s, { comparing: undefined });
  return savedBuffer(s, tab);
}

/** 清理绑定受理时的模型；只有本次 verify 确实采用的新代可以延续实际保存成功。 */
async function savedBuffer(s: Session, tab: Tab): Promise<Tab | undefined> {
  const current = currentTab(s, tab);
  if (!current) return undefined;
  if (!isDirty(current) && !(await forgetTab(s, current))) return undefined;
  if (!currentTab(s, tab)) return undefined;
  for (const after of await verify(s, [tab.key])) return currentTab(s, after);
  return currentTab(s, tab);
}

function saveRequest(tab: Tab, snapshot: Snapshot, base?: string, decision?: string): SaveFile {
  return {
    ...(tab.workspaceId !== undefined ? { workspaceId: tab.workspaceId } : {}),
    path: tab.file.path,
    target: tab.file.target,
    base: base ?? tab.base.sha256,
    text: snapshot.text,
    eol: snapshot.eol,
    decision: decision ?? null,
  };
}

/** 把一次保存交给宿主；成功时记下依据的新版本与保存时的修订号，否则返回说明。 */
async function send(s: Session, tab: Tab, request: SaveFile, revision: number): Promise<SaveProblem | undefined> {
  try {
    const outcome = await s.host.save(request);
    if (outcome.outcome !== 'saved') return saveProblem(outcome, tab.base);
    if (!currentTab(s, tab)) return undefined;
    const saved = { revision, eol: request.eol };
    patch(s, request.target, {
      ...CLEARED,
      saving: false,
      base: outcome.version,
      saved,
      savedHere: true,
      problem: undefined,
    });
    return undefined;
  } catch (error) {
    return { tone: 'err', text: `没有保存：无法联系宿主（${String(error)}）。${KEPT}`, actions: [] };
  }
}

/** 缓冲与磁盘重新一致后不再成立的标记。 */
const CLEARED = { external: undefined, recovered: undefined, diskOnly: undefined, carried: undefined } as const;

function removeTab(s: Session, key: string) {
  void forget(s, key);
  const index = s.state.tabs.findIndex((t) => t.key === key);
  const tabs = s.state.tabs.filter((t) => t.key !== key);
  const active = s.state.active === key ? tabs[Math.min(index, tabs.length - 1)]?.key : s.state.active;
  update(s, { tabs, active });
  persistCurrentProjectTabs(s);
}

async function reloadTab(s: Session, key: string): Promise<Tab | undefined> {
  const tab = find(s, key);
  const file = tab && (await read(s, tab.file.path, false, tab.workspaceId));
  if (!tab || !file || !currentTab(s, tab)) return undefined;
  if (file.target !== key) {
    fail(s, `${tab.file.path} 现在指向 ${file.target}，没有替换这个标签的内容。`);
    return undefined;
  }
  const nextWorkspaceId = ownerWorkspaceOf(file, tab.workspaceId);
  const ownershipChanged = nextWorkspaceId !== tab.workspaceId;
  if (ownershipChanged && nextWorkspaceId !== undefined) {
    s.projectWorkspaces.add(nextWorkspaceId);
  }
  patch(s, key, {
    ...fresh(s, file, nextWorkspaceId),
    ...CLEARED,
    saved: undefined,
    current: undefined,
    problem: undefined,
  });
  update(s, { opening: false, comparing: s.state.comparing?.key === key ? undefined : s.state.comparing });
  if (ownershipChanged) persistCurrentProjectTabs(s);
  const replacement = find(s, key)!;
  await forget(s, key);
  return currentTab(s, replacement);
}

/**
 * 票 157：全局替换／撤销写盘后刷新已打开的干净标签：
 * - 若调用前已脏，绝不覆写内存编辑，仅标记外部版本变化；
 * - 若调用前干净、但在异步读取期间用户键入变脏，再次核对 `isDirty(latest)` 后保留内存编辑并标出磁盘版本冲突。
 */
async function refreshReplaced(
  s: Session,
  targets: ReadonlyArray<{ target: string; version?: FileVersion }>,
): Promise<{ refreshed: string[]; conflicted: string[] }> {
  const refreshed: string[] = [];
  const conflicted: string[] = [];
  for (const item of targets) {
    const tab = find(s, item.target);
    if (!tab) continue;
    if (isDirty(tab)) {
      if (item.version && tab.base.sha256 !== item.version.sha256) {
        patch(s, item.target, { external: { kind: 'changed', disk: item.version } });
        update(s, {
          notice: {
            tone: 'active',
            text: `${tab.file.path} 存在未保存编辑，已保留内存修改并标出磁盘版本冲突。`,
          },
        });
      }
      conflicted.push(item.target);
      continue;
    }
    const snapshotGen = tab.generation;
    const file = await read(s, tab.file.path, false, tab.workspaceId);
    const latest = find(s, item.target);
    if (!latest || latest.generation !== snapshotGen || !file) continue;
    if (file.target !== item.target) {
      fail(s, `${tab.file.path} 现在指向 ${file.target}，没有替换这个标签的内容。`);
      conflicted.push(item.target);
      continue;
    }
    if (isDirty(latest)) {
      patch(s, item.target, { external: { kind: 'changed', disk: file.version } });
      update(s, {
        notice: {
          tone: 'active',
          text: `${latest.file.path} 在刷新期间已产生未保存编辑，已保留内存修改并标出磁盘版本冲突。`,
        },
      });
      conflicted.push(item.target);
      continue;
    }
    const nextWorkspaceId = ownerWorkspaceOf(file, latest.workspaceId);
    const ownershipChanged = nextWorkspaceId !== latest.workspaceId;
    if (ownershipChanged && nextWorkspaceId !== undefined) {
      s.projectWorkspaces.add(nextWorkspaceId);
    }
    patch(s, item.target, {
      ...fresh(s, file, nextWorkspaceId),
      ...CLEARED,
      saved: undefined,
      current: undefined,
      problem: undefined,
    });
    update(s, {
      opening: false,
      comparing: s.state.comparing?.key === item.target ? undefined : s.state.comparing,
    });
    if (ownershipChanged) persistCurrentProjectTabs(s);
    await forget(s, item.target);
    refreshed.push(item.target);
  }
  return { refreshed, conflicted };
}

function closeTab(s: Session, key: string) {
  const tab = find(s, key);
  if (tab && isDirty(tab)) update(s, { closing: key });
  else removeTab(s, key);
}

async function resolveClose(s: Session, choice: 'save' | 'discard' | 'cancel', snapshot: Snapshot) {
  const key = s.state.closing;
  if (!key || choice === 'cancel') return update(s, { closing: undefined });
  const tab = modelTab(s, key, snapshot.generation);
  if (!tab) return;
  update(s, { closing: undefined });
  const version = bufferVersion(tab, snapshot);
  const saved = choice === 'save' ? await saveTab(s, key, snapshot) : undefined;
  const handled = choice === 'save' ? !!saved : await forgetTab(s, tab);
  if (handled) finishClose(s, key, version, saved);
}

function finishClose(s: Session, key: string, version: BufferVersion, saved: Tab | undefined) {
  const current = find(s, key);
  if (!current) return;
  const verified = saved && currentTab(s, saved);
  const cleanSaved = verified && !isDirty(verified) && verified.current === saved.current;
  if (sameBufferVersion(current, version) || cleanSaved) removeTab(s, key);
  else if (isDirty(current)) update(s, { closing: key });
  else update(s, { notice: { tone: 'active', text: '关闭等待期间文件内容已重新读取，已保留当前标签。' } });
}

function loaded(s: Session, key: string, generation: number, mark: BufferMark) {
  const tab = modelTab(s, key, generation);
  if (tab && !tab.saved) {
    patch(s, key, {
      saved: mark,
      current: mark,
      ...(tab.drafted !== undefined && !tab.draftedMark ? { draftedMark: mark } : {}),
    });
  }
}

/**
 * 编辑器的打开、保存与关闭。只有宿主报告 `saved` 时才更新缓冲依据的磁盘版本并记下保存时的修订号；
 * 冲突、拒绝、写入失败与宿主错误都保留缓冲与原依据，并给出说明。保存期间的编辑仍是未保存。
 */
export function followEditor(host: EditorHost, render: (state: EditorState) => void) {
  const s: Session = {
    host,
    probeSession: globalThis.crypto.getRandomValues(new Uint32Array(4)).join('-'),
    render,
    state: { tabs: [], opening: false },
    workspaceEpoch: 0,
    generation: 0,
    drafts: new Map(),
    failedDrafts: new Map(),
    hostGates: new Map(),
    writeHolds: new Map(),
    writeChanged: () => {},
    saves: new Map(),
    projectWorkspaces: new Set(),
    projectDirty: false,
    projectLayoutWrites: new Map(),
    projectFlushes: new Map(),
  };
  const connected = host.waitForWrites && protectWrites(s);
  const save = async (key: string, snapshot: Snapshot, base?: string) => !!(await saveTab(s, key, snapshot, base));
  return {
    open: async (path: string, asText = false, workspaceId?: string) =>
      void (await openFile(s, path, asText, workspaceId)),
    /** 组件为某一代内容建好模型后报告其初始状态；这就是与依据版本相同的缓冲。 */
    loaded: (key: string, generation: number, mark: BufferMark) => loaded(s, key, generation, mark),
    edited: (key: string, generation: number, mark: BufferMark) =>
      modelTab(s, key, generation) && patch(s, key, { current: mark }),
    save: (key: string, snapshot: Snapshot) => save(key, snapshot),
    /** 冲突后用户选择覆盖：以冲突时看到的磁盘版本为依据再保存。 */
    overwrite: (key: string, snapshot: Snapshot) => overwrite(s, key, snapshot),
    /** 放弃缓冲，重新读取磁盘版本。 */
    reload: async (key: string) => !!(await reloadTab(s, key)),
    /** 票 157：全局替换／撤销写盘后刷新干净标签；刷新窗口内变脏则保留内存编辑并标出冲突。 */
    refreshReplaced: (targets: ReadonlyArray<{ target: string; version?: FileVersion }>) => refreshReplaced(s, targets),
    activate: (key: string) => {
      update(s, { active: key });
      persistCurrentProjectTabs(s);
    },
    /** 关闭标签；未保存时先询问（保存／不保存／取消）。 */
    close: (key: string) => closeTab(s, key),
    resolveClose: (choice: 'save' | 'discard' | 'cancel', snapshot: Snapshot) => resolveClose(s, choice, snapshot),
    attach: (workspaceId: string) => attach(s, workspaceId),
    /** 当前 Workspace（或其目录可用性）变化：恢复它留下的草稿，再让宿主的监听跟上。 */
    workspaceChanged: (workspaceId: string | undefined, watch: () => Promise<AnyWatchState>) =>
      workspaceChanged(s, workspaceId, watch),
    /** 票 143／146：按 project_id 隔离并持久化编辑器标签与草稿，并监听全部可用 Workspace。 */
    projectChanged: (
      target: ProjectEditorTarget | undefined,
      watch: () => Promise<AnyWatchState>,
      snapshot?: (key: string) => Snapshot,
    ) => projectChanged(s, target, watch, snapshot),
    /** 发送任务（票 51／148 Q5）：只核对目标 Workspace 与显式附件的脏缓冲；没有时直接发送，否则等门控选择。 */
    send: (go: Send, purpose?: GatePurpose, scope?: SendGateScope) => sendTask(s, go, purpose, scope),
    /** 票 97：Git 切换等面板操作完成后，按真实读取核对全部打开的标签。 */
    recheck: async () =>
      void (await verify(
        s,
        s.state.tabs.map((t) => t.key),
      )),
    watchState: (state: AnyWatchState) => applyWatchState(s, state),
    /** 文件监听的信号：变化的路径只是线索，按真实读取核对；重新同步时核对全部打开的标签。 */
    fileEvent: (event: FileWatchEvent) => fileEvent(s, event),
    /** 读取磁盘版本，与缓冲并排比较；缓冲保留。 */
    compare: (key: string) => compare(s, key),
    closeCompare: () => update(s, { comparing: undefined }),
    /** 已在磁盘删除的文件：用标签内容在原位置重新创建（不覆盖期间出现的同名文件）。 */
    recreate: (key: string, snapshot: Snapshot) => saveAsAt(s, key, find(s, key)?.file.path ?? '', snapshot),
    startSaveAs: (key: string) => update(s, { savingAs: { key } }),
    cancelSaveAs: () => update(s, { savingAs: undefined }),
    saveAs: (path: string, snapshot: Snapshot) => saveAsFrom(s, path, snapshot),
    /** 缓冲变化后：未保存时保存草稿（强制退出后恢复用），已与磁盘一致时删除草稿。 */
    persist: (key: string, snapshot: Snapshot) => persist(s, key, snapshot),
    beginQuit: (id: string) => {
      if (s.state.quit?.id !== id) update(s, { quit: { id, choices: {} } });
    },
    cancelQuit: () => update(s, { quit: undefined }),
    chooseQuit: (id: string, key: string, choice: QuitBufferChoice, snapshot: Snapshot) =>
      chooseQuit(s, id, key, choice, snapshot),
    prepareQuit: (id: string, snapshot: (key: string) => Snapshot) => prepareQuit(s, id, snapshot),
    quitDiscards: (id: string, snapshot: (key: string) => Snapshot) => quitDiscards(s, id, snapshot),
    discardDraft: (target: string, workspaceId?: string) => discardDraft(s, target, workspaceId),
    /** 发送任务前：没有未保存缓冲时返回 true；否则打开门控等用户选择。 */
    askSend: () => askSend(s),
    /** 门控的选择；返回是否可以发送。 */
    resolveSend: (choice: 'save' | 'diskOnly' | 'cancel', snapshot: (key: string) => Snapshot) =>
      chooseSend(s, choice, snapshot),
    /** 门控里对某个文件选择另存为：先记下决定，再打开另存为。 */
    gateSaveAs: (key: string) => gateSaveAs(s, key),
    gateEvent: (event: BufferGateEvent) => gateEvent(s, event),
    synchronizeWrites: () => connected && releaseAfterSync(s, connected),
    onWriteProtectionChange: (changed: () => void) => {
      s.writeChanged = changed;
    },
    writeProtected: (key: string) => writeProtected(s, key),
    afterWriteProtection: <T>(targets: ReadonlySet<string>, work: (waited: boolean) => T) =>
      afterEditorWrites(s, (key) => targets.has(key), work),
    resolveHostGate: (choice: HostWriteChoice, snapshot: (key: string) => Snapshot) =>
      resolveHostGate(s, choice, snapshot),
    /** 票 52／146：从文件树、快速打开或搜索结果打开文件（携带目标 workspaceId），有位置时定位；已打开的标签先重新核对磁盘。 */
    navigate: (path: string, at?: Position, workspaceId?: string) => navigate(s, path, at, workspaceId),
    /** 票 52：文件树中改名后，打开的标签跟到新位置，未保存的缓冲保留。 */
    moved: (move: Move, snapshot: (key: string) => Snapshot) => moved(s, move, snapshot),
    /** 票 52：文件树中删除（移到废纸篓）后，核对这个位置及其下打开的标签；内容保留在标签中。 */
    removed: (absolute: string) => removed(s, absolute),
  };
}

/** 逐文件处理退出选择，保持标签与真实缓冲，直到 Host 最终结束。 */
async function chooseQuit(
  s: Session,
  id: string,
  key: string,
  choice: QuitBufferChoice,
  snapshot: Snapshot,
): Promise<boolean> {
  const tab = find(s, key);
  if (!activeQuit(s, id) || !tab) return false;
  const approval = { ...bufferVersion(tab, snapshot), choice };
  if (!sameBufferVersion(tab, approval)) return false;
  // 不保存只是本轮退出的选择；还能取消时保留已经持久化的草稿。
  if (choice === 'save' && !(await saveTab(s, key, snapshot))) return false;
  const quit = s.state.quit;
  if (quit?.id !== id) return false;
  if (!sameBufferVersion(find(s, key), approval)) return false;
  update(s, { quit: { id, choices: { ...quit.choices, [key]: approval } } });
  return true;
}

const activeQuit = (s: Session, id: string) => s.state.quit?.id === id;

function sameBufferVersion(tab: Tab | undefined, approval: BufferVersion): boolean {
  return (
    tab?.workspaceId === approval.workspaceId &&
    tab?.generation === approval.generation &&
    tab.file === approval.file &&
    tab.current?.revision === approval.revision &&
    tab.current?.eol === approval.eol
  );
}

function bufferVersion(tab: Tab, snapshot: Snapshot): BufferVersion {
  return {
    workspaceId: tab.workspaceId,
    generation: snapshot.generation,
    file: tab.file,
    revision: snapshot.revision,
    eol: snapshot.eol,
  };
}

/** 最后确认屏障在未就绪时拒绝退出；草稿与各文件的实际完成由这里汇总。 */
async function prepareQuit(s: Session, id: string, snapshot: (key: string) => Snapshot): Promise<boolean> {
  if (!quitBuffersCurrent(s, id, snapshot)) return false;
  if (!(await persistQuitDrafts(s, snapshot))) return false;
  return (await settleDrafts(s)) && quitBuffersCurrent(s, id, snapshot);
}

async function persistQuitDrafts(s: Session, snapshot: (key: string) => Snapshot): Promise<boolean> {
  for (const tab of s.state.tabs.filter(editable)) {
    if (quitChoice(s.state, tab) === 'discard') continue;
    if (!(await persist(s, tab.key, snapshot(tab.key)))) return false;
  }
  return true;
}

/** 最终命令送出时再次核对模型；只有 Host 能在本轮确实退出时删除这些草稿。 */
function quitDiscards(s: Session, id: string, snapshot: (key: string) => Snapshot): QuitDiscard[] | undefined {
  if (!quitBuffersCurrent(s, id, snapshot)) return undefined;
  return s.state.tabs.flatMap((tab) =>
    tab.workspaceId && quitChoice(s.state, tab) === 'discard'
      ? [{ workspaceId: tab.workspaceId, target: tab.key, revision: tab.drafted ?? null }]
      : [],
  );
}

function quitBuffersCurrent(s: Session, id: string, snapshot: (key: string) => Snapshot): boolean {
  const quit = s.state.quit;
  if (quit?.id !== id) return false;
  return s.state.tabs.filter(editable).every((tab) => {
    const current = snapshot(tab.key);
    if (tab.saving || !sameBufferVersion(tab, bufferVersion(tab, current))) return false;
    if (!isDirty(tab)) return true;
    return quitChoice(s.state, tab) !== undefined;
  });
}

/** 只展示仍适用于当前模型、修订与文件身份的退出选择。 */
export function quitChoice(state: EditorState, tab: Tab): QuitBufferChoice | undefined {
  const approval = state.quit?.choices[tab.key];
  return approval && sameBufferVersion(tab, approval) ? approval.choice : undefined;
}

// —— 票 52：文件树与搜索的导航、改名与删除 ——

async function navigate(s: Session, path: string, at: Position | undefined, workspaceId?: string) {
  const before = new Set(s.state.tabs.map((t) => t.key));
  const key = await openFile(s, path, false, workspaceId);
  if (!key) return;
  if (before.has(key)) await verify(s, [key]);
  if (!at) return;
  const seq = (s.state.reveal?.seq ?? 0) + 1;
  const warning = drift(find(s, key), at);
  update(s, { reveal: { key, line: at.line, column: at.column, seq }, ...(warning && { notice: warning }) });
}

/** 结果所依据的版本与标签此刻不同（磁盘已变或缓冲未保存）时的提醒。 */
function drift(tab: Tab | undefined, at: Position): Notice | undefined {
  if (!tab || !at.version) return undefined;
  const name = shownName(tab);
  if (isDirty(tab)) return { tone: 'active', text: `${name} 有未保存的修改，与搜索时的磁盘版本不同，位置可能不准确。` };
  if (tab.base.sha256 === at.version.sha256) return undefined;
  return {
    tone: 'active',
    text: `${name} 在搜索后已改变（搜索时版本 ${short(at.version)}，现在 ${short(tab.base)}），位置可能不准确。`,
  };
}

/** 改名前的路径 `path` 在改名后的位置；不在改名范围内时为 undefined。 */
function follow(path: string, from: string, to: string): string | undefined {
  if (path === from) return to;
  return path.startsWith(`${from}/`) ? `${to}${path.slice(from.length)}` : undefined;
}

async function moved(s: Session, move: Move, snapshot: (key: string) => Snapshot) {
  return afterEditorWrites(
    s,
    (key) => within(key, move.from) || within(key, move.to),
    () => moveTabs(s, move, snapshot),
  );
}

async function moveTabs(s: Session, move: Move, snapshot: (key: string) => Snapshot) {
  const carried = s.state.tabs.flatMap((tab) => carryMove(s, tab, move, snapshot));
  const replaced = new Map(carried.map((c) => [c.before.key, c.after]));
  const rekey = (key: string | undefined) => (key && replaced.get(key)?.key) ?? key;
  const comparing = s.state.comparing && replaced.has(s.state.comparing.key) ? undefined : s.state.comparing;
  update(s, {
    tabs: s.state.tabs.map((t) => replaced.get(t.key) ?? t),
    active: rekey(s.state.active),
    closing: rekey(s.state.closing),
    comparing,
  });
  if (carried.length > 0) persistCurrentProjectTabs(s);
  await Promise.all(carried.map(({ before, after, buffer }) => redraft(s, before, after, buffer)));
  await verify(
    s,
    carried.map((c) => c.after.key),
  );
}

/** 只搬运这个标签自己的模型内容；模型同步尚未完成时保留原标签，避免带入旧实例文本。 */
function carryMove(s: Session, tab: Tab, move: Move, snapshot: (key: string) => Snapshot) {
  const key = follow(tab.key, move.from, move.to);
  if (!key) return [];
  const buffer = snapshot(tab.key);
  if (tab.file.content.kind === 'text' && !modelTab(s, tab.key, buffer.generation)) {
    fail(s, '标签内容已变化，改名后的缓冲仍保留在原标签中；请重新核对。');
    return [];
  }
  return [{ before: tab, after: carry(s, tab, key, move, buffer), buffer }];
}

/** 标签换到新位置：模型按新名称重建；未保存的缓冲作为内容带过去，依据的磁盘版本不变。 */
function carry(s: Session, tab: Tab, key: string, move: Move, buffer: Snapshot): Tab {
  const dirty = isDirty(tab);
  const { content, inWorkspace, path } = tab.file;
  const file: OpenedFile = {
    ...tab.file,
    path: follow(path, move.from, move.to) ?? path,
    target: key,
    inWorkspace: inWorkspace === null ? null : (follow(inWorkspace, move.fromPath, move.toPath) ?? inWorkspace),
    content: dirty && content.kind === 'text' ? { ...content, text: buffer.text, eol: buffer.eol } : content,
  };
  const generation = newGeneration(s);
  return {
    ...tab,
    key,
    file,
    generation,
    saved: undefined,
    current: undefined,
    carried: dirty || undefined,
    drafted: undefined,
  };
}

/** 草稿跟到新位置：删掉旧路径下的草稿，未保存的缓冲在新路径下再存一份。 */
function redraft(s: Session, before: Tab, after: Tab, buffer: Snapshot) {
  const carried = { ...buffer, generation: after.generation };
  const dropped = forgetTab(s, before);
  const needed = draftNeeded(s, after);
  // 受理时就占住目标路径的顺序，不能让等待旧删除的 continuation 越过新编辑或明确放弃。
  return draftTask(s, after, async () => {
    await dropped;
    return currentTab(s, after) ? persistNow(s, after, carried, needed) : true;
  });
}

async function removed(s: Session, absolute: string) {
  const keys = s.state.tabs.filter((t) => follow(t.key, absolute, absolute)).map((t) => t.key);
  await verify(s, keys);
}

/** 这个位置及其下有未保存修改的标签名称（删除前的确认用）。 */
export function unsavedUnder(state: EditorState, absolute: string): string[] {
  return unsavedTabs(state)
    .filter((t) => follow(t.key, absolute, absolute))
    .map(shownName);
}

export type ExternalAction = 'compare' | 'replace' | 'saveAs' | 'recreate';

/** 外部修改／删除的提示与可做的操作（票 22「外部修改」）。没有时为 undefined。事件与核对不证明写入者。 */
export function externalView(tab: Tab): { text: string; actions: ExternalAction[] } | undefined {
  const external = tab.external;
  if (!external) return undefined;
  const name = baseName(tab.key);
  const kept = isDirty(tab) ? KEPT : '标签中的内容仍保留。';
  switch (external.kind) {
    case 'changed':
      return {
        text: `磁盘上的 ${name} 已改变（依据版本 ${short(tab.base)}，现在 ${short(external.disk)}；来源未知，可能是外部程序、命令或 Agent）。${kept}可以比较两边、用磁盘版本替换，或另存为新文件。`,
        actions: ['compare', 'replace', 'saveAs'],
      };
    case 'deleted':
      return { text: `${name} 已在磁盘删除。${kept}可以在原位置重新创建，或另存为。`, actions: ['recreate', 'saveAs'] };
    case 'retargeted':
      return { text: `${name} 的路径现在指向 ${external.now}，不再是打开时的文件。${kept}`, actions: ['saveAs'] };
    case 'unreadable':
      return { text: `此刻读不到磁盘上的 ${name}：${refusalText(external.reason)}${kept}`, actions: ['saveAs'] };
  }
}

/** 编辑器说明行：没有说明时为空文本。 */
export function noticeView(notice: Notice | undefined): Notice {
  return notice ?? { tone: 'ok', text: '' };
}

/** 监听状态行。 */
export function syncView(sync: SyncState | undefined): { text: string; tone: Tone } {
  switch (sync?.kind) {
    case 'watching':
      return { text: '外部修改监听中', tone: 'ok' };
    case 'resyncing':
      return { text: '正在重新同步：监听可能漏掉了变化，正在逐一核对打开的文件…', tone: 'active' };
    case 'partial':
      return {
        text: `外部修改监听中（${sync.watching} 个工作目录监听中，${sync.unavailable} 个不可用：${sync.detail}）`,
        tone: 'active',
      };
    case 'unavailable':
      return {
        text: `外部修改监听不可用（${sync.detail}）：只在保存和重新同步时发现外部修改。`,
        tone: 'err',
      };
    default:
      return { text: '', tone: 'ok' };
  }
}

const shownName = (tab: Tab) => tab.file.inWorkspace ?? tab.key;

const GATE_TEXT = {
  task: {
    text: '这些文件有未保存的修改。任务只会读到磁盘上的版本：',
    choices: { cancel: '取消', diskOnly: '只用磁盘版发送', save: '全部保存后发送' },
  },
  switch: {
    text: '这些文件有未保存的修改。切换分支按磁盘版本进行，保留的修改在切换后与新内容并列为冲突：',
    choices: { cancel: '取消', diskOnly: '保留未保存修改并切换', save: '全部保存后切换' },
  },
};

/** 未保存门控：列出的文件、说明与三个选择；只在门控为 `purpose` 打开时显示。 */
export function sendGateView(state: EditorState, purpose?: GatePurpose) {
  if (!state.sendGate || state.sendGate.purpose !== purpose) return undefined;
  const files = unsavedForSendGate(state, state.sendGate.scope).map((t) => ({ key: t.key, name: shownName(t) }));
  return { files, problem: state.sendGate.problem, ...GATE_TEXT[purpose ?? 'task'] };
}

/** 并排比较：比较的标签与磁盘上的文本。 */
export function compareView(state: EditorState): { key: string; text: string } | undefined {
  const comparing = state.comparing;
  if (!comparing) return undefined;
  return { key: comparing.key, text: textOf(comparing.disk.content)?.text ?? '' };
}

/** 当前 Workspace 的身份与目录状态：任一变化都要重新恢复与监听。 */
export function workspaceKey(
  workspace: { workspace: { id: string }; directory: { state: string } } | null | undefined,
) {
  return { id: workspace?.workspace.id, directory: workspace?.directory.state ?? '' };
}

/** 宿主写入前的未保存门控。 */
export function hostGateView(state: EditorState): { files: string[]; run: string; problem?: string } | undefined {
  const gate = state.hostGate;
  if (!gate) return undefined;
  const { request } = gate;
  const name = (target: string) => {
    const tab = state.tabs.find((t) => t.key === target);
    return tab ? shownName(tab) : target;
  };
  return {
    files: request.files.map((f) => name(f.target)),
    run: request.runId ? `Run ${request.runId.slice(0, 8)}` : 'durio',
    problem: gate.problem,
  };
}

/** 恢复时损坏的材料与读取失败。 */
export function recoveryView(state: EditorState): {
  shown: boolean;
  items: Array<{ target: string; text: string; workspaceId?: string }>;
  error?: string;
} {
  const recovery = state.recovery;
  const items = (recovery?.damaged ?? []).map((d) => ({
    target: d.target,
    text: `${baseName(d.target)}：上次未保存的内容已损坏，未恢复（${d.detail}）。磁盘上的文件没有改动。`,
    ...(d.workspaceId !== undefined ? { workspaceId: d.workspaceId } : {}),
  }));
  return { shown: !!recovery?.error || items.length > 0, items, error: recovery?.error };
}

/** 另存为没有成功时的说明。 */
export function saveAsProblem(outcome: Exclude<SaveAsOutcome, { outcome: 'saved' }>): string {
  switch (outcome.outcome) {
    case 'exists':
      return `没有另存：${outcome.path} 已存在，没有覆盖。请换一个名称。`;
    case 'busy':
      return `没有另存：durio 正在写入或核对 ${outcome.path}，请稍后重试或换一个名称。${KEPT}`;
    case 'outsideWorkspace':
      return `没有另存：${outcome.path} 不在当前工作目录内。`;
    case 'refused':
      return `没有另存：${refusalText(outcome.reason)}`;
    case 'writeFailed':
      return `没有另存：写入失败（${fileProblemText(outcome.problem)}），新文件可能不完整。${KEPT}`;
  }
}

// —— 票 51 的流程 ——

const unsavedTabs = (state: EditorState) => state.tabs.filter((t) => editable(t) && isDirty(t));

/** 票 148 Q5 定向门控：只筛出属于目标 Workspace 的脏缓冲，以及被显式附加的同项目跨 Workspace 文件的脏缓冲。 */
export function unsavedForSendGate(state: EditorState, scope?: SendGateScope): Tab[] {
  const targetWorkspaceId = scope?.targetWorkspaceId ?? state.workspaceId;
  const attached: Array<{ workspaceId: string | undefined; path: string }> = [];
  for (const item of scope?.attachments ?? []) {
    if (item.kind === 'file' || item.kind === 'selection') {
      attached.push({ workspaceId: item.workspaceId ?? targetWorkspaceId, path: item.path });
    }
  }
  return unsavedTabs(state).filter((tab) => {
    if (tab.workspaceId === targetWorkspaceId) return true;
    if (tab.file.inWorkspace === null) return false;
    return attached.some((item) => item.workspaceId === tab.workspaceId && item.path === tab.file.inWorkspace);
  });
}

function externalOf(disk: DiskState, base: FileVersion): External | undefined {
  switch (disk.state) {
    case 'present':
      return disk.version.sha256 === base.sha256 ? undefined : { kind: 'changed', disk: disk.version };
    case 'deleted':
      return { kind: 'deleted' };
    case 'retargeted':
      return { kind: 'retargeted', now: disk.now };
    case 'unreadable':
      return { kind: 'unreadable', reason: disk.reason };
  }
}

function syncOf(state: WatchState): SyncState {
  if (state.state === 'watching') return { kind: 'watching' };
  if (state.state === 'unavailable') return { kind: 'unavailable', detail: state.detail };
  return { kind: 'idle' };
}

function isProjectWatchState(state: AnyWatchState): state is ProjectWatchState {
  return 'workspaces' in state;
}

/** 汇总多根监听状态：任一根重新同步时显示同步中，部分不可用时同时如实报告监听数与失败根。 */
export function aggregateSync(syncByWorkspace: Record<string, SyncState>): SyncState {
  const entries = Object.values(syncByWorkspace);
  if (entries.length === 0) return { kind: 'idle' };
  if (entries.some((s) => s.kind === 'resyncing')) return { kind: 'resyncing' };
  const watching = entries.filter((s) => s.kind === 'watching').length;
  const unavailable = entries.filter((s): s is Extract<SyncState, { kind: 'unavailable' }> => s.kind === 'unavailable');
  if (watching > 0 && unavailable.length === 0) return { kind: 'watching' };
  if (watching > 0 && unavailable.length > 0) {
    return {
      kind: 'partial',
      watching,
      unavailable: unavailable.length,
      detail: unavailable.map((u) => u.detail).join('；'),
    };
  }
  if (unavailable.length > 0) {
    return { kind: 'unavailable', detail: unavailable.map((u) => u.detail).join('；') };
  }
  return { kind: 'idle' };
}

function applyWatchState(s: Session, state: AnyWatchState) {
  if (!isProjectWatchState(state)) {
    update(s, { sync: syncOf(state), syncByWorkspace: undefined });
    return;
  }
  const syncByWorkspace: Record<string, SyncState> = {};
  for (const item of state.workspaces) {
    syncByWorkspace[item.workspaceId] = syncOf(item.state);
  }
  update(s, { sync: aggregateSync(syncByWorkspace), syncByWorkspace });
}

async function workspaceChanged(s: Session, workspaceId: string | undefined, watch: () => Promise<AnyWatchState>) {
  await attach(s, workspaceId);
  await updateWatch(s, watch, s.workspaceEpoch);
}

async function updateWatch(s: Session, watch: () => Promise<AnyWatchState>, epoch: number) {
  try {
    const state = await watch();
    if (epoch === s.workspaceEpoch) applyWatchState(s, state);
  } catch (error) {
    if (epoch === s.workspaceEpoch) {
      update(s, { sync: { kind: 'unavailable', detail: String(error) }, syncByWorkspace: undefined });
    }
  }
}

function needsDraftFlush(tab: Tab, snap: Snapshot): boolean {
  if (!editable(tab) || !isDirty(tab)) return false;
  if (tab.drafted === undefined) return true;
  if (tab.draftedMark && tab.draftedMark.revision === snap.revision && tab.draftedMark.eol === snap.eol) {
    return false;
  }
  return true;
}

function saveProjectLayout(s: Session, projectId: string, layout: SaveProjectTabs): Promise<void> {
  const save = s.host.saveProjectTabs;
  if (!save) return Promise.resolve();
  const previous = s.projectLayoutWrites.get(projectId) ?? Promise.resolve();
  const next = previous
    .catch(() => {})
    .then(async () => {
      try {
        await save(layout);
      } catch {
        // 标签布局写入失败不中断编辑；下次变更或切项目时继续写入。
      }
    });
  s.projectLayoutWrites.set(projectId, next);
  void next.finally(() => {
    if (s.projectLayoutWrites.get(projectId) === next) s.projectLayoutWrites.delete(projectId);
  });
  return next;
}

function persistCurrentProjectTabs(s: Session) {
  s.projectDirty = true;
  const projectId = s.state.projectId;
  if (!projectId || !s.host.saveProjectTabs) return;
  void saveProjectLayout(
    s,
    projectId,
    projectTabLayoutOf(projectId, s.state.tabs, s.state.active, s.projectWorkspaces),
  );
}

function flushOutgoingProject(s: Session, outgoingId: string, snapshot: ((key: string) => Snapshot) | undefined): void {
  const outgoingTabs = s.state.tabs;
  const outgoingActive = s.state.active;
  const outgoingAllowed = new Set(s.projectWorkspaces);
  // 仅在当前项目发生过用户标签变更或无损合并新崩溃草稿时才写回布局，避免目录暂不可用时抹掉未打开的洁净标签。
  const shouldSaveLayout = s.projectDirty;
  const draftOps: Promise<unknown>[] = [];

  for (const tab of outgoingTabs) {
    if (editable(tab)) {
      if (isDirty(tab)) {
        if (snapshot) {
          const snap = snapshot(tab.key);
          if (snap.generation === tab.generation && needsDraftFlush(tab, snap)) {
            const needed = draftNeeded(s, tab);
            const accepted = { ...snap };
            draftOps.push(draftTask(s, tab, () => persistNow(s, tab, accepted, needed)));
          }
        }
      } else if (draftNeeded(s, tab)) {
        draftOps.push(forgetTab(s, tab));
      }
    }
    const inflight = s.drafts.get(tab.key);
    if (inflight) draftOps.push(inflight);
  }

  const layoutOp =
    shouldSaveLayout && s.host.saveProjectTabs
      ? saveProjectLayout(s, outgoingId, projectTabLayoutOf(outgoingId, outgoingTabs, outgoingActive, outgoingAllowed))
      : Promise.resolve();

  const previousFlush = s.projectFlushes.get(outgoingId) ?? Promise.resolve();
  const flush = Promise.all([previousFlush, ...draftOps, layoutOp]).then(() => {});
  s.projectFlushes.set(outgoingId, flush);
  void flush.finally(() => {
    if (s.projectFlushes.get(outgoingId) === flush) s.projectFlushes.delete(outgoingId);
  });
}

/**
 * 票 143：按 `project_id` 隔离并持久化编辑器标签与草稿。
 * - 切出原项目前同步捕获实时脏缓冲并刷入 `buffer_draft` 与 `project_tab_layout`，绝不弹出保存拦截框；
 * - 切入目标项目时先等待该项目的在途刷盘完成，再按保存的顺序恢复洁净标签、未保存草稿（含崩溃恢复）与激活标签。
 */
async function projectChanged(
  s: Session,
  target: ProjectEditorTarget | undefined,
  watch: () => Promise<AnyWatchState>,
  snapshot?: (key: string) => Snapshot,
) {
  const previousProjectId = s.state.projectId;
  const nextProjectId = target?.projectId;

  if (previousProjectId === nextProjectId) {
    s.projectWorkspaces = new Set(target?.workspaceIds ?? []);
    if (!target) {
      if (s.state.workspaceId !== undefined) await attach(s, undefined);
      await updateWatch(s, watch, s.workspaceEpoch);
      return;
    }
    if (s.state.tabs.length === 0 && !s.projectDirty) {
      s.workspaceEpoch += 1;
      const epoch = s.workspaceEpoch;
      s.pendingSend = undefined;
      update(s, {
        workspaceId: target.workspaceId,
        recovery: undefined,
        opening: false,
        sendGate: undefined,
        savingAs: undefined,
        hostGate: gateFor(s, target.workspaceId),
      });
      await restoreProject(s, target, epoch);
      if (epoch !== s.workspaceEpoch) return;
      await updateWatch(s, watch, epoch);
      return;
    }
    if (target.workspaceId !== s.state.workspaceId) {
      await attach(s, target.workspaceId);
    }
    await updateWatch(s, watch, s.workspaceEpoch);
    return;
  }

  if (previousProjectId !== undefined) {
    flushOutgoingProject(s, previousProjectId, snapshot);
  }

  s.workspaceEpoch += 1;
  const epoch = s.workspaceEpoch;
  s.pendingSend = undefined;
  s.projectDirty = false;
  s.projectWorkspaces = new Set(target?.workspaceIds ?? []);
  update(s, {
    projectId: nextProjectId,
    workspaceId: target?.workspaceId,
    sync: undefined,
    syncByWorkspace: undefined,
    tabs: [],
    active: undefined,
    opening: false,
    closing: undefined,
    comparing: undefined,
    savingAs: undefined,
    sendGate: undefined,
    recovery: undefined,
    reveal: undefined,
    notice: undefined,
    hostGate: gateFor(s, target?.workspaceId),
  });

  if (!target) {
    await updateWatch(s, watch, epoch);
    return;
  }

  const pendingFlush = s.projectFlushes.get(target.projectId);
  if (pendingFlush) await pendingFlush;
  if (epoch !== s.workspaceEpoch) return;

  await restoreProject(s, target, epoch);
  if (epoch !== s.workspaceEpoch) return;
  await updateWatch(s, watch, epoch);
}

async function restoreProject(s: Session, target: ProjectEditorTarget, epoch: number) {
  let layout: ProjectTabLayout | null = null;
  if (s.host.loadProjectTabs) {
    try {
      layout = await s.host.loadProjectTabs(target.projectId);
    } catch (error) {
      if (epoch !== s.workspaceEpoch) return;
      update(s, { notice: { tone: 'err', text: `无法读取项目标签布局：${String(error)}` } });
    }
  }
  if (epoch !== s.workspaceEpoch) return;

  const workspaceIds = [...new Set([...target.workspaceIds, ...(target.workspaceId ? [target.workspaceId] : [])])];
  const intactDrafts = new Map<string, { workspaceId: string; draft: RecoveredDraft; file: OpenedFile }>();
  const damaged: Array<{ target: string; detail: string; workspaceId: string }> = [];
  let recoveryError: string | undefined;

  for (const wsId of workspaceIds) {
    try {
      const drafts = await s.host.recover(wsId);
      if (epoch !== s.workspaceEpoch) return;
      for (const draft of drafts) {
        if (draft.content.state === 'damaged') {
          damaged.push({ target: draft.target, detail: draft.content.detail, workspaceId: wsId });
        } else if (!intactDrafts.has(draft.content.file.target)) {
          intactDrafts.set(draft.content.file.target, {
            workspaceId: wsId,
            draft,
            file: draft.content.file,
          });
        }
      }
    } catch (error) {
      if (epoch !== s.workspaceEpoch) return;
      recoveryError = `无法读取恢复内容：${String(error)}`;
    }
  }

  const restored: Tab[] = [];
  const consumedDrafts = new Set<string>();
  const savedTabs = layout?.tabs ?? [];
  let failedSavedOpens = 0;

  for (const entry of savedTabs) {
    if (restored.length >= MAX_TABS) break;
    const recovered = intactDrafts.get(entry.key);
    if (recovered) {
      consumedDrafts.add(entry.key);
      restored.push({
        key: recovered.file.target,
        ...fresh(s, recovered.file, entry.workspaceId ?? recovered.workspaceId),
        recovered: true,
        drafted: recovered.draft.savedAt,
        external: externalOf(recovered.draft.disk, recovered.file.version),
      });
      continue;
    }
    try {
      const outcome = await s.host.open(entry.path, false, entry.workspaceId ?? undefined);
      if (epoch !== s.workspaceEpoch) return;
      if (outcome.outcome === 'opened') {
        const opened = outcome.file;
        if (!restored.some((t) => t.key === opened.target)) {
          const owner = ownerWorkspaceOf(opened, entry.workspaceId ?? target.workspaceId);
          restored.push({
            key: opened.target,
            ...fresh(s, opened, owner),
          });
        }
      } else {
        failedSavedOpens += 1;
      }
    } catch {
      if (epoch !== s.workspaceEpoch) return;
      failedSavedOpens += 1;
    }
  }

  let appendedUnlayoutedDrafts = false;
  for (const [key, recovered] of intactDrafts) {
    if (consumedDrafts.has(key) || restored.length >= MAX_TABS) continue;
    if (restored.some((t) => t.key === key)) continue;
    appendedUnlayoutedDrafts = true;
    restored.push({
      key: recovered.file.target,
      ...fresh(s, recovered.file, recovered.workspaceId),
      recovered: true,
      drafted: recovered.draft.savedAt,
      external: externalOf(recovered.draft.disk, recovered.file.version),
    });
  }

  const restoredKeys = new Set(restored.map((t) => t.key));
  const desiredActive =
    layout?.activeKey && restored.some((t) => t.key === layout.activeKey) ? layout.activeKey : restored[0]?.key;

  await afterEditorWrites(
    s,
    (key) => restoredKeys.has(key),
    (waited) => {
      if (epoch !== s.workspaceEpoch) return;
      const existingKeys = new Set(s.state.tabs.map((t) => t.key));
      const toAdd = restored.filter((t) => !existingKeys.has(t.key));
      const merged = [...toAdd, ...s.state.tabs].slice(0, MAX_TABS);
      const active =
        s.state.active ??
        (desiredActive && merged.some((t) => t.key === desiredActive) ? desiredActive : merged[0]?.key);
      if (appendedUnlayoutedDrafts && failedSavedOpens === 0) s.projectDirty = true;
      update(s, {
        tabs: merged,
        active,
        recovery: { damaged, ...(recoveryError ? { error: recoveryError } : {}) },
      });
      if (waited && toAdd.length > 0)
        return verify(
          s,
          toAdd.map((t) => t.key),
        );
    },
  );
}

/** 进入一个 Workspace：读回它留下的草稿，完好的恢复成未保存的标签，损坏的列出。 */
async function attach(s: Session, workspaceId: string | undefined) {
  if (s.state.workspaceId === workspaceId) return;
  s.workspaceEpoch += 1;
  const epoch = s.workspaceEpoch;
  s.pendingSend = undefined;
  update(s, {
    workspaceId,
    recovery: undefined,
    opening: false,
    sendGate: undefined,
    savingAs: undefined,
    hostGate: gateFor(s, workspaceId),
  });
  if (!workspaceId) return;
  let drafts: RecoveredDraft[];
  try {
    drafts = await s.host.recover(workspaceId);
  } catch (error) {
    if (epoch !== s.workspaceEpoch) return;
    return update(s, { recovery: { damaged: [], error: `无法读取恢复内容：${String(error)}` } });
  }
  if (epoch === s.workspaceEpoch) adoptDrafts(s, workspaceId, epoch, drafts);
}

function adoptDrafts(s: Session, workspaceId: string, epoch: number, drafts: RecoveredDraft[]) {
  const damaged: Array<{ target: string; detail: string; workspaceId: string }> = [];
  for (const draft of drafts) {
    if (draft.content.state === 'damaged') {
      damaged.push({ target: draft.target, detail: draft.content.detail, workspaceId });
    } else {
      const { file } = draft.content;
      void afterEditorWrites(
        s,
        (key) => key === file.target,
        (waited) => {
          if (epoch !== s.workspaceEpoch) return;
          restore(s, workspaceId, file, draft.disk, draft.savedAt);
          if (waited) return verify(s, [file.target]);
        },
      );
    }
  }
  update(s, { recovery: { damaged } });
}

/** 恢复的缓冲：依据草稿登记的磁盘版本，内容是草稿；此刻的磁盘不同时立即标出，不写盘。 */
function restore(s: Session, workspaceId: string, file: OpenedFile, disk: DiskState, savedAt: number) {
  if (find(s, file.target) || s.state.tabs.length >= MAX_TABS) return;
  const tab: Tab = {
    key: file.target,
    ...fresh(s, file, workspaceId),
    recovered: true,
    drafted: savedAt,
    external: externalOf(disk, file.version),
  };
  update(s, { tabs: [...s.state.tabs, tab], active: s.state.active ?? file.target });
}

const within = (path: string, changed: string) =>
  path === changed || path.startsWith(changed.endsWith('/') ? changed : `${changed}/`);

function watchesWorkspace(s: Session, workspaceId: string): boolean {
  return (
    workspaceId === s.state.workspaceId ||
    s.projectWorkspaces.has(workspaceId) ||
    (s.state.syncByWorkspace !== undefined && workspaceId in s.state.syncByWorkspace)
  );
}

async function fileEvent(s: Session, event: FileWatchEvent) {
  if (!watchesWorkspace(s, event.workspaceId)) return;
  const multi = s.projectWorkspaces.size > 1 || Object.keys(s.state.syncByWorkspace ?? {}).length > 1;
  if (event.kind === 'changed') {
    const hit = (t: Tab) =>
      (!multi || t.workspaceId === undefined || t.workspaceId === event.workspaceId) &&
      event.paths.some((p) => within(t.key, p) || within(t.file.path, p));
    return verify(
      s,
      s.state.tabs.filter(hit).map((t) => t.key),
    );
  }
  const epoch = s.workspaceEpoch;
  if (s.state.syncByWorkspace) {
    const nextByWs = { ...s.state.syncByWorkspace, [event.workspaceId]: { kind: 'resyncing' } as SyncState };
    update(s, { syncByWorkspace: nextByWs, sync: aggregateSync(nextByWs) });
  } else {
    update(s, { sync: { kind: 'resyncing' } });
  }
  const targets = multi ? s.state.tabs.filter((t) => t.workspaceId === event.workspaceId) : s.state.tabs;
  await verify(
    s,
    targets.map((t) => t.key),
  );
  if (epoch !== s.workspaceEpoch) return;
  const afterRoot: SyncState =
    event.cause.kind === 'failed' ? { kind: 'unavailable', detail: event.cause.detail } : { kind: 'watching' };
  if (s.state.syncByWorkspace) {
    const nextByWs = { ...s.state.syncByWorkspace, [event.workspaceId]: afterRoot };
    update(s, {
      syncByWorkspace: nextByWs,
      sync: aggregateSync(nextByWs),
      ...(event.cause.kind !== 'failed'
        ? { notice: { tone: 'ok', text: '已重新同步：监听可能漏掉了变化，已逐一核对打开的文件。' } }
        : {}),
    });
  } else {
    update(s, {
      sync: afterRoot,
      ...(event.cause.kind !== 'failed'
        ? { notice: { tone: 'ok', text: '已重新同步：监听可能漏掉了变化，已逐一核对打开的文件。' } }
        : {}),
    });
  }
}

/** 按真实读取核对这些标签；正在保存的标签不核对（保存结束后会再核对）。 */
async function verify(s: Session, keys: string[]): Promise<Tab[]> {
  const tabs = keys.map((k) => find(s, k)).filter((t): t is Tab => !!t && !t.saving);
  if (tabs.length === 0) return [];
  let states: DiskState[];
  try {
    states = await s.host.check(tabs.map((t) => ({ path: t.file.path, target: t.file.target })));
  } catch (error) {
    update(s, { notice: { tone: 'err', text: `无法核对磁盘上的文件：${String(error)}` } });
    return [];
  }
  const applied: Tab[] = [];
  for (const [i, before] of tabs.entries()) {
    const disk = states[i];
    const tab = disk && (await apply(s, before, disk));
    if (tab) applied.push(tab);
  }
  return applied;
}

/** 采用一次核对结果：干净缓冲静默重载，其余只标出，缓冲不动。期间开始保存或依据已变的标签不采用。 */
async function apply(s: Session, before: Tab, disk: DiskState) {
  const tab = currentTab(s, before);
  if (!tab || tab.saving || tab.base.sha256 !== before.base.sha256) return;
  const external = externalOf(disk, tab.base);
  if (external?.kind === 'changed' && !isDirty(tab)) return reloadChanged(s, tab);
  patch(s, tab.key, { external });
  return find(s, tab.key);
}

async function reloadChanged(s: Session, tab: Tab) {
  const reloaded = await reloadTab(s, tab.key);
  if (reloaded) {
    update(s, { notice: { tone: 'ok', text: `已重新读取 ${baseName(tab.key)}（外部修改）` } });
  }
  return reloaded;
}

async function compare(s: Session, key: string) {
  const tab = find(s, key);
  const disk = tab && (await read(s, tab.file.path, false, tab.workspaceId));
  if (disk) update(s, { comparing: { key, disk }, opening: false });
}

/** 删除草稿（若有）。删除失败只提示：草稿留着，下次启动会作为恢复内容出现。 */
function forget(s: Session, key: string) {
  const tab = find(s, key);
  return tab ? forgetTab(s, tab) : Promise.resolve(true);
}

function forgetTab(s: Session, tab: Tab) {
  const needed = draftNeeded(s, tab);
  return draftTask(s, tab, () => forgetNow(s, tab, needed));
}

type DraftOperation = { tab: Tab; work: () => Promise<boolean> };
const draftIdentity = (tab: Tab) => JSON.stringify([tab.workspaceId, tab.key]);
const draftNeeded = (s: Session, tab: Tab) =>
  !!tab.drafted || s.drafts.has(tab.key) || s.failedDrafts.has(draftIdentity(tab));

/** 同一文件只允许一个草稿操作在途；后来的删除不能被先前的写入越过。 */
function draftTask(s: Session, tab: Tab, work: () => Promise<boolean>): Promise<boolean> {
  const key = tab.key;
  const previous = s.drafts.get(key) ?? Promise.resolve();
  const next = previous.then(work, work);
  s.drafts.set(key, next);
  const finished = (ready: boolean) => {
    if (s.drafts.get(key) === next) s.drafts.delete(key);
    if (ready) s.failedDrafts.delete(draftIdentity(tab));
    else s.failedDrafts.set(draftIdentity(tab), { tab, work });
  };
  void next.then(finished, () => finished(false));
  return next;
}

/** 标签已另存／改名的旧 namespace 也必须完成；失败只由相同受理操作的真实成功解除。 */
async function settleDrafts(s: Session): Promise<boolean> {
  while (s.drafts.size) await Promise.all(s.drafts.values());
  for (const { tab, work } of [...s.failedDrafts.values()]) {
    if (!(await draftTask(s, tab, work))) return false;
  }
  return true;
}

async function forgetNow(s: Session, tab: Tab, needed: boolean) {
  const { key, workspaceId } = tab;
  if (!needed || !workspaceId) return true;
  try {
    await s.host.dropDraft(workspaceId, key);
    if (currentTab(s, tab)) patch(s, key, { drafted: undefined, draftedMark: undefined });
    return true;
  } catch (error) {
    update(s, { notice: { tone: 'err', text: `没能删除 ${baseName(key)} 的草稿（${String(error)}）。` } });
    return false;
  }
}

function persist(s: Session, key: string, snapshot: Snapshot) {
  const tab = modelTab(s, key, snapshot.generation);
  if (!tab) return Promise.resolve(false);
  const needed = draftNeeded(s, tab);
  const accepted = { ...snapshot };
  return draftTask(s, tab, () => persistNow(s, tab, accepted, needed));
}

async function persistNow(s: Session, tab: Tab, snapshot: Snapshot, needed: boolean) {
  const { key, workspaceId } = tab;
  if (!workspaceId || !editable(tab)) return true;
  if (!isDirty(tab)) return forgetNow(s, tab, needed);
  const content = tab.file.content as Extract<FileContent, { kind: 'text' }>;
  try {
    const drafted = await s.host.putDraft({
      workspaceId,
      path: tab.file.path,
      target: tab.file.target,
      base: tab.base,
      encoding: content.encoding!,
      eol: snapshot.eol,
      text: snapshot.text,
    });
    if (currentTab(s, tab)) {
      patch(s, key, { drafted, draftedMark: { revision: snapshot.revision, eol: snapshot.eol } });
    }
    return true;
  } catch (error) {
    const text = `${baseName(key)} 的未保存内容没能保存为草稿（${String(error)}）；强制退出后无法恢复。`;
    update(s, { notice: { tone: 'err', text } });
    return false;
  }
}

async function discardDraft(s: Session, target: string, explicitWorkspaceId?: string) {
  const matched = s.state.recovery?.damaged.find(
    (d) => d.target === target && (explicitWorkspaceId === undefined || d.workspaceId === explicitWorkspaceId),
  );
  const workspaceId = explicitWorkspaceId ?? matched?.workspaceId ?? s.state.workspaceId;
  const epoch = s.workspaceEpoch;
  if (!workspaceId) return;
  await s.host.dropDraft(workspaceId, target);
  if (epoch !== s.workspaceEpoch) return;
  const damaged = (s.state.recovery?.damaged ?? []).filter(
    (d) => !(d.target === target && (d.workspaceId ?? s.state.workspaceId) === workspaceId),
  );
  update(s, { recovery: { ...s.state.recovery, damaged } });
}

async function saveAsFrom(s: Session, path: string, snapshot: Snapshot) {
  const savingAs = s.state.savingAs;
  if (savingAs) await saveAsAt(s, savingAs.key, path, snapshot, savingAs.decision);
}

/** 把标签的缓冲另存到 `path`；成功后标签换成新文件，原文件不动。 */
async function saveAsAt(s: Session, key: string, path: string, snapshot: Snapshot, decision?: string) {
  const tab = modelTab(s, key, snapshot.generation);
  const encoding = tab && textOf(tab.file.content)?.encoding;
  if (!tab || !encoding) return;
  if (!allowEditorSave(s, key)) return;
  const sameProjectTabOwner =
    tab.workspaceId !== undefined && s.projectWorkspaces.has(tab.workspaceId) ? tab.workspaceId : undefined;
  const workspaceId = sameProjectTabOwner ?? s.state.workspaceId;
  const explicitWorkspaceId =
    sameProjectTabOwner ??
    (workspaceId !== undefined && (tab.file.workspaceId !== undefined || s.projectWorkspaces.size > 1)
      ? workspaceId
      : undefined);
  const epoch = s.workspaceEpoch;
  const request: SaveAs = {
    ...(explicitWorkspaceId !== undefined ? { workspaceId: explicitWorkspaceId } : {}),
    path,
    text: snapshot.text,
    encoding,
    eol: snapshot.eol,
    decision: decision ?? null,
  };
  const result = await sendSaveAs(s, request);
  const change = saveAsChange(s, tab, epoch);
  if (change) return unadoptedSaveAs(s, result, change);
  if (typeof result === 'string') return update(s, { savingAs: { key, decision, problem: result } });
  const forgetting = forget(s, key);
  moveTab(s, tab, result, ownerWorkspaceOf(result, workspaceId));
  await forgetting;
}

type SaveAsChange = 'workspace' | 'buffer' | 'edited';

function saveAsChange(s: Session, tab: Tab, epoch: number): SaveAsChange | undefined {
  if (epoch !== s.workspaceEpoch) return 'workspace';
  const current = currentTab(s, tab);
  if (!current) return 'buffer';
  if (current.current !== tab.current) return 'edited';
  return undefined;
}

/** 宿主已另存，但这次操作的界面上下文已变化：说明实际结果，保留当前缓冲及恢复材料。 */
function unadoptedSaveAs(s: Session, result: OpenedFile | string, change: SaveAsChange) {
  if (typeof result === 'string') return;
  const reason = {
    workspace: '工作目录在另存期间发生变化，原缓冲与草稿仍保留',
    buffer: '原标签已变化，当前缓冲与草稿仍保留',
    edited: '已另存的是较早内容；另存期间缓冲又有更新，当前缓冲与草稿仍保留',
  }[change];
  update(s, { notice: { tone: 'ok', text: `已另存为 ${result.target}；${reason}。可以从实际路径打开已另存的文件。` } });
}

/** 交给宿主另存；成功时为新文件，否则为说明。 */
async function sendSaveAs(s: Session, request: SaveAs): Promise<OpenedFile | string> {
  try {
    const outcome = await s.host.saveAs(request);
    return outcome.outcome === 'saved' ? outcome.file : saveAsProblem(outcome);
  } catch (error) {
    return `没有另存：无法联系宿主（${String(error)}）。${KEPT}`;
  }
}

/** 标签换成另存得到的新文件（在原位置时就是重新创建的文件）。 */
function moveTab(s: Session, tab: Tab, file: OpenedFile, workspaceId: string | undefined) {
  const replacement: Tab = { key: file.target, ...fresh(s, file, workspaceId) };
  const tabs = s.state.tabs
    .filter((t) => t.key === tab.key || t.key !== replacement.key)
    .map((t) => (t.key === tab.key ? replacement : t));
  const comparing = s.state.comparing?.key === tab.key ? undefined : s.state.comparing;
  update(s, { tabs, active: replacement.key, savingAs: undefined, comparing });
  persistCurrentProjectTabs(s);
}

async function sendTask(s: Session, go: Send, purpose?: GatePurpose, scope?: SendGateScope) {
  s.pendingSend = go;
  if (askSend(s, purpose, scope)) await go(undefined);
}

/** 门控的选择允许发送时发送等着的任务，并把放行它的决定交给发送（票 60：受理时绑定到这个 Turn）。 */
async function chooseSend(s: Session, choice: 'save' | 'diskOnly' | 'cancel', snapshot: (key: string) => Snapshot) {
  const decision = await resolveSend(s, choice, snapshot);
  if (decision !== undefined) await s.pendingSend?.(decision);
  return decision !== undefined;
}

function askSend(s: Session, purpose?: GatePurpose, scope?: SendGateScope): boolean {
  if (unsavedForSendGate(s.state, scope).length === 0) return true;
  update(s, { sendGate: { purpose, scope } });
  return false;
}

/** 记下发送门控的决定；记不下时说明原因，返回 undefined（不保存也不发送）。 */
async function decide(
  s: Session,
  choice: GateChoice,
  tabs: Tab[],
  targetWorkspaceId?: string,
): Promise<string | undefined> {
  const workspaceId = targetWorkspaceId ?? s.state.workspaceId ?? '';
  const epoch = s.workspaceEpoch;
  const files = tabs.map((t) => ({ target: t.key, base: t.base.sha256 }));
  try {
    const decision = await s.host.recordDecision({ workspaceId, choice, files });
    return epoch === s.workspaceEpoch ? decision : undefined;
  } catch (error) {
    if (epoch !== s.workspaceEpoch) return undefined;
    update(s, {
      sendGate: { ...s.state.sendGate, problem: `没能记录这次选择，没有保存也没有继续（${String(error)}）。` },
    });
    return undefined;
  }
}

/** 记下门控的选择并执行；允许发送时返回放行它的决定，否则为 undefined。 */
async function resolveSend(
  s: Session,
  choice: 'save' | 'diskOnly' | 'cancel',
  snapshot: (key: string) => Snapshot,
): Promise<string | undefined> {
  const epoch = s.workspaceEpoch;
  const purpose = s.state.sendGate?.purpose;
  const scope = s.state.sendGate?.scope;
  const tabs = unsavedForSendGate(s.state, scope);
  const decision = await decide(s, choice, tabs, scope?.targetWorkspaceId);
  if (decision === undefined) return undefined;
  if (choice === 'cancel') {
    update(s, { sendGate: undefined });
    return undefined;
  }
  if (choice === 'diskOnly') {
    if (!purpose) {
      for (const t of tabs) patch(s, t.key, { diskOnly: true });
    }
    update(s, { sendGate: undefined });
    return decision;
  }
  const saved = await saveAll(s, tabs, snapshot, decision);
  if (epoch !== s.workspaceEpoch) return undefined;
  const problem = '有文件没有保存，任务没有发送。原因见各文件；可以重试、另存为或只用磁盘版。';
  update(s, { sendGate: saved ? undefined : { ...s.state.sendGate, problem } });
  return saved ? decision : undefined;
}

async function saveAll(s: Session, tabs: Tab[], snapshot: (key: string) => Snapshot, decision: string) {
  const epoch = s.workspaceEpoch;
  let all = true;
  for (const tab of tabs) {
    if (epoch !== s.workspaceEpoch || !currentTab(s, tab)) return false;
    all = !!(await saveTab(s, tab.key, snapshot(tab.key), undefined, decision)) && all;
  }
  return all;
}

async function gateSaveAs(s: Session, key: string) {
  const scope = s.state.sendGate?.scope;
  const tab = unsavedForSendGate(s.state, scope).find((t) => t.key === key);
  if (!tab) return;
  const decision = await decide(s, 'saveAs', [tab], scope?.targetWorkspaceId ?? tab.workspaceId);
  if (decision) update(s, { savingAs: { key, decision } });
}

function gateEvent(s: Session, event: BufferGateEvent) {
  switch (event.kind) {
    case 'probe':
      return reportDirtyBuffers(s, event.request);
    case 'withdrawn':
      return closeHostGate(s, event.id);
    case 'asked':
      s.hostGates.set(event.request.id, event.request);
      return showHostGate(s);
  }
}

/** 先同步保护真实目标，包括尚无标签的路径；宿主完成这次写入后才释放。 */
async function reportDirtyBuffers(s: Session, { id, workspaceId, targets }: EditorBufferProbe) {
  const requested = new Set(targets);
  const release = protectWrites(s, requested);
  try {
    const saves = targets.flatMap((target) => s.saves.get(target) ?? []);
    if (saves.length) await Promise.all(saves);
    await s.host.answerProbe(id, workspaceId, dirtyBufferAnswer(s, workspaceId, requested));
  } catch (error) {
    writeCheckProblem(s, error);
    return releaseAfterSync(s, release);
  }
  release();
}

function dirtyBufferAnswer(s: Session, workspaceId: string, requested: Set<string>): EditorProbeAnswer {
  const dirty = unsavedTabs(s.state).filter((tab) => requested.has(tab.key));
  const foreign = dirty.find((tab) => tab.workspaceId !== workspaceId);
  return foreign
    ? { kind: 'otherOwner', target: foreign.key }
    : { kind: 'checked', files: dirty.map((tab) => liveGateFile(s.probeSession, tab)) };
}

function protectWrites(s: Session, targets?: Set<string>) {
  const done = Promise.withResolvers<void>();
  s.writeHolds.set(done.promise, targets);
  s.writeChanged();
  return () => {
    if (!s.writeHolds.delete(done.promise)) return;
    s.writeChanged();
    done.resolve();
  };
}

function writeProtected(s: Session, key: string): boolean {
  for (const targets of s.writeHolds.values()) {
    if (!targets || targets.has(key)) return true;
  }
  return false;
}

function afterEditorWrites<T>(
  s: Session,
  matches: (key: string) => boolean,
  work: (waited: boolean) => T,
  waited = false,
): T | Promise<T> {
  const blockers = [...s.writeHolds].filter(([, targets]) => !targets || [...targets].some(matches));
  if (blockers.length === 0) return work(waited);
  return Promise.all(blockers.map(([done]) => done)).then(() => afterEditorWrites(s, matches, work, true));
}

function allowEditorSave(s: Session, key: string): boolean {
  if (!writeProtected(s, key)) return true;
  update(s, { notice: { tone: 'active', text: 'durio 正在写入或核对这个文件，请稍后再保存。' } });
  return false;
}

/** IPC 失败后交接可能已生效，先由宿主确认旧交接已全部结束。 */
async function releaseAfterSync(s: Session, release: () => void) {
  if (!s.host.waitForWrites) return;
  try {
    await s.host.waitForWrites();
    release();
  } catch (error) {
    writeCheckProblem(s, error);
  }
}

function writeCheckProblem(s: Session, error: unknown) {
  update(s, {
    notice: {
      tone: 'err',
      text: `无法确认宿主写入状态，相关文件暂时保持只读（${String(error)}）。`,
    },
  });
}

function liveGateFile(session: string, tab: Tab) {
  return {
    target: tab.key,
    base: tab.base.sha256,
    model: `${session}:${tab.generation}:${tab.current?.revision}:${tab.current?.eol}`,
  };
}

function gateFor(s: Session, workspaceId: string | undefined): EditorState['hostGate'] {
  for (const request of s.hostGates.values()) {
    if (request.workspaceId === workspaceId) return { request };
  }
}

function showHostGate(s: Session) {
  const next = gateFor(s, s.state.workspaceId);
  if (s.state.hostGate?.request.id !== next?.request.id) update(s, { hostGate: next });
}

type HostWriteChoice = 'save' | 'discard' | 'writeFirst';

/** 宿主写入门控的选择：保存成功后才交回「保存并继续」；放弃先重新读取磁盘；先写则缓冲保留。 */
async function resolveHostGate(s: Session, choice: HostWriteChoice, snapshot: (key: string) => Snapshot) {
  const request = s.state.hostGate?.request;
  if (!request) return;
  const epoch = s.workspaceEpoch;
  const problem = (text: string) =>
    s.state.hostGate?.request.id === request.id && update(s, { hostGate: { request, problem: text } });
  if (request.workspaceId !== s.state.workspaceId)
    return problem('工作目录已变化；请返回这个请求所属的工作目录后重试。');
  if (!(await prepareHostWrite(s, choice, request, snapshot))) {
    return problem('有文件没有保存，durio 仍在等你选择。原因见各文件。');
  }
  if (epoch !== s.workspaceEpoch) return problem('工作目录已变化，durio 仍在等你选择。');
  const failed = await answerHostGate(s, request.id, choice);
  if (failed) problem(failed);
}

async function answerHostGate(s: Session, id: string, choice: HostWriteChoice): Promise<string | undefined> {
  if (s.state.hostGate?.request.id !== id) return;
  try {
    await s.host.answerGate(id, choice);
    closeHostGate(s, id);
  } catch (error) {
    return `没能交回你的选择（${String(error)}），durio 仍在等待。`;
  }
}

/** 交回选择前要做的：保存（全部成功才算）或放弃缓冲重新读取；先写则什么都不做。 */
async function prepareHostWrite(
  s: Session,
  choice: HostWriteChoice,
  request: BufferGateRequest,
  snapshot: (key: string) => Snapshot,
): Promise<boolean> {
  if (choice === 'writeFirst') return true;
  const tabs = request.files
    .map((f) => find(s, f.target))
    .filter((t): t is Tab => t?.workspaceId === request.workspaceId);
  if (tabs.length !== request.files.length) return false;
  if (choice === 'save') return saveAll(s, tabs.filter(isDirty), snapshot, request.id);
  for (const tab of tabs) {
    if (!currentTab(s, tab) || !(await reloadTab(s, tab.key))) return false;
  }
  return true;
}

function closeHostGate(s: Session, id: string) {
  s.hostGates.delete(id);
  showHostGate(s);
}

export type Editor = ReturnType<typeof followEditor>;

const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

function tabMark(tab: Tab): string {
  if (tab.external?.kind === 'deleted') return '已在磁盘删除';
  if (tab.recovered) return '未保存的恢复内容';
  return tab.external ? '磁盘已改变' : '';
}

/** 标签栏：名称、是否当前、是否未保存、外部状态标记，以及关闭按钮的可读标签。 */
export function tabsView(state: EditorState) {
  return state.tabs.map((tab) => ({
    key: tab.key,
    name: baseName(tab.key),
    selected: tab.key === state.active,
    dirty: isDirty(tab),
    mark: tabMark(tab),
    closeLabel: `关闭 ${baseName(tab.key)}`,
  }));
}

/** 只读原因里需要外部应用的：不在工作目录内、不能可靠解码、超出可编辑上限、二进制以文本显示。 */
const EXTERNAL = new Set(['outsideWorkspace', 'undecodable', 'large', 'binary']);

const textOf = (content: FileContent) => (content.kind === 'text' ? content : undefined);

/** 当前文件的标题行、状态栏与可做的操作。 */
export function headerView(tab: Tab, languages: Language[]) {
  const { file } = tab;
  const outside = file.inWorkspace === null;
  return {
    title: file.inWorkspace ?? file.target,
    via: file.path === file.target ? '' : `（经链接 ${file.path} 打开）`,
    outside,
    editable: editable(tab),
    nextEol: (tab.current?.eol === 'crlf' ? 'lf' : 'crlf') as LineEnding,
    external: outside || EXTERNAL.has(textOf(file.content)?.readOnly?.kind ?? ''),
    canAddWorkspace: outside,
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

/** 编辑器此刻要执行的导航：还没执行过（序号不同）且它的标签正在显示。 */
export function revealTarget(reveal: Reveal | undefined, revealed: number, active: string): Reveal | undefined {
  return reveal && reveal.seq !== revealed && reveal.key === active ? reveal : undefined;
}
