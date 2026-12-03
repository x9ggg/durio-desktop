// 系统 `git clone` 克隆仓库对话框（票 159；规格 154 Track E1）。
// 挂载于欢迎页／工作台顶栏、侧栏项目区与项目页「工作目录」分节，并通过工作台回调开放给未来命令面板复用。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState } from 'react';
import {
  EVENT_CLONE_PROGRESS,
  type CancelCloneOutcome,
  type CloneGitReadiness,
  type CloneOperationView,
  type ClonePlacement,
  type CloneProgressEvent,
  type ProjectView,
  type RetryCloneRegistrationOutcome,
  type StartCloneOutcome,
} from '@durio/protocol';
import {
  canAddToProject,
  canCloseCloneDialog,
  computeCloneTargetPath,
  describeClonePlacement,
  describeCloneStatus,
  initialCloneDialogState,
  isCloneActiveStatus,
  isCloneFormLocked,
  reduceCloneDialog,
  validateCloneForm,
  visibleProgressLines,
  type CloneFormErrors,
  type ClonePlacementMode,
  type CloneViewTone,
} from './cloneView.ts';
import { LITERAL } from './literalInput.ts';
import {
  createDialogFocusState,
  readActiveFocusableElement,
  restoreDialogFocus,
  syncControlledDialogFocus,
} from './ui/dialogLifecycle.ts';

const BUTTON = 'rounded-md border border-line px-3 py-1.5 text-xs text-primary hover:bg-subtle disabled:opacity-50';
const PRIMARY_BUTTON = 'rounded-md bg-durio px-3 py-1.5 text-xs font-medium text-on-durio disabled:opacity-50';
const DANGER_BUTTON =
  'rounded-md border border-err/50 px-3 py-1.5 text-xs font-medium text-err hover:bg-err/10 disabled:opacity-50';
const TONE_TEXT: Record<CloneViewTone, string> = {
  ok: 'text-ok',
  err: 'text-err',
  active: 'text-active',
  muted: 'text-muted',
};

export type CloneDialogProps = {
  open: boolean;
  defaultPlacement?: ClonePlacementMode;
  currentProject: ProjectView | null | undefined;
  projects: ProjectView[];
  onClose: () => void;
  onDoneClose?: () => void;
  onRegistered: () => void | Promise<void>;
};

