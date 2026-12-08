// 统一启动恢复门禁（票 152、183；规格 150 §2、票 19 Q13）：
// 严格按宿主 `StartupReport` 能力开关呈现三张显式恢复路径：
// (1) 从完整备份恢复、(2) 从迁移前快照恢复、(3) 新建空库（历史不可用，带二次确认）。
// 所有投影、互斥判定与二次确认文案全部来自 startupRecoveryView.ts。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useReducer, useRef } from 'react';
import type {
  FreshStoreCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
  SnapshotRestoreOptions,
  SnapshotRestored,
} from '@durio/protocol';
import { BackupInspectionDialog } from './DataManagementPanel.tsx';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import { viewSnapshotChoices } from './snapshotRestoreView.ts';
import {
  confirmFreshStoreReset,
  confirmStartupSnapshotRestore,
  describeStartupBackupInspection,
  initialStartupRecoveryState,
  isStartupRecoveryBusy,
  reduceStartupRecovery,
  visibleRecoveryCards,
  type StartupRecoveryCapabilities,
} from './startupRecoveryView.ts';
import { Button, Dialog, KeyValueGrid, Notice, ResourceList, type ResourceItem } from './ui/index.ts';

export type StartupRecoveryPanelProps = {
  capabilities: StartupRecoveryCapabilities;
};

