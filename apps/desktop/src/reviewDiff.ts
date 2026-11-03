// 审阅用的 Inline Diff（票 62、票 22「内联 diff」）：原始一侧是批次基线，修改一侧是磁盘现在，两侧都只读。
// 不提供逐 hunk 的还原或接受：hunk 只用于在改动处之间导航，接受针对整个文件。
import { monaco } from './monaco.ts';

let mounted = 0;

export type InlineDiff = { next: () => void; previous: () => void; dispose: () => void };

/** 没有逐行比较时（一侧不是文本）：没有可导航的改动处。 */
export const NO_DIFF: InlineDiff = { next: () => {}, previous: () => {}, dispose: () => {} };

/** 两侧都是文本时在 `container` 里挂载只读的 Inline Diff；否则不挂载，返回 [`NO_DIFF`]。 */
export function mountInlineDiff(
  container: HTMLElement,
  pane: { title: string; text: { original: string; modified: string } | undefined },
): InlineDiff {
  if (!pane.text) return NO_DIFF;
  const { title: path, text } = pane;
  const id = ++mounted;
  // 语言按扩展名推断；每次挂载用自己的 URI，不与编辑器标签的模型冲突。
  const model = (side: string, value: string) =>
    monaco.editor.createModel(
      value,
      undefined,
      monaco.Uri.from({ scheme: 'durio-review', path: `/${id}/${side}/${path}` }),
    );
  const original = model('baseline', text.original);
  const modified = model('disk', text.modified);
  const diff = monaco.editor.createDiffEditor(container, {
    automaticLayout: true,
    readOnly: true,
    originalEditable: false,
    renderSideBySide: false,
    renderMarginRevertIcon: false,
    renderGutterMenu: false,
    minimap: { enabled: false },
    fontSize: 13,
  });
  diff.setModel({ original, modified });
  return {
    next: () => diff.goToDiff('next'),
    previous: () => diff.goToDiff('previous'),
    dispose: () => {
      diff.dispose();
      original.dispose();
      modified.dispose();
    },
  };
}
