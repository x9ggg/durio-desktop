// Same Vite / WebKit setup as review-card-layout-harness; no product markup copied.
import { strict as assert } from 'node:assert';
import fs from 'node:fs/promises';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const desktop = path.resolve(here, '../../../apps/desktop');
const out = process.env.LAYOUT_OUT;
if (!out) throw new Error('Set LAYOUT_OUT outside the fixture input directory');
let browser;
let page;
const measured = {};
const errors = [];

before(async () => {
  const { build } = await import(path.join(desktop, 'node_modules/vite/dist/node/index.js'));
  await build({
    configFile: path.join(desktop, 'vite.config.ts'), root: desktop, logLevel: 'error',
    resolve: { alias: Object.fromEntries(['react', 'react-dom'].map((m) => [m, path.join(desktop, 'node_modules', m)])) },
    build: { outDir: out, emptyOutDir: true, rollupOptions: {
      input: path.join(here, 'entry.jsx'), output: { entryFileNames: 'harness.js', assetFileNames: '[name][extname]' },
    } },
  });
  const { webkit } = await import(process.env.PLAYWRIGHT_CORE);
  browser = await webkit.launch({ executablePath: process.env.WEBKIT_EXECUTABLE });
  page = await browser.newPage({ viewport: { width: 1100, height: 760 } });
  page.setDefaultTimeout(10000);
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route('https://layout.test/**', async (route) => {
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
  await page.goto('https://layout.test/');
  await page.waitForSelector('li[data-selected]');
  await page.evaluate(() => document.fonts.ready);
  for (const width of [1100, 460, 400]) {
    await page.setViewportSize({ width, height: 760 });
    measured[width] = { fresh: await measure('fresh', width) };
    await page.locator('li[data-selected]').click();
    await page.getByText(/^继续任务「/).waitFor();
    measured[width].continuing = await measure('continuing', width);
    await page.getByRole('button', { name: '新任务', exact: true }).click();
    await page.getByText(/^新任务：/).waitFor();
    measured[width].reset = await measure('reset', width);
  }
  await fs.writeFile(path.join(out, 'measure.json'), JSON.stringify(measured, null, 2));
  console.log(JSON.stringify(measured));
});
after(() => browser?.close());

async function measure(state, width) {
  const row = page.locator('form p').filter({ has: page.getByRole('button', { name: '新任务', exact: true }) });
  const result = await row.evaluate((line) => {
    const lines = (el) => {
      const range = document.createRange();
      range.selectNodeContents(el);
      return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
    };
    const box = line.getBoundingClientRect();
    return {
      width: box.width, height: box.height, scroll: line.scrollWidth - line.clientWidth,
      pageScroll: document.documentElement.scrollWidth - window.innerWidth,
      descriptionLines: lines(line.firstElementChild),
      buttons: [...line.querySelectorAll('button')].map((b) => {
        const r = b.getBoundingClientRect();
        return { label: b.textContent, lines: lines(b), width: r.width, height: r.height,
          left: r.left - box.left, top: r.top - box.top, disabled: b.disabled };
      }),
    };
  });
  if (state !== 'reset') await page.locator('section').screenshot({ path: path.join(out, `${state}-${width}.png`) });
  return result;
}

for (const width of [1100, 460, 400]) {
  test(`at ${width}px continuing task buttons stay single-line without overflowing their row`, () => {
    const row = measured[width].continuing;
    assert.ok(row.descriptionLines > 1, 'fixture must exercise a multiline continuation');
    for (const b of row.buttons) assert.equal(b.lines, 1, `${width}px ${b.label} wraps to ${b.lines} lines`);
    assert.equal(row.scroll, 0, 'continuation row scrolls horizontally');
    if (width === 1100) assert.equal(row.pageScroll, 0, 'composer makes the page scroll horizontally');
  });
  test(`at ${width}px new task buttons stay single-line and reset restores the initial layout`, () => {
    const row = measured[width].fresh;
    for (const b of row.buttons) assert.equal(b.lines, 1, `${width}px ${b.label} wraps to ${b.lines} lines`);
    assert.equal(row.scroll, 0);
    assert.equal(row.buttons[0].disabled, true);
    assert.deepEqual(measured[width].reset, row);
  });
}

test('an accepted task remains visible and is sent again before the run list refreshes', async () => {
  await page.setViewportSize({ width: 1100, height: 760 });
  const input = page.getByPlaceholder('对 Pi 说一句话');
  const send = page.getByRole('button', { name: '发送', exact: true });
  await input.fill('first synthetic input');
  await send.click();
  await page.getByText('继续刚受理的任务', { exact: true }).waitFor();
  assert.equal(await page.getByRole('button', { name: '新任务', exact: true }).isEnabled(), true);
  const accepted = await measure('accepted', 1100);
  for (const b of accepted.buttons) assert.equal(b.lines, 1);
  await input.fill('second synthetic input');
  await send.click();
  await page.waitForFunction(() => window.submissions.length === 2);
  assert.deepEqual(await page.evaluate(() => window.submissions.map((s) => s.taskId)), [null, 'accepted-task']);
  await page.getByRole('button', { name: '新任务', exact: true }).click();
  await page.getByText(/^新任务：/).waitFor();
  await input.fill('third synthetic input');
  await send.click();
  await page.waitForFunction(() => window.submissions.length === 3);
  assert.equal(await page.evaluate(() => window.submissions[2].taskId), null);
  assert.deepEqual(errors, [], 'WebKit render errors');
});
