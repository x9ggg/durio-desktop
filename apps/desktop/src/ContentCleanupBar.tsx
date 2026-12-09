// Run 列表上的「清除…」：内容清理（票 129）与彻底清除（票 130）。宿主预演后在 #179 Dialog 内确认，确认后执行。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ContentCleanup, TraceErasure } from '@durio/protocol';
import {
  confirmContentCleanup,
  confirmTraceErasure,
  followCleanupBar,
  type AskedCleanup,
  type CleanupBarState,
} from './contentCleanupView.ts';
import { runScopeArgs, runScopeKey, selectionOf, type RunPick } from './runListView.ts';
import { Button, Dialog, Notice } from './ui/index.ts';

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

  return (
    <div className="du-trace-cleanup" hidden={!selection && !asked && !notice}>
      {selection && !asked && !choosing && (
        <div className="du-trace-cleanup-row">
          <Button size="sm" icon="trash" onClick={() => bar.openChoices()}>
            清除…
          </Button>
        </div>
      )}
      {selection && !asked && choosing && (
        <div className="du-trace-cleanup-row">
          <Button size="sm" onClick={() => void bar.ask('content', selection)}>
            内容清理：删内容、留骨架和用量
          </Button>
          <Button size="sm" variant="danger" onClick={() => void bar.ask('erase', selection)}>
            彻底清除：连同用量与改动批次一起删除
          </Button>
          <Button size="sm" variant="ghost" onClick={() => bar.closeChoices()}>
            取消
          </Button>
        </div>
      )}
      <CleanupConfirmDialog
        asked={asked}
        ticked={ticked}
        busy={busy}
        onClose={() => {
          if (!busy) bar.cancelAsked();
        }}
        onCancel={() => bar.cancelAsked()}
        onConfirm={(snapshot) => void bar.confirm(snapshot)}
        onToggleCopy={(path, checked) => bar.toggleCopy(path, checked)}
      />
      {notice && (
        <Notice tone={notice.error ? 'err' : 'info'} flat className="du-trace-notice">
          <p>{notice.text}</p>
          {notice.skipped && <SkippedList skipped={notice.skipped} />}
        </Notice>
      )}
    </div>
  );
}

function CleanupConfirmDialog({
  asked,
  ticked,
  busy,
  onClose,
  onCancel,
  onConfirm,
  onToggleCopy,
}: {
  asked: AskedCleanup | undefined;
  ticked: string[];
  busy: boolean;
  onClose: () => void;
  onCancel: () => void;
  onConfirm: (snapshot: AskedCleanup) => void;
  onToggleCopy: (path: string, checked: boolean) => void;
}) {
  const confirm =
    asked &&
    (asked.kind === 'content'
      ? confirmContentCleanup(asked.plan, asked.selection.kind)
      : confirmTraceErasure(asked.plan, asked.selection.kind));
  const copies = asked?.plan.copies ?? [];
  const open = Boolean(asked && confirm);

  return (
    <Dialog
      open={open}
      title={confirm?.title ?? ''}
      role="alertdialog"
      danger={asked?.kind === 'erase'}
      onClose={onClose}
      footer={
        asked && confirm ? (
          <>
            <Button variant="ghost" disabled={busy} onClick={onCancel}>
              取消
            </Button>
            <Button
              variant={asked.kind === 'erase' ? 'danger' : 'primary'}
              disabled={!confirm.canConfirm || busy}
              onClick={() => onConfirm(asked)}
            >
              {asked.kind === 'content' ? '确认清理' : '确认彻底清除'}
            </Button>
          </>
        ) : null
      }
    >
      {asked && confirm && (
        <>
          {!confirm.canConfirm && (
            <Notice tone="warn" flat className="du-trace-notice">
              当前选择无法执行清理，请先查看下方原因与跳过项。
            </Notice>
          )}
          <ul className="du-trace-dialog-list">
            {confirm.lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <SkippedList skipped={confirm.skipped} />
          {copies.length > 0 && (
            <div className="du-trace-dialog-copies">
              {copies.map((copy) => (
                <label key={copy.path} className="du-trace-dialog-copy">
                  <input
                    type="checkbox"
                    checked={ticked.includes(copy.path)}
                    onChange={(e) => onToggleCopy(copy.path, e.target.checked)}
                  />
                  <span>删除整份副本 {copy.path}</span>
                </label>
              ))}
            </div>
          )}
        </>
      )}
    </Dialog>
  );
}

/** 跳过（或整次拒绝）的每个 Run 与原因、出路（评审修复 S-2／D-3）：多于 5 个时折叠，展开可看全部。 */
function SkippedList({ skipped }: { skipped: string[] }) {
  if (skipped.length === 0) return null;
  const items = (
    <ul className="du-trace-dialog-list">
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