export function CloneDialog({
  open,
  defaultPlacement = 'newProject',
  currentProject,
  projects,
  onClose,
  onDoneClose,
  onRegistered,
}: CloneDialogProps) {
  const addAllowed = canAddToProject(currentProject);
  const [state, dispatch] = useReducer(reduceCloneDialog, undefined, () =>
    initialCloneDialogState({ defaultPlacement, canAddToCurrentProject: addAllowed }),
  );
  const [fieldErrors, setFieldErrors] = useState<CloneFormErrors>({});
  const [pickingDir, setPickingDir] = useState(false);

  const mountedRef = useRef(true);
  const wasOpenRef = useRef(false);
  const focusOpenRef = useRef(false);
  const focusStateRef = useRef(createDialogFocusState());
  const urlInputRef = useRef<HTMLInputElement>(null);
  const openSessionRef = useRef(0);
  const recentSeqRef = useRef(0);
  const activeOpIdRef = useRef<string | null>(null);
  const bufferedEventsRef = useRef<Map<string, CloneProgressEvent[]>>(new Map());
  const notifiedRegisteredRef = useRef<Set<string>>(new Set());
  const defaultPlacementRef = useRef(defaultPlacement);
  const addAllowedRef = useRef(addAllowed);
  const onCloseRef = useRef(onClose);
  const onRegisteredRef = useRef(onRegistered);
  const closable = canCloseCloneDialog(state);
  const closableRef = useRef(closable);

  defaultPlacementRef.current = defaultPlacement;
  addAllowedRef.current = addAllowed;
  onCloseRef.current = onClose;
  onRegisteredRef.current = onRegistered;
  closableRef.current = closable;
  activeOpIdRef.current = state.activeOperation?.id ?? null;

  useEffect(() => {
    mountedRef.current = true;
    const focusState = focusStateRef.current;
    return () => {
      mountedRef.current = false;
      openSessionRef.current += 1;
      focusOpenRef.current = false;
      restoreDialogFocus(focusState);
    };
  }, []);

  useLayoutEffect(() => {
    const prevOpen = focusOpenRef.current;
    const nextOpen = syncControlledDialogFocus(prevOpen, open, focusStateRef.current, readActiveFocusableElement);
    focusOpenRef.current = nextOpen;
    if (open && !prevOpen) {
      urlInputRef.current?.focus();
    }
  }, [open]);

  const notifyRegisteredOnce = useCallback((operationId: string) => {
    if (notifiedRegisteredRef.current.has(operationId)) return;
    notifiedRegisteredRef.current.add(operationId);
    void onRegisteredRef.current();
  }, []);

  const refreshReadinessAndRecent = useCallback(async (session: number) => {
    try {
      const readiness = await invoke<CloneGitReadiness>('clone_git_readiness');
      if (mountedRef.current && openSessionRef.current === session) {
        dispatch({ type: 'setGitReadiness', readiness });
      }
    } catch (error: unknown) {
      if (mountedRef.current && openSessionRef.current === session) {
        dispatch({ type: 'failGitReadiness', error });
      }
    }
    const recentSeq = ++recentSeqRef.current;
    try {
      const operations = await invoke<CloneOperationView[]>('list_clone_operations', { limit: 10 });
      if (mountedRef.current && openSessionRef.current === session && recentSeqRef.current === recentSeq) {
        dispatch({ type: 'setRecentOperations', operations });
      }
    } catch {
      // 近期记录读取失败不阻断新建克隆表单。
    }
  }, []);

  // 仅在对话框从关闭转为打开（false -> true）时重置表单与刷新状态；绝不因打开期间项目列表变化抹掉完成态或在途克隆。
  useEffect(() => {
    if (!open) {
      if (wasOpenRef.current) {
        wasOpenRef.current = false;
        openSessionRef.current += 1;
        setPickingDir(false);
      }
      return;
    }
    if (wasOpenRef.current) return;
    wasOpenRef.current = true;
    const session = ++openSessionRef.current;
    setFieldErrors({});
    setPickingDir(false);
    bufferedEventsRef.current.clear();
    dispatch({
      type: 'reset',
      defaultPlacement: defaultPlacementRef.current,
      canAddToCurrentProject: addAllowedRef.current,
    });
    void refreshReadinessAndRecent(session);
  }, [open, refreshReadinessAndRecent]);

  // 对话框打开期间若当前活动项目变为不可用，仅非破坏性地回退落位模式，保留用户输入、完成卡片与在途克隆。
  useEffect(() => {
    if (!open) return;
    dispatch({ type: 'syncProjectAvailability', canAddToCurrentProject: addAllowed });
  }, [open, addAllowed]);

  // 全局监听 Escape，避免输入框在克隆期间禁用、焦点退回 document.body 后 Escape 失效。
  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && closableRef.current) {
        e.preventDefault();
        onCloseRef.current();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [open]);

  // 订阅流式克隆进度事件；对启动响应返回前先到的事件按 operationId 暂存，防止极快本地克隆丢事件。
  useEffect(() => {
    if (!open) return;
    let active = true;
    const session = openSessionRef.current;
    const unlistenPromise = listen<CloneProgressEvent>(EVENT_CLONE_PROGRESS, (event) => {
      if (!active || !mountedRef.current || openSessionRef.current !== session) return;
      const payload = event.payload;
      if (activeOpIdRef.current === payload.operationId) {
        dispatch({ type: 'receiveProgress', event: payload });
      } else {
        const queued = bufferedEventsRef.current.get(payload.operationId) ?? [];
        queued.push(payload);
        bufferedEventsRef.current.set(payload.operationId, queued);
        if (payload.operation) {
          dispatch({ type: 'receiveProgress', event: payload });
        }
      }
      if (payload.status === 'registered') {
        notifyRegisteredOnce(payload.operationId);
      }
    });
    return () => {
      active = false;
      void unlistenPromise.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [open, notifyRegisteredOnce]);

  const targetPathPreview = useMemo(
    () => computeCloneTargetPath(state.parentDir, state.folderName),
    [state.parentDir, state.folderName],
  );
  const progressLines = useMemo(() => visibleProgressLines(state.progress), [state.progress]);

  if (!open) return null;

  const activeOp = state.activeOperation;
  const activeRunning = Boolean(activeOp && isCloneActiveStatus(activeOp.status));
  const formLocked = isCloneFormLocked(state);

  async function handlePickParentDir() {
    if (formLocked || pickingDir) return;
    const session = openSessionRef.current;
    setPickingDir(true);
    try {
      const picked = await invoke<string | null>('pick_clone_parent_dir');
      if (mountedRef.current && openSessionRef.current === session && picked) {
        dispatch({ type: 'setParentDir', value: picked });
        setFieldErrors((prev) => ({ ...prev, parentDir: undefined }));
      }
    } catch (error: unknown) {
      if (mountedRef.current && openSessionRef.current === session) {
        setFieldErrors((prev) => ({ ...prev, parentDir: `无法打开系统目录面板：${String(error)}` }));
      }
    } finally {
      if (mountedRef.current && openSessionRef.current === session) setPickingDir(false);
    }
  }

  async function handleStartClone(e: React.FormEvent) {
    e.preventDefault();
    if (formLocked) return;
    const validation = validateCloneForm(state, currentProject);
    if (!validation.ok) {
      setFieldErrors(validation.errors);
      return;
    }
    const session = openSessionRef.current;
    setFieldErrors({});
    dispatch({ type: 'beginStart' });
    try {
      const outcome = await invoke<StartCloneOutcome>('start_clone', { request: validation.request });
      if (!mountedRef.current || openSessionRef.current !== session) return;
      dispatch({ type: 'finishStart', outcome });
      if (outcome.outcome === 'started') {
        const opId = outcome.operation.id;
        activeOpIdRef.current = opId;
        const buffered = bufferedEventsRef.current.get(opId);
        if (buffered && buffered.length > 0) {
          bufferedEventsRef.current.delete(opId);
          for (const ev of buffered) {
            dispatch({ type: 'receiveProgress', event: ev });
            if (ev.status === 'registered') notifyRegisteredOnce(opId);
          }
        }
        // 回读一次持久记录，兜底极快克隆在事件通道建连前已结束的场景（reducer 内单调守卫防乱序回退）。
        try {
          const latest = await invoke<CloneOperationView | null>('clone_operation', { operationId: opId });
          if (mountedRef.current && openSessionRef.current === session && latest) {
            dispatch({
              type: 'receiveProgress',
              event: {
                operationId: opId,
                status: latest.status,
                chunk: null,
                operation: latest,
                registration: null,
              },
            });
            if (latest.status === 'registered') notifyRegisteredOnce(opId);
          }
        } catch {
          // 事件流仍会驱动后续状态。
        }
      }
    } catch (error: unknown) {
      if (mountedRef.current && openSessionRef.current === session) dispatch({ type: 'failStart', error });
    }
  }

  async function handleCancelClone() {
    if (!activeOp || !activeRunning || state.cancelling) return;
    const session = openSessionRef.current;
    dispatch({ type: 'beginCancel' });
    try {
      const outcome = await invoke<CancelCloneOutcome>('cancel_clone', { operationId: activeOp.id });
      if (!mountedRef.current || openSessionRef.current !== session) return;
      dispatch({ type: 'finishCancel', outcome });
      if (outcome.outcome === 'alreadyFinished' && outcome.operation.status === 'registered') {
        notifyRegisteredOnce(outcome.operation.id);
      }
    } catch (error: unknown) {
      if (mountedRef.current && openSessionRef.current === session) dispatch({ type: 'failCancel', error });
    }
  }

  async function handleRetryRegistration(operationId: string, placement: ClonePlacement | null) {
    if (formLocked || state.retryingRegistrationId) return;
    const session = openSessionRef.current;
    dispatch({ type: 'beginRetryRegistration', operationId });
    try {
      const outcome = await invoke<RetryCloneRegistrationOutcome>('retry_clone_registration', {
        operationId,
        placement,
      });
      if (!mountedRef.current || openSessionRef.current !== session) return;
      dispatch({ type: 'finishRetryRegistration', outcome });
      if (outcome.outcome === 'registered') {
        notifyRegisteredOnce(outcome.operation.id);
      }
    } catch (error: unknown) {
      if (mountedRef.current && openSessionRef.current === session) {
        dispatch({ type: 'failRetryRegistration', error });
      }
    }
  }

  const actionableRecent = state.recentOperations.filter(
    (item) => item.id !== activeOp?.id && (item.status === 'published' || item.status === 'unknown'),
  );

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="clone-repo-dialog-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4"
    >
      <div className="flex max-h-[88vh] w-full max-w-[640px] flex-col gap-4 overflow-y-auto rounded-xl border border-line bg-raised p-5 text-sm">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 id="clone-repo-dialog-title" className="text-[16px] font-semibold text-primary">
              克隆仓库
            </h2>
            <p className="mt-0.5 text-xs text-muted">
              使用系统 Git（Command Line Tools）与当前用户凭证助手／SSH 密钥执行克隆；durio
              不收集、不缓存也不记录任何密码或私钥。
            </p>
          </div>
          <button
            type="button"
            disabled={!closable}
            title={closable ? '关闭' : '请先等待克隆结束或点击取消'}
            onClick={onClose}
            className={BUTTON}
          >
            关闭
          </button>
        </div>

        {/* 系统 Git 就绪状态 */}
        <GitReadinessBanner
          readiness={state.gitReadiness}
          error={state.gitReadinessError}
          onRecheck={() => void refreshReadinessAndRecent(openSessionRef.current)}
        />

        {/* 克隆配置表单 */}
        <form onSubmit={(e) => void handleStartClone(e)} className="flex flex-col gap-3">
          <div className="flex flex-col gap-1">
            <label htmlFor="clone-url-input" className="text-xs font-medium text-primary">
              仓库地址
            </label>
            <input
              {...LITERAL}
              ref={urlInputRef}
              id="clone-url-input"
              type="text"
              disabled={formLocked}
              placeholder="https://github.com/org/repo.git 或 git@github.com:org/repo.git"
              value={state.url}
              onChange={(e) => {
                dispatch({ type: 'setUrl', value: e.target.value });
                setFieldErrors((prev) => ({ ...prev, url: undefined }));
              }}
              className="rounded-md border border-line bg-base px-2.5 py-1.5 font-mono text-xs text-primary disabled:opacity-60"
            />
            <p className="text-[11px] text-muted">
              支持 https://、http://、ssh://、git@host:path 与 file://；禁止在地址中内嵌密码或令牌。
            </p>
            {fieldErrors.url && (
              <p role="alert" className="text-xs text-err">
                {fieldErrors.url}
              </p>
            )}
          </div>

          <div className="flex flex-col gap-1">
            <label htmlFor="clone-parent-dir-input" className="text-xs font-medium text-primary">
              目标父目录
            </label>
            <div className="flex items-center gap-2">
              <input
                {...LITERAL}
                id="clone-parent-dir-input"
                type="text"
                readOnly
                placeholder="尚未选择文件夹…"
                value={state.parentDir}
                className="min-w-0 flex-1 rounded-md border border-line bg-subtle px-2.5 py-1.5 font-mono text-xs text-primary"
              />
              <button
                type="button"
                disabled={formLocked || pickingDir}
                onClick={() => void handlePickParentDir()}
                className={BUTTON}
              >
                {pickingDir ? '选择中…' : '选择文件夹…'}
              </button>
            </div>
            {fieldErrors.parentDir && (
              <p role="alert" className="text-xs text-err">
                {fieldErrors.parentDir}
              </p>
            )}
          </div>

          <div className="flex flex-col gap-1">
            <div className="flex items-center justify-between gap-2">
              <label htmlFor="clone-folder-name-input" className="text-xs font-medium text-primary">
                目标文件夹名
              </label>
              {state.folderNameManual && (
                <button
                  type="button"
                  disabled={formLocked}
                  onClick={() => dispatch({ type: 'resetAutoFolderName' })}
                  className="text-[11px] text-active hover:underline disabled:opacity-50"
                >
                  恢复按地址自动推导
                </button>
              )}
            </div>
            <input
              {...LITERAL}
              id="clone-folder-name-input"
              type="text"
              disabled={formLocked}
              placeholder="默认按仓库地址最后一段自动推导"
              value={state.folderName}
              onChange={(e) => {
                dispatch({ type: 'setFolderName', value: e.target.value });
                setFieldErrors((prev) => ({ ...prev, folderName: undefined }));
              }}
              className="rounded-md border border-line bg-base px-2.5 py-1.5 font-mono text-xs text-primary disabled:opacity-60"
            />
            {targetPathPreview && (
              <p className="break-all font-mono text-[11px] text-muted">目标路径：{targetPathPreview}</p>
            )}
            {fieldErrors.folderName && (
              <p role="alert" className="text-xs text-err">
                {fieldErrors.folderName}
              </p>
            )}
          </div>

          <fieldset className="flex flex-col gap-1.5 rounded-lg border border-line bg-base p-3">
            <legend className="px-1 text-xs font-medium text-primary">克隆完成后的落位</legend>
            <label className="flex items-center gap-2 text-xs text-primary">
              <input
                type="radio"
                name="clone-placement-mode"
                value="newProject"
                disabled={formLocked}
                checked={state.placementMode === 'newProject'}
                onChange={() => {
                  dispatch({ type: 'setPlacementMode', mode: 'newProject' });
                  setFieldErrors((prev) => ({ ...prev, placement: undefined }));
                }}
              />
              <span>打开为新项目（默认）</span>
            </label>
            <label className="flex items-center gap-2 text-xs text-primary">
              <input
                type="radio"
                name="clone-placement-mode"
                value="addToProject"
                disabled={formLocked || !addAllowed}
                checked={state.placementMode === 'addToProject'}
                onChange={() => {
                  dispatch({ type: 'setPlacementMode', mode: 'addToProject' });
                  setFieldErrors((prev) => ({ ...prev, placement: undefined }));
                }}
              />
              <span className={addAllowed ? 'text-primary' : 'text-muted'}>
                {addAllowed
                  ? `加入当前项目「${currentProject.project.name}」作为工作目录`
                  : '加入当前项目作为工作目录（需先打开一个未归档项目）'}
              </span>
            </label>
            {fieldErrors.placement && (
              <p role="alert" className="text-xs text-err">
                {fieldErrors.placement}
              </p>
            )}
          </fieldset>

          {fieldErrors.git && (
            <p role="alert" className="text-xs text-err">
              {fieldErrors.git}
            </p>
          )}
          {state.error && (
            <p role="alert" className="break-all rounded-md border border-err/40 bg-subtle px-3 py-2 text-xs text-err">
              {state.error}
            </p>
          )}

          <div className="flex flex-wrap items-center justify-end gap-2 pt-1">
            {activeRunning && (
              <button
                type="button"
                disabled={state.cancelling}
                onClick={() => void handleCancelClone()}
                className={DANGER_BUTTON}
              >
                {state.cancelling ? '正在终止并清理…' : '取消克隆'}
              </button>
            )}
            <button
              type="submit"
              disabled={formLocked || state.gitReadiness?.state === 'missing'}
              className={PRIMARY_BUTTON}
            >
              {state.submitting ? '正在校验并启动…' : activeRunning ? '克隆进行中…' : '开始克隆'}
            </button>
          </div>
        </form>

        {/* 当前无活动卡片时仍可见的状态通知 */}
        {!activeOp && state.notice && (
          <p
            role="status"
            className={`break-all rounded-md bg-subtle px-3 py-2 text-xs ${TONE_TEXT[state.notice.tone]}`}
          >
            {state.notice.text}
          </p>
        )}

        {/* 当前克隆进度与终态操作区 */}
        {activeOp && (
          <ActiveCloneCard
            operation={activeOp}
            projects={projects}
            progressLines={progressLines}
            notice={state.notice}
            retrying={state.retryingRegistrationId === activeOp.id}
            onRetryOriginal={() => void handleRetryRegistration(activeOp.id, null)}
            onRetryAsNewProject={() => void handleRetryRegistration(activeOp.id, { mode: 'newProject' })}
            onDoneClose={onDoneClose ?? onClose}
          />
        )}

        {/* 待处理历史记录（如上次中断的 unknown 或待重试登记的 published） */}
        {actionableRecent.length > 0 && (
          <section aria-label="待核对或待重试的克隆记录" className="border-t border-line pt-3">
            <h3 className="text-xs font-medium text-primary">
              待核对或待重试登记的克隆记录（{actionableRecent.length}）
            </h3>
            <ul className="mt-2 flex flex-col gap-2">
              {actionableRecent.map((item) => {
                const statusView = describeCloneStatus(item.status);
                const retrying = state.retryingRegistrationId === item.id;
                return (
                  <li key={item.id} className="flex flex-col gap-1.5 rounded-lg border border-line bg-base p-3 text-xs">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="break-all font-mono text-primary">{item.targetPath}</span>
                      <span className={`font-medium ${TONE_TEXT[statusView.tone]}`}>{statusView.label}</span>
                    </div>
                    {item.detail && <p className="break-all text-muted">{item.detail}</p>}
                    {item.stagingRetained && (
                      <p className="break-all font-mono text-[11px] text-err">
                        保留的暂存目录（未自动删除）：{item.stagingDir}
                      </p>
                    )}
                    <div className="flex flex-wrap gap-2">
                      {item.status === 'published' && (
                        <>
                          <button
                            type="button"
                            disabled={formLocked || Boolean(state.retryingRegistrationId)}
                            onClick={() => void handleRetryRegistration(item.id, null)}
                            className={PRIMARY_BUTTON}
                          >
                            {retrying ? '正在重试登记…' : '重试登记'}
                          </button>
                          {item.placement.mode === 'addToProject' && (
                            <button
                              type="button"
                              disabled={formLocked || Boolean(state.retryingRegistrationId)}
                              onClick={() => void handleRetryRegistration(item.id, { mode: 'newProject' })}
                              className={BUTTON}
                            >
                              改为打开为新项目
                            </button>
                          )}
                        </>
                      )}
                      <button
                        type="button"
                        disabled={formLocked}
                        onClick={() => dispatch({ type: 'selectRecentOperation', operation: item })}
                        className={BUTTON}
                      >
                        查看详情
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          </section>
        )}
      </div>
    </div>
  );
}

function GitReadinessBanner({
  readiness,
  error,
  onRecheck,
}: {
  readiness: CloneGitReadiness | null | undefined;
  error?: string;
  onRecheck: () => void;
}) {
  if (readiness === undefined) {
    return <p className="rounded-md bg-subtle px-3 py-2 text-xs text-muted">正在检查系统 Git 可用性…</p>;
  }
  if (error) {
    return (
      <div
        role="alert"
        className="flex items-center justify-between gap-2 rounded-md border border-err/40 bg-subtle px-3 py-2 text-xs text-err"
      >
        <span className="break-all">{error}</span>
        <button type="button" onClick={onRecheck} className={BUTTON}>
          重试检查
        </button>
      </div>
    );
  }
  if (readiness === null) return null;
  if (readiness.state === 'missing') {
    return (
      <div role="alert" className="flex flex-col gap-2 rounded-md border border-err/50 bg-subtle p-3 text-xs">
        <p className="font-medium text-err">未检测到系统 Git（Command Line Tools）</p>
        <p className="break-all text-body">{readiness.detail}</p>
        <div>
          <button type="button" onClick={onRecheck} className={BUTTON}>
            重新检查系统 Git
          </button>
        </div>
      </div>
    );
  }
  return (
    <p className="break-all rounded-md bg-subtle px-3 py-2 text-xs text-muted">
      <span className="font-medium text-ok">系统 Git 已就绪</span> ·{' '}
      <span className="font-mono">{readiness.gitPath}</span>（不依赖 Node 工具链）
    </p>
  );
}

function ActiveCloneCard({
  operation,
  projects,
  progressLines,
  notice,
  retrying,
  onRetryOriginal,
  onRetryAsNewProject,
  onDoneClose,
}: {
  operation: CloneOperationView;
  projects: ProjectView[];
  progressLines: string[];
  notice?: { tone: 'ok' | 'err' | 'active'; text: string };
  retrying: boolean;
  onRetryOriginal: () => void;
  onRetryAsNewProject: () => void;
  onDoneClose: () => void;
}) {
  const statusView = describeCloneStatus(operation.status);
  return (
    <section
      aria-label="克隆进度与结果"
      className="flex flex-col gap-2.5 rounded-lg border border-line bg-base p-3.5 text-xs"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className={`font-semibold ${TONE_TEXT[statusView.tone]}`}>{statusView.label}</span>
        <span className="text-muted">{describeClonePlacement(operation.placement, projects)}</span>
      </div>
      <dl className="grid grid-cols-[4.5rem_1fr] gap-x-2 gap-y-1">
        <dt className="text-muted">仓库地址</dt>
        <dd className="break-all font-mono text-body">{operation.sourceUrl}</dd>
        <dt className="text-muted">目标路径</dt>
        <dd className="break-all font-mono text-primary">{operation.targetPath}</dd>
      </dl>

      {notice && (
        <p role="status" className={`break-all ${TONE_TEXT[notice.tone]}`}>
          {notice.text}
        </p>
      )}

      {operation.stagingRetained && (
        <div role="alert" className="rounded-md border border-err/50 bg-subtle p-2.5 text-xs">
          <p className="font-medium text-err">暂存目录仍保留在磁盘（未自动删除）</p>
          <p className="mt-0.5 break-all font-mono text-[11px] text-body">{operation.stagingDir}</p>
        </div>
      )}

      {progressLines.length > 0 && (
        <pre
          role="log"
          aria-label="克隆输出进度"
          className="max-h-40 overflow-auto rounded-md border border-line bg-subtle p-2.5 font-mono text-[11px] whitespace-pre-wrap break-all text-body"
        >
          {progressLines.join('\n')}
        </pre>
      )}

      {operation.status === 'published' && (
        <div className="flex flex-wrap items-center gap-2 pt-1">
          <button type="button" disabled={retrying} onClick={onRetryOriginal} className={PRIMARY_BUTTON}>
            {retrying ? '正在重试登记…' : '重试登记（不重新克隆）'}
          </button>
          {operation.placement.mode === 'addToProject' && (
            <button type="button" disabled={retrying} onClick={onRetryAsNewProject} className={BUTTON}>
              改为打开为新项目
            </button>
          )}
        </div>
      )}

      {operation.status === 'registered' && (
        <div className="flex justify-end pt-1">
          <button type="button" onClick={onDoneClose} className={PRIMARY_BUTTON}>
            完成并进入工作台
          </button>
        </div>
      )}
    </section>
  );
}
