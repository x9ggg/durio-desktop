// 全局「数据管理」面板（票 151；规格 150 §1、D3）的纯视图模型与状态机。
// 备份结论、校验结果、Q6 阻塞清单与钥匙串凭证状态全部来自宿主命令，视图只负责投影与呈现。
import type {
  BackupBlobGap,
  BackupCredentialRef,
  CoreStoreCorruption,
  CredentialProblem,
  FullBackupCreated,
  FullBackupInspection,
  FullBackupRestoreOutcome,
  ModelServiceState,
  StoreCorruptionSource,
  StoreIntegrityReport,
} from '@durio/protocol';
import { formatBlockerList, formatBytes, type FormattedBlocker } from './projectErasureView.ts';
import type { Tone } from './runView.ts';

export type NoticeLine = { tone: Tone; label: string; detail: string };

export type CreatedBackupView = {
  tone: Tone;
  label: string;
  summary: string;
  facts: Array<[string, string]>;
  missingBlobs: BackupBlobGap[];
  missingWarning?: string;
  excluded: string[];
};

export type CredentialRefView = {
  credentialName: string;
  label: string;
  serviceStateLabel: string;
  tone: Tone;
  statusText: string;
  missing: boolean;
};

export type BackupInspectionView = {
  directory: string;
  valid: boolean;
  canConfirm: boolean;
  tone: Tone;
  title: string;
  summary: string;
  refusal?: string;
  facts: Array<[string, string]>;
  missingBlobs: BackupBlobGap[];
  credentials: CredentialRefView[];
  missingCredentials: CredentialRefView[];
  confirmLines: string[];
  excluded: string[];
};

export type RestoreOutcomeProjection = {
  ok: boolean;
  tone: Tone;
  label: string;
  detail: string;
  blockers: FormattedBlocker[];
  missingBlobs: BackupBlobGap[];
  missingWarning?: string;
};

export type IntegrityCheckView = {
  ok: boolean;
  tone: Tone;
  label: string;
  detail: string;
  checkedAtText: string;
  findings: string[];
};

export type StoreCorruptionBannerView = {
  title: string;
  sourceLabel: string;
  detectedAtText: string;
  summary: string;
  findings: string[];
};

const CORRUPTION_SOURCE_LABEL: Record<StoreCorruptionSource, string> = {
  manualCheck: '手动完整性核对',
  runtime: '运行中核心库操作',
};

const SERVICE_STATE_LABEL: Record<ModelServiceState, string> = {
  enabled: '启用',
  disabled: '已停用',
  revoked: '已撤权',
  deleted: '已删除',
};

/** 本地时间 `YYYY-MM-DD HH:mm:ss`。 */
export function formatBackupTime(ms: number): string {
  const at = new Date(ms);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}

/** 命名凭证在本机钥匙串的核查说明（绝不展示秘密明文）。 */
export function describeCredentialProblem(problem: CredentialProblem | null, name: string): string {
  if (problem === null) {
    return `本机登录钥匙串中存在命名凭证「${name}」（值不显示）`;
  }
  switch (problem.kind) {
    case 'missing':
      return `本机登录钥匙串缺少命名凭证「${name}」：恢复后请在「模型服务」面板重新填写并保存凭证`;
    case 'denied':
      return `读取登录钥匙串中的「${name}」被拒绝（OSStatus ${problem.code}）`;
    case 'unavailable':
      return `登录钥匙串不可用（OSStatus ${problem.code}），未能核对「${name}」`;
    case 'failed':
      return `读取登录钥匙串中的「${name}」失败（OSStatus ${problem.code}）`;
    case 'notText':
      return `登录钥匙串中的「${name}」不是文本，不能作为凭证`;
  }
}

export function describeCredentialRef(item: BackupCredentialRef): CredentialRefView {
  const missing = item.problem !== null;
  return {
    credentialName: item.credentialName,
    label: item.label,
    serviceStateLabel: SERVICE_STATE_LABEL[item.serviceState],
    tone: missing ? 'active' : 'ok',
    statusText: describeCredentialProblem(item.problem, item.credentialName),
    missing,
  };
}

