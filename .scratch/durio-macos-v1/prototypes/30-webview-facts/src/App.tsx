import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { homeDir, join } from '@tauri-apps/api/path';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { readDir, watch, watchImmediate, type WatchEvent, type UnwatchFn } from '@tauri-apps/plugin-fs';
import { classifyFsError, summarizeWatch } from './facts.js';
import { report, runProbe, onEntry, setRun, installGlobalObservers, type Entry } from './report';
import { pingProbes, pingWorker, loadsWithoutError, type Strategy } from './workers';
import { monacoEndToEnd } from './monacoProbe';
import { webglContexts, domTerminal, webglTerminal, canvasTerminal, observeInput, observeClipboard } from './xtermProbe';

interface Plan {
  run?: string;
  auto?: boolean;
  monaco?: { strategy?: Strategy };
  watch?: Array<{ path: string; recursive?: boolean; debounced?: boolean }>;
  scopeProbe?: string[];
  allowDirs?: Array<{ path: string; recursive?: boolean }>;
  persistedScope?: boolean;
  summaryAfterMs?: number;
}

const LAST_PICKED = 'durio.webviewfacts.lastPicked';
const watchLogs = new Map<string, Array<WatchEvent & { ts: string }>>();
const unwatchers: UnwatchFn[] = [];

async function probeReadDir(path: string) {
  const entries = await readDir(path);
  return { entries: entries.length, sample: entries.slice(0, 3).map((e) => e.name) };
}

/** Item 4: the host-side read shows the raw errno, the plugin read shows what the UI layer would get. */
async function tccProbe(name: string, path: string) {
  await runProbe(4, `tcc.host-read-dir:${name}`, () => invoke('host_read_dir', { path }), classifyFsError);
  await runProbe(4, `tcc.plugin-read-dir:${name}`, () => probeReadDir(path), classifyFsError);
}

async function startWatch(path: string, recursive: boolean, debounced: boolean) {
  const mode = debounced ? 'debounced' : 'immediate';
  const events: Array<WatchEvent & { ts: string }> = [];
  watchLogs.set(`${path}|${mode}`, events);
  const cb = (e: WatchEvent) => {
    events.push({ ...e, ts: new Date().toISOString() });
    noteWatchActivity();
    // Streaming every event through IPC cannot keep up with bursts, so only the first few are
    // written as they arrive; the rest stay buffered until watch.summary.
    if (events.length <= STREAM_LIMIT) {
      void report({ item: 5, probe: `watch.event:${path}`, status: 'info', detail: { mode, type: e.type, paths: e.paths, attrs: e.attrs } });
    } else if (events.length === STREAM_LIMIT + 1) {
      void report({ item: 5, probe: `watch.buffered:${path}`, status: 'info', detail: { mode, note: 'further events buffered in memory; see watch.summary' } });
    }
  };
  await runProbe(
    5,
    `watch.start:${path}|${mode}`,
    async () => {
      const un = debounced ? await watch(path, cb, { recursive, delayMs: 300 }) : await watchImmediate(path, cb, { recursive });
      unwatchers.push(un);
      return { recursive, mode: debounced ? 'debounced(300ms)' : 'immediate' };
    },
    classifyFsError,
  );
}

function summarizeWatches() {
  for (const [key, events] of watchLogs) {
    void report({ item: 5, probe: `watch.summary:${key}`, status: 'info', detail: { ...summarizeWatch(events), firstEventTs: events[0]?.ts ?? null, lastEventTs: events.at(-1)?.ts ?? null } });
  }
  void report({ item: 5, probe: 'watch.summary.done', status: 'info', detail: { watches: watchLogs.size } });
}

// Automatic summary: armed `summaryAfterMs` after the auto phase, fires after 5s without events.
const STREAM_LIMIT = 40;
let summaryArmed = false;
let quietTimer: number | undefined;
function noteWatchActivity() {
  if (!summaryArmed) return;
  window.clearTimeout(quietTimer);
  quietTimer = window.setTimeout(summarizeWatches, 5000);
}
function armSummary(afterMs: number) {
  window.setTimeout(() => {
    summaryArmed = true;
    noteWatchActivity();
  }, afterMs);
}

