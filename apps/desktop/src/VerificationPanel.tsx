// Verification（票 67、68、184）：当前 Workspace 最近一个 Task 的 Verification Plan——条目的来源、必需／补充／排除、按改动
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
import {
  Button,
  cx,
  Icon,
  IconButton,
  Notice,
  Select,
  StatList,
  Tag,
  type IconName,
  type StatListItem,
} from './ui/index.ts';
import {
  crossWorkspaceEvidenceRows,
  decisionForms,
  itemRows,
  NECESSITY,
  planHeading,
  repairView,
  REPORT_NOTE,
  reportView,
  resultRate,
  splitVerificationItems,
  submitAdjust,
  submitDecision,
  VERIFICATION_NOTE,
  verificationProblems,
  verifyReportSummary,
  type AdjustForm,
  type Decision,
  type ItemRow,
  type Tone,
} from './verificationView.ts';
import { createWatchCoalescer } from './watchCoalesce.ts';

const NECESSITY_OPTIONS = (Object.entries(NECESSITY) as Array<[Necessity, string]>).map(([value, label]) => ({
  value,
  label,
}));

function toneIcon(tone: Tone): { icon: IconName; cls: string } {
  if (tone === 'ok') return { icon: 'check', cls: 'du-vr-ok' };
  if (tone === 'err') return { icon: 'x', cls: 'du-vr-err' };
  return { icon: 'circle-dashed', cls: 'du-vr-unverified' };
}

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
  const [showNotes, setShowNotes] = useState(false);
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

  const summary = verifyReportSummary(view);
  const report = reportView(view);
  const repair = repairView(view);
  const allRows = itemRows(view);
  const { checks, requirements } = splitVerificationItems(allRows);
  const problems = verificationProblems(view);
  const crossWorkspaceEvidence = crossWorkspaceEvidenceRows(view);
  const forms = decisionForms(view);
  const verdictVisual = toneIcon(summary.verdictTone);

  return (
    <section aria-label="验证计划与报告" className="du-rpanel-section">
      {error && (
        <Notice tone="err" className="du-rpanel-notice">
          {error}
        </Notice>
      )}

      <div className="du-vr">
        <div className="du-vr-h">
          <div className="min-w-0">
            <div className="du-vr-t">验证报告{summary.planVersion !== null ? ` · v${summary.planVersion}` : ''}</div>
            <div className="du-vr-sum">
              <span className="du-vr-ok">{summary.passed} 项通过</span>
              <span className="du-vr-err">{summary.failed} 项失败</span>
              <span className="du-vr-unverified">{summary.unverified} 项未验证</span>
            </div>
          </div>
          <div className="flex items-center gap-1 shrink-0">
            <IconButton
              icon="info"
              size="sm"
              active={showNotes}
              aria-pressed={showNotes}
              label="验证口径说明"
              onClick={() => setShowNotes((v) => !v)}
            />
            <IconButton icon="refresh" size="sm" label="刷新验证" onClick={refresh} />
          </div>
        </div>

        <div className="px-3 py-2 text-xs text-muted border-b border-line">
          <p className="text-primary">{planHeading(view)}</p>
          {showNotes && (
            <div className="mt-1.5 flex flex-col gap-1 text-muted">
              <p>{VERIFICATION_NOTE}</p>
              <p>{REPORT_NOTE}</p>
            </div>
          )}
        </div>

        {(report.gaps || report.unsaved) && (
          <div className="flex flex-col gap-2 px-3 py-2 border-b border-line">
            {report.gaps && (
              <Notice tone="err" className="du-rpanel-notice">
                {report.gaps}
              </Notice>
            )}
            {report.unsaved && (
              <Notice tone="warn" className="du-rpanel-notice">
                {report.unsaved}
              </Notice>
            )}
          </div>
        )}

        {checks.length > 0 && (
          <div className="du-vr-sec">
            <div className="du-vr-sh">自动检查项（{checks.length}）</div>
            {checks.map((row) => (
              <VerifyItemRow key={row.key} row={row} adjust={adjust} />
            ))}
          </div>
        )}

        {requirements.length > 0 && (
          <div className="du-vr-sec">
            <div className="du-vr-sh">需求关联项（{requirements.length}）</div>
            {requirements.map((row) => (
              <VerifyItemRow key={row.key} row={row} adjust={adjust} />
            ))}
          </div>
        )}

        <div className="du-vr-foot">
          <Icon name={verdictVisual.icon} size={14} className={verdictVisual.cls} />
          <div className="du-vr-verdict min-w-0 flex-1">
            <p className="text-primary">{report.heading}</p>
            {repair.summary && <p className="mt-0.5 text-xs text-muted">{repair.summary}</p>}
          </div>
        </div>
      </div>

      {repair.stop && (
        <Notice tone="warn" title="自动修复已停止" className="du-rpanel-notice">
          {repair.stop}
        </Notice>
      )}

      {[...repair.grants, ...report.acceptances].map((line) => (
        <Notice key={line} tone="info" className="du-rpanel-notice">
          {line}
        </Notice>
      ))}

      {forms.length > 0 && (
        <div className="du-rpanel-card text-xs">
          <div className="du-nav-h">
            <span>用户决定</span>
          </div>
          <div className="flex flex-col gap-2">
            {forms.map((form) => (
              <DecisionForm key={form.kind} {...form} decide={decide} />
            ))}
          </div>
        </div>
      )}

      <ResultRateSection projectId={projectId} workspaceId={workspaceId} view={view} onError={failed} />

      {crossWorkspaceEvidence.length > 0 && (
        <div className="du-vr">
          <div className="du-vr-sec">
            <div className="du-vr-sh">同任务其他工作目录的检查证据（{crossWorkspaceEvidence.length}）</div>
            <ul className="flex flex-col gap-2 p-3 text-xs">
              {crossWorkspaceEvidence.map((row) => {
                const visual = toneIcon(row.tone);
                return (
                  <li key={row.key} className="du-rpanel-card">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Icon name={visual.icon} size={14} className={visual.cls} />
                      <Tag tone="outline" className={cx('du-rp-tag-wrap', row.workspaceRemoved && 'du-rp-tag-err')}>
                        {row.workspaceLabel}
                        {row.workspaceRemoved ? ' · 已移除' : ''}
                      </Tag>
                      <span className="font-mono break-all text-primary">{row.command}</span>
                      <span className={cx('ml-auto font-medium', visual.cls)}>{row.conclusion}</span>
                    </div>
                    <p className="font-mono break-all text-muted">{row.facts}</p>
                    {row.notes.map((note) => (
                      <p key={note} className="text-active">
                        {note}
                      </p>
                    ))}
                  </li>
                );
              })}
            </ul>
          </div>
        </div>
      )}

      <div className="du-rpanel-card text-xs">
        <div className="du-nav-h du-nav-h-row">
          <span>
            {problems.heading}（{problems.badge}）
          </span>
        </div>
        <p className="text-muted">{problems.note}</p>
        {problems.items.length > 0 && (
          <ul className="flex flex-col gap-1 min-w-0">
            {problems.items.map((item) => (
              <li key={item.key} className="min-w-0">
                <div className="du-change-row">
                  <button
                    type="button"
                    onClick={() => void editor.navigate(item.path, item.at, item.workspaceId)}
                    className="du-change"
                    title={`${item.where} ${item.message}`}
                  >
                    <Icon name="alert" size={14} />
                    <span className="du-change-p">
                      <span className="du-change-name">{item.where}</span>
                      <span className="du-change-dir"> {item.message}</span>
                    </span>
                  </button>
                </div>
                <div className="du-change-meta">
                  <Tag tone="outline" className={item.stale ? undefined : 'du-rp-tag-err'}>
                    {item.state}
                  </Tag>
                  <span className="font-mono text-muted break-all">{item.source}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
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
  const statItems: StatListItem[] = [
    { id: 'rate-heading', label: 'Task 结果率', value: rate.heading.replace(/^Task 结果率：/, '') },
    ...(rate.scope ? [{ id: 'rate-scope', label: '统计范围', value: rate.scope }] : []),
    { id: 'rate-basis', label: '口径', value: rate.basis },
  ];
  return (
    <div className="du-rpanel-card text-xs">
      <StatList items={statItems} />
      {rate.gaps.map((gap) => (
        <p key={gap} className="text-active">
          {gap}
        </p>
      ))}
    </div>
  );
}

function VerifyItemRow({ row, adjust }: { row: ItemRow; adjust: (key: string, form: AdjustForm) => void }) {
  const [open, setOpen] = useState(row.evidence.tone === 'err');
  const [necessity, setNecessity] = useState<Necessity>('required');
  const [command, setCommand] = useState('');
  const [reason, setReason] = useState('');
  const visual = toneIcon(row.evidence.tone);

  return (
    <div className={cx(row.evidence.tone === 'err' && 'du-vr-row-err')}>
      <button type="button" className="du-vr-head" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        <span className={cx('du-vr-ic', visual.cls)}>
          <Icon name={visual.icon} size={14} />
        </span>
        <span className="du-vr-l">{row.kind}</span>
        <span className="du-vr-d" title={row.command}>
          {row.command}
        </span>
        <span className="du-vr-v">{row.evidence.conclusion}</span>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
      </button>

      {open && (
        <div className="du-vr-body text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            <Tag tone="outline">{row.necessity}</Tag>
            {row.selection && <span className="text-muted">{row.selection}</span>}
          </div>
          {row.reason && <p className="du-vr-note">{row.reason}</p>}
          {row.adjustment && <p className="text-active">{row.adjustment}</p>}
          <div className="du-tool-body">
            <p className="text-primary">
              {row.evidence.conclusion} · {row.evidence.outcome}
            </p>
            {row.evidence.facts && <p className="mt-1 font-mono break-all text-muted">{row.evidence.facts}</p>}
            {row.evidence.notes.length > 0 && (
              <ul className="mt-1 flex flex-col gap-0.5 text-active">
                {row.evidence.notes.map((note) => (
                  <li key={note}>{note}</li>
                ))}
              </ul>
            )}
            {row.sources.length > 0 && (
              <ul className="mt-1 font-mono break-all text-muted">
                {row.sources.map((source) => (
                  <li key={source}>来源 {source}</li>
                ))}
              </ul>
            )}
          </div>
          <form
            className="du-vr-form"
            onSubmit={(event) => {
              event.preventDefault();
              adjust(row.key, { necessity, command, reason });
            }}
          >
            <Select
              label={`${row.key} 的必需性`}
              value={necessity}
              onChange={(next) => setNecessity(next as Necessity)}
              options={NECESSITY_OPTIONS}
            />
            <div className="du-field-box">
              <input
                aria-label={`${row.key} 改用的命令`}
                {...LITERAL}
                placeholder="改用的命令（留空沿用）"
                value={command}
                onChange={(e) => setCommand(e.target.value)}
                className="du-field-mono"
              />
            </div>
            <div className="du-field-box">
              <input
                aria-label={`${row.key} 调整理由`}
                placeholder="理由"
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
            </div>
            <Button type="submit" size="sm">
              调整
            </Button>
          </form>
        </div>
      )}
    </div>
  );
}

type Decide = (kind: Decision, text: string) => void;

function DecisionForm({ kind, label, hint, decide }: { kind: Decision; label: string; hint: string; decide: Decide }) {
  const [text, setText] = useState('');
  return (
    <form
      className="du-vr-form"
      onSubmit={(event) => {
        event.preventDefault();
        decide(kind, text);
      }}
    >
      <div className="du-field-box">
        <input
          aria-label={`${label}：${hint}`}
          placeholder={hint}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      </div>
      <Button type="submit" size="sm" variant={kind === 'end' ? 'danger' : 'default'}>
        {label}
      </Button>
    </form>
  );
}
