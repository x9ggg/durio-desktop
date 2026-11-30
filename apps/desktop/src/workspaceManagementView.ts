// 单项目多 Workspace 管理（添加、重复归属切换披露、重新定位确认）的纯视图文案与状态模型（票 145、规格 141 §2.1／Q3）。
// 所有事实结论均来自宿主返回结果，视图层不自造状态，也不向用户暴露内部 UUID。
import type {
  AddWorkspace,
  AddWorkspaceRefusal,
  GitTreeStatus,
  Project,
  ProjectView,
  ProjectWorkspaceView,
  RelocateConfirmation,
  RelocateWorkspace,
  RelocateWorkspacePreview,
  RelocateWorkspaceRefusal,
  RemoveWorkspace,
  WatchState,
  WorkspaceRelocationState,
} from '@durio/protocol';
import { gitHeader } from './gitTreeView.ts';
import type { FormattedBlocker, RemoveWorkspaceConfirmDialog } from './projectErasureView.ts';
import { confirmWorkspaceRemoval, describeRemoveWorkspaceOutcome } from './projectErasureView.ts';
import {
  describeWatchStatus,
  type ProjectWatchStatus,
  watchStatusFromState,
  type WatchStatusBadge,
} from './projectIdentificationView.ts';
import type { Tone } from './runView.ts';
import { describeDirectory, notOpenedReasonText, problemText, type Notice } from './workspaceView.ts';

/** 目录已归属其他项目时的披露卡片：区分活动项目（直接切换）与已归档项目（先恢复再切换）。 */
export type DuplicateProjectDisclosure = {
  workspacePath: string;
  ownerProjectId: string;
  ownerProjectName: string;
  ownerArchived: boolean;
  title: string;
  description: string;
  actionLabel: string;
  actionKind: 'switchProject' | 'unarchiveAndSwitch';
};

/** 重新定位前的目录对象身份比对结论（Q3 裁定）。 */
export type RelocateIdentityStatus = 'sameObject' | 'differentObject' | 'originalIdentityUnknown';

/** 重新定位确认框的完整文案与确认指纹模型。 */
export type RelocateConfirmDialog = {
  workspaceId: string;
  workspaceName: string;
  oldPath: string;
  newPath: string;
  problemSummary: string;
  identityStatus: RelocateIdentityStatus;
  identityBadge: string;
  continuityNote: string;
  restoreSemanticsNote: string;
  historicalBatchCount: number;
  confirmation: RelocateConfirmation;
  confirmLabel: string;
  cancelLabel: string;
  confirming: boolean;
};

/** 单个项目工作目录行的展示模型（不含内部 UUID）。 */
export type ProjectWorkspaceRowView = {
  id: string;
  name: string;
  rootPath: string;
  active: boolean;
  instructionsDisabled: boolean;
  status: { tone: Tone; label: string; detail: string };
  canRelocate: boolean;
  relocationBadge?: { tone: Tone; label: string; detail: string };
};

export type WorkspaceManagementBusy =
  | 'idle'
  | 'adding'
  | 'selectingWorkspace'
  | 'previewingRelocate'
  | 'confirmingRelocate'
  | 'removing'
  | 'togglingInstructions';

export type WorkspaceManagementState = {
  workspaces: ProjectWorkspaceView[];
  busy: WorkspaceManagementBusy;
  /** 正在设为当前工作目录的 Workspace ID。 */
  selectingWorkspaceId?: string;
  /** 正在切换说明文件开关的 Workspace ID（避免按钮全部锁死）。 */
  togglingWorkspaceId?: string;
  notice?: Notice;
  duplicateOwner?: DuplicateProjectDisclosure;
  relocateDialog?: RelocateConfirmDialog;
  removeDialog?: RemoveWorkspaceConfirmDialog;
  removeBlockers?: { workspaceName: string; blockers: FormattedBlocker[] };
  removeWarnings?: string[];
};

