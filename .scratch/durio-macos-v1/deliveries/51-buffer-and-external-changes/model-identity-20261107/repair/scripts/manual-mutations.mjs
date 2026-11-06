import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const [project, output] = process.argv.slice(2);
const here = path.dirname(new URL(import.meta.url).pathname);
const node = path.join(project, 'apps/desktop/sidecars/node/bin/node');
const working = path.join(project, 'target/51-model-identity-manual');
if (fs.existsSync(working)) throw Error('manual source destination already exists');
fs.mkdirSync(working, { recursive: true });
for (const name of ['apps/desktop/src', 'packages/protocol/src', 'package.json', 'apps/desktop/package.json']) {
  fs.cpSync(path.join(project, name), path.join(working, name), { recursive: true });
}
const editor = 'apps/desktop/src/editorView.ts';
const binding = 'apps/desktop/src/monacoBinding.ts';
const originals = new Map([editor, binding].map((name) => [name, fs.readFileSync(path.join(working, name), 'utf8')]));
const mutations = [
  ['allocator-reset', editor, 'newGeneration', 'return ++s.generation;', 'return 1;'],
  ['rename-path-generation', editor, 'carry', 'const generation = newGeneration(s);', 'const generation = tab.generation + 1;'],
  ['late-loaded', editor, 'loaded', 'const tab = modelTab(s, key, generation);', 'const tab = find(s, key);'],
  ['late-edited', editor, '', 'modelTab(s, key, generation) && patch(s, key, { current: mark })', 'find(s, key) && patch(s, key, { current: mark })'],
  ['old-save-snapshot', editor, 'saveTab', 'const tab = modelTab(s, key, snapshot.generation);', 'const tab = find(s, key);'],
  ['old-draft-snapshot', editor, 'persist', 'const tab = modelTab(s, key, snapshot.generation);', 'const tab = find(s, key);'],
  ['old-save-as-snapshot', editor, 'saveAsAt', 'const tab = modelTab(s, key, snapshot.generation);', 'const tab = find(s, key);'],
  ['old-close-snapshot', editor, 'resolveClose', 'const tab = modelTab(s, key, snapshot.generation);', 'const tab = find(s, key);'],
  ['late-save-check', editor, 'savedBuffer', 'return currentTab(s, tab);', 'return find(s, tab.key);'],
  ['snapshot-reset', binding, '', 'const snapshotOf = ({ generation, model }: Model): Snapshot => ({\n  generation,', 'const snapshotOf = ({ generation, model }: Model): Snapshot => ({\n  generation: 1,'],
  ['disposed-callback', binding, '', '      if (this.models.get(spec.key)?.generation !== spec.generation) return;\n', ''],
];
fs.mkdirSync(output, { recursive: true });
fs.writeFileSync(path.join(output, 'mutations.json'), JSON.stringify(mutations, null, 2) + '\n');
function run(label) {
  const result = spawnSync(node, [path.join(here, 'mutator-evidence.mjs'), project, output], { cwd: working, encoding: 'utf8' });
  fs.writeFileSync(path.join(output, label + '.stdout.txt'), result.stdout || '');
  fs.writeFileSync(path.join(output, label + '.stderr.txt'), result.stderr || '');
  fs.writeFileSync(path.join(output, label + '.process.json'), JSON.stringify({ status: result.status, signal: result.signal, error: result.error?.message }, null, 2) + '\n');
  if (label === 'baseline' && result.status !== 0) throw Error('manual baseline failed');
}
run('baseline');
try {
  for (const [label, name, func, before, after] of mutations) {
    const original = originals.get(name);
    let start = 0, end = original.length;
    if (func) {
      start = original.search(new RegExp('(?:async )?function ' + func + '\\('));
      if (start < 0) throw Error('missing function ' + func);
      end = original.indexOf('\n}\n', start) + 3;
    }
    const body = original.slice(start, end);
    if (body.split(before).length !== 2) throw Error('nonunique mutation ' + label);
    fs.writeFileSync(path.join(working, name), original.slice(0, start) + body.replace(before, after) + original.slice(end));
    run(label);
    fs.writeFileSync(path.join(working, name), original);
  }
} finally {
  for (const [name, bytes] of originals) {
    fs.writeFileSync(path.join(working, name), bytes);
    if (fs.readFileSync(path.join(project, name), 'utf8') !== bytes) throw Error('product changed during manual run');
  }
}
run('restored');
