// Workspace 移除与项目彻底清除（票 149；规格 141 §2.5、Q4／Q6）的纯视图模型与状态机。
// 所有事实结论与数值均来自宿主命令（`storage_usage`、`remove_workspace`、`preview_project_erasure`、`erase_project`），
// 界面绝不暴露内部 UUID，应用内副本默认全部不勾选，并如实披露外部副本、Time Machine 与普通文件删除边界。
import type {
  CopyChoice,
  EraseProjectOutcome,
  ExecutionBlocker,
  ExecutionBlockerKind,
  InAppCopy,
  InAppCopyKind,
  ProjectErasurePreview,
  ProjectView,
  ProjectWorkspaceView,
  RemoveWorkspace,
  StorageUsage,
} from '@durio/protocol';
import type { Tone } from './runView.ts';
import { workspaceDisplayName } from './workspaceManagementView.ts';

export const HONEST_EXTERNAL_COPIES_NOTE =
  '已导出的外部副本与 Time Machine 备份不受 durio 控制，不会被删除，请自行管理。';

export const HONEST_NOT_SECURE_ERASE_NOTE = '本次操作为普通文件系统删除，不是密码学意义上的安全擦除。';

export const BLOCKER_KIND_LABEL: Record<ExecutionBlockerKind, string> = {
  run: '进行中的 Run',
  pausedRun: '已暂停的 Run',
  queuedRun: '排队中的 Run',
  terminal: '运行中的终端',
  backgroundJob: '运行中的后台作业',
  gitOperation: '在途 Git 面板操作',
  unsettledProcess: '未确认收束的进程',
  restoringBatch: '恢复中的改动批次',
};

const COPY_KIND_LABEL: Record<InAppCopyKind, string> = {
  snapshot: '迁移前快照',
  failedSnapshot: '保存失败的快照材料',
  replaced: '快照恢复保留的旧库',
};

/** 人类可读字节格式化（二进制单位 B / KiB / MiB / GiB）。 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'] as const;
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  if (unit === 0) return `${Math.round(value)} B`;
  return `${value >= 100 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
}

export type StorageRowView = {
  label: string;
  value: string;
  detail: string;
};

export type StorageUsageView = {
  projectName: string;
  dataArea: string;
  projectRows: StorageRowView[];
  globalRows: StorageRowView[];
  warnings: string[];
};

/** 将宿主 `storage_usage(project_id)` 结果投影为项目与全局两段展示行。 */
export function describeStorageUsage(usage: StorageUsage): StorageUsageView {
  const { project, global } = usage;
  const rc = project.rowCounts;
  const derivedTotal = project.providersBytes + project.indexBytes + project.copiesBytes;
  const derivedParts = [
    `providers.noindex/ ${formatBytes(project.providersBytes)}`,
    project.indexBytes > 0 ? `index.noindex/ ${formatBytes(project.indexBytes)}` : '',
    project.copiesBytes > 0 ? `copies/ ${formatBytes(project.copiesBytes)}` : '',
  ]
    .filter(Boolean)
    .join(' · ');

  const projectRows: StorageRowView[] = [
    {
      label: '核心库估算占用',
      value: formatBytes(project.coreDbEstimatedBytes),
      detail: `共 ${rc.totalRows} 条记录（${rc.workspaces} 个工作目录、${rc.runs} 条 Run、${rc.sessions} 个会话、${rc.tasks} 个任务、${rc.changeBatches} 个改动批次、${rc.codeCheckpoints} 个检查点、${rc.terminals} 个终端、${rc.gitOperations} 条 Git 操作、${rc.drafts} 份草稿）`,
    },
    {
      label: '项目独占附件与内容（Blob）',
      value: formatBytes(project.exclusiveBlobBytes),
      detail: `${project.exclusiveBlobCount} 份独占对象，彻底清除本项目后自动释放`,
    },
    {
      label: '与其他项目共享的附件与内容（Blob）',
      value: formatBytes(project.sharedBlobBytes),
      detail: `${project.sharedBlobCount} 份共享对象，彻底清除本项目时自动保留`,
    },
    {
      label: '应用内派生目录',
      value: formatBytes(derivedTotal),
      detail: derivedParts,
    },
  ];

  const globalRows: StorageRowView[] = [
    {
      label: '核心库（core.db）',
      value: formatBytes(global.coreDbBytes),
      detail: '含 WAL 与共享内存文件',
    },
    {
      label: '内容寻址 Blob 库（blobs/）',
      value: formatBytes(global.blobsBytes),
      detail: '所有项目共享去重的内容存储',
    },
    {
      label: 'Provider 私有状态（providers.noindex/）',
      value: formatBytes(global.providersBytes),
      detail: '按 Workspace 隔离，已排除 Time Machine 与 Spotlight',
    },
    {
      label: '迁移前快照（backups/）',
      value: formatBytes(global.backupsBytes),
      detail: `共 ${global.backupsCount} 份文件`,
    },
    {
      label: '快照恢复保留的旧库（replaced/）',
      value: formatBytes(global.replacedBytes),
      detail: `共 ${global.replacedCount} 项`,
    },
    {
      label: '应用数据区总计',
      value: formatBytes(global.totalBytes),
      detail: global.dataArea,
    },
  ];

  return {
    projectName: project.projectName,
    dataArea: global.dataArea,
    projectRows,
    globalRows,
    warnings: usage.warnings,
  };
}

