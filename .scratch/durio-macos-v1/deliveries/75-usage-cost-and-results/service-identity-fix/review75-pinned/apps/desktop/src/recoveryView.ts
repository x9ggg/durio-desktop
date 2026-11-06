// 票 72：宿主重开后结束的 Run——原执行已不在、不能重连，继续要由用户明确发起并建立新 Run。
import type { RunSummary } from '@durio/protocol';

/** 宿主重开后结束的 Run 的说明与重建入口；其余 Run 为 null。`selected`：发送框此刻正在继续它的 Task。 */
export function reconciledNote(run: RunSummary, selected: boolean): string | null {
  if (run.reconciledAt === null) return null;
  const next = selected
    ? '发送框正在继续本任务：发送即以新 Run 重建'
    : '需要继续时，选中后在发送框继续本任务，发送即创建新 Run';
  return `宿主重新启动时仍未结束：原执行已随上次退出结束，宿主不会重连、重放工具或恢复旧批准。${next}`;
}
