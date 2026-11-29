// 追踪内容清理（票 129）与彻底清除（票 130）：确认框与结果的文案，以及已清理的 Run 在原内容处的显示。
import type {
  CleanupRefusal,
  ContentCleanup,
  CopyChoice,
  InAppCopy,
  RunSelection,
  SkippedRun,
  TraceErasure,
} from '@durio/protocol';

/** 已清理的 Run 在原内容处显示的文字。 */
export const CLEARED = '内容已清理';

/** 命令在内容清理时清去（评审修复 P-2／P-8：工具调用与 Agent 启动的开发服务器），原处显示这句。 */
export function shownCommand(command: string): string {
  return command === '' ? '命令内容已清理' : command;
}

/** `skipped`：不能清理（清除）的每个 Run 与它的原因、出路（评审修复 S-2／D-3），量大时折叠显示。 */
export type CleanupConfirm = { title: string; lines: string[]; skipped: string[]; canConfirm: boolean };

const REFUSAL: Record<CleanupRefusal, string> = {
  running: '尚未结束',
  paused: '已暂停',
  pinned: '有已固定的批次',
  pendingReview: '有待审阅的批次',
  conflict: '有冲突处理中的批次',
  restoring: '有恢复中的批次',
  processesRunning: '启动的命令、开发服务器或后台作业仍在运行',
  processesUnconfirmed: '进程是否已停止尚未确认',
};

/** 不能清理（清除）的每个 Run：身份、原因与出路（评审修复 S-2／D-3）。 */
export function skippedRuns(skipped: SkippedRun[]): string[] {
  return skipped.map((s) => `${s.runId}：${WAY_OUT[s.reason]}`);
}

const WAY_OUT: Record<CleanupRefusal, string> = {
  running: '尚未结束，请先结束它',
  paused: '已暂停，请先结束它',
  pinned: '有已固定的批次，可以取消固定',
  pendingReview: '有待审阅的批次，请先审阅',
  conflict: '有冲突处理中的批次，请先处理冲突',
  restoring: '有恢复中的批次，请等待恢复结束',
  processesRunning: '请先停止该 Run 启动的命令、开发服务器或后台作业',
  processesUnconfirmed: '进程是否已停止尚未确认，请先处理进程恢复',
};

/** 跳过的原因按个数列出，例如「2 个尚未结束、1 个已暂停」。 */
function skipReasons(skipped: SkippedRun[]): string {
  return (Object.keys(REFUSAL) as CleanupRefusal[])
    .map((reason) => [reason, skipped.filter((s) => s.reason === reason).length] as const)
    .filter(([, n]) => n > 0)
    .map(([reason, n]) => `${n} 个${REFUSAL[reason]}`)
    .join('、');
}

/**
 * 应用内确认框（宿主预演的结果）：删什么、留什么、哪些附件仍在本机。逐个选中时有不能清理的 Run 就不能确认，
 * 要先结束它们；按日期选时跳过它们并写明个数与原因。
 */
export function confirmContentCleanup(plan: ContentCleanup, pick: 'runs' | 'before'): CleanupConfirm {
  const { cleared, alreadyCleared, skipped, sharedAttachments } = plan;
  const lines = [
    '将删除：对话、请求、流事件、最终回复、工具参数与结果、附件，以及由它们派生的内容',
    '将保留：Run／Turn 的身份与关系、时间、状态、模型与 Provider、工具名与退出码、用量与费用；合计不变',
    '改动批次与检查点不受影响',
    '删除是普通的文件删除，不是安全擦除',
  ];
  if (sharedAttachments.length > 0) {
    const paths = sharedAttachments.map((a) => a.path ?? '（无路径的附件）').join('、');
    lines.push(`这些附件仍被其他记录引用，因此仍在本机：${paths}`);
  }
  if (plan.copies.length > 0) {
    const named = plan.copies
      .map((c) => `${COPY[c.kind]} ${c.path}（${new Date(c.savedAt).toISOString()}）`)
      .join('、');
    lines.push(
      `这些应用内副本仍可能含被清理的原文：${named}；默认保留；勾选哪一份就删除整份副本`,
      '撤销与清除账本保证从快照恢复后被清理的内容不会回来；已导出的外部副本与 Time Machine 备份由你自己管理',
    );
  }
  if (plan.copiesUnverified) lines.push(plan.copiesUnverified);
  if (alreadyCleared.length > 0) lines.push(`${alreadyCleared.length} 个 Run 已清理过，再清理没有额外效果`);
  const refused = pick === 'runs' && skipped.length > 0;
  if (refused) lines.push(`${skipped.length} 个 Run 不能清理：${skipReasons(skipped)}；本次未清理任何 Run`);
  else if (skipped.length > 0) lines.push(`将跳过 ${skipped.length} 个 Run：${skipReasons(skipped)}`);
  return {
    title: refused ? '不能清理所选 Run 的内容' : `清理 ${cleared.length} 个 Run 的内容`,
    lines,
    skipped: skippedRuns(skipped),
    canConfirm: !refused && cleared.length > 0,
  };
}

