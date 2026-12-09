// Ticket #186 Track A — Playwright WebKit Quantitative Visual, Geometry, Security & A11y Audit.
// Builds the REAL apps/desktop/src/App.tsx + styles.css + tokens.css + GeistMono-Variable.woff2
// with synthetic Tauri IPC/window/event bridge served over intercepted https://layout.test/,
// then launches REAL Playwright WebKit (never Chromium).
import { strict as assert } from 'node:assert';
import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '../../..');
const desktop = path.join(repoRoot, 'apps/desktop');

const PLAYWRIGHT_CORE =
  process.env.PLAYWRIGHT_CORE || '/Users/nineofour/.npm/_npx/31e32ef8478fbf80/node_modules/playwright-core/index.mjs';
const WEBKIT_EXECUTABLE =
  process.env.WEBKIT_EXECUTABLE || '/Users/nineofour/Library/Caches/ms-playwright/webkit-2359/pw_run.sh';
const ARTIFACTS_DIR =
  process.env.AUDIT_186_ARTIFACTS || path.join(os.homedir(), 'Durio-artifacts/ui-design-178/webkit');
const SCREENSHOTS_DIR = path.join(ARTIFACTS_DIR, 'screenshots');

const WORKBENCH_COMMAND_IDS = [
  'view.workbench',
  'view.project',
  'view.history',
  'panel.focusFileTree',
  'panel.focusSearch',
  'panel.focusReplace',
  'panel.modelService',
  'panel.toolchain',
  'panel.dataManagement',
  'panel.globalInstructions',
  'quickOpen.files',
  'quickOpen.projects',
  'project.openFolder',
  'project.cloneRepository',
  'project.addWorkspace',
  'project.viewArchived',
  'editor.save',
  'editor.closeTab',
  'editor.toggleEol',
  'git.refresh',
  'git.init',
  'git.focusCommitBox',
  'git.openBranchPicker',
];

const MIME_BY_EXT = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.json': 'application/json; charset=utf-8',
};

let buildOutDir;
let browser;
let page;
const pageErrors = [];
const consoleErrors = [];
const consoleWarnings = [];
const report = {
  generatedAt: new Date().toISOString(),
  ticket: 'T186',
  engine: 'webkit',
  webkitExecutable: WEBKIT_EXECUTABLE,
  group1Geometry: {},
  group2DensityAndOverlays: {},
  group3ChatRichTextAndRunBar: {},
  group4ViewsTabsCommandsA11y: {},
  screenshots: [],
};

async function walkFiles(dir) {
  const entries = await fs.readdir(dir, { withFileTypes: true }).catch(() => []);
  const out = [];
  for (const e of entries) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) out.push(...(await walkFiles(p)));
    else out.push(p);
  }
  return out;
}

async function takeShot(name) {
  await fs.mkdir(SCREENSHOTS_DIR, { recursive: true });
  const filePath = path.join(SCREENSHOTS_DIR, `${name}.png`);
  await page.screenshot({ path: filePath, fullPage: false });
  report.screenshots.push(path.relative(ARTIFACTS_DIR, filePath));
  return filePath;
}

async function waitFrames(n = 3) {
  await page.evaluate(
    (count) =>
      new Promise((resolve) => {
        let left = count;
        const step = () => {
          left -= 1;
          if (left <= 0) resolve();
          else requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
      }),
    n,
  );
}

async function ensureWorkbench() {
  const backBtn = page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]');
  if (await backBtn.isVisible().catch(() => false)) {
    await backBtn.click();
    await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
    await waitFrames(3);
  }
}

async function ensureSidebarOpen() {
  const foot = page.locator('nav[aria-label="侧栏底栏导航"]');
  if (!(await foot.isVisible().catch(() => false))) {
    await page.locator('header.du-shell-titlebar button[aria-label="展开侧栏"]').click();
    await foot.waitFor({ state: 'visible' });
    await waitFrames(2);
  }
}

async function openSidebarFooterRoute(prefix, waitSelector) {
  await ensureWorkbench();
  await ensureSidebarOpen();
  const btn = page.locator(`nav[aria-label="侧栏底栏导航"] button[aria-label^="${prefix}"]`).first();
  await btn.click();
  await page.locator(waitSelector).waitFor({ state: 'visible' });
  await waitFrames(3);
}

async function setThemeViaSettings(themeLabel) {
  const alreadySettings = await page.locator('.du-settings-shell').isVisible().catch(() => false);
  if (!alreadySettings) {
    await openSidebarFooterRoute('设置', '.du-settings-shell');
  }
  await page.locator('button[data-settings-nav="appearance"]').click();
  await page.locator('fieldset[aria-label="外观主题"] button', { hasText: themeLabel }).click();
  await waitFrames(3);
  await ensureWorkbench();
}

async function ensureRightPanelOpen() {
  const rpanel = page.locator('aside[aria-label="右侧面板"]');
  if (!(await rpanel.isVisible().catch(() => false))) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
    await rpanel.waitFor({ state: 'visible' });
    await waitFrames(2);
  }
}

async function selectRightTab(tabText) {
  await ensureRightPanelOpen();
  const tab = page.locator('aside[aria-label="右侧面板"] [role="tab"]', { hasText: tabText }).first();
  await tab.click();
  await waitFrames(3);
}

