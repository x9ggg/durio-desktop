// 全局「数据管理」面板（票 151／152／183；规格 150 §1–2、D2、D3）：提供「创建完整备份」「从完整备份恢复」
// 与「核心库完整性核对」入口。判断、互斥状态与文案投影全部位于 dataManagementView.ts。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useReducer, useRef } from 'react';
import type {
  CoreStoreCorruption,
  FullBackupCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
  StoreIntegrityReport,
} from '@durio/protocol';
import {
  describeBackupInspection,
  describeCreatedBackup,
  describeIntegrityReport,
  initialDataManagementState,
  isDataManagementBusy,
  reduceDataManagement,
  type BackupInspectionView,
  type NoticeLine,
} from './dataManagementView.ts';
import type { FormattedBlocker } from './projectErasureView.ts';
import { toneToNoticeTone } from './settings/settingsModel.ts';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import {
  Button,
  Dialog,
  KeyValueGrid,
  Notice,
  ResourceList,
  StatusDot,
  TONE_TO_DOT,
  type ResourceItem,
} from './ui/index.ts';

const BACKUP_SCOPE_ENTRIES = [
  ['包含', '核心库一致快照、全部当前引用对象（Blob）与 SHA-256 校验清单'],
  [
    '不包含',
    '登录钥匙串凭证、Provider 私有状态（providers.noindex/）、索引（index.noindex/）、临时副本（copies/）、账本（ledger/）、旧备份（backups/）、移旁副本（replaced/）、日志（logs/）、作业（jobs/）与 Workspace 源码',
  ],
] as const;

export type BackupInspectionDialogProps = {
  readonly view: BackupInspectionView | undefined;
  readonly busy: boolean;
  readonly confirmDisabled?: boolean;
  readonly confirmingLabel?: string;
  readonly confirmLabel?: string;
  readonly notice?: NoticeLine;
  readonly blockers?: readonly FormattedBlocker[];
  readonly onConfirm: () => void;
  readonly onClose: () => void;
};

