// 越界审批、补充授权与 Workspace 规则的展示规则（纯函数，票 57）。全部来自宿主记录；界面不形成或推断授权。
import { CLEARED } from './contentCleanupView.ts';
import type {
  AccessAction,
  AccessSource,
  ApprovalAnswer,
  ApprovalDecision,
  ApprovalState,
  ApprovalView,
  RunStatus,
  ToolCallView,
  WorkspaceRules,
} from '@durio/protocol';
import type { Tone } from './runView.ts';

export type ApprovalShown = {
  tone: Tone;
  label: string;
  facts: [string, string][];
  resources: string[];
  purpose: string;
  /** 仍在等待，可以答复。 */
  open: boolean;
  /** 批准时可以同时保存为 Workspace 规则；保留为后台作业（票 66）只对那一个实例，不能保存。 */
  savable: boolean;
};

const ACTION: Record<AccessAction, string> = {
  read: '只读＋执行',
  write: '读写',
  listen: '入站监听（仅此端口，至 Run 结束）',
  keep: '保留为后台作业（不随本 Run 结束，停止或撤销本批准时收束）',
};

/** 一行带语气的文字；`TEXT` 是各语气的文字颜色类。 */
export type ToneText = { tone: Tone; text: string };
export const TEXT: Record<Tone, string> = { ok: 'text-body', err: 'text-err', active: 'text-active' };

/** 一次审批的展示：等待中可答复；其余按真实结局，批准还要看原操作是否已交出。 */
/** `cleared`：所属 Run 的内容已清理（评审修复 P-15），原内容处显示「内容已清理」。 */
export function describeApproval(approval: ApprovalView, tools: ToolCallView[], cleared = false): ApprovalShown {
  const keeps = approval.resources.some((r) => r.action === 'keep');
  const status = approvalStatus(
    approval.state,
    tools.find((t) => t.id === approval.toolCallId),
    keeps,
  );
  return {
    ...status,
    open: approval.state.state === 'pending',
    savable: !keeps,
    facts: [
      ['Run', approval.runId],
      ['命令', cleared ? CLEARED : approval.command],
      ['请求于', new Date(approval.requestedAt).toISOString()],
      ['期限', `${new Date(approval.expiresAt).toISOString()}（到时没有答复即超时，原操作不执行）`],
      ['规则版本', `Workspace 规则 v${approval.ruleVersion}`],
    ],
    resources: cleared
      ? approval.resources.map((r) => `${ACTION[r.action]} · ${CLEARED}`)
      : approval.resources.map((r) => {
          const declared = r.requested === r.resolved ? '' : `（声明为 ${r.requested}）`;
          return `${ACTION[r.action]} · ${r.resolved}${declared}`;
        }),
    purpose: `模型给出的用途（只作说明，不构成授权）：${cleared ? CLEARED : approval.purpose || '未说明'}`,
  };
}

function approvalStatus(
  state: ApprovalState,
  tool: ToolCallView | undefined,
  keeps: boolean,
): { tone: Tone; label: string } {
  switch (state.state) {
    case 'pending':
      return { tone: 'active', label: keeps ? '等你确认 · 保留为后台作业' : '等你确认 · 越界访问' };
    case 'approved':
      return approvedStatus(keeps ? ' · 作业的授权，撤销即停止作业' : scopeText(state.savedAsRule), tool);
    default:
      return { tone: 'err', label: endedText(state) };
  }
}

function scopeText(saved: boolean): string {
  return saved ? ' · 已保存为 Workspace 规则' : ' · 只在本 Run 有效';
}

/** 已批准：原操作已交出即已生效；未执行如实说明原因；尚未交出为等待交出；读不到原操作时不声称已生效。 */
function approvedStatus(scope: string, tool: ToolCallView | undefined): { tone: Tone; label: string } {
  if (tool === undefined) return { tone: 'active', label: `已批准${scope}` };
  if (tool.state.state === 'notStarted') {
    return { tone: 'err', label: `已批准 · 原操作未执行：${tool.state.detail}${scope}` };
  }
  if (tool.state.state === 'running' && tool.supervisorPid === null) {
    return { tone: 'active', label: `已批准 · 等待交出${scope}` };
  }
  return { tone: 'ok', label: `已批准 · 已生效${scope}` };
}

/** 不再等待的审批的结局。 */
function endedText(state: Exclude<ApprovalState, { state: 'pending' } | { state: 'approved' }>): string {
  switch (state.state) {
    case 'denied':
      return '已拒绝 · 原操作未执行';
    case 'expired':
      return '已超时 · 原操作未执行';
    case 'stale':
      return `这条审批已失效 · ${state.detail}`;
    case 'revoked':
      return '已撤销 · 之后的命令不再获得这些资源，依赖它的在途命令已要求停止';
  }
}

