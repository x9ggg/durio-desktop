// Run 列表上的「清除…」（票 129）：宿主预演后在页面内确认，确认后清理所选 Run 的内容。
import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import type { ContentCleanup, RunSelection } from '@durio/protocol';
import { cleanupOutcome, confirmContentCleanup } from './contentCleanupView.ts';
import { selectionOf, type RunPick } from './runListView.ts';

type Asked = { selection: RunSelection; plan: ContentCleanup };

export function ContentCleanupBar(props: { workspaceId: string | undefined; pick: RunPick; onCleaned: () => void }) {
  const { workspaceId, pick } = props;
  const [asked, setAsked] = useState<Asked>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ error: boolean; text: string }>();
  const selection = selectionOf(pick);
  if (workspaceId === undefined) return null;

  async function ask(selection: RunSelection) {
    setNotice(undefined);
    try {
      const plan = await invoke<ContentCleanup>('preview_content_cleanup', { workspaceId, selection });
      setAsked({ selection, plan });
    } catch (error) {
      setNotice({ error: true, text: String(error) });
    }
  }

  async function clean({ selection }: Asked) {
    setBusy(true);
    try {
      const done = await invoke<ContentCleanup>('clean_run_content', { workspaceId, selection });
      setNotice({ error: false, text: cleanupOutcome(done) });
      props.onCleaned();
    } catch (error) {
      setNotice({ error: true, text: `内容清理未完成：${String(error)}` });
    }
    setBusy(false);
    setAsked(undefined);
  }

  const confirm = asked && confirmContentCleanup(asked.plan, asked.selection.kind);
  return (
    <div className="mt-2 flex flex-col gap-2 text-xs text-body">
      {selection && !asked && (
        <button
          type="button"
          onClick={() => void ask(selection)}
          className="self-start rounded-md border border-line px-2 py-0.5"
        >
          清除…
        </button>
      )}
      {asked && confirm && (
        <div role="dialog" aria-label="确认内容清理" className="rounded-md border border-line bg-base p-3">
          <p className="font-medium text-primary">{confirm.title}</p>
          <ul className="mt-1 list-disc pl-4">
            {confirm.lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <div className="mt-2 flex gap-2">
            <button
              type="button"
              disabled={!confirm.canConfirm || busy}
              onClick={() => void clean(asked)}
              className="rounded-md border border-line px-2 py-0.5 disabled:opacity-50"
            >
              确认清理
            </button>
            <button
              type="button"
              onClick={() => setAsked(undefined)}
              className="rounded-md border border-line px-2 py-0.5"
            >
              取消
            </button>
          </div>
        </div>
      )}
      {notice && <p className={notice.error ? 'text-err' : 'text-muted'}>{notice.text}</p>}
    </div>
  );
}