/** 将 `create_full_backup` 宿主结果投影为结果卡片视图。 */
export function describeCreatedBackup(created: FullBackupCreated): CreatedBackupView {
  const hasGaps = created.missingBlobs.length > 0;
  return {
    tone: hasGaps ? 'active' : 'ok',
    label: hasGaps ? '完整备份已创建（含缺失或损坏对象）' : '完整备份已创建',
    summary: hasGaps
      ? `备份目录已写入 ${created.directory}；有 ${created.missingBlobs.length} 份核心库引用的对象在本机缺失或损坏，已如实记入清单且未写入坏字节。`
      : `备份目录已写入 ${created.directory}，核心库快照与全部 ${created.blobCount} 份引用对象均已通过 SHA-256 校验。`,
    facts: [
      ['备份路径', created.directory],
      ['创建时间', formatBackupTime(created.createdAt)],
      ['Schema 版本', `v${created.schemaVersion}`],
      ['核心库快照', `${formatBytes(created.coreDbBytes)}（SHA-256 ${created.coreDbSha256.slice(0, 16)}…）`],
      ['引用对象（Blob）', `${created.blobCount} 份，共 ${formatBytes(created.blobBytes)}`],
      ['备份总计', formatBytes(created.totalBytes)],
    ],
    missingBlobs: created.missingBlobs,
    ...(hasGaps
      ? {
          missingWarning: `以下 ${created.missingBlobs.length} 份对象在本机缺失或校验损坏，未被复制到备份中（绝不复制坏字节）：`,
        }
      : {}),
    excluded: created.excluded,
  };
}

/** 将 `inspect_full_backup` 宿主只读校验结果投影为恢复预览与确认框模型。 */
export function describeBackupInspection(
  inspection: FullBackupInspection,
  options?: { corruptSideline?: boolean },
): BackupInspectionView {
  const credentials = inspection.credentials.map(describeCredentialRef);
  const missingCredentials = credentials.filter((c) => c.missing);

  if (!inspection.valid) {
    const refusal = inspection.refusal ?? '备份校验未通过，无法从此目录恢复';
    const facts: Array<[string, string]> = [['所选目录', inspection.directory]];
    if (inspection.schemaVersion !== null) {
      facts.push(['备份 Schema', `v${inspection.schemaVersion}（当前构建支持到 v${inspection.supportedSchema}）`]);
    }
    if (inspection.createdAt !== null) {
      facts.push(['备份时间', formatBackupTime(inspection.createdAt)]);
    }
    return {
      directory: inspection.directory,
      valid: false,
      canConfirm: false,
      tone: 'err',
      title: '无法从此完整备份恢复',
      summary: refusal,
      refusal,
      facts,
      missingBlobs: inspection.missingBlobs,
      credentials,
      missingCredentials,
      confirmLines: [],
      excluded: inspection.excluded,
    };
  }

  const facts: Array<[string, string]> = [
    ['备份目录', inspection.directory],
    ['备份时间', inspection.createdAt !== null ? formatBackupTime(inspection.createdAt) : '未知'],
    ['应用版本', inspection.appVersion ?? '未知'],
    [
      'Schema 版本',
      inspection.schemaVersion !== null
        ? `v${inspection.schemaVersion}（当前构建支持到 v${inspection.supportedSchema}）`
        : `当前构建支持到 v${inspection.supportedSchema}`,
    ],
    [
      '包含记录',
      `${inspection.projectCount} 个项目 · ${inspection.workspaceCount} 个工作目录 · ${inspection.runCount} 条 Run`,
    ],
    [
      '数据体积',
      `核心库 ${formatBytes(inspection.coreDbBytes)} + ${inspection.blobCount} 份对象（${formatBytes(inspection.blobBytes)}）`,
    ],
  ];

  const replacedPattern = options?.corruptSideline ? 'replaced/core-<时间戳>-corrupt/' : 'replaced/core-<时间戳>/';
  const confirmLines: string[] = [
    `当前核心库（含 WAL／共享内存）与 providers.noindex/ 将原子移旁保留至应用数据区 ${replacedPattern} 目录，绝不删除。`,
    '恢复会补齐本机缺失或修复已损坏的引用对象（已有完好对象保持不动），并随后自动重启应用。',
    '重启后将自动执行必要的 Schema 迁移、按撤销与清除账本（ledger/）重放备份之后的全部清除与撤权（已清除内容、已清除项目、已撤批准／规则与已撤权或删除的模型服务均不会复活），并停用其余保存的审批规则。',
    '完整备份不包含登录钥匙串凭证；若下方提示本机缺少命名凭证，恢复后请在「模型服务」面板重新保存凭证。',
  ];
  if (inspection.missingBlobs.length > 0) {
    confirmLines.push(
      `注意：该备份创建时已有 ${inspection.missingBlobs.length} 份对象在本机缺失或损坏，这些对象不会随本次恢复补回。`,
    );
  }

  return {
    directory: inspection.directory,
    valid: true,
    canConfirm: true,
    tone: missingCredentials.length > 0 || inspection.missingBlobs.length > 0 ? 'active' : 'ok',
    title: '确认从完整备份恢复？',
    summary:
      missingCredentials.length > 0
        ? `备份完整性校验通过；检测到 ${missingCredentials.length} 项命名凭证在本机钥匙串不可用，请核对后确认恢复。`
        : '备份完整性与版本兼容校验已全部通过，确认后将移旁当前核心库并重启应用。',
    facts,
    missingBlobs: inspection.missingBlobs,
    credentials,
    missingCredentials,
    confirmLines,
    excluded: inspection.excluded,
  };
}