/** 用户的答复：批准时带上是否显式保存为 Workspace 规则。 */
export function decision(kind: 'approve' | 'deny', saveAsRule: boolean): ApprovalDecision {
  return kind === 'approve' ? { kind: 'approve', saveAsRule } : { kind: 'deny' };
}

/** 宿主对答复的处理结果。 */
export function answerLine(answer: ApprovalAnswer): { tone: Tone; text: string } {
  switch (answer.kind) {
    case 'applied':
      return { tone: 'ok', text: '答复已记录并生效' };
    case 'repeated':
      return { tone: 'ok', text: '这条答复此前已生效，不会重复执行' };
    case 'refused':
      return { tone: 'err', text: `答复未生效：${refusedText(answer.approval.state)}` };
  }
}

function refusedText(state: ApprovalState): string {
  switch (state.state) {
    case 'approved':
      return '已有不同的答复（已批准）';
    case 'denied':
      return '已有不同的答复（已拒绝）';
    case 'pending':
      return '审批仍在等待';
    default:
      return endedText(state);
  }
}

/** ToolCall 授权中默认范围之外的部分及其来源。 */
export function accessFact(tool: ToolCallView): string {
  if (tool.access.length === 0) return '无（只有 Workspace 与登记的工具链）';
  return tool.access.map((a) => `${ACTION[a.action]} ${a.path}（${sourceText(a.source)}）`).join('；');
}

/** 补充授权的来源。 */
export function sourceText(source: AccessSource): string {
  switch (source.kind) {
    case 'approval':
      return `本 Run 的批准 ${source.approvalId}`;
    case 'rule':
      return `Workspace 规则 #${source.ruleId} · v${source.ruleVersion}`;
    case 'job':
      return `后台作业 ${source.jobId} 的授权`;
  }
}

/**
 * 已交出、仍在运行的命令：本 Run 在它启动后又批准了它边界里没有的授权时，它仍按启动时的 profile 运行，新授权待重启
 * 生效（票 25「profile 静态性」）。尚未交出的命令交出时会带上新授权；已结束的不需要。
 */
export function restartNote(tool: ToolCallView, approvals: ApprovalView[]): string {
  if (tool.state.state !== 'running' || tool.grant === null) return '';
  const has = (id: string) => tool.access.some((a) => a.source.kind === 'approval' && a.source.approvalId === id);
  const widened = approvals.some((a) => a.state.state === 'approved' && !has(a.id));
  return widened ? '本 Run 的授权在此命令启动后扩大：它仍按启动时的边界运行，新授权待重启生效' : '';
}

/**
 * 该 Workspace 保存的规则：版本，以及每条此刻能否生效；每行带规则身份，供删除（票 59）。快照恢复后停用的规则
 * 另可逐条重新启用（票 116）。
 */
export function rulesView(rules: WorkspaceRules | undefined): {
  title: string;
  lines: (ToneText & { ruleId: number | null; reEnable?: true })[];
} {
  if (!rules) return { title: 'Workspace 规则', lines: [] };
  const lines = rules.rules.map((rule) => {
    const base = `#${rule.id} ${ACTION[rule.action]} ${rule.path} · ${rule.purpose}`;
    if (rule.disabled === 'snapshotRestore') {
      return { tone: 'err' as const, text: `${base} · 快照恢复后已停用`, ruleId: rule.id, reEnable: true as const };
    }
    return rule.problem === null
      ? { tone: 'ok' as const, text: base, ruleId: rule.id }
      : { tone: 'err' as const, text: `${base} · 未通过重验，不生效：${rule.problem}`, ruleId: rule.id };
  });
  return {
    title: `Workspace 规则 · v${rules.version}`,
    lines: lines.length === 0 ? [{ tone: 'ok', text: '没有保存的规则：越界访问逐 Run 批准', ruleId: null }] : lines,
  };
}

/** 票 59：仍生效的批准、所属 Run 仍在执行时才可撤销（临时批准只在本 Run 有效，Run 结束后没有可收窄的授权）。 */
export function canRevoke(approval: ApprovalView, run: RunStatus): boolean {
  const live = run.state === 'accepted' || run.state === 'running';
  return live && approval.state.state === 'approved';
}

/** 票 59：宿主对撤销的处理结果。 */
export function revokeLine(answer: ApprovalAnswer): ToneText {
  switch (answer.kind) {
    case 'applied':
      return { tone: 'ok', text: '已撤销：之后的命令不再获得这些资源，依赖它的在途命令已要求停止' };
    case 'repeated':
      return { tone: 'ok', text: '此前已撤销' };
    case 'refused':
      return { tone: 'err', text: `没有撤销：${unrevoked(answer.approval.state)}` };
  }
}

/** 撤销没有生效时审批的实际状态：只有已批准、尚未撤销的才可撤销。 */
function unrevoked(state: ApprovalState): string {
  if (state.state === 'pending') return '审批仍在等待，尚未批准';
  if (state.state === 'approved') return '批准仍有效';
  return endedText(state);
}
