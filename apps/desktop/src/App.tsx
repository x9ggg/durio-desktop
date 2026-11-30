import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useEffect, useMemo, useState } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  type AttachmentRequest,
  type GatewayStatus,
  type GatewayStatusUpdate,
  type OpenWorkspace,
  type SnapshotRestored,
  type SnapshotRestoreOptions,
  type StartupProgress,
  type WorkspaceView,
} from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway, type GatewayView } from './gatewayView.ts';
import { EditorPanel, useEditor } from './EditorPanel.tsx';
import { QuitPanel } from './QuitPanel.tsx';
import { FilesPanel, useFiles } from './FilesPanel.tsx';
import { ModelServicePanel } from './ModelServicePanel.tsx';
import { ReviewPanel } from './ReviewPanel.tsx';
import type { ReviewSession } from './gitChangesView.ts';
import { RunsPanel } from './RunsPanel.tsx';
import { TerminalPanel } from './TerminalPanel.tsx';
import { ToolchainPanel } from './ToolchainPanel.tsx';
import { VerificationPanel } from './VerificationPanel.tsx';
import { addAttachment, removeAttachment, prefillDraft, type TurnDraft, type NextTurn } from './turnContextView.ts';
import { confirmSnapshotRestore, viewSnapshotChoices } from './snapshotRestoreView.ts';
import {
  exportNotice,
  viewStartup,
  viewStartupProgress,
  type StartupStep,
  type StartupView,
  type StepState,
} from './startupView.ts';
import type { Tone } from './runView.ts';
import {
  activeWorkbench,
  followWorkbench,
  workbenchPanel,
  type CurrentView,
  type WorkbenchState,
} from './workspaceView.ts';

export function App() {
  const [startup, setStartup] = useState<StartupView>();
  const [progress, setProgress] = useState<RunningStartup>({ state: 'running', step: 'data', migration: null });
  const [failure, setFailure] = useState<string>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;
    void followStartup(
      () => active,
      setProgress,
      (progress) => {
        if (progress.state === 'finished') setStartup(viewStartup(progress.report));
        else setFailure(progress.detail);
      },
    ).catch((error: unknown) => {
      if (active) setError(`无法读取启动结果：${String(error)}`);
    });
    return () => {
      active = false;
    };
  }, []);

  return (
    <div className="flex min-h-screen flex-col">
      <DevelopmentBanner />
      <main className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-8">
        <h1 className="text-2xl font-semibold text-primary">durio</h1>
        {!startup && !error && !failure && (
          <p role="status" className="text-sm text-muted">
            {viewStartupProgress(progress)}
          </p>
        )}
        <p className="text-sm text-err empty:hidden">{error}</p>
        {startup && <Started view={startup} />}
        {failure && (
          <Panel title="启动诊断">
            <StatusLine tone="err" label="启动已阻止" detail={failure} />
            <DiagnosticsExport />
          </Panel>
        )}
        {(startup?.blocked || failure) && <QuitPanel />}
      </main>
    </div>
  );
}

type RunningStartup = Extract<StartupProgress, { state: 'running' }>;

/** 每次等到与上次看到的不同的进度；迁移的每一步都会单独送达。 */
async function followStartup(
  active: () => boolean,
  step: (progress: RunningStartup) => void,
  finished: (result: Exclude<StartupProgress, { state: 'running' }>) => void,
) {
  let after: StartupProgress | null = null;
  while (active()) {
    const progress: StartupProgress = await invoke('startup_report', { after });
    if (!active()) return;
    if (progress.state !== 'running') {
      finished(progress);
      return;
    }
    after = progress;
    step(progress);
  }
}

function DevelopmentBanner() {
  if (!import.meta.env.DEV) return null;
  return (
    <div className="bg-durio px-4 py-1 text-center text-xs font-medium text-on-durio">
      开发模式 · tauri dev 未签名运行，不代表开发构建的 Keychain／TCC 行为
    </div>
  );
}