/** 完整备份恢复校验与二次确认弹窗（DataManagementPanel 与 StartupRecoveryPanel 共用）。 */
export function BackupInspectionDialog({
  view,
  busy,
  confirmDisabled = false,
  confirmingLabel = '正在恢复并重启…',
  confirmLabel = '确认恢复并重启',
  notice,
  blockers,
  onConfirm,
  onClose,
}: BackupInspectionDialogProps) {
  const credentialItems: ResourceItem[] = view
    ? view.credentials.map((cred) => ({
        id: cred.credentialName,
        icon: 'key',
        title: `${cred.label}（${cred.serviceStateLabel}）`,
        tags: [{ label: cred.missing ? '需补录' : '可用', tone: cred.missing ? 'brand' : 'outline' }],
        description: cred.statusText,
      }))
    : [];

  return (
    <Dialog
      open={Boolean(view)}
      role="alertdialog"
      title={view?.title ?? '完整备份校验'}
      maxWidth={580}
      className="max-h-[85vh] overflow-y-auto"
      onClose={() => {
        if (!busy) onClose();
      }}
      footer={
        <>
          <Button variant="ghost" size="sm" disabled={busy} onClick={onClose}>
            {view?.canConfirm ? '取消' : '关闭'}
          </Button>
          {view?.canConfirm && (
            <Button variant="primary" size="sm" disabled={busy || confirmDisabled} onClick={onConfirm}>
              {busy ? confirmingLabel : confirmLabel}
            </Button>
          )}
        </>
      }
    >
      {view && (
        <div className="flex flex-col gap-3">
          {notice && (
            <Notice tone={toneToNoticeTone(notice.tone)} title={notice.label}>
              {notice.detail}
            </Notice>
          )}

          {blockers && blockers.length > 0 && (
            <Notice tone="err" title={`存在 ${blockers.length} 项活跃阻塞项，无法恢复`}>
              <ul className="mt-1 list-disc space-y-0.5 pl-4 text-xs">
                {blockers.map((blocker) => (
                  <li key={blocker.key} className="break-all">
                    {blocker.summaryLine}
                  </li>
                ))}
              </ul>
            </Notice>
          )}

          <div className="flex items-start gap-2 text-sm">
            <StatusDot
              state={TONE_TO_DOT[view.tone]}
              label={view.title}
              className="shrink-0 font-medium text-primary"
            />
            <span className="text-muted">{view.summary}</span>
          </div>

          <KeyValueGrid entries={view.facts} />

          {credentialItems.length > 0 && (
            <div className="flex flex-col gap-1.5">
              <p className="text-xs font-medium text-primary">本机钥匙串凭证引用核查</p>
              <div className="du-sset-card">
                <ResourceList dense items={credentialItems} />
              </div>
            </div>
          )}

          {view.missingBlobs.length > 0 && (
            <Notice
              tone="warn"
              title={`备份清单记录了 ${view.missingBlobs.length} 份缺失或损坏对象（恢复后保持缺失，不伪装完整）`}
            >
              <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-xs">
                {view.missingBlobs.map((gap) => (
                  <li key={gap.id} className="break-all">
                    {gap.id} · {gap.reason}
                  </li>
                ))}
              </ul>
            </Notice>
          )}

          {view.confirmLines.length > 0 && (
            <ul className="list-disc space-y-1 pl-4 text-xs text-muted">
              {view.confirmLines.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Dialog>
  );
}

export type DataManagementPanelProps = {
  /** 运行中已触发损坏停写保护态时由上层传入，锁定主界面备份／恢复入口并引导走顶部重启横幅（D2）。 */
  storeCorruption?: CoreStoreCorruption | null;
  panelRef?: React.RefObject<HTMLElement | null>;
};

export function DataManagementPanel({ storeCorruption, panelRef }: DataManagementPanelProps = {}) {
  const [state, dispatch] = useReducer(reduceDataManagement, undefined, initialDataManagementState);
  const mountedRef = useRef(true);
  const inFlightRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const createdView = useMemo(
    () => (state.createdBackup ? describeCreatedBackup(state.createdBackup) : undefined),
    [state.createdBackup],
  );
  const inspectionView = useMemo(
    () => (state.inspection ? describeBackupInspection(state.inspection) : undefined),
    [state.inspection],
  );
  const integrityView = useMemo(
    () => (state.integrityReport ? describeIntegrityReport(state.integrityReport) : undefined),
    [state.integrityReport],
  );

  const busy = isDataManagementBusy(state);
  const haltedByCorruption = Boolean(storeCorruption);

  async function handleCreateBackup() {
    if (busy || haltedByCorruption || inFlightRef.current) return;
    inFlightRef.current = true;
    dispatch({ type: 'beginCreate' });
    try {
      const created = await invoke<FullBackupCreated | null>('create_full_backup', { targetDir: null });
      if (!mountedRef.current) return;
      if (created === null) dispatch({ type: 'cancelCreate' });
      else dispatch({ type: 'finishCreate', created });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failCreate', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleInspectBackup() {
    if (busy || haltedByCorruption || inFlightRef.current) return;
    inFlightRef.current = true;
    dispatch({ type: 'beginInspect' });
    try {
      const inspection = await invoke<FullBackupInspection | null>('inspect_full_backup', { backupDir: null });
      if (!mountedRef.current) return;
      if (inspection === null) dispatch({ type: 'cancelInspect' });
      else dispatch({ type: 'finishInspect', inspection });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failInspect', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleConfirmRestore() {
    if (busy || haltedByCorruption || inFlightRef.current || !state.inspection?.valid) return;
    const backupDir = state.inspection.directory;
    inFlightRef.current = true;
    dispatch({ type: 'beginRestore' });
    try {
      const outcome = await invoke<FullBackupRestoreOutcome>('restore_from_full_backup', { backupDir });
      if (mountedRef.current) dispatch({ type: 'finishRestore', outcome });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failRestore', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleCheckIntegrity() {
    if (busy || inFlightRef.current) return;
    inFlightRef.current = true;
    dispatch({ type: 'beginCheckIntegrity' });
    try {
      const report = await invoke<StoreIntegrityReport>('check_store_integrity');
      if (mountedRef.current) dispatch({ type: 'finishCheckIntegrity', report });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failCheckIntegrity', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  return (
    <>
      <SettingsSection title="完整备份与恢复" sectionRef={panelRef} id="data-management-panel" ariaLabel="数据管理">
        <SettingRow
          title="创建与恢复完整备份"
          description="创建含 SHA-256 校验清单的一致快照，或检验并从既有完整备份恢复（移旁保留原库并按账本重放撤权与清除）。"
        >
          <Button
            variant="primary"
            size="sm"
            icon="download"
            disabled={busy || haltedByCorruption}
            onClick={() => void handleCreateBackup()}
          >
            {state.creatingBackup ? '正在创建完整备份…' : '创建完整备份…'}
          </Button>
          <Button
            size="sm"
            icon="undo"
            disabled={busy || haltedByCorruption}
            onClick={() => void handleInspectBackup()}
          >
            {state.inspectingBackup ? '正在检验备份…' : '从完整备份恢复…'}
          </Button>
        </SettingRow>

        <div className="du-sset-body">
          <KeyValueGrid sans entries={BACKUP_SCOPE_ENTRIES} />
        </div>

        {haltedByCorruption && (
          <div className="du-sset-body">
            <Notice tone="err">
              核心库已进入损坏停写保护态，当前已禁用备份与内嵌恢复；请点击页面顶部横幅「重启并进入恢复页面」。
            </Notice>
          </div>
        )}

        {state.backupNotice && (
          <div className="du-sset-body">
            <Notice tone={toneToNoticeTone(state.backupNotice.tone)} title={state.backupNotice.label}>
              {state.backupNotice.detail}
            </Notice>
          </div>
        )}

        {createdView && (
          <div className="du-sset-body flex flex-col gap-3">
            <KeyValueGrid entries={createdView.facts} />
            {createdView.missingWarning && (
              <Notice tone="warn" title={createdView.missingWarning}>
                <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-xs">
                  {createdView.missingBlobs.map((gap) => (
                    <li key={gap.id} className="break-all">
                      {gap.id} · {gap.reason}
                    </li>
                  ))}
                </ul>
              </Notice>
            )}
            <details className="text-xs text-muted">
              <summary className="cursor-pointer">明确排除项（共 {createdView.excluded.length} 项）</summary>
              <ul className="mt-1 list-disc space-y-0.5 pl-4">
                {createdView.excluded.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </details>
          </div>
        )}

        {state.restoreNotice && (
          <div className="du-sset-body">
            <Notice tone={toneToNoticeTone(state.restoreNotice.tone)} title={state.restoreNotice.label}>
              {state.restoreNotice.detail}
            </Notice>
          </div>
        )}

        {state.restoreMissingWarning && state.restoreMissingBlobs.length > 0 && (
          <div className="du-sset-body">
            <Notice tone="warn" title={state.restoreMissingWarning}>
              <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-xs">
                {state.restoreMissingBlobs.map((gap) => (
                  <li key={gap.id} className="break-all">
                    {gap.id} · {gap.reason}
                  </li>
                ))}
              </ul>
            </Notice>
          </div>
        )}

        {state.restoreBlockers.length > 0 && (
          <div className="du-sset-body">
            <Notice tone="err" title="当前存在活跃阻塞项，无法恢复">
              <ul className="mt-1 list-disc space-y-0.5 pl-4 text-xs">
                {state.restoreBlockers.map((blocker) => (
                  <li key={blocker.key} className="break-all">
                    {blocker.summaryLine}
                  </li>
                ))}
              </ul>
            </Notice>
          </div>
        )}
      </SettingsSection>

      <SettingsSection title="核心库完整性核对">
        <SettingRow
          title="只读完整性检查"
          description="以只读连接执行 PRAGMA quick_check 核对核心库结构；若发现损坏会立即停写并引导重启进入恢复页面。"
        >
          <Button size="sm" icon="shield" disabled={busy} onClick={() => void handleCheckIntegrity()}>
            {state.checkingIntegrity ? '正在核对完整性…' : '核对核心库完整性'}
          </Button>
        </SettingRow>

        {state.integrityNotice && (
          <div className="du-sset-body">
            <Notice tone={toneToNoticeTone(state.integrityNotice.tone)} title={state.integrityNotice.label}>
              {state.integrityNotice.detail}
            </Notice>
          </div>
        )}

        {integrityView && integrityView.findings.length > 0 && (
          <div className="du-sset-body">
            <Notice tone="err" title="检测到核心库结构问题">
              <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-xs">
                {integrityView.findings.map((finding) => (
                  <li key={finding} className="break-all">
                    {finding}
                  </li>
                ))}
              </ul>
            </Notice>
          </div>
        )}
      </SettingsSection>

      <BackupInspectionDialog
        view={inspectionView}
        busy={busy}
        confirmDisabled={haltedByCorruption}
        confirmingLabel={state.restoringBackup ? '正在恢复并重启…' : '正在处理…'}
        notice={state.restoreNotice}
        blockers={state.restoreBlockers}
        onConfirm={() => void handleConfirmRestore()}
        onClose={() => dispatch({ type: 'closeInspection' })}
      />
    </>
  );
}
