// 编辑器面板（票 50、51、166）：自适应满高 Monaco 编辑器、标签、面包屑、底部状态栏、
// 二进制信息卡与图片预览、编辑器本地诊断、外部修改三选与并排比较、另存为、只读监听状态、
// 恢复内容与常驻顶层宿主写入门控；隐藏恢复自动 layout()，Custard／Husk 原位热切换主题。
// 判断都在 editorView.ts 与 editor/editorLifecycle.ts（已测试的纯函数）；这里只按其结果渲染并接上 Monaco。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import {
  EVENT_BUFFER_GATE,
  EVENT_FILE_WATCH,
  type AddWorkspace,
  type BufferGateEvent,
  type DiskState,
  type FileWatchEvent,
  type OpenFile,
  type ProjectTabLayout,
  type ProjectView,
  type ProjectWatchState,
  type RecoveredDraft,
  type SaveAsOutcome,
  type SaveOutcome,
  type WorkspaceView,
} from '@durio/protocol';
import {
  activeView,
  compareView,
  externalView,
  followEditor,
  headerView,
  hostGateView,
  nonTextView,
  noticeView,
  problemsView,
  recoveryView,
  tabsView,
  workspaceKey,
  type Editor,
  type EditorState,
  type ExternalAction,
  type Marker,
  type SaveProblem,
  type Tab,
} from './editorView.ts';
import {
  buildEditorStatusBar,
  parseBreadcrumb,
  type CursorPosition,
  type EditorStatusBarView,
} from './editor/editorLifecycle.ts';
import { useMonacoContainerLayout, useMonacoCursor, useMonacoThemeSync } from './editor/monacoHost.ts';
import './editor/editorTerminal.css';
import { LITERAL } from './literalInput.ts';
import { MonacoBinding, languages } from './monacoBinding.ts';
import { ConflictTools } from './ConflictTools.tsx';
import type { ConflictBuffer } from './conflictView.ts';
import { useTheme } from './theme/index.ts';
import { Button, Icon, IconButton, Tag } from './ui/index.ts';
import { describeAddWorkspaceOutcome, type DuplicateProjectDisclosure } from './workspaceManagementView.ts';
import type { Notice as WorkspaceNotice } from './workspaceView.ts';

const reveal = (path: string, inFinder: boolean) => invoke<void>('show_file', { path, reveal: inFinder });
const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-50';

/** 编辑器的控制器、Monaco 接线与状态。按项目隔离标签布局与草稿恢复；工作台持有它供发送门控使用。 */
export function useEditor(project: ProjectView | null | undefined) {
  const [state, setState] = useState<EditorState>({ tabs: [], opening: false });
  const editor = useMemo(
    () =>
      followEditor(
        {
          open: (path, asText, workspaceId) =>
            invoke<OpenFile>('open_file', { workspaceId: workspaceId ?? null, path, asText }),
          save: (request) => invoke<SaveOutcome>('save_file', { request }),
          check: (files) => invoke<DiskState[]>('check_files', { files }),
          saveAs: (request) => invoke<SaveAsOutcome>('save_file_as', { request }),
          putDraft: (draft) => invoke<number>('put_draft', { draft }),
          dropDraft: (workspaceId, target) => invoke<void>('drop_draft', { workspaceId, target }),
          recover: (workspaceId) => invoke<RecoveredDraft[]>('recover_drafts', { workspaceId }),
          recordDecision: (decision) => invoke<string>('record_gate_decision', { decision }),
          answerGate: (id, choice) => invoke<void>('answer_buffer_gate', { id, choice }),
          answerProbe: (id, workspaceId, answer) => invoke<void>('answer_buffer_probe', { id, workspaceId, answer }),
          waitForWrites: () => invoke<void>('await_editor_writes'),
          saveProjectTabs: (layout) => invoke<ProjectTabLayout>('save_project_tabs', { layout }),
          loadProjectTabs: (projectId) => invoke<ProjectTabLayout | null>('project_tabs', { projectId }),
        },
        setState,
      ),
    [],
  );
  const binding = useMemo(() => new MonacoBinding(editor), [editor]);
  useHostSignals(editor);
  useProjectWatch(editor, binding, project);
  return { state, editor, binding };
}

/** 文件监听与宿主写入门控的事件。 */
function useHostSignals(editor: Editor) {
  useEffect(() => {
    let connected = true;
    const gates = listen<BufferGateEvent>(EVENT_BUFFER_GATE, ({ payload }) => void editor.gateEvent(payload));
    void gates.then(() => {
      if (connected) void editor.synchronizeWrites();
    });
    const subscriptions = [
      listen<FileWatchEvent>(EVENT_FILE_WATCH, ({ payload }) => void editor.fileEvent(payload)),
      gates,
    ];
    return () => {
      connected = false;
      subscriptions.forEach((s) => void s.then((unlisten) => unlisten()));
    };
  }, [editor]);
}

