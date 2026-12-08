// 共享基础展示原语（Facts、SendGate、Buffers）。
// 对话主流与悬浮 RunBar／Composer 归属 `apps/desktop/src/chat/`，独立追踪视图与清理导出归属 `apps/desktop/src/trace/`。
import { sendGateView, type Editor, type EditorState, type GatePurpose } from './editorView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import { Button, Icon, KeyValueGrid } from './ui/index.ts';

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
  return (
    <div role="alertdialog" aria-label="未保存的文件" className="du-notice du-notice-warn">
      <span className="du-notice-ic">
        <Icon name="alert" size={16} />
      </span>
      <div className="du-notice-t flex flex-col gap-2">
        <p className="du-notice-h m-0">{view.text}</p>
        <ul className="m-0 flex list-none flex-col gap-1 p-0 font-mono text-xs">
          {view.files.map((f) => (
            <li key={f.key} className="flex items-center gap-2">
              <span className="break-all">{f.name}</span>
              <Button size="sm" variant="ghost" onClick={() => void buffers.editor.gateSaveAs(f.key)}>
                另存为…
              </Button>
            </li>
          ))}
        </ul>
        <p className="m-0 text-err empty:hidden">{view.problem}</p>
        <div className="flex flex-wrap justify-end gap-2">
          <Button size="sm" variant="ghost" onClick={() => choose('cancel')}>
            {view.choices.cancel}
          </Button>
          <Button size="sm" onClick={() => choose('diskOnly')}>
            {view.choices.diskOnly}
          </Button>
          <Button size="sm" variant="primary" onClick={() => choose('save')}>
            {view.choices.save}
          </Button>
        </div>
      </div>
    </div>
  );
}

export function Facts({ facts }: { facts: readonly (readonly [string, string])[] }) {
  return <KeyValueGrid entries={facts} />;
}