export type FormattedBlocker = {
  key: string;
  kind: ExecutionBlockerKind;
  kindLabel: string;
  label: string;
  workspaceName: string;
  workspaceRoot: string;
  detail: string;
  summaryLine: string;
};

/** 格式化单条 Q6 活跃执行阻塞项（不暴露内部 UUID）。 */
export function describeExecutionBlocker(blocker: ExecutionBlocker): FormattedBlocker {
  const kindLabel = BLOCKER_KIND_LABEL[blocker.kind];
  const workspaceName = workspaceDisplayName(blocker.workspaceRoot);
  return {
    key: `${blocker.kind}:${blocker.id}`,
    kind: blocker.kind,
    kindLabel,
    label: blocker.label,
    workspaceName,
    workspaceRoot: blocker.workspaceRoot,
    detail: blocker.detail,
    summaryLine: `[${kindLabel}] ${blocker.label}（${workspaceName}）：${blocker.detail}`,
  };
}

export function formatBlockerList(blockers: ExecutionBlocker[]): FormattedBlocker[] {
  return blockers.map(describeExecutionBlocker);
}

// —— Workspace 移除确认与结果投影 ——

export type RemoveWorkspaceConfirmDialog = {
  workspaceId: string;
  workspaceName: string;
  rootPath: string;
  title: string;
  deleteScope: string[];
  preserveScope: string[];
  confirmLabel: string;
  cancelLabel: string;
  removing: boolean;
};

export function confirmWorkspaceRemoval(item: ProjectWorkspaceView): RemoveWorkspaceConfirmDialog {
  const workspaceName = workspaceDisplayName(item.workspace.rootPath);
  return {
    workspaceId: item.workspace.id,
    workspaceName,
    rootPath: item.workspace.rootPath,
    title: `从项目移除工作目录「${workspaceName}」？`,
    deleteScope: [
      '将删除该工作目录尚未保存的编辑器草稿，以及已保存标签布局中属于该目录的标签',
      '将删除该工作目录在应用内的派生目录（providers.noindex/、index.noindex/、copies/）并卸载文件监听',
    ],
    preserveScope: [
      '完整保留该工作目录的全部历史 Run、Session、Task、改动批次、代码检查点与验证记录（读回时标为「Workspace 已移除」）',
      '绝不触碰磁盘上的工作目录与文件，后续可随时重新添加同一目录',
    ],
    confirmLabel: '确认移除工作目录',
    cancelLabel: '取消',
    removing: false,
  };
}

export type RemoveWorkspaceProjection = {
  ok: boolean;
  tone: Tone;
  text: string;
  warnings?: string[];
  blockers?: FormattedBlocker[];
  updatedProject?: ProjectView;
};