export type WorkspaceManagementAction =
  | { type: 'setWorkspaces'; workspaces: ProjectWorkspaceView[] }
  | { type: 'beginAdd' }
  | { type: 'finishAdd'; outcome: AddWorkspace }
  | { type: 'failAdd'; error: unknown }
  | { type: 'beginSelectWorkspace'; workspaceId: string }
  | { type: 'finishSelectWorkspace'; workspaceId: string; workspaceName: string }
  | { type: 'failSelectWorkspace'; error: unknown }
  | { type: 'dismissDuplicateOwner' }
  | { type: 'beginRelocatePreview' }
  | { type: 'finishRelocatePreview'; outcome: RelocateWorkspace }
  | { type: 'cancelRelocateDialog' }
  | { type: 'beginRelocateConfirm' }
  | { type: 'finishRelocateConfirm'; outcome: RelocateWorkspace }
  | { type: 'failRelocate'; error: unknown }
  | { type: 'openRemoveConfirm'; workspace: ProjectWorkspaceView }
  | { type: 'cancelRemoveDialog' }
  | { type: 'beginRemove' }
  | { type: 'finishRemove'; outcome: RemoveWorkspace }
  | { type: 'failRemove'; error: unknown }
  | { type: 'dismissRemoveBlockers' }
  | { type: 'beginToggleInstructions'; workspaceId: string }
  | { type: 'finishToggleInstructions'; updated: ProjectWorkspaceView }
  | { type: 'failToggleInstructions'; error: unknown };

const RELOCATE_CONTINUITY_NOTE = '确认后延续原 Workspace 身份、会话历史与权限规则。';

/** 工作目录说明文件加载开关在项目页切换后通知工作台（如已挂载但隐藏的 RunsPanel）重新同步。 */
export const WORKSPACE_INSTRUCTIONS_CHANGED = 'durio:workspace-instructions-changed';

/** 从绝对路径提取可读的目录名（末级段），永不回退到内部 UUID。 */
export function workspaceDisplayName(rootPath: string): string {
  const trimmed = rootPath.replace(/\/+$/, '');
  if (!trimmed) return rootPath || '未命名工作目录';
  const lastSlash = trimmed.lastIndexOf('/');
  const segment = lastSlash >= 0 ? trimmed.slice(lastSlash + 1) : trimmed;
  return segment || rootPath;
}

/** 构造目录已归属其他项目时的披露与切换动作（活动项目直接切换；已归档项目先恢复并切换）。 */
export function duplicateProjectDisclosure(
  workspacePath: string,
  ownerProject: Project,
  ownerArchived: boolean,
): DuplicateProjectDisclosure {
  if (ownerArchived) {
    return {
      workspacePath,
      ownerProjectId: ownerProject.id,
      ownerProjectName: ownerProject.name,
      ownerArchived: true,
      title: `该目录已归属已归档项目「${ownerProject.name}」`,
      description: `工作目录 ${workspacePath} 仍登记在已归档项目「${ownerProject.name}」中。为避免同一物理目录产生重复归属，无法重复添加到当前项目；你可以恢复并切换到该项目。`,
      actionLabel: '恢复并切换到该项目',
      actionKind: 'unarchiveAndSwitch',
    };
  }
  return {
    workspacePath,
    ownerProjectId: ownerProject.id,
    ownerProjectName: ownerProject.name,
    ownerArchived: false,
    title: `该目录已属于项目「${ownerProject.name}」`,
    description: `工作目录 ${workspacePath} 已登记在活动项目「${ownerProject.name}」中，不能重复添加到当前项目。`,
    actionLabel: '切换到该项目',
    actionKind: 'switchProject',
  };
}

/** 将 `ProjectWorkspaceView` 投影为展示行；只有目录处于 `unavailable` 时才允许重新定位。 */
export function describeProjectWorkspace(item: ProjectWorkspaceView): ProjectWorkspaceRowView {
  const status = describeDirectory(item.directory);
  const relocationBadge = item.relocation ? describeRelocationState(item.relocation) : undefined;
  return {
    id: item.workspace.id,
    name: workspaceDisplayName(item.workspace.rootPath),
    rootPath: item.workspace.rootPath,
    active: item.active,
    instructionsDisabled: item.instructionsDisabled,
    status,
    canRelocate: item.directory.state === 'unavailable',
    ...(relocationBadge ? { relocationBadge } : {}),
  };
}