async function ensureFilesPanelOpen() {
  const split = page.locator('section[aria-label="编辑器分栏"]');
  if (!(await split.isVisible().catch(() => false))) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    await split.waitFor({ state: 'visible' });
    await waitFrames(3);
  }
  const tree = page.locator('.du-shell-filetree');
  if (!(await tree.isVisible().catch(() => false))) {
    const showTreeBtn = page.locator('button[aria-label="展开文件树"]');
    await showTreeBtn.waitFor({ state: 'visible' });
    await showTreeBtn.click();
    await tree.waitFor({ state: 'visible' });
    await waitFrames(3);
  }
  const treeBox = await tree.boundingBox();
  assert.ok(
    treeBox && treeBox.width > 0 && treeBox.height > 0,
    `.du-shell-filetree must be visibly expanded (got ${JSON.stringify(treeBox)})`,
  );
}

async function ensureTerminalOpen() {
  const drawer = page.locator('section[aria-label="终端抽屉"]');
  if (!(await drawer.isVisible().catch(() => false))) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await drawer.waitFor({ state: 'visible' });
    await waitFrames(3);
  }
}

async function checkHorizontalOverflow() {
  return page.evaluate(() => ({
    docOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    bodyOverflow: document.body.scrollWidth - document.documentElement.clientWidth,
    clientWidth: document.documentElement.clientWidth,
    clientHeight: document.documentElement.clientHeight,
  }));
}

async function assertElementWithinViewport(selector, label) {
  const box = await page.evaluate((sel) => {
    const el = document.querySelector(sel);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return {
      left: r.left,
      top: r.top,
      right: r.right,
      bottom: r.bottom,
      width: r.width,
      height: r.height,
      vw: window.innerWidth,
      vh: window.innerHeight,
    };
  }, selector);
  assert.ok(box, `${label}: selector ${selector} must exist`);
  assert.ok(box.width > 0 && box.height > 0, `${label}: must have positive size (${JSON.stringify(box)})`);
  assert.ok(
    box.left >= -1 && box.top >= -1 && box.right <= box.vw + 1 && box.bottom <= box.vh + 1,
    `${label}: must stay inside viewport (${JSON.stringify(box)})`,
  );
  return box;
}

before(async () => {
  await fs.mkdir(ARTIFACTS_DIR, { recursive: true });
  await fs.mkdir(SCREENSHOTS_DIR, { recursive: true });
  buildOutDir = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-186-webkit-build-'));

  const { build } = await import(path.join(desktop, 'node_modules/vite/dist/node/index.js'));
  await build({
    configFile: path.join(desktop, 'vite.config.ts'),
    root: desktop,
    logLevel: 'error',
    resolve: {
      alias: Object.fromEntries(['react', 'react-dom'].map((m) => [m, path.join(desktop, 'node_modules', m)])),
    },
    build: {
      outDir: buildOutDir,
      emptyOutDir: true,
      rollupOptions: {
        input: path.join(here, 'entry.jsx'),
        output: {
          entryFileNames: 'harness.js',
          chunkFileNames: 'assets/[name]-[hash].js',
          assetFileNames: 'assets/[name]-[hash][extname]',
        },
      },
    },
  });

  const builtFiles = await walkFiles(buildOutDir);
  const cssLinks = builtFiles
    .filter((f) => f.endsWith('.css'))
    .sort()
    .map((f) => `<link rel="stylesheet" href="/${path.relative(buildOutDir, f).replace(/\\/g, '/')}" />`)
    .join('\n    ');

  const html = `<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>durio — Ticket 186 Track A WebKit Audit</title>
    ${cssLinks}
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/harness.js"></script>
  </body>
</html>
`;
  await fs.writeFile(path.join(buildOutDir, 'index.html'), html);

  const { webkit } = await import(PLAYWRIGHT_CORE);
  browser = await webkit.launch({ executablePath: WEBKIT_EXECUTABLE });
  page = await browser.newPage({ viewport: { width: 1280, height: 820 }, colorScheme: 'light' });
  page.setDefaultTimeout(12000);

  page.on('pageerror', (err) => {
    pageErrors.push(String(err?.stack || err?.message || err));
  });
  page.on('console', (msg) => {
    if (msg.type() === 'error') consoleErrors.push(msg.text());
    else if (msg.type() === 'warning') consoleWarnings.push(msg.text());
  });

  await page.route('https://layout.test/**', async (route) => {
    const url = new URL(route.request().url());
    const rel = url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1));
    for (const candidate of [
      path.join(buildOutDir, rel),
      path.join(desktop, 'public', rel),
      path.join(here, rel),
    ]) {
      const body = await fs.readFile(candidate).catch(() => undefined);
      if (!body) continue;
      const ext = path.extname(candidate).toLowerCase();
      return route.fulfill({ body, contentType: MIME_BY_EXT[ext] || 'application/octet-stream' });
    }
    return route.fulfill({ status: 404, body: `Not found: ${rel}` });
  });

  await page.goto('https://layout.test/');
  await page.locator('header.du-shell-titlebar').waitFor({ state: 'visible' });
  const firstSessionRow = page.locator('button[data-session-key]').first();
  await firstSessionRow.waitFor({ state: 'visible' });
  await page.evaluate(() => document.fonts.ready);
  await waitFrames(3);
  if (await page.locator('.du-welcome').isVisible().catch(() => false)) {
    await firstSessionRow.click();
  }
  await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
  await page.locator('article[data-run-id="run-s1-6"]').waitFor({ state: 'visible' });
  await waitFrames(4);
});

