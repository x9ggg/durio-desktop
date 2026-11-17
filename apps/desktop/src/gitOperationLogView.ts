import type {
  GitCapture,
  GitCommitMark,
  GitLogEntry,
  GitOperationLog,
  GitPanelAction,
  GitPanelRecord,
  RunSummary,
} from '@durio/protocol';
import { gitEffectFacts } from './gitEffectView.ts';
import { gitPanelOutcome } from './gitPanelView.ts';
import { detachedHeadText } from './gitTreeView.ts';
import type { Picked } from './turnContextView.ts';

export const OPERATION_LOG_SCOPE =
  '只含你在面板发起的操作与 Run 期间观察到的 Git 效果；Run 之外由终端或外部程序造成的变化不记录。';

/** 「操作记录」或提交历史里的跳转目标：某个 Run 的某次 ToolCall。 */
export type ToolCallTarget = { runId: string; toolCallId: string };

export type LogRow = { key: string; time: string; title: string; facts: [string, string][]; jump?: ToolCallTarget };

/** 宿主已按时间合并的两类条目，逐条呈现。 */
export function operationLogRows(log: GitOperationLog): LogRow[] {
  return log.entries.map(logRow);
}

function logRow(entry: GitLogEntry): LogRow {
  if (entry.kind === 'panel') return panelRow(entry.record);
  return {
    key: `effect:${entry.toolCallId}`,
    time: logTime(entry.at),
    title: `Run 期间 · ToolCall ${entry.tool}`,
    facts: gitEffectFacts(entry.observation),
    jump: { runId: entry.runId, toolCallId: entry.toolCallId },
  };
}

function panelRow(record: GitPanelRecord): LogRow {
  return {
    key: `panel:${record.id}`,
    time: logTime(record.startedAt),
    title: `面板 · ${actionText(record.action)}`,
    facts: [
      ['结果', gitPanelOutcome(record)],
      ['HEAD', `${position(record.before)} → ${afterText(record)}`],
    ],
  };
}

type ActionTexts = { [K in GitPanelAction['kind']]: (action: Extract<GitPanelAction, { kind: K }>) => string };

/** 每种面板操作的名称与目标；新增操作时类型要求在这里补上。 */
const ACTION_TEXT: ActionTexts = {
  init: () => '初始化 Git',
  stage: (action) => `暂存 ${action.path}`,
  unstage: (action) => `取消暂存 ${action.path}`,
  discard: (action) => `放弃更改 ${action.path}`,
  createBranch: (action) => `创建分支 ${action.name}`,
  switchBranch: (action) => `切换分支 ${action.name}`,
  trackBranch: (action) => `跟踪远端分支 ${action.remote}`,
  commit: (action) => `提交「${action.message.split('\n')[0]}」`,
  markResolved: (action) => `标记为已解决 ${action.path}`,
  continue: () => '继续进行中的 Git 操作',
  abort: () => '中止进行中的 Git 操作',
};

function actionText(action: GitPanelAction): string {
  return (ACTION_TEXT[action.kind] as (action: GitPanelAction) => string)(action);
}

function afterText(record: GitPanelRecord): string {
  const after = record.result?.after;
  if (!after) return '未记下';
  return after.state === 'unavailable' ? `未采集：${after.detail}` : position(after.position);
}

function position(capture: GitCapture | null): string {
  if (!capture) return '不是 Git 仓库';
  if (capture.head === null) return `${capture.branch}（尚无提交）`;
  return capture.branch === null ? detachedHeadText(capture.head) : `${capture.branch}@${capture.head.slice(0, 8)}`;
}

function logTime(millis: number): string {
  return new Date(millis)
    .toISOString()
    .replace('T', ' ')
    .replace(/\.\d{3}Z$/, ' UTC');
}

/** 提交历史的 durio 标记；面板或终端里做的提交没有标记。 */
export function historyMark(sha: string, marks: GitCommitMark[]): { label: string; jump: ToolCallTarget } | undefined {
  const mark = marks.find((candidate) => candidate.sha === sha);
  return (
    mark && {
      label: mark.attributionUncertain ? 'durio · 归属不确定' : 'durio',
      jump: { runId: mark.runId, toolCallId: mark.toolCallId },
    }
  );
}

/** 跳转到 ToolCall：在 Run 列表里选中它的 Run 与 Task；Run 不在列表里时没有选择。 */
export function toolCallJump(runs: RunSummary[], target: ToolCallTarget): Picked | undefined {
  const run = runs.find((candidate) => candidate.id === target.runId);
  return run && { workspaceId: run.workspaceId, run: run.id, task: run.taskId };
}

export type LogView = { log: GitOperationLog; error?: string };

export function emptyLogView(): LogView {
  return { log: { entries: [], marks: [] } };
}

/** 读取「操作记录」：失败时清空并给出原因，较早的读取与卸载后的结果不覆盖当前内容。 */
export function operationLogFlow(read: () => Promise<GitOperationLog>, render: (view: LogView) => void) {
  let revision = Symbol();
  async function refresh() {
    const mine = (revision = Symbol());
    let next: LogView;
    try {
      next = { log: await read() };
    } catch (error) {
      next = { ...emptyLogView(), error: String(error) };
    }
    if (mine === revision) render(next);
  }
  function dispose() {
    revision = Symbol();
  }
  return { refresh, dispose };
}

export const FOCUS_TOOL_CALL = 'durio:focus-tool-call';

/** 从提交历史或「操作记录」请求跳到某次 ToolCall；Run 列表收到后选中它。 */
export function jumpToToolCall(target: ToolCallTarget, events: EventTarget = window) {
  events.dispatchEvent(new CustomEvent<ToolCallTarget>(FOCUS_TOOL_CALL, { detail: target }));
}

export function followToolCallJumps(
  events: EventTarget,
  runs: () => RunSummary[],
  select: (picked: Picked, toolCallId: string) => void,
): () => void {
  const jump = (event: Event) => {
    const target = (event as CustomEvent<ToolCallTarget>).detail;
    const picked = toolCallJump(runs(), target);
    if (picked) select(picked, target.toolCallId);
  };
  events.addEventListener(FOCUS_TOOL_CALL, jump);
  return () => events.removeEventListener(FOCUS_TOOL_CALL, jump);
}

export function revealFocused(focused: boolean, element: Pick<HTMLElement, 'scrollIntoView'> | null) {
  if (focused) element?.scrollIntoView({ block: 'center' });
}
