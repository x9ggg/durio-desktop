// 在 WebKit（Playwright WebKit，与 WKWebView 同一引擎）里渲染真实 ReviewPanel 与应用 CSS，
// 按 App 的 max-w-3xl 容器，在 1100px（默认窗口）与 560／460／400px（tauri.conf 无 minWidth，可拖到）视口
// 量每个文件卡与批次头的状态文字、卡片高度和按钮文字行数。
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
const NARROW = [560, 460, 400];
const measured = {};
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
  const page = await browser.newPage({ viewport: { width: 1100, height: 760 } });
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
  for (const width of [1100, ...NARROW]) {
    await page.setViewportSize({ width, height: 760 });
    const rowsAt = await page.$$eval('li', (items) =>
      items.map((li) => {
        const line = li.querySelector('p');
        const spans = [...line.children].filter((el) => el.tagName === 'SPAN' && !el.querySelector('button'));
        const status = spans[spans.length - 1];
        const lh = parseFloat(getComputedStyle(status).lineHeight);
        const r = status.getBoundingClientRect();
        const buttons = [...line.querySelectorAll('button')].map((b) => b.getBoundingClientRect());
        const content = line.getBoundingClientRect();
        const labelLines = (button) => {
          const range = document.createRange();
          range.selectNodeContents(button);
          return [...new Set([...range.getClientRects()].map((r) => Math.round(r.top)))].length;
        };
        const cardRight = li.getBoundingClientRect().right;
        const sizeLines = [...li.querySelectorAll('dd')].flatMap((dd) => {
          const text = dd.firstChild;
          const size = /\d+[ \u00a0]字节/.exec(text?.textContent ?? '');
          if (!size) return [];
          const range = document.createRange();
          range.setStart(text, size.index);
          range.setEnd(text, size.index + size[0].length);
          return [[size[0], new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size]];
        });
        return {
          overflowRight: Math.round(Math.max(...[...li.querySelectorAll('*')].map((el) => el.getBoundingClientRect().right)) - cardRight),
          sizeLines,
          buttonGaps: buttons.slice(1).map((b, i) => Math.round(b.left - buttons[i].right)),
          buttonTops: [...new Set(buttons.map((b) => Math.round(b.top)))].length,
          buttonsRightGap: Math.round(content.right - Math.max(...buttons.map((b) => b.right))),
          buttonLabels: [...line.querySelectorAll('button')].map((b) => [b.textContent, labelLines(b)]),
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
    const headersAt = await page.$$eval('main div.rounded-md > div:first-child', (items) =>
      items.map((div) => {
        const status = div.children[2];
        const labelLines = (button) => {
          const range = document.createRange();
          range.selectNodeContents(button);
          return [...new Set([...range.getClientRects()].map((r) => Math.round(r.top)))].length;
        };
        return {
          buttonLabels: [...div.querySelectorAll('button')].map((b) => [b.textContent, labelLines(b)]),
          status: status.textContent,
          statusWidth: Math.round(status.getBoundingClientRect().width),
          statusLines: Math.round(status.getBoundingClientRect().height / parseFloat(getComputedStyle(status).lineHeight)),
        };
      }),
    );
    const pageOverflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    measured[width] = { rows: rowsAt, headers: headersAt, pageOverflow };
    const suffix = width === 1100 ? '' : `-${width}`;
    await page.screenshot({ path: path.join(out, `review${suffix}.png`), fullPage: true });
    await fs.writeFile(path.join(out, `measure${suffix}.json`), JSON.stringify(measured[width], null, 2));
  }
  console.log(JSON.stringify(measured));
  ({ rows, headers } = measured[1100]);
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

for (const width of NARROW) {
  test(`at ${width}px no file status breaks into a column`, () => {
    for (const row of measured[width].rows) {
      assert.ok(row.statusLines <= 2, `${width}px ${row.path}: status took ${row.statusLines} lines at ${row.statusWidth}px`);
    }
  });

  test(`at ${width}px the batch header status keeps a phrase column`, () => {
    for (const h of measured[width].headers) {
      assert.ok(h.statusLines <= 3, `${width}px header "${h.status}" took ${h.statusLines} lines at ${h.statusWidth}px`);
    }
  });

  test(`at ${width}px every action button label stays on one line`, () => {
    const cards = [...measured[width].rows, ...measured[width].headers];
    for (const [label, lines] of cards.flatMap((c) => c.buttonLabels)) {
      assert.equal(lines, 1, `${width}px button "${label}" broke over ${lines} lines`);
    }
  });
}

for (const width of [460, 400]) {
  test(`at ${width}px the renamed card label stays inside the card without horizontal scroll`, () => {
    const renamed = measured[width].rows.find((r) => r.path.endsWith('ReviewPanelLayout.tsx'));
    assert.ok(renamed, 'no renamed card');
    assert.ok(renamed.overflowRight <= 0, `${width}px renamed card overflows its right edge by ${renamed.overflowRight}px`);
    assert.ok(measured[width].pageOverflow <= 0, `${width}px page scrolls horizontally by ${measured[width].pageOverflow}px`);
  });

  test(`at ${width}px a long unbroken fact value wraps inside its card`, () => {
    const link = measured[width].rows.find((r) => r.path === 'link');
    assert.ok(link, 'no symlink card');
    assert.ok(link.overflowRight <= 0, `${width}px symlink card overflows its right edge by ${link.overflowRight}px`);
  });

  test(`at ${width}px every version fact keeps the byte count and 字节 on one line`, () => {
    const sizes = measured[width].rows.flatMap((r) => r.sizeLines.map(([text, lines]) => [r.path, text, lines]));
    assert.ok(sizes.length > 0, 'no byte facts measured');
    for (const [name, text, lines] of sizes) {
      assert.equal(lines, 1, `${width}px ${name}: "${text}" broke over ${lines} lines`);
    }
  });
}