after(async () => {
  try {
    const unhandled = page ? await page.evaluate(() => window.__UNHANDLED_COMMANDS__ || []).catch(() => []) : [];
    report.pageErrors = pageErrors;
    report.consoleErrors = consoleErrors;
    report.consoleWarnings = consoleWarnings;
    report.unhandledTauriCommands = unhandled;

    await fs.writeFile(path.join(ARTIFACTS_DIR, 'measurements.json'), JSON.stringify(report, null, 2));
    await fs.writeFile(
      path.join(ARTIFACTS_DIR, 'console-and-errors.log'),
      [
        `pageErrors (${pageErrors.length}):`,
        ...pageErrors.map((e) => `  - ${e}`),
        `consoleErrors (${consoleErrors.length}):`,
        ...consoleErrors.map((e) => `  - ${e}`),
        `consoleWarnings (${consoleWarnings.length}):`,
        ...consoleWarnings.map((e) => `  - ${e}`),
        `unhandledTauriCommands (${unhandled.length}):`,
        ...unhandled.map((u) => `  - ${JSON.stringify(u)}`),
      ].join('\n') + '\n',
    );

    const allArtifactFiles = (await walkFiles(ARTIFACTS_DIR))
      .filter((f) => path.basename(f) !== 'sha256.txt')
      .sort();
    const lines = [];
    for (const file of allArtifactFiles) {
      const buf = await fs.readFile(file);
      const hash = crypto.createHash('sha256').update(buf).digest('hex');
      lines.push(`${hash}  ${path.relative(ARTIFACTS_DIR, file)}`);
    }
    await fs.writeFile(path.join(ARTIFACTS_DIR, 'sha256.txt'), lines.join('\n') + '\n');
  } finally {
    await browser?.close();
    if (buildOutDir) await fs.rm(buildOutDir, { recursive: true, force: true }).catch(() => {});
  }
});

test('Group 1: Exact control radii (8px/12px/18px) and 32x32 circular send/stop button across viewports and dual themes', async () => {
  const viewports = [
    { name: '1280x820', width: 1280, height: 820 },
    { name: '1100x760', width: 1100, height: 760 },
    { name: '900x640', width: 900, height: 640 },
  ];
  const themes = [
    { key: 'custard', label: '淡黄' },
    { key: 'husk', label: '夜' },
  ];

  for (const theme of themes) {
    await page.setViewportSize({ width: 1280, height: 820 });
    await setThemeViaSettings(theme.label);
    report.group1Geometry[theme.key] = {};

    // Measure workbench controls (.du-btn, .du-composer, .du-send-stop, .du-vr, .du-cc)
    await selectRightTab('验证');
    for (const vp of viewports) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await waitFrames(3);
      const overflow = await checkHorizontalOverflow();
      assert.ok(overflow.docOverflow <= 0, `${theme.key}@${vp.name} horizontal overflow: ${JSON.stringify(overflow)}`);

      const wbMetrics = await page.evaluate(() => {
        const readRadius = (sel) => {
          const el = document.querySelector(sel);
          if (!el) return null;
          const r = el.getBoundingClientRect();
          const st = getComputedStyle(el);
          return { radius: st.borderTopLeftRadius, width: Math.round(r.width), height: Math.round(r.height) };
        };
        return {
          btn: readRadius('.du-btn'),
          composer: readRadius('.du-composer'),
          sendStop: readRadius('.du-send-stop'),
          vr: readRadius('.du-vr'),
          cc: readRadius('.du-cc'),
        };
      });

      assert.equal(wbMetrics.btn?.radius, '8px', `${theme.key}@${vp.name} .du-btn radius`);
      assert.equal(wbMetrics.composer?.radius, '18px', `${theme.key}@${vp.name} .du-composer radius`);
      assert.ok(wbMetrics.sendStop, `${theme.key}@${vp.name} .du-send-stop must exist`);
      assert.equal(wbMetrics.sendStop.width, 32, `${theme.key}@${vp.name} .du-send-stop width`);
      assert.equal(wbMetrics.sendStop.height, 32, `${theme.key}@${vp.name} .du-send-stop height`);
      assert.ok(parseFloat(wbMetrics.sendStop.radius) >= 999, `${theme.key}@${vp.name} .du-send-stop radius >= 999px`);
      if (wbMetrics.vr) {
        assert.equal(wbMetrics.vr.radius, '12px', `${theme.key}@${vp.name} .du-vr radius`);
      }
      assert.ok(wbMetrics.cc, `${theme.key}@${vp.name} .du-cc must exist`);
      assert.equal(wbMetrics.cc.radius, '12px', `${theme.key}@${vp.name} .du-cc radius`);
      report.group1Geometry[theme.key][vp.name] = wbMetrics;
      if (vp.name === '1280x820' || vp.name === '900x640') {
        await takeShot(`${theme.key}-${vp.name}-workbench`);
      }
    }

    // 1279 <-> 1280 breakpoint round-trip
    await page.setViewportSize({ width: 1279, height: 820 });
    await waitFrames(3);
    const ov1279 = await checkHorizontalOverflow();
    assert.ok(ov1279.docOverflow <= 0, `${theme.key}@1279x820 overflow`);
    await page.setViewportSize({ width: 1280, height: 820 });
    await waitFrames(3);
    const ov1280 = await checkHorizontalOverflow();
    assert.ok(ov1280.docOverflow <= 0, `${theme.key}@1280x820 overflow after round-trip`);

    // SettingsView: .du-sset-card (12px) and .du-field-box (8px)
    await openSidebarFooterRoute('设置', '.du-settings-shell');
    await page.locator('button[data-settings-nav="model"]').click();
    await waitFrames(3);
    const settingsRadii = await page.evaluate(() => ({
      ssetCard: getComputedStyle(document.querySelector('.du-sset-card')).borderTopLeftRadius,
      fieldBox: document.querySelector('.du-field-box')
        ? getComputedStyle(document.querySelector('.du-field-box')).borderTopLeftRadius
        : null,
    }));
    assert.equal(settingsRadii.ssetCard, '12px', `${theme.key} .du-sset-card radius`);
    if (settingsRadii.fieldBox) {
      assert.equal(settingsRadii.fieldBox, '8px', `${theme.key} .du-field-box radius`);
    }
    await takeShot(`${theme.key}-1280x820-settings`);

    // TraceView: .du-dt-wrap (12px) and .du-select (8px)
    await openSidebarFooterRoute('追踪', '.du-trace-root');
    const traceRadii = await page.evaluate(() => ({
      dtWrap: document.querySelector('.du-dt-wrap')
        ? getComputedStyle(document.querySelector('.du-dt-wrap')).borderTopLeftRadius
        : null,
      select: document.querySelector('.du-select select')
        ? getComputedStyle(document.querySelector('.du-select select')).borderTopLeftRadius
        : null,
      fieldBox: document.querySelector('.du-field-box')
        ? getComputedStyle(document.querySelector('.du-field-box')).borderTopLeftRadius
        : null,
    }));
    assert.equal(traceRadii.dtWrap, '12px', `${theme.key} .du-dt-wrap radius`);
    assert.equal(traceRadii.select, '8px', `${theme.key} .du-select radius`);
    if (traceRadii.fieldBox) {
      assert.equal(traceRadii.fieldBox, '8px', `${theme.key} trace .du-field-box radius`);
    }
    await takeShot(`${theme.key}-1280x820-trace`);
    report.group1Geometry[theme.key].settingsAndTrace = { settingsRadii, traceRadii };

    await ensureWorkbench();
  }

  // Restore Custard light theme for subsequent groups
  await setThemeViaSettings('淡黄');
});

