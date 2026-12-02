import type { ReactNode } from 'react';
import { cx } from '../ui/index.ts';
import type { ShellVisibility } from './shellState.ts';

export type ShellFrameProps = {
  readonly titleBar: ReactNode;
  readonly banners?: ReactNode;
  readonly children: ReactNode;
  readonly overlays?: ReactNode;
};

/**
 * 三行垂直满屏壳层根容器：
 * - Row 1：固定 52px TitleBar
 * - Row 2：独立全宽通知槽（DevelopmentBanner / StoreCorruptionBanner）
 * - Row 3：满屏主区（flex-1 min-h-0 overflow-hidden）
 * - 常驻门禁层（overlays）：位于主区之外，不被任何折叠面板或路由隐藏
 */
export function ShellFrame({ titleBar, banners, children, overlays }: ShellFrameProps) {
  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-base text-body">
      {titleBar}
      {banners}
      <div className="flex min-h-0 flex-1 overflow-hidden">{children}</div>
      {overlays}
    </div>
  );
}

/**
 * Wave 3（#164 / #166 / #167）与 Wave 4–5（#165 / #168）并行接入的满屏工作台槽位契约。
 * 隐藏槽位使用原生 `hidden`（`display: none`），确保彻底移出布局与键盘 Tab 序列，
 * 同时为编辑器与终端保留挂载身份。
 */
export type WorkbenchShellSlots = {
  readonly visibility: ShellVisibility;
  readonly rightPanelWide: boolean;
  readonly sidebar: ReactNode;
  readonly workbenchCenter: ReactNode;
  readonly traceHeader?: ReactNode;
  readonly editorFileTree: ReactNode;
  readonly editorPane: ReactNode;
  readonly rightPanel: ReactNode;
  readonly terminalDrawer?: ReactNode;
  readonly settingsView: ReactNode;
  readonly projectView?: ReactNode;
  readonly historyView: ReactNode;
};

export function WorkbenchShellBody({
  visibility,
  rightPanelWide,
  sidebar,
  workbenchCenter,
  traceHeader,
  editorFileTree,
  editorPane,
  rightPanel,
  terminalDrawer,
  settingsView,
  projectView,
  historyView,
}: WorkbenchShellSlots) {
  const showCenterStream = visibility.workbenchVisible || visibility.traceVisible;

  return (
    <div className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
      <aside hidden={!visibility.sidebarVisible} aria-label="项目与会话导航" className="du-shell-sidebar">
        {sidebar}
      </aside>

      <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-base">
        {/* 工作台与追踪共享单一持久化 Run 渲染槽，避免过渡期重复挂载 RunsPanel 导致双重订阅。 */}
        <div hidden={!showCenterStream} className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
          {visibility.traceVisible && traceHeader}
          <div className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
            <div className="du-shell-center">{workbenchCenter}</div>

            <section hidden={!visibility.editorVisible} aria-label="编辑器分栏" className="du-shell-editor-split">
              <div hidden={!visibility.fileTreeVisible} className="du-shell-filetree">
                {editorFileTree}
              </div>
              <div className="du-shell-editor-pane">{editorPane}</div>
            </section>

            <aside
              hidden={!visibility.rightPanelVisible}
              aria-label="右侧面板"
              className={cx('du-shell-right-panel', rightPanelWide && 'du-shell-right-panel-wide')}
            >
              {rightPanel}
            </aside>
          </div>

          {terminalDrawer && (
            <section hidden={!visibility.terminalVisible} aria-label="终端抽屉" className="du-shell-terminal-drawer">
              {terminalDrawer}
            </section>
          )}
        </div>

        {visibility.settingsVisible && (
          <section aria-label="设置" className="flex min-h-0 min-w-0 flex-1 overflow-hidden">
            {settingsView}
          </section>
        )}

        {visibility.projectVisible && projectView && (
          <section aria-label="项目页" className="flex min-h-0 min-w-0 flex-1 overflow-y-auto p-6">
            <div className="mx-auto w-full max-w-[920px]">{projectView}</div>
          </section>
        )}

        {visibility.historyVisible && (
          <section aria-label="历史搜索" className="flex min-h-0 min-w-0 flex-1 overflow-y-auto p-6">
            <div className="mx-auto w-full max-w-[920px]">{historyView}</div>
          </section>
        )}
      </main>
    </div>
  );
}
