// 追踪内容清理（票 129）：确认框与结果的文案，以及已清理的 Run 在原内容处的显示。
import type { CleanupRefusal, ContentCleanup, SkippedRun } from '@durio/protocol';

/** 已清理的 Run 在原内容处显示的文字。 */
export const CLEARED = '内容已清理';

export type CleanupConfirm = { title: string; lines: string[]; canConfirm: boolean };

const REFUSAL: Record<CleanupRefusal, string> = { running: '尚未结束', paused: '已暂停' };

/** 跳过的原因按个数列出，例如「2 个尚未结束、1 个已暂停」。 */
function skipReasons(skipped: SkippedRun[]): string {
  return (['running', 'paused'] as const)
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
  if (alreadyCleared.length > 0) lines.push(`${alreadyCleared.length} 个 Run 已清理过，再清理没有额外效果`);
  const refused = pick === 'runs' && skipped.length > 0;
  if (refused) lines.push(`${skipped.length} 个 Run 不能清理：${skipReasons(skipped)}；请先结束它们`);
  else if (skipped.length > 0) lines.push(`将跳过 ${skipped.length} 个 Run：${skipReasons(skipped)}`);
  return { title: `清理 ${cleared.length} 个 Run 的内容`, lines, canConfirm: !refused && cleared.length > 0 };
}

/** 清理之后的一行结果。 */
export function cleanupOutcome({ cleared, alreadyCleared, skipped }: ContentCleanup): string {
  return [
    `已清理 ${cleared.length} 个 Run 的内容`,
    alreadyCleared.length > 0 ? `${alreadyCleared.length} 个此前已清理` : '',
    skipped.length > 0 ? `跳过 ${skipped.length} 个：${skipReasons(skipped)}` : '',
  ]
    .filter(Boolean)
    .join('；');
}