/** 清理之后的一行结果。 */
export function cleanupOutcome({ cleared, alreadyCleared, skipped, copies, copiesUnverified }: ContentCleanup): string {
  return [
    `已清理 ${cleared.length} 个 Run 的内容`,
    alreadyCleared.length > 0 ? `${alreadyCleared.length} 个此前已清理` : '',
    skipped.length > 0 ? `跳过 ${skipped.length} 个：${skipReasons(skipped)}` : '',
    ...copies.map(copyOutcome),
    copiesUnverified,
  ]
    .filter(Boolean)
    .join('；');
}

const COPY: Record<TraceErasure['copies'][number]['kind'], string> = {
  snapshot: '迁移前快照',
  failedSnapshot: '保存失败的快照材料',
  replaced: '被替换的库',
};

/**
 * 彻底清除的确认框（宿主预演的结果，票 130）：合计将变为历史不完整、改动不能再恢复、哪些附件仍在本机、哪些应用内
 * 副本仍含这些记录，以及应用控制不了的副本。逐个选中时有不能清除的 Run 就不能确认；按日期选时跳过它们并写明原因。
 */
export function confirmTraceErasure(plan: TraceErasure, pick: 'runs' | 'before'): CleanupConfirm {
  const { erased, skipped, sharedAttachments, copies } = plan;
  const lines = [
    '将删除：这些 Run 的模型请求、Attempt 与用量、工具调用、Run 事件、审批记录，以及只属于它们的 Turn／Session／Task',
    '用量与费用合计将显示「历史不完整」：只留一条只含范围与时间的历史缺口，不含金额与内容',
    '这些 Run 的改动批次与检查点一并删除，这些改动将不能再恢复',
    '保存的 Workspace 规则、工具链登记、模型服务配置与价格版本、磁盘上的项目文件都不变',
  ];
  if (sharedAttachments.length > 0) {
    const paths = sharedAttachments.map((a) => a.path ?? '（无路径的附件）').join('、');
    lines.push(`这些附件仍被其他记录引用，因此仍在本机：${paths}`);
  }
  if (copies.length > 0) {
    const named = copies.map((c) => `${COPY[c.kind]} ${c.path}`).join('、');
    lines.push(`这些应用内副本仍含这些记录：${named}；默认保留；勾选哪一份就删除整份副本`);
  } else if (!plan.copiesUnverified) {
    lines.push('没有其他应用内副本含这些记录');
  }
  if (plan.copiesUnverified) lines.push(plan.copiesUnverified);
  lines.push('已导出的外部副本与 Time Machine 备份不受应用控制，不会被删除', '删除是普通的文件删除，不是安全擦除');
  const refused = pick === 'runs' && skipped.length > 0;
  if (refused) lines.push(`${skipped.length} 个 Run 不能彻底清除：${skipReasons(skipped)}；本次未清理任何 Run`);
  else if (skipped.length > 0) lines.push(`将跳过 ${skipped.length} 个 Run：${skipReasons(skipped)}`);
  return {
    title: refused ? '不能彻底清除所选 Run' : `彻底清除 ${erased.length} 个 Run`,
    lines,
    skipped: skippedRuns(skipped),
    canConfirm: !refused && erased.length > 0,
  };
}

/** 执行时交给宿主的副本选择：只含确认框里列出的副本，删除其中逐份勾选的（评审修复 S-1／D-2）。 */
export function copyChoice(plan: { copies: InAppCopy[] }, ticked: string[]): CopyChoice {
  const shown = plan.copies.map((c) => c.path);
  return { shown, delete: shown.filter((path) => ticked.includes(path)) };
}

/** 一份副本执行之后的结局。 */
function copyOutcome({ path, outcome }: InAppCopy): string {
  switch (outcome?.kind) {
    case 'deleted':
      return `已删除应用内副本 ${path}`;
    case 'kept':
      return `保留 ${path}（未勾选）`;
    case 'notConfirmed':
      return `保留 ${path}（确认之后才出现，未经确认）`;
    case 'failed':
      return `未能删除 ${path}（${outcome.reason}）`;
    default:
      return `保留 ${path}`;
  }
}

/** 彻底清除之后的一行结果：每份应用内副本的结局，以及未能核实副本时的原因。 */
export function erasureOutcome({ erased, skipped, copies, copiesUnverified }: TraceErasure): string {
  return [
    `已彻底清除 ${erased.length} 个 Run，合计显示「历史不完整」`,
    skipped.length > 0 ? `跳过 ${skipped.length} 个：${skipReasons(skipped)}` : '',
    ...copies.map(copyOutcome),
    copiesUnverified,
  ]
    .filter(Boolean)
    .join('；');
}

export type CleanupKind = 'content' | 'erase';

/** 预演得到的确认框：绑定发起预演时的 `workspaceId`，切换 Workspace 后不能再拿去执行。 */
export type AskedCleanup =
  | { kind: 'content'; workspaceId: string; selection: RunSelection; plan: ContentCleanup }
  | { kind: 'erase'; workspaceId: string; selection: RunSelection; plan: TraceErasure };