export function describeRemoveWorkspaceOutcome(outcome: RemoveWorkspace): RemoveWorkspaceProjection {
  if (outcome.outcome === 'removed') {
    return {
      ok: true,
      tone: 'ok',
      text: outcome.notice,
      ...(outcome.cleanupWarnings.length > 0 ? { warnings: outcome.cleanupWarnings } : {}),
      updatedProject: outcome.project,
    };
  }
  switch (outcome.reason.kind) {
    case 'activeExecutions':
      return {
        ok: false,
        tone: 'err',
        text: `存在 ${outcome.reason.blockers.length} 项活跃执行资源，已拒绝移除该工作目录；请先结束以下执行或完成进程恢复：`,
        blockers: formatBlockerList(outcome.reason.blockers),
      };
    case 'workspaceNotFound':
      return {
        ok: false,
        tone: 'err',
        text: '找不到要移除的工作目录记录，请刷新项目页后重试。',
      };
    case 'alreadyRemoved':
      return {
        ok: false,
        tone: 'active',
        text: '该工作目录此前已从项目移除。',
      };
  }
}

// —— 项目彻底清除确认框与状态机 ——

export type InAppCopyCheckboxItem = {
  path: string;
  kind: InAppCopyKind;
  kindLabel: string;
  savedAtText: string;
  /** 应用内副本默认一律不勾选（票 149 AC4）。 */
  defaultChecked: false;
  label: string;
};

export type ProjectErasureConfirmDialog = {
  projectId: string;
  projectName: string;
  title: string;
  canConfirm: boolean;
  deleteScope: string[];
  preserveScope: string[];
  sharedBlobNotice: string;
  copiesNote: string | null;
  copies: InAppCopyCheckboxItem[];
  copiesUnverified: string | null;
  warnings: string[];
  honestDisclosures: string[];
  blockers: FormattedBlocker[];
  confirmLabel: string;
  cancelLabel: string;
};

/** 将 `preview_project_erasure` 投影为危险区确认框模型：明确删／不删范围、共享附件提示、副本默认不勾选与诚实披露。 */
export function confirmProjectErasure(preview: ProjectErasurePreview): ProjectErasureConfirmDialog {
  const blockers = formatBlockerList(preview.blockers);
  const rc = preview.rowCounts;
  const deleteScope: string[] = [
    `核心库中该项目及旗下全部 ${rc.workspaces} 个工作目录（活动 ${preview.activeWorkspaceCount} 个、已移除 ${preview.removedWorkspaceCount} 个）的全部记录：共 ${rc.totalRows} 条（${rc.runs} 条 Run、${rc.sessions} 个会话、${rc.tasks} 个任务、${rc.changeBatches} 个改动批次、${rc.codeCheckpoints} 个检查点、${rc.terminals} 个终端、${rc.gitOperations} 条 Git 操作与 ${rc.drafts} 份草稿，核心库估算 ${formatBytes(preview.coreDbEstimatedBytes)}）`,
    `该项目独占的附件与内容对象（Blob）：${preview.exclusiveBlobCount} 份，共 ${formatBytes(preview.exclusiveBlobBytes)}`,
    preview.derivedDirs.length > 0
      ? `全部子工作目录的应用内派生目录（providers.noindex/、index.noindex/、copies/）：${preview.derivedDirs.length} 项，共 ${formatBytes(preview.derivedBytes)}`
      : preview.warnings.length > 0
        ? '全部子工作目录的应用内派生目录（providers.noindex/、index.noindex/、copies/；部分目录无法读取，未能核实全部体积，详见下方告警）'
        : '全部子工作目录的应用内派生目录（providers.noindex/、index.noindex/、copies/，当前无残留）',
    '在撤销与清除账本写入一条 ProjectErasure 记录，确保从旧快照或后续备份恢复后本项目绝不复活',
  ];

  const preserveScope: string[] = [
    '磁盘上的项目文件夹与全部代码／文档（100% 保持原样，绝不触碰）',
    '全局设置、模型服务配置、参考价格簿与汇率、项目工具链登记',
    '工作台中的其他项目及其全部历史记录',
  ];

  const sharedBlobNotice =
    preview.sharedBlobCount > 0
      ? preview.sharedBlobPaths.length > 0
        ? `共享附件提示：该项目有 ${preview.sharedBlobCount} 份附件或内容对象（${formatBytes(preview.sharedBlobBytes)}，涉及 ${preview.sharedBlobPaths.join('、')}）仍被其他项目引用，清除本项目时将自动保留在本机，不会误删。`
        : `共享附件提示：该项目有 ${preview.sharedBlobCount} 份附件或内容对象（${formatBytes(preview.sharedBlobBytes)}）仍被其他项目引用，清除本项目时将自动保留在本机，不会误删。`
      : '共享附件提示：本项目当前没有与其他项目共享的附件；如存在共享内容寻址对象（Blob），清除时也会自动保留，不影响其他项目。';

  const copies: InAppCopyCheckboxItem[] = preview.copies.map((copy) => {
    const kindLabel = COPY_KIND_LABEL[copy.kind];
    const savedAtText = new Date(copy.savedAt).toISOString();
    return {
      path: copy.path,
      kind: copy.kind,
      kindLabel,
      savedAtText,
      defaultChecked: false,
      label: `一并删除整份${kindLabel}：${copy.path}（保存于 ${savedAtText}）`,
    };
  });

  const copiesNote =
    copies.length > 0
      ? '以下应用内副本（晚于本项目最早记录的迁移前快照、失败快照材料或被替换库）仍可能包含本项目记录；默认全部不勾选（保留），仅删除你逐份显式勾选的整份副本。即使保留，账本重放也会阻止本项目在恢复后复活。'
      : preview.copiesUnverified
        ? null
        : '当前没有晚于本项目最早记录的应用内快照或被替换库副本。';

  return {
    projectId: preview.project.id,
    projectName: preview.project.name,
    title:
      blockers.length > 0
        ? `无法彻底清除项目「${preview.project.name}」`
        : `彻底清除项目「${preview.project.name}」的应用内数据`,
    canConfirm: blockers.length === 0,
    deleteScope,
    preserveScope,
    sharedBlobNotice,
    copiesNote,
    copies,
    copiesUnverified: preview.copiesUnverified,
    warnings: preview.warnings,
    honestDisclosures: [HONEST_EXTERNAL_COPIES_NOTE, HONEST_NOT_SECURE_ERASE_NOTE],
    blockers,
    confirmLabel: '确认彻底清除项目应用内数据',
    cancelLabel: '取消',
  };
}

