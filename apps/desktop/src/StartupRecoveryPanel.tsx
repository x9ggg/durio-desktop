// 统一启动恢复门禁（票 152；规格 150 §2、票 19 Q13）：
// 替代原仅限快照的恢复面板，严格按宿主 `StartupReport` 能力开关呈现三张显式恢复卡片：
// (1) 从完整备份恢复、(2) 从迁移前快照恢复、(3) 新建空库（历史不可用，带二次确认）。
// 所有投影、互斥判定与二次确认文案全部来自 startupRecoveryView.ts。
import { invoke } from '@tauri-apps/api/core';
import { Fragment, useEffect, useMemo, useReducer, useRef } from 'react';
import type {
  FreshStoreCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
  SnapshotRestoreOptions,
  SnapshotRestored,
} from '@durio/protocol';
import { DOT, type Tone } from './runView.ts';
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

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-1 text-[15px] font-semibold text-primary">启动恢复选项</h2>
      <p className="mb-4 text-xs text-muted">
        durio
        不会自动重建或覆盖受损的核心库。请明确选择以下恢复路径之一，当前核心库会先安全移旁保留，完成后自动重启应用。
      </p>

      <div className="flex flex-col gap-4">
        {cards.includes('fullBackup') && (
          <div className="flex flex-col gap-3 rounded-lg border border-line bg-subtle p-4">
            <div>
              <h3 className="text-sm font-semibold text-primary">1. 从完整备份恢复</h3>
              <p className="mt-1 text-xs text-muted">
                选择此前导出的外部完整备份目录（含 core.db、引用对象与 manifest.json）；检验 SHA-256 与 Schema
                版本兼容后移旁当前库并重启，自动重放撤销与清除账本。
              </p>
            </div>
            <div>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleInspectBackup()}
                className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
              >
                {state.inspectingBackup ? '正在检验完整备份…' : '选择完整备份目录并检验…'}
              </button>
            </div>
            {state.backupNotice && <StatusRow {...state.backupNotice} />}
            {state.backupMissingWarning && state.backupMissingBlobs.length > 0 && (
              <div className="rounded border border-line bg-raised p-3 text-xs text-active">
                <p className="font-medium">{state.backupMissingWarning}</p>
                <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono">
                  {state.backupMissingBlobs.map((gap) => (
                    <li key={gap.id} className="break-all">
                      {gap.id} · {gap.reason}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {state.backupBlockers.length > 0 && (
              <ul className="rounded-md border border-line bg-raised p-3 text-xs text-err">
                {state.backupBlockers.map((blocker) => (
                  <li key={blocker.key} className="break-all">
                    {blocker.summaryLine}
                  </li>
                ))}
              </ul>
            )}
            {backupInspectionView && (
              <div
                role="alertdialog"
                aria-label={backupInspectionView.title}
                className="flex flex-col gap-3 rounded-md border border-line bg-raised p-4 text-sm"
              >
                <StatusRow
                  tone={backupInspectionView.tone}
                  label={backupInspectionView.title}
                  detail={backupInspectionView.summary}
                />
                <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
                  {backupInspectionView.facts.map(([term, value]) => (
                    <Fragment key={term}>
                      <dt>{term}</dt>
                      <dd className="break-all text-primary">{value}</dd>
                    </Fragment>
                  ))}
                </dl>
                {backupInspectionView.credentials.length > 0 && (
                  <div className="flex flex-col gap-1 rounded border border-line bg-subtle p-3 text-xs">
                    <p className="font-medium text-primary">本机钥匙串凭证引用核查</p>
                    <ul className="flex flex-col gap-1">
                      {backupInspectionView.credentials.map((cred) => (
                        <li key={cred.credentialName} className={cred.missing ? 'text-active' : 'text-muted'}>
                          {cred.label}（{cred.serviceStateLabel}）· {cred.statusText}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {backupInspectionView.missingBlobs.length > 0 && (
                  <div className="flex flex-col gap-1 rounded border border-line bg-subtle p-3 text-xs text-active">
                    <p className="font-medium">
                      备份清单记录了 {backupInspectionView.missingBlobs.length}{' '}
                      份缺失或损坏对象（恢复后保持缺失，不伪装完整）
                    </p>
                    <ul className="list-disc space-y-0.5 pl-4 font-mono">
                      {backupInspectionView.missingBlobs.map((gap) => (
                        <li key={gap.id} className="break-all">
                          {gap.id} · {gap.reason}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {backupInspectionView.confirmLines.length > 0 && (
                  <ul className="list-disc space-y-1 pl-4 text-xs text-muted">
                    {backupInspectionView.confirmLines.map((line) => (
                      <li key={line}>{line}</li>
                    ))}
                  </ul>
                )}
                <div className="flex flex-wrap items-center gap-2">
                  {backupInspectionView.canConfirm && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleConfirmBackupRestore()}
                      className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
                    >
                      {state.restoringBackup ? '正在恢复并重启…' : '确认恢复并重启'}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => dispatch({ type: 'closeBackupInspection' })}
                    className="rounded-md border border-line px-3 py-1.5 text-sm text-primary disabled:opacity-50"
                  >
                    {backupInspectionView.canConfirm ? '取消' : '关闭'}
                  </button>
                </div>
              </div>
            )}
          </div>
        )}

        {cards.includes('snapshot') && (
          <div className="flex flex-col gap-3 rounded-lg border border-line bg-subtle p-4">
            <div>
              <h3 className="text-sm font-semibold text-primary">2. 从迁移前快照恢复</h3>
              <p className="mt-1 text-xs text-muted">
                从应用数据区 backups/
                下的迁移前自动快照恢复核心库（不含快照后新增记录）；重启后自动迁移、重放撤销与清除账本并停用保存规则。
              </p>
            </div>
            {state.snapshotLoadError && (
              <StatusRow tone="err" label="无法列出迁移前快照" detail={state.snapshotLoadError} />
            )}
            {state.snapshotNotice && <StatusRow {...state.snapshotNotice} />}
            {snapshotView?.empty && <p className="text-xs text-muted">{snapshotView.empty}</p>}
            {snapshotView && snapshotView.choices.length > 0 && (
              <ul className="flex flex-col gap-1.5 text-sm">
                {snapshotView.choices.map((choice) => (
                  <li key={choice.name} className="flex flex-wrap items-center gap-3">
                    <button
                      type="button"
                      disabled={!choice.selectable || busy}
                      onClick={() => dispatch({ type: 'chooseSnapshot', name: choice.name })}
                      className="rounded border border-line bg-raised px-3 py-1 text-xs text-primary disabled:opacity-50"
                    >
                      选择
                    </button>
                    <span className="font-mono text-xs text-primary">{choice.label}</span>
                    {choice.reason && <span className="text-xs text-muted">{choice.reason}</span>}
                  </li>
                ))}
              </ul>
            )}
            {state.chosenSnapshot && snapshotConfirm && (
              <div
                role="alertdialog"
                aria-label={snapshotConfirm.title}
                className="flex flex-col gap-2 rounded-md border border-line bg-raised p-4 text-sm"
              >
                <p className="font-medium text-primary">{snapshotConfirm.title}</p>
                <ul className="list-disc space-y-1 pl-4 text-xs text-muted">
                  {snapshotConfirm.lines.map((line) => (
                    <li key={line}>{line}</li>
                  ))}
                </ul>
                <div className="mt-1 flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleConfirmSnapshotRestore()}
                    className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
                  >
                    {state.restoringSnapshot ? '正在恢复并重启…' : '确认恢复并重启'}
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => dispatch({ type: 'cancelSnapshotConfirm' })}
                    className="rounded-md border border-line px-3 py-1.5 text-sm text-primary disabled:opacity-50"
                  >
                    取消
                  </button>
                </div>
              </div>
            )}
          </div>
        )}

        {cards.includes('freshStore') && (
          <div className="flex flex-col gap-3 rounded-lg border border-line bg-subtle p-4">
            <div>
              <h3 className="text-sm font-semibold text-primary">3. 新建空库（历史不可用）</h3>
              <p className="mt-1 text-xs text-muted">
                若无可用备份或快照，可将受损核心库移旁保留至 replaced/core-&lt;时间戳&gt;-corrupt/
                并以全新空库重启；磁盘项目文件、钥匙串凭证与 blobs/、backups/、ledger/ 均不动。
              </p>
            </div>
            <div>
              <button
                type="button"
                disabled={busy}
                onClick={() => dispatch({ type: 'openFreshStoreConfirm' })}
                className="rounded-md border border-err px-4 py-1.5 text-sm font-medium text-err disabled:opacity-50"
              >
                {state.creatingFreshStore ? '正在移旁并准备新建空库…' : '新建空库（历史不可用）…'}
              </button>
            </div>
            {state.freshStoreNotice && <StatusRow {...state.freshStoreNotice} />}
            {freshConfirm && (
              <div
                role="alertdialog"
                aria-label={freshConfirm.title}
                className="flex flex-col gap-2 rounded-md border border-err bg-raised p-4 text-sm"
              >
                <p className="font-medium text-err">{freshConfirm.title}</p>
                <ul className="list-disc space-y-1 pl-4 text-xs text-body">
                  {freshConfirm.lines.map((line) => (
                    <li key={line} className="break-all">
                      {line}
                    </li>
                  ))}
                </ul>
                <div className="mt-1 flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleConfirmFreshStore()}
                    className="rounded-md border border-err bg-subtle px-4 py-1.5 text-sm font-medium text-err disabled:opacity-50"
                  >
                    {state.creatingFreshStore ? '正在移旁并重启…' : freshConfirm.confirmLabel}
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => dispatch({ type: 'cancelFreshStoreConfirm' })}
                    className="rounded-md border border-line px-3 py-1.5 text-sm text-primary disabled:opacity-50"
                  >
                    取消
                  </button>
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </section>
  );
}

function StatusRow({ tone, label, detail }: { tone: Tone; label: string; detail: string }) {
  return (
    <p className="flex items-start gap-2 text-sm">
      <span className={`mt-1.5 size-2 shrink-0 rounded-full ${DOT[tone]}`} />
      <span className="shrink-0 font-medium text-primary">{label}</span>
      <span className="break-all text-muted">{detail}</span>
    </p>
  );
}
