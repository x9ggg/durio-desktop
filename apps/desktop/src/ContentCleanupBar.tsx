// Run 列表上的「清除…」：内容清理（票 129）与彻底清除（票 130）。宿主预演后在页面内确认，确认后执行。
import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import type { ContentCleanup, RunSelection, TraceErasure } from '@durio/protocol';
import {
  cleanupOutcome,
  confirmContentCleanup,
  confirmTraceErasure,
  copyChoice,
  erasureOutcome,
  skippedRuns,
} from './contentCleanupView.ts';
import { selectionOf, type RunPick } from './runListView.ts';

type Asked =
  | { kind: 'content'; selection: RunSelection; plan: ContentCleanup }
  | { kind: 'erase'; selection: RunSelection; plan: TraceErasure };

export function ContentCleanupBar(props: { workspaceId: string | undefined; pick: RunPick; onCleaned: () => void }) {
  const { workspaceId, pick } = props;
  const [choosing, setChoosing] = useState(false);
  const [asked, setAsked] = useState<Asked>();
  // 应用内副本默认保留；逐份勾选的才删除（评审修复 D-2）。
  const [ticked, setTicked] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ error: boolean; text: string; skipped?: string[] }>();
  const selection = selectionOf(pick);
  if (workspaceId === undefined) return null;

  async function ask(kind: Asked['kind'], selection: RunSelection) {
    setNotice(undefined);
    setChoosing(false);
    setTicked([]);
    try {
      if (kind === 'content') {
        const plan = await invoke<ContentCleanup>('preview_content_cleanup', { workspaceId, selection });
        setAsked({ kind, selection, plan });
      } else {
        const plan = await invoke<TraceErasure>('preview_trace_erasure', { workspaceId, selection });
        setAsked({ kind, selection, plan });
      }
    } catch (error) {
      setNotice({ error: true, text: String(error) });
    }
  }

  async function run(asked: Asked) {
    setBusy(true);
    try {
      if (asked.kind === 'content') {
        const done = await invoke<ContentCleanup>('clean_run_content', {
          workspaceId,
          selection: asked.selection,
          copies: copyChoice(asked.plan, ticked),
        });
        setNotice({ error: false, text: cleanupOutcome(done), skipped: skippedRuns(done.skipped) });
      } else {
        const done = await invoke<TraceErasure>('erase_runs', {
          workspaceId,
          selection: asked.selection,
          copies: copyChoice(asked.plan, ticked),
        });
        setNotice({ error: false, text: erasureOutcome(done), skipped: skippedRuns(done.skipped) });
      }
      props.onCleaned();
    } catch (error) {
      // 内容清理的宿主说明自成一句：普通失败写「内容清理未完成：原因」，账本已落盘而提交失败写「当前清理未完成，意图已记账，
      // 恢复后会补做」（裁定 T3／T3b），界面原样显示。
      const text = asked.kind === 'content' ? String(error) : `彻底清除未完成：${String(error)}`;
      setNotice({ error: true, text });
    }
    setBusy(false);
    setAsked(undefined);
  }

  const confirm =
    asked &&
    (asked.kind === 'content'
      ? confirmContentCleanup(asked.plan, asked.selection.kind)
      : confirmTraceErasure(asked.plan, asked.selection.kind));
  const copies = asked?.plan.copies ?? [];
  return (
    <div className="mt-2 flex flex-col gap-2 text-xs text-body">
      {selection && !asked && !choosing && (
        <button
          type="button"
          onClick={() => setChoosing(true)}
          className="self-start rounded-md border border-line px-2 py-0.5"
        >
          清除…
        </button>
      )}
      {selection && !asked && choosing && (
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => void ask('content', selection)}
            className="rounded-md border border-line px-2 py-0.5"
          >
            内容清理：删内容、留骨架和用量
          </button>
          <button
            type="button"
            onClick={() => void ask('erase', selection)}
            className="rounded-md border border-line px-2 py-0.5"
          >
            彻底清除：连同用量与改动批次一起删除
          </button>
          <button
            type="button"
            onClick={() => setChoosing(false)}
            className="rounded-md border border-line px-2 py-0.5"
          >
            取消
          </button>
        </div>
      )}
      {asked && confirm && (
        <div
          role="dialog"
          aria-label={asked.kind === 'content' ? '确认内容清理' : '确认彻底清除'}
          className="rounded-md border border-line bg-base p-3"
        >
          <p className="font-medium text-primary">{confirm.title}</p>
          <ul className="mt-1 list-disc pl-4">
            {confirm.lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <SkippedList skipped={confirm.skipped} />
          {copies.map((copy) => (
            <label key={copy.path} className="mt-2 flex items-center gap-1">
              <input
                type="checkbox"
                checked={ticked.includes(copy.path)}
                onChange={(e) =>
                  setTicked(e.target.checked ? [...ticked, copy.path] : ticked.filter((p) => p !== copy.path))
                }
              />
              删除整份副本 {copy.path}
            </label>
          ))}
          <div className="mt-2 flex gap-2">
            <button
              type="button"
              disabled={!confirm.canConfirm || busy}
              onClick={() => void run(asked)}
              className="rounded-md border border-line px-2 py-0.5 disabled:opacity-50"
            >
              {asked.kind === 'content' ? '确认清理' : '确认彻底清除'}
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
      {notice?.skipped && <SkippedList skipped={notice.skipped} />}
    </div>
  );
}

/** 跳过（或整次拒绝）的每个 Run 与原因、出路（评审修复 S-2／D-3）：多于 5 个时折叠，展开可看全部。 */
function SkippedList({ skipped }: { skipped: string[] }) {
  if (skipped.length === 0) return null;
  const items = (
    <ul className="mt-1 list-disc pl-4">
      {skipped.map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  );
  if (skipped.length <= 5) return items;
  return (
    <details className="mt-1">
      <summary>跳过 {skipped.length} 个 Run（展开查看每个的原因）</summary>
      {items}
    </details>
  );
}
