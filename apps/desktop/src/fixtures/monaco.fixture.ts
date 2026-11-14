// Node 接线测试的外部 Monaco 替身：保留真实 Binding、控制器和模型规划。
import type { Uri, languages } from 'monaco-editor';
import type { WorkspaceEdits } from '../editorBulkEdits.ts';

export class TextModel {
  private history: Array<{ text: string; revision: number }> = [];
  private revision = 1;
  private eol = '\n';
  private report = () => {};
  disposed = false;
  private text: string;
  readonly uri: string;
  private language: string;
  constructor(text: string, uri: string, language: string) {
    this.text = text;
    this.uri = uri;
    this.language = language;
  }
  getValue() {
    return this.text;
  }
  getEOL() {
    return this.eol;
  }
  getAlternativeVersionId() {
    return this.revision;
  }
  getVersionId() {
    return this.revision;
  }
  getLanguageId() {
    return this.language;
  }
  getValueInRange() {
    return this.text;
  }
  setEOL(eol: number) {
    this.eol = eol === 1 ? '\n' : '\r\n';
  }
  pushEOL(eol: number) {
    this.setEOL(eol);
    this.revision++;
    this.report();
  }
  onDidChangeContent(report: () => void) {
    this.report = report;
    return { dispose() {} };
  }
  edit(text: string, revision = 2) {
    this.text = text;
    this.revision = revision;
    this.report();
  }
  getPositionAt(offset: number) {
    const lines = this.text.slice(0, offset).split('\n');
    return { lineNumber: lines.length, column: lines.at(-1)!.length + 1 };
  }
  getOffsetAt(position: { lineNumber: number; column: number }) {
    return (
      this.text
        .split('\n')
        .slice(0, position.lineNumber - 1)
        .reduce((sum, line) => sum + line.length + 1, 0) +
      position.column -
      1
    );
  }
  pushStackElement() {}
  pushEditOperations(
    _selections: unknown,
    edits: Array<{
      range: { startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number };
      text: string;
    }>,
  ) {
    this.history.push({ text: this.text, revision: this.revision });
    for (const edit of edits) {
      const start = this.getOffsetAt({ lineNumber: edit.range.startLineNumber, column: edit.range.startColumn });
      const end = this.getOffsetAt({ lineNumber: edit.range.endLineNumber, column: edit.range.endColumn });
      this.edit(this.text.slice(0, start) + edit.text + this.text.slice(end), this.revision + 1);
    }
  }
  undo() {
    const before = this.history.pop();
    if (before) this.edit(before.text, before.revision);
  }
  dispose() {
    this.disposed = true;
  }
}

export const made: TextModel[] = [];
export const readOnlyChanges: boolean[] = [];
let shown: TextModel | null = null;
let readOnly = false;
let position = { lineNumber: 1, column: 1 };
export const cursorPosition = () => position;

export function typeInEditor(text: string, revision: number) {
  if (!readOnly) shown?.edit(text, revision);
}

const instance = {
  updateOptions(options: { readOnly?: boolean }) {
    if (options.readOnly === undefined) return;
    readOnly = options.readOnly;
    readOnlyChanges.push(readOnly);
  },
  addCommand() {},
  createDecorationsCollection() {
    return { set() {}, clear() {} };
  },
  getPosition() {
    return position;
  },
  setPosition(next: typeof position) {
    position = next;
  },
  revealPositionInCenter() {},
  focus() {},
  saveViewState() {
    return null;
  },
  restoreViewState() {},
  setModel(model: TextModel | null) {
    shown = model;
  },
  getModel() {
    return shown;
  },
  getSelection() {
    return { startLineNumber: 1, endLineNumber: 1, endColumn: 2, isEmpty: () => false };
  },
  dispose() {},
};

const comparison = {
  modified: null as TextModel | null,
  readOnly: false,
  setModel({ modified }: { modified: TextModel }) {
    this.modified = modified;
  },
  updateOptions({ readOnly }: { readOnly: boolean }) {
    this.readOnly = readOnly;
  },
  dispose() {
    this.modified = null;
  },
};

const editService: WorkspaceEdits = {
  async apply(input) {
    const edits = Array.isArray(input) ? input : input.edits;
    for (const edit of edits) {
      if (!('textEdit' in edit)) continue;
      const model = monaco.editor.getModel(edit.resource.fsPath);
      if (!model) throw new Error('fixture: model not found');
      model.edit(edit.textEdit.text, model.getVersionId() + 1);
    }
    return { isApplied: true, ariaSummary: 'edited' };
  },
};

export const workspaceEdits = () => editService;

export function textEdit(target: string, text: string): languages.IWorkspaceTextEdit {
  const resource: Uri = {
    scheme: 'file',
    authority: '',
    path: target,
    query: '',
    fragment: '',
    fsPath: target,
    with() {
      throw new Error('fixture: unexpected URI change');
    },
    toString: () => `file://${target}`,
    toJSON: () => ({ scheme: 'file', path: target }),
  };
  return {
    resource,
    versionId: undefined,
    textEdit: {
      text,
      range: {
        startLineNumber: 1,
        startColumn: 1,
        endLineNumber: 1,
        endColumn: 1,
      },
    },
  };
}

export function typeInComparison(text: string, revision: number) {
  if (!comparison.readOnly) comparison.modified?.edit(text, revision);
}

export const monaco = {
  Range: {
    fromPositions(start: typeof position, end: typeof position) {
      return {
        startLineNumber: start.lineNumber,
        startColumn: start.column,
        endLineNumber: end.lineNumber,
        endColumn: end.column,
      };
    },
  },
  KeyMod: { CtrlCmd: 1 },
  KeyCode: { KeyS: 1 },
  Uri: { file: (key: string) => key },
  languages: { getLanguages: () => [] },
  editor: {
    EndOfLineSequence: { LF: 1, CRLF: 2 },
    create: () => instance,
    getModel(uri: string | { fsPath: string }) {
      const key = typeof uri === 'string' ? uri : uri.fsPath;
      return made.findLast((model) => model.uri === key && !model.disposed) ?? null;
    },
    createDiffEditor(_container: unknown, { readOnly }: { readOnly: boolean }) {
      comparison.readOnly = readOnly;
      return comparison;
    },
    createModel(text: string, language: string, uri: string) {
      const model = new TextModel(text, uri, language);
      made.push(model);
      return model;
    },
    onDidChangeMarkers: () => ({ dispose() {} }),
    getModelMarkers: () => [],
  },
};
