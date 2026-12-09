// 改动审阅（票 62／184）：当前 Workspace 的 Change Batch 按批次倒序列出改动，逐文件或整批接受「磁盘现在」的版本，
// 查看批次基线对磁盘现在的 Inline Diff；逐文件或整批拒绝即按检查点恢复（票 63）。展示的一切都经宿主读回；
// 判断都在 reviewView／restoreView 的纯函数里。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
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
  type RestoreGitCheck,
  type RestoreOutcome,
  type ReviewFile,
  type WorkspaceView,
} from '@durio/protocol';
import { ComparisonPanel } from './DiffView.tsx';
import { GitBranchPicker } from './GitBranchPicker.tsx';
import { GitChangesPanel } from './GitChangesPanel.tsx';
import { GitCommitBox } from './GitCommitBox.tsx';
import { GitOperationBar, useGitInProgress } from './GitOperationBar.tsx';
import { GitRecords } from './GitOperationLog.tsx';
import { GitPanelBox, type GitPanelControls } from './GitPanelControls.tsx';
import type { Buffers } from './RunsPanel.tsx';
import {
  changesPresentation,
  projectSessionBatches,
  reviewSessionKey,
  sessionEmptyLine,
  type ReviewSession,
  type SessionBatch,
} from './gitChangesView.ts';
import { activeComparison, fileComparison, type FileComparison } from './gitDiffView.ts';
import { historyWorkspaces } from './gitHistoryView.ts';
import { revealFocused } from './gitOperationLogView.ts';
import type { GitTreeView } from './gitTreeView.ts';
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
import { restorePrecheckFlow } from './restoreGitView.ts';
import { executeRestore } from './reviewRestore.ts';
import {
  acceptDisabledReason,
  acceptNotice,
  batchCard,
  changeRowIcon,
  compactBatchHeader,
  compactFileTags,
  isMultiWorkspaceReview,
  mergePinnedState,
  noticeAfterDraftChange,
  PREFILLED,
  projectCheckpointTimeline,
  prunePinnedOverrides,
  REVIEW_NOTE,
  splitFilePath,
  workspaceLabelFromPath,
  type FileRow,
} from './reviewView.ts';
import { BatchPinContext } from './rightPanel/batchPinContext.ts';
import { resolveReviewFocusScope, type ReviewFocusTarget } from './rightPanel/commandPipeline.ts';
import { composerTarget } from './runView.ts';
import { followEarliestRestorable, type EarliestRestorableState } from './runsPanelView.ts';
import type { TurnDraft } from './turnContextView.ts';
import {
  Button,
  CheckpointList,
  cx,
  Icon,
  IconButton,
  Notice as UiNotice,
  Segmented,
  StatusDot,
  TONE_TO_DOT,
  Tag,
  type CheckpointItem,
} from './ui/index.ts';
import { createWatchCoalescer } from './watchCoalesce.ts';
import { noticeView, type Notice } from './workspaceView.ts';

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
  const [pinnedOverrides, setPinnedOverrides] = useState<Record<string, boolean>>({});
  const [pinningIds, setPinningIds] = useState<ReadonlySet<string>>(() => new Set());
  const [earliestState, setEarliestState] = useState<EarliestRestorableState>({
    workspaceId: undefined,
    line: '',
    error: undefined,
  });
  const contextPinned = useContext(BatchPinContext);
  const prevContextPinnedRef = useRef(contextPinned);
  const gitPanelRef = useRef<HTMLElement | null>(null);
  const handledFocusSeqRef = useRef(0);
  const workspaceId = composerTarget(workspace).id;
  const activeWorkspaceRef = useRef(workspaceId);
  activeWorkspaceRef.current = workspaceId;
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);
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

  const earliestController = useMemo(
    () =>
      followEarliestRestorable(
        (wsId) => invoke<number | null>('earliest_restorable', { workspaceId: wsId }),
        setEarliestState,
      ),
    [],
  );
  useEffect(() => {
    if (!workspaceId) {
      earliestController.cancel();
      setEarliestState({ workspaceId: undefined, line: '', error: undefined });
      return;
    }
    void earliestController.sync(workspaceId);
    return () => earliestController.cancel();
  }, [earliestController, workspaceId, batches.length]);

  useEffect(() => {
    setPinnedOverrides({});
  }, [activeProjectId, workspaceId, sessionId]);

  useEffect(() => {
    const prevContext = prevContextPinnedRef.current;
    prevContextPinnedRef.current = contextPinned;
    setPinnedOverrides((overrides) => prunePinnedOverrides(overrides, prevContext, contextPinned));
  }, [contextPinned]);

  const pinnedMap = useMemo<Readonly<Record<string, boolean>>>(
    () => mergePinnedState(contextPinned, pinnedOverrides),
    [contextPinned, pinnedOverrides],
  );

  const togglePin = useCallback(
    (batchId: string, nextPinned: boolean) => {
      const targetWorkspaceId = activeWorkspaceRef.current;
      setPinningIds((prev) => {
        if (prev.has(batchId)) return prev;
        const next = new Set(prev);
        next.add(batchId);
        return next;
      });
      void invoke<void>('pin_change_batch', { batchId, pinned: nextPinned })
        .then(
          () => {
            if (!mountedRef.current || activeWorkspaceRef.current !== targetWorkspaceId) return;
            setPinnedOverrides((prev) => ({ ...prev, [batchId]: nextPinned }));
            if (targetWorkspaceId) void earliestController.sync(targetWorkspaceId);
          },
          (e: unknown) => {
            if (!mountedRef.current || activeWorkspaceRef.current !== targetWorkspaceId) return;
            failed(e);
          },
        )
        .finally(() => {
          if (!mountedRef.current) return;
          setPinningIds((prev) => {
            if (!prev.has(batchId)) return prev;
            const next = new Set(prev);
            next.delete(batchId);
            return next;
          });
        });
    },
    [earliestController, failed],
  );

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
  const restore = useCallback(
    (request: RestoreChanges) => void precheck.request(request).catch(failed),
    [precheck, failed],
  );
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

  const timelineItems = useMemo<CheckpointItem[]>(() => {
    const entries = projectCheckpointTimeline(batches, pinnedMap);
    return entries.map((entry) => {
      if (entry.kind === 'current' || !entry.batchId) {
        return { id: entry.id, kind: 'current', label: entry.label, meta: entry.meta };
      }
      const batch = batches.find((b) => b.batchId === entry.batchId);
      const restoreReq = batch ? restoreAll(batch) : undefined;
      return {
        id: entry.id,
        kind: 'checkpoint',
        label: entry.label,
        meta: entry.meta,
        active: entry.active,
        actions:
          entry.canPin || (entry.canRestore && restoreReq) ? (
            <>
              {entry.canPin && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={pinningIds.has(entry.batchId!)}
                  onClick={() => togglePin(entry.batchId!, !entry.pinned)}
                >
                  {entry.pinned ? '取消固定' : '固定'}
                </Button>
              )}
              {entry.canRestore && restoreReq && (
                <Button size="sm" variant="ghost" onClick={() => restore(restoreReq)}>
                  回到这里
                </Button>
              )}
            </>
          ) : undefined,
      };
    });
  }, [batches, pinnedMap, pinningIds, restore, togglePin]);

  return (
    <section data-project-id={activeProjectId} className="du-rpanel-section">
      <div className="flex items-center gap-1.5 min-w-0">
        <Segmented
          role="tablist"
          stretch
          label="改动范围"
          value={view.scope ?? '本会话批次改动'}
          onChange={setScope}
          options={view.scopes.map((label) => ({ value: label, label }))}
          className="flex-1 min-w-0"
        />
        <IconButton icon="refresh" size="sm" label="刷新 Git" onClick={() => void refreshGit()} />
      </div>
      {view.header && (
        <p role="status" className="text-xs break-all text-muted">
          {view.header}
        </p>
      )}
      {shown.text && (
        <UiNotice tone={notice?.tone === 'err' ? 'err' : 'ok'} className="du-rpanel-notice">
          {shown.text}
        </UiNotice>
      )}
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
      <div role="tabpanel" hidden={view.scope !== '本会话批次改动'} className="du-rpanel-section">
        <p className="text-xs text-muted">{REVIEW_NOTE}</p>
        <RestoreNoticeView notice={restoreNoticeUnplaced(restored, batches)} restore={restore} merge={merge} />
        <p className="text-xs text-muted empty:hidden">{sessionEmptyLine(session, batches)}</p>
        <div className="flex flex-col gap-2 min-w-0">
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
        {batches.length > 0 && (
          <div className="du-cp-timeline">
            <div className="du-nav-h du-nav-h-row">
              <span>检查点时间轴</span>
            </div>
            {earliestState.workspaceId === workspaceId && earliestState.line && (
              <p className="text-xs text-muted">{earliestState.line}</p>
            )}
            {earliestState.workspaceId === workspaceId && earliestState.error && (
              <p className="text-xs text-err">{earliestState.error}</p>
            )}
            <CheckpointList items={timelineItems} label="批次检查点时间轴" />
          </div>
        )}
      </div>
      <div role="tabpanel" hidden={view.scope !== '仓库未提交改动'} className="du-rpanel-section">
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
    <UiNotice tone="warn" title="恢复前确认" className="du-rpanel-notice">
      <p>{props.text}</p>
      <div className="du-notice-actions">
        <Button size="sm" variant="ghost" onClick={props.cancel}>
          取消
        </Button>
        <Button size="sm" variant="primary" onClick={props.proceed}>
          继续恢复
        </Button>
      </div>
    </UiNotice>
  );
}

