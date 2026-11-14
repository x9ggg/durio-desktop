// 改动审阅（票 62）：当前 Workspace 的 Change Batch 按批次倒序列出改动，逐文件或整批接受「磁盘现在」的版本，
// 查看批次基线对磁盘现在的 Inline Diff；逐文件或整批拒绝即按检查点恢复（票 63）。展示的一切都经宿主读回；
// 判断都在 reviewView／restoreView 的纯函数里。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_RUN_CHANGED,
  type AcceptChanges,
  type AcceptOutcome,
  type BatchReview,
  type FileDiff,
  type RestoreChanges,
  type RestoreOutcome,
  type RestoreGitCheck,
  type WorkspaceView,
} from '@durio/protocol';
import { mountInlineDiff, NO_DIFF, type InlineDiff } from './reviewDiff.ts';
import {
  acceptNotice,
  batchCard,
  diffPane,
  emptyLine,
  REVIEW_NOTE,
  type DiffPane,
  type FileRow,
} from './reviewView.ts';
import {
  NO_RESTORE,
  restoreAll,
  restoreFile,
  restoreHistory,
  restoreNotice,
  type RestoreNotice,
} from './restoreView.ts';
import { Facts } from './RunsPanel.tsx';
import { composerTarget, DOT, latestOnly } from './runView.ts';
import { noticeView, type Notice } from './workspaceView.ts';
import { restorePrecheckFlow } from './restoreGitView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

/** 当前 Workspace 的可审阅批次；Run 变化、文件变化与回到窗口时重新读取。 */
function useReviews(workspaceId: string | undefined, onError: (e: unknown) => void) {
  const [batches, setBatches] = useState<BatchReview[]>([]);
  const read = useMemo(() => latestOnly<BatchReview[]>(), []);
  const refresh = useCallback(() => {
    if (!workspaceId) return setBatches([]);
    void read(() => invoke<BatchReview[]>('review_batches', { workspaceId }), setBatches).catch(onError);
  }, [read, workspaceId, onError]);
  useEffect(() => {
    const subscriptions = [listen(EVENT_RUN_CHANGED, refresh), listen(EVENT_FILE_WATCH, refresh)];
    window.addEventListener('focus', refresh);
    refresh();
    return () => {
      subscriptions.forEach((s) => void s.then((unlisten) => unlisten()));
      window.removeEventListener('focus', refresh);
    };
  }, [refresh]);
  return { batches, refresh };
}

export function ReviewPanel({ workspace }: { workspace: WorkspaceView | null | undefined }) {
  const [notice, setNotice] = useState<Notice>();
  const [diff, setDiff] = useState<DiffPane>();
  const [restored, setRestored] = useState<RestoreNotice>(NO_RESTORE);
  const [precheckText, setPrecheckText] = useState<string>();
  const workspaceId = composerTarget(workspace).id;
  const failed = useCallback((e: unknown) => setNotice({ tone: 'err', text: String(e) }), []);
  const { batches, refresh } = useReviews(composerTarget(workspace).id, failed);
  const open = (batch: BatchReview, path: string) =>
    void invoke<FileDiff>('review_diff', { batchId: batch.batchId, path }).then(
      (read) => setDiff(diffPane(read, batch.baselineId)),
      failed,
    );
  const accept = (request: AcceptChanges) =>
    void invoke<AcceptOutcome>('accept_changes', { request }).then((outcome) => {
      setNotice(acceptNotice(outcome));
      setDiff(undefined);
      refresh();
    }, failed);
  const performRestore = useCallback(
    (request: RestoreChanges) =>
      void invoke<RestoreOutcome>('restore_changes', { request }).then((outcome) => {
        setRestored(restoreNotice(outcome));
        setNotice(undefined);
        setDiff(undefined);
        refresh();
      }, failed),
    [refresh, failed],
  );
  const precheck = useMemo(
    () =>
      restorePrecheckFlow(
        {
          precheck: (batchId) => invoke<RestoreGitCheck>('restore_precheck', { batchId }),
          restore: performRestore,
        },
        setPrecheckText,
      ),
    [performRestore],
  );
  useEffect(() => precheck.cancel, [precheck, workspaceId]);
  const restore = (request: RestoreChanges) => void precheck.request(request).catch(failed);
  const merge = (batchId: string, path: string) => {
    const batch = batches.find((b) => b.batchId === batchId);
    if (batch) open(batch, path);
  };
  const shown = noticeView(notice);

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-1 text-[15px] font-semibold text-primary">改动审阅</h2>
      <p className="text-xs text-muted">{REVIEW_NOTE}</p>
      <p role="status" className={`mt-2 text-sm break-all empty:hidden ${shown.className}`}>
        {shown.text}
      </p>
      <RestoreNoticeView notice={restored} restore={restore} merge={merge} />
      <RestoreGitPrecheckView text={precheckText} cancel={precheck.cancel} proceed={precheck.continue} />
      <DiffView pane={diff} accept={accept} close={() => setDiff(undefined)} />
      <p className="mt-2 text-sm text-muted empty:hidden">{emptyLine(batches)}</p>
      <div className="mt-3 flex flex-col gap-3">
        {batches.map((batch) => (
          <BatchCardView key={batch.batchId} batch={batch} open={open} accept={accept} restore={restore} />
        ))}
      </div>
    </section>
  );
}

