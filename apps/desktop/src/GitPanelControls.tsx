import { invoke } from '@tauri-apps/api/core';
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import type { GitDiscardPreview, GitPanelRecord, GitTreeStatus, OpenFile, ToolchainView } from '@durio/protocol';
import {
  followGitPanel,
  gitDiscardButtonView,
  gitDiscardDialogView,
  gitFileMenuView,
  gitPanelNotice,
  gitPanelView,
  gitStagingView,
  initialGitPanelState,
  type GitPanelState,
} from './gitPanelView.ts';
import { followWindowFocus, type GitTreeView } from './gitTreeView.ts';
import { openedText } from './gitOperationView.ts';
import type { Editor } from './editorView.ts';
import { TOOLCHAIN_CHECKED } from './toolchainView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

export function useGitPanel(
  workspaceId: string | undefined,
  git: { panelChanged: () => Promise<GitTreeStatus | undefined>; reread: () => Promise<unknown> },
  editor: Editor,
  shown: GitTreeStatus | undefined,
) {
  const { panelChanged, reread } = git;
  const [state, setState] = useState<GitPanelState>(initialGitPanelState);
  const control = useMemo(
    () =>
      followGitPanel(
        {
          perform: (workspaceId, action) => invoke<GitPanelRecord>('git_panel_action', { workspaceId, action }),
          previewDiscard: (workspaceId, path) =>
            invoke<GitDiscardPreview>('git_discard_preview', { workspaceId, path }),
          refresh: panelChanged,
          gate: (go) => editor.send(() => go(), 'switch'),
          moved: () => editor.recheck(),
          inspect: (path) => invoke<OpenFile>('open_file', { path, asText: true }).then(openedText),
        },
        setState,
      ),
    [panelChanged, editor],
  );
  useEffect(() => {
    control.attach(workspaceId);
    return () => control.attach(undefined);
  }, [control, workspaceId]);
  // 显示出来的 Git 状态交给面板，由它决定上一次的结果文字是否仍是当前结果（票 110）；在绘制前交，
  // 读取失败或状态已变时旧结果不与新状态一同显示出来。
  useLayoutEffect(() => control.statusShown(shown), [control, shown]);
  // 工具链未登记时的拒绝在登记后不再显示：挂载时、工具链面板核对之后重新读取能否执行。
  // 回到窗口时只在这一处重读文件监听看不到的宿主状态：Git 状态（账户 Git 配置，票 105）与工具链能否执行（票 104）。
  useEffect(() => {
    const toolchain = () =>
      invoke<ToolchainView>('toolchain_status').then(
        (view) => control.toolchain(view.execution !== null),
        () => control.toolchain(false),
      );
    const checked = () => void toolchain();
    checked();
    window.addEventListener(TOOLCHAIN_CHECKED, checked);
    const focus = followWindowFocus(window, () => Promise.all([reread(), toolchain()]).then(() => {}));
    return () => {
      window.removeEventListener(TOOLCHAIN_CHECKED, checked);
      focus();
    };
  }, [control, reread]);
  return { state, control };
}

export type GitPanelControls = ReturnType<typeof useGitPanel>;

type FileControls = { panel: GitPanelControls; git: GitTreeView; workspaceId: string | undefined; path: string };

export function GitDiscardButton(props: FileControls) {
  const view = gitDiscardButtonView(props.git, props.workspaceId, props.path);
  return (
    <button
      type="button"
      hidden={view.hidden}
      className={`${BUTTON} shrink-0`}
      disabled={props.panel.state.working}
      onClick={() => void props.panel.control.request(view.action)}
    >
      {view.label}
    </button>
  );
}