/** 当前项目或任意活动 Workspace 变化时：刷盘并隔离切换项目标签与草稿，再让宿主的多根监听跟上全部可用工作目录。 */
function useProjectWatch(editor: Editor, binding: MonacoBinding, project: ProjectView | null | undefined) {
  const ready = project !== undefined;
  const projectId = project?.project.id;
  const activeWorkspace = project ? (project.activeWorkspace ?? project.workspaces[0] ?? null) : null;
  const { id: workspaceId, directory } = workspaceKey(activeWorkspace);
  const workspaceIdsKey = project ? project.workspaces.map((w) => w.workspace.id).join(',') : '';
  const workspacesSignature = project
    ? project.workspaces.map((w) => `${w.workspace.id}:${w.workspace.rootPath}:${w.directory.state}`).join('|')
    : '';

  useEffect(() => {
    if (!ready) return;
    const target = projectId
      ? {
          projectId,
          workspaceId,
          workspaceIds: workspaceIdsKey ? workspaceIdsKey.split(',') : [],
        }
      : undefined;
    void editor.projectChanged(
      target,
      () => invoke<ProjectWatchState>('watch_project', { projectId: projectId ?? null }),
      (key) => binding.snapshot(key),
    );
  }, [editor, binding, ready, projectId, workspaceId, directory, workspaceIdsKey, workspacesSignature]);
}

export function EditorPanel({
  workspace,
  project,
  state,
  editor,
  binding,
  visible = true,
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
  onOpenVerification,
}: {
  workspace: WorkspaceView | null | undefined;
  project?: ProjectView | null;
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
  visible?: boolean;
  onAddWorkspace?: () => Promise<AddWorkspace | undefined>;
  onSwitchProject?: (projectId: string) => Promise<void>;
  onUnarchiveProject?: (projectId: string) => Promise<void>;
  onOpenVerification?: () => void;
}) {
  const theme = useTheme();
  useMonacoThemeSync(theme.effective);

  const [markers, setMarkers] = useState<Marker[]>([]);
  const [cursor, setCursor] = useState<CursorPosition | undefined>();
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [openFormVisible, setOpenFormVisible] = useState(false);
  const diagnosticsRef = useRef<HTMLElement>(null);

  const active = state.tabs.find((t) => t.key === state.active);
  const canOpen = !!workspace || (project?.workspaces.some((w) => w.directory.state === 'available') ?? false);
  const comparing = compareView(state);
  const statusBar = buildEditorStatusBar(active, languages(), markers, state.sync, cursor);

  useEffect(() => {
    if (diagnosticsOpen) {
      diagnosticsRef.current?.focus();
    }
  }, [diagnosticsOpen]);

  const toggleDiagnostics = () => setDiagnosticsOpen((open) => !open);

  return (
    <section className="du-ed-root" aria-label="编辑器">
      <Tabs
        state={state}
        editor={editor}
        canOpen={canOpen}
        openFormVisible={openFormVisible}
        onToggleOpenForm={() => setOpenFormVisible((open) => !open)}
      />
      {(openFormVisible || state.tabs.length === 0) && (
        <OpenForm state={state} editor={editor} enabled={canOpen} onOpened={() => setOpenFormVisible(false)} />
      )}
      <Notice notice={state.notice} />
      <Recovery state={state} editor={editor} />
      <SaveAsForm state={state} editor={editor} binding={binding} />
      <ActiveFile
        tab={active}
        project={project}
        editor={editor}
        binding={binding}
        onAddWorkspace={onAddWorkspace}
        onSwitchProject={onSwitchProject}
        onUnarchiveProject={onUnarchiveProject}
      />
      <div className="du-ed-stage">
        <Compare state={state} editor={editor} binding={binding} visible={visible} />
        <MonacoView
          state={state}
          binding={binding}
          visible={visible && !comparing}
          hiddenByCompare={!!comparing}
          onMarkers={setMarkers}
          onCursor={setCursor}
        />
        {!active && !comparing && (
          <div className="flex flex-1 items-center justify-center p-6 text-sm text-muted">
            {canOpen ? '从左侧文件树选择文件，或按 ⌘P 快速打开。' : '打开文件夹后即可浏览和编辑文件。'}
          </div>
        )}
      </div>
      {diagnosticsOpen && (
        <Problems
          markers={markers}
          panelRef={diagnosticsRef}
          onClose={() => setDiagnosticsOpen(false)}
          onOpenVerification={onOpenVerification}
        />
      )}
      <EditorStatusBar
        view={statusBar}
        activeTab={active}
        binding={binding}
        diagnosticsOpen={diagnosticsOpen}
        onToggleDiagnostics={toggleDiagnostics}
        onOpenVerification={onOpenVerification}
      />
    </section>
  );
}

