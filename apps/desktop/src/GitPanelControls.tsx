import { invoke } from '@tauri-apps/api/core';
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import type { GitDiscardPreview, GitPanelRecord, GitTreeStatus, OpenFile, ToolchainView } from '@durio/protocol';
import type { Editor } from './editorView.ts';
import { openedText } from './gitOperationView.ts';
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
import { TOOLCHAIN_CHECKED } from './toolchainView.ts';
import { Button, Dialog, EmptyState, IconButton, Notice } from './ui/index.ts';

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
  if (view.hidden) return null;
  return (
    <IconButton
      icon="undo"
      size="sm"
      label={view.label ?? '放弃更改'}
      disabled={props.panel.state.working}
      onClick={() => void props.panel.control.request(view.action)}
    />
  );
}

export function GitFileMenu(props: Omit<FileControls, 'path'> & { path?: string; close: () => void }) {
  const view = gitFileMenuView(props.git, props.workspaceId, props.path);
  return (
    <div
      hidden={view.hidden}
      role="menu"
      aria-label={`Git ${props.path}`}
      className="flex flex-wrap gap-1.5 rounded-md border border-line bg-base p-2 text-xs"
    >
      {view.actions.map((action) => (
        <Button
          key={action.kind}
          size="sm"
          variant="ghost"
          role="menuitem"
          disabled={props.panel.state.working}
          onClick={() => {
            props.close();
            void props.panel.control.request(action);
          }}
        >
          {action.label}
        </Button>
      ))}
      <Button size="sm" variant="ghost" role="menuitem" onClick={props.close}>
        关闭
      </Button>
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
  const panelNotice = gitPanelNotice(panel.state, 'panel');
  return (
    <section
      ref={panelRef}
      tabIndex={-1}
      className="du-rpanel-section outline-none focus:ring-2 focus:ring-brand/40"
      aria-label="Git 操作"
    >
      {!view.hidden && (
        <EmptyState
          icon="branch"
          title="当前目录尚未初始化 Git"
          action={
            <Button
              size="sm"
              variant="primary"
              disabled={panel.state.working}
              onClick={() => void panel.control.request({ kind: 'init' })}
            >
              {view.initialize}
            </Button>
          }
        />
      )}
      <GitDiscardDialog panel={panel} />
      <GitConfirmDialog panel={panel} />
      {panelNotice && (
        <Notice tone="info" className="du-rpanel-notice">
          <pre className="whitespace-pre-wrap break-all font-sans text-xs">{panelNotice}</pre>
        </Notice>
      )}
    </section>
  );
}

function GitDiscardDialog({ panel }: { panel: GitPanelControls }) {
  const view = gitDiscardDialogView(panel.state);
  const dialogNotice = gitPanelNotice(panel.state, 'panel');
  return (
    <Dialog
      open={!view.hidden}
      role="alertdialog"
      title="确认放弃更改"
      onClose={panel.control.cancel}
      maxWidth={440}
      footer={
        <>
          <Button variant="ghost" autoFocus onClick={panel.control.cancel}>
            取消
          </Button>
          <Button variant="danger" disabled={panel.state.working} onClick={() => void panel.control.continue()}>
            放弃更改
          </Button>
        </>
      }
    >
      <p id="git-discard-loss" className="break-all text-body">
        {view.text}
      </p>
      {dialogNotice && (
        <Notice tone="err" className="mt-2 du-rpanel-notice">
          {dialogNotice}
        </Notice>
      )}
    </Dialog>
  );
}

/** 中止、仍含冲突标记时的标记为已解决：写明后果，默认焦点在取消。 */
function GitConfirmDialog({ panel }: { panel: GitPanelControls }) {
  const confirm = panel.state.confirm;
  const dialogNotice = gitPanelNotice(panel.state, 'panel');
  return (
    <Dialog
      open={Boolean(confirm)}
      role="alertdialog"
      title={confirm?.label ?? '确认操作'}
      onClose={panel.control.cancel}
      maxWidth={440}
      footer={
        <>
          <Button variant="ghost" autoFocus onClick={panel.control.cancel}>
            取消
          </Button>
          <Button variant="danger" disabled={panel.state.working} onClick={() => void panel.control.continue()}>
            {confirm?.label ?? '确认'}
          </Button>
        </>
      }
    >
      <p id="git-confirm-text" className="break-all text-body">
        {confirm?.text}
      </p>
      {dialogNotice && (
        <Notice tone="err" className="mt-2 du-rpanel-notice">
          {dialogNotice}
        </Notice>
      )}
    </Dialog>
  );
}
