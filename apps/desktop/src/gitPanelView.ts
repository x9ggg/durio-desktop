import type { GitTreeView } from './gitTreeView.ts';
import type { Row } from './fileTreeView.ts';
import { markerConfirm, type GitConfirm } from './gitOperationView.ts';
import type {
  GitChange,
  GitDiscardPreview,
  GitPanelAction,
  GitPanelExecution,
  GitPanelOutput,
  GitPanelRecord,
  GitTreeStatus,
} from '@durio/protocol';

export function gitPanelView(git: GitTreeView, workspaceId: string | undefined) {
  const initialize =
    workspaceId && git.workspaceId === workspaceId && git.status?.state === 'notRepository' ? '初始化 Git…' : undefined;
  return { initialize, hidden: initialize === undefined };
}

export type GitPanelState = {
  workspaceId?: string;
  working: boolean;
  notice?: string;
  /** 结果文字所对应的 Git 状态：操作之后重读到的那次；调用本身抛错、没有重读时是当时显示的那次。
   * 重读尚未交回时为空。 */
  basis?: GitTreeStatus;
  /** 结果文字显示在发起它的控件处。 */
  noticeFor?: GitPanelPlace;
  /** 派发前被拒时项目工具链不能执行：工具链可以执行后，这条拒绝不再显示。 */
  untilToolchain?: true;
  confirmation?: GitDiscardPreview;
  /** 切换被 Git 拒绝时会被覆盖的未提交文件。 */
  blocked?: string[];
  /** 等待用户再确认的动作（中止、仍含冲突标记时的标记为已解决）。 */
  confirm?: GitConfirm;
};
/** 分支操作在 BranchPicker，文件操作在改动列表，其余（提交、初始化、继续、中止）在 CommitBox 下方。 */
export type GitPanelPlace = 'branch' | 'changes' | 'panel';
const PLACE: Record<GitPanelAction['kind'], GitPanelPlace> = {
  createBranch: 'branch',
  switchBranch: 'branch',
  trackBranch: 'branch',
  stage: 'changes',
  unstage: 'changes',
  discard: 'changes',
  markResolved: 'changes',
  commit: 'panel',
  init: 'panel',
  continue: 'panel',
  abort: 'panel',
};
export type GitPanelRequest = Exclude<GitPanelAction, { kind: 'discard' }> | { kind: 'discard'; path: string };
export type GitFileAction = { label: string; kind: 'stage' | 'unstage' | 'discard'; path: string };
const FILE_ACTION_LABEL = { stage: '暂存整个文件', unstage: '取消暂存整个文件', discard: '放弃更改…' };

export function initialGitPanelState(workspaceId?: string): GitPanelState {
  return { workspaceId, working: false };
}

/** 按宿主的分组呈现：文件出现在哪一组就提供那一组的动作，宿主派发前按同一分组核对（`require_file`）。 */
export function gitFileActions(git: GitTreeView, workspaceId: string | undefined, path = ''): GitFileAction[] {
  if (!workspaceId || git.workspaceId !== workspaceId || git.status?.state !== 'ready') return [];
  if (git.status.repository.writesUnavailable !== null) return [];
  const { changes } = git.status;
  const stage = hasChange([...changes.unstaged, ...changes.untracked], path);
  const unstage = hasChange(changes.staged, path);
  const actions: GitFileAction[] = [];
  if (stage) actions.push({ label: FILE_ACTION_LABEL.stage, kind: 'stage', path });
  if (unstage) actions.push({ label: FILE_ACTION_LABEL.unstage, kind: 'unstage', path });
  if (stage) actions.push({ label: FILE_ACTION_LABEL.discard, kind: 'discard', path });
  return actions;
}

function hasChange(changes: GitChange[], path: string): boolean {
  return changes.some((change) => change.path === path);
}

export function gitFileAction(
  git: GitTreeView,
  workspaceId: string | undefined,
  path: string,
  kind: GitFileAction['kind'],
) {
  return gitFileActions(git, workspaceId, path).find((action) => action.kind === kind);
}

export function gitFileMenuView(git: GitTreeView, workspaceId: string | undefined, path?: string) {
  const actions = gitFileActions(git, workspaceId, path);
  return { actions, hidden: actions.length === 0 };
}

export function gitFileContextMenu(event: { preventDefault: () => void }, row: Row, open: (path: string) => void) {
  if (row.kind === 'entry') {
    event.preventDefault();
    open(row.path);
  }
}

export function gitDiscardButtonView(git: GitTreeView, workspaceId: string | undefined, path: string) {
  const action = gitFileAction(git, workspaceId, path, 'discard');
  return { action, hidden: !action, label: action?.label };
}

