// 启动诊断与脱敏诊断包导出面板（从 App.tsx 抽离，票 183）：平级 SettingsSection + 五步 Table + SettingRow。
import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import {
  exportNotice,
  flattenStartupSteps,
  type StartupStep,
  type StartupView,
  type StepState,
} from './startupView.ts';
import { Button, Notice, StatusDot, Table, TONE_TO_DOT, type StatusDotState } from './ui/index.ts';

const STEP_STATUS: Record<StepState, { dot: StatusDotState; label: string }> = {
  done: { dot: 'ok', label: '通过' },
  warn: { dot: 'waiting', label: '注意' },
  failed: { dot: 'failed', label: '失败' },
  skipped: { dot: 'idle', label: '跳过' },
  notReached: { dot: 'idle', label: '未执行' },
};

const STARTUP_STEP_COLUMNS = [
  { key: 'step', label: '步骤', width: '160px' },
  { key: 'status', label: '状态', width: '92px' },
  { key: 'detail', label: '详情' },
] as const;

export function StartupDiagnosticsSection({ view }: { view: StartupView }) {
  const [retrying, setRetrying] = useState(false);
  const [retryError, setRetryError] = useState<string>();

  async function handleRetryStartup() {
    if (retrying) return;
    setRetrying(true);
    setRetryError(undefined);
    try {
      await invoke('retry_blocked_startup');
    } catch (error) {
      setRetryError(`无法重启重试：${String(error)}`);
      setRetrying(false);
    }
  }

  const tone = view.blocked ? 'err' : view.degraded ? 'active' : 'ok';

  return (
    <SettingsSection title="启动诊断" ariaLabel="启动诊断">
      <SettingRow title={view.title} description={view.summary}>
        <StatusDot state={TONE_TO_DOT[tone]} label={view.title} />
      </SettingRow>
      <StartupStepsTable steps={view.steps} />
      {view.storageRetryable && (
        <SettingRow
          title="释放空间后重试"
          description="请先释放所在卷的磁盘空间或排查存储访问权限，再重新启动 durio 重试。"
        >
          <Button size="sm" variant="primary" disabled={retrying} onClick={() => void handleRetryStartup()}>
            {retrying ? '正在重新启动…' : '释放空间后重新启动重试'}
          </Button>
        </SettingRow>
      )}
      {retryError && (
        <div className="du-sset-body">
          <Notice tone="err">{retryError}</Notice>
        </div>
      )}
      <DiagnosticsExport />
    </SettingsSection>
  );
}

export function StartupFallbackDiagnosticsSection({ failure }: { failure?: string } = {}) {
  return (
    <SettingsSection title="启动诊断" ariaLabel="启动诊断">
      {failure && (
        <SettingRow title="启动已阻止" description={failure}>
          <StatusDot state="failed" label="启动已阻止" />
        </SettingRow>
      )}
      <DiagnosticsExport />
    </SettingsSection>
  );
}

export function DiagnosticsExport() {
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: 'ok' | 'active' | 'err'; detail: string }>();

  async function save() {
    setBusy(true);
    setNotice(undefined);
    try {
      setNotice(exportNotice(await invoke<string | null>('export_diagnostics')));
    } catch (error) {
      setNotice({ tone: 'err', detail: String(error) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <SettingRow
        title="脱敏诊断包"
        description="导出含版本、隔离自检、工具链登记与近期脱敏日志的诊断汇总；系统崩溃报告位于 ~/Library/Logs/DiagnosticReports。"
      >
        <Button icon="download" size="sm" disabled={busy} onClick={() => void save()}>
          {busy ? '正在导出诊断包…' : '导出诊断包'}
        </Button>
      </SettingRow>
      {notice && (
        <div className="du-sset-body">
          <Notice tone={notice.tone === 'ok' ? 'ok' : notice.tone === 'err' ? 'err' : 'warn'} title="诊断包">
            {notice.detail}
          </Notice>
        </div>
      )}
    </>
  );
}

function StartupStepsTable({ steps }: { steps: StartupStep[] }) {
  const rows = flattenStartupSteps(steps).map((row) => {
    const status = STEP_STATUS[row.state];
    return {
      step: (
        <span className={row.depth > 0 ? 'pl-4 text-muted' : 'font-medium text-primary'}>
          {row.depth > 0 ? `↳ ${row.label}` : row.label}
        </span>
      ),
      status: <StatusDot state={status.dot} label={status.label} />,
      detail: <span className="break-all font-mono text-xs text-muted">{row.detail}</span>,
    };
  });

  return (
    <div className="du-sset-table-wrap">
      <Table caption="启动序列诊断" columns={STARTUP_STEP_COLUMNS} rows={rows} />
    </div>
  );
}
