// 发送一句话、查看 Run 与其 Trace。展示的 Run、请求与响应全部经宿主命令从核心库／Blob 库读取。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Fragment, useEffect, useMemo, useState, type FormEvent } from 'react';
import {
  EVENT_GATEWAY_STATUS,
  EVENT_RUN_CHANGED,
  EVENT_RUN_OUTPUT,
  type AttemptRecords,
  type AttemptView,
  type RunDetail,
  type RunOutputUpdate,
  type RunReadiness,
  type RunSummary,
  type Workspace,
} from '@durio/protocol';
import { attemptLabel, describeRun, latestOnly, prettyBody, runOutput, traceState, usageRows } from './runView.ts';

const toneColor = { ok: 'bg-ok', err: 'bg-err', active: 'bg-active' };

/** 宿主的 Run 列表、实时输出与派发条件；收到宿主事件后重新查询。 */
function useHostRuns() {
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const [live, setLive] = useState<Record<string, string>>({});
  const [readiness, setReadiness] = useState<RunReadiness>();
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState<string>();
  const readRuns = useMemo(() => latestOnly<RunSummary[]>(), []);

  useEffect(() => {
    const refresh = () => {
      setRevision((r) => r + 1);
      readRuns(() => invoke<RunSummary[]>('list_runs'), setRuns).catch((e: unknown) => setError(String(e)));
    };
    const ready = () => invoke<RunReadiness>('run_readiness').then(setReadiness, (e: unknown) => setError(String(e)));
    const subscriptions = [
      listen(EVENT_RUN_CHANGED, refresh),
      listen<RunOutputUpdate>(EVENT_RUN_OUTPUT, ({ payload }) =>
        setLive((current) => ({ ...current, [payload.runId]: payload.text })),
      ),
      listen(EVENT_GATEWAY_STATUS, () => void ready()),
    ];
    Promise.all(subscriptions).then(() => {
      refresh();
      void ready();
    });
    return () => subscriptions.forEach((s) => void s.then((unlisten) => unlisten()));
  }, [readRuns]);

  return { runs, live, readiness, revision, error };
}

export function RunsPanel() {
  const { runs, live, readiness, revision, error } = useHostRuns();
  const [selected, setSelected] = useState<string>();

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">发送一句话</h2>
      <Composer readiness={readiness} onStarted={setSelected} />
      {error && <p className="mt-2 text-sm text-err">{error}</p>}
      <ul className="mt-4 flex flex-col gap-2">
        {runs.map((run) => (
          <RunRow key={run.id} run={run} live={live[run.id]} selected={run.id === selected} onSelect={setSelected} />
        ))}
      </ul>
      {selected && <RunTrace runId={selected} revision={revision} />}
    </section>
  );
}

function Composer({ readiness, onStarted }: { readiness?: RunReadiness; onStarted: (runId: string) => void }) {
  const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
  const [workspaceId, setWorkspaceId] = useState('');
  const [input, setInput] = useState('');
  const [error, setError] = useState<string>();
  const loadWorkspaces = () => invoke<Workspace[]>('list_workspaces').then(setWorkspaces, (e) => setError(String(e)));

  useEffect(() => void loadWorkspaces(), []);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(undefined);
    try {
      const run = await invoke<RunSummary>('start_run', { workspaceId: workspaceId || workspaces[0]?.id, input });
      setInput('');
      onStarted(run.id);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <ModelLine readiness={readiness} />
      <div className="flex gap-2">
        <select
          value={workspaceId}
          onChange={(e) => setWorkspaceId(e.target.value)}
          onFocus={() => void loadWorkspaces()}
          className="max-w-64 rounded-md border border-line bg-base px-2 py-1.5 font-mono text-xs text-primary"
        >
          {workspaces.map((w) => (
            <option key={w.id} value={w.id}>
              {w.rootPath}
            </option>
          ))}
        </select>
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="对 Pi 说一句话"
          className="flex-1 rounded-md border border-line bg-base px-3 py-1.5 text-sm text-primary outline-none focus:border-brand"
        />
        <button
          type="submit"
          disabled={!input.trim() || readiness?.blocked !== null || workspaces.length === 0}
          className="rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          发送
        </button>
      </div>
      {error && <p className="text-sm text-err">{error}</p>}
    </form>
  );
}

function ModelLine({ readiness }: { readiness?: RunReadiness }) {
  const service = readiness?.modelService;
  const model = service
    ? `${service.label} · ${service.modelId} · ${service.protocol}（凭证：${service.credentialSource}）`
    : '';
  return (
    <p className="rounded-md bg-subtle px-3 py-2 text-xs text-body">
      {readiness?.blocked ? `不可派发 Run：${readiness.blocked}` : `可派发 · Pi SDK 经宿主中继 · ${model}`}
    </p>
  );
}

