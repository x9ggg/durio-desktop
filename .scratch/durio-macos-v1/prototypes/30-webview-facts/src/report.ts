import { invoke } from '@tauri-apps/api/core';

export type Status = 'ok' | 'fail' | 'info' | 'skip';
export interface Entry {
  ts: string;
  run: string;
  item: number;
  probe: string;
  status: Status;
  ms?: number;
  detail?: unknown;
  error?: { name?: string; message: string };
}

let currentRun = 'unplanned';
const listeners = new Set<(e: Entry) => void>();

export function setRun(run: string) {
  currentRun = run;
}
export function onEntry(fn: (e: Entry) => void) {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

/** Appends one fact to out/report.jsonl through the host and mirrors it to the page. */
export async function report(partial: Omit<Entry, 'ts' | 'run'>): Promise<Entry> {
  const entry: Entry = { ts: new Date().toISOString(), run: currentRun, ...partial };
  listeners.forEach((l) => l(entry));
  try {
    await invoke('report', { entry });
  } catch (err) {
    console.error('report() failed', err);
  }
  return entry;
}

export function describeError(err: unknown): { name?: string; message: string } {
  if (err instanceof Error) return { name: err.name, message: err.message };
  if (typeof err === 'string') return { message: err };
  if (err && typeof err === 'object') {
    try {
      return { name: (err as { name?: string }).name, message: JSON.stringify(err) };
    } catch {
      /* fall through */
    }
  }
  return { message: String(err) };
}

export async function runProbe<T>(
  item: number,
  probe: string,
  fn: () => Promise<T> | T,
  onError?: (err: unknown) => unknown,
): Promise<Entry> {
  const t0 = performance.now();
  try {
    const detail = await fn();
    return report({ item, probe, status: 'ok', ms: Math.round(performance.now() - t0), detail });
  } catch (err) {
    return report({
      item,
      probe,
      status: 'fail',
      ms: Math.round(performance.now() - t0),
      error: describeError(err),
      detail: onError ? onError(err) : undefined,
    });
  }
}

export function withTimeout<T>(p: Promise<T>, ms: number, what: string): Promise<T> {
  return new Promise((resolve, reject) => {
    const t = setTimeout(() => reject(new Error(`timeout after ${ms}ms: ${what}`)), ms);
    p.then(
      (v) => { clearTimeout(t); resolve(v); },
      (e) => { clearTimeout(t); reject(e); },
    );
  });
}

export const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

export function installGlobalObservers() {
  document.addEventListener('securitypolicyviolation', (e) => {
    void report({
      item: 0,
      probe: 'csp.violation',
      status: 'info',
      detail: {
        blockedURI: e.blockedURI,
        violatedDirective: e.violatedDirective,
        effectiveDirective: e.effectiveDirective,
        sourceFile: e.sourceFile,
        lineNumber: e.lineNumber,
        sample: e.sample,
      },
    });
  });
  window.addEventListener('error', (e) => {
    void report({ item: 0, probe: 'window.error', status: 'info', detail: { message: e.message, filename: e.filename, lineno: e.lineno } });
  });
  window.addEventListener('unhandledrejection', (e) => {
    void report({ item: 0, probe: 'window.unhandledrejection', status: 'info', error: describeError(e.reason) });
  });
}
