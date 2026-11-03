// 编辑器面板（票 50）：打开文件、标签、Monaco、状态栏、二进制信息卡与图片预览、编辑器本地诊断、
// 关闭未保存标签的三选。判断都在 editorView.ts（已测试的纯函数）；这里只按其结果渲染并接上 Monaco。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { OpenFile, SaveFile, SaveOutcome, WorkspaceView } from '@durio/protocol';
import {
  activeView,
  followEditor,
  headerView,
  nonTextView,
  problemsView,
  tabsView,
  type Editor,
  type EditorState,
  type Marker,
  type SaveProblem,
  type Tab,
} from './editorView.ts';
import { MonacoBinding, languages } from './monacoBinding.ts';

const reveal = (path: string, inFinder: boolean) => invoke<void>('show_file', { path, reveal: inFinder });
const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs';

export function EditorPanel({ workspace }: { workspace: WorkspaceView | null | undefined }) {
  const [state, setState] = useState<EditorState>({ tabs: [], opening: false });
  const editor = useMemo(
    () =>
      followEditor(
        {
          open: (path, asText) => invoke<OpenFile>('open_file', { path, asText }),
          save: (request: SaveFile) => invoke<SaveOutcome>('save_file', { request }),
        },
        setState,
      ),
    [],
  );
  const binding = useMemo(() => new MonacoBinding(editor), [editor]);
  const active = state.tabs.find((t) => t.key === state.active);
  return (
    <section className="flex flex-col gap-3 rounded-xl border border-line bg-raised p-5" aria-label="编辑器">
      <h2 className="text-[15px] font-semibold text-primary">编辑器</h2>
      <OpenForm state={state} editor={editor} enabled={!!workspace} />
      <Notice notice={state.notice} />
      <Tabs state={state} editor={editor} />
      <ActiveFile tab={active} editor={editor} binding={binding} />
      <MonacoView state={state} binding={binding} />
      <CloseDialog closing={state.closing} editor={editor} binding={binding} />
    </section>
  );
}

function Notice({ notice }: { notice: EditorState['notice'] }) {
  return (
    <p role="status" className="text-sm break-all text-err empty:hidden">
      {notice?.text}
    </p>
  );
}

/** 当前标签的标题行与操作；不是文本时还有图片预览或二进制信息卡。 */
function ActiveFile({ tab, editor, binding }: { tab: Tab | undefined; editor: Editor; binding: MonacoBinding }) {
  if (!tab) return null;
  return (
    <>
      <FileHeader tab={tab} editor={editor} binding={binding} />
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
          className="flex items-center rounded-md aria-selected:bg-subtle"
          aria-selected={tab.selected}
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab.selected}
            title={tab.key}
            onClick={() => editor.activate(tab.key)}
            className="px-2 py-1 text-sm text-primary"
          >
            <span aria-label="未保存" hidden={!tab.dirty} className="mr-1 text-active">
              ●
            </span>
            {tab.name}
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

function FileHeader({ tab, editor, binding }: { tab: Tab; editor: Editor; binding: MonacoBinding }) {
  const view = headerView(tab, languages());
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
      <button
        type="button"
        hidden={!view.external}
        onClick={() => void reveal(tab.file.target, false)}
        className="self-start text-xs underline"
      >
        用默认应用打开
      </button>
      <Problem tab={tab} problem={view.problem} editor={editor} binding={binding} />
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
  useEffect(() => binding.mount(container.current!, setMarkers), [binding]);
  useEffect(() => binding.follow(state), [binding, state]);
  const shown = activeView(state, languages()).shown;
  return (
    <div hidden={!shown} className="flex flex-col gap-2">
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
          onClick={() => void editor.open(tab.file.target, true)}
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
function CloseDialog({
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
      className="fixed inset-0 flex items-center justify-center bg-black/30"
    >
      <div className="flex w-[360px] flex-col gap-3 rounded-xl border border-line bg-raised p-5">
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