/** 根据确认框内展示的副本清单与用户逐份勾选结果构造交给宿主的 `CopyChoice`（未展示的不删除）。 */
export function projectCopyChoice(preview: { copies: InAppCopy[] }, ticked: string[]): CopyChoice {
  const shown = preview.copies.map((copy) => copy.path);
  return {
    shown,
    delete: shown.filter((path) => ticked.includes(path)),
  };
}

function formatCopyOutcome(copy: InAppCopy): string {
  switch (copy.outcome?.kind) {
    case 'deleted':
      return `已删除应用内副本 ${copy.path}`;
    case 'kept':
      return `保留 ${copy.path}（未勾选）`;
    case 'notConfirmed':
      return `保留 ${copy.path}（确认之后才出现，未经确认）`;
    case 'failed':
      return `未能删除 ${copy.path}（${copy.outcome.reason}）`;
    default:
      return `保留 ${copy.path}`;
  }
}

export type EraseProjectProjection = {
  ok: boolean;
  tone: Tone;
  text: string;
  details: string[];
  blockers?: FormattedBlocker[];
  currentProject?: ProjectView | null;
};

export function describeEraseProjectOutcome(outcome: EraseProjectOutcome): EraseProjectProjection {
  if (outcome.outcome === 'erased') {
    const details: string[] = [
      `已清除 ${outcome.deletedWorkspaces} 个工作目录的全部应用内记录，释放 ${outcome.releasedBlobCount} 份独占对象，保留 ${outcome.sharedBlobsKeptCount} 份共享对象。`,
      ...outcome.copies.map(formatCopyOutcome),
      ...(outcome.copiesUnverified ? [outcome.copiesUnverified] : []),
      ...outcome.cleanupWarnings,
    ];
    return {
      ok: true,
      tone: 'ok',
      text: outcome.notice,
      details,
      currentProject: outcome.currentProject,
    };
  }
  switch (outcome.reason.kind) {
    case 'activeExecutions':
      return {
        ok: false,
        tone: 'err',
        text: `项目下存在 ${outcome.reason.blockers.length} 项活跃执行资源，已拒绝彻底清除且未删除任何数据；请先结束以下执行或完成进程恢复：`,
        details: [],
        blockers: formatBlockerList(outcome.reason.blockers),
      };
    case 'projectNotFound':
      return {
        ok: false,
        tone: 'err',
        text: '找不到要彻底清除的项目，可能已被清除。',
        details: [],
      };
  }
}