export function StartupRecoveryPanel({ capabilities }: StartupRecoveryPanelProps) {
  const [state, dispatch] = useReducer(reduceStartupRecovery, undefined, initialStartupRecoveryState);
  const mountedRef = useRef(true);
  const inFlightRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!capabilities.snapshotRestore) return;
    let active = true;
    invoke<SnapshotRestoreOptions>('snapshot_restore_options').then(
      (options) => {
        if (active) dispatch({ type: 'loadedSnapshots', options });
      },
      (error: unknown) => {
        if (active) dispatch({ type: 'failedSnapshots', error });
      },
    );
    return () => {
      active = false;
    };
  }, [capabilities.snapshotRestore]);

  const cards = useMemo(() => visibleRecoveryCards(capabilities), [capabilities]);
  const corruptSideline = capabilities.freshStoreReset;
  const busy = isStartupRecoveryBusy(state);

  const backupInspectionView = useMemo(
    () =>
      state.backupInspection ? describeStartupBackupInspection(state.backupInspection, corruptSideline) : undefined,
    [state.backupInspection, corruptSideline],
  );
  const snapshotView = useMemo(
    () => (state.snapshotOptions ? viewSnapshotChoices(state.snapshotOptions) : undefined),
    [state.snapshotOptions],
  );
  const snapshotConfirm = useMemo(
    () =>
      state.snapshotOptions && state.chosenSnapshot
        ? confirmStartupSnapshotRestore(state.snapshotOptions, state.chosenSnapshot, corruptSideline)
        : undefined,
    [state.snapshotOptions, state.chosenSnapshot, corruptSideline],
  );
  const freshConfirm = useMemo(
    () => (state.confirmingFreshStore ? confirmFreshStoreReset(capabilities.dataArea) : undefined),
    [state.confirmingFreshStore, capabilities.dataArea],
  );

  async function handleInspectBackup() {
    if (busy || inFlightRef.current) return;
    inFlightRef.current = true;
    dispatch({ type: 'beginInspectBackup' });
    try {
      const inspection = await invoke<FullBackupInspection | null>('inspect_full_backup', { backupDir: null });
      if (!mountedRef.current) return;
      if (inspection === null) dispatch({ type: 'cancelInspectBackup' });
      else dispatch({ type: 'finishInspectBackup', inspection });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failInspectBackup', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleConfirmBackupRestore() {
    if (busy || inFlightRef.current || !state.backupInspection?.valid) return;
    const backupDir = state.backupInspection.directory;
    inFlightRef.current = true;
    dispatch({ type: 'beginRestoreBackup' });
    try {
      const outcome = await invoke<FullBackupRestoreOutcome>('restore_from_full_backup', { backupDir });
      if (mountedRef.current) dispatch({ type: 'finishRestoreBackup', outcome });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failRestoreBackup', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleConfirmSnapshotRestore() {
    if (busy || inFlightRef.current || !state.chosenSnapshot) return;
    const name = state.chosenSnapshot;
    inFlightRef.current = true;
    dispatch({ type: 'beginRestoreSnapshot' });
    try {
      const restored = await invoke<SnapshotRestored>('restore_snapshot', { name });
      if (mountedRef.current) dispatch({ type: 'finishRestoreSnapshot', restored });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failRestoreSnapshot', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  async function handleConfirmFreshStore() {
    if (busy || inFlightRef.current || !state.confirmingFreshStore) return;
    inFlightRef.current = true;
    dispatch({ type: 'beginFreshStore' });
    try {
      const created = await invoke<FreshStoreCreated>('create_fresh_store');
      if (mountedRef.current) dispatch({ type: 'finishFreshStore', created });
    } catch (error) {
      if (mountedRef.current) dispatch({ type: 'failFreshStore', error });
    } finally {
      inFlightRef.current = false;
    }
  }

  if (cards.length === 0) return null;

  const snapshotItems: ResourceItem[] = snapshotView
    ? snapshotView.choices.map((choice) => ({
        id: choice.name,
        icon: 'clock',
        mono: true,
        title: choice.label,
        description: choice.reason,
        off: !choice.selectable,
        control: (
          <Button
            size="sm"
            disabled={!choice.selectable || busy}
            onClick={() => dispatch({ type: 'chooseSnapshot', name: choice.name })}
          >
            选择
          </Button>
        ),
      }))
    : [];

  return (
    <>
      <SettingsSection
        title="启动恢复选项"
        description="durio 不会自动重建或覆盖受损的核心库。请明确选择以下恢复路径之一，当前核心库会先安全移旁保留，完成后自动重启应用。"
        ariaLabel="启动恢复选项"
      >
        {cards.includes('fullBackup') && (
          <>
            <SettingRow
              title="1. 从完整备份恢复"
              description="选择此前导出的外部完整备份目录（含 core.db、引用对象与 manifest.json）；检验 SHA-256 与 Schema 版本兼容后移旁当前库并重启，自动重放撤销与清除账本。"
            >
              <Button
                variant="primary"
                size="sm"
                icon="undo"
                disabled={busy}
                onClick={() => void handleInspectBackup()}
              >
                {state.inspectingBackup ? '正在检验完整备份…' : '选择完整备份目录并检验…'}
              </Button>
            </SettingRow>
            {state.backupNotice && (
              <div className="du-sset-body">
                <Notice
                  tone={state.backupNotice.tone === 'ok' ? 'ok' : state.backupNotice.tone === 'err' ? 'err' : 'warn'}
                  title={state.backupNotice.label}
                >
                  {state.backupNotice.detail}
                </Notice>
              </div>
            )}
            {state.backupMissingWarning && state.backupMissingBlobs.length > 0 && (
              <div className="du-sset-body">
                <Notice tone="warn" title={state.backupMissingWarning}>
                  <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-xs">
                    {state.backupMissingBlobs.map((gap) => (
                      <li key={gap.id} className="break-all">
                        {gap.id} · {gap.reason}
                      </li>
                    ))}
                  </ul>
                </Notice>
              </div>
            )}
            {state.backupBlockers.length > 0 && (
              <div className="du-sset-body">
                <Notice tone="err" title="存在阻塞项，无法恢复">
                  <ul className="mt-1 list-disc space-y-0.5 pl-4 text-xs">
                    {state.backupBlockers.map((blocker) => (
                      <li key={blocker.key} className="break-all">
                        {blocker.summaryLine}
                      </li>
                    ))}
                  </ul>
                </Notice>
              </div>
            )}
          </>
        )}

        {cards.includes('snapshot') && (
          <>
            <SettingRow
              title="2. 从迁移前快照恢复"
              description="从应用数据区 backups/ 下的迁移前自动快照恢复核心库（不含快照后新增记录）；重启后自动迁移、重放撤销与清除账本并停用保存规则。"
            />
            {state.snapshotLoadError && (
              <div className="du-sset-body">
                <Notice tone="err" title="无法列出迁移前快照">
                  {state.snapshotLoadError}
                </Notice>
              </div>
            )}
            {state.snapshotNotice && (
              <div className="du-sset-body">
                <Notice
                  tone={
                    state.snapshotNotice.tone === 'ok' ? 'ok' : state.snapshotNotice.tone === 'err' ? 'err' : 'warn'
                  }
                  title={state.snapshotNotice.label}
                >
                  {state.snapshotNotice.detail}
                </Notice>
              </div>
            )}
            {snapshotView?.empty && (
              <div className="du-sset-body">
                <p className="text-xs text-muted">{snapshotView.empty}</p>
              </div>
            )}
            {snapshotItems.length > 0 && <ResourceList dense items={snapshotItems} />}
          </>
        )}

        {cards.includes('freshStore') && (
          <>
            <SettingRow
              title="3. 新建空库（历史不可用）"
              description="若无可用备份或快照，可将受损核心库移旁保留至 replaced/core-<时间戳>-corrupt/ 并以全新空库重启；磁盘项目文件、钥匙串凭证与 blobs/、backups/、ledger/ 均不动。"
            >
              <Button
                variant="danger"
                size="sm"
                disabled={busy}
                onClick={() => dispatch({ type: 'openFreshStoreConfirm' })}
              >
                {state.creatingFreshStore ? '正在移旁并准备新建空库…' : '新建空库（历史不可用）…'}
              </Button>
            </SettingRow>
            {state.freshStoreNotice && (
              <div className="du-sset-body">
                <Notice
                  tone={
                    state.freshStoreNotice.tone === 'ok' ? 'ok' : state.freshStoreNotice.tone === 'err' ? 'err' : 'warn'
                  }
                  title={state.freshStoreNotice.label}
                >
                  {state.freshStoreNotice.detail}
                </Notice>
              </div>
            )}
          </>
        )}
      </SettingsSection>

      <BackupInspectionDialog
        view={backupInspectionView}
        busy={busy}
        confirmingLabel={state.restoringBackup ? '正在恢复并重启…' : '正在处理…'}
        onConfirm={() => void handleConfirmBackupRestore()}
        onClose={() => dispatch({ type: 'closeBackupInspection' })}
      />

      <Dialog
        open={Boolean(state.chosenSnapshot && snapshotConfirm)}
        role="alertdialog"
        title={snapshotConfirm?.title ?? '确认从迁移前快照恢复'}
        onClose={() => {
          if (!busy) dispatch({ type: 'cancelSnapshotConfirm' });
        }}
        footer={
          <>
            <Button
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() => dispatch({ type: 'cancelSnapshotConfirm' })}
            >
              取消
            </Button>
            <Button variant="primary" size="sm" disabled={busy} onClick={() => void handleConfirmSnapshotRestore()}>
              {state.restoringSnapshot ? '正在恢复并重启…' : '确认恢复并重启'}
            </Button>
          </>
        }
      >
        {snapshotConfirm && (
          <div className="flex flex-col gap-3 text-xs">
            {state.chosenSnapshot && <KeyValueGrid entries={[['目标快照', state.chosenSnapshot]]} />}
            <ul className="list-disc space-y-1 pl-4 text-muted">
              {snapshotConfirm.lines.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          </div>
        )}
      </Dialog>

      <Dialog
        open={Boolean(freshConfirm)}
        role="alertdialog"
        title={freshConfirm?.title ?? '确认新建空库'}
        onClose={() => {
          if (!busy) dispatch({ type: 'cancelFreshStoreConfirm' });
        }}
        footer={
          freshConfirm && (
            <>
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => dispatch({ type: 'cancelFreshStoreConfirm' })}
              >
                取消
              </Button>
              <Button variant="danger" size="sm" disabled={busy} onClick={() => void handleConfirmFreshStore()}>
                {state.creatingFreshStore ? '正在移旁并重启…' : freshConfirm.confirmLabel}
              </Button>
            </>
          )
        }
      >
        {freshConfirm && (
          <div className="flex flex-col gap-3 text-xs">
            <KeyValueGrid entries={[['应用数据区', capabilities.dataArea]]} />
            <ul className="list-disc space-y-1 pl-4 text-body">
              {freshConfirm.lines.map((line) => (
                <li key={line} className="break-all">
                  {line}
                </li>
              ))}
            </ul>
          </div>
        )}
      </Dialog>
    </>
  );
}
