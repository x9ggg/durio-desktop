import type { ConfirmProcessRelease, ProcessRecovery, UserProcessRelease } from '@durio/protocol';

export function userReleaseLine(release?: UserProcessRelease): string | null {
  if (!release?.applies) return null;
  return `用户确认、未经核对 · 此对象的 Workspace 写入占用已解除（${release.note}）；原进程收束记录仍未经核对`;
}

/** 用户解除的展示与确认请求；输入始终绑定展示的具体对象。 */
export function releaseRequest(
  item: ProcessRecovery,
  stopped: boolean,
  explanation: string,
  busy = false,
): ConfirmProcessRelease | null {
  const note = explanation.trim();
  if (busy || !item.canConfirm || !stopped || !note || [...note].length > 1000) return null;
  return { recoveryId: item.id, runId: item.runId, target: item.target, processesStopped: true, note };
}

export function releaseCard(item: ProcessRecovery, opened: boolean) {
  const subject =
    item.target.kind === 'toolCall'
      ? `ToolCall ${item.target.toolCallId}`
      : `实例 ${item.target.instanceId}（终端 ${item.target.sessionId}）`;
  const scope = item.runId !== null ? `Run ${item.runId}` : item.jobId ? `独立后台作业 ${item.jobId}` : '独立后台作业';
  return {
    title: item.release?.applies ? '用户确认、未经核对' : '原收束记录待核对',
    subject: `${scope} · ${subject}`,
    canOpen: item.canConfirm && !opened,
    canSubmit: item.canConfirm && opened,
  };
}

export function savingLabel(busy: boolean): string {
  return busy ? '正在保存确认…' : '保存用户确认并解除此对象占用';
}

/** 原记录与用户裁定分别呈现；不据 PID 或目录线索判断当前进程是否存在。 */
export function releaseLines(item: ProcessRecovery): string[] {
  const identity = `已存 PID：${item.processLeader ?? '未记录'}；启动时刻（微秒）：${item.processStarted ?? '未记录'}`;
  const members = item.collection.state === 'pending' ? item.collection.running.join('、') : '';
  const lines = [identity, `原进程组已存成员 PID（历史记录）：${members || '没有已存成员 PID'}`];
  if (item.release) {
    lines.push(`用户确认、未经核对 · ${new Date(item.release.confirmedAt).toLocaleString()}`);
    lines.push(`说明：${item.release.note}`);
    if (!item.release.applies) lines.push('对象状态已变化，历史确认不适用于当前对象');
  } else if (!item.canConfirm) {
    lines.push('当前不能沿用此确认入口：写入占用尚在恢复，或原对象已变化、已有核对结果');
  }
  return lines;
}