test('Group 2: High-density noise reduction and overlay viewport containment (TitleBar 5 actions, sidebar pop, FilesPanel pop & QuickOpen 600px, TerminalPanel, side-foot)', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await ensureWorkbench();
  await ensureSidebarOpen();

  // 1. TitleBar strictly 5 actions
  const titlebarBtnCount = await page.locator('[role="toolbar"][aria-label="工作台操作"] button').count();
  assert.equal(titlebarBtnCount, 5, 'TitleBar toolbar must contain strictly 5 action buttons');

  // 2. Active project row has NO 4-button flat strip; clicking ⋯ opens .du-pop with 归档项目 inside viewport
  const firstProjItem = page.locator('.du-nav-proj-item').first();
  const rowButtonsCount = await firstProjItem.locator('.du-nav-proj-wrap > button').count();
  assert.equal(rowButtonsCount, 2, 'Active project row must only have main row button + ⋯ menu button (no 4-button wall)');
  await firstProjItem.locator('.du-nav-proj-more').click();
  await page.locator('.du-pop').first().waitFor({ state: 'visible' });
  const popText = await page.locator('.du-pop').first().innerText();
  assert.match(popText, /归档项目/, 'Project ActionMenu must include 归档项目');
  assert.doesNotMatch(popText, /从列表里移除/, 'Project ActionMenu must never say 从列表里移除');
  const projPopBox = await assertElementWithinViewport('.du-pop', 'Project ActionMenu .du-pop');
  await page.keyboard.press('Escape');
  await waitFrames(2);

  // 3. .du-side-foot zero horizontal overflow and unclipped version label
  const sideFootMetrics = await page.evaluate(() => {
    const foot = document.querySelector('nav[aria-label="侧栏底栏导航"].du-side-foot');
    const ver = foot?.querySelector('.du-side-ver');
    if (!foot || !ver) return null;
    const fRect = foot.getBoundingClientRect();
    const vRect = ver.getBoundingClientRect();
    return {
      overflow: foot.scrollWidth - foot.clientWidth,
      verText: ver.textContent?.trim(),
      verClipped: vRect.right > fRect.right + 1 || ver.scrollWidth > ver.clientWidth + 1,
    };
  });
  assert.ok(sideFootMetrics, '.du-side-foot and .du-side-ver must exist');
  assert.ok(sideFootMetrics.overflow <= 0, `.du-side-foot overflow: ${JSON.stringify(sideFootMetrics)}`);
  assert.equal(sideFootMetrics.verClipped, false, `.du-side-ver must not be clipped: ${JSON.stringify(sideFootMetrics)}`);

  // 4. FilesPanel at 900x640: no 8-button wall, .du-pop and 600px .du-qo inside viewport, zero h-scroll
  await page.setViewportSize({ width: 900, height: 640 });
  await waitFrames(3);
  await ensureFilesPanelOpen();
  const filesToolbarButtons = await page.locator('.du-shell-filetree .du-files-h button').count();
  assert.ok(
    filesToolbarButtons > 0 && filesToolbarButtons <= 6,
    `FilesPanel .du-files-h must expose compact controls without 8-button wall (got ${filesToolbarButtons})`,
  );
  const fileMoreBtn = page.locator('.du-shell-filetree button[aria-label="文件操作：README.md"]').first();
  await fileMoreBtn.waitFor({ state: 'visible' });
  await fileMoreBtn.click();
  const filesPop = page.locator('.du-pop').first();
  await filesPop.waitFor({ state: 'visible' });
  await waitFrames(2);
  const filesPopText = await filesPop.innerText();
  assert.match(filesPopText, /重命名/, 'FilesPanel .du-pop must include 重命名');
  assert.match(filesPopText, /删除/, 'FilesPanel .du-pop must include 删除');
  assert.match(filesPopText, /添加到上下文/, 'FilesPanel .du-pop must include 添加到上下文');
  const filesPopBox = await assertElementWithinViewport('.du-pop', 'FilesPanel .du-pop at 900x640');
  const ov900Files = await checkHorizontalOverflow();
  assert.ok(ov900Files.docOverflow <= 0, `900x640 FilesPanel overflow: ${JSON.stringify(ov900Files)}`);
  await takeShot('custard-900x640-files');
  await page.keyboard.press('Escape');
  await waitFrames(2);

  // Open QuickOpen at 900x640 and verify containment
  await page.keyboard.press('Meta+Shift+P');
  await page.locator('.du-qo').waitFor({ state: 'visible' });
  const qoBox900 = await assertElementWithinViewport('.du-qo', 'QuickOpen .du-qo at 900x640');
  const ov900Qo = await checkHorizontalOverflow();
  assert.ok(ov900Qo.docOverflow <= 0, `900x640 QuickOpen overflow: ${JSON.stringify(ov900Qo)}`);
  await page.keyboard.press('Escape');
  await waitFrames(2);

  // Close editor split, open TerminalPanel and check .du-term-s single-line compact without multi-line overflow
  await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
  await waitFrames(2);
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(2);
  await ensureTerminalOpen();
  const termRowMetrics = await page.evaluate(() => {
    const items = [...document.querySelectorAll('.du-term-s')];
    return items.map((el) => {
      const r = el.getBoundingClientRect();
      return {
        height: Math.round(r.height),
        overflowX: el.scrollWidth - el.clientWidth,
        text: el.textContent?.trim(),
      };
    });
  });
  assert.ok(termRowMetrics.length > 0, 'TerminalPanel must render at least one .du-term-s item');
  for (const row of termRowMetrics) {
    assert.ok(row.height <= 40, `.du-term-s must stay single-line compact (got ${JSON.stringify(row)})`);
    assert.ok(row.overflowX <= 1, `.du-term-s must not overflow horizontally (got ${JSON.stringify(row)})`);
  }
  await takeShot('custard-1280x820-terminal');
  // Collapse terminal drawer
  await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
  await waitFrames(2);

  report.group2DensityAndOverlays = {
    titlebarBtnCount,
    rowButtonsCount,
    projPopBox,
    sideFootMetrics,
    filesToolbarButtons,
    filesPopBox,
    qoBox900,
    termRowMetrics,
  };
});