/** 读到启动结果之后：启动诊断，以及宿主就绪时依赖它的面板。 */
function Started({ view }: { view: StartupView }) {
  return (
    <>
      <StartupPanel view={view} />
      {view.blocked && view.snapshotRestore && <SnapshotRestorePanel />}
      {/* 核心库未就绪时宿主没有启动，依赖它的面板不显示（票 21 启动步骤 ②）。 */}
      {!view.blocked && (
        <>
          <GatewayPanel />
          <ModelServicePanel />
          <ToolchainPanel />
          <Workbench />
        </>
      )}
    </>
  );
}

function Panel({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">{title}</h2>
      {children}
    </section>
  );
}

const STEP_MARK: Record<StepState, { mark: string; color: string }> = {
  done: { mark: '✓', color: 'text-ok' },
  warn: { mark: '!', color: 'text-active' },
  failed: { mark: '✕', color: 'text-err' },
  skipped: { mark: '–', color: 'text-muted' },
  notReached: { mark: '·', color: 'text-muted' },
};

function StartupPanel({ view }: { view: StartupView }) {
  return (
    <Panel title="启动诊断">
      <StatusLine
        tone={view.blocked ? 'err' : view.degraded ? 'active' : 'ok'}
        label={view.title}
        detail={view.summary}
      />
      <StartupSteps steps={view.steps} />
      <DiagnosticsExport />
    </Panel>
  );
}

/** 快照恢复（票 115）：列表、不可选原因与确认文案来自视图函数；成功后宿主重新启动应用。 */
function SnapshotRestorePanel() {
  const [options, setOptions] = useState<SnapshotRestoreOptions>();
  const [chosen, setChosen] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: Tone; label: string; detail: string }>();
  useEffect(() => {
    invoke<SnapshotRestoreOptions>('snapshot_restore_options').then(setOptions, (error: unknown) =>
      setNotice({ tone: 'err', label: '无法列出迁移前快照', detail: String(error) }),
    );
  }, []);
  const view = useMemo(() => options && viewSnapshotChoices(options), [options]);
  const confirm = options && chosen ? confirmSnapshotRestore(options, chosen) : undefined;
  async function restore(name: string) {
    setBusy(true);
    try {
      const restored = await invoke<SnapshotRestored>('restore_snapshot', { name });
      setNotice({
        tone: 'active',
        label: '快照恢复已完成',
        detail: `被替换的核心库保留在 ${restored.replaced}；正在重新启动…`,
      });
    } catch (error) {
      setNotice({ tone: 'err', label: '快照恢复未完成', detail: String(error) });
      setBusy(false);
    }
    setChosen(undefined);
  }
  return (
    <Panel title="快照恢复">
      {notice && <StatusLine tone={notice.tone} label={notice.label} detail={notice.detail} />}
      {view?.empty && <p className="text-sm text-muted">{view.empty}</p>}
      <ul className="mt-2 flex flex-col gap-1 text-sm">
        {view?.choices.map((choice) => (
          <li key={choice.name} className="flex items-center gap-3">
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={!choice.selectable || busy}
              onClick={() => setChosen(choice.name)}
            >
              选择
            </button>
            <span className="text-primary">{choice.label}</span>
            {choice.reason && <span className="text-muted">{choice.reason}</span>}
          </li>
        ))}
      </ul>
      {chosen && confirm && (
        <div role="alertdialog" aria-label={confirm.title} className="mt-3 rounded border border-line p-3 text-sm">
          <p className="font-medium text-primary">{confirm.title}</p>
          {confirm.lines.map((line) => (
            <p key={line} className="mt-1 text-muted">
              {line}
            </p>
          ))}
          <div className="mt-3 flex gap-2">
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={busy}
              onClick={() => void restore(chosen)}
            >
              {busy ? '正在恢复…' : '恢复'}
            </button>
            <button
              type="button"
              className="rounded border border-line px-3 py-1 disabled:opacity-50"
              disabled={busy}
              onClick={() => setChosen(undefined)}
            >
              取消
            </button>
          </div>
        </div>
      )}
    </Panel>
  );
}

