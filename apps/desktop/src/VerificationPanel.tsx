// Verification（票 67）：当前 Workspace 最近一个 Task 的 Verification Plan——条目的来源、必需／补充／排除、按改动
// 影响的选择与最近的检查证据——可逐项调整（成为新版本，不需要审批）；以及问题面板中来自验证输出的条目，点击定位到
// 文件。展示的一切都经宿主读回；判断都在 verificationView 的纯函数里。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  EVENT_RUN_CHANGED,
  type AdjustOutcome,
  type Necessity,
  type VerificationView,
  type WorkspaceView,
} from '@durio/protocol';
import type { Editor } from './editorView.ts';
import { composerTarget, latestOnly } from './runView.ts';
import {
  adjustRequest,
  itemRows,
  NECESSITY,
  planHeading,
  VERIFICATION_NOTE,
  verificationProblems,
  type ItemRow,
} from './verificationView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';
const TONE = { ok: 'text-ok', err: 'text-err', active: 'text-active', muted: 'text-muted' } as const;

/** 当前 Workspace 的 Verification；Run 变化、文件变化与回到窗口时重新读取。 */
function useVerification(workspaceId: string | undefined, onError: (e: unknown) => void) {
  const [view, setView] = useState<VerificationView | null>(null);
  const read = useMemo(() => latestOnly<VerificationView | null>(), []);
  const refresh = useCallback(() => {
    if (!workspaceId) return setView(null);
    void read(() => invoke<VerificationView | null>('verification_view', { workspaceId }), setView).catch(onError);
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
  return { view, refresh };
}

export function VerificationPanel({
  workspace,
  editor,
}: {
  workspace: WorkspaceView | null | undefined;
  editor: Editor;
}) {
  const [error, setError] = useState<string>();
  const failed = useCallback((e: unknown) => setError(String(e)), []);
  const { view, refresh } = useVerification(composerTarget(workspace).id, failed);
  const adjust = (key: string, necessity: Necessity, command: string, reason: string) => {
    if (!view) return;
    const request = adjustRequest(view, key, { necessity, command, reason });
    if ('error' in request) return setError(request.error);
    void invoke<AdjustOutcome>('adjust_verification', { request }).then((outcome) => {
      setError(outcome.kind === 'refused' ? outcome.reason : undefined);
      refresh();
    }, failed);
  };
  const problems = verificationProblems(view);
  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-1 text-[15px] font-semibold text-primary">Verification</h2>
      <p className="text-xs text-muted">{VERIFICATION_NOTE}</p>
      <p className="mt-2 text-sm text-primary">{planHeading(view)}</p>
      <p role="status" className="mt-1 text-sm break-all text-err empty:hidden">
        {error}
      </p>
      <ul className="mt-3 flex flex-col gap-3">
        {itemRows(view).map((row) => (
          <ItemView key={row.key} row={row} adjust={adjust} />
        ))}
      </ul>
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
                onClick={() => void editor.navigate(item.path, item.at)}
                className={`text-left break-all ${item.stale ? 'text-muted' : 'text-body'}`}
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

function ItemView({
  row,
  adjust,
}: {
  row: ItemRow;
  adjust: (key: string, necessity: Necessity, command: string, reason: string) => void;
}) {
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
          adjust(row.key, necessity, command, reason);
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