export type ProjectErasureState = {
  projectId: string | undefined;
  usage: StorageUsage | undefined;
  loadingUsage: boolean;
  usageError: string | undefined;
  preview: ProjectErasurePreview | undefined;
  loadingPreview: boolean;
  previewError: string | undefined;
  /** 确认框中用户显式勾选待删除的应用内副本路径；每次打开预演一律初始化为空数组（默认不勾选）。 */
  tickedCopies: string[];
  erasing: boolean;
  refusalBlockers: FormattedBlocker[];
  notice: { tone: Tone; text: string; details?: string[] } | undefined;
};

export type ProjectErasureAction =
  | { type: 'attach'; projectId: string | undefined }
  | { type: 'beginUsage' }
  | { type: 'finishUsage'; usage: StorageUsage }
  | { type: 'failUsage'; error: unknown }
  | { type: 'beginPreview' }
  | { type: 'finishPreview'; preview: ProjectErasurePreview }
  | { type: 'failPreview'; error: unknown }
  | { type: 'cancelDialog' }
  | { type: 'toggleCopy'; path: string; checked: boolean }
  | { type: 'beginErase' }
  | { type: 'finishErase'; outcome: EraseProjectOutcome }
  | { type: 'failErase'; error: unknown };

export function initialProjectErasureState(projectId?: string): ProjectErasureState {
  return {
    projectId,
    usage: undefined,
    loadingUsage: false,
    usageError: undefined,
    preview: undefined,
    loadingPreview: false,
    previewError: undefined,
    tickedCopies: [],
    erasing: false,
    refusalBlockers: [],
    notice: undefined,
  };
}

/** 项目危险区（存储占用加载、彻底清除预演、副本勾选与提交）的纯状态迁移函数。 */
export function reduceProjectErasure(state: ProjectErasureState, action: ProjectErasureAction): ProjectErasureState {
  switch (action.type) {
    case 'attach':
      return initialProjectErasureState(action.projectId);
    case 'beginUsage':
      return { ...state, loadingUsage: true, usageError: undefined };
    case 'finishUsage':
      if (action.usage.project.projectId !== state.projectId) return state;
      return { ...state, loadingUsage: false, usage: action.usage, usageError: undefined };
    case 'failUsage':
      return { ...state, loadingUsage: false, usageError: `无法读取存储占用：${String(action.error)}` };
    case 'beginPreview':
      return {
        ...state,
        loadingPreview: true,
        previewError: undefined,
        preview: undefined,
        tickedCopies: [],
        refusalBlockers: [],
        notice: undefined,
      };
    case 'finishPreview':
      if (action.preview.project.id !== state.projectId) return state;
      return {
        ...state,
        loadingPreview: false,
        preview: action.preview,
        tickedCopies: [],
        refusalBlockers: [],
      };
    case 'failPreview':
      return {
        ...state,
        loadingPreview: false,
        previewError: `无法生成清除预演：${String(action.error)}`,
      };
    case 'cancelDialog':
      if (state.erasing) return state;
      return { ...state, preview: undefined, tickedCopies: [], refusalBlockers: [] };
    case 'toggleCopy': {
      const next = action.checked
        ? state.tickedCopies.includes(action.path)
          ? state.tickedCopies
          : [...state.tickedCopies, action.path]
        : state.tickedCopies.filter((path) => path !== action.path);
      return { ...state, tickedCopies: next };
    }
    case 'beginErase':
      return { ...state, erasing: true, refusalBlockers: [], notice: undefined };
    case 'finishErase': {
      const projected = describeEraseProjectOutcome(action.outcome);
      if (projected.ok) {
        return {
          ...state,
          erasing: false,
          preview: undefined,
          tickedCopies: [],
          refusalBlockers: [],
          notice: { tone: projected.tone, text: projected.text, details: projected.details },
        };
      }
      return {
        ...state,
        erasing: false,
        refusalBlockers: projected.blockers ?? [],
        notice: { tone: projected.tone, text: projected.text, details: projected.details },
      };
    }
    case 'failErase':
      return {
        ...state,
        erasing: false,
        notice: { tone: 'err', text: `彻底清除项目未完成：${String(action.error)}` },
      };
  }
}
