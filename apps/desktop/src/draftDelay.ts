/** 去抖只负责尚未交出的草稿；已交出的写入由编辑器的文件队列等待。 */
export function delayDrafts(persist: (key: string) => void, defer: (work: () => void) => () => void) {
  const pending = new Map<string, () => void>();
  let paused = false;
  const remove = (key: string) => {
    pending.get(key)?.();
    pending.delete(key);
  };
  const queue = (key: string, valid: () => boolean = () => true) => {
    remove(key);
    if (paused) return;
    pending.set(
      key,
      defer(() => {
        if (paused || !valid()) return;
        pending.delete(key);
        persist(key);
      }),
    );
  };
  return {
    queue,
    remove,
    pause: () => {
      paused = true;
      for (const key of pending.keys()) remove(key);
    },
    resume: (keys: Iterable<string>) => {
      paused = false;
      for (const key of keys) queue(key);
    },
  };
}
