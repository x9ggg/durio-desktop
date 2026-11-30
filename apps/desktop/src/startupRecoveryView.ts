// 启动恢复门禁（票 152；规格 150 §2、票 19 Q13）的纯视图模型与三选一状态机。
// 恢复能力开关完全以宿主 `StartupReport` 为单一事实来源，视图只做投影、互斥门控与二次确认文案呈现。
import type {
  BackupBlobGap,
  FreshStoreCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
  SnapshotRestoreOptions,
  SnapshotRestored,
} from '@durio/protocol';
import {
  describeBackupInspection,
  describeRestoreOutcome,
  type BackupInspectionView,
  type NoticeLine,
} from './dataManagementView.ts';
import type { FormattedBlocker } from './projectErasureView.ts';
import { confirmSnapshotRestore, type SnapshotRestoreConfirm } from './snapshotRestoreView.ts';
import type { Tone } from './runView.ts';

export type StartupRecoveryCapabilities = {
  dataArea: string;
  fullBackupRestore: boolean;
  snapshotRestore: boolean;
  freshStoreReset: boolean;
};

export type StartupRecoveryCardId = 'fullBackup' | 'snapshot' | 'freshStore';

export type FreshStoreConfirmView = {
  title: string;
  lines: string[];
  confirmLabel: string;
};

export type FreshStoreOutcomeView = {
  tone: Tone;
  label: string;
  detail: string;
};

/** 宿主是否至少开放了三项启动恢复入口中的一项。 */
export function hasAnyRecoveryOption(
  capabilities: Pick<StartupRecoveryCapabilities, 'fullBackupRestore' | 'snapshotRestore' | 'freshStoreReset'>,
): boolean {
  return capabilities.fullBackupRestore || capabilities.snapshotRestore || capabilities.freshStoreReset;
}

/** 按固定优先级顺序返回宿主允许展示的恢复卡片（单源取自 `StartupReport` 布尔字段）。 */
export function visibleRecoveryCards(capabilities: StartupRecoveryCapabilities): StartupRecoveryCardId[] {
  const cards: StartupRecoveryCardId[] = [];
  if (capabilities.fullBackupRestore) cards.push('fullBackup');
  if (capabilities.snapshotRestore) cards.push('snapshot');
  if (capabilities.freshStoreReset) cards.push('freshStore');
  return cards;
}

/** 启动页「从完整备份恢复」的校验预览投影：损坏态写明 `-corrupt` 移旁目录名。 */
export function describeStartupBackupInspection(
  inspection: FullBackupInspection,
  corruptSideline: boolean,
): BackupInspectionView {
  return describeBackupInspection(inspection, { corruptSideline });
}

/** 启动页「从迁移前快照恢复」的确认文案：损坏态补充写明 `-corrupt` 移旁路径与账本重放。 */
export function confirmStartupSnapshotRestore(
  options: SnapshotRestoreOptions,
  name: string,
  corruptSideline: boolean,
): SnapshotRestoreConfirm | undefined {
  const base = confirmSnapshotRestore(options, name);
  if (!base) return undefined;
  if (!corruptSideline) return base;
  return {
    title: base.title,
    lines: [
      base.lines[0]!,
      `当前受损核心库连同 WAL、共享内存与回滚日志文件将移旁保留在 ${options.dataArea}/replaced/core-<时间戳>-corrupt/，绝不删除；快照文件与 Blob 库不动。`,
      '恢复后 durio 将自动重启：若快照版本低于本构建会先迁移，并按撤销与清除账本（ledger/）重放已执行的清除与撤权、停用剩余保存的审批规则。',
    ],
  };
}

/** 启动页「新建空库（历史不可用）」二次确认文案（票 152、票 19 Q13）。 */
export function confirmFreshStoreReset(dataArea: string): FreshStoreConfirmView {
  return {
    title: '确认移旁受损核心库并新建空库（历史不可用）？',
    lines: [
      `移旁保留路径：当前受损 core.db（含 -wal、-shm、-journal）将原子移旁至 ${dataArea}/replaced/core-<时间戳>-corrupt/，绝不删除。`,
      '历史不可用范围：新建空库后，原有项目登记、历史对话与 Turn／Run 记录、Trace 与用量统计、审批与权限规则、验证计划及模型服务设置等核心库记录将不再出现在主界面中。',
      '磁盘与钥匙串不动：您磁盘上的全部项目与工作目录文件、系统登录钥匙串中的凭证，以及应用数据区内的 blobs/、backups/、ledger/ 均保持原样不动。',
      '确认后应用将清除损坏退出标记并自动重启，以全新空库进入欢迎态。',
    ],
    confirmLabel: '确认移旁并新建空库',
  };
}