/**
 * 常驻顶层编辑器门禁层（票 163）：从可折叠的 EditorPanel 提升至壳层顶层，
 * 确保折叠编辑器或切换到设置／追踪／项目／历史路由时，宿主写入等待门禁与关闭脏标签确认始终可见可交互。
 */
export function EditorGlobalGates({
  state,
  editor,
  binding,
}: {
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
}) {
  return (
    <>
      <CloseDialog closing={state.closing} editor={editor} binding={binding} />
      <HostGateDialog state={state} editor={editor} binding={binding} />
    </>
  );
}

/** 恢复时损坏的材料与读取失败：明确列出，损坏的草稿可以丢弃。 */
function Recovery({ state, editor }: { state: EditorState; editor: Editor }) {
  const view = recoveryView(state);
  if (!view.shown) return null;
  return (
    <div
      role="alert"
      className="flex shrink-0 flex-col gap-1 border-b border-line bg-subtle px-3 py-2 text-xs text-err"
    >
      <p className="empty:hidden">{view.error}</p>
      {view.items.map((item) => (
        <p key={`${item.workspaceId ?? ''}:${item.target}`} className="flex items-start gap-2">
          <span className="break-all">{item.text}</span>
          <Button size="sm" onClick={() => void editor.discardDraft(item.target, item.workspaceId)}>
            丢弃这份恢复内容
          </Button>
        </p>
      ))}
    </div>
  );
}

const EXTERNAL_LABEL: Record<ExternalAction, string> = {
  compare: '保留我的修改并比较',
  replace: '用磁盘版本替换',
  saveAs: '另存为…',
  recreate: '在原位置重新创建',
};

/** 外部修改／删除的提示与三选（票 22「外部修改」、原型 28）。 */
function External({ tab, editor, binding }: { tab: Tab; editor: Editor; binding: MonacoBinding }) {
  const view = externalView(tab);
  if (!view) return null;
  const act: Record<ExternalAction, () => void> = {
    compare: () => void editor.compare(tab.key),
    replace: () => void editor.reload(tab.key),
    saveAs: () => editor.startSaveAs(tab.key),
    recreate: () => void editor.recreate(tab.key, binding.snapshot(tab.key)),
  };
  return (
    <div role="alert" className="flex flex-col gap-2 border-b border-line bg-subtle px-3 py-2 text-xs text-active">
      <p className="break-all">{view.text}</p>
      <div className="flex flex-wrap gap-2">
        {view.actions.map((action) => (
          <Button key={action} size="sm" onClick={act[action]}>
            {EXTERNAL_LABEL[action]}
          </Button>
        ))}
      </div>
    </div>
  );
}

/** 另存为：目标路径相对当前文件夹，或绝对路径；不覆盖已有文件。 */
function SaveAsForm({ state, editor, binding }: { state: EditorState; editor: Editor; binding: MonacoBinding }) {
  const [path, setPath] = useState('');
  const savingAs = state.savingAs;
  if (!savingAs) return null;
  return (
    <form
      aria-label="另存为"
      className="flex shrink-0 flex-col gap-2 border-b border-line bg-subtle px-3 py-2 text-xs"
      onSubmit={(e) => {
        e.preventDefault();
        void editor.saveAs(path.trim(), binding.snapshot(savingAs.key));
      }}
    >
      <p className="break-all text-primary">把 {savingAs.key} 的内容另存为新文件（不会覆盖已有文件）：</p>
      <div className="flex gap-2">
        <input
          aria-label="另存为路径"
          {...LITERAL}
          value={path}
          onChange={(e) => setPath(e.target.value)}
          placeholder="相对当前文件夹的路径，或绝对路径"
          className="min-w-0 flex-1 rounded-md border border-line bg-base px-2.5 py-1 font-mono text-xs text-primary"
        />
        <Button type="submit" size="sm" variant="primary">
          另存
        </Button>
        <Button type="button" size="sm" onClick={editor.cancelSaveAs}>
          取消
        </Button>
      </div>
      <p className="break-all text-err empty:hidden">{savingAs.problem}</p>
    </form>
  );
}

/** 磁盘版本与缓冲并排比较；可以用缓冲覆盖所比较的那个磁盘版本。 */
function Compare({
  state,
  editor,
  binding,
  visible,
}: {
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
  visible: boolean;
}) {
  const view = compareView(state);
  if (!view) return null;
  return <CompareBody comparing={view} editor={editor} binding={binding} visible={visible} />;
}

