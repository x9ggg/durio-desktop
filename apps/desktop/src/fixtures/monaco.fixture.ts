// Node 接线测试的外部 Monaco 替身：保留真实 Binding、控制器和模型规划。
import type { Uri, languages } from 'monaco-editor';
import type { WorkspaceEdits } from '../editorBulkEdits.ts';

export class TextModel {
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
  dispose() {
    this.disposed = true;
  }
}

export const made: TextModel[] = [];
export const readOnlyChanges: boolean[] = [];
let shown: TextModel | null = null;
let readOnly = false;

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