function RunRow(props: { run: RunSummary; live?: string; selected: boolean; onSelect: (id: string) => void }) {
  const { run } = props;
  const status = describeRun(run.status);
  return (
    <li
      onClick={() => props.onSelect(run.id)}
      className={`cursor-pointer rounded-md px-3 py-2 ${props.selected ? 'bg-subtle ring-1 ring-brand' : 'bg-subtle'}`}
    >
      <p className="flex items-start gap-2 text-sm">
        <span className={`mt-1.5 size-2 shrink-0 rounded-full ${toneColor[status.tone]}`} />
        <span className="shrink-0 font-medium text-primary">{status.label}</span>
        <span className="truncate text-muted">{run.input}</span>
      </p>
      <p className="mt-1 whitespace-pre-wrap text-sm text-body">{runOutput(run, props.live)}</p>
      <p className="mt-1 text-xs text-muted">
        {status.detail} {run.traceGap && <span className="text-err">Trace {traceState(run, [])}</span>}
      </p>
    </li>
  );
}

/** 选中 Run 的 Provider Binding 与逐次模型调用；Run 有变化时重新从宿主读取。 */
function RunTrace({ runId, revision }: { runId: string; revision: number }) {
  const [detail, setDetail] = useState<RunDetail | null>();
  const read = useMemo(() => latestOnly<RunDetail | null>(), []);

  useEffect(
    () => void read(() => invoke<RunDetail | null>('run_detail', { runId }), setDetail),
    [runId, revision, read],
  );

  if (!detail) return <p className="mt-4 text-sm text-muted">正在读取 Run 记录…</p>;
  const attempts = detail.modelRequests.flatMap((r) => r.attempts);
  const b = detail.binding;
  return (
    <div className="mt-4 flex flex-col gap-3 border-t border-line pt-4">
      <h3 className="text-sm font-semibold text-primary">Trace · {traceState(detail.run, attempts)}</h3>
      <Facts
        facts={[
          ['Provider', `${b.agentProvider} · ${b.sdkPackage} ${b.sdkVersion} · adapter ${b.adapterVersion}`],
          ['模型服务', `${b.modelService} · ${b.modelId} · ${b.protocol}`],
          ['上游', b.upstreamBaseUrl],
          ['中继端点', b.relayEndpoint],
        ]}
      />
      {detail.modelRequests.map((request) => (
        <div key={request.id} className="flex flex-col gap-2">
          <p className="text-xs font-medium text-primary">模型调用 #{request.seq}</p>
          {request.attempts.map((attempt) => (
            <AttemptCard key={attempt.id} attempt={attempt} />
          ))}
        </div>
      ))}
    </div>
  );
}

function Facts({ facts }: { facts: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1 font-mono text-xs text-muted">
      {facts.map(([term, value]) => (
        <Fragment key={term}>
          <dt>{term}</dt>
          <dd className="break-all">{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}

function AttemptCard({ attempt }: { attempt: AttemptView }) {
  const [records, setRecords] = useState<AttemptRecords>();
  const [error, setError] = useState<string>();
  const usage = usageRows(attempt.usage);
  const open = () =>
    invoke<AttemptRecords>('attempt_records', { attemptId: attempt.id }).then(setRecords, (e) => setError(String(e)));

  return (
    <div className="rounded-md bg-subtle p-3 text-xs">
      <p className="text-primary">
        Attempt {attempt.attemptNo} · {attempt.method} {attempt.path} · {attemptLabel(attempt)}
      </p>
      {attempt.error && <p className="mt-1 text-err">{attempt.error}</p>}
      <p className="mt-1 text-muted">usage · {usage.source}</p>
      <Facts facts={usage.rows} />
      <button type="button" onClick={() => void open()} className="mt-2 text-brand underline">
        查看已保存的请求原文与响应流
      </button>
      {error && <p className="mt-1 text-err">{error}</p>}
      {records && <RecordsView records={records} sentAt={attempt.sentAt} />}
    </div>
  );
}

function RecordsView({ records, sentAt }: { records: AttemptRecords; sentAt: number | null }) {
  const { request, response } = records;
  const start = sentAt ?? 0;
  return (
    <div className="mt-2 flex flex-col gap-2">
      <p className="font-medium text-primary">请求（中继收到的应用协议 payload，已脱敏）</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">
        {request ? prettyBody(request.body) : '请求记录缺失'}
      </pre>
      <p className="font-medium text-primary">响应（按收到顺序，相对发送时间）</p>
      <pre className="max-h-64 overflow-auto rounded bg-base p-2 font-mono text-[11px] text-body">
        {response
          ? [
              `HTTP ${response.status ?? '—'}${response.transportError ? ` · 传输错误：${response.transportError}` : ''}`,
              ...response.events.map((e) => `#${e.seq} +${e.receivedAt - start}ms ${e.event ?? ''} ${e.data}`),
              response.body ?? '',
            ].join('\n')
          : '响应记录缺失'}
      </pre>
    </div>
  );
}
