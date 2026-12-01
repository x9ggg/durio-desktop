// 把 editorView 的标签状态接到一个 Monaco 编辑器实例上（票 50）。建哪些模型、显示哪个、是否只读都由
// editorView 的纯函数决定；这里只执行，并把模型的修订号、行尾与诊断报告回去。
import type { LineEnding } from '@durio/protocol';
import {
  activeView,
  modelPlan,
  revealTarget,
  type Editor,
  type EditorState,
  type Language,
  type Marker,
  type ModelSpec,
  type Reveal,
  type Snapshot,
} from './editorView.ts';
import { monaco, workspaceEdits } from './monaco.ts';
import { protectBulkEdits } from './editorBulkEdits.ts';
import { codeFont } from './font.ts';
import { selectionFrom, type Selection } from './turnContextView.ts';
import { delayDrafts } from './draftDelay.ts';
import {
  adjacentConflict,
  conflictEdit,
  conflictHighlights,
  conflictView,
  type ConflictBlock,
  type ConflictBuffer,
  type ConflictChoice,
  type TextSpan,
} from './conflictView.ts';

type Model = { generation: number; model: monaco.editor.ITextModel; listener: monaco.IDisposable };

const EOL: Record<LineEnding, monaco.editor.EndOfLineSequence> = {
  lf: monaco.editor.EndOfLineSequence.LF,
  crlf: monaco.editor.EndOfLineSequence.CRLF,
};

export const languages = (): Language[] => monaco.languages.getLanguages();

const eolOf = (model: monaco.editor.ITextModel): LineEnding => (model.getEOL() === '\r\n' ? 'crlf' : 'lf');

/** 没有模型时的快照：身份 -1 不属于任何标签，控制器在写入前拒绝。 */
const EMPTY: Snapshot = { generation: -1, text: '', eol: 'lf', revision: -1 };

const snapshotOf = ({ generation, model }: Model): Snapshot => ({
  generation,
  text: model.getValue(),
  eol: eolOf(model),
  revision: model.getAlternativeVersionId(),
});

/** 草稿保存的去抖时间。 */
const DRAFT_DELAY = 400;

/** 当前没有文本标签时编辑器显示的空内容。 */
const NONE = { model: null };

export type ReplaceBufferEdit = {
  line: number;
  column: number;
  length: number;
  text: string;
};

export type ApplyBufferEditsResult =
  | { applied: true; count: number; revision: number }
  | { applied: false; reason: 'missing' | 'readOnly' | 'stale' | 'empty' };

export class MonacoBinding {
  private readonly models = new Map<string, Model>();
  private readonly views = new Map<string, monaco.editor.ICodeEditorViewState | null>();
  private readonly drafts;
  private frozen = false;
  private readOnly = false;
  private readonly comparisons = new Map<monaco.editor.IStandaloneDiffEditor, string>();
  private instance?: monaco.editor.IStandaloneCodeEditor;
  /** 当前显示的标签；没有为空串。 */
  private active = '';
  private onMarkers: (markers: Marker[]) => void = () => {};
  private onConflicts: (buffer: ConflictBuffer | undefined) => void = () => {};
  private conflictDecorations?: monaco.editor.IEditorDecorationsCollection;
  /** 最近一次执行的导航（票 52）。 */
  private revealed = 0;

  constructor(private readonly editor: Editor) {
    editor.onWriteProtectionChange(() => this.setReadOnly());
    this.drafts = delayDrafts(
      (key) => {
        void editor.persist(key, this.snapshot(key));
      },
      (work) => {
        const timer = setTimeout(work, DRAFT_DELAY);
        return () => clearTimeout(timer);
      },
    );
  }

