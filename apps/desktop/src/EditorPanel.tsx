// 编辑器面板（票 50、51）：打开文件、标签、Monaco、状态栏、二进制信息卡与图片预览、编辑器本地诊断、关闭未保存
// 标签的三选；外部修改／删除的提示与三选、并排比较、另存为、监听状态、恢复内容与宿主写入前的门控。
// 判断都在 editorView.ts（已测试的纯函数）；这里只按其结果渲染并接上 Monaco。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useRef, useState } from 'react';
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
  syncView,
  tabsView,
  workspaceKey,
  type Editor,
  type EditorState,
  type ExternalAction,
  type Marker,
  type SaveProblem,
  type Tab,
} from './editorView.ts';
import { LITERAL } from './literalInput.ts';
import { MonacoBinding, languages } from './monacoBinding.ts';
import { ConflictTools } from './ConflictTools.tsx';
import type { ConflictBuffer } from './conflictView.ts';
import { describeAddWorkspaceOutcome, type DuplicateProjectDisclosure } from './workspaceManagementView.ts';
import type { Notice as WorkspaceNotice } from './workspaceView.ts';

const reveal = (path: string, inFinder: boolean) => invoke<void>('show_file', { path, reveal: inFinder });
const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs';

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
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
}: {
  workspace: WorkspaceView | null | undefined;
  project?: ProjectView | null;
  state: EditorState;
  editor: Editor;
  binding: MonacoBinding;
  onAddWorkspace?: () => Promise<AddWorkspace | undefined>;
  onSwitchProject?: (projectId: string) => Promise<void>;
  onUnarchiveProject?: (projectId: string) => Promise<void>;
}) {
  const active = state.tabs.find((t) => t.key === state.active);
  const canOpen = !!workspace || (project?.workspaces.some((w) => w.directory.state === 'available') ?? false);
  return (
    <section className="flex flex-col gap-3 rounded-xl border border-line bg-raised p-5" aria-label="编辑器">
      <h2 className="text-[15px] font-semibold text-primary">编辑器</h2>
      <SyncLine state={state} />
      <OpenForm state={state} editor={editor} enabled={canOpen} />
      <Notice notice={state.notice} />
      <Recovery state={state} editor={editor} />
      <Tabs state={state} editor={editor} />
      <ActiveFile
        tab={active}
        editor={editor}
        binding={binding}
        onAddWorkspace={onAddWorkspace}
        onSwitchProject={onSwitchProject}
        onUnarchiveProject={onUnarchiveProject}
      />
      <SaveAsForm state={state} editor={editor} binding={binding} />
      <Compare state={state} editor={editor} binding={binding} />
      <MonacoView state={state} binding={binding} />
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

/** 外部修改监听的状态（票 22「监听常开」）。 */
function SyncLine({ state }: { state: EditorState }) {
  const view = syncView(state.sync);
  const color = { ok: 'text-muted', active: 'text-active', err: 'text-err' }[view.tone];
  return (
    <p role="status" className={`text-xs empty:hidden ${color}`}>
      {view.text}
    </p>
  );
}

/** 恢复时损坏的材料与读取失败：明确列出，损坏的草稿可以丢弃。 */
function Recovery({ state, editor }: { state: EditorState; editor: Editor }) {
  const view = recoveryView(state);
  if (!view.shown) return null;
  return (
    <div role="alert" className="flex flex-col gap-1 rounded-md bg-subtle px-3 py-2 text-sm text-err">
      <p className="empty:hidden">{view.error}</p>
      {view.items.map((item) => (
        <p key={`${item.workspaceId ?? ''}:${item.target}`} className="flex items-start gap-2">
          <span className="break-all">{item.text}</span>
          <button
            type="button"
            onClick={() => void editor.discardDraft(item.target, item.workspaceId)}
            className={BUTTON}
          >
            丢弃这份恢复内容
          </button>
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

/** 外部修改／删除的提示与三选（票 22「外部修改」）。 */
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
    <div role="alert" className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-active">
      <p className="break-all">{view.text}</p>
      <div className="flex gap-2">
        {view.actions.map((action) => (
          <button key={action} type="button" onClick={act[action]} className={BUTTON}>
            {EXTERNAL_LABEL[action]}
          </button>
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
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-sm"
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
          className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1 font-mono text-sm text-primary"
        />
        <button type="submit" className={BUTTON}>
          另存
        </button>
        <button type="button" onClick={editor.cancelSaveAs} className={BUTTON}>
          取消
        </button>
      </div>
      <p className="break-all text-err empty:hidden">{savingAs.problem}</p>
    </form>
  );
}

/** 磁盘版本与缓冲并排比较；可以用缓冲覆盖所比较的那个磁盘版本。 */
function Compare({ state, editor, binding }: { state: EditorState; editor: Editor; binding: MonacoBinding }) {
  const view = compareView(state);
  if (!view) return null;
  return <CompareBody comparing={view} editor={editor} binding={binding} />;
}

function CompareBody({
  comparing,
  editor,
  binding,
}: {
  comparing: { key: string; text: string };
  editor: Editor;
  binding: MonacoBinding;
}) {
  const container = useRef<HTMLDivElement>(null);
  const { key, text } = comparing;
  useEffect(() => binding.compare(container.current!, key, text), [binding, key, text]);
  return (
    <section className="flex flex-col gap-2" aria-label="比较">
      <p className="text-sm text-primary">左：磁盘上的版本（只读）　右：你的缓冲（未保存，可继续编辑）</p>
      <div ref={container} className="h-[320px] rounded-md border border-line" />
      <div className="flex gap-2">
        <button type="button" onClick={() => binding.overwrite(comparing.key)} className={BUTTON}>
          用我的内容覆盖磁盘版本
        </button>
        <button type="button" onClick={editor.closeCompare} className={BUTTON}>
          关闭比较（保留我的修改）
        </button>
      </div>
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
  return (
    <p role="status" className={`text-sm break-all empty:hidden ${TONE_COLOR[view.tone]}`}>
      {view.text}
    </p>
  );
}

/** 当前标签的标题行与操作；不是文本时还有图片预览或二进制信息卡。 */
function ActiveFile({
  tab,
  editor,
  binding,
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
}: {
  tab: Tab | undefined;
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

function OpenForm({ state, editor, enabled }: { state: EditorState; editor: Editor; enabled: boolean }) {
  const [path, setPath] = useState('');
  return (
    <form
      className="flex gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        void editor.open(path.trim());
      }}
    >
      <input
        aria-label="文件路径"
        {...LITERAL}
        value={path}
        onChange={(e) => setPath(e.target.value)}
        placeholder="相对当前文件夹的路径，或绝对路径"
        className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1.5 font-mono text-sm text-primary"
        disabled={!enabled}
      />
      <button
        type="submit"
        disabled={!enabled || state.opening}
        className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
      >
        打开文件
      </button>
    </form>
  );
}

function Tabs({ state, editor }: { state: EditorState; editor: Editor }) {
  return (
    <div role="tablist" aria-label="打开的文件" className="flex flex-wrap gap-1">
      {tabsView(state).map((tab) => (
        <span
          key={tab.key}
          className="flex items-center rounded-md data-[selected=true]:bg-subtle"
          data-selected={tab.selected}
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab.selected}
            title={tab.key}
            onClick={() => editor.activate(tab.key)}
            className="px-2 py-1 text-sm text-primary"
          >
            <span role="img" aria-label="未保存" hidden={!tab.dirty} className="mr-1 text-active">
              ●
            </span>
            {tab.name}
            <span hidden={!tab.mark} className="ml-1 text-xs text-active">
              （{tab.mark}）
            </span>
          </button>
          <button
            type="button"
            aria-label={tab.closeLabel}
            onClick={() => editor.close(tab.key)}
            className="px-1 text-sm text-muted"
          >
            ×
          </button>
        </span>
      ))}
    </div>
  );
}

function FileHeader({
  tab,
  editor,
  binding,
  onAddWorkspace,
  onSwitchProject,
  onUnarchiveProject,
}: {
  tab: Tab;
  editor: Editor;
  binding: MonacoBinding;
  onAddWorkspace?: () => Promise<AddWorkspace | undefined>;
  onSwitchProject?: (projectId: string) => Promise<void>;
  onUnarchiveProject?: (projectId: string) => Promise<void>;
}) {
  const view = headerView(tab, languages());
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
    <div className="flex flex-col gap-1 text-sm">
      <p className="font-mono break-all text-primary">
        {view.title}
        <span className="text-muted">{view.via}</span>
        <span hidden={!view.outside} className="ml-2 rounded bg-subtle px-1.5 text-xs text-active">
          不在工作目录内
        </span>
      </p>
      <p role="status" className="flex flex-wrap gap-x-3 font-mono text-xs text-muted">
        {view.status.map((item) => (
          <span key={item}>{item}</span>
        ))}
      </p>
      <div hidden={!view.editable} className="flex gap-2">
        <button
          type="button"
          disabled={tab.saving}
          onClick={() => binding.save(tab.key)}
          className="rounded-md bg-durio px-3 py-1 text-xs font-medium text-on-durio disabled:opacity-50"
        >
          保存（⌘S）
        </button>
        <button type="button" onClick={() => binding.switchEol(tab.key, view.nextEol)} className={BUTTON}>
          行尾改为 {view.nextEol.toUpperCase()}
        </button>
      </div>
      {view.outside ? (
        <div className="flex flex-wrap items-center gap-2">
          <button type="button" onClick={() => void reveal(tab.file.target, false)} className={BUTTON}>
            在外部应用中打开
          </button>
          {view.canAddWorkspace && onAddWorkspace && (
            <button
              type="button"
              disabled={adding}
              onClick={() => void handleAddWorkspace()}
              className="rounded-md bg-durio px-3 py-1 text-xs font-medium text-on-durio disabled:opacity-50"
            >
              {adding ? '正在加入…' : '加入为工作目录'}
            </button>
          )}
        </div>
      ) : (
        <button
          type="button"
          hidden={!view.external}
          onClick={() => void reveal(tab.file.target, false)}
          className="self-start text-xs underline"
        >
          用默认应用打开
        </button>
      )}
      {addNotice && (
        <p role="status" className={`text-xs break-all ${TONE_COLOR[addNotice.tone]}`}>
          {addNotice.text}
        </p>
      )}
      {duplicateOwner && (
        <div role="alert" className="flex flex-col gap-1 rounded-md bg-subtle px-3 py-2 text-xs text-primary">
          <p className="font-medium">{duplicateOwner.title}</p>
          <p className="text-muted">{duplicateOwner.description}</p>
          <div className="flex gap-2">
            {duplicateOwner.actionKind === 'switchProject' && onSwitchProject && (
              <button
                type="button"
                onClick={() => void onSwitchProject(duplicateOwner.ownerProjectId)}
                className={BUTTON}
              >
                {duplicateOwner.actionLabel}
              </button>
            )}
            {duplicateOwner.actionKind === 'unarchiveAndSwitch' && onUnarchiveProject && (
              <button
                type="button"
                onClick={() => void onUnarchiveProject(duplicateOwner.ownerProjectId)}
                className={BUTTON}
              >
                {duplicateOwner.actionLabel}
              </button>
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
    <div role="alert" className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-err">
      <p className="break-all">{problem.text}</p>
      <div className="flex gap-2">
        <button
          type="button"
          hidden={!problem.actions.includes('overwrite')}
          onClick={() => binding.overwrite(tab.key)}
          className={BUTTON}
        >
          用我的内容覆盖磁盘版本
        </button>
        <button
          type="button"
          hidden={!problem.actions.includes('reload')}
          onClick={() => void editor.reload(tab.key)}
          className={BUTTON}
        >
          放弃我的修改，读取磁盘版本
        </button>
      </div>
    </div>
  );
}

/** 一个 Monaco 编辑器实例与编辑器本地诊断；模型由 MonacoBinding 跟随标签。 */
function MonacoView({ state, binding }: { state: EditorState; binding: MonacoBinding }) {
  const container = useRef<HTMLDivElement>(null);
  const [markers, setMarkers] = useState<Marker[]>([]);
  const [conflicts, setConflicts] = useState<ConflictBuffer>();
  useEffect(() => binding.mount(container.current!, setMarkers, setConflicts), [binding]);
  useEffect(() => binding.follow(state), [binding, state]);
  const shown = activeView(state, languages()).shown;
  return (
    <div hidden={!shown} className="flex flex-col gap-2">
      <ConflictTools buffer={conflicts} binding={binding} />
      <div ref={container} className="h-[420px] rounded-md border border-line" />
      <Problems markers={markers} />
    </div>
  );
}

function Problems({ markers }: { markers: Marker[] }) {
  const problems = problemsView(markers);
  return (
    <div className="flex flex-col gap-1 text-xs">
      <p className="font-medium text-primary">
        {problems.heading}（{problems.items.length}）
      </p>
      <p className="text-muted">{problems.note}</p>
      <ul className="flex flex-col gap-0.5 font-mono">
        {problems.items.map((item) => (
          <li key={item.key} className="text-body">
            <span className="text-err">{item.severity}</span> {item.where} {item.message}{' '}
            <span className="text-muted">［{item.source}］</span>
          </li>
        ))}
      </ul>
    </div>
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
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-3 text-sm"
    >
      <img hidden={!view.preview} src={view.preview} alt={tab.file.target} className="max-h-[420px] self-start" />
      <p className="text-primary empty:hidden">{view.message}</p>
      <p className="font-mono text-xs text-muted">{view.facts}</p>
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => void external(false)} className={BUTTON}>
          用默认应用打开
        </button>
        <button type="button" onClick={() => void external(true)} className={BUTTON}>
          在访达中显示
        </button>
        <button
          type="button"
          hidden={!view.asText}
          onClick={() => void editor.open(tab.file.target, true, tab.workspaceId)}
          className={BUTTON}
        >
          仍以文本打开（只读）
        </button>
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
