// 独立设置视图（票 167）：左侧 240px SettingsNav（分组列表＋返回工作台＋键盘切换），
// 右侧独立滚动 680px 内容区，真实承接全部 7 个分组（零占位）。
import { useRef, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import type { CoreStoreCorruption } from '@durio/protocol';
import { DataManagementPanel } from '../DataManagementPanel.tsx';
import { GlobalInstructionsPanel } from '../GlobalInstructionsPanel.tsx';
import { ModelServicePanel } from '../ModelServicePanel.tsx';
import type { SettingsSectionId } from '../shell/index.ts';
import { THEME_OPTIONS, useTheme } from '../theme/index.ts';
import { ToolchainPanel } from '../ToolchainPanel.tsx';
import { Button, cx, EmptyState, Icon, Notice, Segmented, StatusDot, Tag } from '../ui/index.ts';
import './settings.css';
import { SettingRow, SettingsSection } from './SettingsSection.tsx';
import {
  clampConcurrencyLimitValue,
  DEFAULT_MAX_CONCURRENT_RUNS,
  describeAppearanceTheme,
  getSettingsSectionMeta,
  INSTRUCTIONS_SCOPE_DISTINCTION,
  MAX_CONCURRENT_RUNS_OPTIONS,
  nextSettingsSection,
  SETTINGS_NAV_GROUPS,
  type ConcurrencyLimitValue,
} from './settingsModel.ts';
import { SHORTCUT_GROUPS, SHORTCUTS_READONLY_NOTICE } from './shortcutsData.ts';

export type SettingsViewProps = {
  readonly activeSection: SettingsSectionId;
  readonly onSelectSection: (section: SettingsSectionId) => void;
  readonly onBackToWorkbench?: () => void;
  readonly storeCorruption?: CoreStoreCorruption | null;
  readonly modelSettingsRevision?: number;
  readonly onModelSettingsChanged?: () => void;
  readonly onGlobalInstructionsChanged?: () => void;
  readonly maxConcurrentRuns?: number;
  readonly onChangeMaxConcurrentRuns?: (limit: number) => void;
  readonly diagnosticsSlot?: ReactNode;
  readonly sectionRefs?: Partial<Record<SettingsSectionId, RefObject<HTMLElement | null>>>;
};

function SettingsNav({
  activeSection,
  onSelectSection,
  onBackToWorkbench,
}: {
  readonly activeSection: SettingsSectionId;
  readonly onSelectSection: (section: SettingsSectionId) => void;
  readonly onBackToWorkbench?: () => void;
}) {
  const buttonRefs = useRef<Partial<Record<SettingsSectionId, HTMLButtonElement | null>>>({});

  function handleKeyDown(sectionId: SettingsSectionId, event: KeyboardEvent<HTMLButtonElement>) {
    const next = nextSettingsSection(sectionId, event.key);
    if (!next) return;
    event.preventDefault();
    onSelectSection(next);
    buttonRefs.current[next]?.focus();
  }

  return (
    <aside className="du-snav-pane" aria-label="设置导航">
      <nav className="du-snav" aria-label="设置分组">
        {onBackToWorkbench && (
          <Button variant="ghost" size="sm" icon="arrow-left" className="du-snav-back" onClick={onBackToWorkbench}>
            返回工作台
          </Button>
        )}
        <h2 className="du-snav-t">设置</h2>
        {SETTINGS_NAV_GROUPS.map((group) => (
          <div key={group.id} className="du-nav">
            <div className="du-nav-h">{group.label}</div>
            {group.items.map((item) => {
              const active = item.id === activeSection;
              return (
                <button
                  key={item.id}
                  ref={(el) => {
                    buttonRefs.current[item.id] = el;
                  }}
                  type="button"
                  data-settings-nav={item.id}
                  aria-current={active ? 'page' : undefined}
                  className={cx('du-nav-row du-snav-row', active && 'du-nav-row-on')}
                  onClick={() => onSelectSection(item.id)}
                  onKeyDown={(event) => handleKeyDown(item.id, event)}
                >
                  <Icon name={item.icon} size={16} />
                  <span className="du-nav-t">{item.label}</span>
                </button>
              );
            })}
          </div>
        ))}
      </nav>
    </aside>
  );
}

function AppearanceSectionContent({
  sectionRef,
  maxConcurrentRuns = DEFAULT_MAX_CONCURRENT_RUNS,
  onChangeMaxConcurrentRuns,
}: {
  readonly sectionRef?: RefObject<HTMLElement | null>;
  readonly maxConcurrentRuns?: number;
  readonly onChangeMaxConcurrentRuns?: (limit: number) => void;
}) {
  const theme = useTheme();
  const description = describeAppearanceTheme(theme);
  const limitValue: ConcurrencyLimitValue = clampConcurrencyLimitValue(maxConcurrentRuns);

  return (
    <>
      <SettingsSection title="主题与配色" sectionRef={sectionRef} id="appearance-settings-panel">
        <SettingRow
          title="界面主题"
          description="选择跟随 macOS 外观，或固定使用暖羊皮纸（淡黄 · Custard）或夜色（夜 · Husk）。"
        >
          <Segmented options={THEME_OPTIONS} value={theme.preference} onChange={theme.setPreference} label="外观主题" />
        </SettingRow>
        <SettingRow title="当前生效外观" description={description.summary}>
          <StatusDot state="ok" label={description.effectiveLabel} />
        </SettingRow>
      </SettingsSection>
      <SettingsSection
        title="执行与并发"
        description="全局应用设置：随完整备份保留，不受单个项目清除影响。"
        id="execution-concurrency-settings-panel"
      >
        <SettingRow
          title="同时运行上限"
          description="限制最多同时推进的 Run 数量（1–4，默认 2）。调低上限不会中断正在运行的任务，超出的新提交会自动进入队列。"
        >
          <Segmented
            options={MAX_CONCURRENT_RUNS_OPTIONS}
            value={limitValue}
            onChange={(next) => onChangeMaxConcurrentRuns?.(Number(next))}
            label="同时运行上限"
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}

function InstructionsTerminologySection() {
  return (
    <SettingsSection
      title="术语与作用域区分"
      description="以下四类配置在存储位置、生效范围与权限边界上彼此独立，避免混淆。"
    >
      {INSTRUCTIONS_SCOPE_DISTINCTION.map((item) => (
        <SettingRow key={item.term} title={item.term} description={item.detail}>
          <Tag tone="outline">{item.scope}</Tag>
        </SettingRow>
      ))}
    </SettingsSection>
  );
}

function ShortcutsSectionContent({ sectionRef }: { readonly sectionRef?: RefObject<HTMLElement | null> }) {
  return (
    <div
      ref={sectionRef as RefObject<HTMLDivElement | null>}
      id="shortcuts-settings-panel"
      tabIndex={-1}
      className="outline-none"
    >
      <div className="mt-5">
        <Notice tone="info" title="只读快捷键清单">
          {SHORTCUTS_READONLY_NOTICE}
        </Notice>
      </div>
      {SHORTCUT_GROUPS.map((group) => (
        <SettingsSection key={group.id} title={group.title} description={group.description}>
          {group.items.map((item) => (
            <SettingRow key={item.id} title={item.action} description={`适用范围：${item.scope}`}>
              <kbd className="du-kbd">{item.keys}</kbd>
            </SettingRow>
          ))}
        </SettingsSection>
      ))}
    </div>
  );
}

const SECTION_RENDERERS: Readonly<Record<SettingsSectionId, (props: SettingsViewProps) => ReactNode>> = {
  appearance: (props) => (
    <AppearanceSectionContent
      sectionRef={props.sectionRefs?.appearance}
      maxConcurrentRuns={props.maxConcurrentRuns}
      onChangeMaxConcurrentRuns={props.onChangeMaxConcurrentRuns}
    />
  ),
  model: (props) => (
    <div className="mt-5 flex flex-col gap-5">
      <ModelServicePanel panelRef={props.sectionRefs?.model} onChanged={props.onModelSettingsChanged} />
    </div>
  ),
  instructions: (props) => (
    <div className="mt-5 flex flex-col gap-2">
      <GlobalInstructionsPanel
        panelRef={props.sectionRefs?.instructions}
        recheckRevision={props.modelSettingsRevision ?? 0}
        onChanged={props.onGlobalInstructionsChanged}
      />
      <InstructionsTerminologySection />
    </div>
  ),
  toolchain: (props) => (
    <div className="mt-5">
      <ToolchainPanel panelRef={props.sectionRefs?.toolchain} />
    </div>
  ),
  data: (props) => (
    <div className="mt-5">
      <DataManagementPanel panelRef={props.sectionRefs?.data} storeCorruption={props.storeCorruption} />
    </div>
  ),
  diagnostics: (props) => (
    <div
      ref={props.sectionRefs?.diagnostics as RefObject<HTMLDivElement | null>}
      id="diagnostics-settings-panel"
      tabIndex={-1}
      className="mt-5 flex flex-col gap-4 outline-none"
    >
      {props.diagnosticsSlot ?? (
        <EmptyState
          icon="shield"
          title="暂无诊断内容"
          description="等待宿主传入 Gateway 连接、启动诊断与诊断包导出视图。"
        />
      )}
    </div>
  ),
  shortcuts: (props) => <ShortcutsSectionContent sectionRef={props.sectionRefs?.shortcuts} />,
};

function renderSettingsBody(props: SettingsViewProps): ReactNode {
  return SECTION_RENDERERS[props.activeSection](props);
}

export function SettingsView(props: SettingsViewProps) {
  const meta = getSettingsSectionMeta(props.activeSection);

  return (
    <div className="du-settings-shell" data-settings-section={props.activeSection}>
      <SettingsNav
        activeSection={props.activeSection}
        onSelectSection={props.onSelectSection}
        onBackToWorkbench={props.onBackToWorkbench}
      />
      <div className="du-settings-scroll">
        <div className="du-settings">
          <header>
            <h1 className="du-settings-t">{meta.label}</h1>
            <p className="du-settings-sub">{meta.subtitle}</p>
          </header>
          {renderSettingsBody(props)}
        </div>
      </div>
    </div>
  );
}