export function gitDiscardDialogView(state: GitPanelState) {
  const preview = state.confirmation;
  return { hidden: !preview, text: preview ? discardText(preview) : '' };
}

export type GitStagingView = {
  checked: boolean;
  disabled: boolean;
  label: string;
  action?: { kind: 'stage' | 'unstage'; path: string };
};

export function gitStagingView(
  git: GitTreeView,
  workspaceId: string | undefined,
  path: string,
  comparison: 'indexToHead' | 'worktreeToIndex',
  working = false,
): GitStagingView {
  const checked = comparison === 'indexToHead';
  const kind = checked ? 'unstage' : 'stage';
  const available = gitFileAction(git, workspaceId, path, kind);
  return {
    checked,
    disabled: working || !available,
    label: `${FILE_ACTION_LABEL[kind]} ${path}`,
    action: available ? { kind, path } : undefined,
  };
}
export type GitPanelPort = {
  perform: (workspaceId: string, action: GitPanelAction) => Promise<GitPanelRecord>;
  previewDiscard: (workspaceId: string, path: string) => Promise<GitDiscardPreview>;
  /** 重读 Git 状态，交回读到的那次；没有读到（被切换 Workspace 取消）时为空。 */
  refresh: () => Promise<GitTreeStatus | undefined>;
  /** 会改动工作区文件的操作（切换）先过既有的未保存门控；门控不放行就不执行。 */
  gate?: (go: () => Promise<void>) => Promise<void>;
  /** 这类操作结束后，按磁盘核对打开的缓冲。 */
  moved?: () => Promise<void>;
  /** 标记为已解决前读取该文件此刻的磁盘文本；已删除或不是文本时为 null。 */
  inspect?: (path: string) => Promise<string | null>;
};

/** 切换先过界面的未保存门控（规格 86 §3）；会不会换掉工作区文件由宿主在结果里给出（`movedFiles`）。 */
const GATED: ReadonlySet<GitPanelAction['kind']> = new Set(['switchBranch', 'trackBranch']);

export function followGitPanel(port: GitPanelPort, render: (state: GitPanelState) => void) {
  const s: FollowingPanel = { port, render, state: initialGitPanelState(), revision: Symbol() };
  return {
    attach: (workspaceId?: string) => resetPanel(s, workspaceId),
    cancel: () => resetPanel(s, s.state.workspaceId),
    continue: () => confirmPending(s),
    request: (action: GitPanelRequest | undefined) => requestPanel(s, action),
    ask: (confirm: GitConfirm | undefined) => askPanel(s, confirm),
    toolchain: (usable: boolean) => toolchainPanel(s, usable),
    /** 界面此刻显示的 Git 状态（含读取失败、被清空）。 */
    statusShown: (status: GitTreeStatus | undefined) => statusShownPanel(s, status),
  };
}

type FollowingPanel = {
  port: GitPanelPort;
  render: (state: GitPanelState) => void;
  state: GitPanelState;
  revision: symbol;
  /** 项目工具链此刻能否执行；尚未读到时为 undefined，最近一次读取失败时为 false。 */
  toolchain?: boolean;
  /** 界面最近一次显示的 Git 状态。 */
  shown?: GitTreeStatus;
};
type PanelWork =
  | { kind: 'preview'; path: string }
  | { kind: 'inspect'; path: string; inspect: (path: string) => Promise<string | null> }
  | { kind: 'execute'; action: GitPanelAction };
type PanelAnswer =
  | { kind: 'preview'; value: GitDiscardPreview }
  | { kind: 'confirm'; value: GitConfirm }
  | { kind: 'execute'; value: GitPanelRecord };

function resetPanel(s: FollowingPanel, workspaceId?: string) {
  s.revision = Symbol();
  showPanel(s, initialGitPanelState(workspaceId));
}

function toolchainPanel(s: FollowingPanel, usable: boolean) {
  s.toolchain = usable;
  if (usable && s.state.untilToolchain) showPanel(s, initialGitPanelState(s.state.workspaceId));
}

/** 派发前被拒（宿主交回错误或「未启动」）时项目工具链不能执行，就把这条拒绝记为等工具链；尚未读到或读取失败
 * 也按不能执行处理。 */
function refusedWithoutToolchain(s: FollowingPanel, refused: boolean): true | undefined {
  return refused && s.toolchain !== true ? true : undefined;
}

function showPanel(s: FollowingPanel, state: GitPanelState) {
  s.state = state;
  s.render(state);
}