function CompareBody({
  comparing,
  editor,
  binding,
  visible,
}: {
  comparing: { key: string; text: string };
  editor: Editor;
  binding: MonacoBinding;
  visible: boolean;
}) {
  const container = useRef<HTMLDivElement>(null);
  const { key, text } = comparing;
  useEffect(() => binding.compare(container.current!, key, text), [binding, key, text]);
  useMonacoContainerLayout(container, visible);
  return (
    <section className="flex min-h-0 min-w-0 flex-1 flex-col gap-2 p-3" aria-label="比较">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs text-primary">左：磁盘上的版本（只读）　右：你的缓冲（未保存，可继续编辑）</p>
        <div className="flex gap-2">
          <Button size="sm" variant="primary" onClick={() => binding.overwrite(comparing.key)}>
            用我的内容覆盖磁盘版本
          </Button>
          <Button size="sm" onClick={editor.closeCompare}>
            关闭比较（保留我的修改）
          </Button>
        </div>
      </div>
      <div ref={container} className="min-h-0 min-w-0 flex-1 overflow-hidden rounded-md border border-line" />
    </section>
  );
}

/** 宿主要覆盖写入有未保存缓冲的文件：三选，不超时；没有取消键，不替用户选择。 */
export function HostGateDialog({
  state,
  editor,
  binding,
}: {
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
}) {
  const view = hostGateView(state);
  if (!view) return null;
  return <HostGateChoices view={view} editor={editor} binding={binding} />;
}

function HostGateChoices({
  view,
  editor,
  binding,
}: {
  view: NonNullable<ReturnType<typeof hostGateView>>;
  editor: Editor;
  binding: MonacoBinding;
}) {
  const first = useRef<HTMLButtonElement>(null);
  useDialogFocus(first);
  const choose = (choice: 'save' | 'discard' | 'writeFirst') =>
    void editor.resolveHostGate(choice, (key) => binding.snapshot(key));
  return (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="host-gate-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
    >
      <div className="flex w-[440px] max-w-[calc(100vw-32px)] flex-col gap-3 rounded-xl border border-line bg-raised p-5 text-sm shadow-pop">
        <p id="host-gate-title" className="text-primary">
          {view.run} 要写入你正在编辑的文件，你的修改尚未保存：
        </p>
        <ul className="font-mono text-xs text-body">
          {view.files.map((f) => (
            <li key={f}>{f}</li>
          ))}
        </ul>
        <p className="text-err empty:hidden">{view.problem}</p>
        <div className="flex flex-wrap justify-end gap-2">
          <button type="button" onClick={() => choose('writeFirst')} className={BUTTON}>
            让 durio 先写，我的缓冲保留待合并
          </button>
          <button type="button" onClick={() => choose('discard')} className={BUTTON}>
            放弃我的修改并继续
          </button>
          <button
            ref={first}
            type="button"
            onClick={() => choose('save')}
            className="rounded-md bg-durio px-3 py-1 text-xs font-medium text-on-durio focus-visible:outline-2"
          >
            保存并继续
          </button>
        </div>
      </div>
    </div>
  );
}

const TONE_COLOR = { ok: 'text-ok', active: 'text-active', err: 'text-err' };

/** 一行说明；颜色按语气（票 51 的「已重新读取」「已重新同步」不是错误）。 */
function Notice({ notice }: { notice: EditorState['notice'] }) {
  const view = noticeView(notice);
  if (!view.text) return null;
  return (
    <p
      role="status"
      className={`shrink-0 border-b border-line bg-subtle px-3 py-1.5 text-xs break-all ${TONE_COLOR[view.tone]}`}
    >
      {view.text}
    </p>
  );
}

/** 当前标签的面包屑与操作；不是文本时还有图片预览或二进制信息卡。 */
function ActiveFile({
  tab,
  project,
  editor,
  binding,
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
}: {
  tab: Tab | undefined;
  project?: ProjectView | null;
  editor: Editor;
  binding: MonacoBinding;
  onAddWorkspace?: () => Promise<AddWorkspace | undefined>;
  onSwitchProject?: (projectId: string) => Promise<void>;
  onUnarchiveProject?: (projectId: string) => Promise<void>;
}) {
  if (!tab) return null;
  return (
    <>
      <FileHeader
        tab={tab}
        project={project}
        editor={editor}
        binding={binding}
        onAddWorkspace={onAddWorkspace}
        onSwitchProject={onSwitchProject}
        onUnarchiveProject={onUnarchiveProject}
      />
      <NonText tab={tab} editor={editor} />
    </>
  );
}

