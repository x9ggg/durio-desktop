// 改动审阅（票 62）：当前 Workspace 的 Change Batch 按批次倒序列出改动，逐文件或整批接受「磁盘现在」的版本，
// 查看批次基线对磁盘现在的 Inline Diff；逐文件或整批拒绝即按检查点恢复（票 63）。展示的一切都经宿主读回；
// 判断都在 reviewView／restoreView 的纯函数里。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_RUN_CHANGED,
  type AcceptChanges,
  type AcceptOutcome,
  type BatchReview,
  type FileWatchEvent,
  type GitComparison,
  type GitTreeStatus,
  type RestoreChanges,
  type RestoreOutcome,
  type RestoreGitCheck,
  type WorkspaceView,
} from '@durio/protocol';
import { ComparisonPanel } from './DiffView.tsx';
import { GitChangesPanel } from './GitChangesPanel.tsx';
import { GitPanelBox, type GitPanelControls } from './GitPanelControls.tsx';
import { GitRecords } from './GitOperationLog.tsx';
import { GitCommitBox } from './GitCommitBox.tsx';
import { GitBranchPicker } from './GitBranchPicker.tsx';
import { GitOperationBar, useGitInProgress } from './GitOperationBar.tsx';
import type { Buffers } from './RunsPanel.tsx';
import { historyWorkspaces } from './gitHistoryView.ts';
import { revealFocused } from './gitOperationLogView.ts';
import {
  changesPresentation,
  projectSessionBatches,
  reviewSessionKey,
  sessionEmptyLine,
  type ReviewSession,
  type SessionBatch,
} from './gitChangesView.ts';
import { activeComparison, fileComparison, type FileComparison } from './gitDiffView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import {
  acceptNotice,
  batchCard,
  isMultiWorkspaceReview,
  noticeAfterDraftChange,
  PREFILLED,
  REVIEW_NOTE,
  workspaceLabelFromPath,
  type FileRow,
} from './reviewView.ts';
import {
  NO_RESTORE,
  restoreAll,
  restoreFile,
  restoreHistory,
  restoreNotice,
  restoreNoticeOn,
  restoreNoticeUnplaced,
  type RestoreNotice,
} from './restoreView.ts';
import { Facts } from './RunsPanel.tsx';
import { composerTarget, DOT } from './runView.ts';
import { executeRestore } from './reviewRestore.ts';
import { createWatchCoalescer } from './watchCoalesce.ts';
import { noticeView, type Notice } from './workspaceView.ts';
import { restorePrecheckFlow } from './restoreGitView.ts';
import { resolveReviewFocusScope, type ReviewFocusTarget } from './rightPanel/commandPipeline.ts';
import type { TurnDraft } from './turnContextView.ts';
import { Button, cx } from './ui/index.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

/** 当前 Workspace 的可审阅批次（供 CommitBox 标示待审阅文件）；Run／文件变化与回到窗口时合流重读。 */
function useReviews(workspaceId: string | undefined, onError: (e: unknown) => void) {
  const [batches, setBatches] = useState<BatchReview[]>([]);
  const coalescer = useMemo(
    () =>
      workspaceId
        ? createWatchCoalescer<BatchReview[]>({
            read: () => invoke<BatchReview[]>('review_batches', { workspaceId }),
            onValue: setBatches,
            onError,
          })
        : undefined,
    [workspaceId, onError],
  );
  const refresh = useCallback(() => {
    if (!coalescer) return setBatches([]);
    coalescer.refresh();
  }, [coalescer]);
  useEffect(() => {
    if (!coalescer) {
      setBatches([]);
      return;
    }
    let active = true;
    const onWatch = ({ payload }: { payload: FileWatchEvent }) => {
      if (active && payload.workspaceId === workspaceId) coalescer.schedule();
    };
    const onEvent = () => {
      if (active) coalescer.schedule();
    };
    const subscriptions = [listen(EVENT_RUN_CHANGED, onEvent), listen<FileWatchEvent>(EVENT_FILE_WATCH, onWatch)];
    window.addEventListener('focus', onEvent);
    coalescer.refresh();
    return () => {
      active = false;
      coalescer.cancel();
      subscriptions.forEach(
        (s) =>
          void s.then(
            (unlisten) => unlisten(),
            () => {},
          ),
      );
      window.removeEventListener('focus', onEvent);
    };
  }, [coalescer, workspaceId]);
  return { batches, refresh };
}

