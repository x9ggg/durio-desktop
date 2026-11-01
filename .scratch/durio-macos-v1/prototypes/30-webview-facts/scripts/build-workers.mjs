// Builds Monaco's editor + TypeScript workers as ESM and IIFE bundles into public/workers/.
// Plain URL strings are used at runtime so Vite performs no worker rewriting: the facts
// recorded are about WKWebView + tauri://, not about a bundler feature.
import { build } from 'esbuild';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

const require = createRequire(import.meta.url);
const mainEntry = require.resolve('monaco-editor'); // exports map hides package.json, so derive the root from the main entry
const monacoRoot = mainEntry.slice(0, mainEntry.lastIndexOf('/monaco-editor/') + '/monaco-editor'.length);
const candidates = {
  editor: ['esm/vs/editor/editor.worker.js'],
  ts: ['esm/vs/language/typescript/ts.worker.js'],
};
const entries = {};
for (const [name, rels] of Object.entries(candidates)) {
  const rel = rels.find((r) => existsSync(path.join(monacoRoot, r)));
  if (!rel) throw new Error(`no worker entry for ${name} in ${monacoRoot}`);
  entries[name] = path.join(monacoRoot, rel);
}
for (const [name, entry] of Object.entries(entries)) {
  for (const format of ['esm', 'iife']) {
    const outfile = `public/workers/monaco-${name}.worker.${format}.js`;
    await build({ entryPoints: [entry], bundle: true, format, outfile, target: 'safari17', logLevel: 'warning', minify: false });
    console.log(`built ${outfile} <- ${path.relative(monacoRoot, entry)}`);
  }
}