function OpenForm({
  state,
  editor,
  enabled,
  onOpened,
}: {
  state: EditorState;
  editor: Editor;
  enabled: boolean;
  onOpened: () => void;
}) {
  const [path, setPath] = useState('');
  return (
    <form
      className="flex shrink-0 items-center gap-2 border-b border-line bg-sidebar px-3 py-2"
      onSubmit={(e) => {
        e.preventDefault();
        const trimmed = path.trim();
        if (!trimmed) return;
        void editor.open(trimmed).then(() => {
          setPath('');
          onOpened();
        });
      }}
    >
      <input
        aria-label="文件路径"
        {...LITERAL}
        value={path}
        onChange={(e) => setPath(e.target.value)}
        placeholder="相对当前文件夹的路径，或绝对路径"
        className="min-w-0 flex-1 rounded-md border border-line bg-base px-2.5 py-1 font-mono text-xs text-primary"
        disabled={!enabled}
      />
      <Button type="submit" size="sm" variant="primary" disabled={!enabled || state.opening}>
        打开文件
      </Button>
    </form>
  );
}

function Tabs({
  state,
  editor,
  canOpen,
  openFormVisible,
  onToggleOpenForm,
}: {
  state: EditorState;
  editor: Editor;
  canOpen: boolean;
  openFormVisible: boolean;
  onToggleOpenForm: () => void;
}) {
  return (
    <div className="du-ed-tabs">
      <div role="tablist" aria-label="打开的文件" className="flex min-w-0 flex-1 items-end gap-0.5 overflow-x-auto">
        {tabsView(state).map((tab) => (
          <span
            key={tab.key}
            className={`du-ed-tab ${tab.selected ? 'du-ed-tab-on' : ''}`}
            data-selected={tab.selected}
          >
            <button
              type="button"
              role="tab"
              aria-selected={tab.selected}
              title={tab.key}
              onClick={() => editor.activate(tab.key)}
              className="flex items-center gap-1.5 bg-transparent py-1 text-left text-inherit"
            >
              <Icon name="file" size={13} className="text-faint" />
              <span role="img" aria-label="未保存" hidden={!tab.dirty} className="text-[10px] text-active">
                ●
              </span>
              <span>{tab.name}</span>
              <span hidden={!tab.mark} className="text-[11px] text-active">
                （{tab.mark}）
              </span>
            </button>
            <button
              type="button"
              aria-label={tab.closeLabel}
              onClick={() => editor.close(tab.key)}
              className="du-ed-tab-close"
            >
              <Icon name="x" size={12} />
            </button>
          </span>
        ))}
      </div>
      <div className="mb-1 flex shrink-0 items-center">
        <IconButton
          icon="plus"
          size="sm"
          active={openFormVisible}
          disabled={!canOpen}
          label="按路径打开文件"
          onClick={onToggleOpenForm}
        />
      </div>
    </div>
  );
}