/** 当前会话跨项目全部 Workspace 的可审阅批次（票 147）；任一同项目 Workspace 的文件事件均合流重读。 */
function useSessionReviews(
  sessionId: string | undefined,
  workspaceId: string | undefined,
  projectWorkspaceIds: ReadonlySet<string>,
  onError: (e: unknown) => void,
) {
  const [state, setState] = useState<{ sessionId: string | undefined; batches: BatchReview[] }>({
    sessionId: undefined,
    batches: [],
  });
  const batches = state.sessionId === sessionId ? state.batches : [];
  const workspaceIdRef = useRef(workspaceId);
  workspaceIdRef.current = workspaceId;
  const projectWorkspaceIdsRef = useRef(projectWorkspaceIds);
  projectWorkspaceIdsRef.current = projectWorkspaceIds;
  const seenWorkspacesRef = useRef<Set<string>>(new Set());
  seenWorkspacesRef.current = new Set(batches.map((b) => b.workspaceId));
  const coalescer = useMemo(
    () =>
      sessionId
        ? createWatchCoalescer<BatchReview[]>({
            read: () => invoke<BatchReview[]>('review_batches_for_session', { sessionId }),
            onValue: (next) => setState({ sessionId, batches: next }),
            onError,
          })
        : undefined,
    [sessionId, onError],
  );
  const refresh = useCallback(() => {
    if (!coalescer) return setState({ sessionId: undefined, batches: [] });
    coalescer.refresh();
  }, [coalescer]);
  useEffect(() => {
    if (!coalescer) {
      setState({ sessionId: undefined, batches: [] });
      return;
    }
    let active = true;
    const onWatch = ({ payload }: { payload: FileWatchEvent }) => {
      if (
        active &&
        (payload.workspaceId === workspaceIdRef.current ||
          projectWorkspaceIdsRef.current.has(payload.workspaceId) ||
          seenWorkspacesRef.current.has(payload.workspaceId))
      ) {
        coalescer.schedule();
      }
    };
    const onEvent = () => {
      if (active) coalescer.schedule();
    };
    const subscriptions = [listen(EVENT_RUN_CHANGED, onEvent), listen<FileWatchEvent>(EVENT_FILE_WATCH, onWatch)];
    window.addEventListener('focus', onEvent);
    coalescer.refresh();
    return () => {
      active = false;
      coalescer.cancel();
      subscriptions.forEach(
        (s) =>
          void s.then(
            (unlisten) => unlisten(),
            () => {},
          ),
      );
      window.removeEventListener('focus', onEvent);
    };
  }, [coalescer]);
  return { batches, refresh };
}

/** 外部入口（如命令面板 `>` 或对话流改动批次摘要卡）请求聚焦改动面板中的目标区或批次（票 160／165）。 */
export type ReviewPanelFocusRequest = {
  target: ReviewFocusTarget;
  batchId?: string;
  seq: number;
};

