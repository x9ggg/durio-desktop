// Prints one run's report.jsonl as a compact table; watch events are folded per path+mode via facts.js.
import fs from 'node:fs';
import { summarizeWatch } from '../src/facts.js';

const file = process.argv[2];
const lines = fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
const watch = new Map();
for (const e of lines) {
  if (e.probe.startsWith('watch.event:')) {
    const key = `${e.probe.slice('watch.event:'.length)}|${e.detail.mode}`;
    if (!watch.has(key)) watch.set(key, []);
    watch.get(key).push(e.detail);
    continue;
  }
  const limit = e.probe === 'env' ? 1500 : 320;
  const d = e.error ? `ERR ${e.error.name ?? ''} ${e.error.message}${e.detail ? ' ' + JSON.stringify(e.detail) : ''}` : JSON.stringify(e.detail ?? '').slice(0, limit);
  console.log(`${e.status.padEnd(4)} [${e.item}] ${e.probe}${e.ms != null ? ` ${e.ms}ms` : ''}  ${d}`);
}
for (const [k, evs] of watch) {
  const s = summarizeWatch(evs);
  const samples = evs.slice(0, 4).map((x) => `${JSON.stringify(x.type)}${x.attrs && Object.keys(x.attrs).length ? JSON.stringify(x.attrs) : ''}:${x.paths.map((p) => p.split('/').slice(-2).join('/')).join(',')}`);
  console.log(`WATCH ${k}: ${JSON.stringify(s)} first=${samples.join(' | ')}`);
}