test('Group 3: ChatStream RichText + XSS sanitization, ToolGroup/TurnFold collapse vs failed expand, FloatingRunBar pop, and ChatComposer stop/send switch', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await ensureWorkbench();

  // 1. RichText rendering + XSS neutralization
  const richTextAudit = await page.evaluate(() => {
    const rtNodes = [...document.querySelectorAll('.du-richtext')];
    const hasParagraph = rtNodes.some((n) => n.querySelector('p'));
    const hasList = rtNodes.some((n) => n.querySelector('ul li'));
    const hasInlineCode = rtNodes.some((n) => n.querySelector('code.du-code'));
    const codeBlock = document.querySelector('.du-richtext .du-codeblock');
    const hasCopyBtn = Boolean(codeBlock?.querySelector('button'));
    const dangerousNodes = rtNodes.reduce((acc, n) => acc + n.querySelectorAll('img, script').length, 0);
    const hasEscapedPayloadText = rtNodes.some((n) => n.textContent?.includes('<img src=x onerror="window.__xss=1">'));
    return {
      rtCount: rtNodes.length,
      hasParagraph,
      hasList,
      hasInlineCode,
      hasCodeBlock: Boolean(codeBlock),
      hasCopyBtn,
      dangerousNodes,
      xssGlobal: window.__xss,
      hasEscapedPayloadText,
    };
  });
  assert.ok(richTextAudit.rtCount > 0, 'RichText .du-richtext must render');
  assert.equal(richTextAudit.hasParagraph, true, 'RichText must render paragraphs');
  assert.equal(richTextAudit.hasList, true, 'RichText must render unordered list');
  assert.equal(richTextAudit.hasInlineCode, true, 'RichText must render inline .du-code');
  assert.equal(richTextAudit.hasCodeBlock, true, 'RichText must render fenced .du-codeblock');
  assert.equal(richTextAudit.hasCopyBtn, true, 'CodeBlock must provide one-click copy button');
  assert.equal(richTextAudit.dangerousNodes, 0, 'RichText must render 0 <img> or <script> elements');
  assert.equal(richTextAudit.xssGlobal, undefined, 'XSS payload must NEVER execute');
  assert.equal(richTextAudit.hasEscapedPayloadText, true, 'XSS payload must be safely escaped as plain text');

  // 2. ToolGroup / TurnFold: routine completed steps collapsed by default, failed step exempted and visible at top level
  const toolAudit = await page.evaluate(() => {
    const lastTurn = document.querySelector('article[data-run-id="run-s1-6"]');
    if (!lastTurn) return null;
    const groupHead = lastTurn.querySelector('.du-group > .du-tool-head');
    const groupCollapsed = groupHead?.getAttribute('aria-expanded') === 'false';
    const failedStep = lastTurn.querySelector('[data-tool-call-id="tc-run-s1-6-5"]');
    const failedOutsideGroup = Boolean(failedStep && !failedStep.closest('.du-group') && !failedStep.closest('.du-fold'));
    const failedHasErrorBadge = Boolean(failedStep?.querySelector('.du-del'));
    return {
      hasGroup: Boolean(groupHead),
      groupCollapsed,
      failedOutsideGroup,
      failedHasErrorBadge,
    };
  });
  assert.ok(toolAudit?.hasGroup && toolAudit.groupCollapsed, `Completed consecutive steps must be grouped & collapsed by default: ${JSON.stringify(toolAudit)}`);
  assert.equal(toolAudit.failedOutsideGroup, true, `Failed tool step must be exempted from ToolGroup/TurnFold and visible at top level: ${JSON.stringify(toolAudit)}`);
  assert.equal(toolAudit.failedHasErrorBadge, true, `Failed tool step must display error badge: ${JSON.stringify(toolAudit)}`);

  // Switch to completed session sess-2 to verify TurnFold (.du-fold) collapses routine steps by default, then restore sess-1
  await ensureSidebarOpen();
  await page.locator('button[data-session-key]').nth(1).click();
  await page.locator('.du-fold .du-fold-head').first().waitFor({ state: 'visible' });
  const completedFoldCollapsed = await page.locator('.du-fold .du-fold-head').first().getAttribute('aria-expanded');
  assert.equal(completedFoldCollapsed, 'false', 'Completed turn must fold routine steps into .du-fold collapsed by default');
  toolAudit.completedFoldCollapsed = completedFoldCollapsed === 'false';
  await page.locator('button[data-session-key]').first().click();
  await page.locator('article[data-run-id="run-s1-6"]').waitFor({ state: 'visible' });
  await waitFrames(3);

  // 3. FloatingRunBar single-line height <= 42px and upward .du-runbar-pop containment
  await page.evaluate(() => {
    window.__LIFECYCLE_MOCK__.setQueuedRuns([
      {
        id: 'q-186-1',
        projectId: 'proj-durio-shell',
        workspaceId: 'ws-core',
        workspaceLabel: 'durio-core',
        sessionId: 'sess-1',
        taskId: 'task-s1',
        input: '等待并发槽位释放的排队任务',
        createdAt: Date.now() - 3000,
        position: 1,
        state: 'queued',
      },
    ]);
    window.__LIFECYCLE_MOCK__.setOccupancy({ active: 2, max: 2 });
  });
  await waitFrames(4);
  const runbarRowHeight = await page.evaluate(() => {
    const row = document.querySelector('.du-runbar-row');
    return row ? Math.round(row.getBoundingClientRect().height) : null;
  });
  assert.ok(runbarRowHeight !== null && runbarRowHeight <= 42, `FloatingRunBar main row height must be <= 42px (got ${runbarRowHeight})`);
  await page.locator('.du-runbar-main').click();
  await page.locator('.du-runbar-pop').waitFor({ state: 'visible' });
  const runbarPopBox = await assertElementWithinViewport('.du-runbar-pop', 'FloatingRunBar .du-runbar-pop');
  await takeShot('custard-1280x820-chat-runbar-pop');
  await page.keyboard.press('Escape');
  await waitFrames(2);
  await page.evaluate(() => window.__LIFECYCLE_MOCK__.resetAll());
  await waitFrames(3);

  // 4. ChatComposer active run empty input -> .du-send-stop; non-whitespace input -> .du-send (not stop)
  assert.equal(await page.locator('.du-composer .du-send-stop').count(), 1, 'Empty active-run composer must show .du-send-stop');
  const textarea = page.locator('.du-composer textarea').first();
  await textarea.fill('追加一条验证指令');
  await waitFrames(2);
  assert.equal(await page.locator('.du-composer .du-send-stop').count(), 0, 'Non-empty composer must leave stop state');
  assert.equal(await page.locator('.du-composer .du-send').count(), 1, 'Non-empty composer must show .du-send');
  await textarea.fill('');
  await waitFrames(2);
  assert.equal(await page.locator('.du-composer .du-send-stop').count(), 1, 'Cleared composer must return to .du-send-stop');

  report.group3ChatRichTextAndRunBar = {
    richTextAudit,
    toolAudit,
    runbarRowHeight,
    runbarPopBox,
  };
});

