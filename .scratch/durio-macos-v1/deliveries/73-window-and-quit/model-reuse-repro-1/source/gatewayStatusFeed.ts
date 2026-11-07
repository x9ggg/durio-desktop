import type { GatewayStatusUpdate } from '@durio/protocol';

/** 宿主状态的两种来源：事件订阅（resolve 时已注册）与当前快照。 */
export type GatewayStatusBridge = {
  subscribe: (onEvent: (update: GatewayStatusUpdate) => void) => Promise<() => void>;
  snapshot: () => Promise<GatewayStatusUpdate>;
};

/**
 * 跟随宿主的 Gateway 状态。先等订阅注册完成再取快照，之后的变化必然经事件送达；
 * 快照与事件按宿主的单调 `revision` 合并，只采用更新的一条，迟到的旧快照不会回退状态。
 * 返回的函数停止跟随，并注销（可能尚未注册完成的）订阅。
 */
export function followGatewayStatus(
  bridge: GatewayStatusBridge,
  onUpdate: (update: GatewayStatusUpdate) => void,
  onError: (error: unknown) => void,
): () => void {
  let latest = -1;
  let stopped = false;
  const accept = (update: GatewayStatusUpdate) => {
    if (stopped || update.revision <= latest) return;
    latest = update.revision;
    onUpdate(update);
  };
  const subscription = bridge.subscribe(accept);
  subscription
    .then(() => bridge.snapshot())
    .then(accept, (error: unknown) => {
      if (!stopped) onError(error);
    });
  return () => {
    stopped = true;
    void subscription.then(
      (unsubscribe) => unsubscribe(),
      () => {},
    );
  };
}
