// Gateway 连接诊断面板（从 App.tsx 抽离，票 183）：平级 SettingsSection + SettingRow + KeyValueGrid。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useState } from 'react';
import { EVENT_GATEWAY_STATUS, type GatewayStatus, type GatewayStatusUpdate } from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway } from './gatewayView.ts';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import { KeyValueGrid, Notice, StatusDot, TONE_TO_DOT } from './ui/index.ts';

export function GatewayPanel({
  status: rootStatus,
  error: rootError,
}: {
  status?: GatewayStatus | null;
  error?: string;
} = {}) {
  const managed = rootStatus !== undefined || rootError !== undefined;
  const [localStatus, setLocalStatus] = useState<GatewayStatus>();
  const [localError, setLocalError] = useState<string>();

  useEffect(() => {
    if (managed) return;
    return followGatewayStatus(
      {
        subscribe: (onEvent) => listen<GatewayStatusUpdate>(EVENT_GATEWAY_STATUS, (event) => onEvent(event.payload)),
        snapshot: () => invoke<GatewayStatusUpdate>('gateway_status'),
      },
      (update) => setLocalStatus(update.status),
      (e) => setLocalError(`无法读取宿主状态：${String(e)}`),
    );
  }, [managed]);

  const status = managed ? (rootStatus ?? undefined) : localStatus;
  const error = managed ? rootError : localError;

  return (
    <SettingsSection title="Gateway 连接" ariaLabel="Gateway 连接">
      {error && (
        <div className="du-sset-body">
          <Notice tone="err">{error}</Notice>
        </div>
      )}
      {status ? <GatewayDetail status={status} /> : <SettingRow title="宿主连接状态" description="正在读取宿主状态…" />}
    </SettingsSection>
  );
}

function GatewayDetail({ status }: { status: GatewayStatus }) {
  const view = viewGateway(status);
  return (
    <>
      <SettingRow title="控制通道" description={view.detail}>
        <StatusDot state={TONE_TO_DOT[view.tone]} label={view.label} />
      </SettingRow>
      {view.facts.length > 0 && (
        <div className="du-sset-body">
          <KeyValueGrid entries={view.facts} />
        </div>
      )}
      <SettingRow title="Agent 执行" description={view.agent} />
    </>
  );
}
