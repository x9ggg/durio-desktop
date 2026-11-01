// Worker loading strategies under the page origin (tauri://localhost in a bundled app).
export type Strategy = 'module' | 'classic' | 'blob-module' | 'blob-classic' | 'blob-importScripts' | 'data-classic' | 'data-module';
export const STRATEGIES: Strategy[] = ['module', 'classic', 'blob-module', 'blob-classic', 'blob-importScripts', 'data-classic', 'data-module'];

const absolute = (path: string) => new URL(path, location.href).href;

async function textOf(path: string): Promise<string> {
  const res = await fetch(absolute(path));
  if (!res.ok) throw new Error(`fetch ${path}: HTTP ${res.status}`);
  return res.text();
}
export function blobUrlOfText(code: string) {
  return URL.createObjectURL(new Blob([code], { type: 'text/javascript' }));
}
export async function blobUrlOf(path: string) {
  return blobUrlOfText(await textOf(path));
}
export async function dataUrlOf(path: string) {
  const text = await textOf(path);
  return 'data:text/javascript;base64,' + btoa(unescape(encodeURIComponent(text)));
}
const importScriptsShim = (path: string) => blobUrlOfText(`importScripts(${JSON.stringify(absolute(path))});`);

/** Creates the worker, sends 'ping', resolves with the worker's reply or rejects with the error event / timeout. */
export function pingWorker(make: () => Worker | Promise<Worker>, timeoutMs = 5000): Promise<unknown> {
  return new Promise((resolve, reject) => {
    Promise.resolve()
      .then(make)
      .then((w) => {
        const t = setTimeout(() => {
          w.terminate();
          reject(new Error(`timeout ${timeoutMs}ms: no message and no error event`));
        }, timeoutMs);
        w.onmessage = (e) => { clearTimeout(t); w.terminate(); resolve(e.data); };
        w.onerror = (e) => {
          clearTimeout(t);
          w.terminate();
          reject(new Error(`worker error event: ${e.message || '(empty message)'} ${e.filename || ''}:${e.lineno || ''}`));
        };
        w.postMessage('ping');
      }, reject);
  });
}

export const pingProbes: Array<{ probe: string; make: () => Worker | Promise<Worker> }> = [
  { probe: 'worker.classic.url', make: () => new Worker('/workers/ping.js') },
  { probe: 'worker.module.url', make: () => new Worker('/workers/ping.js', { type: 'module' }) },
  { probe: 'worker.module.url.static-import', make: () => new Worker('/workers/ping-import.js', { type: 'module' }) },
  { probe: 'worker.module.absolute-url', make: () => new Worker(absolute('/workers/ping.js'), { type: 'module' }) },
  { probe: 'worker.classic.blob', make: async () => new Worker(await blobUrlOf('/workers/ping.js')) },
  { probe: 'worker.module.blob', make: async () => new Worker(await blobUrlOf('/workers/ping.js'), { type: 'module' }) },
  { probe: 'worker.classic.blob.importScripts', make: () => new Worker(importScriptsShim('/workers/ping.js')) },
  { probe: 'worker.classic.data', make: async () => new Worker(await dataUrlOf('/workers/ping.js')) },
  { probe: 'worker.module.data', make: async () => new Worker(await dataUrlOf('/workers/ping.js'), { type: 'module' }) },
];

/** Monaco's real worker bundles idle until initialised; a load failure fires `error` quickly. */
export function loadsWithoutError(make: () => Worker, waitMs = 1500): Promise<{ idleMs: number }> {
  return new Promise((resolve, reject) => {
    let w: Worker;
    try {
      w = make();
    } catch (e) {
      reject(e);
      return;
    }
    const t = setTimeout(() => { w.terminate(); resolve({ idleMs: waitMs }); }, waitMs);
    w.onerror = (e) => {
      clearTimeout(t);
      w.terminate();
      reject(new Error(`worker error event: ${e.message || '(empty message)'}`));
    };
  });
}

type MonacoWorkerFactory = (workerId: string, label: string) => Worker;
const bundleFor = (label: string) => (label === 'typescript' || label === 'javascript' ? 'monaco-ts' : 'monaco-editor');
const esm = (bundle: string) => `/workers/${bundle}.worker.esm.js`;
const iife = (bundle: string) => `/workers/${bundle}.worker.iife.js`;
const BUNDLES = ['monaco-ts', 'monaco-editor'];

export async function monacoWorkerFactory(strategy: Strategy): Promise<MonacoWorkerFactory> {
  const prepared: Record<string, string> = {};
  switch (strategy) {
    case 'module':
      return (_id, label) => new Worker(esm(bundleFor(label)), { type: 'module' });
    case 'classic':
      return (_id, label) => new Worker(iife(bundleFor(label)));
    case 'blob-module':
      for (const b of BUNDLES) prepared[b] = await blobUrlOf(esm(b));
      return (_id, label) => new Worker(prepared[bundleFor(label)], { type: 'module' });
    case 'blob-classic':
      for (const b of BUNDLES) prepared[b] = await blobUrlOf(iife(b));
      return (_id, label) => new Worker(prepared[bundleFor(label)]);
    case 'blob-importScripts':
      return (_id, label) => new Worker(importScriptsShim(iife(bundleFor(label))));
    case 'data-classic':
      for (const b of BUNDLES) prepared[b] = await dataUrlOf(iife(b));
      return (_id, label) => new Worker(prepared[bundleFor(label)]);
    case 'data-module':
      for (const b of BUNDLES) prepared[b] = await dataUrlOf(esm(b));
      return (_id, label) => new Worker(prepared[bundleFor(label)], { type: 'module' });
  }
}