export function GitFileMenu(props: Omit<FileControls, 'path'> & { path?: string; close: () => void }) {
  const view = gitFileMenuView(props.git, props.workspaceId, props.path);
  return (
    <div
      hidden={view.hidden}
      role="menu"
      aria-label={`Git ${props.path}`}
      className="flex flex-wrap gap-2 rounded-md border border-line bg-base p-2 text-xs"
    >
      {view.actions.map((action) => (
        <button
          key={action.kind}
          type="button"
          role="menuitem"
          className={BUTTON}
          disabled={props.panel.state.working}
          onClick={() => {
            props.close();
            void props.panel.control.request(action);
          }}
        >
          {action.label}
        </button>
      ))}
      <button type="button" role="menuitem" className={BUTTON} onClick={props.close}>
        关闭
      </button>
    </div>
  );
}

export function GitStagingCheckbox(props: {
  panel: GitPanelControls;
  git: GitTreeView;
  workspaceId: string | undefined;
  path: string;
  comparison: 'indexToHead' | 'worktreeToIndex';
}) {
  const view = gitStagingView(props.git, props.workspaceId, props.path, props.comparison, props.panel.state.working);
  return (
    <input
      type="checkbox"
      checked={view.checked}
      aria-label={view.label}
      disabled={view.disabled}
      onChange={() => void props.panel.control.request(view.action)}
    />
  );
}

export function GitPanelBox({
  panel,
  git,
  workspaceId,
  panelRef,
}: {
  panel: GitPanelControls;
  git: GitTreeView;
  workspaceId: string | undefined;
  panelRef?: React.RefObject<HTMLElement | null>;
}) {
  const view = gitPanelView(git, workspaceId);
  return (
    <section
      ref={panelRef}
      tabIndex={-1}
      className="mt-3 flex flex-col gap-2 rounded-md outline-none focus:ring-2 focus:ring-brand/40"
      aria-label="Git 操作"
    >
      <button
        type="button"
        hidden={view.hidden}
        className={`${BUTTON} self-start`}
        disabled={panel.state.working}
        onClick={() => void panel.control.request({ kind: 'init' })}
      >
        {view.initialize}
      </button>
      <GitDiscardDialog panel={panel} />
      <GitConfirmDialog panel={panel} />
      <pre role="status" className="whitespace-pre-wrap break-all text-xs text-body empty:hidden">
        {gitPanelNotice(panel.state, 'panel')}
      </pre>
    </section>
  );
}

function GitDiscardDialog({ panel }: { panel: GitPanelControls }) {
  const view = gitDiscardDialogView(panel.state);
  return view.hidden ? null : (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-label="确认放弃更改"
      aria-describedby="git-discard-loss"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
    >
      <div className="flex w-[440px] flex-col gap-3 rounded-xl border border-line bg-raised p-5 text-sm">
        <p id="git-discard-loss" className="break-all text-body">
          {view.text}
        </p>
        <div className="flex justify-end gap-2">
          <button type="button" className={BUTTON} autoFocus onClick={panel.control.cancel}>
            取消
          </button>
          <button type="button" className={`${BUTTON} text-err`} onClick={() => void panel.control.continue()}>
            放弃更改
          </button>
        </div>
      </div>
    </div>
  );
}

/** 中止、仍含冲突标记时的标记为已解决：写明后果，默认焦点在取消。 */
function GitConfirmDialog({ panel }: { panel: GitPanelControls }) {
  const confirm = panel.state.confirm;
  return confirm ? (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-label={confirm.label}
      aria-describedby="git-confirm-text"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
    >
      <div className="flex w-[440px] flex-col gap-3 rounded-xl border border-line bg-raised p-5 text-sm">
        <p id="git-confirm-text" className="break-all text-body">
          {confirm.text}
        </p>
        <div className="flex justify-end gap-2">
          <button type="button" className={BUTTON} autoFocus onClick={panel.control.cancel}>
            取消
          </button>
          <button type="button" className={`${BUTTON} text-err`} onClick={() => void panel.control.continue()}>
            {confirm.label}
          </button>
        </div>
      </div>
    </div>
  ) : null;
}