/** 描述已重新定位 Workspace 的 Q3 目录对象连续性状态徽标。 */
export function describeRelocationState(relocation: WorkspaceRelocationState): {
  tone: Tone;
  label: string;
  detail: string;
} {
  if (relocation.batchRestoreContinuity === 'preserved') {
    return {
      tone: 'ok',
      label: '已重新定位（同一目录对象）',
      detail: '目录对象身份与原登记一致，重新定位前的历史改动批次保持可核对恢复。',
    };
  }
  const detail =
    relocation.readOnlyBatchCount > 0
      ? `重新定位到不同目录对象后，此前的 ${relocation.readOnlyBatchCount} 个历史改动批次仅保留只读审阅、禁止自动写回恢复；之后的批次可正常恢复。`
      : '重新定位到不同目录对象后，此前的历史改动批次仅保留只读审阅、禁止自动写回恢复；之后的批次可正常恢复。';
  return {
    tone: 'active',
    label: '已重新定位（目录对象已变更）',
    detail,
  };
}

/** 将重新定位预演投影为确认框文案，明确区分同对象移动与不同对象拷贝的 Q3 恢复语义。 */
export function describeRelocatePreview(preview: RelocateWorkspacePreview): RelocateConfirmDialog {
  const identityStatus: RelocateIdentityStatus = preview.sameDirectoryObject
    ? 'sameObject'
    : preview.originalIdentityKnown
      ? 'differentObject'
      : 'originalIdentityUnknown';

  const countText =
    preview.historicalBatchCount > 0 ? `${preview.historicalBatchCount} 个历史改动批次` : '定位前的历史改动批次';

  let identityBadge: string;
  let restoreSemanticsNote: string;
  switch (identityStatus) {
    case 'sameObject':
      identityBadge = '同一目录对象';
      restoreSemanticsNote = `新目录的卷与对象编号与原登记完全一致（同一目录被移动）。${countText}将保持可核对与可恢复能力，并按新路径核对磁盘状态。`;
      break;
    case 'differentObject':
      identityBadge = '不同目录对象（拷贝或新建目录）';
      restoreSemanticsNote = `新目录的卷或对象编号与原登记不同（例如拷贝后的目录或新建目录）。为避免把旧版本误写回不相关的目录，${countText}将仅保留只读审阅、禁止自动写回恢复；重新定位后新产生的批次可正常恢复。`;
      break;
    case 'originalIdentityUnknown':
      identityBadge = '原记录缺少目录身份';
      restoreSemanticsNote = `原登记来自较早版本且未保存目录对象身份，无法证实新目录为同一对象。${countText}将仅保留只读审阅、禁止自动写回恢复；重新定位后新产生的批次可正常恢复。`;
      break;
  }

  return {
    workspaceId: preview.workspace.id,
    workspaceName: workspaceDisplayName(preview.oldPath),
    oldPath: preview.oldPath,
    newPath: preview.newPath,
    problemSummary: problemText(preview.problem),
    identityStatus,
    identityBadge,
    continuityNote: RELOCATE_CONTINUITY_NOTE,
    restoreSemanticsNote,
    historicalBatchCount: preview.historicalBatchCount,
    confirmation: preview.confirmation,
    confirmLabel: '确认重新定位',
    cancelLabel: '取消',
    confirming: false,
  };
}

export type AddWorkspaceProjection = {
  notice?: Notice;
  duplicateOwner?: DuplicateProjectDisclosure;
  focusedWorkspaceId?: string;
  updatedProject?: ProjectView;
};

