import type { GitTreeView } from './gitTreeView.ts';
import type { Row } from './fileTreeView.ts';
import type {
  GitChange,
  GitDiscardPreview,
  GitPanelAction,
  GitPanelExecution,
  GitPanelOutput,
  GitPanelRecord,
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
  confirmation?: GitDiscardPreview;
  /** 切换被 Git 拒绝时会被覆盖的未提交文件。 */
  blocked?: string[];
};
export type GitPanelRequest = Exclude<GitPanelAction, { kind: 'discard' }> | { kind: 'discard'; path: string };
export type GitFileAction = { label: string; kind: 'stage' | 'unstage' | 'discard'; path: string };
const FILE_ACTION_LABEL = { stage: '暂存整个文件', unstage: '取消暂存整个文件', discard: '放弃更改…' };

export function initialGitPanelState(workspaceId?: string): GitPanelState {
  return { workspaceId, working: false };
}

export function gitFileActions(git: GitTreeView, workspaceId: string | undefined, path = ''): GitFileAction[] {
  if (!workspaceId || git.workspaceId !== workspaceId || git.status?.state !== 'ready') return [];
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
  return changes.some((change) => change.path === path && change.status !== 'conflict');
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
  refresh: () => Promise<void>;
  /** 会改动工作区文件的操作（切换）先过既有的未保存门控；门控不放行就不执行。 */
  gate?: (go: () => Promise<void>) => Promise<void>;
  /** 这类操作结束后，按磁盘核对打开的缓冲。 */
  moved?: () => Promise<void>;
};

const MOVES_FILES: ReadonlySet<GitPanelAction['kind']> = new Set(['switchBranch', 'trackBranch']);

export function followGitPanel(port: GitPanelPort, render: (state: GitPanelState) => void) {
  const s: FollowingPanel = { port, render, state: initialGitPanelState(), revision: Symbol() };
  return {
    attach: (workspaceId?: string) => resetPanel(s, workspaceId),
    cancel: () => resetPanel(s, s.state.workspaceId),
    continue: () => confirmDiscard(s),
    request: (action: GitPanelRequest | undefined) => requestPanel(s, action),
  };
}

type FollowingPanel = {
  port: GitPanelPort;
  render: (state: GitPanelState) => void;
  state: GitPanelState;
  revision: symbol;
};
type PanelWork = { kind: 'preview'; path: string } | { kind: 'execute'; action: GitPanelAction };
type PanelAnswer = { kind: 'preview'; value: GitDiscardPreview } | { kind: 'execute'; value: GitPanelRecord };

function resetPanel(s: FollowingPanel, workspaceId?: string) {
  s.revision = Symbol();
  showPanel(s, initialGitPanelState(workspaceId));
}

function showPanel(s: FollowingPanel, state: GitPanelState) {
  s.state = state;
  s.render(state);
}

function panelWork(action: GitPanelRequest): PanelWork {
  return action.kind === 'discard' ? { kind: 'preview', path: action.path } : { kind: 'execute', action };
}

function requestPanel(s: FollowingPanel, action: GitPanelRequest | undefined) {
  if (!action) return Promise.resolve();
  const submit = () => submitPanel(s, panelWork(action));
  return MOVES_FILES.has(action.kind) && s.port.gate ? s.port.gate(submit) : submit();
}

async function confirmDiscard(s: FollowingPanel) {
  const preview = s.state.confirmation;
  if (!preview) return;
  await submitPanel(s, {
    kind: 'execute',
    action: { kind: 'discard', path: preview.path, confirmation: preview.confirmation },
  });
}

async function submitPanel(s: FollowingPanel, work: PanelWork) {
  const workspaceId = s.state.workspaceId;
  if (!workspaceId || s.state.working) return;
  const request = Symbol();
  s.revision = request;
  showPanel(s, { workspaceId, working: true });
  try {
    const answer = await performPanel(s.port, workspaceId, work);
    if (request !== s.revision) return;
    await publishPanel(s, workspaceId, answer);
  } catch (error) {
    if (request === s.revision) showPanel(s, { workspaceId, working: false, notice: String(error) });
  }
}

async function performPanel(port: GitPanelPort, workspaceId: string, work: PanelWork): Promise<PanelAnswer> {
  if (work.kind === 'preview') return { kind: 'preview', value: await port.previewDiscard(workspaceId, work.path) };
  return { kind: 'execute', value: await port.perform(workspaceId, work.action) };
}

async function publishPanel(s: FollowingPanel, workspaceId: string, answer: PanelAnswer) {
  if (answer.kind === 'preview') {
    showPanel(s, { workspaceId, working: false, confirmation: answer.value });
  } else {
    const blocked = answer.value.result?.switchBlockers;
    showPanel(s, {
      workspaceId,
      working: false,
      notice: gitPanelResultText(answer.value),
      blocked: blocked?.length ? blocked : undefined,
    });
    await s.port.refresh();
    if (MOVES_FILES.has(answer.value.action.kind)) await s.port.moved?.();
  }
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
  return [gitPanelOutcome(record), output, after].filter(Boolean).join('\n');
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

function finishedText(execution: Extract<GitPanelExecution, { state: 'finished' }>): string {
  const exit = execution.exit;
  if (!exit) return 'Git 操作退出未确认';
  if (exit.kind === 'signal') return `Git 操作失败（信号 ${exit.signal}）`;
  if (exit.code !== 0) return `Git 操作失败（退出码 ${exit.code}）`;
  return execution.collection.state === 'pending'
    ? `Git 命令已退出，进程收束未确认：${execution.collection.detail}`
    : 'Git 操作已完成';
}
