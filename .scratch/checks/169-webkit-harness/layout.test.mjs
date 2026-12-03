// Ticket #169 Track A — Playwright WebKit Multi-Viewport, Dual-Theme & A11y Regression Suite.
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
const ARTIFACTS_DIR = process.env.LAYOUT_ARTIFACTS || '/Users/nineofour/Durio-artifacts/ui-shell-161/webkit';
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
  engine: 'webkit',
  webkitExecutable: WEBKIT_EXECUTABLE,
  viewports: {},
  breakpointRoundTrip: {},
  themes: {},
  dockNonOverlap: {},
  independentScroll: {},
  hiddenPanelIsolation: {},
  terminalGrids: {},
  commands23: {},
  accessibility: {},
  s5KeepAliveAndEditHistory: {},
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
  report.screenshots.push(filePath);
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

async function setThemeViaSettings(themeLabel) {
  // Navigate to Settings -> Appearance via TitleBar settings button
  const settingsBtn = page.locator('header.du-shell-titlebar button[aria-label="设置"]');
  const alreadySettings = await page.locator('.du-settings-shell').isVisible().catch(() => false);
  if (!alreadySettings) {
    await settingsBtn.click();
    await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
  }
  const appearanceNav = page.locator('button[data-settings-nav="appearance"]');
  await appearanceNav.click();
  const themeBtn = page.locator('fieldset[aria-label="外观主题"] button', { hasText: themeLabel });
  await themeBtn.click();
  await waitFrames(3);
  // Return to workbench via TitleBar back button
  await page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]').click();
  await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
  await waitFrames(3);
}

async function measureViewportGeometry(label) {
  return page.evaluate((lbl) => {
    const doc = document.documentElement;
    const hOverflow = doc.scrollWidth - doc.clientWidth;
    const bodyOverflow = document.body.scrollWidth - doc.clientWidth;

    const getLineCount = (el) => {
      const range = document.createRange();
      range.selectNodeContents(el);
      const rects = [...range.getClientRects()].filter((r) => r.width > 0.5 && r.height > 0.5);
      if (rects.length === 0) return 0;
      const tops = [];
      for (const r of rects) {
        if (!tops.some((t) => Math.abs(t - r.top) < 4)) tops.push(r.top);
      }
      return tops.length;
    };

    const wrappedButtons = [];
    const weirdCjkButtons = [];
    const keySelectors = [
      'header.du-shell-titlebar button',
      '.du-composer-bar button',
      '.du-rpanel-h button',
      '.du-tree-head button',
      '.du-tree-foot button',
      '.du-term-header button',
      '.du-snav button',
    ];
    for (const sel of keySelectors) {
      for (const btn of document.querySelectorAll(sel)) {
        const rect = btn.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) continue;
        const text = (btn.innerText || '').trim();
        if (!text) continue;
        const style = getComputedStyle(btn);
        const fontSize = parseFloat(style.fontSize) || 14;
        const lines = getLineCount(btn);
        if (lines > 1 || rect.height > 44) {
          wrappedButtons.push({
            selector: sel,
            text,
            ariaLabel: btn.getAttribute('aria-label'),
            lines,
            width: Math.round(rect.width),
            height: Math.round(rect.height),
          });
        }
        // Check multi-char CJK labels do not collapse into narrow 1-char vertical columns
        const cjkChars = (text.match(/[\u4e00-\u9fff]/g) || []).length;
        if (cjkChars >= 2 && rect.width < fontSize * 1.6) {
          weirdCjkButtons.push({
            selector: sel,
            text,
            width: Math.round(rect.width),
            fontSize,
          });
        }
      }
    }

    // Check key CJK labels in tabs, headings, and chips for vertical 1-char-per-line collapse
    const weirdCjkLabels = [];
    for (const el of document.querySelectorAll('[role="tab"], .du-tree-title, .du-chip, .du-btn')) {
      const rect = el.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) continue;
      const text = (el.innerText || '').trim();
      const cjkChars = (text.match(/[\u4e00-\u9fff]/g) || []).length;
      if (cjkChars < 2) continue;
      const lines = getLineCount(el);
      const fontSize = parseFloat(getComputedStyle(el).fontSize) || 13;
      if (lines > 1 || rect.width < fontSize * 1.6) {
        weirdCjkLabels.push({ text, lines, width: Math.round(rect.width), height: Math.round(rect.height) });
      }
    }

    const sbFoot = document.querySelector('.du-tree-foot');
    const sbFootOverflow = sbFoot ? Math.round(sbFoot.scrollWidth - sbFoot.clientWidth) : 0;
    const sbAside = document.querySelector('aside[aria-label="项目与会话导航"]');
    const sbVer = document.querySelector('.du-tree-ver');
    let sbVerClippedPx = 0;
    if (sbAside && !sbAside.hasAttribute('hidden') && sbVer) {
      const ar = sbAside.getBoundingClientRect();
      const vr = sbVer.getBoundingClientRect();
      sbVerClippedPx = Math.max(0, Math.round(vr.right - ar.right));
    }

    // Check interactive controls inside FloatingRunBar and Composer stay within their card border & center column
    const cardChildOverflows = [];
    const center = document.querySelector('.du-shell-center');
    const centerRight = center ? center.getBoundingClientRect().right : window.innerWidth;
    for (const [cardName, cardSel] of [
      ['runbar', '.du-runbar-row'],
      ['composer', '.du-composer'],
    ]) {
      const card = document.querySelector(cardSel);
      if (!card) continue;
      const cr = card.getBoundingClientRect();
      if (cr.width === 0 || cr.height === 0) continue;
      for (const ctrl of card.querySelectorAll('button, select')) {
        const br = ctrl.getBoundingClientRect();
        if (br.width === 0 || br.height === 0) continue;
        const overflowCardPx = Math.round(br.right - cr.right);
        const overflowCenterPx = Math.round(br.right - centerRight);
        if (overflowCardPx > 2 || overflowCenterPx > 2) {
          cardChildOverflows.push({
            card: cardName,
            text: (ctrl.innerText || ctrl.getAttribute('aria-label') || '').trim().slice(0, 48),
            overflowCardPx,
            overflowCenterPx,
            cardWidth: Math.round(cr.width),
            ctrlWidth: Math.round(br.width),
          });
        }
      }
    }

    return {
      label: lbl,
      viewport: { width: window.innerWidth, height: window.innerHeight },
      docScrollWidth: doc.scrollWidth,
      docClientWidth: doc.clientWidth,
      hOverflow,
      bodyOverflow,
      sbFootOverflow,
      sbVerClippedPx,
      cardChildOverflows,
      wrappedButtons,
      weirdCjkButtons,
      weirdCjkLabels,
    };
  }, label);
}

before(async () => {
  await fs.mkdir(ARTIFACTS_DIR, { recursive: true });
  await fs.mkdir(SCREENSHOTS_DIR, { recursive: true });
  buildOutDir = await fs.mkdtemp(path.join(os.tmpdir(), 'durio-169-webkit-build-'));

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

  // Collect emitted CSS files from Vite output so index.html loads all styles in exact order.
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
    <title>durio — Ticket 169 WebKit Acceptance</title>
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
  // Wait for sidebar session list to populate; if WelcomeEmptyView is active, capture it then select the first session
  const firstSessionRow = page.locator('.du-tree-sessions-scroll .du-tree-session-row').first();
  await firstSessionRow.waitFor({ state: 'visible' });
  await page.evaluate(() => document.fonts.ready);
  await waitFrames(3);
  if (await page.locator('.du-welcome').isVisible().catch(() => false)) {
    await takeShot('custard-1280x820-welcome');
    await firstSessionRow.click();
  }
  await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
  await page.locator('article[data-run-id="run-s1-6"]').waitFor({ state: 'visible' });
  // Wait for ApprovalCard and RecoveryPanel on last turn to render
  await page.getByRole('button', { name: '我已确认相关进程不在运行，解除占用…' }).waitFor({ state: 'visible' });
  await waitFrames(4);
});