/** 解释 `add_workspace` 宿主结果。 */
export function describeAddWorkspaceOutcome(outcome: AddWorkspace): AddWorkspaceProjection {
  switch (outcome.outcome) {
    case 'cancelled':
      return {};
    case 'added':
      return {
        notice: { tone: 'ok', text: outcome.notice },
        updatedProject: outcome.project,
        ...(outcome.becameActive ? { focusedWorkspaceId: outcome.view.workspace.id } : {}),
      };
    case 'alreadyInProject':
      return {
        notice: { tone: 'active', text: outcome.notice },
        focusedWorkspaceId: outcome.view.workspace.id,
        updatedProject: outcome.project,
      };
    case 'belongsToOtherProject':
      return {
        notice: { tone: 'err', text: outcome.notice },
        duplicateOwner: duplicateProjectDisclosure(
          outcome.workspace.rootPath,
          outcome.ownerProject,
          outcome.ownerArchived,
        ),
      };
    case 'notAdded':
      return {
        notice: {
          tone: 'err',
          text: formatRefusal('没有添加工作目录', outcome.selected, outcome.resolved, addRefusalText(outcome.reason)),
        },
      };
  }
}

export type RelocateWorkspaceProjection = {
  notice?: Notice;
  dialog?: RelocateConfirmDialog;
  duplicateOwner?: DuplicateProjectDisclosure;
  relocatedWorkspaceId?: string;
};

/** 解释 `relocate_workspace`（预演与确认两步）的宿主结果。 */
export function describeRelocateOutcome(outcome: RelocateWorkspace): RelocateWorkspaceProjection {
  switch (outcome.outcome) {
    case 'cancelled':
      return {};
    case 'needsConfirmation':
      return {
        dialog: describeRelocatePreview(outcome.preview),
      };
    case 'relocated':
      return {
        notice: { tone: 'ok', text: outcome.notice },
        relocatedWorkspaceId: outcome.view.workspace.id,
      };
    case 'notRelocated': {
      const { reason } = outcome;
      const duplicateOwner =
        reason.kind === 'alreadyRegistered'
          ? duplicateProjectDisclosure(reason.workspace.rootPath, reason.ownerProject, reason.ownerArchived)
          : undefined;
      return {
        notice: {
          tone: 'err',
          text: formatRefusal('没有重新定位工作目录', outcome.selected, outcome.resolved, relocateRefusalText(reason)),
        },
        ...(duplicateOwner ? { duplicateOwner } : {}),
      };
    }
  }
}

export function initialWorkspaceManagementState(workspaces: ProjectWorkspaceView[] = []): WorkspaceManagementState {
  return { workspaces, busy: 'idle' };
}