/** 将 `restore_from_full_backup` 宿主结果投影为状态提示与 Q6 阻塞清单。 */
export function describeRestoreOutcome(outcome: FullBackupRestoreOutcome): RestoreOutcomeProjection {
  if (outcome.outcome === 'restored') {
    const hasMissingCreds = outcome.credentials.some((c) => c.problem !== null);
    const hasMissingBlobs = outcome.missingBlobs.length > 0;
    const credNote = hasMissingCreds ? '；重启后请在「模型服务」面板核对缺失的钥匙串凭证' : '';
    const missingNote = hasMissingBlobs
      ? `；备份声明另有 ${outcome.missingBlobs.length} 份引用对象缺失或损坏，本次恢复未补回`
      : '';
    return {
      ok: true,
      tone: 'active',
      label: hasMissingBlobs ? '完整备份已部分恢复（含缺失或损坏对象）' : '完整备份恢复已完成',
      detail: `旧核心库与 Provider 私有目录已移旁保留在 ${outcome.replaced}（补齐／修复 ${outcome.restoredBlobs} 份对象，保留 ${outcome.keptBlobs} 份完好对象）${missingNote}${credNote}；正在重新启动应用…`,
      blockers: [],
      missingBlobs: outcome.missingBlobs,
      ...(hasMissingBlobs
        ? {
            missingWarning: `以下 ${outcome.missingBlobs.length} 份对象在备份创建时即缺失或校验损坏，恢复后保持缺失（未伪装完整）：`,
          }
        : {}),
    };
  }
  switch (outcome.reason.kind) {
    case 'activeExecutions':
      return {
        ok: false,
        tone: 'err',
        label: '存在活跃执行，已拒绝恢复',
        detail: `检测到 ${outcome.reason.blockers.length} 项活跃执行资源，已拒绝从完整备份恢复且当前核心库零改动；请先结束以下执行或完成进程恢复：`,
        blockers: formatBlockerList(outcome.reason.blockers),
        missingBlobs: [],
      };
    case 'invalidBackup':
      return {
        ok: false,
        tone: 'err',
        label: '备份校验未通过，已拒绝恢复',
        detail: outcome.reason.detail,
        blockers: [],
        missingBlobs: [],
      };
    case 'busy':
      return {
        ok: false,
        tone: 'active',
        label: '当前无法开始恢复',
        detail: outcome.reason.detail,
        blockers: [],
        missingBlobs: [],
      };
  }
}

/** 将 `check_store_integrity` 宿主结果投影为完整性核对视图（票 152）。 */
export function describeIntegrityReport(report: StoreIntegrityReport): IntegrityCheckView {
  const checkedAtText = formatBackupTime(report.checkedAt);
  if (report.ok) {
    return {
      ok: true,
      tone: 'ok',
      label: '核心库完整性核对通过',
      detail: `PRAGMA quick_check 返回 ok，未发现结构损坏（核对时间：${checkedAtText}）。`,
      checkedAtText,
      findings: [],
    };
  }
  return {
    ok: false,
    tone: 'err',
    label: '检测到核心库损坏，已立即停写',
    detail: `PRAGMA quick_check 发现 ${report.findings.length} 项异常（核对时间：${checkedAtText}）；宿主已停止新写入与后台维护作业并保留损坏退出标记，请点击顶部横幅「重启并进入恢复页面」。`,
    checkedAtText,
    findings: report.findings,
  };
}

