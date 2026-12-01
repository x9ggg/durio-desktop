// 全局「数据管理」面板（票 151／152；规格 150 §1–2、D2、D3）：提供「创建完整备份」「从完整备份恢复」
// 与「核心库完整性核对」入口。判断、互斥状态与文案投影全部位于 dataManagementView.ts。
import { invoke } from '@tauri-apps/api/core';
import { Fragment, useEffect, useMemo, useReducer, useRef } from 'react';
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
} from './dataManagementView.ts';
import { DOT, type Tone } from './runView.ts';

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
    <section
      ref={panelRef}
      id="data-management-panel"
      aria-label="数据管理"
      tabIndex={-1}
      className="rounded-xl border border-line bg-raised p-5 outline-none focus:ring-2 focus:ring-brand/40"
    >
      <h2 className="mb-3 text-[15px] font-semibold text-primary">数据管理</h2>

      <div className="flex flex-col gap-3">
        <p className="text-xs text-muted">
          完整备份包含核心库一致快照、全部当前引用对象（Blob）与 SHA-256 校验清单；绝不含登录钥匙串凭证、
          providers.noindex/、index.noindex/、copies/、ledger/、backups/、replaced/ 与 logs/。
        </p>

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="button"
            disabled={busy || haltedByCorruption}
            onClick={() => void handleCreateBackup()}
            className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
          >
            {state.creatingBackup ? '正在创建完整备份…' : '创建完整备份…'}
          </button>
          <button
            type="button"
            disabled={busy || haltedByCorruption}
            onClick={() => void handleInspectBackup()}
            className="shrink-0 rounded-md border border-line px-4 py-1.5 text-sm font-medium text-primary disabled:opacity-50"
          >
            {state.inspectingBackup ? '正在检验备份…' : '从完整备份恢复…'}
          </button>
        </div>

        {haltedByCorruption && (
          <p className="text-xs text-err">
            核心库已进入损坏停写保护态，当前已禁用备份与内嵌恢复；请点击页面顶部横幅「重启并进入恢复页面」。
          </p>
        )}

        {state.backupNotice && <StatusRow {...state.backupNotice} />}

        {createdView && (
          <div className="flex flex-col gap-2 rounded-md bg-subtle p-3 text-xs">
            <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-muted">
              {createdView.facts.map(([term, value]) => (
                <Fragment key={term}>
                  <dt>{term}</dt>
                  <dd className="break-all text-primary">{value}</dd>
                </Fragment>
              ))}
            </dl>
            {createdView.missingWarning && (
              <div className="rounded border border-line bg-raised p-2 text-active">
                <p className="font-medium">{createdView.missingWarning}</p>
                <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono">
                  {createdView.missingBlobs.map((gap) => (
                    <li key={gap.id} className="break-all">
                      {gap.id} · {gap.reason}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <details className="text-muted">
              <summary className="cursor-pointer">明确排除项（共 {createdView.excluded.length} 项）</summary>
              <ul className="mt-1 list-disc space-y-0.5 pl-4">
                {createdView.excluded.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </details>
          </div>
        )}

        {state.restoreNotice && <StatusRow {...state.restoreNotice} />}

        {state.restoreMissingWarning && state.restoreMissingBlobs.length > 0 && (
          <div className="rounded border border-line bg-subtle p-3 text-xs text-active">
            <p className="font-medium">{state.restoreMissingWarning}</p>
            <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono">
              {state.restoreMissingBlobs.map((gap) => (
                <li key={gap.id} className="break-all">
                  {gap.id} · {gap.reason}
                </li>
              ))}
            </ul>
          </div>
        )}

        {state.restoreBlockers.length > 0 && (
          <ul className="rounded-md border border-line bg-subtle p-3 text-xs text-err">
            {state.restoreBlockers.map((blocker) => (
              <li key={blocker.key} className="break-all">
                {blocker.summaryLine}
              </li>
            ))}
          </ul>
        )}

        {inspectionView && (
          <div
            role="alertdialog"
            aria-label={inspectionView.title}
            className="mt-1 flex flex-col gap-3 rounded-md border border-line bg-subtle p-4 text-sm"
          >
            <StatusRow tone={inspectionView.tone} label={inspectionView.title} detail={inspectionView.summary} />

            <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
              {inspectionView.facts.map(([term, value]) => (
                <Fragment key={term}>
                  <dt>{term}</dt>
                  <dd className="break-all text-primary">{value}</dd>
                </Fragment>
              ))}
            </dl>

            {inspectionView.credentials.length > 0 && (
              <div className="flex flex-col gap-1 rounded border border-line bg-raised p-3 text-xs">
                <p className="font-medium text-primary">本机钥匙串凭证引用核查</p>
                <ul className="flex flex-col gap-1">
                  {inspectionView.credentials.map((cred) => (
                    <li key={cred.credentialName} className={cred.missing ? 'text-active' : 'text-muted'}>
                      {cred.label}（{cred.serviceStateLabel}）· {cred.statusText}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {inspectionView.missingBlobs.length > 0 && (
              <div className="flex flex-col gap-1 rounded border border-line bg-raised p-3 text-xs text-active">
                <p className="font-medium">
                  备份清单记录了 {inspectionView.missingBlobs.length} 份缺失或损坏对象（恢复后保持缺失，不伪装完整）
                </p>
                <ul className="list-disc space-y-0.5 pl-4 font-mono">
                  {inspectionView.missingBlobs.map((gap) => (
                    <li key={gap.id} className="break-all">
                      {gap.id} · {gap.reason}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {inspectionView.confirmLines.length > 0 && (
              <ul className="list-disc space-y-1 pl-4 text-xs text-muted">
                {inspectionView.confirmLines.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            )}

            <div className="flex flex-wrap items-center gap-2">
              {inspectionView.canConfirm && (
                <button
                  type="button"
                  disabled={busy || haltedByCorruption}
                  onClick={() => void handleConfirmRestore()}
                  className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
                >
                  {state.restoringBackup ? '正在恢复并重启…' : '确认恢复并重启'}
                </button>
              )}
              <button
                type="button"
                disabled={busy}
                onClick={() => dispatch({ type: 'closeInspection' })}
                className="rounded-md border border-line px-3 py-1.5 text-sm text-primary disabled:opacity-50"
              >
                {inspectionView.canConfirm ? '取消' : '关闭'}
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="mt-4 border-t border-line pt-4">
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-medium text-primary">核心库完整性核对</h3>
              <p className="mt-0.5 text-xs text-muted">
                以只读连接执行 PRAGMA quick_check 核对核心库结构；若发现损坏会立即停写并引导重启进入恢复页面。
              </p>
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleCheckIntegrity()}
              className="shrink-0 rounded-md border border-line px-4 py-1.5 text-sm font-medium text-primary disabled:opacity-50"
            >
              {state.checkingIntegrity ? '正在核对完整性…' : '核对核心库完整性'}
            </button>
          </div>
          {state.integrityNotice && <StatusRow {...state.integrityNotice} />}
          {integrityView && integrityView.findings.length > 0 && (
            <ul className="list-disc space-y-0.5 rounded-md border border-err bg-subtle p-3 pl-7 font-mono text-xs text-err">
              {integrityView.findings.map((finding) => (
                <li key={finding} className="break-all">
                  {finding}
                </li>
              ))}
            </ul>
          )}
        </div>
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
