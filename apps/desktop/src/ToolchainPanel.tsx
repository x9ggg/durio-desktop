// 项目工具链（票 54、票 183）：查看登记与此刻的核对结果，发现候选并明确确认登记。判断都在 toolchainView.ts。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { RegisterToolchain, ToolchainDiscovery, ToolchainView } from '@durio/protocol';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import {
  candidateFacts,
  commandLineToolsText,
  describeCheck,
  executionFacts,
  followToolchain,
  INSTALL_GUIDE,
  problemText,
  PURPOSE,
  TOOL_NAME,
  toolchainPanel,
  toolchainSummary,
  TOOLCHAIN_CHECKED,
  type ToolchainState,
} from './toolchainView.ts';
import {
  Button,
  KeyValueGrid,
  Notice,
  ResourceList,
  StatusDot,
  Switch,
  TONE_TO_DOT,
  type ResourceItem,
} from './ui/index.ts';
import { noticeView } from './workspaceView.ts';

export function ToolchainPanel({ panelRef }: { panelRef?: React.RefObject<HTMLElement | null> } = {}) {
  const [state, setState] = useState<ToolchainState>({ view: undefined, selection: [], busy: false });
  const [error, setError] = useState<string>();
  const panel = useMemo(
    () =>
      followToolchain(
        {
          status: () => invoke<ToolchainView>('toolchain_status'),
          discover: () => invoke<ToolchainDiscovery>('discover_toolchain'),
          register: (selection) => invoke<RegisterToolchain>('register_toolchain', { selection }),
        },
        (next) => {
          setState(next);
          setError(undefined);
          window.dispatchEvent(new Event(TOOLCHAIN_CHECKED));
        },
        (e) => setError(`无法读取工具链登记：${String(e)}`),
      ),
    [],
  );

  useEffect(() => {
    void panel.refresh();
    // 回到窗口时重新核对：工具被卸载或升级后，这里随即显示。
    const refresh = () => void panel.refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [panel]);

  const shown = toolchainPanel(state);
  const summary = state.view ? toolchainSummary(state.view) : undefined;
  const noticeTone = shown.notice.className.includes('text-err')
    ? 'err'
    : shown.notice.className.includes('text-ok')
      ? 'ok'
      : 'info';

  return (
    <>
      <SettingsSection
        title="已登记工具链资源"
        description="随包的 Node 只供 durio 自身使用，不作为项目工具链；缺少工具时请自行安装，durio 不代装。"
        sectionRef={panelRef}
        id="toolchain-panel"
        ariaLabel="项目工具链"
      >
        <SettingRow
          title={summary ? summary.label : '工具链核对状态'}
          description={summary ? summary.detail : '正在读取工具链登记…'}
        >
          {summary && <StatusDot state={TONE_TO_DOT[summary.tone]} label={summary.label} />}
          <Button
            variant="primary"
            size="sm"
            icon="refresh"
            onClick={() => void panel.discover()}
            disabled={shown.discover.disabled}
          >
            {shown.discover.label}
          </Button>
        </SettingRow>

        {error && (
          <div className="du-sset-body">
            <Notice tone="err">{error}</Notice>
          </div>
        )}

        {shown.notice.text && (
          <div className="du-sset-body">
            <Notice tone={noticeTone}>{shown.notice.text}</Notice>
          </div>
        )}

        {state.view && <Registered view={state.view} />}
      </SettingsSection>

      <Discovery view={shown.discovery} onToggle={panel.toggle} onConfirm={() => void panel.register()} />
    </>
  );
}

function Registered({ view }: { view: ToolchainView }) {
  const clt = noticeView(commandLineToolsText(view.commandLineTools));
  const cltTone = clt.className.includes('text-err') ? 'err' : clt.className.includes('text-ok') ? 'ok' : 'warn';

  const items: ResourceItem[] = view.tools.map((tool) => {
    const check = describeCheck(tool.check);
    return {
      id: tool.registered.kind,
      icon: 'terminal',
      title: TOOL_NAME[tool.registered.kind],
      tags: [
        { label: PURPOSE[tool.registered.kind], tone: 'outline' },
        { label: check.label, tone: check.tone === 'active' ? 'brand' : 'outline' },
      ],
      description: check.detail,
      meta: (
        <KeyValueGrid
          entries={[
            ...candidateFacts(tool.registered),
            ['登记于', new Date(tool.registeredAt).toLocaleString('zh-CN')],
          ]}
        />
      ),
      control: <StatusDot state={TONE_TO_DOT[check.tone]} label={check.label} />,
    };
  });

  return (
    <>
      {items.length > 0 && <ResourceList items={items} />}
      {clt.text && (
        <div className="du-sset-body">
          <Notice tone={cltTone}>{clt.text}</Notice>
        </div>
      )}
      {view.execution && (
        <div className="du-sset-body flex flex-col gap-2">
          <p className="text-xs font-medium text-primary">受限执行将使用</p>
          <KeyValueGrid entries={executionFacts(view.execution)} />
        </div>
      )}
    </>
  );
}

function Discovery(props: {
  view: ReturnType<typeof toolchainPanel>['discovery'];
  onToggle: (command: string) => void;
  onConfirm: () => void;
}) {
  if (!props.view) return null;
  const { discovery, selection, probe, confirm } = props.view;
  const probeTone = probe.className.includes('text-err') ? 'err' : probe.className.includes('text-ok') ? 'ok' : 'info';

  const candidateItems: ResourceItem[] = discovery.candidates.map((candidate) => {
    const checked = selection.includes(candidate.command);
    return {
      id: candidate.command,
      icon: 'terminal',
      title: TOOL_NAME[candidate.kind],
      tags: [{ label: PURPOSE[candidate.kind], tone: 'outline' }],
      meta: <KeyValueGrid entries={candidateFacts(candidate)} />,
      control: (
        <Switch
          label={`选择登记 ${TOOL_NAME[candidate.kind]} (${candidate.command})`}
          checked={checked}
          onChange={() => props.onToggle(candidate.command)}
        />
      ),
    };
  });

  const unusableItems: ResourceItem[] = discovery.unusable.map((tool) => ({
    id: tool.command,
    icon: 'alert',
    title: `${TOOL_NAME[tool.kind]} · ${tool.command}`,
    mono: true,
    error: problemText(tool.problem),
    off: true,
  }));

  return (
    <SettingsSection title="扫描发现的候选工具" description="勾选确认后以只读路径登记到受控执行边界。">
      {probe.text && (
        <div className="du-sset-body">
          <Notice tone={probeTone}>{probe.text}</Notice>
        </div>
      )}

      {discovery.missing.length > 0 && (
        <div className="du-sset-body flex flex-col gap-2">
          {discovery.missing.map((kind) => (
            <Notice key={kind} tone="warn">
              {INSTALL_GUIDE[kind]}
            </Notice>
          ))}
        </div>
      )}

      {candidateItems.length > 0 && <ResourceList items={candidateItems} />}
      {unusableItems.length > 0 && <ResourceList dense items={unusableItems} />}

      <SettingRow title="确认登记" description={confirm.problem || '将已勾选的候选工具登记为只读工具链资源。'}>
        <Button variant="primary" size="sm" onClick={props.onConfirm} disabled={confirm.disabled}>
          确认登记所选
        </Button>
      </SettingRow>
    </SettingsSection>
  );
}