function FileHeader({
  tab,
  project,
  editor,
  binding,
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
}: {
  tab: Tab;
  project?: ProjectView | null;
  editor: Editor;
  binding: MonacoBinding;
  onAddWorkspace?: () => Promise<AddWorkspace | undefined>;
  onSwitchProject?: (projectId: string) => Promise<void>;
  onUnarchiveProject?: (projectId: string) => Promise<void>;
}) {
  const view = headerView(tab, languages());
  const crumb = parseBreadcrumb(tab, project);
  const [adding, setAdding] = useState(false);
  const [addNotice, setAddNotice] = useState<WorkspaceNotice>();
  const [duplicateOwner, setDuplicateOwner] = useState<DuplicateProjectDisclosure>();
  const mountedRef = useRef(true);
  const activeTabKeyRef = useRef(tab.key);
  const addTokenRef = useRef(0);
  activeTabKeyRef.current = tab.key;

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      addTokenRef.current += 1;
    };
  }, []);

  useEffect(() => {
    addTokenRef.current += 1;
    setAdding(false);
    setAddNotice(undefined);
    setDuplicateOwner(undefined);
  }, [tab.key]);

  const handleAddWorkspace = async () => {
    if (!onAddWorkspace || adding) return;
    const requestedKey = tab.key;
    const token = ++addTokenRef.current;
    const isCurrent = () =>
      mountedRef.current && addTokenRef.current === token && activeTabKeyRef.current === requestedKey;
    setAdding(true);
    setAddNotice(undefined);
    setDuplicateOwner(undefined);
    try {
      const outcome = await onAddWorkspace();
      if (!isCurrent() || !outcome) return;
      const projected = describeAddWorkspaceOutcome(outcome);
      setAddNotice(projected.notice);
      setDuplicateOwner(projected.duplicateOwner);
      if (outcome.outcome === 'added' || outcome.outcome === 'alreadyInProject') {
        await editor.reload(requestedKey);
      }
    } catch (error) {
      if (!isCurrent()) return;
      setAddNotice({ tone: 'err', text: `未能加入工作目录：${String(error)}` });
    } finally {
      if (isCurrent()) setAdding(false);
    }
  };

  return (
    <div className="flex shrink-0 flex-col">
      <div className="du-ed-bar">
        <nav aria-label="文件路径面包屑" className="du-ed-crumb" title={view.title}>
          {crumb.workspaceLabel && (
            <>
              <Tag tone="brand">{crumb.workspaceLabel}</Tag>
              <Icon name="chevron-right" size={11} className="text-faint" />
            </>
          )}
          {crumb.parts.map((part, i) => (
            <Fragment key={part.path}>
              {i > 0 && <Icon name="chevron-right" size={11} className="text-faint" />}
              <span className={i === crumb.parts.length - 1 ? 'du-ed-crumb-on truncate' : 'truncate'}>
                {part.label}
              </span>
            </Fragment>
          ))}
          {crumb.via && <span className="ml-1 text-muted">{crumb.via}</span>}
          {crumb.outside && <Tag tone="outline">不在工作目录内</Tag>}
        </nav>

        <div className="flex shrink-0 flex-wrap items-center gap-1.5">
          {view.editable && (
            <Button size="sm" variant="primary" disabled={tab.saving} onClick={() => binding.save(tab.key)}>
              {tab.saving ? '保存中…' : '保存（⌘S）'}
            </Button>
          )}
          {view.outside ? (
            <>
              <Button size="sm" icon="external" onClick={() => void reveal(tab.file.target, false)}>
                在外部应用中打开
              </Button>
              {view.canAddWorkspace && onAddWorkspace && (
                <Button size="sm" variant="primary" disabled={adding} onClick={() => void handleAddWorkspace()}>
                  {adding ? '正在加入…' : '加入为工作目录'}
                </Button>
              )}
            </>
          ) : (
            view.external && (
              <Button size="sm" variant="ghost" icon="external" onClick={() => void reveal(tab.file.target, false)}>
                用默认应用打开
              </Button>
            )
          )}
        </div>
      </div>

      {addNotice && (
        <p
          role="status"
          className={`border-b border-line bg-subtle px-3 py-1.5 text-xs break-all ${TONE_COLOR[addNotice.tone]}`}
        >
          {addNotice.text}
        </p>
      )}
      {duplicateOwner && (
        <div role="alert" className="flex flex-col gap-1 border-b border-line bg-subtle px-3 py-2 text-xs text-primary">
          <p className="font-medium">{duplicateOwner.title}</p>
          <p className="text-muted">{duplicateOwner.description}</p>
          <div className="flex gap-2">
            {duplicateOwner.actionKind === 'switchProject' && onSwitchProject && (
              <Button size="sm" onClick={() => void onSwitchProject(duplicateOwner.ownerProjectId)}>
                {duplicateOwner.actionLabel}
              </Button>
            )}
            {duplicateOwner.actionKind === 'unarchiveAndSwitch' && onUnarchiveProject && (
              <Button size="sm" onClick={() => void onUnarchiveProject(duplicateOwner.ownerProjectId)}>
                {duplicateOwner.actionLabel}
              </Button>
            )}
          </div>
        </div>
      )}
      <Problem tab={tab} problem={view.problem} editor={editor} binding={binding} />
      <External tab={tab} editor={editor} binding={binding} />
    </div>
  );
}

/** 没有成功的保存：说明与可选的覆盖／重新读取。 */
function Problem({
  tab,
  problem,
  editor,
  binding,
}: {
  tab: Tab;
  problem: SaveProblem | undefined;
  editor: Editor;
  binding: MonacoBinding;
}) {
  if (!problem) return null;
  return (
    <div role="alert" className="flex flex-col gap-2 border-b border-line bg-subtle px-3 py-2 text-xs text-err">
      <p className="break-all">{problem.text}</p>
      <div className="flex flex-wrap gap-2">
        {problem.actions.includes('overwrite') && (
          <Button size="sm" onClick={() => binding.overwrite(tab.key)}>
            用我的内容覆盖磁盘版本
          </Button>
        )}
        {problem.actions.includes('reload') && (
          <Button size="sm" onClick={() => void editor.reload(tab.key)}>
            放弃我的修改，读取磁盘版本
          </Button>
        )}
      </div>
    </div>
  );
}

