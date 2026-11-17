// 进行中的 Git 操作的「继续」与「中止」（票 99）；文案与可用性来自 gitOperationView，判定在宿主。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import type { GitInProgress } from '@durio/protocol';
import { latestOnly } from './gitBranchView.ts';
import { gitOperationView } from './gitOperationView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

/** 当前 Workspace 的进行中操作；仓库状态或面板操作变化后重读，读不出时不保留旧结果。 */
export function useGitInProgress(workspaceId: string | undefined, revision: unknown, working: boolean) {
  const [progress, setProgress] = useState<GitInProgress>();
  useEffect(() => {
    const latest = latestOnly(setProgress);
    setProgress(undefined);
    if (workspaceId)
      invoke<GitInProgress>('git_in_progress', { workspaceId }).then(latest.show, () => latest.show(undefined));
    return latest.cancel;
  }, [workspaceId, revision, working]);
  return progress;
}

export function GitOperationBar({ progress, panel }: { progress: GitInProgress | undefined; panel: GitPanelControls }) {
  const view = gitOperationView(progress, panel.state.working);
  return (
    <section hidden={view.hidden} aria-label="进行中的 Git 操作" className="mt-3 flex flex-col gap-2 text-xs">
      <h3 className="font-medium text-primary">{view.title}</h3>
      <div className="flex gap-2">
        <button
          type="button"
          className={BUTTON}
          disabled={!view.continueAction}
          onClick={() => void panel.control.request(view.continueAction)}
        >
          继续
        </button>
        <button
          type="button"
          className={`${BUTTON} text-err`}
          disabled={!view.abortConfirm}
          onClick={() => panel.control.ask(view.abortConfirm)}
        >
          中止…
        </button>
      </div>
      <p role="status" className="text-muted empty:hidden">
        {view.continueReason}
      </p>
      <p role="status" className="text-muted empty:hidden">
        {view.abortReason}
      </p>
    </section>
  );
}