function panelWork(action: GitPanelRequest, inspect: GitPanelPort['inspect']): PanelWork {
  if (action.kind === 'discard') return { kind: 'preview', path: action.path };
  if (action.kind === 'markResolved' && inspect) return { kind: 'inspect', path: action.path, inspect };
  return { kind: 'execute', action };
}

/** 执行并呈现了结果时交回这次的记录；预览、确认、被取代、请求失败或经门控的切换没有记录。 */
function requestPanel(s: FollowingPanel, action: GitPanelRequest | undefined): Promise<GitPanelRecord | undefined> {
  if (!action) return Promise.resolve(undefined);
  const submit = () => submitPanel(s, panelWork(action, s.port.inspect));
  return GATED.has(action.kind) && s.port.gate
    ? s.port.gate(async () => void (await submit())).then(() => undefined)
    : submit();
}

function askPanel(s: FollowingPanel, confirm: GitConfirm | undefined) {
  const workspaceId = s.state.workspaceId;
  if (!confirm || !workspaceId || s.state.working) return;
  showPanel(s, { workspaceId, working: false, confirm });
}

/** 用户确认后执行所确认的那一个动作，一次确认只执行一次。 */
async function confirmPending(s: FollowingPanel) {
  const action = confirmedAction(s.state);
  if (action) await submitPanel(s, { kind: 'execute', action });
}

function confirmedAction(state: GitPanelState): GitPanelAction | undefined {
  const preview = state.confirmation;
  if (preview) return { kind: 'discard', path: preview.path, confirmation: preview.confirmation };
  return state.confirm?.action;
}

async function submitPanel(s: FollowingPanel, work: PanelWork): Promise<GitPanelRecord | undefined> {
  const workspaceId = s.state.workspaceId;
  if (!workspaceId || s.state.working) return;
  const request = Symbol();
  s.revision = request;
  // 放弃前的预览、标记为已解决前的读取都从文件行发起。
  const noticeFor = work.kind === 'execute' ? PLACE[work.action.kind] : 'changes';
  showPanel(s, { workspaceId, working: true });
  try {
    const answer = await performPanel(s.port, workspaceId, work);
    if (request !== s.revision) return;
    await publishPanel(s, workspaceId, answer, noticeFor);
    if (answer.kind === 'execute') return answer.value;
  } catch (error) {
    if (request === s.revision)
      showPanel(s, {
        workspaceId,
        working: false,
        notice: String(error),
        noticeFor,
        basis: s.shown,
        untilToolchain: refusedWithoutToolchain(s, true),
      });
  }
}

async function performPanel(port: GitPanelPort, workspaceId: string, work: PanelWork): Promise<PanelAnswer> {
  if (work.kind === 'preview') return { kind: 'preview', value: await port.previewDiscard(workspaceId, work.path) };
  if (work.kind === 'inspect') {
    const confirm = markerConfirm(work.path, await work.inspect(work.path));
    if (confirm) return { kind: 'confirm', value: confirm };
    return { kind: 'execute', value: await port.perform(workspaceId, { kind: 'markResolved', path: work.path }) };
  }
  return { kind: 'execute', value: await port.perform(workspaceId, work.action) };
}

async function publishPanel(s: FollowingPanel, workspaceId: string, answer: PanelAnswer, noticeFor: GitPanelPlace) {
  if (answer.kind === 'preview') {
    showPanel(s, { workspaceId, working: false, confirmation: answer.value });
  } else if (answer.kind === 'confirm') {
    showPanel(s, { workspaceId, working: false, confirm: answer.value });
  } else {
    await publishRecord(s, workspaceId, answer.value, noticeFor);
  }
}

/** 执行过的操作：呈现结果文字，再重读 Git 状态；换掉了工作区文件就按磁盘核对打开的缓冲。 */
async function publishRecord(s: FollowingPanel, workspaceId: string, record: GitPanelRecord, noticeFor: GitPanelPlace) {
  const result = record.result;
  const blocked = result?.switchBlockers;
  showPanel(s, {
    workspaceId,
    working: true,
    notice: gitPanelResultText(record),
    noticeFor,
    untilToolchain: refusedWithoutToolchain(s, result?.execution.state === 'notStarted'),
    blocked: blocked?.length ? blocked : undefined,
  });
  await rereadAfterOperation(s);
  if (result?.movedFiles) await s.port.moved?.();
}

/** 重读期间仍显示操作前的 Git 状态（票 112），所以操作控件保持禁用到新状态到达；其间切换了 Workspace 或开始了
 * 新的操作，就不再改动面板。重读交回的那次状态是结果文字的基准（票 110），不依赖界面何时把它显示出来。 */