  /** 在 `container` 中建编辑器；⌘S 保存当前标签；诊断变化时交回当前模型的诊断。返回清理函数。 */
  mount(
    container: HTMLElement,
    onMarkers: (markers: Marker[]) => void,
    onConflicts: (buffer: ConflictBuffer | undefined) => void = () => {},
  ): () => void {
    const ed = monaco.editor.create(container, {
      automaticLayout: true,
      minimap: { enabled: false },
      fontSize: 13,
      fontFamily: codeFont(),
    });
    ed.updateOptions({ accessibilitySupport: 'auto' });
    const restoreBulkEdits = protectBulkEdits(this.editor, workspaceEdits(), monaco.editor.getModel);
    ed.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => this.save(this.active));
    const markers = monaco.editor.onDidChangeMarkers(() => onMarkers(readMarkers(ed.getModel())));
    this.instance = ed;
    this.setReadOnly();
    this.onMarkers = onMarkers;
    this.onConflicts = onConflicts;
    this.conflictDecorations = ed.createDecorationsCollection();
    return () => {
      markers.dispose();
      restoreBulkEdits();
      this.conflictDecorations = undefined;
      this.onConflicts = () => {};
      this.instance = undefined;
      ed.dispose();
    };
  }

  /** 模型跟随标签，编辑器显示当前标签。 */
  follow(state: EditorState) {
    const plan = modelPlan(state.tabs, this.generations(), languages());
    for (const key of plan.dispose) this.release(key);
    for (const spec of plan.create) this.create(spec);
    this.show(activeView(state, languages()));
    this.reveal(state.reveal);
    this.refreshConflicts();
  }

  /** 标签缓冲此刻的内容；没有模型时修订号为 -1，不会与任何已保存的修订号相同。 */
  snapshot(key: string): Snapshot {
    const entry = this.models.get(key);
    return entry ? snapshotOf(entry) : EMPTY;
  }

  /**
   * 票 157：对已打开的未保存脏缓冲执行内存替换——所有选中匹配合并为单次 Monaco 原子撤销事务
   *（单次 ⌘Z 撤销该缓冲内整批替换），保持缓冲未保存、绝不触发写盘。
   */
  applyReplaceEdits(
    key: string,
    expectedGeneration: number,
    expectedRevision: number,
    edits: ReadonlyArray<ReplaceBufferEdit>,
  ): ApplyBufferEditsResult {
    if (edits.length === 0) return { applied: false, reason: 'empty' };
    const entry = this.models.get(key);
    if (!entry) return { applied: false, reason: 'missing' };
    if (this.frozen || this.editor.writeProtected(key)) return { applied: false, reason: 'readOnly' };
    if (entry.generation !== expectedGeneration || entry.model.getAlternativeVersionId() !== expectedRevision) {
      return { applied: false, reason: 'stale' };
    }
    const ordered = [...edits].sort((a, b) => b.line - a.line || b.column - a.column);
    const operations = ordered.map((edit) => ({
      range: monaco.Range.fromPositions(
        { lineNumber: edit.line, column: edit.column },
        { lineNumber: edit.line, column: edit.column + edit.length },
      ),
      text: edit.text,
    }));
    entry.model.pushStackElement();
    entry.model.pushEditOperations([], operations, () => null);
    entry.model.pushStackElement();
    return {
      applied: true,
      count: ordered.length,
      revision: entry.model.getAlternativeVersionId(),
    };
  }

  /** 与键入相同的 Monaco undo 栈与内容回调；这里只改缓冲，不调用保存。 */
  resolveConflict(buffer: ConflictBuffer, block: ConflictBlock, choice: ConflictChoice) {
    const model = this.conflictModel(buffer);
    if (!model) return;
    const edit = conflictEdit(model.getValue(), block, choice);
    if (!edit) return;
    model.pushStackElement();
    model.pushEditOperations([], [{ range: rangeOf(model, edit), text: edit.text }], () => null);
    model.pushStackElement();
  }

  private conflictModel(buffer: ConflictBuffer) {
    if (buffer.key !== this.active || this.optionsFor(this.active, this.readOnly).readOnly) return undefined;
    const entry = this.models.get(this.active)!;
    return entry.generation === buffer.generation && entry.model.getAlternativeVersionId() === buffer.revision
      ? entry.model
      : undefined;
  }

  navigateConflict(direction: 'previous' | 'next') {
    const model = this.instance?.getModel();
    if (!model) return;
    const position = this.instance!.getPosition()!;
    const block = adjacentConflict(conflictView(model.getValue()).blocks, model.getOffsetAt(position), direction);
    if (block) this.revealConflict(block);
  }

  revealConflict(block: ConflictBlock) {
    const position = { lineNumber: block.line, column: 1 };
    this.instance!.setPosition(position);
    this.instance!.revealPositionInCenter(position);
    this.instance!.focus();
  }

  private refreshConflicts() {
    const entry = this.models.get(this.active);
    if (!entry) {
      this.conflictDecorations?.clear();
      this.onConflicts(undefined);
      return;
    }
    const view = conflictView(entry.model.getValue());
    this.conflictDecorations?.set(conflictDecorations(entry.model, view.blocks));
    this.onConflicts({
      key: this.active,
      generation: entry.generation,
      revision: entry.model.getAlternativeVersionId(),
      editable: !this.optionsFor(this.active, this.readOnly).readOnly,
      view,
    });
  }

  /** 同步封住编辑入口与未交出的去抖，再等待真实保存／草稿队列。 */
  async protectQuit(id: string): Promise<boolean> {
    this.frozen = true;
    this.drafts.pause();
    this.setReadOnly();
    const ready = await this.editor.prepareQuit(id, (key) => this.snapshot(key));
    if (!ready) this.resume();
    return ready;
  }

  quitDiscards(id: string) {
    return this.editor.quitDiscards(id, (key) => this.snapshot(key));
  }

  /** 返回应用时沿用模型和内容；只恢复接收新编辑，不重启任何执行活动。 */
  resume() {
    this.frozen = false;
    this.setReadOnly();
    this.drafts.resume([]);
    for (const [key, entry] of this.models) this.scheduleDraft(key, entry.generation);
  }

  private setReadOnly() {
    this.instance?.updateOptions(this.optionsFor(this.active, this.readOnly));
    for (const [diff, key] of this.comparisons) diff.updateOptions(this.optionsFor(key));
    this.refreshConflicts();
  }

  private optionsFor(key: string, readOnly = false) {
    const writing = this.editor.writeProtected(key);
    return {
      readOnly: this.frozen || readOnly || writing,
      readOnlyMessage: writing ? { value: 'durio 正在写入或核对这个文件，完成后可继续编辑。' } : undefined,
    };
  }

  /** 当前标签的选区（票 60：加入下一 Turn）；没有显示文本或选区为空时为 undefined。 */
  selection(): Selection | undefined {
    const ed = this.instance!;
    const entry = this.models.get(this.active);
    if (!entry || ed.getModel() !== entry.model) return undefined;
    const selection = selectionFrom(ed.getSelection(), (range) => entry.model.getValueInRange(range));
    return selection && { ...selection, generation: entry.generation };
  }

  save(key: string) {
    void this.editor.save(key, this.snapshot(key));
  }

  overwrite(key: string) {
    void this.editor.overwrite(key, this.snapshot(key));
  }

  /** 与磁盘版本并排比较（票 51）：左边是磁盘内容（只读），右边就是这个标签的缓冲，可以继续编辑。返回清理函数。 */
  compare(container: HTMLElement, key: string, diskText: string): () => void {
    const entry = this.models.get(key);
    if (!entry) return () => {};
    const original = monaco.editor.createModel(diskText, entry.model.getLanguageId());
    const diff = monaco.editor.createDiffEditor(container, {
      automaticLayout: true,
      ...this.optionsFor(key),
      originalEditable: false,
      renderSideBySide: true,
      // 窄窗口下也保持左右并排，与「左：磁盘／右：缓冲」的说明一致。
      useInlineViewWhenSpaceIsLimited: false,
      minimap: { enabled: false },
      fontSize: 13,
      fontFamily: codeFont(),
    });
    diff.setModel({ original, modified: entry.model });
    this.comparisons.set(diff, key);
    return () => {
      this.comparisons.delete(diff);
      diff.dispose();
      original.dispose();
    };
  }

  /** 切换行尾是一次可撤销的编辑，之后需要保存。 */
  switchEol(key: string, eol: LineEnding) {
    if (this.frozen || this.editor.writeProtected(key)) return;
    this.models.get(key)?.model.pushEOL(EOL[eol]);
  }

  private generations(): Map<string, number> {
    return new Map([...this.models].map(([key, entry]) => [key, entry.generation]));
  }

  /** 新建模型并按宿主判断的行尾设置；之后的每次编辑报告修订号与行尾。 */
  private create(spec: ModelSpec) {
    const model = monaco.editor.createModel(spec.text, spec.language, monaco.Uri.file(spec.key));
    model.setEOL(EOL[spec.eol]);
    const report = () => {
      if (this.models.get(spec.key)?.generation !== spec.generation) return;
      this.editor.edited(spec.key, spec.generation, { revision: model.getAlternativeVersionId(), eol: eolOf(model) });
      this.scheduleDraft(spec.key, spec.generation);
      this.refreshConflicts();
    };
    this.models.set(spec.key, { generation: spec.generation, model, listener: model.onDidChangeContent(report) });
    this.editor.loaded(spec.key, spec.generation, { revision: model.getAlternativeVersionId(), eol: eolOf(model) });
  }

  /** 编辑停下 DRAFT_DELAY 毫秒后把缓冲交给草稿（票 51）；之间的强制退出会丢掉这段时间的编辑。 */
  private scheduleDraft(key: string, generation: number) {
    this.drafts.queue(key, () => this.models.get(key)?.generation === generation);
  }

  /** 释放 `modelPlan` 列出的模型；它们都在这里登记过。 */
  private release(key: string) {
    const entry = this.models.get(key)!;
    entry.listener.dispose();
    entry.model.dispose();
    this.models.delete(key);
    this.views.delete(key);
    this.drafts.remove(key);
  }

  private show(view: ReturnType<typeof activeView>) {
    const ed = this.instance!;
    const model = this.modelOf(view.key);
    if (ed.getModel() !== model) this.swap(ed, view.key, model);
    this.readOnly = view.readOnly;
    ed.updateOptions({ ...this.optionsFor(view.key, view.readOnly), ariaLabel: view.ariaLabel });
  }

  /** 把光标移到导航的位置（票 52）；每次导航只执行一次，且只在它的标签显示时。 */
  private reveal(reveal: Reveal | undefined) {
    const target = revealTarget(reveal, this.revealed, this.active);
    if (!target) return;
    this.revealed = target.seq;
    const ed = this.instance!;
    const position = { lineNumber: target.line, column: target.column };
    ed.setPosition(position);
    ed.revealPositionInCenter(position);
    ed.focus();
  }

  private modelOf(key: string) {
    return (this.models.get(key) ?? NONE).model;
  }

  /** 换到另一个标签时保留离开的标签的光标与滚动位置。 */
  private swap(ed: monaco.editor.IStandaloneCodeEditor, key: string, model: monaco.editor.ITextModel | null) {
    this.views.set(this.active, ed.saveViewState());
    ed.setModel(model);
    this.restore(ed, key);
    this.active = key;
    this.onMarkers(readMarkers(model));
  }

  private restore(ed: monaco.editor.IStandaloneCodeEditor, key: string) {
    const view = this.views.get(key);
    if (view) ed.restoreViewState(view);
  }
}

function rangeOf(model: monaco.editor.ITextModel, span: TextSpan) {
  return monaco.Range.fromPositions(model.getPositionAt(span.start), model.getPositionAt(span.end));
}

function conflictDecorations(model: monaco.editor.ITextModel, blocks: ConflictBlock[]) {
  return conflictHighlights(blocks).map((highlight) => ({
    range: rangeOf(model, highlight),
    options: { className: `conflict-${highlight.side}`, hoverMessage: { value: highlight.label } },
  }));
}

function readMarkers(model: monaco.editor.ITextModel | null): Marker[] {
  const markers = model ? monaco.editor.getModelMarkers({ resource: model.uri }) : [];
  return markers.map(markerOf);
}

function markerOf(m: monaco.editor.IMarker): Marker {
  return {
    severity: m.severity,
    message: m.message,
    startLineNumber: m.startLineNumber,
    startColumn: m.startColumn,
    source: m.source,
    code: typeof m.code === 'object' ? m.code.value : m.code,
  };
}
