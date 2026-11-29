// 每个 Run 一条事件流（票 07、票 19 Q9）：事件按发送顺序从 1 编号，宿主落库后以 runEventsAcked 确认累计序号。
// 未确认的事件留在内存里计数；确认滞后超出上限（事件数、时长或写背压）即视为宿主没能可靠记录，不再产生新的依赖动作。
import type { RunEvent } from '@durio/protocol';
import type { SendEvent } from './control.ts';

/** 确认滞后的上限（票 23：1,000 事件或 5 秒）。 */
export const ACK_LIMITS = { events: 1000, ms: 5000 };

export type RunStream = {
  /** 以下一个序号发出一条事件。 */
  emit: (event: RunEvent) => void;
  /** 宿主确认已持久化到 `seq`（累计）。 */
  acked: (seq: number) => void;
  /** 未确认的事件超出上限或触发写背压；进入滞后状态时通知一次 `onLag`，恢复后再次滞后才再通知。 */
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
  /** 底层写缓冲触发背压时的事件序号；直到写入恢复顺畅或宿主确认到该序号后才清除。 */
  let backpressuredSeq: number | undefined;
  /** 当前是否已就本轮滞后通知过 `onLag`，避免后续每条增量重复触发。 */
  let lagNotified = false;

  const isLate = () => {
    if (backpressuredSeq !== undefined) return true;
    const oldest = unacked[0];
    return unacked.length > limits.events || (oldest !== undefined && now() - oldest.at > limits.ms);
  };

  const lagging = () => {
    const late = isLate();
    if (late) {
      if (!lagNotified) {
        lagNotified = true;
        onLag();
      }
    } else {
      lagNotified = false;
    }
    return late;
  };

  return {
    emit: (event) => {
      seq += 1;
      unacked.push({ seq, at: now() });
      const flushed = send({ type: 'runEvent', runId, seq, event }) !== false;
      if (!flushed) {
        backpressuredSeq = seq;
      } else if (backpressuredSeq !== undefined) {
        backpressuredSeq = undefined;
      }
      lagging();
    },
    acked: (upTo) => {
      unacked = unacked.filter((e) => e.seq > upTo);
      if (backpressuredSeq !== undefined && upTo >= backpressuredSeq) {
        backpressuredSeq = undefined;
      }
      if (!isLate()) lagNotified = false;
    },
    lagging,
  };
}