export function ReviewPanel({
  workspace,
  projectId,
  workspaces,
  git,
  refreshGit,
  rereadGit,
  gitPanel,
  session,
  buffers,
  draft,
  resolve,
  focusRequest,
  workbenchVisible = true,
  onInlineDiffChange,
}: {
  workspace: WorkspaceView | null | undefined;
  projectId?: string;
  workspaces?: WorkspaceView[];
  git: GitTreeView;
  refreshGit: () => Promise<unknown>;
  rereadGit: () => Promise<unknown>;
  gitPanel: GitPanelControls;
  session: ReviewSession;
  buffers: Buffers;
  draft: TurnDraft;
  resolve: (draft: TurnDraft) => void;
  focusRequest?: ReviewPanelFocusRequest;
  workbenchVisible?: boolean;
  onInlineDiffChange?: (open: boolean) => void;
}) {
  const [notice, setNotice] = useState<Notice>();
  const [diff, setDiff] = useState<FileComparison>();
  const [scope, setScope] = useState('本会话批次改动');
  const [restored, setRestored] = useState<RestoreNotice>(NO_RESTORE);
  const [precheckText, setPrecheckText] = useState<string>();
  const [commitFocus, setCommitFocus] = useState<{ workspaceId?: string; seq: number }>();
  const [branchFocus, setBranchFocus] = useState<{ workspaceId?: string; seq: number }>();
  const [focusedBatch, setFocusedBatch] = useState<{ batchId?: string; seq: number }>();
  const gitPanelRef = useRef<HTMLElement | null>(null);
  const handledFocusSeqRef = useRef(0);
  const workspaceId = composerTarget(workspace).id;
  const activeProjectId = projectId ?? workspace?.workspace.projectId;
  const workspaceLabel = workspaceLabelFromPath(workspace?.workspace.rootPath);
  const projectWorkspaceIds = useMemo(
    () => new Set((workspaces ?? (workspace ? [workspace] : [])).map((w) => w.workspace.id)),
    [workspaces, workspace],
  );
  const sessionId = reviewSessionKey(session);
  const failed = useCallback((e: unknown) => setNotice({ tone: 'err', text: String(e) }), []);
  const { batches: allBatches, refresh: refreshWorkspace } = useReviews(workspaceId, failed);
  const { batches: hostSessionBatches, refresh: refreshSession } = useSessionReviews(
    sessionId,
    workspaceId,
    projectWorkspaceIds,
    failed,
  );
  const refresh = useCallback(() => {
    refreshWorkspace();
    refreshSession();
  }, [refreshWorkspace, refreshSession]);
  const batches = projectSessionBatches(hostSessionBatches, session);
  const multiWorkspace = isMultiWorkspaceReview(batches, workspaces?.length ?? 0, workspaceId);
  const view = changesPresentation(git, workspaceId, batches, scope, workspaceLabel);
  const open = (batch: BatchReview, path: string) => {
    setDiff(fileComparison(batch.workspaceId || workspaceId, path, 'batch', batch));
  };
  const openGit = (path: string, comparison: GitComparison) => {
    const batch = batches.find(
      (batch) => batch.workspaceId === workspaceId && batch.files.some((file) => file.path === path),
    );
    setDiff(fileComparison(workspaceId, path, comparison, batch));
  };
  useEffect(() => setDiff(undefined), [workspaceId, view.scope, sessionId]);
  useEffect(() => setFocusedBatch(undefined), [sessionId]);
  const targetDiffWorkspaceId = diff?.batch ? diff.workspaceId : workspaceId;
  const activeDiffSelection = activeComparison(diff, targetDiffWorkspaceId, batches);
  const inlineDiffOpen = Boolean(activeDiffSelection);
  useEffect(() => {
    onInlineDiffChange?.(inlineDiffOpen);
  }, [inlineDiffOpen, onInlineDiffChange]);
  useEffect(() => () => onInlineDiffChange?.(false), [onInlineDiffChange]);
  const accept = (request: AcceptChanges) =>
    void invoke<AcceptOutcome>('accept_changes', { request }).then((outcome) => {
      setNotice(acceptNotice(outcome));
      setDiff(undefined);
      refresh();
    }, failed);
  const performRestore = useCallback(
    (request: RestoreChanges) =>
      void executeRestore(request, {
        restore: (req) => invoke<RestoreOutcome>('restore_changes', { request: req }),
        onOutcome: (outcome, req) => {
          setRestored(restoreNotice(outcome, req));
          setNotice(undefined);
          setDiff(undefined);
        },
        refreshReviews: refresh,
        rereadGit,
        onError: failed,
      }),
    [refresh, rereadGit, failed],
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
  useEffect(() => precheck.cancel, [precheck, workspaceId, sessionId]);
  const restore = (request: RestoreChanges) => void precheck.request(request).catch(failed);
  const merge = (batchId: string, path: string) => {
    const batch = batches.find((b) => b.batchId === batchId);
    if (batch) open(batch, path);
  };
  const progress = useGitInProgress(workspaceId, git.status, gitPanel.state.working);
  useEffect(() => setNotice((current) => noticeAfterDraftChange(current, draft)), [draft]);
  useEffect(() => {
    if (!focusRequest || !workbenchVisible) return;
    if (handledFocusSeqRef.current === focusRequest.seq) return;
    handledFocusSeqRef.current = focusRequest.seq;
    const nextScope = resolveReviewFocusScope(focusRequest.target, view.git);
    if (nextScope) setScope(nextScope);
    if (focusRequest.target === 'commitBox') {
      setCommitFocus({ workspaceId, seq: focusRequest.seq });
    } else if (focusRequest.target === 'branchPicker') {
      setBranchFocus({ workspaceId, seq: focusRequest.seq });
    } else if (focusRequest.target === 'gitPanel') {
      gitPanelRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
      gitPanelRef.current?.focus();
    } else if (focusRequest.target === 'sessionBatch') {
      setFocusedBatch({ batchId: focusRequest.batchId, seq: focusRequest.seq });
    }
  }, [focusRequest, view.git, workbenchVisible, workspaceId]);
  const shown = noticeView(notice);

  return (
    <section data-project-id={activeProjectId} className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <div className="du-seg flex-1" role="tablist" aria-label="改动范围">
          {view.scopes.map((label) => {
            const selected = view.scope === label;
            return (
              <button
                key={label}
                type="button"
                role="tab"
                aria-selected={selected}
                onClick={() => setScope(label)}
                className={cx('du-seg-b flex-1', selected && 'du-seg-on')}
              >
                {label}
              </button>
            );
          })}
        </div>
        <Button size="sm" variant="ghost" icon="refresh" onClick={() => void refreshGit()}>
          刷新 Git
        </Button>
      </div>
      <p role="status" className="text-xs break-all text-muted empty:hidden">
        {view.header}
      </p>
      <p role="status" className={`text-sm break-all empty:hidden ${shown.className}`}>
        {shown.text}
      </p>
      <RestoreGitPrecheckView text={precheckText} cancel={precheck.cancel} proceed={precheck.continue} />
      <SelectedComparison
        selection={activeDiffSelection}
        workspaceId={workspaceId}
        git={view.git}
        gitReady={view.gitReady}
        status={view.status}
        visible={workbenchVisible}
        accept={accept}
        close={() => setDiff(undefined)}
      />
      <div role="tabpanel" hidden={view.scope !== '本会话批次改动'}>
        <p className="text-xs text-muted">{REVIEW_NOTE}</p>
        <RestoreNoticeView notice={restoreNoticeUnplaced(restored, batches)} restore={restore} merge={merge} />
        <p className="mt-2 text-sm text-muted empty:hidden">{sessionEmptyLine(session, batches)}</p>
        <div className="mt-3 flex flex-col gap-3">
          {batches.map((batch) => (
            <BatchCardView
              key={batch.batchId}
              batch={batch}
              multiWorkspace={multiWorkspace}
              focused={focusedBatch !== undefined && focusedBatch.batchId === batch.batchId}
              focusSeq={focusedBatch?.seq ?? 0}
              visible={workbenchVisible && view.scope === '本会话批次改动'}
              open={open}
              accept={accept}
              restore={restore}
              restored={<RestoreNoticeView notice={restoreNoticeOn(restored, batch)} restore={restore} merge={merge} />}
            />
          ))}
        </div>
      </div>
      <div role="tabpanel" hidden={view.scope !== '仓库未提交改动'}>
        <GitChangesPanel
          groups={view.groups}
          open={openGit}
          resolve={(draft) => {
            resolve(draft);
            setNotice(PREFILLED);
          }}
          panel={gitPanel}
          git={git}
          workspaceId={workspaceId}
        />
      </div>
      <GitOperationBar progress={progress} panel={gitPanel} />
      <GitCommitBox
        key={workspaceId}
        progress={progress}
        panel={gitPanel}
        git={git}
        workspaceId={workspaceId}
        workspace={workspace}
        batches={allBatches}
        tabs={buffers.state.tabs}
        focusSeq={commitFocus && commitFocus.workspaceId === workspaceId ? commitFocus.seq : 0}
      />
      <GitPanelBox panel={gitPanel} git={git} workspaceId={workspaceId} panelRef={gitPanelRef} />
      {historyWorkspaces(workspaceId, view.gitReady).map((id) => (
        <GitBranchPicker
          key={id}
          workspaceId={id}
          workspaceLabel={workspaceLabel}
          git={git}
          panel={gitPanel}
          buffers={buffers}
          goCommit={() => setScope('仓库未提交改动')}
          focusSeq={branchFocus && branchFocus.workspaceId === id ? branchFocus.seq : 0}
        />
      ))}
      {historyWorkspaces(workspaceId, view.gitReady).map((id) => (
        <GitRecords
          key={id}
          workspaceId={id}
          workspaceLabel={workspaceLabel}
          branchLabel={view.branchLabel}
          revision={git.status}
        />
      ))}
    </section>
  );
}

function SelectedComparison(props: {
  selection: FileComparison | undefined;
  workspaceId: string | undefined;
  git: boolean;
  gitReady: boolean;
  status: GitTreeStatus | undefined;
  visible: boolean;
  accept: (request: AcceptChanges) => void;
  close: () => void;
}) {
  const { selection } = props;
  if (!selection) return null;
  const sameWorkspace = selection.workspaceId === props.workspaceId;
  return (
    <ComparisonPanel
      key={`${selection.workspaceId}:${selection.path}:${selection.choice}`}
      selection={selection}
      git={props.git && sameWorkspace}
      gitReady={props.gitReady && sameWorkspace}
      status={sameWorkspace ? props.status : undefined}
      visible={props.visible}
      accept={props.accept}
      close={props.close}
    />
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
  batch: SessionBatch;
  multiWorkspace: boolean;
  focused: boolean;
  focusSeq: number;
  visible: boolean;
  open: (batch: BatchReview, path: string) => void;
  accept: (request: AcceptChanges) => void;
  restore: (request: RestoreChanges) => void;
  restored: ReactNode;
}) {
  const cardRef = useRef<HTMLDivElement>(null);
  const card = batchCard(props.batch, { multiWorkspace: props.multiWorkspace });
  const rejectAll = restoreAll(props.batch);
  useEffect(() => {
    if (props.focused && props.visible) {
      revealFocused(true, cardRef.current);
    }
  }, [props.focused, props.focusSeq, props.visible]);
  return (
    <div
      ref={cardRef}
      data-batch-id={props.batch.batchId}
      data-focused={props.focused}
      className={cx('rounded-md bg-subtle p-3 text-xs', props.focused && 'ring-2 ring-focus-ring')}
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className={`size-2 rounded-full ${DOT[card.status.tone]}`} />
        <p className="font-medium text-primary">{card.title}</p>
        {card.workspaceBadge && (
          <span className={`rounded bg-base px-1.5 py-0.5 ${card.workspaceRemoved ? 'text-err' : 'text-active'}`}>
            {card.workspaceBadge}
          </span>
        )}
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
          <button
            type="button"
            disabled={!rejectAll}
            title={card.restoreDisabledReason}
            onClick={() => props.restore(rejectAll!)}
            className={BUTTON}
          >
            整批拒绝（恢复）
          </button>
        </span>
      </div>
      {card.restoreDisabledReason && (
        <p role="status" className="mt-2 rounded bg-base px-2 py-1 text-xs text-err">
          {card.restoreDisabledReason}
        </p>
      )}
      {props.restored}
      <Facts facts={[...card.facts, ...restoreHistory(props.batch)]} />
      <ul className="mt-2 flex flex-col gap-2">
        {card.files.map((row) => (
          <FileRowView
            key={row.path}
            row={row}
            restoreDisabledReason={card.restoreDisabledReason}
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
  restoreDisabledReason?: string;
  open: () => void;
  accept: (request: AcceptChanges) => void;
  reject: RestoreChanges | undefined;
  restore: (request: RestoreChanges) => void;
}) {
  const { row, reject } = props;
  return (
    <li className="rounded bg-base px-2 py-1.5">
      <p className="flex flex-wrap items-center gap-2">
        {row.workspaceLabel && (
          <span className={`rounded bg-subtle px-1 ${row.workspaceRemoved ? 'text-err' : 'text-muted'}`}>
            {row.workspaceRemoved ? `${row.workspaceLabel} · Workspace 已移除` : row.workspaceLabel}
          </span>
        )}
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
          <button
            type="button"
            disabled={!reject}
            title={props.restoreDisabledReason}
            onClick={() => props.restore(reject!)}
            className={BUTTON}
          >
            拒绝此文件（恢复）
          </button>
        </span>
      </p>
      <Facts facts={row.versions} />
    </li>
  );
}