after(async () => {
  try {
    const unhandled = page ? await page.evaluate(() => window.__UNHANDLED_COMMANDS__ || []).catch(() => []) : [];
    report.pageErrors = pageErrors;
    report.consoleErrors = consoleErrors;
    report.consoleWarnings = consoleWarnings;
    report.unhandledTauriCommands = unhandled;

    const reportPath = path.join(ARTIFACTS_DIR, 'measurements.json');
    await fs.writeFile(reportPath, JSON.stringify(report, null, 2));

    const logPath = path.join(ARTIFACTS_DIR, 'console-and-errors.log');
    await fs.writeFile(
      logPath,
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

    // Generate SHA-256 manifest for all artifacts under ARTIFACTS_DIR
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

async function openTerminalScreen() {
  const drawer = page.locator('section[aria-label="终端抽屉"]');
  if (!(await drawer.isVisible().catch(() => false))) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await drawer.waitFor({ state: 'visible' });
  }
  const screen = page.locator('.xterm-screen').first();
  if (!(await screen.isVisible().catch(() => false))) {
    const viewBtn = page.locator('aside[aria-label="终端会话列表"] button', { hasText: /查看|显示|打开/ }).first();
    await viewBtn.waitFor({ state: 'visible' });
    await viewBtn.click();
  }
  await screen.waitFor({ state: 'visible' });
  await waitFrames(4);
}

test('1 & 2. Dual themes (Custard light & Husk dark) update tokens, Monaco, xterm, host theme IPC, and screenshots', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  try {
    // Open Editor + Terminal first so Monaco and xterm are mounted for theme sync verification
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    await page.locator('.monaco-editor').first().waitFor({ state: 'visible' });
    await openTerminalScreen();

    const readThemeState = () =>
      page.evaluate(() => {
        const root = document.documentElement;
        const rootStyle = getComputedStyle(root);
        const monacoBg = document.querySelector('.monaco-editor-background, .monaco-editor');
        const xtermVp = document.querySelector('.xterm-viewport');
        const xtermRows = document.querySelector('.xterm-rows');
        const xtermScreen = document.querySelector('.xterm-screen');
        const termOuter = document.querySelector('.du-term-viewport');
        const xtermCanvas = document.querySelector('.xterm-screen canvas');
        let xtermCanvasPixel = null;
        if (xtermCanvas instanceof HTMLCanvasElement && xtermCanvas.width > 0 && xtermCanvas.height > 0) {
          try {
            const ctx = xtermCanvas.getContext('2d');
            if (ctx) {
              const d = ctx.getImageData(0, 0, 1, 1).data;
              xtermCanvasPixel = `rgba(${d[0]}, ${d[1]}, ${d[2]}, ${d[3]})`;
            }
          } catch {
            // webgl or tainted canvas
          }
        }
        const hostSetThemes = (window.__HOST_CALLS__ || [])
          .filter((c) => c.cmd === 'plugin:window|set_theme')
          .map((c) => c.args?.value ?? c.args?.theme ?? c.args);
        return {
          dataTheme: root.getAttribute('data-theme'),
          bgBase: rootStyle.getPropertyValue('--bg-base').trim(),
          bgSidebar: rootStyle.getPropertyValue('--bg-sidebar').trim(),
          fgPrimary: rootStyle.getPropertyValue('--fg-primary').trim(),
          bodyBg: getComputedStyle(document.body).backgroundColor,
          monacoBg: monacoBg ? getComputedStyle(monacoBg).backgroundColor : null,
          xtermBg: xtermVp ? getComputedStyle(xtermVp).backgroundColor : null,
          xtermInlineBg: xtermVp?.style?.backgroundColor || null,
          xtermRowsColor: xtermRows ? getComputedStyle(xtermRows).color : null,
          xtermRowsBg: xtermRows ? getComputedStyle(xtermRows).backgroundColor : null,
          xtermScreenBg: xtermScreen ? getComputedStyle(xtermScreen).backgroundColor : null,
          termOuterBg: termOuter ? getComputedStyle(termOuter).backgroundColor : null,
          xtermCanvasPixel,
          xtermRowText: (xtermRows?.textContent || '').trim().slice(0, 80),
          hostSetThemes,
        };
      });

    // Switch explicitly to Custard (light)
    await setThemeViaSettings('淡黄 · Custard');
    const custard = await readThemeState();
    await takeShot('custard-1280x820-editor-terminal');

    // Switch explicitly to Husk (dark)
    await setThemeViaSettings('夜 · Husk');
    const husk = await readThemeState();
    await takeShot('husk-1280x820-editor-terminal');

    report.themes = { custard, husk };

    assert.equal(custard.dataTheme, 'light', 'Custard must set data-theme="light"');
    assert.equal(custard.bgBase.toUpperCase(), '#FBF8EC', 'Custard --bg-base token mismatch');
    assert.equal(custard.bgSidebar.toUpperCase(), '#F3EDD8', 'Custard --bg-sidebar token mismatch');
    assert.equal(custard.fgPrimary.toUpperCase(), '#29251A', 'Custard --fg-primary token mismatch');

    assert.equal(husk.dataTheme, 'dark', 'Husk must set data-theme="dark"');
    assert.equal(husk.bgBase.toUpperCase(), '#16140D', 'Husk --bg-base token mismatch');
    assert.equal(husk.bgSidebar.toUpperCase(), '#1C1912', 'Husk --bg-sidebar token mismatch');
    assert.equal(husk.fgPrimary.toUpperCase(), '#F0E9D2', 'Husk --fg-primary token mismatch');

    assert.notEqual(custard.bodyBg, husk.bodyBg, 'Body background color must change between Custard and Husk');
    assert.ok(custard.monacoBg && husk.monacoBg, 'Monaco must be mounted in both themes');
    assert.notEqual(custard.monacoBg, husk.monacoBg, 'Monaco editor background must update between Custard and Husk');
    const xtermChanged =
      custard.xtermBg !== husk.xtermBg ||
      custard.xtermRowsColor !== husk.xtermRowsColor ||
      custard.xtermCanvasPixel !== husk.xtermCanvasPixel ||
      custard.xtermInlineBg !== husk.xtermInlineBg;
    assert.equal(
      xtermChanged,
      true,
      `xterm theme must update between Custard and Husk: custard=${JSON.stringify(custard)} husk=${JSON.stringify(husk)}`,
    );
  } finally {
    // Always restore clean default workbench state (close terminal & editor, back to Custard)
    if (await page.locator('section[aria-label="终端抽屉"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    }
    if (await page.locator('section[aria-label="编辑器分栏"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    }
    await waitFrames(3);
    if ((await page.evaluate(() => document.documentElement.getAttribute('data-theme'))) === 'dark') {
      await takeShot('husk-1280x820-workbench');
      await setThemeViaSettings('淡黄 · Custard');
    }
    await takeShot('custard-1280x820-workbench');
  }
});

test('1 & 3(a). 4 viewports (900x640, 1100x760, 1280x820) + 1279<->1280 breakpoint round-trip: zero h-scroll, single-line buttons, no CJK wrap defects', async () => {
  const viewports = [
    { name: '900x640', width: 900, height: 640 },
    { name: '1100x760', width: 1100, height: 760 },
    { name: '1280x820', width: 1280, height: 820 },
  ];

  const layoutDefects = [];
  for (const vp of viewports) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await waitFrames(3);
    const defaultM = await measureViewportGeometry(`${vp.name}-default`);
    await takeShot(`custard-${vp.name}-default`);

    // Open Right Panel
    await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
    await waitFrames(3);
    const rightM = await measureViewportGeometry(`${vp.name}-rightpanel`);
    if (vp.name === '1280x820' || vp.name === '900x640') {
      await takeShot(`custard-${vp.name}-rightpanel`);
    }

    // Open Editor Split (mutually exclusive with Right Panel)
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    await waitFrames(3);
    const editorM = await measureViewportGeometry(`${vp.name}-editor`);
    if (vp.name === '900x640') {
      await takeShot(`custard-${vp.name}-editor`);
    }

    // Close Editor Split back to default
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    await waitFrames(3);

    report.viewports[vp.name] = { default: defaultM, rightPanel: rightM, editor: editorM };

    for (const m of [defaultM, rightM, editorM]) {
      assert.ok(
        m.hOverflow <= 0 && m.bodyOverflow <= 0,
        `${m.label}: horizontal overflow detected (doc=${m.hOverflow}, body=${m.bodyOverflow})`,
      );
      assert.deepEqual(
        m.wrappedButtons,
        [],
        `${m.label}: key buttons wrapped unexpectedly: ${JSON.stringify(m.wrappedButtons)}`,
      );
      assert.deepEqual(
        m.weirdCjkButtons,
        [],
        `${m.label}: CJK button text collapsed: ${JSON.stringify(m.weirdCjkButtons)}`,
      );
      assert.deepEqual(
        m.weirdCjkLabels,
        [],
        `${m.label}: CJK label wrapped/collapsed: ${JSON.stringify(m.weirdCjkLabels)}`,
      );
      if (m.sbFootOverflow > 0 || m.sbVerClippedPx > 0) {
        layoutDefects.push(
          `${m.label}: sidebar footer .du-tree-foot overflows by ${m.sbFootOverflow}px (version label clipped ${m.sbVerClippedPx}px)`,
        );
      }
      if (m.cardChildOverflows.length > 0) {
        layoutDefects.push(
          `${m.label}: floating dock controls overflow card/center bounds: ${JSON.stringify(m.cardChildOverflows)}`,
        );
      }
    }
  }

  // Also capture Husk dark mode at 900x640 and 1100x760 and check zero overflow
  await setThemeViaSettings('夜 · Husk');
  for (const vp of [
    { name: '900x640', width: 900, height: 640 },
    { name: '1100x760', width: 1100, height: 760 },
  ]) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await waitFrames(3);
    await takeShot(`husk-${vp.name}-default`);
    const hm = await measureViewportGeometry(`husk-${vp.name}`);
    assert.ok(hm.hOverflow <= 0 && hm.bodyOverflow <= 0, `Husk ${vp.name} horizontal overflow`);
  }
  await setThemeViaSettings('淡黄 · Custard');

  // Breakpoint round-trip: 1279x820 <-> 1280x820
  await page.setViewportSize({ width: 1279, height: 820 });
  await waitFrames(3);
  const readShellBoxes = () =>
    page.evaluate(() => {
      const sb = document.querySelector('aside[aria-label="项目与会话导航"]');
      const ed = document.querySelector('section[aria-label="编辑器分栏"]');
      return {
        viewportWidth: window.innerWidth,
        sidebarHidden: sb?.hasAttribute('hidden') ?? true,
        sidebarWidth: Math.round(sb?.getBoundingClientRect().width ?? 0),
        editorHidden: ed?.hasAttribute('hidden') ?? true,
        editorWidth: Math.round(ed?.getBoundingClientRect().width ?? 0),
        hOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      };
    });

  const beforeOpen1279 = await readShellBoxes();
  // Open editor at 1279px -> sidebar MUST auto-collapse while preserving user's open-sidebar intent
  await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
  await waitFrames(3);
  const editorAt1279 = await readShellBoxes();
  await takeShot('custard-1279x820-editor-autocollapse');

  // Widen to 1280px -> sidebar MUST automatically restore while editor remains open
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);
  const widenedTo1280 = await readShellBoxes();
  await takeShot('custard-1280x820-editor-restored-sidebar');

  // Narrow back to 1279px -> sidebar MUST auto-collapse again
  await page.setViewportSize({ width: 1279, height: 820 });
  await waitFrames(3);
  const narrowedBack1279 = await readShellBoxes();

  // Close editor at 1279px -> sidebar MUST restore
  await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
  await waitFrames(3);
  const closedEditor1279 = await readShellBoxes();

  report.breakpointRoundTrip = {
    beforeOpen1279,
    editorAt1279,
    widenedTo1280,
    narrowedBack1279,
    closedEditor1279,
  };

  assert.equal(beforeOpen1279.sidebarHidden, false, 'Sidebar should be open initially at 1279px');
  assert.equal(editorAt1279.editorHidden, false, 'Editor should open at 1279px');
  assert.equal(editorAt1279.sidebarHidden, true, 'Opening Editor at 1279px must auto-collapse sidebar');
  assert.equal(editorAt1279.sidebarWidth, 0, 'Auto-collapsed sidebar at 1279px must occupy 0px width');
  assert.equal(editorAt1279.hOverflow, 0, '1279px with editor must have 0 horizontal overflow');

  assert.equal(widenedTo1280.editorHidden, false, 'Editor should remain open when widening 1279->1280');
  assert.equal(widenedTo1280.sidebarHidden, false, 'Widening 1279->1280 must restore user open-sidebar intent');
  assert.ok(widenedTo1280.sidebarWidth >= 260, `Restored sidebar width should be ~280px, got ${widenedTo1280.sidebarWidth}`);
  assert.equal(widenedTo1280.hOverflow, 0, '1280px with sidebar + editor must have 0 horizontal overflow');

  assert.equal(narrowedBack1279.sidebarHidden, true, 'Narrowing back 1280->1279 must auto-collapse sidebar again');
  assert.equal(closedEditor1279.sidebarHidden, false, 'Closing editor at 1279px must restore sidebar');

  assert.deepEqual(
    layoutDefects,
    [],
    `Container/control clipping defects across viewports:\n  - ${layoutDefects.join('\n  - ')}`,
  );
});

test('3(b). Floating Composer + RunBar NEVER overlap last message, ApprovalCard buttons, or RecoveryPanel actions', async () => {
  for (const vp of [
    { name: '900x640', width: 900, height: 640 },
    { name: '1100x760', width: 1100, height: 760 },
    { name: '1280x820', width: 1280, height: 820 },
  ]) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await waitFrames(4);

    // Scroll chat stream all the way to the bottom
    await page.evaluate(() => {
      const scroller = document.querySelector('.du-chat-scroll');
      if (scroller) scroller.scrollTop = scroller.scrollHeight;
    });
    await waitFrames(3);

    const check = await page.evaluate(() => {
      const scroller = document.querySelector('.du-chat-scroll');
      const dock = document.querySelector('.du-dock');
      const runbar = document.querySelector('.du-runbar');
      const composer = document.querySelector('.du-composer');
      const lastArticle = document.querySelector('article[data-run-id="run-s1-6"]');
      const lastMsg = lastArticle?.querySelector('.du-msg-ai');
      const recoveryBtn = [...document.querySelectorAll('button')].find((b) =>
        (b.textContent || '').includes('我已确认相关进程不在运行'),
      );
      const approvalButtons = [...(lastArticle?.querySelectorAll('button') || [])].filter((b) =>
        /批准|拒绝/.test(b.textContent || ''),
      );

      const dockRect = dock?.getBoundingClientRect();
      const runbarRect = runbar?.getBoundingClientRect();
      const composerRect = composer?.getBoundingClientRect();
      // Actual floating UI top is the top of runbar (or composer if no runbar)
      const floatingTop = Math.min(
        runbarRect ? runbarRect.top : Infinity,
        composerRect ? composerRect.top : Infinity,
      );

      const inspectEl = (name, el) => {
        if (!el) return { name, found: false };
        const r = el.getBoundingClientRect();
        const scrollerRect = scroller.getBoundingClientRect();
        const visibleInScroller = r.top >= scrollerRect.top - 1 && r.bottom <= scrollerRect.bottom + 1;
        const cx = r.left + r.width / 2;
        const cy = r.top + r.height / 2;
        const hit = visibleInScroller ? document.elementFromPoint(cx, cy) : null;
        const hitOwned = Boolean(hit && (el === hit || el.contains(hit) || hit.contains(el)));
        const hitInsideDock = Boolean(hit && dock?.contains(hit));
        return {
          name,
          found: true,
          top: Math.round(r.top),
          bottom: Math.round(r.bottom),
          visibleInScroller,
          floatingTop: Math.round(floatingTop),
          dockTop: dockRect ? Math.round(dockRect.top) : null,
          clearancePx: Math.round(floatingTop - r.bottom),
          overlapsFloating: r.bottom > floatingTop + 1,
          hitOwned,
          hitInsideDock,
          hitTag: hit?.tagName || null,
          hitClass: hit?.className || null,
        };
      };

      return {
        scrollTop: Math.round(scroller?.scrollTop ?? 0),
        scrollHeight: Math.round(scroller?.scrollHeight ?? 0),
        clientHeight: Math.round(scroller?.clientHeight ?? 0),
        floatingTop: Math.round(floatingTop),
        dockTop: dockRect ? Math.round(dockRect.top) : null,
        runbarVisible: Boolean(runbarRect && runbarRect.height > 0),
        composerHeight: composerRect ? Math.round(composerRect.height) : 0,
        lastMessage: inspectEl('lastMessage', lastMsg),
        recoveryAction: inspectEl('recoveryAction', recoveryBtn),
        approvalButtons: approvalButtons.map((b) => inspectEl(b.textContent.trim(), b)),
      };
    });

    report.dockNonOverlap[vp.name] = check;

    assert.equal(check.runbarVisible, true, `${vp.name}: FloatingRunBar must be visible for running/blocking turn`);
    assert.equal(check.lastMessage.found, true, `${vp.name}: last message must exist`);
    assert.equal(
      check.lastMessage.overlapsFloating,
      false,
      `${vp.name}: last message overlapped by floating RunBar/Composer: ${JSON.stringify(check.lastMessage)}`,
    );
    assert.ok(check.approvalButtons.length >= 2, `${vp.name}: expected inline ApprovalCard action buttons`);
    for (const ab of check.approvalButtons) {
      assert.equal(
        ab.overlapsFloating,
        false,
        `${vp.name}: ApprovalCard button "${ab.name}" overlapped by RunBar/Composer: ${JSON.stringify(ab)}`,
      );
      if (ab.visibleInScroller) {
        assert.equal(
          ab.hitInsideDock,
          false,
          `${vp.name}: ApprovalCard button "${ab.name}" hit-test intercepted by dock: ${JSON.stringify(ab)}`,
        );
        assert.equal(
          ab.hitOwned,
          true,
          `${vp.name}: ApprovalCard button "${ab.name}" not directly clickable: ${JSON.stringify(ab)}`,
        );
      }
    }
    assert.equal(check.recoveryAction.found, true, `${vp.name}: RecoveryPanel action button must exist`);
    assert.equal(
      check.recoveryAction.overlapsFloating,
      false,
      `${vp.name}: RecoveryPanel button overlapped by RunBar/Composer: ${JSON.stringify(check.recoveryAction)}`,
    );
    assert.equal(
      check.recoveryAction.hitInsideDock,
      false,
      `${vp.name}: RecoveryPanel button hit-test intercepted by dock: ${JSON.stringify(check.recoveryAction)}`,
    );
    assert.equal(
      check.recoveryAction.hitOwned,
      true,
      `${vp.name}: RecoveryPanel button not directly clickable: ${JSON.stringify(check.recoveryAction)}`,
    );
  }
});

test('3(c). Independent scrolling across left session subtree, chat stream, right panel 4 tabs, and terminal drawer', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  // Open Right Panel and Terminal Drawer so all 4 scroll regions are mounted & visible
  await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
  await openTerminalScreen();

  // Reset all scroll positions to 0
  await page.evaluate(() => {
    for (const sel of ['.du-tree-sessions-scroll', '.du-chat-scroll', '.du-rpanel-b', '.du-term-viewport']) {
      const el = document.querySelector(sel);
      if (el) el.scrollTop = 0;
    }
  });
  await waitFrames(2);

  async function wheelOver(selector, deltaY = 180) {
    const box = await page.locator(selector).first().boundingBox();
    assert.ok(box && box.width > 0 && box.height > 0, `Container ${selector} must have non-zero bounding box`);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, deltaY);
    await waitFrames(4);
  }

  const readScrolls = () =>
    page.evaluate(() => {
      const read = (sel) => {
        const el = document.querySelector(sel);
        return el
          ? {
              scrollTop: Math.round(el.scrollTop),
              scrollHeight: Math.round(el.scrollHeight),
              clientHeight: Math.round(el.clientHeight),
              overflowY: getComputedStyle(el).overflowY,
            }
          : null;
      };
      return {
        windowY: Math.round(window.scrollY),
        sessions: read('.du-tree-sessions-scroll'),
        chat: read('.du-chat-scroll'),
        rightPanel: read('.du-rpanel-b'),
        terminal: read('.du-term-viewport'),
      };
    });

  const before0 = await readScrolls();

  // 1. Scroll sidebar session subtree
  await wheelOver('.du-tree-sessions-scroll', 160);
  const afterSessions = await readScrolls();
  assert.ok(
    afterSessions.sessions.scrollHeight > afterSessions.sessions.clientHeight,
    'Sidebar session subtree must be scrollable',
  );
  assert.ok(afterSessions.sessions.scrollTop > 0, 'Sidebar session subtree must scroll on wheel');
  assert.equal(afterSessions.chat.scrollTop, 0, 'Scrolling sidebar sessions must not hijack chat scroll');
  assert.equal(afterSessions.rightPanel.scrollTop, 0, 'Scrolling sidebar sessions must not hijack right panel');
  assert.equal(afterSessions.terminal.scrollTop, 0, 'Scrolling sidebar sessions must not hijack terminal');
  assert.equal(afterSessions.windowY, 0, 'Window scrollY must stay 0');

  // 2. Scroll centered chat stream
  const sessionsTopBeforeChat = afterSessions.sessions.scrollTop;
  await wheelOver('.du-chat-scroll', 220);
  const afterChat = await readScrolls();
  assert.ok(afterChat.chat.scrollTop > 0, 'Chat stream must scroll independently');
  assert.equal(afterChat.sessions.scrollTop, sessionsTopBeforeChat, 'Chat wheel must not hijack sidebar sessions');
  assert.equal(afterChat.rightPanel.scrollTop, 0, 'Chat wheel must not hijack right panel');
  assert.equal(afterChat.terminal.scrollTop, 0, 'Chat wheel must not hijack terminal');

  // 3. Scroll each of the 4 Right Panel tabs (改动 / 验证 / 过程 / 用量)
  const rightTabResults = {};
  const chatTopBeforeRight = afterChat.chat.scrollTop;
  for (const tabLabel of ['改动', '验证', '过程', '用量']) {
    await page.locator('[role="tablist"][aria-label="右侧面板"] [role="tab"]', { hasText: tabLabel }).click();
    await waitFrames(3);
    await page.evaluate(() => {
      const rp = document.querySelector('.du-rpanel-b');
      if (rp) rp.scrollTop = 0;
    });
    await waitFrames(2);
    const pre = await readScrolls();
    await wheelOver('.du-rpanel-b', 200);
    const post = await readScrolls();
    rightTabResults[tabLabel] = {
      overflowY: post.rightPanel.overflowY,
      scrollHeight: post.rightPanel.scrollHeight,
      clientHeight: post.rightPanel.clientHeight,
      beforeTop: pre.rightPanel.scrollTop,
      afterTop: post.rightPanel.scrollTop,
      chatUnchanged: post.chat.scrollTop === chatTopBeforeRight,
    };
    assert.ok(
      ['auto', 'scroll'].includes(post.rightPanel.overflowY),
      `Right panel tab "${tabLabel}" container must have overflow-y auto/scroll`,
    );
    if (post.rightPanel.scrollHeight > post.rightPanel.clientHeight) {
      assert.ok(post.rightPanel.scrollTop > 0, `Right panel tab "${tabLabel}" must scroll on wheel`);
    }
    assert.equal(post.chat.scrollTop, chatTopBeforeRight, `Scrolling right panel "${tabLabel}" must not hijack chat`);
    assert.equal(post.sessions.scrollTop, sessionsTopBeforeChat, `Scrolling right panel "${tabLabel}" must not hijack sidebar`);
  }

  // 4. Scroll bottom terminal drawer viewport
  await wheelOver('.du-term-viewport', 180);
  const afterTerm = await readScrolls();
  assert.ok(afterTerm.terminal.scrollHeight > afterTerm.terminal.clientHeight, 'Terminal viewport must be vertically scrollable');
  assert.ok(afterTerm.terminal.scrollTop > 0, 'Terminal viewport must scroll independently');
  assert.equal(afterTerm.chat.scrollTop, chatTopBeforeRight, 'Scrolling terminal must not hijack chat');
  assert.equal(afterTerm.sessions.scrollTop, sessionsTopBeforeChat, 'Scrolling terminal must not hijack sidebar');

  report.independentScroll = { before0, afterSessions, afterChat, rightTabResults, afterTerm };

  // Close Right Panel and Terminal Drawer for next test
  await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
  await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
  await waitFrames(3);
});