/**
 * 持久化单实例 Monaco 编辑器（key 保持稳定，不随路由／主题／断点重建）：
 * - 隐藏恢复且容器非零宽高时触发 `layout()`；
 * - 向父组件回报本地诊断与光标行列，由底部状态栏统一呈现。
 */
function MonacoView({
  state,
  binding,
  visible,
  hiddenByCompare,
  onMarkers,
  onCursor,
}: {
  state: EditorState;
  binding: MonacoBinding;
  visible: boolean;
  hiddenByCompare: boolean;
  onMarkers: (markers: Marker[]) => void;
  onCursor: (cursor: CursorPosition | undefined) => void;
}) {
  const container = useRef<HTMLDivElement>(null);
  const onMarkersRef = useRef(onMarkers);
  onMarkersRef.current = onMarkers;
  const [conflicts, setConflicts] = useState<ConflictBuffer>();

  useEffect(() => binding.mount(container.current!, (next) => onMarkersRef.current(next), setConflicts), [binding]);
  useEffect(() => binding.follow(state), [binding, state]);

  const shown = activeView(state, languages()).shown;
  useMonacoContainerLayout(container, visible && shown);

  const cursor = useMonacoCursor(container, state.active, shown);
  useEffect(() => {
    onCursor(cursor);
  }, [cursor, onCursor]);

  return (
    <div hidden={!shown || hiddenByCompare} className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
      {conflicts?.view.hasMarkers && (
        <div className="shrink-0 border-b border-line p-2">
          <ConflictTools buffer={conflicts} binding={binding} />
        </div>
      )}
      <div ref={container} className="min-h-0 min-w-0 flex-1" />
    </div>
  );
}

/** 底部编辑器状态栏：光标行列、编码、可切换 LF/CRLF、语言能力、本地诊断计数与只读外部修改监听状态（原型 28）。 */
function EditorStatusBar({
  view,
  activeTab,
  binding,
  diagnosticsOpen,
  onToggleDiagnostics,
  onOpenVerification,
}: {
  view: EditorStatusBarView;
  activeTab: Tab | undefined;
  binding: MonacoBinding;
  diagnosticsOpen: boolean;
  onToggleDiagnostics: () => void;
  onOpenVerification?: () => void;
}) {
  const diagColor =
    view.diagnostics.tone === 'err' ? 'text-err' : view.diagnostics.tone === 'active' ? 'text-active' : 'text-muted';
  const syncColor = view.sync.tone === 'err' ? 'text-err' : view.sync.tone === 'active' ? 'text-active' : 'text-muted';

  return (
    <section className="du-ed-status" aria-label="编辑器状态栏">
      <button
        type="button"
        aria-expanded={diagnosticsOpen}
        aria-label={view.diagnostics.ariaLabel}
        onClick={onToggleDiagnostics}
        className={`du-ed-status-btn ${diagColor}`}
      >
        <Icon name={view.diagnostics.errors > 0 ? 'alert' : 'info'} size={13} />
        <span>{view.diagnostics.label}</span>
      </button>

      {onOpenVerification && (
        <button type="button" onClick={onOpenVerification} className="du-ed-status-btn">
          项目验证
        </button>
      )}

      {view.cursor && <span className="font-mono text-body">{view.cursor.text}</span>}
      {view.encoding && <span>{view.encoding}</span>}

      {view.eol && activeTab && (
        <button
          type="button"
          disabled={!view.eol.editable}
          aria-label={view.eol.toggleAriaLabel}
          title={view.eol.toggleAriaLabel}
          onClick={() => binding.switchEol(activeTab.key, view.eol!.next)}
          className="du-ed-status-btn font-mono"
        >
          {view.eol.label}
        </button>
      )}

      {view.language && (
        <span title={view.language.capability}>
          {view.language.name} · {view.language.capability}
        </span>
      )}

      {view.readOnlyLabel && <span className="text-active">{view.readOnlyLabel}</span>}
      {view.diskOnlyWarning && <span className="text-active">{view.diskOnlyWarning}</span>}

      <span
        role="status"
        title={view.sync.text || view.sync.shortLabel}
        className={`ml-auto inline-flex items-center gap-1.5 ${syncColor}`}
      >
        <Icon name="eye" size={12} />
        <span>{view.sync.text || view.sync.shortLabel}</span>
      </span>
    </section>
  );
}

