import { IconButton, Mark } from '../ui/index.ts';
import type { ShellRoute } from './shellState.ts';

export type TitleBarWorkbenchControls = {
  readonly route: ShellRoute;
  readonly sidebarVisible: boolean;
  readonly editorVisible: boolean;
  readonly rightPanelVisible: boolean;
  readonly terminalVisible: boolean;
  readonly onToggleSidebar: () => void;
  readonly onBackToWorkbench: () => void;
  readonly onNewSession: () => void;
  readonly onQuickOpen: () => void;
  readonly onToggleTerminal: () => void;
  readonly onToggleEditor: () => void;
  readonly onToggleRightPanel: () => void;
};

export type TitleBarProps = {
  readonly title: string;
  readonly subtitle?: string;
  readonly controls?: TitleBarWorkbenchControls;
};

function TitleBarLeadingControl({ controls }: { readonly controls?: TitleBarWorkbenchControls }) {
  if (!controls) return <Mark size={20} />;
  if (controls.route === 'settings') {
    return <IconButton icon="arrow-left" label="返回工作台" onClick={controls.onBackToWorkbench} />;
  }
  return (
    <>
      <IconButton
        icon="sidebar"
        label={controls.sidebarVisible ? '收起侧栏' : '展开侧栏'}
        active={controls.sidebarVisible}
        aria-expanded={controls.sidebarVisible}
        onClick={controls.onToggleSidebar}
      />
      {controls.route !== 'workbench' && (
        <IconButton icon="arrow-left" label="返回工作台" onClick={controls.onBackToWorkbench} />
      )}
    </>
  );
}

function TitleBarLead({ title, subtitle, controls }: Pick<TitleBarProps, 'title' | 'subtitle' | 'controls'>) {
  return (
    <div className="du-shell-titlebar-lead">
      <TitleBarLeadingControl controls={controls} />
      <div className="du-shell-titlebar-heading" data-tauri-drag-region="">
        <h1 className="du-shell-titlebar-t" data-tauri-drag-region="" title={title}>
          {title}
        </h1>
        {subtitle && (
          <span className="du-shell-titlebar-sub" data-tauri-drag-region="">
            {subtitle}
          </span>
        )}
      </div>
    </div>
  );
}

function TitleBarActions({ controls }: { readonly controls: TitleBarWorkbenchControls }) {
  return (
    <div className="du-shell-titlebar-actions" role="toolbar" aria-label="工作台操作">
      <IconButton icon="compose" label="新建会话" onClick={controls.onNewSession} />
      <IconButton icon="search" label="快速打开" title="快速打开（⌘P）" onClick={controls.onQuickOpen} />
      <IconButton
        icon="terminal"
        label="切换终端抽屉"
        active={controls.terminalVisible}
        onClick={controls.onToggleTerminal}
      />
      <IconButton
        icon="braces"
        label="切换编辑器分栏"
        active={controls.editorVisible}
        onClick={controls.onToggleEditor}
      />
      <IconButton
        icon="panel-right"
        label="切换右侧栏"
        active={controls.rightPanelVisible}
        onClick={controls.onToggleRightPanel}
      />
    </div>
  );
}

/**
 * Row 1：固定 52px macOS Overlay 顶栏。
 * 左侧为实机 macOS 三颗红绿灯预留水平安全避让区（不绘制假红绿灯），
 * 仅安全区与中间空白区挂 `data-tauri-drag-region`，所有可交互按钮均不参与拖拽以免干扰点击。
 */
export function TitleBar({ title, subtitle, controls }: TitleBarProps) {
  return (
    <header className="du-shell-titlebar">
      <div className="du-traffic-safe" data-tauri-drag-region="" aria-hidden="true" />
      <TitleBarLead title={title} subtitle={subtitle} controls={controls} />
      <div className="du-shell-titlebar-spacer" data-tauri-drag-region="" aria-hidden="true" />
      {controls && <TitleBarActions controls={controls} />}
    </header>
  );
}
