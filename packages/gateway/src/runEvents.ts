// 每个 Run 一条事件流（票 07、票 19 Q9）：事件按发送顺序从 1 编号，宿主落库后以 runEventsAcked 确认累计序号。
// 未确认的事件留在内存里计数；确认滞后超出上限（事件数、时长或写背压）即视为宿主没能可靠记录，不再产生新的依赖动作。
import type { RunEvent } from '@durio/protocol';
import type { SendEvent } from './control.ts';

/** 确认滞后的上限（票 23：1,000 事件或 5 秒）。 */
export const ACK_LIMITS = { events: 1000, ms: 5000 };

/**
 * 休眠感知单调时钟（票 175）：
 * - 默认基于单调 `performance.now()`，免疫系统休眠或 NTP 引起的 `Date.now()` 挂钟跳变；
 * - 收到宿主 `PowerState::Sleeping` 时冻结时间推进，`PowerState::Awake` 时按原耗时衔接继续计分；
 * - 仅用于 5s 时间窗口计分，不放宽未确认条数上限（1000）或底层写背压。
 */
export type SleepAwareClock = {
  now: () => number;
  onSleep: () => void;
  onWake: () => void;
  isSleeping: () => boolean;
};

export function createSleepAwareClock(monoNow: () => number = () => performance.now()): SleepAwareClock {
  let sleeping = false;
  let sleepStartedAt = 0;
  let pausedMs = 0;
  return {
    now: () => (sleeping ? sleepStartedAt : monoNow()) - pausedMs,
    onSleep: () => {
      if (sleeping) return;
      sleepStartedAt = monoNow();
      sleeping = true;
    },
    onWake: () => {
      if (!sleeping) return;
      pausedMs += Math.max(0, monoNow() - sleepStartedAt);
      sleeping = false;
    },
    isSleeping: () => sleeping,
  };
}

export type RunStream = {
  /** 以下一个序号发出一条事件，并返回本次分配的单调序号。 */
  emit: (event: RunEvent) => number;
  /** 本流已发出的最高事件序号（尚未发过事件时为 0），随 `Pong` 回报宿主核对（票 175）。 */
  highWater: () => number;
  /** 宿主确认已持久化到 `seq`（累计）。 */
  acked: (seq: number) => void;
  /** 未确认的事件超出上限或触发写背压；进入滞后状态时通知一次 `onLag`，恢复后再次滞后才再通知。 */
  lagging: () => boolean;
  /** 等待宿主确认已持久化至少到 `targetSeq`（例如 `FollowUpAdopted` 落库后再允许下一次 Relay POST）；中止或流关闭时返回 false。 */
  waitForAck: (targetSeq: number, signal?: AbortSignal) => Promise<boolean>;
  /** 关闭事件流并唤醒全部尚未完成的 `waitForAck` 等待者（返回 false）。 */
  close: () => void;
};

export function runStream(
  runId: string,
  send: SendEvent,
  onLag: () => void,
  limits = ACK_LIMITS,
  now: () => number = () => performance.now(),
): RunStream {
  let seq = 0;
  let lastAckedSeq = 0;
  let closed = false;
  /** 未确认的事件：序号与发出时间，按序号递增。 */
  let unacked: { seq: number; at: number }[] = [];
  /** 等待特定 seq 被宿主确认的挂起承诺。 */
  let ackWaiters: Array<{ seq: number; resolve: (acked: boolean) => void }> = [];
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

  const settleAckWaiters = (upTo: number) => {
    if (ackWaiters.length === 0) return;
    const remaining: typeof ackWaiters = [];
    for (const waiter of ackWaiters) {
      if (waiter.seq <= upTo) waiter.resolve(true);
      else remaining.push(waiter);
    }
    ackWaiters = remaining;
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
      return seq;
    },
    highWater: () => seq,
    acked: (upTo) => {
      if (upTo > lastAckedSeq) lastAckedSeq = upTo;
      unacked = unacked.filter((e) => e.seq > upTo);
      if (backpressuredSeq !== undefined && upTo >= backpressuredSeq) {
        backpressuredSeq = undefined;
      }
      settleAckWaiters(lastAckedSeq);
      if (!isLate()) lagNotified = false;
    },
    lagging,
    waitForAck: (targetSeq, signal) => {
      if (lastAckedSeq >= targetSeq) return Promise.resolve(true);
      if (closed || signal?.aborted) return Promise.resolve(false);
      return new Promise<boolean>((resolve) => {
        const onAbort = () => {
          ackWaiters = ackWaiters.filter((w) => w !== waiter);
          resolve(false);
        };
        const waiter = {
          seq: targetSeq,
          resolve: (ok: boolean) => {
            signal?.removeEventListener('abort', onAbort);
            resolve(ok);
          },
        };
        signal?.addEventListener('abort', onAbort, { once: true });
        ackWaiters.push(waiter);
      });
    },
    close: () => {
      if (closed) return;
      closed = true;
      const pending = ackWaiters;
      ackWaiters = [];
      for (const waiter of pending) waiter.resolve(false);
    },
  };
}