export default function App() {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [env, setEnv] = useState('starting…');
  const [customPath, setCustomPath] = useState('');
  const [watchPath, setWatchPath] = useState('');
  const [note, setNote] = useState('');
  const monacoRef = useRef<HTMLDivElement>(null);
  const domRef = useRef<HTMLDivElement>(null);
  const webglRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLDivElement>(null);
  const started = useRef(false);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    const off = onEntry((e) => setEntries((prev) => [e, ...prev].slice(0, 400)));
    void (async () => {
      installGlobalObservers();
      const plan = ((await invoke<Plan>('plan')) ?? {}) as Plan;
      setRun(plan.run ?? `unplanned-${Date.now()}`);
      const info = await invoke('host_info');
      setEnv(`${location.origin} · run=${plan.run ?? 'unplanned'} · ${navigator.userAgent.replace(/^.*AppleWebKit/, 'AppleWebKit')}`);
      await report({
        item: 0,
        probe: 'env',
        status: 'info',
        detail: { href: location.href, origin: location.origin, protocol: location.protocol, userAgent: navigator.userAgent, hasTauriInternals: '__TAURI_INTERNALS__' in window, csp: document.querySelector('meta[http-equiv="Content-Security-Policy"]')?.getAttribute('content') ?? null, plan, info },
      });
      if (plan.auto === false) {
        await report({ item: 0, probe: 'auto.skipped', status: 'skip' });
        return;
      }
      // item 1: worker strategies, then the real Monaco pipeline with the planned strategy
      for (const p of pingProbes) await runProbe(1, p.probe, () => pingWorker(p.make));
      await runProbe(1, 'worker.monaco-editor-bundle.module.url', () => loadsWithoutError(() => new Worker('/workers/monaco-editor.worker.esm.js', { type: 'module' })));
      await runProbe(1, 'worker.monaco-editor-bundle.classic.url', () => loadsWithoutError(() => new Worker('/workers/monaco-editor.worker.iife.js')));
      const strategy = plan.monaco?.strategy ?? 'module';
      await runProbe(1, `monaco.e2e.${strategy}`, () => monacoEndToEnd(strategy, monacoRef.current!));
      // item 2: renderers (IME / paste / copy evidence is recorded by listeners when the user types)
      await runProbe(2, 'xterm.webgl.context', () => webglContexts());
      await runProbe(2, 'xterm.clipboard.api', () => observeClipboard());
      await runProbe(2, 'xterm.renderer.dom', async () => { const r = await domTerminal(domRef.current!); observeInput(r.term, 'dom'); return r.detail; });
      await runProbe(2, 'xterm.renderer.webgl', async () => { const r = await webglTerminal(webglRef.current!); observeInput(r.term, 'webgl'); return r.detail; });
      await runProbe(2, 'xterm.renderer.canvas', async () => { const r = await canvasTerminal(canvasRef.current!); observeInput(r.term, 'canvas'); return r.detail; });
      // item 3: scope at start, previously picked dir, planned probes / host-side allows
      await runProbe(3, 'scope.on-start', () => invoke('host_scope'));
      const last = localStorage.getItem(LAST_PICKED);
      if (last) await runProbe(3, `scope.readDir.last-picked-after-restart:${last}`, () => probeReadDir(last), classifyFsError);
      for (const p of plan.scopeProbe ?? []) await runProbe(3, `scope.readDir.plan:${p}`, () => probeReadDir(p), classifyFsError);
      for (const a of plan.allowDirs ?? []) {
        await runProbe(3, `scope.host-allow:${a.path}`, () => invoke('host_allow_dir', { path: a.path, recursive: a.recursive ?? true }));
        await runProbe(3, `scope.readDir.after-host-allow:${a.path}`, () => probeReadDir(a.path), classifyFsError);
      }
      if (plan.allowDirs?.length) await runProbe(3, 'scope.after-host-allow', () => invoke('host_scope'));
      // item 5: planned watches; events stream into the report as they arrive
      for (const w of plan.watch ?? []) await startWatch(w.path, w.recursive ?? true, w.debounced ?? false);
      await report({ item: 0, probe: 'auto.done', status: 'info', detail: { watches: [...watchLogs.keys()] } });
      if (plan.summaryAfterMs) armSummary(plan.summaryAfterMs);
    })();
    return off;
  }, []);

  const pickDir = async () => {
    const picked = await openDialog({ directory: true, multiple: false, title: '选择一个目录（dialog 授予 fs scope）' });
    await report({ item: 3, probe: 'scope.dialog.picked', status: picked ? 'info' : 'skip', detail: { picked } });
    if (!picked) return;
    localStorage.setItem(LAST_PICKED, picked);
    await runProbe(3, `scope.readDir.after-dialog:${picked}`, () => probeReadDir(picked), classifyFsError);
    await runProbe(3, 'scope.after-dialog', () => invoke('host_scope'));
  };
  const readLastPicked = async () => {
    const last = localStorage.getItem(LAST_PICKED);
    if (!last) return void report({ item: 3, probe: 'scope.readDir.last-picked', status: 'skip', detail: { reason: 'nothing picked yet' } });
    await runProbe(3, `scope.readDir.last-picked:${last}`, () => probeReadDir(last), classifyFsError);
  };
  const tcc = async (name: string) => tccProbe(name, await join(await homeDir(), name));
  const verdict = (what: string, ok: boolean) => void report({ item: 2, probe: `hitl.verdict.${what}`, status: ok ? 'ok' : 'fail', detail: { note } });

  return (
    <div className="app">
      <header>
        <h1>Durio WebView Facts · 票 30 一次性样例</h1>
        <div className="env">{env}</div>
      </header>
      <main>
        <section>
          <h2>1 · Monaco worker（自动）</h2>
          <div ref={monacoRef} className="monaco" />
        </section>
        <section>
          <h2>2 · xterm.js 渲染器（自动）＋ 输入法／复制粘贴（需要你操作）</h2>
          <p className="hint">在下面任一终端里用中文输入法打字、⌘C 复制选中文字、⌘V 粘贴；终端只做本地回显（后面没有 shell），监听器会把 composition／paste／onData 记录进报告。然后点按钮记录你的判断。</p>
          <div className="terms">
            <div><div className="label">DOM</div><div ref={domRef} className="term" /></div>
            <div><div className="label">WebGL</div><div ref={webglRef} className="term" /></div>
            <div><div className="label">Canvas addon（面向 xterm 5）</div><div ref={canvasRef} className="term" /></div>
          </div>
          <div className="row">
            <input placeholder="备注（可选）" value={note} onChange={(e) => setNote(e.target.value)} />
            <button onClick={() => verdict('ime', true)}>输入法正常</button>
            <button onClick={() => verdict('ime', false)}>输入法异常</button>
            <button onClick={() => verdict('copy', true)}>复制正常</button>
            <button onClick={() => verdict('copy', false)}>复制异常</button>
            <button onClick={() => verdict('paste', true)}>粘贴正常</button>
            <button onClick={() => verdict('paste', false)}>粘贴异常</button>
          </div>
        </section>
        <section>
          <h2>3 · fs scope 持久化</h2>
          <div className="row">
            <button onClick={pickDir}>选择目录（dialog）并 readDir</button>
            <button onClick={readLastPicked}>readDir 上次选择的目录</button>
            <button onClick={() => void runProbe(3, 'scope.now', () => invoke('host_scope'))}>显示当前 scope</button>
          </div>
        </section>
        <section>
          <h2>4 · TCC 受保护目录（会触发系统弹窗，需要你点「不允许」）</h2>
          <div className="row">
            <button onClick={() => void tcc('Desktop')}>读取 ~/Desktop</button>
            <button onClick={() => void tcc('Documents')}>读取 ~/Documents</button>
            <button onClick={() => void tcc('Downloads')}>读取 ~/Downloads</button>
          </div>
          <div className="row">
            <input placeholder="任意路径（如 /Volumes/XXX）" value={customPath} onChange={(e) => setCustomPath(e.target.value)} />
            <button onClick={() => void tccProbe('custom', customPath)}>读取该路径</button>
          </div>
        </section>
        <section>
          <h2>5 · 文件监听（FSEvents）</h2>
          <div className="row">
            <input placeholder="要监听的目录" value={watchPath} onChange={(e) => setWatchPath(e.target.value)} />
            <button onClick={() => void startWatch(watchPath, true, false)}>递归监听（immediate）</button>
            <button onClick={() => void startWatch(watchPath, true, true)}>递归监听（debounced）</button>
            <button onClick={summarizeWatches}>汇总已收到的事件</button>
          </div>
        </section>
        <section className="log">
          <h2>报告（同步写入 out/report.jsonl）</h2>
          <ul>
            {entries.map((e, i) => (
              <li key={i} className={e.status}>
                <span className="ts">{e.ts.slice(11, 23)}</span> <b>[{e.item}] {e.probe}</b> <i>{e.status}</i>{e.ms !== undefined ? ` ${e.ms}ms` : ''}
                {e.error ? <div className="err">{e.error.name ? `${e.error.name}: ` : ''}{e.error.message}</div> : null}
                {e.detail !== undefined ? <div className="detail">{JSON.stringify(e.detail).slice(0, 600)}</div> : null}
              </li>
            ))}
          </ul>
        </section>
      </main>
    </div>
  );
}