function RestoreGitPrecheckView(props: { text: string | undefined; cancel: () => void; proceed: () => void }) {
  if (!props.text) return null;
  return (
    <div role="status" className="mt-2 rounded-md border border-line p-3 text-xs">
      <p className="text-body">{props.text}</p>
      <div className="mt-2 flex gap-2">
        <button type="button" className={BUTTON} onClick={props.cancel}>
          取消
        </button>
        <button type="button" className={BUTTON} onClick={props.proceed}>
          继续恢复
        </button>
      </div>
    </div>
  );
}

/** 恢复的真实结局：逐项列出；整批暂缓时可以明确选择只恢复无冲突项，或打开冲突文件的 Diff 手动合并。 */
function RestoreNoticeView(props: {
  notice: RestoreNotice;
  restore: (request: RestoreChanges) => void;
  merge: (batchId: string, path: string) => void;
}) {
  const { notice } = props;
  return (
    <div
      role="status"
      hidden={notice === NO_RESTORE}
      className="mt-2 flex flex-col gap-1 rounded-md border border-line p-3 text-xs"
    >
      <p className={`text-sm ${REVIEW_COLOR[notice.tone]}`}>{notice.text}</p>
      <ul className="font-mono break-all text-body">
        {notice.items.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
      <div className="flex flex-wrap gap-2 empty:hidden">
        <button
          type="button"
          hidden={!notice.cleanOnly}
          onClick={() => props.restore(notice.cleanOnly!)}
          className={BUTTON}
        >
          只恢复无冲突项
        </button>
        {notice.merge.map((path) => (
          <button key={path} type="button" onClick={() => props.merge(notice.batchId!, path)} className={BUTTON}>
            打开 Diff 手动合并：{path}
          </button>
        ))}
      </div>
    </div>
  );
}

function BatchCardView(props: {
  batch: BatchReview;
  open: (batch: BatchReview, path: string) => void;
  accept: (request: AcceptChanges) => void;
  restore: (request: RestoreChanges) => void;
}) {
  const card = batchCard(props.batch);
  const rejectAll = restoreAll(props.batch);
  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <div className="flex flex-wrap items-center gap-2">
        <span className={`size-2 rounded-full ${DOT[card.status.tone]}`} />
        <p className="font-medium text-primary">{card.title}</p>
        <p className="text-body">{card.status.label}</p>
        <span className="ml-auto flex flex-wrap gap-2">
          <button
            type="button"
            disabled={!card.acceptAll}
            onClick={() => props.accept(card.acceptAll!)}
            className={BUTTON}
          >
            整批接受
          </button>
          <button type="button" disabled={!rejectAll} onClick={() => props.restore(rejectAll!)} className={BUTTON}>
            整批拒绝（恢复）
          </button>
        </span>
      </div>
      <Facts facts={[...card.facts, ...restoreHistory(props.batch)]} />
      <ul className="mt-2 flex flex-col gap-2">
        {card.files.map((row) => (
          <FileRowView
            key={row.path}
            row={row}
            open={() => props.open(props.batch, row.path)}
            accept={props.accept}
            reject={restoreFile(props.batch, row.path)}
            restore={props.restore}
          />
        ))}
      </ul>
    </div>
  );
}