/** 恢复的真实结局：逐项列出；整批暂缓时可以明确选择只恢复无冲突项，或打开冲突文件的 Diff 手动合并。 */
function RestoreNoticeView(props: {
  notice: RestoreNotice;
  restore: (request: RestoreChanges) => void;
  merge: (batchId: string, path: string) => void;
}) {
  const { notice } = props;
  if (notice === NO_RESTORE) return null;
  const tone = notice.tone === 'ok' ? 'ok' : notice.cleanOnly ? 'warn' : 'err';
  return (
    <UiNotice tone={tone} title={notice.text} className="du-rpanel-notice">
      {notice.items.length > 0 && (
        <ul className="mt-1 flex flex-col gap-0.5 font-mono text-xs break-all">
          {notice.items.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}
      {(notice.cleanOnly || notice.merge.length > 0) && (
        <div className="du-notice-actions">
          {notice.cleanOnly && (
            <Button size="sm" variant="primary" onClick={() => props.restore(notice.cleanOnly!)}>
              只恢复无冲突项
            </Button>
          )}
          {notice.merge.map((path) => (
            <Button key={path} size="sm" variant="ghost" onClick={() => props.merge(notice.batchId!, path)}>
              打开 Diff 手动合并：{path}
            </Button>
          ))}
        </div>
      )}
    </UiNotice>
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
  const header = compactBatchHeader(props.batch, props.multiWorkspace);
  const rejectAll = restoreAll(props.batch);
  const history = restoreHistory(props.batch);
  useEffect(() => {
    if (props.focused && props.visible) {
      revealFocused(true, cardRef.current);
    }
  }, [props.focused, props.focusSeq, props.visible]);
  return (
    <div ref={cardRef} data-batch-id={props.batch.batchId} data-focused={props.focused} className="du-rpanel-batch">
      <div className="du-nav-h du-nav-h-row">
        <div className="flex items-center gap-1.5 min-w-0">
          <StatusDot
            state={TONE_TO_DOT[header.tone]}
            label={header.title}
            className="text-xs font-medium text-primary"
          />
          {header.workspaceLabel && (
            <Tag tone="outline" className={cx('du-rp-tag-wrap', header.workspaceRemoved && 'du-rp-tag-err')}>
              {header.workspaceRemoved ? `${header.workspaceLabel} · 已移除` : header.workspaceLabel}
            </Tag>
          )}
        </div>
        <div className="flex items-center gap-1 shrink-0">
          <Button size="sm" variant="ghost" disabled={!card.acceptAll} onClick={() => props.accept(card.acceptAll!)}>
            整批接受
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={!rejectAll}
            title={card.restoreDisabledReason}
            onClick={() => props.restore(rejectAll!)}
          >
            整批拒绝
          </Button>
        </div>
      </div>
      <p className="px-2 text-xs text-muted">{header.countLabel}</p>
      {card.restoreDisabledReason && (
        <UiNotice tone="warn" className="du-rpanel-notice">
          {card.restoreDisabledReason}
        </UiNotice>
      )}
      {history.length > 0 && (
        <div className="px-2 text-xs text-muted">
          {history.map(([k, v]) => (
            <p key={`${k}:${v}`} className="break-all">
              {k}：{v}
            </p>
          ))}
        </div>
      )}
      {props.restored}
      <ul className="flex flex-col gap-1 min-w-0">
        {card.files.map((row, idx) => (
          <FileRowView
            key={row.path}
            row={row}
            file={props.batch.files[idx]}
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

function FileRowView(props: {
  row: FileRow;
  file?: ReviewFile;
  restoreDisabledReason?: string;
  open: () => void;
  accept: (request: AcceptChanges) => void;
  reject: RestoreChanges | undefined;
  restore: (request: RestoreChanges) => void;
}) {
  const { row, file, reject } = props;
  const { dir, name } = splitFilePath(row.path);
  const icon = file ? changeRowIcon(file.change) : 'pencil';
  const tags = file ? compactFileTags(file) : [];
  return (
    <li className="min-w-0">
      <div className="du-change-row">
        <button type="button" onClick={props.open} className="du-change" title={`${row.path}（查看 Diff）`}>
          <Icon name={icon} size={14} />
          <span className="du-change-p">
            {dir && <span className="du-change-dir">{dir}</span>}
            <span className="du-change-name">{name}</span>
          </span>
        </button>
        <div className="du-change-acts">
          <Button
            size="sm"
            variant="ghost"
            disabled={!row.accept}
            title={!row.accept && file ? acceptDisabledReason(file) : undefined}
            onClick={() => props.accept(row.accept!)}
          >
            接受
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={!reject}
            title={props.restoreDisabledReason}
            onClick={() => props.restore(reject!)}
          >
            拒绝
          </Button>
        </div>
      </div>
      {(tags.length > 0 || row.workspaceLabel) && (
        <div className="du-change-meta">
          {row.workspaceLabel && (
            <Tag tone="outline" className={row.workspaceRemoved ? 'du-rp-tag-err du-rp-tag-wrap' : 'du-rp-tag-wrap'}>
              {row.workspaceRemoved ? `${row.workspaceLabel} · 已移除` : row.workspaceLabel}
            </Tag>
          )}
          {tags.map((tag) => (
            <Tag key={tag.label} tone={tag.tone} className="du-rp-tag-wrap">
              {tag.label}
            </Tag>
          ))}
        </div>
      )}
    </li>
  );
}
