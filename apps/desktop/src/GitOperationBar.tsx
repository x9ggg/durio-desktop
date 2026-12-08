// 进行中的 Git 操作的「继续」与「中止」（票 99／184）；文案与可用性来自 gitOperationView，判定在宿主。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import type { GitInProgress } from '@durio/protocol';
import { latestOnly } from './gitBranchView.ts';
import { gitOperationView } from './gitOperationView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';
import { Button, Notice } from './ui/index.ts';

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
  if (view.hidden) return null;
  return (
    <section aria-label="进行中的 Git 操作">
      <Notice tone="warn" title={view.title} className="du-rpanel-notice">
        {view.continueReason && <p className="text-xs text-muted">{view.continueReason}</p>}
        {view.abortReason && <p className="text-xs text-muted">{view.abortReason}</p>}
        <div className="du-notice-actions">
          <Button
            size="sm"
            variant="primary"
            disabled={!view.continueAction}
            onClick={() => void panel.control.request(view.continueAction)}
          >
            继续
          </Button>
          <Button
            size="sm"
            variant="danger"
            disabled={!view.abortConfirm}
            onClick={() => panel.control.ask(view.abortConfirm)}
          >
            中止…
          </Button>
        </div>
      </Notice>
    </section>
  );
}
