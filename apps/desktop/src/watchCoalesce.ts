/** 文件监听／Run 变化／窗口聚焦的统一防抖窗口（毫秒）；所有事件驱动重读共用这一处定义。 */
export const WATCH_COALESCE_MS = 75;

export type WatchCoalescerOptions<T> = {
  read: () => Promise<T>;
  onValue: (value: T) => void;
  onError: (error: unknown) => void;
  delayMs?: number;
};

export type WatchCoalescer = {
  /** 立即触发读取；若已有在途读取，则合流为当前读取结束后的单次续读。 */
  refresh: () => void;
  /** 经防抖窗口合流后触发读取；用于高频文件监听、Run 变化与窗口聚焦事件。 */
  schedule: () => void;
  /** 取消待触发计时器并令所有在途结果（含错误）失效。 */
  cancel: () => void;
};

/**
 * 防抖＋单飞合流器（票 140）：同一时间最多只有 1 个读取在途，高频事件在防抖窗口内合并，
 * 在途期间到达的新事件合并为结束后至多 1 次续读；同会话内已完成的读取结果始终应用，不被后续事件静默丢弃。
 */
export function createWatchCoalescer<T>(options: WatchCoalescerOptions<T>): WatchCoalescer {
  const delay = options.delayMs ?? WATCH_COALESCE_MS;
  let session = Symbol();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let inFlight = false;
  let pending: 'none' | 'scheduled' | 'immediate' = 'none';

  function armTimer() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      if (!inFlight) start();
    }, delay);
  }

  function flushPending(mine: symbol) {
    if (mine !== session) return;
    if (pending === 'immediate') {
      start();
    } else if (pending === 'scheduled') {
      pending = 'none';
      armTimer();
    }
  }

  function start() {
    clearTimeout(timer);
    timer = undefined;
    pending = 'none';
    inFlight = true;
    const mine = session;
    void options.read().then(
      (value) => {
        if (mine !== session) return;
        inFlight = false;
        options.onValue(value);
        flushPending(mine);
      },
      (error: unknown) => {
        if (mine !== session) return;
        inFlight = false;
        options.onError(error);
        flushPending(mine);
      },
    );
  }

  return {
    refresh() {
      if (inFlight) {
        pending = 'immediate';
        return;
      }
      start();
    },
    schedule() {
      if (inFlight) {
        if (pending === 'none') pending = 'scheduled';
        return;
      }
      armTimer();
    },
    cancel() {
      session = Symbol();
      clearTimeout(timer);
      timer = undefined;
      inFlight = false;
      pending = 'none';
    },
  };
}
