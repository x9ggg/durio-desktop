// Run 列表上的「清除…」：内容清理（票 129）与彻底清除（票 130）。宿主预演后在页面内确认，确认后执行。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ContentCleanup, TraceErasure } from '@durio/protocol';
import {
  confirmContentCleanup,
  confirmTraceErasure,
  followCleanupBar,
  type CleanupBarState,
} from './contentCleanupView.ts';
import { runScopeArgs, runScopeKey, selectionOf, type RunPick } from './runListView.ts';

export function ContentCleanupBar(props: {
  projectId?: string | null;
  workspaceId?: string | null;
  pick: RunPick;
  onCleaned: () => void;
}) {
  const { projectId = null, workspaceId = null, pick, onCleaned } = props;
  const scopeKey = runScopeKey({ projectId, workspaceId });
  const onCleanedRef = useRef(onCleaned);
  onCleanedRef.current = onCleaned;
  const [state, setState] = useState<CleanupBarState>({
    workspaceId: scopeKey,
    choosing: false,
    asked: undefined,
    ticked: [],
    busy: false,
    notice: undefined,
  });
  const bar = useMemo(
    () =>
      followCleanupBar(
        {
          previewContent: (scope, selection) =>
            invoke<ContentCleanup>('preview_content_cleanup', { ...runScopeArgs(scope), selection }),
          previewErasure: (scope, selection) =>
            invoke<TraceErasure>('preview_trace_erasure', { ...runScopeArgs(scope), selection }),
          cleanContent: (scope, selection, copies) =>
            invoke<ContentCleanup>('clean_run_content', { ...runScopeArgs(scope), selection, copies }),
          eraseRuns: (scope, selection, copies) =>
            invoke<TraceErasure>('erase_runs', { ...runScopeArgs(scope), selection, copies }),
        },
        setState,
        () => onCleanedRef.current(),
      ),
    [],
  );
  useEffect(() => {
    bar.attach(scopeKey);
    return () => bar.cancel();
  }, [bar, scopeKey]);

  const selection = selectionOf(pick);
  if (scopeKey === undefined) return null;

  // 即使在 effect 重置之前，跨作用域切帧时也绝不展示上一个作用域的确认框或提示。
  const sameScope = state.workspaceId === scopeKey;
  const choosing = sameScope && state.choosing;
  const asked = sameScope && state.asked?.workspaceId === scopeKey ? state.asked : undefined;
  // 应用内副本默认保留；逐份勾选的才删除（评审修复 D-2）。
  const ticked = sameScope ? state.ticked : [];
  const busy = sameScope && state.busy;
  const notice = sameScope ? state.notice : undefined;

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
          onClick={() => bar.openChoices()}
          className="self-start rounded-md border border-line px-2 py-0.5"
        >
          清除…
        </button>
      )}
      {selection && !asked && choosing && (
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => void bar.ask('content', selection)}
            className="rounded-md border border-line px-2 py-0.5"
          >
            内容清理：删内容、留骨架和用量
          </button>
          <button
            type="button"
            onClick={() => void bar.ask('erase', selection)}
            className="rounded-md border border-line px-2 py-0.5"
          >
            彻底清除：连同用量与改动批次一起删除
          </button>
          <button
            type="button"
            onClick={() => bar.closeChoices()}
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
                onChange={(e) => bar.toggleCopy(copy.path, e.target.checked)}
              />
              删除整份副本 {copy.path}
            </label>
          ))}
          <div className="mt-2 flex gap-2">
            <button
              type="button"
              disabled={!confirm.canConfirm || busy}
              onClick={() => void bar.confirm(asked)}
              className="rounded-md border border-line px-2 py-0.5 disabled:opacity-50"
            >
              {asked.kind === 'content' ? '确认清理' : '确认彻底清除'}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => bar.cancelAsked()}
              className="rounded-md border border-line px-2 py-0.5 disabled:opacity-50"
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
