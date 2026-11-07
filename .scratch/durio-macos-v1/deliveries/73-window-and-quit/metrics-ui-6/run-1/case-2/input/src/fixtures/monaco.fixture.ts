// Node 接线测试的外部 Monaco 替身：保留真实 Binding、控制器和模型规划。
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
const instance = {
  updateOptions(options: { readOnly?: boolean }) {
    if (options.readOnly !== undefined) readOnlyChanges.push(options.readOnly);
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

export const monaco = {
  KeyMod: { CtrlCmd: 1 },
  KeyCode: { KeyS: 1 },
  Uri: { file: (key: string) => key },
  languages: { getLanguages: () => [] },
  editor: {
    EndOfLineSequence: { LF: 1, CRLF: 2 },
    create: () => instance,
    createModel(text: string, language: string, uri: string) {
      const model = new TextModel(text, uri, language);
      made.push(model);
      return model;
    },
    onDidChangeMarkers: () => ({ dispose() {} }),
    getModelMarkers: () => [],
  },
};
