// 在 WebKit（Playwright WebKit，与 WKWebView 同一引擎）里渲染真实 ReviewPanel 与应用 CSS，
// 按 App 的 max-w-3xl 容器、1100px 视口量每个文件卡的状态文字与卡片高度。
// 依赖仓库外的 playwright-core（PLAYWRIGHT_CORE 指向其入口），所以不进 pnpm test，只作原生前的渲染证据。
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
let rows;
let headers;

before(async () => {
  const { build } = await import(path.join(desktop, 'node_modules/vite/dist/node/index.js'));
  await build({
    configFile: path.join(desktop, 'vite.config.ts'),
    root: desktop,
    logLevel: 'error',
    // 夹具在 apps/desktop 之外，裸模块按应用自己的 node_modules 解析。
    resolve: {
      alias: Object.fromEntries(
        ['react', 'react-dom'].map((m) => [
          m,
          path.join(desktop, 'node_modules', m),
        ]),
      ),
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
  const page = await browser.newPage({ viewport: { width: Number(process.env.LAYOUT_WIDTH ?? 1100), height: 760 } });
  await page.route('http://layout.test/**', async (route) => {
    const url = new URL(route.request().url());
    const rel = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    const candidates = [path.join(out, rel), path.join(here, rel), path.join(desktop, 'public', rel)];
    for (const file of candidates) {
      const body = await fs.readFile(file).catch(() => undefined);
      if (!body) continue;
      const type = file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.html') ? 'text/html' : 'application/octet-stream';
      return route.fulfill({ body, contentType: type });
    }
    return route.fulfill({ status: 404 });
  });
  await page.goto('http://layout.test/');
  await page.waitForSelector('li');
  await page.evaluate(() => document.fonts.ready);
  rows = await page.$$eval('li', (items) =>
    items.map((li) => {
      const line = li.querySelector('p');
      const spans = [...line.children].filter((el) => el.tagName === 'SPAN' && !el.querySelector('button'));
      const status = spans[spans.length - 1];
      const lh = parseFloat(getComputedStyle(status).lineHeight);
      const r = status.getBoundingClientRect();
      const buttons = [...line.querySelectorAll('button')].map((b) => b.getBoundingClientRect());
      const content = line.getBoundingClientRect();
      return {
        buttonGaps: buttons.slice(1).map((b, i) => Math.round(b.left - buttons[i].right)),
        buttonTops: [...new Set(buttons.map((b) => Math.round(b.top)))].length,
        buttonsRightGap: Math.round(content.right - Math.max(...buttons.map((b) => b.right))),
        path: spans[0].textContent,
        status: status.textContent,
        statusWidth: Math.round(r.width),
        statusLines: Math.round(r.height / lh),
        lineHeight: lh,
        cardHeight: Math.round(li.getBoundingClientRect().height),
        cardWidth: Math.round(li.getBoundingClientRect().width),
      };
    }),
  );
  headers = await page.$$eval('main div.rounded-md > div:first-child', (items) =>
    items.map((div) => {
      const status = div.children[2];
      return {
        status: status.textContent,
        statusWidth: Math.round(status.getBoundingClientRect().width),
        statusLines: Math.round(status.getBoundingClientRect().height / parseFloat(getComputedStyle(status).lineHeight)),
      };
    }),
  );
  console.log(JSON.stringify(headers, null, 2));
  await page.screenshot({ path: path.join(out, 'review.png'), fullPage: true });
  await fs.writeFile(path.join(out, 'measure.json'), JSON.stringify(rows, null, 2));
  console.log(JSON.stringify(rows, null, 2));
});

after(() => browser?.close());

const LONG = '待审阅 · 请重新确认当前磁盘版本';

for (const name of ['config.txt', 'hello.txt', 'mixed.txt', 'gone.txt', 'ok.txt']) {
  test(`${name} status text is at most two lines in the real card width`, () => {
    const row = rows.find((r) => r.path === name);
    assert.ok(row, `no card for ${name}`);
    assert.ok(row.statusLines <= 2, `${name}: "${row.status}" took ${row.statusLines} lines at ${row.statusWidth}px`);
  });
}

test('the two-label superseded status keeps a phrase-wide column, not one character per line', () => {
  const row = rows.find((r) => r.path === 'config.txt');
  assert.equal(row.status, LONG);
  assert.ok(row.statusWidth >= 150, `status column is ${row.statusWidth}px wide`);
});

// 上限 = 按钮行 + 三行版本 + 两行长路径（长路径卡修复前后都是 142px），一字一行的卡片是 230–308px。
test('every file card stays within seven text lines of height', () => {
  for (const row of rows) {
    assert.ok(row.cardHeight <= row.lineHeight * 7 + 40, `${row.path}: card ${row.cardHeight}px`);
  }
});

test('the longest batch header status wraps as a phrase column of at most three lines', () => {
  const holding = headers.find((h) => h.status.startsWith('写入者仍持有写入归属'));
  assert.ok(holding, JSON.stringify(headers));
  assert.ok(holding.statusLines <= 3 && holding.statusWidth >= 150, JSON.stringify(holding));
});

test('the three file actions stay together on one line at the card right edge', () => {
  for (const row of rows) {
    assert.equal(row.buttonTops, 1, `${row.path}: actions split over ${row.buttonTops} lines`);
    assert.ok(row.buttonGaps.every((gap) => gap >= 6), `${row.path}: action gaps ${row.buttonGaps}`);
    assert.ok(row.buttonsRightGap <= 1, `${row.path}: actions end ${row.buttonsRightGap}px before the edge`);
  }
});
