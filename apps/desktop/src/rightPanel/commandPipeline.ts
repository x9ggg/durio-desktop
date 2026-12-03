// 23 条工作台命令全量路由与单次落焦管道（票 168；零修改 workbenchCommandView.ts，纯 TS 无 DOM 依赖）。
import type { LineEnding } from '@durio/protocol';
import type { EditorState } from '../editorView.ts';
import {
  canConsumeFocusRequest,
  type SettingsSectionId,
  type ShellFocusTarget,
  type ShellRoute,
  type ShellState,
} from '../shell/shellState.ts';
import type { WorkbenchCommandHandlers } from '../workbenchCommandView.ts';

export type ReviewFocusTarget = 'commitBox' | 'branchPicker' | 'gitPanel' | 'sessionBatch';
export type FilesFocusTarget = 'tree' | 'search' | 'replace';
export type ReviewFocusScope = '本会话批次改动' | '仓库未提交改动';

export type FocusableElementLike = {
  focus: () => void;
};

export type ActiveEditorSnapshot = {
  readonly key: string;
  readonly editable: boolean;
  readonly saving: boolean;
  readonly eol: LineEnding;
};

export type CommandShellAdapter = {
  readonly setRoute: (route: ShellRoute, hasCurrentProject?: boolean) => void;
  readonly setEditor: (open: boolean) => void;
  readonly requestFocus: (target: ShellFocusTarget) => void;
};

export type WorkbenchCommandDeps = {
  readonly currentProject: { readonly id: string; readonly archived: boolean } | null;
  readonly activeEditor: ActiveEditorSnapshot | null;
  readonly shell: CommandShellAdapter;
  readonly setQuickOpenQuery: (query: string) => void;
  readonly openFolder: () => void;
  readonly openCloneDialog: () => void;
  readonly requestAddWorkspace: (projectId: string) => void;
  readonly saveEditor: (key: string) => void;
  readonly closeEditorTab: (key: string) => void;
  readonly switchEditorEol: (key: string, next: LineEnding) => void;
  readonly refreshGit: () => void;
  readonly initGit: () => void;
};

export type ShellFocusDispatchTargets = {
  readonly onFilesFocus: (request: { target: FilesFocusTarget; seq: number }) => void;
  readonly onReviewFocus: (request: { target: ReviewFocusTarget; seq: number }) => void;
  readonly onArchivedFocus: (seq: number) => void;
  readonly onHistoryFocus: (seq: number) => void;
  readonly getSettingsElement: (section: SettingsSectionId) => FocusableElementLike | null | undefined;
};

const FILES_FOCUS_SUBTARGET: Partial<Record<ShellFocusTarget, FilesFocusTarget>> = {
  'files.tree': 'tree',
  'files.search': 'search',
  'files.replace': 'replace',
};

const REVIEW_FOCUS_SUBTARGET: Partial<Record<ShellFocusTarget, ReviewFocusTarget>> = {
  'review.gitPanel': 'gitPanel',
  'review.commitBox': 'commitBox',
  'review.branchPicker': 'branchPicker',
};

const SETTINGS_FOCUS_SECTION: Partial<Record<ShellFocusTarget, SettingsSectionId>> = {
  'settings.appearance': 'appearance',
  'settings.model': 'model',
  'settings.instructions': 'instructions',
  'settings.toolchain': 'toolchain',
  'settings.data': 'data',
  'settings.diagnostics': 'diagnostics',
  'settings.shortcuts': 'shortcuts',
};

/** 从 EditorState 提取当前活动标签的最小命令快照（在边界解析一次，供编辑器命令共用）。 */
export function activeEditorSnapshot(editorState: EditorState): ActiveEditorSnapshot | null {
  const activeTab = editorState.tabs.find((tab) => tab.key === editorState.active);
  if (!activeTab) return null;
  const textContent = activeTab.file.content.kind === 'text' ? activeTab.file.content : undefined;
  const editable = textContent !== undefined && textContent.readOnly === null;
  const eol: LineEnding = activeTab.current?.eol ?? textContent?.eol ?? 'lf';
  return {
    key: activeTab.key,
    editable,
    saving: activeTab.saving,
    eol,
  };
}

/** `sessionBatch` 切回「本会话批次改动」；`git.focusCommitBox` 与 `git.openBranchPicker` 在存在 Git 仓库时切至「仓库未提交改动」。 */
export function resolveReviewFocusScope(target: ReviewFocusTarget, hasGit: boolean): ReviewFocusScope | undefined {
  if (target === 'sessionBatch') return '本会话批次改动';
  if (!hasGit) return undefined;
  if (target === 'commitBox' || target === 'branchPicker') return '仓库未提交改动';
  return undefined;
}

