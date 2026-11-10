// 在 WebKit（Playwright WebKit，与 WKWebView 同一引擎）里渲染真实 DiagnosticsExport 与应用 CSS，
// 逐次交回 export_diagnostics 的三种结果，回读按钮状态与提示文字；400px 视口核对提示不溢出。
// 依赖仓库外的 playwright-core（PLAYWRIGHT_CORE 指向其入口），所以不进 pnpm test。
import { strict as assert } from 'node:assert';
import fs from 'node:fs/promises';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../../..');
const desktop = path.join(repo, 'apps/desktop');
const out = process.env.LAYOUT_OUT ?? path.join(here, 'dist');

let browser;
let page;

before(async () => {
  const { build } = await import(path.join(desktop, 'node_modules/vite/dist/node/index.js'));
  await build({
    configFile: path.join(desktop, 'vite.config.ts'),
    root: desktop,
    logLevel: 'error',
    resolve: {
      alias: Object.fromEntries(['react', 'react-dom'].map((m) => [m, path.join(desktop, 'node_modules', m)])),
    },
    build: {
      outDir: out,
      emptyOutDir: true,
      rollupOptions: {
        input: path.join(here, 'entry.tsx'),
        output: { entryFileNames: 'harness.js', assetFileNames: '[name][extname]' },
      },
    },
  });
  const { webkit } = await import(process.env.PLAYWRIGHT_CORE);
  browser = await webkit.launch({ executablePath: process.env.WEBKIT_EXECUTABLE });
  page = await browser.newPage({ viewport: { width: 1100, height: 760 } });
  await page.route('http://layout.test/**', async (route) => {
    const url = new URL(route.request().url());
    const rel = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    for (const file of [path.join(out, rel), path.join(here, rel), path.join(desktop, 'public', rel)]) {
      const body = await fs.readFile(file).catch(() => undefined);
      if (!body) continue;
      const type = file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/octet-stream';
      return route.fulfill({ body, contentType: type });
    }
    return route.fulfill({ status: 404 });
  });
  await page.goto('http://layout.test/');
  await page.waitForSelector('button');
  await page.evaluate(() => document.fonts.ready);
});

after(() => browser?.close());

const button = () => page.$eval('button', (b) => ({ label: b.textContent, disabled: b.disabled }));
const notice = () => page.$$eval('section p', (ps) => ps.map((p) => p.textContent).filter((t) => t.startsWith('诊断包')));
async function exportWith(settle) {
  await page.click('button');
  await page.waitForFunction(() => window.__pending);
  const during = await button();
  await page.evaluate(settle);
  await page.waitForFunction(() => !document.querySelector('button').disabled);
  return { during, after: await button(), notice: await notice() };
}

const IDLE = { label: '导出诊断包', disabled: false };
const BUSY = { label: '正在导出诊断包…', disabled: true };

test('a save panel that returns no path shows the export as not written and why, and re-enables the button', async () => {
  const r = await exportWith(() => {
    const p = window.__pending;
    window.__pending = undefined;
    p.resolve(null);
  });
  assert.deepEqual(r.during, BUSY);
  assert.deepEqual(r.after, IDLE);
  assert.deepEqual(r.notice, [
    '诊断包未导出：保存面板已取消或没有返回保存位置，未写出文件。在「前往文件夹」里按 Return 会关闭整个保存面板；请双击候选目录后再存储。',
  ]);
});

test('at 400px the not-exported notice wraps inside the panel', async () => {
  await page.setViewportSize({ width: 400, height: 760 });
  const fit = await page.$eval('section', (s) => ({ scroll: s.scrollWidth, client: s.clientWidth }));
  await page.setViewportSize({ width: 1100, height: 760 });
  assert.ok(fit.scroll <= fit.client, `notice overflows the panel: ${fit.scroll} > ${fit.client}`);
});

test('a written export still names its path', async () => {
  const r = await exportWith(() => {
    const p = window.__pending;
    window.__pending = undefined;
    p.resolve('/Users/me/durio-diagnostics.jsonl');
  });
  assert.deepEqual(r.during, BUSY);
  assert.deepEqual(r.after, IDLE);
  assert.deepEqual(r.notice, ['诊断包已导出到 /Users/me/durio-diagnostics.jsonl']);
});

test('a failed export still shows the host error', async () => {
  const r = await exportWith(() => {
    const p = window.__pending;
    window.__pending = undefined;
    p.reject('无法导出诊断包：Permission denied (os error 13)');
  });
  assert.deepEqual(r.after, IDLE);
  assert.deepEqual(r.notice, ['诊断包无法导出诊断包：Permission denied (os error 13)']);
});