/** 将运行中核心库损坏停写状态投影为顶部停写横幅视图（票 152、D2）。 */
export function describeStoreCorruption(corruption: CoreStoreCorruption): StoreCorruptionBannerView {
  const sourceLabel = CORRUPTION_SOURCE_LABEL[corruption.source];
  const detectedAtText = formatBackupTime(corruption.detectedAt);
  return {
    title: '核心库已检测到损坏并进入停写保护态',
    sourceLabel,
    detectedAtText,
    summary: `来源：${sourceLabel}（${detectedAtText}）。宿主已拒绝后续核心库写入与新 Run、中止后台维护作业，并写入损坏退出标记（corrupt:<pid>）；正常关闭不会抹除该标记。请重启进入启动恢复页面，从备份／快照恢复或新建空库（受损文件将移旁保留，绝不自动重建）。`,
    findings: corruption.findings,
  };
}

export type StoreCorruptionFeed = {
  subscribe: (onEvent: (corruption: CoreStoreCorruption) => void) => Promise<() => void>;
  snapshot: () => Promise<CoreStoreCorruption | null>;
};

/** 订阅 `EVENT_STORE_CORRUPTION` 并拉取初始状态：先订阅再查快照，防止窗口期内遗漏事件（票 152）。 */
export function followStoreCorruption(
  feed: StoreCorruptionFeed,
  onCorruption: (corruption: CoreStoreCorruption) => void,
): () => void {
  let active = true;
  let unlisten: (() => void) | undefined;
  let seen = false;

  const deliver = (corruption: CoreStoreCorruption | null) => {
    if (!active || !corruption || seen) return;
    seen = true;
    onCorruption(corruption);
  };

  const subscribed = feed.subscribe((corruption) => deliver(corruption));
  void subscribed.then(
    (stop) => {
      if (!active) stop();
      else unlisten = stop;
    },
    () => {},
  );
  void subscribed
    .then(
      () => feed.snapshot(),
      () => feed.snapshot(),
    )
    .then(
      (initial) => deliver(initial),
      () => {},
    );

  return () => {
    active = false;
    unlisten?.();
  };
}

// —— 全局数据管理面板纯状态机 ——

export type DataManagementState = {
  creatingBackup: boolean;
  createdBackup: FullBackupCreated | undefined;
  backupNotice: NoticeLine | undefined;
  inspectingBackup: boolean;
  inspection: FullBackupInspection | undefined;
  restoringBackup: boolean;
  restoreNotice: NoticeLine | undefined;
  restoreBlockers: FormattedBlocker[];
  restoreMissingBlobs: BackupBlobGap[];
  restoreMissingWarning: string | undefined;
  restored: boolean;
  checkingIntegrity: boolean;
  integrityReport: StoreIntegrityReport | undefined;
  integrityNotice: NoticeLine | undefined;
};

export type DataManagementAction =
  | { type: 'beginCreate' }
  | { type: 'cancelCreate' }
  | { type: 'finishCreate'; created: FullBackupCreated }
  | { type: 'failCreate'; error: unknown }
  | { type: 'beginInspect' }
  | { type: 'cancelInspect' }
  | { type: 'finishInspect'; inspection: FullBackupInspection }
  | { type: 'failInspect'; error: unknown }
  | { type: 'closeInspection' }
  | { type: 'beginRestore' }
  | { type: 'finishRestore'; outcome: FullBackupRestoreOutcome }
  | { type: 'failRestore'; error: unknown }
  | { type: 'beginCheckIntegrity' }
  | { type: 'finishCheckIntegrity'; report: StoreIntegrityReport }
  | { type: 'failCheckIntegrity'; error: unknown };

export function initialDataManagementState(): DataManagementState {
  return {
    creatingBackup: false,
    createdBackup: undefined,
    backupNotice: undefined,
    inspectingBackup: false,
    inspection: undefined,
    restoringBackup: false,
    restoreNotice: undefined,
    restoreBlockers: [],
    restoreMissingBlobs: [],
    restoreMissingWarning: undefined,
    restored: false,
    checkingIntegrity: false,
    integrityReport: undefined,
    integrityNotice: undefined,
  };
}

