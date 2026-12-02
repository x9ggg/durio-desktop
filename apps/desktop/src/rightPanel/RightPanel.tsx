// 工作台右侧可折叠 4 Tab 面板（票 168）：
// 严格承接 4 个真实 Tab（改动 / 验证 / 过程 / 用量），语义 role="tablist"/"tab"/"tabpanel"，
// 标准 320px / 详情与 Diff 自动或手动加宽至 440px，顶栏关闭按钮，零占位 Tab。
import type { ReactNode } from 'react';
import type { RunSummary } from '@durio/protocol';
import type { RunHost } from '../runs/index.ts';
import { RIGHT_PANEL_TABS, type RightPanelTab } from '../shell/index.ts';
import { IconButton, Segmented } from '../ui/index.ts';
import { ProcessTab } from './ProcessTab.tsx';
import { resolveRightPanelWidth, type RightPanelWidthState } from './rightPanelModel.ts';
import { UsageTab } from './UsageTab.tsx';

export type RightPanelProps = {
  readonly activeTab: RightPanelTab;
  readonly onSelectTab: (tab: RightPanelTab) => void;
  readonly widthState: RightPanelWidthState;
  readonly onToggleWide: () => void;
  readonly onDetailExpandChange: (expanded: boolean) => void;
  readonly onClose: () => void;
  readonly onOpenTrace: (targetRun: RunSummary | null) => void;
  readonly runHost: RunHost;
  readonly reviewSlot: ReactNode;
  readonly verificationSlot: ReactNode;
};

export function RightPanel({
  activeTab,
  onSelectTab,
  widthState,
  onToggleWide,
  onDetailExpandChange,
  onClose,
  onOpenTrace,
  runHost,
  reviewSlot,
  verificationSlot,
}: RightPanelProps) {
  const width = resolveRightPanelWidth(widthState);

  return (
    <div className="du-rpanel" data-right-panel-width={width.widthPx}>
      <div className="du-rpanel-h">
        <Segmented
          role="tablist"
          stretch
          label="右侧面板"
          value={activeTab}
          onChange={onSelectTab}
          options={RIGHT_PANEL_TABS.map((tab) => ({ value: tab.id, label: tab.label }))}
        />
        <IconButton
          icon="panel-right"
          size="sm"
          active={width.wide}
          aria-pressed={width.wide}
          label={width.toggleLabel}
          onClick={onToggleWide}
        />
        <IconButton icon="x" size="sm" label="关闭右侧面板" onClick={onClose} />
      </div>

      <div className="du-rpanel-b">
        <div role="tabpanel" aria-label="改动" hidden={activeTab !== 'changes'}>
          {reviewSlot}
        </div>
        <div role="tabpanel" aria-label="验证" hidden={activeTab !== 'verification'}>
          {verificationSlot}
        </div>
        <div role="tabpanel" aria-label="过程" hidden={activeTab !== 'process'}>
          {activeTab === 'process' && (
            <ProcessTab runHost={runHost} onOpenTrace={onOpenTrace} onDetailExpandChange={onDetailExpandChange} />
          )}
        </div>
        <div role="tabpanel" aria-label="用量" hidden={activeTab !== 'usage'}>
          {activeTab === 'usage' && <UsageTab runHost={runHost} onOpenTrace={onOpenTrace} />}
        </div>
      </div>
    </div>
  );
}