/** 工作目录管理（添加／重复项目披露／重新定位预演与确认）的纯状态迁移函数。 */
export function reduceWorkspaceManagement(
  state: WorkspaceManagementState,
  action: WorkspaceManagementAction,
): WorkspaceManagementState {
  switch (action.type) {
    case 'setWorkspaces':
      return { ...state, workspaces: action.workspaces };
    case 'beginAdd':
      return { ...state, busy: 'adding', notice: undefined, duplicateOwner: undefined };
    case 'finishAdd': {
      const projected = describeAddWorkspaceOutcome(action.outcome);
      return {
        ...state,
        busy: 'idle',
        notice: projected.notice,
        duplicateOwner: projected.duplicateOwner,
      };
    }
    case 'failAdd':
      return {
        ...state,
        busy: 'idle',
        notice: { tone: 'err', text: `无法添加工作目录：${String(action.error)}` },
      };
    case 'beginSelectWorkspace':
      return {
        ...state,
        busy: 'selectingWorkspace',
        selectingWorkspaceId: action.workspaceId,
        notice: undefined,
      };
    case 'finishSelectWorkspace':
      return {
        ...state,
        busy: 'idle',
        selectingWorkspaceId: undefined,
        workspaces: state.workspaces.map((item) => ({
          ...item,
          active: item.workspace.id === action.workspaceId,
        })),
        notice: { tone: 'ok', text: `已将工作目录「${action.workspaceName}」设为当前选定目录。` },
      };
    case 'failSelectWorkspace':
      return {
        ...state,
        busy: 'idle',
        selectingWorkspaceId: undefined,
        notice: { tone: 'err', text: `无法切换当前工作目录：${String(action.error)}` },
      };
    case 'dismissDuplicateOwner':
      return { ...state, duplicateOwner: undefined };
    case 'beginRelocatePreview':
      return {
        ...state,
        busy: 'previewingRelocate',
        notice: undefined,
        duplicateOwner: undefined,
        relocateDialog: undefined,
      };
    case 'finishRelocatePreview': {
      const projected = describeRelocateOutcome(action.outcome);
      return {
        ...state,
        busy: 'idle',
        notice: projected.notice,
        duplicateOwner: projected.duplicateOwner,
        relocateDialog: projected.dialog,
      };
    }
    case 'cancelRelocateDialog':
      return { ...state, busy: 'idle', relocateDialog: undefined };
    case 'beginRelocateConfirm':
      return {
        ...state,
        busy: 'confirmingRelocate',
        notice: undefined,
        relocateDialog: state.relocateDialog ? { ...state.relocateDialog, confirming: true } : undefined,
      };
    case 'finishRelocateConfirm': {
      const projected = describeRelocateOutcome(action.outcome);
      return {
        ...state,
        busy: 'idle',
        notice: projected.notice,
        duplicateOwner: projected.duplicateOwner,
        relocateDialog: projected.dialog,
      };
    }
    case 'failRelocate':
      return {
        ...state,
        busy: 'idle',
        relocateDialog: state.relocateDialog ? { ...state.relocateDialog, confirming: false } : undefined,
        notice: { tone: 'err', text: `无法重新定位工作目录：${String(action.error)}` },
      };
    case 'openRemoveConfirm':
      return {
        ...state,
        notice: undefined,
        removeBlockers: undefined,
        removeWarnings: undefined,
        removeDialog: confirmWorkspaceRemoval(action.workspace),
      };
    case 'cancelRemoveDialog':
      return { ...state, busy: 'idle', removeDialog: undefined };
    case 'beginRemove':
      return {
        ...state,
        busy: 'removing',
        notice: undefined,
        removeBlockers: undefined,
        removeWarnings: undefined,
        removeDialog: state.removeDialog ? { ...state.removeDialog, removing: true } : undefined,
      };
    case 'finishRemove': {
      const projected = describeRemoveWorkspaceOutcome(action.outcome);
      const workspaceName = state.removeDialog?.workspaceName ?? '工作目录';
      if (projected.ok) {
        return {
          ...state,
          busy: 'idle',
          removeDialog: undefined,
          removeBlockers: undefined,
          removeWarnings: projected.warnings,
          notice: { tone: projected.tone, text: projected.text },
        };
      }
      return {
        ...state,
        busy: 'idle',
        removeDialog: undefined,
        removeWarnings: undefined,
        notice: { tone: projected.tone, text: projected.text },
        ...(projected.blockers && projected.blockers.length > 0
          ? { removeBlockers: { workspaceName, blockers: projected.blockers } }
          : {}),
      };
    }
    case 'failRemove':
      return {
        ...state,
        busy: 'idle',
        removeDialog: state.removeDialog ? { ...state.removeDialog, removing: false } : undefined,
        notice: { tone: 'err', text: `无法移除工作目录：${String(action.error)}` },
      };
    case 'dismissRemoveBlockers':
      return { ...state, removeBlockers: undefined };
    case 'beginToggleInstructions':
      return {
        ...state,
        busy: 'togglingInstructions',
        togglingWorkspaceId: action.workspaceId,
        notice: undefined,
      };
    case 'finishToggleInstructions': {
      const enabled = !action.updated.instructionsDisabled;
      const name = workspaceDisplayName(action.updated.workspace.rootPath);
      return {
        ...state,
        busy: 'idle',
        togglingWorkspaceId: undefined,
        workspaces: state.workspaces.map((item) =>
          item.workspace.id === action.updated.workspace.id ? action.updated : item,
        ),
        notice: {
          tone: 'ok',
          text: enabled
            ? `已为工作目录「${name}」开启说明文件（AGENTS.md / CLAUDE.md）加载（对新 Run 生效）。`
            : `已为工作目录「${name}」关闭说明文件（AGENTS.md / CLAUDE.md）加载（对新 Run 生效）。`,
        },
      };
    }
    case 'failToggleInstructions':
      return {
        ...state,
        busy: 'idle',
        togglingWorkspaceId: undefined,
        notice: { tone: 'err', text: `无法更新说明文件加载开关：${String(action.error)}` },
      };
  }
}

