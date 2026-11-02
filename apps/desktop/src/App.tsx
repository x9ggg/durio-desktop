import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useEffect, useState, type FormEvent } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  type GatewayStatus,
  type GatewayStatusUpdate,
  type StartupReport,
  type Workspace,
} from '@durio/protocol';
import { followGatewayStatus } from './gatewayStatusFeed.ts';
import { viewGateway, type GatewayView } from './gatewayView.ts';
import { RunsPanel } from './RunsPanel.tsx';
import { viewStartup, type StartupView, type StepState } from './startupView.ts';

export function App() {
  const [startup, setStartup] = useState<StartupView>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    invoke<StartupReport>('startup_report').then(
      (report) => setStartup(viewStartup(report)),
      (e: unknown) => setError(`无法读取启动结果：${String(e)}`),
    );
  }, []);

  return (
    <div className="flex min-h-screen flex-col">
      {import.meta.env.DEV && (
        <div className="bg-durio px-4 py-1 text-center text-xs font-medium text-on-durio">
          开发模式 · tauri dev 未签名运行，不代表开发构建的 Keychain／TCC 行为
        </div>
      )}
      <main className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-8">
        <h1 className="text-2xl font-semibold text-primary">durio</h1>
        {error && <p className="text-sm text-err">{error}</p>}
        {startup && <StartupPanel view={startup} />}
        {/* 核心库未就绪时宿主没有启动，依赖它的面板不显示（票 21 启动步骤 ②）。 */}
        {startup && !startup.blocked && (
          <>
            <GatewayPanel />
            <WorkspacePanel />
            <RunsPanel />
          </>
        )}
      </main>
    </div>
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
    <Panel title="启动">
      <StatusLine tone={view.blocked ? 'err' : 'ok'} label={view.title} detail={view.summary} />
      <ol className="mt-3 flex flex-col gap-1 text-sm">
        {view.steps.map((step) => (
          <li key={step.label} className="grid grid-cols-[1rem_7rem_1fr] gap-2">
            <span className={STEP_MARK[step.state].color}>{STEP_MARK[step.state].mark}</span>
            <span className="text-primary">{step.label}</span>
            <span className="break-all text-muted">{step.detail}</span>
          </li>
        ))}
      </ol>
    </Panel>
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

function WorkspacePanel() {
  const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
  const [path, setPath] = useState('');
  const [error, setError] = useState<string>();

  const reload = () => invoke<Workspace[]>('list_workspaces').then(setWorkspaces, (e: unknown) => setError(String(e)));

  useEffect(() => void reload(), []);

  const register = async (e: FormEvent) => {
    e.preventDefault();
    setError(undefined);
    try {
      await invoke<Workspace>('register_workspace', { path });
      setPath('');
      await reload(); // 显示的是宿主从核心库读回的记录。
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <Panel title="Workspace">
      <form onSubmit={register} className="flex gap-2">
        <input
          value={path}
          onChange={(e) => setPath(e.target.value)}
          placeholder="工作目录的绝对路径，例如 /Users/me/code/app"
          className="flex-1 rounded-md border border-line bg-base px-3 py-1.5 font-mono text-sm text-primary outline-none focus:border-brand"
        />
        <button
          type="submit"
          disabled={!path}
          className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          登记
        </button>
      </form>
      {error && <p className="mt-2 text-sm text-err">{error}</p>}
      <ul className="mt-4 flex flex-col gap-2">
        {workspaces.length === 0 && <li className="text-sm text-muted">尚未登记 Workspace</li>}
        {workspaces.map((w) => (
          <li key={w.id} className="rounded-md bg-subtle px-3 py-2">
            <p className="font-mono text-sm text-primary">{w.rootPath}</p>
            <p className="text-xs text-muted">登记于 {new Date(w.registeredAt).toLocaleString('zh-CN')}</p>
          </li>
        ))}
      </ul>
    </Panel>
  );
}