export type CleanupNotice = { error: boolean; text: string; skipped?: string[] };

export type CleanupBarState = {
  workspaceId: string | undefined;
  choosing: boolean;
  asked: AskedCleanup | undefined;
  ticked: string[];
  busy: boolean;
  notice: CleanupNotice | undefined;
};

export type CleanupBarHost = {
  previewContent: (workspaceId: string, selection: RunSelection) => Promise<ContentCleanup>;
  previewErasure: (workspaceId: string, selection: RunSelection) => Promise<TraceErasure>;
  cleanContent: (workspaceId: string, selection: RunSelection, copies: CopyChoice) => Promise<ContentCleanup>;
  eraseRuns: (workspaceId: string, selection: RunSelection, copies: CopyChoice) => Promise<TraceErasure>;
};

const emptyBar = (workspaceId: string | undefined): CleanupBarState => ({
  workspaceId,
  choosing: false,
  asked: undefined,
  ticked: [],
  busy: false,
  notice: undefined,
});

/**
 * 清除操作栏的控制器：按 Workspace 隔离状态与异步预演。切换 Workspace 会立刻清空确认框、勾选和提示并作废在途
 * 预演；重叠预演只采纳最新一次；确认执行始终使用确认框绑定的 `workspaceId`，跨 Workspace 的旧确认框直接拒绝。
 */
export function followCleanupBar(
  host: CleanupBarHost,
  onState: (state: CleanupBarState) => void,
  onCleaned: () => void,
) {
  let state: CleanupBarState = emptyBar(undefined);
  let epoch = 0;
  let askSeq = 0;
  const set = (change: Partial<CleanupBarState>) => {
    state = { ...state, ...change };
    onState(state);
  };
  return {
    attach(workspaceId: string | undefined) {
      epoch += 1;
      askSeq += 1;
      state = emptyBar(workspaceId);
      onState(state);
    },
    cancel() {
      epoch += 1;
      askSeq += 1;
    },
    openChoices() {
      if (state.workspaceId !== undefined && !state.busy) set({ choosing: true });
    },
    closeChoices() {
      askSeq += 1;
      set({ choosing: false });
    },
    cancelAsked() {
      if (state.busy) return;
      askSeq += 1;
      set({ asked: undefined, ticked: [] });
    },
    toggleCopy(path: string, checked: boolean) {
      const ticked = checked
        ? state.ticked.includes(path)
          ? state.ticked
          : [...state.ticked, path]
        : state.ticked.filter((p) => p !== path);
      set({ ticked });
    },
    async ask(kind: CleanupKind, selection: RunSelection) {
      const workspaceId = state.workspaceId;
      if (workspaceId === undefined || state.busy) return;
      const myEpoch = epoch;
      const mySeq = ++askSeq;
      set({ notice: undefined, choosing: false, asked: undefined, ticked: [] });
      try {
        if (kind === 'content') {
          const plan = await host.previewContent(workspaceId, selection);
          if (myEpoch !== epoch || mySeq !== askSeq) return;
          set({ asked: { kind, workspaceId, selection, plan } });
        } else {
          const plan = await host.previewErasure(workspaceId, selection);
          if (myEpoch !== epoch || mySeq !== askSeq) return;
          set({ asked: { kind, workspaceId, selection, plan } });
        }
      } catch (error) {
        if (myEpoch !== epoch || mySeq !== askSeq) return;
        set({ notice: { error: true, text: String(error) } });
      }
    },
    async confirm(explicit?: AskedCleanup) {
      const asked = explicit ?? state.asked;
      if (!asked || state.busy || asked !== state.asked || asked.workspaceId !== state.workspaceId) return;
      const myEpoch = epoch;
      const targetWorkspace = asked.workspaceId;
      const copies = copyChoice(asked.plan, state.ticked);
      set({ busy: true });
      try {
        if (asked.kind === 'content') {
          const done = await host.cleanContent(targetWorkspace, asked.selection, copies);
          if (myEpoch !== epoch) return;
          set({
            busy: false,
            asked: undefined,
            ticked: [],
            notice: { error: false, text: cleanupOutcome(done), skipped: skippedRuns(done.skipped) },
          });
        } else {
          const done = await host.eraseRuns(targetWorkspace, asked.selection, copies);
          if (myEpoch !== epoch) return;
          set({
            busy: false,
            asked: undefined,
            ticked: [],
            notice: { error: false, text: erasureOutcome(done), skipped: skippedRuns(done.skipped) },
          });
        }
        onCleaned();
      } catch (error) {
        if (myEpoch !== epoch) return;
        // 内容清理的宿主说明自成一句：普通失败写「内容清理未完成：原因」，账本已落盘而提交失败写「当前清理未完成，意图已记账，
        // 恢复后会补做」（裁定 T3／T3b），界面原样显示。
        const text = asked.kind === 'content' ? String(error) : `彻底清除未完成：${String(error)}`;
        set({ busy: false, asked: undefined, ticked: [], notice: { error: true, text } });
      }
    },
  };
}