/** 「新建空库（历史不可用）」完成后的状态提示投影。 */
export function describeFreshStoreCreated(created: FreshStoreCreated): FreshStoreOutcomeView {
  return {
    tone: 'active',
    label: '已准备新建空库',
    detail: created.replaced
      ? `受损核心库已移旁保留在 ${created.replaced}（blobs/、backups/、ledger/ 与磁盘文件、钥匙串均未改动）；正在重新启动并进入欢迎态…`
      : '已完成新建空库准备（未发现残留核心库文件，blobs/、backups/、ledger/ 与磁盘文件、钥匙串均未改动）；正在重新启动并进入欢迎态…',
  };
}

/** 「从迁移前快照恢复」完成后的状态提示投影。 */
export function describeSnapshotRestored(restored: SnapshotRestored): NoticeLine {
  return {
    tone: 'active',
    label: '快照恢复已完成',
    detail: `被替换的核心库已移旁保留在 ${restored.replaced}；正在重新启动并自动迁移／重放账本…`,
  };
}

// —— 启动恢复门禁三选一纯状态机（全局互斥，避免并发写 core.db.partial 或重复触发重启）——

export type StartupRecoveryState = {
  inspectingBackup: boolean;
  backupInspection: FullBackupInspection | undefined;
  restoringBackup: boolean;
  backupNotice: NoticeLine | undefined;
  backupBlockers: FormattedBlocker[];
  backupMissingBlobs: BackupBlobGap[];
  backupMissingWarning: string | undefined;
  snapshotOptions: SnapshotRestoreOptions | undefined;
  snapshotLoadError: string | undefined;
  chosenSnapshot: string | undefined;
  restoringSnapshot: boolean;
  snapshotNotice: NoticeLine | undefined;
  confirmingFreshStore: boolean;
  creatingFreshStore: boolean;
  freshStoreNotice: NoticeLine | undefined;
  recovered: boolean;
};

export type StartupRecoveryAction =
  | { type: 'loadedSnapshots'; options: SnapshotRestoreOptions }
  | { type: 'failedSnapshots'; error: unknown }
  | { type: 'beginInspectBackup' }
  | { type: 'cancelInspectBackup' }
  | { type: 'finishInspectBackup'; inspection: FullBackupInspection }
  | { type: 'failInspectBackup'; error: unknown }
  | { type: 'closeBackupInspection' }
  | { type: 'beginRestoreBackup' }
  | { type: 'finishRestoreBackup'; outcome: FullBackupRestoreOutcome }
  | { type: 'failRestoreBackup'; error: unknown }
  | { type: 'chooseSnapshot'; name: string }
  | { type: 'cancelSnapshotConfirm' }
  | { type: 'beginRestoreSnapshot' }
  | { type: 'finishRestoreSnapshot'; restored: SnapshotRestored }
  | { type: 'failRestoreSnapshot'; error: unknown }
  | { type: 'openFreshStoreConfirm' }
  | { type: 'cancelFreshStoreConfirm' }
  | { type: 'beginFreshStore' }
  | { type: 'finishFreshStore'; created: FreshStoreCreated }
  | { type: 'failFreshStore'; error: unknown };

export function initialStartupRecoveryState(): StartupRecoveryState {
  return {
    inspectingBackup: false,
    backupInspection: undefined,
    restoringBackup: false,
    backupNotice: undefined,
    backupBlockers: [],
    backupMissingBlobs: [],
    backupMissingWarning: undefined,
    snapshotOptions: undefined,
    snapshotLoadError: undefined,
    chosenSnapshot: undefined,
    restoringSnapshot: false,
    snapshotNotice: undefined,
    confirmingFreshStore: false,
    creatingFreshStore: false,
    freshStoreNotice: undefined,
    recovered: false,
  };
}

/** 单源互斥判定：任意恢复动作在途或已完成后，全部三张卡片按钮统一锁定。 */
export function isStartupRecoveryBusy(state: StartupRecoveryState): boolean {
  return (
    state.inspectingBackup ||
    state.restoringBackup ||
    state.restoringSnapshot ||
    state.creatingFreshStore ||
    state.recovered
  );
}

