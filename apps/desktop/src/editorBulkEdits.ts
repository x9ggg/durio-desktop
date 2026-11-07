// Monaco 的 Rename Symbol、代码动作等在计算后直接交给批量编辑服务，绕过各编辑面的 readOnly。
import type { CancellationToken, editor, languages, Uri } from 'monaco-editor';
import type { Editor } from './editorView.ts';

type Edits = languages.WorkspaceEdit | languages.WorkspaceEdit['edits'];
type EditResult = { isApplied: boolean; ariaSummary: string };

export type WorkspaceEdits = {
  apply(edits: Edits, options?: { token?: CancellationToken }): Promise<EditResult>;
};

/** 约束整次多文件编辑。保留 Monaco 原来的应用和撤销逻辑，等待后重验原来的模型和版本。 */
export function protectBulkEdits(
  control: Editor,
  service: WorkspaceEdits,
  getModel: (uri: Uri) => editor.ITextModel | null,
) {
  const apply = service.apply;
  service.apply = async (edits, options) => {
    const resources = textResources(edits);
    const models = resources.map((uri) => observeModel(uri, getModel(uri)));
    const targets = new Set(resources.map((uri) => uri.fsPath));
    return control.afterWriteProtection(targets, (waited) => {
      if (waited && options?.token?.isCancellationRequested) return { isApplied: false, ariaSummary: '' };
      if (waited && models.some((before) => changedModel(before, getModel(before.uri)))) {
        throw new Error('等待 durio 写入期间模型已变化，请重新执行这次编辑。');
      }
      return apply.call(service, edits, options);
    });
  };
  return () => {
    service.apply = apply;
  };
}

function textResources(input: Edits): Uri[] {
  const edits = Array.isArray(input) ? input : input.edits;
  return edits.flatMap((edit) => ('textEdit' in edit && edit.resource.scheme === 'file' ? [edit.resource] : []));
}

function observeModel(uri: Uri, model: editor.ITextModel | null) {
  return { uri, model, version: model?.getVersionId() };
}

function changedModel(before: ReturnType<typeof observeModel>, model: editor.ITextModel | null) {
  return before.model !== model || before.version !== model?.getVersionId();
}
