// 每个 Run 一条事件流（票 07、票 19 Q9）：事件按发送顺序从 1 编号，宿主落库后以 runEventsAcked 确认累计序号。
// 未确认的事件留在内存里计数；确认滞后超出上限（事件数或时长）即视为宿主没能可靠记录，不再产生新的依赖动作。
import type { RunEvent } from '@durio/protocol';
import type { SendEvent } from './control.ts';

/** 确认滞后的上限（票 23：1,000 事件或 5 秒）。 */
export const ACK_LIMITS = { events: 1000, ms: 5000 };

export type RunStream = {
  /** 以下一个序号发出一条事件。 */
  emit: (event: RunEvent) => void;
  /** 宿主确认已持久化到 `seq`（累计）。 */
  acked: (seq: number) => void;
  /** 未确认的事件超出上限；超出时同时告知本 Run 停止（每次发现都告知，停止本身可重复）。 */
  lagging: () => boolean;
};

export function runStream(
  runId: string,
  send: SendEvent,
  onLag: () => void,
  limits = ACK_LIMITS,
  now = Date.now,
): RunStream {
  let seq = 0;
  /** 未确认的事件：序号与发出时间，按序号递增。 */
  let unacked: { seq: number; at: number }[] = [];
  const lagging = () => {
    const oldest = unacked[0];
    const late = unacked.length > limits.events || (oldest !== undefined && now() - oldest.at > limits.ms);
    if (late) onLag();
    return late;
  };
  return {
    emit: (event) => {
      seq += 1;
      unacked.push({ seq, at: now() });
      send({ type: 'runEvent', runId, seq, event });
      lagging();
    },
    acked: (upTo) => {
      unacked = unacked.filter((e) => e.seq > upTo);
    },
    lagging,
  };
}