async function rereadAfterOperation(s: FollowingPanel) {
  const revision = s.revision;
  const basis = await s.port.refresh();
  if (revision === s.revision) showPanel(s, { ...s.state, working: false, basis });
}

/** 结果文字只在界面显示的仓库头部状态与基准相同时仍是当前结果（票 110）；读到不同的状态、读取失败或已显示的
 * 状态被清空（手动刷新），结果连同它的阻塞文件与工具链标记一起移除，之后不再回来。 */
function statusShownPanel(s: FollowingPanel, status: GitTreeStatus | undefined) {
  s.shown = status;
  const { workspaceId, working, notice, basis } = s.state;
  if (notice !== undefined && !sameRepository(basis, status)) showPanel(s, { workspaceId, working });
}

/** 「仓库已经变了」只在这里判定：比较 `repository` 整体（HEAD、分支提交、index.lock、进行中的操作、能否提交、
 * 上游），不比较文件改动列表。基准尚未交回时，只有读取失败与清空算变化。 */
function sameRepository(basis: GitTreeStatus | undefined, status: GitTreeStatus | undefined): boolean {
  if (status?.state === 'ready')
    return (
      basis === undefined ||
      (basis.state === 'ready' && JSON.stringify(basis.repository) === JSON.stringify(status.repository))
    );
  return status?.state === 'notRepository' && (basis === undefined || basis.state === 'notRepository');
}

/** 面板此刻在 `place` 处显示的操作结果文字：只在发起操作的控件处显示。结果是否仍是当前结果由面板随显示的
 * Git 状态判定（`statusShown`），这里不再比较。 */
export function gitPanelNotice(state: GitPanelState, place: GitPanelPlace): string | undefined {
  return state.noticeFor === place ? state.notice : undefined;
}

export function discardText(preview: GitDiscardPreview): string {
  if (preview.effect.kind === 'restoreIndex')
    return `将把「${preview.path}」恢复为暂存区版本，尚未暂存的磁盘更改将丢失；已暂存内容保留。`;
  const deleted = `「${preview.path}」的磁盘文件将永久删除，不进入废纸篓；已暂存内容保留。`;
  const source = preview.effect.renamedFrom;
  return source === null ? deleted : `${deleted} 原路径「${source}」仍处于删除状态，刷新后可单独恢复。`;
}

export function gitPanelResultText(record: GitPanelRecord): string {
  const result = record.result;
  if (!result) return gitPanelOutcome(record);
  const output = outputText(result.output);
  const after = result.after.state === 'unavailable' ? `结束时 HEAD 未采集：${result.after.detail}` : '';
  return [gitPanelOutcome(record), output, after, result.switchBlockersUnread].filter(Boolean).join('\n');
}

/** 面板操作的结局一句话；结果尚未记下时不冒充成功或无变化。 */
export function gitPanelOutcome(record: GitPanelRecord): string {
  return record.result ? executionText(record.result.execution) : 'Git 操作结果尚未记下，结局未确认';
}

function outputText(chunks: GitPanelOutput[]): string {
  const decoders = { stdout: new TextDecoder(), stderr: new TextDecoder(), terminal: new TextDecoder() };
  const text = chunks
    .map((chunk) => decoders[chunk.stream].decode(Uint8Array.from(chunk.data), { stream: true }))
    .join('');
  return (
    text +
    Object.values(decoders)
      .map((decoder) => decoder.decode())
      .join('')
  );
}

function executionText(execution: GitPanelExecution): string {
  switch (execution.state) {
    case 'notStarted':
      return `Git 操作未启动：${execution.detail}`;
    case 'uncertain':
      return `Git 操作结果未确认：${execution.detail}`;
    case 'finished':
      return finishedText(execution);
  }
}

/** Git 命令以退出码 0 结束，操作已生效；进程收束未确认只改变结局文字，不改变这一结论。结局文字与 CommitBox
 * 的清空共用这一判定。 */
export function gitPanelSucceeded(execution: GitPanelExecution | undefined): boolean {
  return execution?.state === 'finished' && execution.exit?.kind === 'code' && execution.exit.code === 0;
}

function finishedText(execution: Extract<GitPanelExecution, { state: 'finished' }>): string {
  if (gitPanelSucceeded(execution))
    return execution.collection.state === 'pending'
      ? `Git 命令已退出，进程收束未确认：${execution.collection.detail}`
      : 'Git 操作已完成';
  const exit = execution.exit;
  if (!exit) return 'Git 操作退出未确认';
  return exit.kind === 'signal' ? `Git 操作失败（信号 ${exit.signal}）` : `Git 操作失败（退出码 ${exit.code}）`;
}
