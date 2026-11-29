// 把一个工具请求交给宿主执行并等它的唯一回复（票 45 Host Tool Execution；票 61 文件工具的每一步同样如此）。
// 请求与回复以 Pi 的 toolCallId 关联；Pi 中止或超时时请宿主停止，仍等宿主的回复（宿主另行记录实际结局）。
// 宿主只交回完整输出的 Blob 引用，这里经读取短连接取回并核对；取不回时报告宿主并中止本 Run。
import type { RunEvent, ToolExecResult, ToolOutputRef } from '@durio/protocol';
import type { RunStream } from './runEvents.ts';

/** 等待宿主回复的单个 ToolCall：正常回复交由 `resolve`，覆盖或 Run 结束时经 `reject` 清理定时器与监听。 */
export type ToolWaiter = {
  runId: string;
  resolve: (result: ToolExecResult) => void;
  reject: (error: Error) => void;
};
/** 等待宿主回复的 ToolCall，按 `runId` 与 Pi 的 toolCallId。 */
export type ToolWaiters = Map<string, ToolWaiter>;
export const waiterKey = (runId: string, callId: string) => `${runId}\n${callId}`;

/** 清理并拒绝属于指定 Run 的全部未决等待者，释放定时器与 AbortSignal 监听。 */
export function clearRunWaiters(waiters: ToolWaiters, runId: string, detail: string) {
  for (const [key, waiter] of [...waiters]) {
    if (waiter.runId !== runId) continue;
    waiters.delete(key);
    waiter.reject(new Error(detail));
  }
}

/** 取回宿主保存的完整输出；取不回时的处理（报告宿主并中止本 Run）。 */
export type ToolOutputs = {
  read: (callId: string, ref: ToolOutputRef) => Promise<Buffer>;
  unreadable: (callId: string, detail: string) => void;
};

/** 一个 Run 交给宿主执行工具所需的共享状态。 */
export type HostLink = { runId: string; waiters: ToolWaiters; events: RunStream; outputs: ToolOutputs };

/**
 * Responses 协议里的工具调用标识。Pi 1.4.0 的 toolCallId 是 `${call_id}|${item.id}`，把结果发回模型时
 * 取第一段（pi-ai `api/openai-responses-shared.js`）；宿主用它把后续模型请求关联到 ToolCall。
 */
export function modelCallId(toolCallId: string): string {
  return toolCallId.split('|')[0]!;
}

export const ACK_LAG = '宿主没有及时确认已记录的事件，不再交出新命令';

/** 宿主的回复，以及 Pi 是否在等待期间请求过停止（`aborted`／`timeout:<秒>`）。 */
export type HostAnswer = { result: ToolExecResult; stopped: string | undefined };

/**
 * 发出 `request` 并等宿主以同一 toolCallId 回复。已中止时不发；宿主确认事件滞后时不发（不再交出依赖它们的动作，
 * 本 Run 同时被告知停止）。等待期间中止或到达 Pi 给的超时（秒），请宿主停止该调用，仍等回复。
 */
export function askHost(
  link: HostLink,
  callId: string,
  request: RunEvent,
  { signal, timeout }: { signal?: AbortSignal; timeout?: number } = {},
): Promise<HostAnswer> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(new Error('aborted'));
    if (link.events.lagging()) return reject(new Error(ACK_LAG));
    const key = waiterKey(link.runId, callId);
    const existing = link.waiters.get(key);
    if (existing) {
      link.waiters.delete(key);
      existing.reject(new Error(`duplicate tool call waiter replaced: ${callId}`));
    }
    let stopped: string | undefined;
    let settled = false;
    const unwatch = watchStop(signal, timeout, (reason) => {
      stopped ??= reason;
      link.events.emit({ type: 'toolExecCancelled', callId });
    });
    const finish = (done: () => void) => {
      if (settled) return;
      settled = true;
      if (link.waiters.get(key) === waiter) link.waiters.delete(key);
      unwatch();
      done();
    };
    const waiter: ToolWaiter = {
      runId: link.runId,
      resolve: (result) => finish(() => resolve({ result, stopped })),
      reject: (error) => finish(() => reject(error)),
    };
    link.waiters.set(key, waiter);
    try {
      link.events.emit(request);
    } catch (error) {
      waiter.reject(error instanceof Error ? error : new Error(String(error)));
    }
  });
}

/** 中止或到达 Pi 给的超时（秒）时调用 `stop`；返回取消监听的函数。 */
function watchStop(signal: AbortSignal | undefined, timeout: number | undefined, stop: (reason: string) => void) {
  const onAbort = () => stop('aborted');
  const timer = timeout === undefined ? undefined : setTimeout(() => stop(`timeout:${timeout}`), timeout * 1000);
  signal?.addEventListener('abort', onAbort, { once: true });
  return () => {
    clearTimeout(timer);
    signal?.removeEventListener('abort', onAbort);
  };
}

/** 取回完整输出；取不回时报告宿主并中止本 Run，不把任何内容交给 Pi。 */
export async function fetched(callId: string, ref: ToolOutputRef, outputs: ToolOutputs) {
  try {
    return await outputs.read(callId, ref);
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    outputs.unreadable(callId, detail);
    throw new Error(`工具输出没能完整取回：${detail}`);
  }
}
