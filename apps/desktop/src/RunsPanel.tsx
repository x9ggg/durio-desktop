// 共享基础展示原语（Facts、SendGate、Buffers）。
// 对话主流与悬浮 RunBar／Composer 归属 `apps/desktop/src/chat/`，独立追踪视图与清理导出归属 `apps/desktop/src/trace/`。
import { Fragment } from 'react';
import { sendGateView, type Editor, type EditorState, type GatePurpose } from './editorView.ts';
import type { MonacoBinding } from './monacoBinding.ts';

/** 发送任务前的未保存门控所需的编辑器（票 51）。 */
export type Buffers = { state: EditorState; editor: Editor; binding: MonacoBinding };

/** 未保存门控：未保存文件清单与三选（保存／另存／只用磁盘版），以及取消（票 51）；票 97 的切换分支沿用。 */
export function SendGate({
  buffers,
  choose,
  purpose,
}: {
  buffers: Buffers;
  choose: (c: 'save' | 'diskOnly' | 'cancel') => void;
  purpose?: GatePurpose;
}) {
  const view = sendGateView(buffers.state, purpose);
  if (!view) return null;
  const button = 'rounded-md border border-line px-2 py-1 text-xs';
  return (
    <div
      role="alertdialog"
      aria-label="未保存的文件"
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-sm"
    >
      <p className="text-primary">{view.text}</p>
      <ul className="flex flex-col gap-1 font-mono text-xs">
        {view.files.map((f) => (
          <li key={f.key} className="flex items-center gap-2">
            <span className="break-all">{f.name}</span>
            <button type="button" onClick={() => void buffers.editor.gateSaveAs(f.key)} className={button}>
              另存为…
            </button>
          </li>
        ))}
      </ul>
      <p className="text-err empty:hidden">{view.problem}</p>
      <div className="flex flex-wrap justify-end gap-2">
        <button type="button" onClick={() => choose('cancel')} className={button}>
          {view.choices.cancel}
        </button>
        <button type="button" onClick={() => choose('diskOnly')} className={button}>
          {view.choices.diskOnly}
        </button>
        <button type="button" onClick={() => choose('save')} className={button}>
          {view.choices.save}
        </button>
      </div>
    </div>
  );
}

export function Facts({ facts }: { facts: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
      {facts.map(([term, value]) => (
        <Fragment key={term}>
          <dt>{term}</dt>
          <dd className="break-keep [overflow-wrap:anywhere]">{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}
