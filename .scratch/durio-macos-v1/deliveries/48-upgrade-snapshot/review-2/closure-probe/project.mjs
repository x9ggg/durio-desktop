// 用工作区的 viewStartup 投影探针写下的真实报告。
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const { viewStartup } = await import('/Users/nineofour/Durio-desktop/apps/desktop/src/startupView.ts');
const dir = process.argv[2];
for (const f of readdirSync(dir).filter((n) => n.endsWith('.report.json')).sort()) {
  const view = viewStartup(JSON.parse(readFileSync(join(dir, f), 'utf8')));
  writeFileSync(join(dir, f.replace('.report.json', '.view.json')), JSON.stringify(view, null, 2));
  console.log(f, JSON.stringify(view.steps.map((s) => [s.label, s.state, s.detail])));
}