test('3(d). Hidden panels occupy 0 width/height and are completely absent from keyboard Tab focus order', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  // Collapse sidebar too so sidebar, editor, right panel, and terminal are ALL hidden
  const sbBtn = page.locator('header.du-shell-titlebar button[aria-label="收起侧栏"]');
  if (await sbBtn.isVisible().catch(() => false)) {
    await sbBtn.click();
    await waitFrames(2);
  }

  const hiddenRects = await page.evaluate(() => {
    const targets = [
      ['sidebar', 'aside[aria-label="项目与会话导航"]'],
      ['editorSplit', 'section[aria-label="编辑器分栏"]'],
      ['rightPanel', 'aside[aria-label="右侧面板"]'],
      ['terminalDrawer', 'section[aria-label="终端抽屉"]'],
    ];
    return targets.map(([name, sel]) => {
      const el = document.querySelector(sel);
      if (!el) return { name, mounted: false, width: 0, height: 0, display: 'unmounted' };
      const r = el.getBoundingClientRect();
      return {
        name,
        mounted: true,
        hiddenAttr: el.hasAttribute('hidden'),
        display: getComputedStyle(el).display,
        width: Math.round(r.width),
        height: Math.round(r.height),
      };
    });
  });

  for (const hr of hiddenRects) {
    assert.equal(hr.width, 0, `Hidden panel ${hr.name} must occupy 0 width`);
    assert.equal(hr.height, 0, `Hidden panel ${hr.name} must occupy 0 height`);
    if (hr.mounted) {
      assert.equal(hr.display, 'none', `Hidden panel ${hr.name} must have display:none`);
    }
  }

  // Focus first button in TitleBar and Tab through 80 steps, verifying activeElement NEVER enters a [hidden] subtree
  await page.locator('header.du-shell-titlebar button').first().focus();
  const leakedFocus = [];
  const visitedCount = 80;
  for (let i = 0; i < visitedCount; i += 1) {
    await page.keyboard.press('Tab');
    const info = await page.evaluate(() => {
      const active = document.activeElement;
      if (!active || active === document.body) return { ok: true };
      const hiddenAncestor = active.closest('[hidden]');
      const r = active.getBoundingClientRect();
      return {
        ok: !hiddenAncestor && r.width > 0 && r.height > 0,
        tag: active.tagName,
        ariaLabel: active.getAttribute('aria-label'),
        text: (active.textContent || '').trim().slice(0, 40),
        hiddenAncestorLabel: hiddenAncestor?.getAttribute('aria-label') || hiddenAncestor?.className || null,
        width: Math.round(r.width),
        height: Math.round(r.height),
      };
    });
    if (!info.ok) leakedFocus.push(info);
  }

  // Also check inactive route hiding: switch to Settings and confirm workbench container is hidden (0x0) & absent from Tab
  await page.locator('header.du-shell-titlebar button[aria-label="设置"]').click();
  await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
  await waitFrames(2);
  const workbenchWhileSettings = await page.evaluate(() => {
    const chat = document.querySelector('section[aria-label="对话主流"]');
    const r = chat?.getBoundingClientRect();
    return { width: Math.round(r?.width ?? 0), height: Math.round(r?.height ?? 0) };
  });

  const leakedInSettings = [];
  await page.locator('header.du-shell-titlebar button').first().focus();
  for (let i = 0; i < 40; i += 1) {
    await page.keyboard.press('Tab');
    const bad = await page.evaluate(() => {
      const a = document.activeElement;
      if (!a || a === document.body) return null;
      const hiddenAncestor = a.closest('[hidden]');
      const r = a.getBoundingClientRect();
      if (hiddenAncestor || r.width === 0 || r.height === 0) {
        return { tag: a.tagName, text: (a.textContent || '').trim().slice(0, 40), width: r.width, height: r.height };
      }
      return null;
    });
    if (bad) leakedInSettings.push(bad);
  }

  // Restore workbench and sidebar
  await page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]').click();
  await page.locator('header.du-shell-titlebar button[aria-label="展开侧栏"]').click();
  await waitFrames(3);

  report.hiddenPanelIsolation = { hiddenRects, leakedFocus, workbenchWhileSettings, leakedInSettings };

  assert.deepEqual(leakedFocus, [], `Keyboard Tab leaked into hidden panel(s): ${JSON.stringify(leakedFocus)}`);
  assert.equal(workbenchWhileSettings.width, 0, 'Inactive workbench route must have 0 width while on Settings');
  assert.equal(workbenchWhileSettings.height, 0, 'Inactive workbench route must have 0 height while on Settings');
  assert.deepEqual(leakedInSettings, [], `Keyboard Tab leaked into hidden route while on Settings: ${JSON.stringify(leakedInSettings)}`);
});