test('Group 4: SettingsView 0 nested cards, TraceView .du-dt + 440px .du-rd + durio:focus-tool-call + 900px narrow layout, Right 4 tabs, 23 commands cross-route focus & Esc restore, and A11y/hidden isolation', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await ensureWorkbench();

  // 1. Right panel 4 tabs
  await selectRightTab('改动');
  const changesHasElements = await page.evaluate(() => ({
    hasChangeOrCard: Boolean(document.querySelector('aside[aria-label="右侧面板"] .du-change, aside[aria-label="右侧面板"] .du-rpanel-batch')),
    hasCp: Boolean(document.querySelector('aside[aria-label="右侧面板"] .du-cp, aside[aria-label="右侧面板"] .du-cp-timeline')),
  }));
  assert.equal(changesHasElements.hasChangeOrCard, true, 'Changes tab must render .du-change / review batch');
  assert.equal(changesHasElements.hasCp, true, 'Changes tab must render .du-cp checkpoint timeline');
  await takeShot('custard-1280x820-right-changes');

  await selectRightTab('验证');
  const hasVr = (await page.locator('aside[aria-label="右侧面板"] .du-vr').count()) > 0;
  assert.equal(hasVr, true, 'Verification tab must render .du-vr');

  await selectRightTab('过程');
  const hasSteps = (await page.locator('aside[aria-label="右侧面板"] .du-steps').count()) > 0;
  assert.equal(hasSteps, true, 'Process tab must render .du-steps');

  await selectRightTab('用量');
  const usageMetrics = await page.evaluate(() => ({
    hasStats: Boolean(document.querySelector('aside[aria-label="右侧面板"] .du-stats')),
    hasCtx: Boolean(
      document.querySelector('aside[aria-label="右侧面板"] .du-ctx, aside[aria-label="右侧面板"] [data-testid="right-panel-context-breakdown"]'),
    ),
  }));
  assert.equal(usageMetrics.hasStats, true, 'Usage tab must render .du-stats');
  assert.equal(usageMetrics.hasCtx, true, 'Usage tab must render .du-ctx');
  await takeShot('custard-1280x820-right-usage');

  // 2. SettingsView all 7 sections: zero nested .du-sset-card .du-sset-card
  await openSidebarFooterRoute('设置', '.du-settings-shell');
  const navButtons = page.locator('.du-snav button[data-settings-nav]');
  const settingsNavCount = await navButtons.count();
  assert.equal(settingsNavCount, 7, 'SettingsView must expose all 7 sections');
  let nestedCardCount = 0;
  for (let i = 0; i < settingsNavCount; i += 1) {
    await navButtons.nth(i).click();
    await waitFrames(2);
    nestedCardCount += await page.locator('.du-sset-card .du-sset-card').count();
  }
  assert.equal(nestedCardCount, 0, 'SettingsView must have 0 nested .du-sset-card inside .du-sset-card');

  // 3. TraceView: .du-dt + 440px .du-rd 3 tabs + durio:focus-tool-call + narrow 900x640 visibility
  await openSidebarFooterRoute('追踪', '.du-trace-root');
  const traceDesktop = await page.evaluate(() => {
    const dt = document.querySelector('.du-dt');
    const rd = document.querySelector('.du-rd');
    const rdTabs = [...document.querySelectorAll('.du-rd-tabs [role="tab"]')].map((t) => t.textContent?.trim());
    return {
      hasDt: Boolean(dt),
      rdWidth: rd ? Math.round(rd.getBoundingClientRect().width) : null,
      rdTabs,
    };
  });
  assert.equal(traceDesktop.hasDt, true, 'TraceView must render .du-dt');
  assert.equal(traceDesktop.rdWidth, 440, `TraceView .du-rd width must be 440px at 1280x820 (got ${traceDesktop.rdWidth})`);
  assert.equal(traceDesktop.rdTabs.length, 3, `TraceView .du-rd must have 3 segmented tabs (got ${JSON.stringify(traceDesktop.rdTabs)})`);

  // Dispatch durio:focus-tool-call while in TraceView -> auto-switches to 上下文与工具 and focuses target
  await page.evaluate(() => {
    window.dispatchEvent(
      new CustomEvent('durio:focus-tool-call', {
        detail: { runId: 'run-s1-6', toolCallId: 'tc-run-s1-6-1' },
      }),
    );
  });
  await waitFrames(5);
  const focusedToolTab = await page.evaluate(() => {
    const activeTab = document.querySelector('.du-rd-tabs [role="tab"][aria-selected="true"]');
    const target = document.querySelector('[data-tool-call-id="tc-run-s1-6-1"]');
    return {
      activeTabText: activeTab?.textContent?.trim(),
      hasTarget: Boolean(target),
      targetFocused: target?.getAttribute('data-focused'),
    };
  });
  assert.match(
    focusedToolTab.activeTabText ?? '',
    /^上下文与工具/,
    `durio:focus-tool-call must switch to 上下文与工具: ${JSON.stringify(focusedToolTab)}`,
  );
  assert.equal(focusedToolTab.hasTarget, true, 'Target tool call must be rendered in TraceDetailPane');

  // Narrow viewport 900x640: both .du-dt and .du-rd visible without collapsing
  await page.setViewportSize({ width: 900, height: 640 });
  await waitFrames(4);
  const traceNarrow = await page.evaluate(() => {
    const dt = document.querySelector('.du-dt');
    const rd = document.querySelector('.du-rd');
    return {
      dtHeight: dt ? Math.round(dt.getBoundingClientRect().height) : 0,
      rdHeight: rd ? Math.round(rd.getBoundingClientRect().height) : 0,
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    };
  });
  assert.ok(traceNarrow.dtHeight >= 80, `Narrow TraceView .du-dt must remain visible (got ${traceNarrow.dtHeight})`);
  assert.ok(traceNarrow.rdHeight >= 80, `Narrow TraceView .du-rd must remain visible (got ${traceNarrow.rdHeight})`);
  assert.ok(traceNarrow.overflow <= 0, `Narrow TraceView overflow: ${JSON.stringify(traceNarrow)}`);
  await takeShot('custard-900x640-trace-narrow');

  // Restore 1280x820 and visit ProjectPage & HistorySearchPanel for screenshots
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(2);
  await openSidebarFooterRoute('历史搜索', 'section.du-page[aria-label="历史搜索"]');
  await takeShot('custard-1280x820-history');

  // 4. All 23 WORKBENCH_COMMAND_IDS present in QuickOpen > + cross-route focus & Esc restore
  await page.keyboard.press('Meta+Shift+P');
  await page.locator('.du-qo').waitFor({ state: 'visible' });
  const commandItemsCount = await page.locator('.du-qo [role="option"]').count();
  assert.equal(
    commandItemsCount,
    WORKBENCH_COMMAND_IDS.length,
    `QuickOpen > must expose all ${WORKBENCH_COMMAND_IDS.length} WORKBENCH_COMMAND_IDS (got ${commandItemsCount})`,
  );
  // Test Esc restores focus to trigger element
  await page.keyboard.press('Escape');
  await waitFrames(2);
  await ensureWorkbench();

  // Trigger a cross-route command from Settings -> project page, then from Project -> workbench file tree
  await openSidebarFooterRoute('设置', '.du-settings-shell');
  const triggerBtn = page.locator('button[data-settings-nav="appearance"]');
  await triggerBtn.focus();
  await page.keyboard.press('Meta+Shift+P');
  await page.locator('.du-qo').waitFor({ state: 'visible' });
  await page.keyboard.press('Escape');
  await waitFrames(2);
  const escRestoredToAppearance = await page.evaluate(
    () => document.activeElement?.getAttribute('data-settings-nav') === 'appearance',
  );
  assert.equal(escRestoredToAppearance, true, 'Esc from QuickOpen must restore focus to trigger element');

  // Cross-route: Settings -> Project page via QuickOpen command
  await page.keyboard.press('Meta+Shift+P');
  await page.locator('.du-qo input').fill('>项目页');
  await waitFrames(2);
  await page.keyboard.press('Enter');
  await page.locator('section.du-page[aria-label="项目页"]').waitFor({ state: 'visible' });
  await waitFrames(3);
  await takeShot('custard-1280x820-project');

  // Cross-route: Project page -> focus file tree in workbench via QuickOpen command
  await page.keyboard.press('Meta+Shift+P');
  await page.locator('.du-qo input').fill('>聚焦文件树');
  await waitFrames(2);
  await page.keyboard.press('Enter');
  await page.locator('section[aria-label="编辑器分栏"]').waitFor({ state: 'visible' });
  await waitFrames(3);
  // Close editor split so hidden panel isolation checks it
  await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
  await waitFrames(2);

  // 5. A11y: zero unlabeled icon buttons & hidden panel display:none + 80 Tab focus isolation
  const a11yAudit = await page.evaluate(() => {
    const unlabeled = [];
    for (const btn of document.querySelectorAll('button')) {
      const r = btn.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      const name = (btn.getAttribute('aria-label') || btn.textContent || '').trim();
      if (!name) {
        unlabeled.push(btn.outerHTML.slice(0, 120));
      }
    }
    const hiddenPanels = [...document.querySelectorAll('main [hidden]')].map((el) => ({
      tag: el.tagName,
      ariaLabel: el.getAttribute('aria-label'),
      display: getComputedStyle(el).display,
    }));
    return { unlabeled, hiddenPanels };
  });
  assert.deepEqual(a11yAudit.unlabeled, [], `Found unlabeled visible buttons: ${JSON.stringify(a11yAudit.unlabeled)}`);
  for (const hp of a11yAudit.hiddenPanels) {
    assert.equal(hp.display, 'none', `Hidden panel must have display: none (${JSON.stringify(hp)})`);
  }

  let leakedHiddenFocus = 0;
  for (let i = 0; i < 80; i += 1) {
    await page.keyboard.press('Tab');
    const inHidden = await page.evaluate(() => {
      const a = document.activeElement;
      if (!a) return false;
      const r = a.getBoundingClientRect();
      return r.width === 0 && r.height === 0 && a !== document.body;
    });
    if (inHidden) leakedHiddenFocus += 1;
  }
  assert.equal(leakedHiddenFocus, 0, '80 Tab presses must not leak focus into any hidden panel');

  report.group4ViewsTabsCommandsA11y = {
    changesHasElements,
    hasVr,
    hasSteps,
    usageMetrics,
    settingsNavCount,
    nestedCardCount,
    traceDesktop,
    focusedToolTab,
    traceNarrow,
    commandItemsCount,
    escRestoredToAppearance,
    a11yAudit,
    leakedHiddenFocus,
  };
});

test('Zero WebKit pageerrors, zero console errors, and zero unhandled Tauri IPC calls', async () => {
  const unhandled = await page.evaluate(() => window.__UNHANDLED_COMMANDS__ || []);
  assert.deepEqual(pageErrors, [], `WebKit pageerrors: ${JSON.stringify(pageErrors)}`);
  assert.deepEqual(consoleErrors, [], `WebKit console errors: ${JSON.stringify(consoleErrors)}`);
  assert.deepEqual(unhandled, [], `Unhandled Tauri IPC commands: ${JSON.stringify(unhandled)}`);
});