function Problems({
  markers,
  panelRef,
  onClose,
  onOpenVerification,
}: {
  markers: Marker[];
  panelRef: RefObject<HTMLElement | null>;
  onClose: () => void;
  onOpenVerification?: () => void;
}) {
  const problems = problemsView(markers);
  return (
    <section
      ref={panelRef}
      tabIndex={-1}
      aria-label="编辑器本地诊断列表"
      className="flex max-h-44 shrink-0 flex-col gap-1 overflow-y-auto border-t border-line bg-sidebar px-3 py-2 text-xs outline-none"
    >
      <div className="flex items-center justify-between gap-2">
        <p className="font-medium text-primary">
          {problems.heading}（{problems.items.length}）
        </p>
        <div className="flex items-center gap-1">
          {onOpenVerification && (
            <Button size="sm" variant="ghost" onClick={onOpenVerification}>
              打开验证面板
            </Button>
          )}
          <IconButton icon="x" size="sm" label="收起诊断列表" onClick={onClose} />
        </div>
      </div>
      <p className="text-muted">{problems.note}</p>
      {problems.items.length === 0 ? (
        <p className="text-faint">当前缓冲无编辑器本地诊断。</p>
      ) : (
        <ul className="flex flex-col gap-0.5 font-mono">
          {problems.items.map((item) => (
            <li key={item.key} className="text-body">
              <span className="text-err">{item.severity}</span> {item.where} {item.message}{' '}
              <span className="text-muted">［{item.source}］</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** 图片预览与二进制信息卡（票 22「二进制与图片」）。 */
function NonText({ tab, editor }: { tab: Tab; editor: Editor }) {
  const [error, setError] = useState<string>();
  const view = nonTextView(tab.file);
  const external = (inFinder: boolean) =>
    reveal(tab.file.target, inFinder).then(
      () => setError(undefined),
      (e: unknown) => setError(String(e)),
    );
  return (
    <div
      hidden={tab.file.content.kind === 'text'}
      className="flex flex-1 flex-col gap-2 overflow-auto bg-subtle p-4 text-sm"
    >
      <img
        hidden={!view.preview}
        src={view.preview}
        alt={tab.file.target}
        className="max-h-96 self-start rounded border border-line"
      />
      <p className="text-primary empty:hidden">{view.message}</p>
      <p className="font-mono text-xs text-muted">{view.facts}</p>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" onClick={() => void external(false)}>
          用默认应用打开
        </Button>
        <Button size="sm" onClick={() => void external(true)}>
          在访达中显示
        </Button>
        {view.asText && (
          <Button size="sm" onClick={() => void editor.open(tab.file.target, true, tab.workspaceId)}>
            仍以文本打开（只读）
          </Button>
        )}
      </div>
      <p className="text-xs text-err empty:hidden">{error}</p>
    </div>
  );
}

/** 关闭未保存标签：保存／不保存／取消；Esc 为取消，关闭后焦点回到触发处。 */
export function CloseDialog({
  closing,
  editor,
  binding,
}: {
  closing: string | undefined;
  editor: Editor;
  binding: MonacoBinding;
}) {
  if (!closing) return null;
  return <CloseChoices closing={closing} editor={editor} binding={binding} />;
}

function CloseChoices({ closing, editor, binding }: { closing: string; editor: Editor; binding: MonacoBinding }) {
  const first = useRef<HTMLButtonElement>(null);
  const returnTo = useDialogFocus(first);
  const choose = (choice: 'save' | 'discard' | 'cancel') =>
    void editor.resolveClose(choice, binding.snapshot(closing)).then(() => refocus(returnTo.current));
  const name = closing.slice(closing.lastIndexOf('/') + 1);
  return (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="close-dialog-title"
      onKeyDown={(e) => onEscape(e.key, () => choose('cancel'))}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30"
    >
      <div className="flex w-[360px] max-w-[calc(100vw-32px)] flex-col gap-3 rounded-xl border border-line bg-raised p-5 shadow-pop">
        <p id="close-dialog-title" className="text-sm text-primary">
          {name} 有未保存的修改。关闭前要保存吗？
        </p>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={() => choose('cancel')} className={BUTTON}>
            取消
          </button>
          <button type="button" onClick={() => choose('discard')} className={BUTTON}>
            不保存
          </button>
          <button
            ref={first}
            type="button"
            onClick={() => choose('save')}
            className="rounded-md bg-durio px-3 py-1 text-sm font-medium text-on-durio focus-visible:outline-2"
          >
            保存
          </button>
        </div>
      </div>
    </div>
  );
}

/** 对话出现时记下原来的焦点并聚焦首选按钮；返回原焦点。 */
function useDialogFocus(first: React.RefObject<HTMLButtonElement | null>) {
  const returnTo = useRef<Element | null>(null);
  useEffect(() => {
    returnTo.current = document.activeElement;
    first.current!.focus();
  }, [first]);
  return returnTo;
}

function refocus(element: Element | null) {
  if (element instanceof HTMLElement) element.focus();
}

function onEscape(key: string, cancel: () => void) {
  if (key === 'Escape') cancel();
}