test('3(e). Terminal fixed grids (80x24 and 120x32) render inside height-capped drawer and scroll without window horizontal overflow', async () => {
  await page.setViewportSize({ width: 900, height: 640 });
  await waitFrames(3);

  await openTerminalScreen();

  const measureTerminal = async (gridLabel) => {
    const m = await page.evaluate((lbl) => {
      const drawer = document.querySelector('section[aria-label="终端抽屉"]');
      const termMain = document.querySelector('.du-term-main');
      const termHeader = document.querySelector('.du-term-header');
      const vp = document.querySelector('.du-term-viewport');
      const screen = document.querySelector('.xterm-screen');
      const dr = drawer?.getBoundingClientRect();
      const mr = termMain?.getBoundingClientRect();
      const sr = screen?.getBoundingClientRect();
      const headerClippedControls = [];
      if (termHeader && mr) {
        for (const ctrl of termHeader.querySelectorAll('button, select')) {
          const br = ctrl.getBoundingClientRect();
          if (br.width === 0 || br.height === 0) continue;
          const clippedPx = Math.round(br.right - mr.right);
          if (clippedPx > 1) {
            headerClippedControls.push({
              label: (ctrl.getAttribute('aria-label') || ctrl.innerText || '').trim(),
              clippedPx,
              ctrlLeft: Math.round(br.left),
              ctrlRight: Math.round(br.right),
              containerRight: Math.round(mr.right),
            });
          }
        }
      }
      // Try scrolling both vertically and horizontally to the far end
      if (vp) {
        vp.scrollTop = vp.scrollHeight;
        vp.scrollLeft = vp.scrollWidth;
      }
      return {
        grid: lbl,
        viewportHeight: window.innerHeight,
        drawerHeight: Math.round(dr?.height ?? 0),
        maxExpectedHeight: Math.min(280, Math.round(window.innerHeight * 0.45)),
        termMainWidth: Math.round(mr?.width ?? 0),
        termHeaderScrollOverflow: termHeader ? Math.round(termHeader.scrollWidth - termHeader.clientWidth) : 0,
        headerClippedControls,
        screenWidth: Math.round(sr?.width ?? 0),
        screenHeight: Math.round(sr?.height ?? 0),
        vpClientWidth: Math.round(vp?.clientWidth ?? 0),
        vpScrollWidth: Math.round(vp?.scrollWidth ?? 0),
        vpScrollLeftAfterEnd: Math.round(vp?.scrollLeft ?? 0),
        vpClientHeight: Math.round(vp?.clientHeight ?? 0),
        vpScrollHeight: Math.round(vp?.scrollHeight ?? 0),
        vpScrollTopAfterEnd: Math.round(vp?.scrollTop ?? 0),
        windowHOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      };
    }, gridLabel);
    return m;
  };

  try {
    // Check 80x24 (default)
    const grid80 = await measureTerminal('80x24');
    await takeShot('custard-900x640-terminal-80x24');

    // Switch to 120x32 via select[aria-label="当前终端尺寸"]
    await page.locator('select[aria-label="当前终端尺寸"]').selectOption('120×32');
    await waitFrames(6);
    const grid120 = await measureTerminal('120x32');
    await takeShot('custard-900x640-terminal-120x32');

    // Also test 120x32 at 1280x820
    await page.setViewportSize({ width: 1280, height: 820 });
    await waitFrames(4);
    const grid120Wide = await measureTerminal('120x32-1280x820');

    report.terminalGrids = { grid80, grid120, grid120Wide };

    for (const g of [grid80, grid120, grid120Wide]) {
      assert.ok(
        g.drawerHeight <= g.maxExpectedHeight + 2,
        `${g.grid}: terminal drawer height ${g.drawerHeight}px exceeded cap ${g.maxExpectedHeight}px`,
      );
      assert.ok(g.screenWidth > 200 && g.screenHeight > 150, `${g.grid}: xterm screen failed to render (${g.screenWidth}x${g.screenHeight})`);
      assert.ok(g.vpScrollHeight > g.vpClientHeight, `${g.grid}: terminal viewport must be vertically scrollable`);
      assert.ok(g.vpScrollTopAfterEnd > 0, `${g.grid}: terminal viewport failed to scroll vertically`);
      assert.equal(g.windowHOverflow, 0, `${g.grid}: terminal pushed window into horizontal overflow (${g.windowHOverflow}px)`);
    }

    assert.ok(
      grid120.screenWidth > grid80.screenWidth + 80,
      `120x32 screenWidth (${grid120.screenWidth}) must be wider than 80x24 (${grid80.screenWidth})`,
    );
    assert.ok(
      grid120.vpScrollWidth > grid120.vpClientWidth && grid120.vpScrollLeftAfterEnd > 0,
      `120x32 at 900px must scroll horizontally inside .du-term-viewport: ${JSON.stringify(grid120)}`,
    );

    for (const g of [grid80, grid120, grid120Wide]) {
      assert.deepEqual(
        g.headerClippedControls,
        [],
        `${g.grid}: terminal header controls clipped outside .du-term-main (width=${g.termMainWidth}px, overflow=${g.termHeaderScrollOverflow}px): ${JSON.stringify(g.headerClippedControls)}`,
      );
    }
  } finally {
    // Always restore 80x24 and close terminal drawer so subsequent tests start cleanly
    await page.locator('select[aria-label="当前终端尺寸"]').selectOption('80×24').catch(() => {});
    if (await page.locator('section[aria-label="终端抽屉"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click().catch(() => {});
    }
    await waitFrames(3);
  }
});

test('3(f). All 23 QuickOpen > (Cmd+Shift+P) commands exist; cross-route complex commands focus target; Esc returns focus', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  // 1. Verify Esc focus return to trigger element
  const triggerBtn = page.locator('header.du-shell-titlebar button[aria-label="新建会话"]');
  await triggerBtn.focus();
  await page.keyboard.press('Meta+Shift+KeyP');
  const qoDialog = page.locator('[data-quick-open-dialog="true"]');
  await qoDialog.waitFor({ state: 'visible' });

  // Verify ALL 23 command IDs are rendered in the QuickOpen > listbox
  const renderedCommandIds = await page.evaluate(() =>
    [...document.querySelectorAll('[data-quick-open-dialog="true"] [role="option"]')]
      .map((el) => el.id)
      .filter((id) => id.startsWith('qo-cmd-'))
      .map((id) => id.slice('qo-cmd-'.length)),
  );
  assert.deepEqual(
    renderedCommandIds,
    WORKBENCH_COMMAND_IDS,
    `Expected exact 23 WORKBENCH_COMMAND_IDS in QuickOpen >, got ${renderedCommandIds.length}`,
  );

  // Press Esc -> QuickOpen closes and focus returns to trigger button ("新建会话")
  await page.keyboard.press('Escape');
  await qoDialog.waitFor({ state: 'hidden' });
  await waitFrames(2);
  const escReturnedTo = await page.evaluate(() => document.activeElement?.getAttribute('aria-label'));
  assert.equal(escReturnedTo, '新建会话', `Esc must return focus to trigger button, got: ${escReturnedTo}`);

  async function runQuickCommand(cmdId) {
    await page.keyboard.press('Meta+Shift+KeyP');
    await qoDialog.waitFor({ state: 'visible' });
    const btn = page.locator(`[id="qo-cmd-${cmdId}"] button`);
    await btn.waitFor({ state: 'visible' });
    await btn.click();
    await waitFrames(6);
  }

  const readActiveFocus = () =>
    page.evaluate(() => {
      const el = document.activeElement;
      return {
        tag: el?.tagName || null,
        id: el?.id || null,
        ariaLabel: el?.getAttribute('aria-label') || null,
        placeholder: el?.getAttribute('placeholder') || null,
        text: (el?.textContent || '').trim().slice(0, 60),
        inSettings: Boolean(el?.closest('.du-settings-shell')),
        settingsSection: document.querySelector('.du-settings-shell')?.getAttribute('data-settings-section') || null,
        inRightPanel: Boolean(el?.closest('aside[aria-label="右侧面板"]')),
        inFileTree: Boolean(el?.closest('.du-shell-filetree')),
        inSidebar: Boolean(el?.closest('aside[aria-label="项目与会话导航"]')),
        inHistory: Boolean(el?.closest('section[aria-label="历史搜索"]')),
        inTrace: Boolean(document.querySelector('.du-trace-root')),
        titleBarHeading: document.querySelector('.du-shell-titlebar-t')?.textContent || null,
      };
    });

  const crossRouteChecks = {};

  // Helper to jump to non-target route before triggering command
  const goToSettings = async () => {
    if (!(await page.locator('.du-settings-shell').isVisible().catch(() => false))) {
      await page.locator('header.du-shell-titlebar button[aria-label="设置"]').click();
      await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
    }
    await waitFrames(2);
  };
  const goToTrace = async () => {
    if (!(await page.locator('.du-trace-root').isVisible().catch(() => false))) {
      await page.locator('header.du-shell-titlebar button[aria-label="追踪视图"]').click();
      await page.locator('.du-trace-root').waitFor({ state: 'visible' });
    }
    await waitFrames(2);
  };

  // (1) From settings -> git.focusCommitBox
  await goToSettings();
  await runQuickCommand('git.focusCommitBox');
  crossRouteChecks['settings->git.focusCommitBox'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['settings->git.focusCommitBox'].inRightPanel,
    true,
    `git.focusCommitBox from settings must focus inside RightPanel: ${JSON.stringify(crossRouteChecks['settings->git.focusCommitBox'])}`,
  );
  assert.ok(
    ['TEXTAREA', 'INPUT'].includes(crossRouteChecks['settings->git.focusCommitBox'].tag),
    `git.focusCommitBox must focus commit box input/textarea: ${JSON.stringify(crossRouteChecks['settings->git.focusCommitBox'])}`,
  );

  // (2) From trace -> panel.focusReplace
  await goToTrace();
  await runQuickCommand('panel.focusReplace');
  crossRouteChecks['trace->panel.focusReplace'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['trace->panel.focusReplace'].inFileTree,
    true,
    `panel.focusReplace from trace must reveal file tree & focus replace input: ${JSON.stringify(crossRouteChecks['trace->panel.focusReplace'])}`,
  );
  assert.equal(
    crossRouteChecks['trace->panel.focusReplace'].tag,
    'INPUT',
    `panel.focusReplace must focus an <input>: ${JSON.stringify(crossRouteChecks['trace->panel.focusReplace'])}`,
  );

  // (3) From trace -> panel.dataManagement
  await goToTrace();
  await runQuickCommand('panel.dataManagement');
  crossRouteChecks['trace->panel.dataManagement'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['trace->panel.dataManagement'].settingsSection,
    'data',
    `panel.dataManagement from trace must switch to settings/data: ${JSON.stringify(crossRouteChecks['trace->panel.dataManagement'])}`,
  );
  assert.equal(
    crossRouteChecks['trace->panel.dataManagement'].inSettings,
    true,
    `panel.dataManagement must move activeElement into Settings data section: ${JSON.stringify(crossRouteChecks['trace->panel.dataManagement'])}`,
  );

  // (4) From settings -> project.viewArchived
  await goToSettings();
  await runQuickCommand('project.viewArchived');
  crossRouteChecks['settings->project.viewArchived'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['settings->project.viewArchived'].inSidebar,
    true,
    `project.viewArchived from settings must reveal sidebar archived section & focus it: ${JSON.stringify(crossRouteChecks['settings->project.viewArchived'])}`,
  );
  assert.ok(
    crossRouteChecks['settings->project.viewArchived'].text.includes('已归档'),
    `project.viewArchived focus target must be archived section: ${JSON.stringify(crossRouteChecks['settings->project.viewArchived'])}`,
  );

  // (5) From settings -> git.openBranchPicker
  await goToSettings();
  await runQuickCommand('git.openBranchPicker');
  crossRouteChecks['settings->git.openBranchPicker'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['settings->git.openBranchPicker'].inRightPanel,
    true,
    `git.openBranchPicker from settings must focus inside RightPanel: ${JSON.stringify(crossRouteChecks['settings->git.openBranchPicker'])}`,
  );

  // (6) From trace -> view.history
  await goToTrace();
  await runQuickCommand('view.history');
  crossRouteChecks['trace->view.history'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['trace->view.history'].inHistory,
    true,
    `view.history from trace must route to history & focus search input: ${JSON.stringify(crossRouteChecks['trace->view.history'])}`,
  );

  // (7) From settings -> panel.focusSearch
  await goToSettings();
  await runQuickCommand('panel.focusSearch');
  crossRouteChecks['settings->panel.focusSearch'] = await readActiveFocus();
  assert.equal(
    crossRouteChecks['settings->panel.focusSearch'].inFileTree,
    true,
    `panel.focusSearch from settings must focus search input in file tree: ${JSON.stringify(crossRouteChecks['settings->panel.focusSearch'])}`,
  );

  // (8) From trace -> panel.modelService
  await goToTrace();
  await runQuickCommand('panel.modelService');
  crossRouteChecks['trace->panel.modelService'] = await readActiveFocus();
  assert.equal(crossRouteChecks['trace->panel.modelService'].settingsSection, 'model');
  assert.equal(crossRouteChecks['trace->panel.modelService'].inSettings, true);

  // Also capture screenshots of Settings and Trace views for visual record
  await takeShot('custard-1280x820-settings');
  await goToTrace();
  await takeShot('custard-1280x820-trace');

  // Return cleanly to workbench
  await runQuickCommand('view.workbench');
  await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });

  report.commands23 = {
    totalCommands: renderedCommandIds.length,
    renderedCommandIds,
    escReturnedTo,
    crossRouteChecks,
  };
});

