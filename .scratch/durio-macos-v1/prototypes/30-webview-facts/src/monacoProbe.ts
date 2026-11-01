import type * as Monaco from 'monaco-editor';
import { monacoWorkerFactory, type Strategy } from './workers';
import { withTimeout, sleep } from './report';

const SOURCE = 'const n: number = "oops";\nfunction f(a: string) { return a.length; }\nf(n);\n';

async function waitForMarkers(monaco: typeof Monaco, uri: Monaco.Uri) {
  for (;;) {
    const markers = monaco.editor.getModelMarkers({ resource: uri });
    if (markers.length) return markers;
    await sleep(200);
  }
}

/** Real Monaco + real TypeScript worker through the strategy under test; proves the worker runs and answers. */
export async function monacoEndToEnd(strategy: Strategy, container: HTMLElement) {
  const getWorker = await monacoWorkerFactory(strategy);
  (self as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = { getWorker };
  const monaco = await import('monaco-editor');
  const uri = monaco.Uri.parse(`inmemory://probe/${strategy}.ts`);
  const model = monaco.editor.createModel(SOURCE, 'typescript', uri);
  monaco.editor.create(container, { model, automaticLayout: true, minimap: { enabled: false }, fontSize: 13 });
  const t0 = performance.now();
  // The TypeScript mode is lazy-loaded when the first model of that language appears; until
  // `setupTypeScript` has run, getTypeScriptWorker() rejects with "TypeScript not registered!".
  const workerFn = await withTimeout(
    (async () => {
      for (;;) {
        try {
          return await monaco.typescript.getTypeScriptWorker();
        } catch (e) {
          if (!/not registered/.test(String(e))) throw e;
          await sleep(100);
        }
      }
    })(),
    20000,
    'getTypeScriptWorker() (waiting for the TypeScript mode to register)',
  );
  const client = await withTimeout(workerFn(uri), 20000, 'worker client for the model');
  const diagnostics = await withTimeout(client.getSemanticDiagnostics(uri.toString()), 20000, 'getSemanticDiagnostics()');
  const workerMs = Math.round(performance.now() - t0);
  const markers = await withTimeout(waitForMarkers(monaco, uri), 20000, 'model markers');
  return { strategy, workerMs, diagnostics: diagnostics.length, markers: markers.map((m) => m.message).slice(0, 3) };
}