function createEditorCommandHandlers(deps: WorkbenchCommandDeps) {
  return {
    'editor.save': () => {
      const active = deps.activeEditor;
      if (!active?.editable || active.saving) return;
      deps.shell.setEditor(true);
      deps.saveEditor(active.key);
    },
    'editor.closeTab': () => {
      if (!deps.activeEditor) return;
      deps.closeEditorTab(deps.activeEditor.key);
    },
    'editor.toggleEol': () => {
      const active = deps.activeEditor;
      if (!active?.editable) return;
      deps.shell.setEditor(true);
      deps.switchEditorEol(active.key, active.eol === 'crlf' ? 'lf' : 'crlf');
    },
  } as const;
}

function createProjectCommandHandlers(deps: WorkbenchCommandDeps) {
  return {
    'project.openFolder': () => deps.openFolder(),
    'project.cloneRepository': () => deps.openCloneDialog(),
    'project.addWorkspace': () => {
      if (!deps.currentProject || deps.currentProject.archived) return;
      deps.shell.setRoute('project', true);
      deps.requestAddWorkspace(deps.currentProject.id);
    },
    'project.viewArchived': () => deps.shell.requestFocus('sidebar.archived'),
  } as const;
}

/** 穷尽构造全部 23 条 WORKBENCH_COMMAND_IDS 真实处理器，确保从任意五页执行均命中确定性路由与落焦管道。 */
export function createWorkbenchCommandHandlers(deps: WorkbenchCommandDeps): WorkbenchCommandHandlers {
  const { shell } = deps;
  return {
    'view.workbench': () => shell.setRoute('workbench'),
    'view.project': () => {
      if (deps.currentProject) shell.setRoute('project', true);
    },
    'view.history': () => shell.requestFocus('history.search'),
    'panel.focusFileTree': () => shell.requestFocus('files.tree'),
    'panel.focusSearch': () => shell.requestFocus('files.search'),
    'panel.focusReplace': () => shell.requestFocus('files.replace'),
    'panel.modelService': () => shell.requestFocus('settings.model'),
    'panel.toolchain': () => shell.requestFocus('settings.toolchain'),
    'panel.dataManagement': () => shell.requestFocus('settings.data'),
    'panel.globalInstructions': () => shell.requestFocus('settings.instructions'),
    'quickOpen.files': () => deps.setQuickOpenQuery(''),
    'quickOpen.projects': () => deps.setQuickOpenQuery('#'),
    ...createProjectCommandHandlers(deps),
    ...createEditorCommandHandlers(deps),
    'git.refresh': () => deps.refreshGit(),
    'git.init': () => {
      shell.requestFocus('review.gitPanel');
      deps.initGit();
    },
    'git.focusCommitBox': () => shell.requestFocus('review.commitBox'),
    'git.openBranchPicker': () => shell.requestFocus('review.branchPicker'),
  };
}

/** 单次聚焦消费调度：仅在目标路由、面板与 DOM 元素可见就绪后消费 seq 并落焦，返回最新的已消费 seq。 */
export function dispatchShellFocusRequest(
  state: ShellState,
  consumedSeq: number,
  consumeFocus: (seq: number) => void,
  targets: ShellFocusDispatchTargets,
): number {
  const pending = state.focusRequest;
  if (!pending) return consumedSeq;
  const ready = canConsumeFocusRequest(state, pending.target, consumedSeq);
  if (!ready) return consumedSeq;

  const fileTarget = FILES_FOCUS_SUBTARGET[ready.target];
  if (fileTarget) {
    targets.onFilesFocus({ target: fileTarget, seq: ready.seq });
    consumeFocus(ready.seq);
    return ready.seq;
  }

  const reviewTarget = REVIEW_FOCUS_SUBTARGET[ready.target];
  if (reviewTarget) {
    targets.onReviewFocus({ target: reviewTarget, seq: ready.seq });
    consumeFocus(ready.seq);
    return ready.seq;
  }

  if (ready.target === 'sidebar.archived') {
    targets.onArchivedFocus(ready.seq);
    consumeFocus(ready.seq);
    return ready.seq;
  }

  if (ready.target === 'history.search') {
    targets.onHistoryFocus(ready.seq);
    return ready.seq;
  }

  const settingsSection = SETTINGS_FOCUS_SECTION[ready.target];
  if (!settingsSection) return consumedSeq;
  const element = targets.getSettingsElement(settingsSection);
  if (!element) return consumedSeq;
  element.focus();
  consumeFocus(ready.seq);
  return ready.seq;
}