test('3(g). Accessibility audit: ARIA roles, Chinese accessible names, non-color-only status cues, and custom control keyboard flows', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  // Open Right Panel and Terminal so we audit the richest workbench DOM
  await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
  await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
  await waitFrames(3);

  const auditCurrentView = async (viewName) =>
    page.evaluate((vName) => {
      const visible = (el) => {
        if (!el || el.closest('[hidden]')) return false;
        const r = el.getBoundingClientRect();
        const s = getComputedStyle(el);
        return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
      };

      const accessibleName = (el) => {
        const ariaLabel = el.getAttribute('aria-label')?.trim();
        if (ariaLabel) return ariaLabel;
        const labelledBy = el.getAttribute('aria-labelledby');
        if (labelledBy) {
          const text = labelledBy
            .split(/\s+/)
            .map((id) => document.getElementById(id)?.textContent?.trim() || '')
            .join(' ')
            .trim();
          if (text) return text;
        }
        return (el.innerText || el.textContent || '').trim();
      };

      const unlabeledButtons = [];
      for (const btn of document.querySelectorAll('button')) {
        if (!visible(btn)) continue;
        const name = accessibleName(btn);
        if (!name) {
          unlabeledButtons.push({
            className: btn.className,
            html: btn.outerHTML.slice(0, 140),
          });
        }
      }

      const tablistIssues = [];
      for (const tl of document.querySelectorAll('[role="tablist"]')) {
        if (!visible(tl)) continue;
        if (!accessibleName(tl)) {
          tablistIssues.push({ issue: 'tablist missing accessible name', html: tl.outerHTML.slice(0, 100) });
        }
        const tabs = [...tl.querySelectorAll('[role="tab"]')];
        if (tabs.length === 0) tablistIssues.push({ issue: 'tablist has no role="tab" children' });
        for (const tab of tabs) {
          const sel = tab.getAttribute('aria-selected');
          if (sel !== 'true' && sel !== 'false') {
            tablistIssues.push({ issue: 'tab missing boolean aria-selected', text: accessibleName(tab) });
          }
          if (!accessibleName(tab)) {
            tablistIssues.push({ issue: 'tab missing accessible name' });
          }
        }
      }

      // Check StatusDot elements: must not be color-only (must either render visible text label or carry aria-label/sr text)
      const colorOnlyStatus = [];
      for (const dot of document.querySelectorAll('.du-dot-wrap, .du-dot')) {
        if (!visible(dot)) continue;
        const wrap = dot.closest('.du-dot-wrap') || dot;
        const hasLabel =
          Boolean(wrap.getAttribute('aria-label')?.trim()) ||
          Boolean(wrap.textContent?.trim()) ||
          Boolean(wrap.parentElement?.textContent?.trim());
        if (!hasLabel) {
          colorOnlyStatus.push({ html: wrap.outerHTML.slice(0, 120) });
        }
      }

      return {
        viewName: vName,
        visibleButtonCount: [...document.querySelectorAll('button')].filter(visible).length,
        unlabeledButtons,
        tablistCount: [...document.querySelectorAll('[role="tablist"]')].filter(visible).length,
        tablistIssues,
        colorOnlyStatus,
      };
    }, viewName);

  const workbenchAudit = await auditCurrentView('workbench');

  // Test custom Segmented (role="tablist") keyboard navigation in Right Panel
  const firstTab = page.locator('[role="tablist"][aria-label="右侧面板"] [role="tab"]').first();
  await firstTab.focus();
  await page.keyboard.press('ArrowRight');
  await waitFrames(2);
  const afterArrowRight = await page.evaluate(() => ({
    activeText: document.activeElement?.textContent?.trim(),
    activeSelected: document.activeElement?.getAttribute('aria-selected'),
    activeRole: document.activeElement?.getAttribute('role'),
  }));
  await page.keyboard.press('End');
  await waitFrames(2);
  const afterEnd = await page.evaluate(() => ({
    activeText: document.activeElement?.textContent?.trim(),
    activeSelected: document.activeElement?.getAttribute('aria-selected'),
  }));
  await page.keyboard.press('Home');
  await waitFrames(2);
  const afterHome = await page.evaluate(() => ({
    activeText: document.activeElement?.textContent?.trim(),
    activeSelected: document.activeElement?.getAttribute('aria-selected'),
  }));

  // Test custom SelectChip keyboard activation (Composer model chip -> navigates to Settings -> model)
  const modelChip = page.locator('.du-composer-bar button.du-chip').first();
  await modelChip.focus();
  await page.keyboard.press('Enter');
  await page.locator('.du-settings-shell[data-settings-section="model"]').waitFor({ state: 'visible' });
  const settingsAudit = await auditCurrentView('settings');

  // Test Segmented (fieldset role="group" with aria-pressed) in Settings -> Appearance via ArrowRight
  await page.locator('button[data-settings-nav="appearance"]').click();
  const activeThemeSeg = page.locator('fieldset[aria-label="外观主题"] button[aria-pressed="true"]');
  await activeThemeSeg.focus();
  await page.keyboard.press('ArrowRight');
  await waitFrames(2);
  const themeAfterArrow = await page.evaluate(() => ({
    dataTheme: document.documentElement.getAttribute('data-theme'),
    activeText: document.activeElement?.textContent?.trim(),
    ariaPressed: document.activeElement?.getAttribute('aria-pressed'),
  }));
  // Restore Custard light
  await page.locator('fieldset[aria-label="外观主题"] button', { hasText: '淡黄 · Custard' }).click();
  await waitFrames(2);

  // Return to workbench, close terminal/right panel, and test Dialog (CloneDialog) keyboard Esc + focus return
  await page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]').click();
  await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });

  const cloneTrigger = page.locator('aside[aria-label="项目与会话导航"] button[aria-label="克隆仓库"]');
  await cloneTrigger.focus();
  await page.keyboard.press('Enter');
  const cloneDialog = page.locator('dialog.du-dialog[open], [role="dialog"]').last();
  await cloneDialog.waitFor({ state: 'visible' });
  const dialogA11y = await page.evaluate(() => {
    const dlg = document.querySelector('dialog[open]') || document.querySelector('[role="dialog"]');
    if (!dlg) return null;
    const labelledBy = dlg.getAttribute('aria-labelledby');
    const titleText = labelledBy ? document.getElementById(labelledBy)?.textContent?.trim() : dlg.getAttribute('aria-label');
    return {
      tag: dlg.tagName,
      role: dlg.getAttribute('role') || (dlg.tagName === 'DIALOG' ? 'dialog (native)' : null),
      accessibleTitle: titleText,
    };
  });
  await page.keyboard.press('Escape');
  await waitFrames(3);
  const cloneDialogStillOpen = await page.locator('dialog.du-dialog[open]').count();
  const focusAfterDialogEsc = await page.evaluate(() => document.activeElement?.getAttribute('aria-label'));

  // Audit Project page and History page too
  await page.locator('header.du-shell-titlebar button[aria-label="项目页"]').click();
  await page.locator('section[aria-label="项目页"]').first().waitFor({ state: 'visible' });
  await waitFrames(2);
  const projectAudit = await auditCurrentView('project');
  await takeShot('custard-1280x820-project');

  await page.locator('header.du-shell-titlebar button[aria-label="历史搜索"]').click();
  await page.locator('section[aria-label="历史搜索"]').first().waitFor({ state: 'visible' });
  await waitFrames(2);
  const historyAudit = await auditCurrentView('history');
  await takeShot('custard-1280x820-history');

  report.accessibility = {
    workbenchAudit,
    settingsAudit,
    projectAudit,
    historyAudit,
    segmentedTabKeyboard: { afterArrowRight, afterEnd, afterHome },
    segmentedThemeKeyboard: themeAfterArrow,
    dialogA11y,
    cloneDialogStillOpen,
    focusAfterDialogEsc,
  };

  for (const audit of [workbenchAudit, settingsAudit, projectAudit, historyAudit]) {
    assert.deepEqual(
      audit.unlabeledButtons,
      [],
      `${audit.viewName}: found unlabeled visible button(s): ${JSON.stringify(audit.unlabeledButtons)}`,
    );
    assert.deepEqual(
      audit.tablistIssues,
      [],
      `${audit.viewName}: tablist ARIA issues: ${JSON.stringify(audit.tablistIssues)}`,
    );
    assert.deepEqual(
      audit.colorOnlyStatus,
      [],
      `${audit.viewName}: color-only status indicator(s): ${JSON.stringify(audit.colorOnlyStatus)}`,
    );
  }

  assert.equal(afterArrowRight.activeRole, 'tab', 'RightPanel tab must have role="tab"');
  assert.equal(afterArrowRight.activeSelected, 'true', 'ArrowRight in Segmented tablist must select next tab');
  assert.equal(afterArrowRight.activeText, '验证', 'ArrowRight from 改动 must select 验证');
  assert.equal(afterEnd.activeText, '用量', 'End key in RightPanel tablist must select 用量');
  assert.equal(afterHome.activeText, '改动', 'Home key in RightPanel tablist must select 改动');

  assert.equal(themeAfterArrow.ariaPressed, 'true', 'ArrowRight in theme Segmented must toggle aria-pressed');
  assert.ok(dialogA11y?.accessibleTitle, `Dialog must have accessible title: ${JSON.stringify(dialogA11y)}`);
  assert.equal(cloneDialogStillOpen, 0, 'Escape must close CloneDialog');
  assert.equal(
    focusAfterDialogEsc,
    '克隆仓库',
    `Escape on CloneDialog must return focus to trigger button, got: ${focusAfterDialogEsc}`,
  );
});