export function DiagnosticsExport() {
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ tone: Tone; detail: string }>();
  async function save() {
    setBusy(true);
    setNotice(undefined);
    try {
      setNotice(exportNotice(await invoke<string | null>('export_diagnostics')));
    } catch (error) {
      setNotice({ tone: 'err', detail: String(error) });
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="mt-3 flex flex-col gap-2 text-sm">
      <button
        type="button"
        className="self-start rounded border border-line px-3 py-1 disabled:opacity-50"
        disabled={busy}
        onClick={() => void save()}
      >
        {busy ? '正在导出诊断包…' : '导出诊断包'}
      </button>
      {notice && <StatusLine tone={notice.tone} label="诊断包" detail={notice.detail} />}
      <p className="text-muted">系统崩溃报告位于 ~/Library/Logs/DiagnosticReports。</p>
    </div>
  );
}

function StartupSteps({ steps }: { steps: StartupStep[] }) {
  return (
    <ol className="mt-3 flex flex-col gap-1 text-sm">
      {steps.map((step) => (
        <li key={step.label}>
          <div className="grid grid-cols-[1rem_7rem_1fr] gap-2">
            <span className={STEP_MARK[step.state].color}>{STEP_MARK[step.state].mark}</span>
            <span className="text-primary">{step.label}</span>
            <span className="break-all text-muted">{step.detail}</span>
          </div>
          {step.children && (
            <div className="ml-6 mb-2">
              <StartupSteps steps={step.children} />
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}

function GatewayPanel() {
  const [status, setStatus] = useState<GatewayStatus>();
  const [error, setError] = useState<string>();

  useEffect(
    () =>
      followGatewayStatus(
        {
          subscribe: (onEvent) => listen<GatewayStatusUpdate>(EVENT_GATEWAY_STATUS, (event) => onEvent(event.payload)),
          snapshot: () => invoke<GatewayStatusUpdate>('gateway_status'),
        },
        (update) => setStatus(update.status),
        (e) => setError(`无法读取宿主状态：${String(e)}`),
      ),
    [],
  );

  return (
    <Panel title="Gateway 连接">
      {error && <p className="mb-2 text-sm text-err">{error}</p>}
      {status ? <GatewayDetail status={status} /> : <p className="text-sm text-muted">正在读取宿主状态…</p>}
    </Panel>
  );
}

function GatewayDetail({ status }: { status: GatewayStatus }) {
  const view = viewGateway(status);
  return (
    <div className="flex flex-col gap-3">
      <StatusLine tone={view.tone} label={view.label} detail={view.detail} />
      {view.facts.length > 0 && (
        <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
          {view.facts.map(([term, value]) => (
            <Fragment key={term}>
              <dt>{term}</dt>
              <dd>{value}</dd>
            </Fragment>
          ))}
        </dl>
      )}
      <p className="rounded-md bg-subtle px-3 py-2 text-sm text-body">Agent 执行 · {view.agent}</p>
    </div>
  );
}

function StatusLine({ tone, label, detail }: Pick<GatewayView, 'tone' | 'label' | 'detail'>) {
  const color = { ok: 'bg-ok', err: 'bg-err', active: 'bg-active' }[tone];
  return (
    <p className="flex items-start gap-2 text-sm">
      <span className={`mt-1.5 size-2 shrink-0 rounded-full ${color}`} />
      <span className="shrink-0 font-medium text-primary">{label}</span>
      <span className="text-muted">{detail}</span>
    </p>
  );
}

/** 工作台：当前 Workspace（宿主读回）、「打开文件夹」，以及发往当前 Workspace 的 Run。 */
function Workbench() {
  const [state, setState] = useState<WorkbenchState>({ current: undefined, opening: false });
  const [error, setError] = useState<string>();
  const bench = useMemo(
    () =>
      followWorkbench(
        {
          current: () => invoke<WorkspaceView | null>('current_workspace'),
          open: () => invoke<OpenWorkspace>('open_workspace'),
          takeRequested: () => invoke<OpenWorkspace | null>('open_requested_workspace'),
        },
        (next) => {
          setState(next);
          setError(undefined);
        },
        (e) => setError(`无法读取当前 Workspace：${String(e)}`),
      ),
    [],
  );

  useWorkspaceEvents(bench);

  const editor = useEditor(state.current);
  const files = useFiles(state.current, editor.state, editor.editor, editor.binding);
  const next = useNextTurn(state.current?.workspace.id);
  const [reviewSession, setReviewSession] = useState<ReviewSession>({ state: 'none' });
  const panel = workbenchPanel(state, error);
  return (
    <>
      <Panel title="工作台">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => void bench.open()}
            disabled={panel.button.disabled}
            className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
          >
            {panel.button.label}
          </button>
          <p className={`text-sm break-all empty:hidden ${panel.notice.className}`}>{panel.notice.text}</p>
        </div>
        <p className="mt-2 text-sm text-err empty:hidden">{panel.error}</p>
        <CurrentWorkspace view={panel.current} />
      </Panel>
      <FilesPanel files={files} editor={editor.editor} onAttach={next.attach} />
      <EditorPanel workspace={state.current} {...editor} />
      <QuitPanel {...editor} />
      <RunsPanel
        workspace={state.current}
        buffers={editor}
        next={next}
        onRefused={() => void bench.refresh()}
        onReviewSession={setReviewSession}
      />
      <TerminalPanel workspace={state.current} />
      <ReviewPanel
        workspace={state.current}
        git={files.git}
        gitPanel={files.gitPanel}
        refreshGit={files.control.git.refresh}
        rereadGit={files.control.git.reread}
        session={reviewSession}
        buffers={editor}
        draft={next}
        resolve={next.prefill}
      />
      <VerificationPanel workspace={state.current} editor={editor.editor} />
    </>
  );
}

function useWorkspaceEvents(bench: ReturnType<typeof followWorkbench>) {
  useEffect(() => {
    const active = activeWorkbench(bench);
    const refresh = active.refresh;
    const subscription = listen('workspace-open-requested', active.receive);
    void subscription.then(refresh, refresh);
    window.addEventListener('focus', refresh);
    return () => {
      active.close();
      window.removeEventListener('focus', refresh);
      void subscription.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [bench]);
}

/** 加入下一 Turn 的附件（票 60），随当前 Workspace 清空。 */
function useNextTurn(workspaceId: string | undefined): NextTurn {
  const [draft, setDraft] = useState<TurnDraft>({ input: '', attachments: [] });
  const clear = () => setDraft({ input: '', attachments: [] });
  useEffect(() => setDraft((current) => ({ ...current, attachments: [] })), [workspaceId]);
  return {
    ...draft,
    edit: (input) => setDraft((current) => ({ ...current, input })),
    prefill: (incoming) => setDraft((current) => prefillDraft(current, incoming)),
    attach: (attachment: AttachmentRequest | undefined) =>
      setDraft((current) => ({ ...current, attachments: addAttachment(current.attachments, attachment) })),
    remove: (index: number) =>
      setDraft((current) => ({ ...current, attachments: removeAttachment(current.attachments, index) })),
    clear,
  };
}

function CurrentWorkspace({ view }: { view: CurrentView }) {
  if (!view.shown) return <p className="mt-4 text-sm text-muted">{view.message}</p>;
  return (
    <div className="mt-4 flex flex-col gap-2 rounded-md bg-subtle px-3 py-2">
      <p className="font-mono text-sm break-all text-primary">{view.root}</p>
      <StatusLine tone={view.status.tone} label={view.status.label} detail={view.status.detail} />
      <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
        {view.facts.map(([term, value]) => (
          <Fragment key={term}>
            <dt>{term}</dt>
            <dd>{value}</dd>
          </Fragment>
        ))}
      </dl>
    </div>
  );
}
