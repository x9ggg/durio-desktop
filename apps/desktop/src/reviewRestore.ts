import type { RestoreChanges, RestoreOutcome } from '@durio/protocol';

/**
 * 恢复结局中至少有一项已写入磁盘或写入效果未知（含中断未记下结局的项）时返回 true，
 * 用于在恢复结束后显式触发 Git 状态重读（票 140）。
 */
export function restoreMayHaveChangedDisk(outcome: RestoreOutcome): boolean {
  return (
    outcome.outcome === 'done' &&
    outcome.restore.items.some(
      (item) => item.outcome === null || item.outcome.outcome === 'restored' || item.outcome.outcome === 'unknown',
    )
  );
}

export type ExecuteRestoreDeps = {
  restore: (request: RestoreChanges) => Promise<RestoreOutcome>;
  onOutcome: (outcome: RestoreOutcome, request: RestoreChanges) => void;
  refreshReviews: () => void;
  rereadGit: () => Promise<unknown>;
  onError: (error: unknown) => void;
};

/** 执行恢复请求：记录结局、刷新批次审阅，并在磁盘可能已变化时显式触发 Git 状态重读。 */
export async function executeRestore(request: RestoreChanges, deps: ExecuteRestoreDeps): Promise<void> {
  try {
    const outcome = await deps.restore(request);
    deps.onOutcome(outcome, request);
    deps.refreshReviews();
    if (restoreMayHaveChangedDisk(outcome)) void deps.rereadGit();
  } catch (error: unknown) {
    deps.onError(error);
  }
}
