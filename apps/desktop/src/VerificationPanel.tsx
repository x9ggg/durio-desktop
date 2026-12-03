// Verification（票 67、68）：当前 Workspace 最近一个 Task 的 Verification Plan——条目的来源、必需／补充／排除、按改动
// 影响的选择与最近的检查证据——可逐项调整（成为新版本，不需要审批）；以及问题面板中来自验证输出的条目，点击定位到
// 文件。票 68：VerifyReport（与 Run 结束、改动接受分开）、修复预算与停止原因，以及确认需求、延长预算与带缺口结束三个
// 用户决定。展示的一切都经宿主读回；判断都在 verificationView 的纯函数里。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_RUN_CHANGED,
  type AdjustOutcome,
  type DecisionOutcome,
  type FileWatchEvent,
  type Necessity,
  type ProjectView,
  type TaskResults,
  type VerificationView,
  type WorkspaceView,
} from '@durio/protocol';
import type { Editor } from './editorView.ts';
import { LITERAL } from './literalInput.ts';
import { composerTarget } from './runView.ts';
import { createWatchCoalescer } from './watchCoalesce.ts';
import {
  crossWorkspaceEvidenceRows,
  itemRows,
  NECESSITY,
  decisionForms,
  planHeading,
  repairView,
  REPORT_NOTE,
  reportView,
  resultRate,
  VERIFICATION_NOTE,
  submitAdjust,
  submitDecision,
  type Decision,
  verificationProblems,
  type AdjustForm,
  type ItemRow,
} from './verificationView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';
const TONE = { ok: 'text-ok', err: 'text-err', active: 'text-active', muted: 'text-muted' } as const;

/** 当前 Project／Task／Workspace 的 Verification；Run 变化、项目任意根文件变化与回到窗口时经防抖单飞合流重新读取。 */
function useVerification(
  projectId: string | undefined,
  workspaceId: string | undefined,
  taskId: string | null | undefined,
  watchedWorkspaceIds: ReadonlySet<string>,
  onLoaded: (scopeKey: string) => void,
  onError: (scopeKey: string, e: unknown) => void,
) {
  const hasScope = Boolean(projectId || workspaceId || taskId);
  const scopeKey = hasScope ? JSON.stringify([projectId ?? null, workspaceId ?? null, taskId ?? null]) : '';
  const [state, setState] = useState<{ scopeKey: string; view: VerificationView | null }>({
    scopeKey: '',
    view: null,
  });
  const watchedRef = useRef(watchedWorkspaceIds);
  watchedRef.current = watchedWorkspaceIds;
  const coalescer = useMemo(
    () =>
      hasScope
        ? createWatchCoalescer<VerificationView | null>({
            read: () =>
              invoke<VerificationView | null>('verification_view', {
                projectId: projectId ?? null,
                workspaceId: workspaceId ?? null,
                taskId: taskId ?? null,
              }),
            onValue: (next) => {
              setState({ scopeKey, view: next });
              onLoaded(scopeKey);
            },
            onError: (e) => onError(scopeKey, e),
          })
        : undefined,
    [hasScope, scopeKey, projectId, workspaceId, taskId, onLoaded, onError],
  );
  const refresh = useCallback(() => {
    if (!coalescer) {
      setState({ scopeKey: '', view: null });
      return;
    }
    coalescer.refresh();
  }, [coalescer]);
  useEffect(() => {
    if (!coalescer) {
      setState({ scopeKey: '', view: null });
      return;
    }
    let active = true;
    const onWatch = ({ payload }: { payload: FileWatchEvent }) => {
      if (active && watchedRef.current.has(payload.workspaceId)) coalescer.schedule();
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
      subscriptions.forEach((s) => void s.then((unlisten) => unlisten()));
      window.removeEventListener('focus', onEvent);
    };
  }, [coalescer]);
  const view = state.scopeKey === scopeKey ? state.view : null;
  return { view, scopeKey, refresh };
}