export function reduceStartupRecovery(
  state: StartupRecoveryState,
  action: StartupRecoveryAction,
): StartupRecoveryState {
  switch (action.type) {
    case 'loadedSnapshots':
      return {
        ...state,
        snapshotOptions: action.options,
        snapshotLoadError: undefined,
      };
    case 'failedSnapshots':
      return {
        ...state,
        snapshotLoadError: String(action.error),
      };
    case 'beginInspectBackup':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        inspectingBackup: true,
        backupNotice: undefined,
        backupBlockers: [],
        backupMissingBlobs: [],
        backupMissingWarning: undefined,
        chosenSnapshot: undefined,
        confirmingFreshStore: false,
      };
    case 'cancelInspectBackup':
      return {
        ...state,
        inspectingBackup: false,
        backupNotice: {
          tone: 'active',
          label: '未开始恢复',
          detail: '目录选择已取消，核心库保持原样未改动。',
        },
      };
    case 'finishInspectBackup':
      return {
        ...state,
        inspectingBackup: false,
        backupInspection: action.inspection,
        backupNotice: undefined,
        backupBlockers: [],
        backupMissingBlobs: [],
        backupMissingWarning: undefined,
      };
    case 'failInspectBackup':
      return {
        ...state,
        inspectingBackup: false,
        backupNotice: {
          tone: 'err',
          label: '检验完整备份失败',
          detail: String(action.error),
        },
      };
    case 'closeBackupInspection':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        backupInspection: undefined,
        backupBlockers: [],
      };
    case 'beginRestoreBackup':
      if (!state.backupInspection?.valid || isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        restoringBackup: true,
        backupNotice: undefined,
        backupBlockers: [],
        backupMissingBlobs: [],
        backupMissingWarning: undefined,
      };
    case 'finishRestoreBackup': {
      const projected = describeRestoreOutcome(action.outcome);
      if (projected.ok) {
        return {
          ...state,
          restoringBackup: false,
          recovered: true,
          backupInspection: undefined,
          backupBlockers: [],
          backupMissingBlobs: projected.missingBlobs,
          backupMissingWarning: projected.missingWarning,
          backupNotice: { tone: projected.tone, label: projected.label, detail: projected.detail },
        };
      }
      return {
        ...state,
        restoringBackup: false,
        backupBlockers: projected.blockers,
        backupMissingBlobs: [],
        backupMissingWarning: undefined,
        backupNotice: { tone: projected.tone, label: projected.label, detail: projected.detail },
      };
    }
    case 'failRestoreBackup':
      return {
        ...state,
        restoringBackup: false,
        backupNotice: {
          tone: 'err',
          label: '从完整备份恢复未完成',
          detail: String(action.error),
        },
      };
    case 'chooseSnapshot':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        chosenSnapshot: action.name,
        snapshotNotice: undefined,
        backupInspection: undefined,
        confirmingFreshStore: false,
      };
    case 'cancelSnapshotConfirm':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        chosenSnapshot: undefined,
      };
    case 'beginRestoreSnapshot':
      if (!state.chosenSnapshot || isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        restoringSnapshot: true,
        snapshotNotice: undefined,
      };
    case 'finishRestoreSnapshot':
      return {
        ...state,
        restoringSnapshot: false,
        chosenSnapshot: undefined,
        recovered: true,
        snapshotNotice: describeSnapshotRestored(action.restored),
      };
    case 'failRestoreSnapshot':
      return {
        ...state,
        restoringSnapshot: false,
        chosenSnapshot: undefined,
        snapshotNotice: {
          tone: 'err',
          label: '快照恢复未完成',
          detail: String(action.error),
        },
      };
    case 'openFreshStoreConfirm':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        confirmingFreshStore: true,
        freshStoreNotice: undefined,
        backupInspection: undefined,
        chosenSnapshot: undefined,
      };
    case 'cancelFreshStoreConfirm':
      if (isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        confirmingFreshStore: false,
      };
    case 'beginFreshStore':
      if (!state.confirmingFreshStore || isStartupRecoveryBusy(state)) return state;
      return {
        ...state,
        creatingFreshStore: true,
        freshStoreNotice: undefined,
      };
    case 'finishFreshStore':
      return {
        ...state,
        creatingFreshStore: false,
        confirmingFreshStore: false,
        recovered: true,
        freshStoreNotice: describeFreshStoreCreated(action.created),
      };
    case 'failFreshStore':
      return {
        ...state,
        creatingFreshStore: false,
        freshStoreNotice: {
          tone: 'err',
          label: '新建空库未完成',
          detail: String(action.error),
        },
      };
  }
}