export function isDataManagementBusy(state: DataManagementState): boolean {
  return (
    state.creatingBackup || state.inspectingBackup || state.restoringBackup || state.checkingIntegrity || state.restored
  );
}

export function reduceDataManagement(state: DataManagementState, action: DataManagementAction): DataManagementState {
  switch (action.type) {
    case 'beginCreate':
      if (isDataManagementBusy(state)) return state;
      return {
        ...state,
        creatingBackup: true,
        backupNotice: undefined,
      };
    case 'cancelCreate':
      return {
        ...state,
        creatingBackup: false,
        backupNotice: {
          tone: 'active',
          label: '未创建备份',
          detail: '目录选择已取消，没有写入任何文件。',
        },
      };
    case 'finishCreate': {
      const view = describeCreatedBackup(action.created);
      return {
        ...state,
        creatingBackup: false,
        createdBackup: action.created,
        backupNotice: { tone: view.tone, label: view.label, detail: view.summary },
      };
    }
    case 'failCreate':
      return {
        ...state,
        creatingBackup: false,
        backupNotice: {
          tone: 'err',
          label: '创建完整备份失败',
          detail: String(action.error),
        },
      };
    case 'beginInspect':
      if (isDataManagementBusy(state)) return state;
      return {
        ...state,
        inspectingBackup: true,
        restoreNotice: undefined,
        restoreBlockers: [],
        restoreMissingBlobs: [],
        restoreMissingWarning: undefined,
      };
    case 'cancelInspect':
      return {
        ...state,
        inspectingBackup: false,
        restoreNotice: {
          tone: 'active',
          label: '未开始恢复',
          detail: '目录选择已取消，当前核心库未作任何改动。',
        },
      };
    case 'finishInspect':
      return {
        ...state,
        inspectingBackup: false,
        inspection: action.inspection,
        restoreNotice: undefined,
        restoreBlockers: [],
        restoreMissingBlobs: [],
        restoreMissingWarning: undefined,
      };
    case 'failInspect':
      return {
        ...state,
        inspectingBackup: false,
        restoreNotice: {
          tone: 'err',
          label: '检验完整备份失败',
          detail: String(action.error),
        },
      };
    case 'closeInspection':
      if (isDataManagementBusy(state)) return state;
      return {
        ...state,
        inspection: undefined,
        restoreBlockers: [],
      };
    case 'beginRestore':
      if (!state.inspection?.valid || isDataManagementBusy(state)) return state;
      return {
        ...state,
        restoringBackup: true,
        restoreNotice: undefined,
        restoreBlockers: [],
        restoreMissingBlobs: [],
        restoreMissingWarning: undefined,
      };
    case 'finishRestore': {
      const projected = describeRestoreOutcome(action.outcome);
      if (projected.ok) {
        return {
          ...state,
          restoringBackup: false,
          restored: true,
          inspection: undefined,
          restoreBlockers: [],
          restoreMissingBlobs: projected.missingBlobs,
          restoreMissingWarning: projected.missingWarning,
          restoreNotice: { tone: projected.tone, label: projected.label, detail: projected.detail },
        };
      }
      return {
        ...state,
        restoringBackup: false,
        restoreBlockers: projected.blockers,
        restoreMissingBlobs: [],
        restoreMissingWarning: undefined,
        restoreNotice: { tone: projected.tone, label: projected.label, detail: projected.detail },
      };
    }
    case 'failRestore':
      return {
        ...state,
        restoringBackup: false,
        restoreNotice: {
          tone: 'err',
          label: '从完整备份恢复未完成',
          detail: String(action.error),
        },
      };
    case 'beginCheckIntegrity':
      if (isDataManagementBusy(state)) return state;
      return {
        ...state,
        checkingIntegrity: true,
        integrityNotice: undefined,
      };
    case 'finishCheckIntegrity': {
      const view = describeIntegrityReport(action.report);
      return {
        ...state,
        checkingIntegrity: false,
        integrityReport: action.report,
        integrityNotice: { tone: view.tone, label: view.label, detail: view.detail },
      };
    }
    case 'failCheckIntegrity':
      return {
        ...state,
        checkingIntegrity: false,
        integrityNotice: {
          tone: 'err',
          label: '核心库完整性核对失败',
          detail: String(action.error),
        },
      };
  }
}