/** 单个 Workspace 说明文件加载开关的展示文案（票 148／149）。 */
export function describeInstructionsToggle(instructionsDisabled: boolean): {
  enabled: boolean;
  label: string;
  detail: string;
} {
  const enabled = !instructionsDisabled;
  return {
    enabled,
    label: '加载说明文件（AGENTS.md / CLAUDE.md）',
    detail: enabled
      ? '已开启：以本目录为目标的新 Run 将按规则加载根目录说明文件。'
      : '已关闭：以本目录为目标的新 Run 不加载说明文件，已在途 Run 不受影响。',
  };
}

/** 单个 Workspace 的 Git 分支摘要（复用 `gitTreeView.gitHeader` 唯一格式）。 */
export function describeWorkspaceGitSummary(
  available: boolean,
  status: GitTreeStatus | undefined,
  error?: string,
): string {
  if (!available) return '目录不可用，未读取 Git 状态';
  if (error) return `Git 读取失败：${error}`;
  return gitHeader(status).text;
}

/** 单个 Workspace 的文件监听状态徽标（复用 `projectIdentificationView.describeWatchStatus`）。 */
export function describeWorkspaceWatchState(
  available: boolean,
  watchState: ProjectWatchStatus | WatchState | undefined,
  overrideStatus?: ProjectWatchStatus,
): WatchStatusBadge {
  if (!available) {
    return {
      tone: 'muted',
      label: '未监听',
      detail: '目录不可用，未建立文件监听。',
    };
  }
  const baseStatus =
    watchState === undefined
      ? watchStatusFromState(undefined)
      : 'kind' in watchState
        ? watchState
        : watchStatusFromState(watchState);
  const status = overrideStatus ?? baseStatus;
  return describeWatchStatus(status);
}

function addRefusalText(reason: AddWorkspaceRefusal): string {
  switch (reason.kind) {
    case 'notOpened':
      return notOpenedReasonText(reason.reason);
    case 'projectNotFound':
      return '目标项目不存在，请刷新项目列表后重试。';
    case 'projectArchived':
      return `项目「${reason.project.name}」已归档，请先恢复项目后再添加工作目录。`;
  }
}

function relocateRefusalText(reason: RelocateWorkspaceRefusal): string {
  switch (reason.kind) {
    case 'notOpened':
      return notOpenedReasonText(reason.reason);
    case 'workspaceNotFound':
      return '找不到要重新定位的工作目录记录。';
    case 'workspaceRemoved':
      return '该工作目录已从项目移除，不能重新定位。';
    case 'projectArchived':
      return `项目「${reason.project.name}」已归档，请先恢复项目后再重新定位工作目录。`;
    case 'workspaceStillAvailable':
      return `工作目录 ${reason.rootPath} 此刻仍可用；只有在目录不可用时才需要重新定位。`;
    case 'alreadyRegistered':
      return reason.ownerArchived
        ? `所选目录已归属已归档项目「${reason.ownerProject.name}」，不能重复登记或覆盖。`
        : `所选目录已登记在项目「${reason.ownerProject.name}」中，不能重复登记或覆盖。`;
    case 'targetChanged':
      return `预演与确认之间目录 ${reason.expectedPath} 发生了变化，请重新选择目录并确认。`;
  }
}

function formatRefusal(prefixLabel: string, selected: string | null, resolved: string | null, detail: string): string {
  const moved = resolved !== null && resolved !== selected;
  const where = [selected, moved && `实际位置 ${resolved}`].filter(Boolean);
  const prefix = where.length > 0 ? `${prefixLabel} ${where.join('，')}：` : `${prefixLabel}：`;
  return `${prefix}${detail}`;
}
