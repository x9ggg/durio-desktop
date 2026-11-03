// 项目工具链（票 54）：查看登记与此刻的核对结果，发现候选并明确确认登记。判断都在 toolchainView.ts。
import { invoke } from '@tauri-apps/api/core';
import { Fragment, useEffect, useMemo, useState } from 'react';
import type { RegisterToolchain, ToolCandidate, ToolchainDiscovery, ToolchainView } from '@durio/protocol';
import { DOT, type Tone } from './runView.ts';
import {
  candidateFacts,
  chosen,
  commandLineToolsText,
  describeCheck,
  executionFacts,
  followToolchain,
  INSTALL_GUIDE,
  loginPathText,
  problemText,
  PURPOSE,
  selectionProblem,
  TOOL_NAME,
  toolchainSummary,
  TOOLCHAIN_CHECKED,
  type ToolchainState,
} from './toolchainView.ts';

const TEXT: Record<Tone, string> = { ok: 'text-ok', err: 'text-err', active: 'text-active' };

export function ToolchainPanel() {
  const [state, setState] = useState<ToolchainState>({ view: undefined, selection: [], busy: false });
  const [error, setError] = useState<string>();
  const panel = useMemo(
    () =>
      followToolchain(
        {
          status: () => invoke<ToolchainView>('toolchain_status'),
          discover: () => invoke<ToolchainDiscovery>('discover_toolchain'),
          register: (selection) => invoke<RegisterToolchain>('register_toolchain', { selection }),
        },
        (next) => {
          setState(next);
          setError(undefined);
          window.dispatchEvent(new Event(TOOLCHAIN_CHECKED));
        },
        (e) => setError(`无法读取工具链登记：${String(e)}`),
      ),
    [],
  );

  useEffect(() => {
    void panel.refresh();
    // 回到窗口时重新核对：工具被卸载或升级后，这里随即显示。
    const refresh = () => void panel.refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [panel]);

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">项目工具链</h2>
      {state.view ? <Registered view={state.view} /> : <p className="text-sm text-muted">正在读取工具链登记…</p>}
      <p className="mt-2 text-sm text-err empty:hidden">{error}</p>
      <p className="mt-3 text-xs text-muted">
        随包的 Node 只供 durio 自身使用，不作为项目工具链；缺少工具时请自行安装，durio 不代装。
      </p>
      <div className="mt-3 flex items-center gap-3">
        <button
          type="button"
          onClick={() => void panel.discover()}
          disabled={state.busy}
          className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          {state.busy ? '请稍候…' : '发现工具链'}
        </button>
        <p className={`text-sm break-all empty:hidden ${TEXT[state.notice?.tone ?? 'ok']}`}>{state.notice?.text}</p>
      </div>
      {state.discovery && (
        <Discovery
          discovery={state.discovery}
          selection={state.selection}
          busy={state.busy}
          onToggle={panel.toggle}
          onConfirm={() => void panel.register()}
        />
      )}
    </section>
  );
}

export function Line({ tone, label, detail }: { tone: Tone; label: string; detail: string }) {
  return (
    <p className="flex items-start gap-2 text-sm">
      <span className={`mt-1.5 size-2 shrink-0 rounded-full ${DOT[tone]}`} />
      <span className="shrink-0 font-medium text-primary">{label}</span>
      <span className="text-muted">{detail}</span>
    </p>
  );
}

function Facts({ facts }: { facts: Array<[string, string]> }) {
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

function Registered({ view }: { view: ToolchainView }) {
  const clt = commandLineToolsText(view.commandLineTools);
  return (
    <div className="flex flex-col gap-3">
      <Line {...toolchainSummary(view)} />
      {view.tools.map((tool) => (
        <div key={tool.registered.kind} className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2">
          <p className="text-sm text-primary">
            <span className="font-medium">{TOOL_NAME[tool.registered.kind]}</span>
            <span className="text-muted"> · {PURPOSE[tool.registered.kind]}</span>
          </p>
          <Line {...describeCheck(tool.check)} />
          <Facts
            facts={[
              ...candidateFacts(tool.registered),
              ['登记于', new Date(tool.registeredAt).toLocaleString('zh-CN')],
            ]}
          />
        </div>
      ))}
      <p className={`text-sm ${TEXT[clt.tone]}`}>{clt.text}</p>
      {view.execution && (
        <div className="flex flex-col gap-1">
          <p className="text-sm text-primary">受限执行将使用</p>
          <Facts facts={executionFacts(view.execution)} />
        </div>
      )}
    </div>
  );
}

function Discovery(props: {
  discovery: ToolchainDiscovery;
  selection: string[];
  busy: boolean;
  onToggle: (command: string) => void;
  onConfirm: () => void;
}) {
  const { discovery, selection, busy } = props;
  const probe = loginPathText(discovery);
  const missing = selectionProblem(chosen(discovery, selection));
  return (
    <div className="mt-4 flex flex-col gap-3 border-t border-line pt-4">
      <p className={`text-sm ${TEXT[probe.tone]}`}>{probe.text}</p>
      {discovery.missing.map((kind) => (
        <p key={kind} className="text-sm text-active">
          {INSTALL_GUIDE[kind]}
        </p>
      ))}
      <ul className="flex flex-col gap-2">
        {discovery.candidates.map((candidate) => (
          <Candidate
            key={candidate.command}
            candidate={candidate}
            checked={selection.includes(candidate.command)}
            onToggle={props.onToggle}
          />
        ))}
      </ul>
      {discovery.unusable.length > 0 && (
        <ul className="flex flex-col gap-1 text-xs text-muted">
          {discovery.unusable.map((tool) => (
            <li key={tool.command} className="break-all">
              不能登记 {TOOL_NAME[tool.kind]} {tool.command}：{problemText(tool.problem)}
            </li>
          ))}
        </ul>
      )}
      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={props.onConfirm}
          disabled={busy || missing !== undefined}
          className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          确认登记所选
        </button>
        <p className="text-sm text-muted empty:hidden">{missing}</p>
      </div>
    </div>
  );
}

function Candidate(props: { candidate: ToolCandidate; checked: boolean; onToggle: (command: string) => void }) {
  const { candidate } = props;
  return (
    <li className="rounded-md bg-subtle px-3 py-2">
      <label className="flex items-start gap-2">
        <input
          type="checkbox"
          className="mt-1"
          checked={props.checked}
          onChange={() => props.onToggle(candidate.command)}
        />
        <span className="flex flex-col gap-1">
          <span className="text-sm text-primary">
            <span className="font-medium">{TOOL_NAME[candidate.kind]}</span>
            <span className="text-muted"> · {PURPOSE[candidate.kind]}</span>
          </span>
          <Facts facts={candidateFacts(candidate)} />
        </span>
      </label>
    </li>
  );
}