const REVIEW_COLOR = { ok: 'text-ok', err: 'text-err', active: 'text-active' } as const;

function FileRowView(props: {
  row: FileRow;
  open: () => void;
  accept: (request: AcceptChanges) => void;
  reject: RestoreChanges | undefined;
  restore: (request: RestoreChanges) => void;
}) {
  const { row, reject } = props;
  return (
    <li className="rounded bg-base px-2 py-1.5">
      <p className="flex flex-wrap items-center gap-2">
        <span className="font-mono break-all text-primary">{row.path}</span>
        <span className="break-all text-body">{row.change}</span>
        {row.sources.map((source) => (
          <span key={source} className="rounded bg-subtle px-1 text-active">
            {source}
          </span>
        ))}
        <span className={REVIEW_COLOR[row.review.tone]}>{row.review.label}</span>
        <span className="ml-auto flex flex-wrap gap-2">
          <button type="button" onClick={props.open} className={BUTTON}>
            查看 Diff
          </button>
          <button type="button" disabled={!row.accept} onClick={() => props.accept(row.accept!)} className={BUTTON}>
            接受此文件
          </button>
          <button type="button" disabled={!reject} onClick={() => props.restore(reject!)} className={BUTTON}>
            拒绝此文件（恢复）
          </button>
        </span>
      </p>
      <Facts facts={row.versions} />
    </li>
  );
}

/** 批次基线对磁盘现在的 Inline Diff；两侧都是文本时才有逐行比较，hunk 只用于上一处／下一处导航。 */
function DiffView(props: { pane: DiffPane | undefined; accept: (request: AcceptChanges) => void; close: () => void }) {
  const { pane } = props;
  if (!pane) return null;
  return (
    <div className="mt-3 flex flex-col gap-2 rounded-md border border-line p-3 text-xs">
      <p className="font-mono font-medium break-all text-primary">{pane.title}</p>
      <p className="text-body">{pane.compared}</p>
      <ul className="font-mono break-all text-muted">
        {pane.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      <InlineDiffView pane={pane} accept={props.accept} close={props.close} />
    </div>
  );
}

function InlineDiffView(props: { pane: DiffPane; accept: (request: AcceptChanges) => void; close: () => void }) {
  const { pane } = props;
  const container = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<InlineDiff>(NO_DIFF);
  useEffect(() => {
    const mounted = mountInlineDiff(container.current!, pane);
    setView(mounted);
    return mounted.dispose;
  }, [pane]);
  return (
    <>
      <div className="flex gap-2">
        <button type="button" disabled={view === NO_DIFF} onClick={view.previous} className={BUTTON}>
          上一处
        </button>
        <button type="button" disabled={view === NO_DIFF} onClick={view.next} className={BUTTON}>
          下一处
        </button>
        <span className="flex-1" />
        <button type="button" disabled={!pane.accept} onClick={() => props.accept(pane.accept!)} className={BUTTON}>
          接受此文件（磁盘现在的版本）
        </button>
        <button type="button" onClick={props.close} className={BUTTON}>
          关闭
        </button>
      </div>
      <div ref={container} data-shown={view !== NO_DIFF} className="h-72 data-[shown=false]:hidden" />
    </>
  );
}