export function VerificationPanel({
  workspace,
  project,
  taskId,
  editor,
  onViewChange,
}: {
  workspace: WorkspaceView | null | undefined;
  project?: ProjectView | null;
  taskId?: string | null;
  editor: Editor;
  onViewChange?: (view: VerificationView | null) => void;
}) {
  const [errState, setErrState] = useState<{ scopeKey: string; message?: string }>({ scopeKey: '' });
  const projectId = project?.project.id;
  const workspaceId = composerTarget(workspace).id;
  const watchedWorkspaceIds = useMemo(() => {
    const ids = new Set<string>();
    for (const w of project?.workspaces ?? []) ids.add(w.workspace.id);
    if (workspaceId) ids.add(workspaceId);
    return ids;
  }, [project?.workspaces, workspaceId]);
  const onLoaded = useCallback((loadedScope: string) => {
    setErrState((prev) =>
      prev.scopeKey === loadedScope && prev.message !== undefined ? { scopeKey: loadedScope } : prev,
    );
  }, []);
  const onScopedError = useCallback((failedScope: string, e: unknown) => {
    setErrState({ scopeKey: failedScope, message: String(e) });
  }, []);
  const { view, scopeKey, refresh } = useVerification(
    projectId,
    workspaceId,
    taskId,
    watchedWorkspaceIds,
    onLoaded,
    onScopedError,
  );
  const onViewChangeRef = useRef(onViewChange);
  onViewChangeRef.current = onViewChange;
  useEffect(() => {
    onViewChange?.(view);
  }, [onViewChange, view]);
  useEffect(() => () => onViewChangeRef.current?.(null), []);
  const error = errState.scopeKey === scopeKey ? errState.message : undefined;
  const setError = useCallback((message: string | undefined) => setErrState({ scopeKey, message }), [scopeKey]);
  const failed = useCallback((e: unknown) => setErrState({ scopeKey, message: String(e) }), [scopeKey]);
  const adjust = (key: string, form: AdjustForm) =>
    void submitAdjust((request) => invoke<AdjustOutcome>('adjust_verification', { request }), view, key, form)
      .then(setError, failed)
      .finally(refresh);
  const decide = (kind: Decision, text: string) =>
    void submitDecision((command, request) => invoke<DecisionOutcome>(command, { request }), view, kind, text)
      .then(setError, failed)
      .finally(refresh);
  const problems = verificationProblems(view);
  const crossWorkspaceEvidence = crossWorkspaceEvidenceRows(view);
  return (
    <section aria-label="验证计划与报告" className="flex flex-col gap-1">
      <h2 className="text-sm font-semibold text-primary">验证（Verification）</h2>
      <p className="text-xs text-muted">{VERIFICATION_NOTE}</p>
      <p className="mt-2 text-sm text-primary">{planHeading(view)}</p>
      <p role="status" className="mt-1 text-sm break-all text-err empty:hidden">
        {error}
      </p>
      <ReportSection view={view} decide={decide} />
      <ResultRateSection projectId={projectId} workspaceId={workspaceId} view={view} onError={failed} />
      <ul className="mt-3 flex flex-col gap-3">
        {itemRows(view).map((row) => (
          <ItemView key={row.key} row={row} adjust={adjust} />
        ))}
      </ul>
      {crossWorkspaceEvidence.length > 0 && (
        <div className="mt-4 flex flex-col gap-1 text-xs">
          <p className="font-medium text-primary">同任务其他工作目录的检查证据</p>
          <ul className="flex flex-col gap-2">
            {crossWorkspaceEvidence.map((row) => (
              <li key={row.key} className="rounded-md bg-subtle p-2.5">
                <p className="flex flex-wrap items-baseline gap-2">
                  <span className="rounded border border-line px-1 font-mono text-body">
                    {row.workspaceLabel}
                    {row.workspaceRemoved ? ' · 已移除' : ''}
                  </span>
                  <span className="font-mono break-all text-primary">{row.command}</span>
                  <span className={TONE[row.tone]}>{row.conclusion}</span>
                </p>
                <p className="mt-1 font-mono break-all text-muted">{row.facts}</p>
                {row.notes.map((note) => (
                  <p key={note} className="text-active">
                    {note}
                  </p>
                ))}
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className="mt-4 flex flex-col gap-1 text-xs">
        <p className="font-medium text-primary">
          {problems.heading}（{problems.badge}）
        </p>
        <p className="text-muted">{problems.note}</p>
        <ul className="flex flex-col gap-0.5 font-mono">
          {problems.items.map((item) => (
            <li key={item.key}>
              <button
                type="button"
                onClick={() => void editor.navigate(item.path, item.at, item.workspaceId)}
                className={`text-left break-all ${item.color}`}
              >
                {item.where} {item.message}{' '}
                <span className="text-muted">
                  ［{item.source} · {item.state}］
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}

/** 票 75／148：当前项目（跨工作目录）或单 Workspace 的 Task 结果率；Verification 重新读取后随之重读。 */
function ResultRateSection(props: {
  projectId: string | undefined;
  workspaceId: string | undefined;
  view: VerificationView | null;
  onError: (e: unknown) => void;
}) {
  const { projectId, workspaceId, view, onError } = props;
  const hasScope = Boolean(projectId || workspaceId);
  const scopeKey = hasScope ? JSON.stringify([projectId ?? null, workspaceId ?? null]) : '';
  const [state, setState] = useState<{ scopeKey: string; results: TaskResults | null }>({
    scopeKey: '',
    results: null,
  });
  const coalescer = useMemo(
    () =>
      hasScope
        ? createWatchCoalescer<TaskResults>({
            read: () =>
              invoke<TaskResults>('task_results', {
                projectId: projectId ?? null,
                workspaceId: workspaceId ?? null,
              }),
            onValue: (next) => setState({ scopeKey, results: next }),
            onError,
          })
        : undefined,
    [hasScope, scopeKey, projectId, workspaceId, onError],
  );
  useEffect(() => () => coalescer?.cancel(), [coalescer]);
  useEffect(() => {
    if (!coalescer) {
      setState({ scopeKey: '', results: null });
      return;
    }
    void view;
    coalescer.refresh();
  }, [coalescer, view]);
  const results = state.scopeKey === scopeKey ? state.results : null;
  const rate = resultRate(results);
  return (
    <div className="mt-3 flex flex-col gap-1 rounded-md bg-subtle p-3 text-xs">
      <p className="text-sm font-medium text-primary">{rate.heading}</p>
      <p className="text-muted">{rate.scope}</p>
      <p className="text-muted">{rate.basis}</p>
      {rate.gaps.map((gap) => (
        <p key={gap} className="text-active">
          {gap}
        </p>
      ))}
    </div>
  );
}

function ItemView({ row, adjust }: { row: ItemRow; adjust: (key: string, form: AdjustForm) => void }) {
  const [necessity, setNecessity] = useState<Necessity>('required');
  const [command, setCommand] = useState('');
  const [reason, setReason] = useState('');
  return (
    <li className="rounded-md bg-subtle p-3 text-xs">
      <p className="flex flex-wrap items-baseline gap-2">
        <span className="font-medium text-primary">{row.kind}</span>
        <span className="rounded border border-line px-1 text-body">{row.necessity}</span>
        <span className="font-mono break-all text-body">{row.command}</span>
      </p>
      <p className="mt-1 text-muted">{row.reason}</p>
      <p className="text-muted empty:hidden">{row.selection}</p>
      <p className="text-active empty:hidden">{row.adjustment}</p>
      <ul className="mt-1 font-mono break-all text-muted">
        {row.sources.map((source) => (
          <li key={source}>来源 {source}</li>
        ))}
      </ul>
      <p className={`mt-1 ${TONE[row.evidence.tone]}`}>
        {row.evidence.conclusion} · {row.evidence.outcome}
      </p>
      <p className="font-mono break-all text-muted empty:hidden">{row.evidence.facts}</p>
      <ul className="text-active">
        {row.evidence.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      <form
        className="mt-2 flex flex-wrap items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          adjust(row.key, { necessity, command, reason });
        }}
      >
        <select
          aria-label={`${row.key} 的必需性`}
          value={necessity}
          onChange={(e) => setNecessity(e.target.value as Necessity)}
          className={BUTTON}
        >
          {Object.entries(NECESSITY).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
        <input
          aria-label={`${row.key} 改用的命令`}
          {...LITERAL}
          placeholder="改用的命令（留空沿用）"
          value={command}
          onChange={(e) => setCommand(e.target.value)}
          className="min-w-40 flex-1 rounded-md border border-line px-2 py-1 font-mono"
        />
        <input
          aria-label={`${row.key} 调整理由`}
          placeholder="理由"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          className="min-w-32 flex-1 rounded-md border border-line px-2 py-1"
        />
        <button type="submit" className={BUTTON}>
          调整
        </button>
      </form>
    </li>
  );
}

type Decide = (kind: Decision, text: string) => void;

/** VerifyReport：整体结论、逐项依据与失效原因、修复预算，以及用户决定。 */
function ReportSection({ view, decide }: { view: VerificationView | null; decide: Decide }) {
  const report = reportView(view);
  const repair = repairView(view);
  return (
    <div className="mt-3 rounded-md border border-line p-3 text-xs">
      <p className={`text-sm font-medium ${TONE[report.tone]}`}>{report.heading}</p>
      <p className="text-muted">{REPORT_NOTE}</p>
      <p className="text-err empty:hidden">{report.gaps}</p>
      <p className="text-active empty:hidden">{report.unsaved}</p>
      <ul className="mt-2 flex flex-col gap-1">
        {report.rows.map((row) => (
          <li key={row.key}>
            <span className="text-primary">{row.label}</span> <span className={TONE[row.tone]}>{row.conclusion}</span>{' '}
            <span className="text-muted">{row.basis}</span>
            {[...row.stale, row.held].filter(Boolean).map((line) => (
              <span key={line} className="block text-active">
                {line}
              </span>
            ))}
          </li>
        ))}
      </ul>
      <p className="mt-2 text-body empty:hidden">{repair.summary}</p>
      <p className="text-err empty:hidden">{repair.stop}</p>
      {[...repair.grants, ...report.acceptances].map((line) => (
        <p key={line} className="text-muted">
          {line}
        </p>
      ))}
      <div className="mt-2 flex flex-col gap-1">
        {decisionForms(view).map((form) => (
          <DecisionForm key={form.kind} {...form} decide={decide} />
        ))}
      </div>
    </div>
  );
}

function DecisionForm({ kind, label, hint, decide }: { kind: Decision; label: string; hint: string; decide: Decide }) {
  const [text, setText] = useState('');
  return (
    <form
      className="flex flex-wrap items-center gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        decide(kind, text);
      }}
    >
      <input
        aria-label={`${label}：${hint}`}
        placeholder={hint}
        value={text}
        onChange={(e) => setText(e.target.value)}
        className="min-w-40 flex-1 rounded-md border border-line px-2 py-1"
      />
      <button type="submit" className={BUTTON}>
        {label}
      </button>
    </form>
  );
}