test('S5. Terminal streaming keep-alive across routes/drawer/visibilitychange and Monaco durio-edit-history undo/redo loop', async () => {
  await page.setViewportSize({ width: 1280, height: 820 });
  await waitFrames(3);

  const ensureWorkbench = async () => {
    const backBtn = page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]');
    if (await backBtn.isVisible().catch(() => false)) {
      await backBtn.click();
    }
    await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
    await waitFrames(2);
  };

  const goSettings = async () => {
    await page.locator('header.du-shell-titlebar button[aria-label="设置"]').click();
    await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
    await waitFrames(2);
  };

  const goTrace = async () => {
    await page.locator('header.du-shell-titlebar button[aria-label="追踪视图"]').click();
    await page.locator('.du-trace-root').waitFor({ state: 'visible' });
    await waitFrames(2);
  };

  const goProject = async () => {
    await page.locator('header.du-shell-titlebar button[aria-label="项目页"]').click();
    await page.locator('section[aria-label="项目页"]').first().waitFor({ state: 'visible' });
    await waitFrames(2);
  };

  await ensureWorkbench();
  // Start from clean workbench with right panel, editor split, and terminal drawer closed
  if (await page.locator('aside[aria-label="右侧面板"]').isVisible().catch(() => false)) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
  }
  if (await page.locator('section[aria-label="编辑器分栏"]').isVisible().catch(() => false)) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
  }
  if (await page.locator('section[aria-label="终端抽屉"]').isVisible().catch(() => false)) {
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
  }
  await waitFrames(3);

  try {
    // -------------------------------------------------------------------------
    // Part A: S5 Terminal live streaming keep-alive
    // -------------------------------------------------------------------------
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await page.locator('section[aria-label="终端抽屉"]').waitFor({ state: 'visible' });
    await waitFrames(3);

    const cmdInput = page.locator('section[aria-label="终端抽屉"] input[aria-label="终端命令"]');
    if (!(await cmdInput.isVisible().catch(() => false))) {
      await page.locator('aside[aria-label="终端会话列表"] button[aria-label="运行新终端命令"]').click();
      await cmdInput.waitFor({ state: 'visible' });
    }

    const beforeTermCounts = await page.evaluate(() => ({
      listenCount: (window.__HOST_CALLS__ || []).filter(
        (c) => c.cmd === 'plugin:event|listen' && c.args?.event === 'terminal-output',
      ).length,
      startCount: (window.__HOST_CALLS__ || []).filter((c) => c.cmd === 'start_terminal').length,
    }));

    const streamCommand = './scripts/stream-counter.sh 40 0.25';
    await cmdInput.fill(streamCommand);
    await page.locator('section[aria-label="终端抽屉"] form button[type="submit"]').click();

    // Wait for start_terminal -> terminal_output initial subscribe/replay and xterm mount
    await page.waitForFunction(
      (prevStarts) => {
        const calls = window.__HOST_CALLS__ || [];
        const starts = calls.filter((c) => c.cmd === 'start_terminal');
        if (starts.length <= prevStarts) return false;
        const latestOutput = calls.filter((c) => c.cmd === 'terminal_output').at(-1);
        const rows = document.querySelector('section[aria-label="终端输出"] .xterm-rows');
        return Boolean(latestOutput && rows && rows.getBoundingClientRect().height > 0);
      },
      beforeTermCounts.startCount,
    );
    await waitFrames(4);

    const streamInstanceId = await page.evaluate(() => {
      const outputCalls = (window.__HOST_CALLS__ || []).filter((c) => c.cmd === 'terminal_output');
      const instanceId = outputCalls.at(-1)?.args?.instanceId ?? null;
      window.__S5_XTERM_NODE__ = document.querySelector('section[aria-label="终端输出"] .xterm');
      return instanceId;
    });
    assert.ok(streamInstanceId, 'Expected dynamic streaming terminal instanceId after start_terminal');
    assert.notEqual(streamInstanceId, 'term-inst-1', 'Dynamic start_terminal must allocate a fresh instanceId');

    const pushStreamRange = async (startLine, endLine) => {
      for (let i = startLine; i <= endLine; i += 1) {
        const line = `TERM_KEEPALIVE_LINE_${String(i).padStart(3, '0')}\r\n`;
        await page.evaluate(
          ({ id, text }) => {
            window.__PUSH_TERMINAL_OUTPUT__(id, text, 'terminal');
          },
          { id: streamInstanceId, text: line },
        );
        if (i % 4 === 0) await waitFrames(1);
      }
      await waitFrames(2);
    };

    // 1) Stream lines 1..8 while visible on workbench
    await pushStreamRange(1, 8);

    // 2) Switch to Settings while streaming lines 9..16
    await goSettings();
    await pushStreamRange(9, 16);

    // 3) Switch to Trace while streaming lines 17..24
    await goTrace();
    await pushStreamRange(17, 24);

    // 4) Switch to Project page while streaming lines 25..30
    await goProject();
    await pushStreamRange(25, 30);

    // 5) Return to Workbench, collapse terminal drawer while streaming lines 31..36
    await ensureWorkbench();
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await page.locator('section[aria-label="终端抽屉"]').waitFor({ state: 'hidden' });
    await waitFrames(2);
    await pushStreamRange(31, 36);

    // 6) Re-expand terminal drawer, dispatch visibilitychange, and stream lines 37..40 + DONE (total 41 lines)
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await page.locator('section[aria-label="终端抽屉"]').waitFor({ state: 'visible' });
    await waitFrames(3);

    await page.evaluate(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
    await waitFrames(2);

    await pushStreamRange(37, 40);
    await page.evaluate((id) => {
      window.__PUSH_TERMINAL_OUTPUT__(id, 'TERM_KEEPALIVE_DONE\r\n', 'terminal');
    }, streamInstanceId);

    await page.waitForFunction(() => {
      const rows = document.querySelector('section[aria-label="终端输出"] .xterm-rows');
      return Boolean(rows && (rows.textContent || '').includes('TERM_KEEPALIVE_DONE'));
    });
    await waitFrames(3);
    await takeShot('custard-1280x820-s5-terminal-keepalive');

    const termKeepAlive = await page.evaluate(
      ({ id, prevListenCount }) => {
        const calls = window.__HOST_CALLS__ || [];
        const xtermEl = document.querySelector('section[aria-label="终端输出"] .xterm');
        const rows = [...document.querySelectorAll('section[aria-label="终端输出"] .xterm-rows > div')]
          .map((el) => (el.textContent || '').trim())
          .filter(Boolean);
        const terminalOutputCallsForInstance = calls.filter(
          (c) => c.cmd === 'terminal_output' && c.args?.instanceId === id,
        ).length;
        const terminalOutputListenDelta =
          calls.filter((c) => c.cmd === 'plugin:event|listen' && c.args?.event === 'terminal-output').length -
          prevListenCount;
        const startCall = calls.filter((c) => c.cmd === 'start_terminal').at(-1);
        return {
          instanceId: id,
          startedCommand: startCall?.args?.request?.command ?? null,
          xtermSameInstance: Boolean(xtermEl && xtermEl === window.__S5_XTERM_NODE__ && xtermEl.isConnected),
          terminalOutputCallsForInstance,
          terminalOutputListenDelta,
          renderedRowCount: rows.length,
          renderedRows: rows,
        };
      },
      { id: streamInstanceId, prevListenCount: beforeTermCounts.listenCount },
    );

    assert.equal(termKeepAlive.startedCommand, streamCommand, 'start_terminal must receive exact stream-counter command');
    assert.equal(
      termKeepAlive.xtermSameInstance,
      true,
      `xterm instance must stay mounted without recreation across routes/drawer/visibilitychange: ${JSON.stringify(termKeepAlive)}`,
    );
    assert.equal(
      termKeepAlive.terminalOutputCallsForInstance,
      1,
      `Expected exactly 1 terminal_output replay call for ${streamInstanceId}, got ${termKeepAlive.terminalOutputCallsForInstance}`,
    );
    assert.equal(
      termKeepAlive.terminalOutputListenDelta,
      1,
      `Expected exactly 1 terminal-output listener subscription for ${streamInstanceId}, got ${termKeepAlive.terminalOutputListenDelta}`,
    );
    assert.ok(
      termKeepAlive.renderedRows.some((r) => r.includes('TERM_KEEPALIVE_DONE')),
      `Expected TERM_KEEPALIVE_DONE in .xterm-rows: ${JSON.stringify(termKeepAlive.renderedRows)}`,
    );
    for (let n = 19; n <= 40; n += 1) {
      const marker = `TERM_KEEPALIVE_LINE_${String(n).padStart(3, '0')}`;
      assert.ok(
        termKeepAlive.renderedRows.some((r) => r.includes(marker)),
        `Expected ${marker} in .xterm-rows: ${JSON.stringify(termKeepAlive.renderedRows)}`,
      );
    }

    // Collapse terminal drawer briefly while exercising Monaco editor split; we will re-open it for the xterm-helper-textarea check
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await page.locator('section[aria-label="终端抽屉"]').waitFor({ state: 'hidden' });
    await waitFrames(2);

    // -------------------------------------------------------------------------
    // Part B: S5 Monaco durio-edit-history undo/redo loop + Find widget + xterm helper guard
    // -------------------------------------------------------------------------
    await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    await page.locator('section[aria-label="编辑器分栏"]').waitFor({ state: 'visible' });
    await page.locator('.monaco-editor .view-lines').first().waitFor({ state: 'visible' });
    await page.waitForFunction(() =>
      (document.querySelector('.monaco-editor .view-lines')?.textContent || '').includes('WorkbenchShellDemo'),
    );
    await waitFrames(3);

    const readEditorState = () =>
      page.evaluate(() => {
        const monacoRoot = document.querySelector('.monaco-editor');
        const viewLinesText = (document.querySelector('.monaco-editor .view-lines')?.textContent || '').replace(
          /\u00a0/g,
          ' ',
        );
        const dirtyDot = document.querySelector(
          'section[aria-label="编辑器"] [role="tablist"][aria-label="打开的文件"] [role="tab"][aria-selected="true"] span[role="img"][aria-label="未保存"]',
        );
        const dirty = Boolean(dirtyDot && !dirtyDot.hasAttribute('hidden'));
        return {
          hasDraft: viewLinesText.includes('// KEEPALIVE_DRAFT_169'),
          dirty,
          sameMonacoNode: Boolean(monacoRoot && monacoRoot === window.__S5_MONACO_NODE__ && monacoRoot.isConnected),
          activeElementTag: document.activeElement?.tagName ?? null,
          activeElementClass: document.activeElement?.className ?? null,
          viewLinesPreview: viewLinesText.slice(0, 140),
        };
      });

    await page.evaluate(() => {
      window.__S5_MONACO_NODE__ = document.querySelector('.monaco-editor');
    });

    const initialEditor = await readEditorState();
    assert.equal(initialEditor.dirty, false, `Editor tab must start clean: ${JSON.stringify(initialEditor)}`);
    assert.equal(initialEditor.hasDraft, false, 'Editor buffer must not contain draft initially');

    // Focus Monaco editor and insert draft comment at top of buffer as a single edit transaction
    await page.locator('.monaco-editor .view-lines').first().click({ position: { x: 24, y: 12 } });
    await waitFrames(2);
    await page.keyboard.press('Meta+ArrowUp');
    await page.keyboard.press('Home');
    await waitFrames(1);
    await page.keyboard.insertText('// KEEPALIVE_DRAFT_169');
    await waitFrames(4);

    const afterDraft = await readEditorState();
    assert.equal(afterDraft.hasDraft, true, `Monaco must show inserted draft: ${JSON.stringify(afterDraft)}`);
    assert.equal(afterDraft.dirty, true, `Tab must become dirty after typing draft: ${JSON.stringify(afterDraft)}`);

    // Two full route-switch rounds: Settings -> Workbench -> Project -> Workbench (x2)
    for (let round = 1; round <= 2; round += 1) {
      await goSettings();
      await ensureWorkbench();
      await goProject();
      await ensureWorkbench();
    }
    await page.locator('.monaco-editor .view-lines').first().waitFor({ state: 'visible' });
    await waitFrames(3);

    const afterRouteRounds = await readEditorState();
    assert.equal(
      afterRouteRounds.sameMonacoNode,
      true,
      `Monaco DOM instance must survive two route rounds without recreation: ${JSON.stringify(afterRouteRounds)}`,
    );
    assert.equal(
      afterRouteRounds.hasDraft,
      true,
      `Draft must persist after two route rounds: ${JSON.stringify(afterRouteRounds)}`,
    );
    assert.equal(
      afterRouteRounds.dirty,
      true,
      `Dirty state must persist after two route rounds: ${JSON.stringify(afterRouteRounds)}`,
    );

    // Focus Monaco and trigger native menu undo via durio-edit-history.
    // Note: Monaco splits undo stops at whitespace boundaries (e.g. "//" + " KEEPALIVE_DRAFT_169"),
    // so assert the very first undo already reverts KEEPALIVE_DRAFT_169, then unwind remaining
    // typing stops (<= 4) until the tab returns to clean state and replay the exact same count on redo.
    await page.locator('.monaco-editor .view-lines').first().click({ position: { x: 24, y: 12 } });
    await waitFrames(2);
    await page.evaluate(() => {
      window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'undo' });
    });
    await waitFrames(4);

    const afterFirstUndo = await readEditorState();
    assert.equal(
      afterFirstUndo.hasDraft,
      false,
      `First durio-edit-history undo must revert // KEEPALIVE_DRAFT_169: ${JSON.stringify(afterFirstUndo)}`,
    );

    let undoSteps = 1;
    let afterUndo = afterFirstUndo;
    while (afterUndo.dirty && undoSteps < 5) {
      await page.evaluate(() => {
        window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'undo' });
      });
      await waitFrames(3);
      undoSteps += 1;
      afterUndo = await readEditorState();
    }
    assert.equal(
      afterUndo.hasDraft,
      false,
      `durio-edit-history undo must revert // KEEPALIVE_DRAFT_169: ${JSON.stringify(afterUndo)}`,
    );
    assert.equal(
      afterUndo.dirty,
      false,
      `durio-edit-history undo (${undoSteps} steps) must restore clean tab state: ${JSON.stringify(afterUndo)}`,
    );

    // Trigger native menu redo via durio-edit-history (same step count) and verify draft restores
    for (let s = 0; s < undoSteps; s += 1) {
      await page.evaluate(() => {
        window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'redo' });
      });
      await waitFrames(3);
    }

    const afterRedo = await readEditorState();
    assert.equal(
      afterRedo.hasDraft,
      true,
      `durio-edit-history redo (${undoSteps} steps) must restore // KEEPALIVE_DRAFT_169: ${JSON.stringify(afterRedo)}`,
    );
    assert.equal(
      afterRedo.dirty,
      true,
      `durio-edit-history redo must restore dirty tab state: ${JSON.stringify(afterRedo)}`,
    );
    await takeShot('custard-1280x820-s5-monaco-edit-history');

    // Spy on document.execCommand to verify native DOM fallback (find widget) vs xterm exclusion
    await page.evaluate(() => {
      window.__S5_ORIG_EXEC_COMMAND__ = document.execCommand;
      window.__S5_EXEC_COMMANDS__ = [];
      document.execCommand = function spyExecCommand(cmd, ...rest) {
        const active = document.activeElement;
        window.__S5_EXEC_COMMANDS__.push({
          cmd,
          tag: active?.tagName ?? null,
          className: active?.className ?? null,
          inFindWidget: Boolean(active?.closest('.find-widget')),
          isXtermHelper: Boolean(active?.matches('.xterm-helper-textarea')),
        });
        return window.__S5_ORIG_EXEC_COMMAND__.call(this, cmd, ...rest);
      };
    });

    // 1) Open Monaco built-in Find widget (Cmd+F / .find-widget textarea) -> durio-edit-history falls back to DOM
    await page.locator('.monaco-editor .view-lines').first().click({ position: { x: 24, y: 12 } });
    await waitFrames(2);
    await page.keyboard.press('Meta+KeyF');
    const findTextarea = page.locator('.monaco-editor .find-widget textarea').first();
    await findTextarea.waitFor({ state: 'visible' });
    await findTextarea.click();
    await page.keyboard.type('Custard');
    await waitFrames(2);

    await page.evaluate(() => {
      window.__S5_EXEC_COMMANDS__ = [];
      window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'undo' });
    });
    await waitFrames(3);

    const findWidgetCheck = await page.evaluate(() => ({
      execCommands: [...(window.__S5_EXEC_COMMANDS__ || [])],
      activeInFindWidget: Boolean(document.activeElement?.closest('.find-widget')),
      findValue: document.querySelector('.monaco-editor .find-widget textarea')?.value ?? null,
    }));
    const editorAfterFindUndo = await readEditorState();

    assert.equal(
      findWidgetCheck.activeInFindWidget,
      true,
      `Focus must remain inside .find-widget: ${JSON.stringify(findWidgetCheck)}`,
    );
    assert.ok(
      findWidgetCheck.execCommands.some((c) => c.cmd === 'undo' && c.inFindWidget),
      `Find widget undo must fall back to document.execCommand('undo'): ${JSON.stringify(findWidgetCheck)}`,
    );
    assert.equal(
      editorAfterFindUndo.hasDraft,
      true,
      `Find widget undo must NOT undo Monaco code buffer: ${JSON.stringify(editorAfterFindUndo)}`,
    );
    assert.equal(
      editorAfterFindUndo.dirty,
      true,
      `Find widget undo must keep Monaco tab dirty: ${JSON.stringify(editorAfterFindUndo)}`,
    );

    // Close find widget
    await page.keyboard.press('Escape');
    await waitFrames(2);

    // 2) Focus .xterm-helper-textarea -> durio-edit-history must NOT invoke document.execCommand
    await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    await page.locator('section[aria-label="终端抽屉"]').waitFor({ state: 'visible' });
    await waitFrames(3);

    const xtermHelper = page.locator('section[aria-label="终端输出"] .xterm-helper-textarea').first();
    await xtermHelper.focus();
    await waitFrames(2);

    const xtermGuardCheck = await page.evaluate(() => {
      window.__S5_EXEC_COMMANDS__ = [];
      const activeIsXtermHelper = Boolean(document.activeElement?.matches('.xterm-helper-textarea'));
      window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'undo' });
      window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'redo' });
      return {
        activeIsXtermHelper,
        execCommands: [...(window.__S5_EXEC_COMMANDS__ || [])],
      };
    });
    await waitFrames(2);
    const editorAfterXtermEvents = await readEditorState();

    assert.equal(
      xtermGuardCheck.activeIsXtermHelper,
      true,
      `Active element must be .xterm-helper-textarea: ${JSON.stringify(xtermGuardCheck)}`,
    );
    assert.deepEqual(
      xtermGuardCheck.execCommands,
      [],
      `.xterm-helper-textarea must NOT trigger document.execCommand: ${JSON.stringify(xtermGuardCheck)}`,
    );
    assert.equal(
      editorAfterXtermEvents.hasDraft,
      true,
      `durio-edit-history on xterm must NOT alter Monaco buffer: ${JSON.stringify(editorAfterXtermEvents)}`,
    );

    report.s5KeepAliveAndEditHistory = {
      termKeepAlive,
      monacoEditHistory: {
        initialEditor,
        afterDraft,
        afterRouteRounds,
        undoSteps,
        afterFirstUndo,
        afterUndo,
        afterRedo,
        findWidgetCheck,
        editorAfterFindUndo,
        xtermGuardCheck,
        editorAfterXtermEvents,
      },
    };
  } finally {
    await page
      .evaluate(() => {
        if (window.__S5_ORIG_EXEC_COMMAND__) {
          document.execCommand = window.__S5_ORIG_EXEC_COMMAND__;
          delete window.__S5_ORIG_EXEC_COMMAND__;
        }
      })
      .catch(() => {});
    // Restore clean buffer & close panels
    if (await page.locator('.monaco-editor .view-lines').first().isVisible().catch(() => false)) {
      await page.locator('.monaco-editor .view-lines').first().click({ position: { x: 24, y: 12 } }).catch(() => {});
      for (let i = 0; i < 4; i += 1) {
        await page
          .evaluate(() => {
            window.__EMIT_TAURI_EVENT__('durio-edit-history', { action: 'undo' });
          })
          .catch(() => {});
      }
      await waitFrames(2);
    }
    if (await page.locator('section[aria-label="终端抽屉"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click().catch(() => {});
    }
    if (await page.locator('section[aria-label="编辑器分栏"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click().catch(() => {});
    }
    await waitFrames(3);
  }
});

test('Zero WebKit pageerrors, zero console errors, and zero unhandled Tauri IPC calls', async () => {
  const unhandled = await page.evaluate(() => window.__UNHANDLED_COMMANDS__ || []);
  assert.deepEqual(unhandled, [], `Unhandled synthetic Tauri invokes: ${JSON.stringify(unhandled)}`);
  assert.deepEqual(pageErrors, [], `WebKit pageerror(s): ${JSON.stringify(pageErrors)}`);
  assert.deepEqual(consoleErrors, [], `WebKit console error(s): ${JSON.stringify(consoleErrors)}`);
});
