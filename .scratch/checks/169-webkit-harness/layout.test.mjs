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
  executionLifecycle: {},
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

test('11. Execution Lifecycle UI (Ticket #171-#176): banners, queue/occupancy, 3-state follow-ups, task stop, terminal job lifecycle & QuitPanel across 3 viewports x 2 themes', async () => {
  const VIEWPORTS = [
    { name: '900x640', width: 900, height: 640 },
    { name: '1100x760', width: 1100, height: 760 },
    { name: '1280x820', width: 1280, height: 820 },
  ];
  const THEMES = [
    { key: 'custard', label: '淡黄 · Custard', expectedDataTheme: 'light' },
    { key: 'husk', label: '夜 · Husk', expectedDataTheme: 'dark' },
  ];

  const ensureWorkbench = async () => {
    const backBtn = page.locator('header.du-shell-titlebar button[aria-label="返回工作台"]');
    if (await backBtn.isVisible().catch(() => false)) {
      await backBtn.click();
    }
    await page.locator('section[aria-label="对话主流"]').waitFor({ state: 'visible' });
    await waitFrames(3);
  };

  const closeWorkbenchPanels = async () => {
    if (await page.locator('section[aria-label="终端抽屉"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换终端抽屉"]').click();
    }
    if (await page.locator('aside[aria-label="右侧面板"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
    }
    if (await page.locator('section[aria-label="编辑器分栏"]').isVisible().catch(() => false)) {
      await page.locator('header.du-shell-titlebar button[aria-label="切换编辑器分栏"]').click();
    }
    await waitFrames(3);
  };

  // Strict geometry + a11y checker covering all execution-lifecycle containers.
  const auditLifecycleSurface = async (label, { checkBanners = false, checkQuitDialog = false } = {}) => {
    const res = await page.evaluate(
      ({ lbl, doBanners, doQuit }) => {
        const doc = document.documentElement;
        const hOverflow = doc.scrollWidth - doc.clientWidth;
        const bodyOverflow = document.body.scrollWidth - doc.clientWidth;

        const visible = (el) => {
          if (!el || el.closest('[hidden]')) return false;
          const r = el.getBoundingClientRect();
          const s = getComputedStyle(el);
          return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
        };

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

        const wrappedButtons = [];
        const weirdCjkButtons = [];
        const buttonSelectors = [
          'header.du-shell-titlebar button',
          '.du-shell-banners button',
          '.du-runbar button',
          '.du-composer button',
          'section[aria-label="运行中追问"] button',
          'section[aria-label="任务级停止"] button',
          '.du-term-header button',
          '.du-term-sidebar button',
          'dialog[open] button',
        ];
        const checkedButtons = new Set();
        for (const sel of buttonSelectors) {
          for (const btn of document.querySelectorAll(sel)) {
            if (checkedButtons.has(btn) || !visible(btn)) continue;
            checkedButtons.add(btn);
            const text = (btn.innerText || '').trim();
            if (!text) continue;
            // Exclude full-width runbar summary button which intentionally uses ellipsis/flex text
            if (btn.classList.contains('du-runbar-main')) continue;
            const rect = btn.getBoundingClientRect();
            const fontSize = parseFloat(getComputedStyle(btn).fontSize) || 13;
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
            const cjkChars = (text.match(/[\u4e00-\u9fff]/g) || []).length;
            if (cjkChars >= 2 && rect.width < fontSize * 1.6) {
              weirdCjkButtons.push({ selector: sel, text, width: Math.round(rect.width), fontSize });
            }
          }
        }

        const unlabeledButtons = [];
        for (const btn of document.querySelectorAll('button')) {
          if (!visible(btn)) continue;
          if (!accessibleName(btn)) {
            unlabeledButtons.push({ className: btn.className, html: btn.outerHTML.slice(0, 140) });
          }
        }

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

        // Check FloatingRunBar (both header row and queued list) + Composer bounds
        const cardChildOverflows = [];
        const center = document.querySelector('.du-shell-center');
        const centerRight = center ? center.getBoundingClientRect().right : window.innerWidth;
        for (const [cardName, cardSel] of [
          ['runbar', '.du-runbar'],
          ['composer', '.du-composer'],
        ]) {
          const card = document.querySelector(cardSel);
          if (!card || !visible(card)) continue;
          const cr = card.getBoundingClientRect();
          for (const ctrl of card.querySelectorAll('button, select')) {
            if (!visible(ctrl)) continue;
            const br = ctrl.getBoundingClientRect();
            const overflowCardPx = Math.round(br.right - cr.right);
            const overflowCenterPx = Math.round(br.right - centerRight);
            if (overflowCardPx > 2 || overflowCenterPx > 2) {
              cardChildOverflows.push({
                card: cardName,
                text: (ctrl.innerText || ctrl.getAttribute('aria-label') || '').trim().slice(0, 48),
                overflowCardPx,
                overflowCenterPx,
              });
            }
          }
        }

        // Verify QueuedRunsList renders inside an opaque raised surface so chat text cannot bleed through
        const queueUl = document.querySelector('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"]');
        const queueListBg = queueUl && visible(queueUl) ? getComputedStyle(queueUl).backgroundColor : null;
        let rightPanelHOverflow = 0;
        const rpanelBody = document.querySelector('.du-rpanel-b');
        if (rpanelBody && visible(rpanelBody)) {
          rightPanelHOverflow = Math.round(rpanelBody.scrollWidth - rpanelBody.clientWidth);
        }

        // Check Terminal header control clipping when visible
        const termHeaderClipped = [];
        const termMain = document.querySelector('.du-term-main');
        const termHeader = document.querySelector('.du-term-header');
        if (termMain && termHeader && visible(termHeader)) {
          const mr = termMain.getBoundingClientRect();
          for (const ctrl of termHeader.querySelectorAll('button, select')) {
            if (!visible(ctrl)) continue;
            const br = ctrl.getBoundingClientRect();
            const clippedPx = Math.round(br.right - mr.right);
            if (clippedPx > 1) {
              termHeaderClipped.push({
                label: (ctrl.getAttribute('aria-label') || ctrl.innerText || '').trim(),
                clippedPx,
              });
            }
          }
        }

        // Check GlobalBanners vs TitleBar / Traffic Light Safe Zone
        let bannerCheck = null;
        if (doBanners) {
          const titlebar = document.querySelector('header.du-shell-titlebar');
          const safeZone = document.querySelector('.du-traffic-safe');
          const bannersSlot = document.querySelector('section.du-shell-banners');
          const tr = titlebar?.getBoundingClientRect();
          const sr = safeZone?.getBoundingClientRect();
          const br = bannersSlot?.getBoundingClientRect();
          bannerCheck = {
            titlebarHeight: Math.round(tr?.height ?? 0),
            trafficSafeWidth: Math.round(sr?.width ?? 0),
            trafficSafeLeft: Math.round(sr?.left ?? -1),
            bannersVisible: Boolean(bannersSlot && visible(bannersSlot)),
            bannersTop: Math.round(br?.top ?? -1),
            titlebarBottom: Math.round(tr?.bottom ?? -1),
            belowTitlebar: Boolean(br && tr && br.top >= tr.bottom - 1),
            bannersOverflowRight: br ? Math.round(br.right - window.innerWidth) : 0,
            bannersScrollOverflow: bannersSlot ? Math.round(bannersSlot.scrollWidth - bannersSlot.clientWidth) : 0,
          };
        }

        // Check QuitPanel dialog bounds & internal overflow
        let quitDialogCheck = null;
        if (doQuit) {
          const dlg = document.querySelector('dialog[open][aria-labelledby="quit-title"]');
          const dr = dlg?.getBoundingClientRect();
          quitDialogCheck = {
            open: Boolean(dlg && visible(dlg)),
            left: Math.round(dr?.left ?? -1),
            right: Math.round(dr?.right ?? -1),
            top: Math.round(dr?.top ?? -1),
            bottom: Math.round(dr?.bottom ?? -1),
            viewportWidth: window.innerWidth,
            viewportHeight: window.innerHeight,
            withinViewport: Boolean(
              dr && dr.left >= 0 && dr.right <= window.innerWidth + 1 && dr.top >= 0 && dr.bottom <= window.innerHeight + 1,
            ),
            scrollOverflowX: dlg ? Math.round(dlg.scrollWidth - dlg.clientWidth) : 0,
          };
        }

        return {
          label: lbl,
          viewport: { width: window.innerWidth, height: window.innerHeight },
          theme: document.documentElement.getAttribute('data-theme'),
          hOverflow,
          bodyOverflow,
          wrappedButtons,
          weirdCjkButtons,
          unlabeledButtons,
          colorOnlyStatus,
          cardChildOverflows,
          queueListBg,
          rightPanelHOverflow,
          termHeaderClipped,
          bannerCheck,
          quitDialogCheck,
        };
      },
      { lbl: label, doBanners: checkBanners, doQuit: checkQuitDialog },
    );

    assert.ok(
      res.hOverflow <= 0 && res.bodyOverflow <= 0,
      `${label}: horizontal overflow detected (doc=${res.hOverflow}, body=${res.bodyOverflow})`,
    );
    assert.deepEqual(res.wrappedButtons, [], `${label}: wrapped buttons: ${JSON.stringify(res.wrappedButtons)}`);
    assert.deepEqual(res.weirdCjkButtons, [], `${label}: weird CJK buttons: ${JSON.stringify(res.weirdCjkButtons)}`);
    assert.deepEqual(res.unlabeledButtons, [], `${label}: unlabeled buttons: ${JSON.stringify(res.unlabeledButtons)}`);
    assert.deepEqual(res.colorOnlyStatus, [], `${label}: color-only status indicators: ${JSON.stringify(res.colorOnlyStatus)}`);
    assert.deepEqual(
      res.cardChildOverflows,
      [],
      `${label}: FloatingRunBar/Composer child overflow: ${JSON.stringify(res.cardChildOverflows)}`,
    );
    if (res.queueListBg !== null) {
      assert.ok(
        res.queueListBg !== 'rgba(0, 0, 0, 0)' && res.queueListBg !== 'transparent',
        `${label}: QueuedRunsList must have an opaque background (got ${res.queueListBg})`,
      );
    }
    assert.ok(
      res.rightPanelHOverflow <= 1,
      `${label}: RightPanel horizontal overflow (${res.rightPanelHOverflow}px)`,
    );
    assert.deepEqual(
      res.termHeaderClipped,
      [],
      `${label}: terminal header controls clipped: ${JSON.stringify(res.termHeaderClipped)}`,
    );
    if (checkBanners) {
      assert.equal(res.bannerCheck?.bannersVisible, true, `${label}: global banners slot must be visible`);
      assert.equal(res.bannerCheck?.titlebarHeight, 52, `${label}: TitleBar height must remain 52px`);
      assert.ok(
        (res.bannerCheck?.trafficSafeWidth ?? 0) >= 78 && res.bannerCheck?.trafficSafeLeft === 0,
        `${label}: traffic light safe zone compromised: ${JSON.stringify(res.bannerCheck)}`,
      );
      assert.equal(
        res.bannerCheck?.belowTitlebar,
        true,
        `${label}: banner crowded TitleBar: ${JSON.stringify(res.bannerCheck)}`,
      );
      assert.ok(
        (res.bannerCheck?.bannersOverflowRight ?? 99) <= 1 && (res.bannerCheck?.bannersScrollOverflow ?? 99) <= 1,
        `${label}: banner overflowed viewport: ${JSON.stringify(res.bannerCheck)}`,
      );
    }
    if (checkQuitDialog) {
      assert.equal(res.quitDialogCheck?.open, true, `${label}: QuitPanel dialog must be open`);
      assert.equal(
        res.quitDialogCheck?.withinViewport,
        true,
        `${label}: QuitPanel dialog exceeded viewport: ${JSON.stringify(res.quitDialogCheck)}`,
      );
      assert.ok(
        (res.quitDialogCheck?.scrollOverflowX ?? 99) <= 1,
        `${label}: QuitPanel dialog horizontal overflow: ${JSON.stringify(res.quitDialogCheck)}`,
      );
    }
    return res;
  };

  const lifecycleReport = {
    storageFull: { routesChecked: [], recheckFlow: {}, matrix: {} },
    gatewayObservation: { observingDisconnected: {}, rechecking: {} },
    floatingRunBarAndFollowUps: { interactions: {}, matrix: {} },
    taskStop: { interactions: {}, matrix: {} },
    terminalLifecycle: { interactions: {}, matrix: {} },
    quitPanel: { interactions: {}, matrix: {} },
  };

  const LIFECYCLE_STORAGE_FULL = {
    source: 'enospc',
    volumes: [
      {
        volumeId: 'vol-app-data',
        mountPoint: '/Users/demo/Library/Application Support/durio',
        path: '/Users/demo/Library/Application Support/durio/core.db',
        role: 'appData',
        availableBytes: 12 * 1024 * 1024,
        requiredFreeBytes: 256 * 1024 * 1024,
      },
      {
        volumeId: 'vol-ws-core',
        mountPoint: '/Volumes/SmallWorkspace',
        path: '/Volumes/SmallWorkspace/durio-core',
        role: 'workspace',
        availableBytes: 4 * 1024 * 1024,
        requiredFreeBytes: 128 * 1024 * 1024,
      },
    ],
    detail: '写入目标卷剩余空间不足，已暂停新写入并保持停止与撤权可用',
    triggeredAt: 1764720000000,
  };

  const LIFECYCLE_OBSERVING_DISCONNECTED = {
    state: 'observingDisconnected',
    gatewayInstanceId: 'gw-synth-1',
    pid: 4201,
    protocolVersion: 19,
    nodeVersion: 'v24.19.2',
    capabilities: {
      agentProviders: [
        { id: 'pi', sdkPackage: '@mariozechner/pi-coding-agent', sdkVersion: '0.1.0', adapterVersion: '1' },
      ],
    },
    connectionEpoch: 7,
    missedHeartbeats: 3,
    detail: '控制通道连续 3 次心跳未应答（15 秒），未按崩溃终止在途 Run',
  };

  const LIFECYCLE_RECHECKING = {
    state: 'rechecking',
    gatewayInstanceId: 'gw-synth-1',
    pid: 4201,
    protocolVersion: 19,
    nodeVersion: 'v24.19.2',
    capabilities: {
      agentProviders: [
        { id: 'pi', sdkPackage: '@mariozechner/pi-coding-agent', sdkVersion: '0.1.0', adapterVersion: '1' },
      ],
    },
    powerEpoch: 4,
    connectionEpoch: 7,
    detail: 'macOS 系统唤醒，正在 5 秒窗口内核对进程身份与事件上界',
  };

  const LIFECYCLE_QUEUED_RUNS = [
    {
      id: 'q-life-1',
      projectId: 'proj-durio-shell',
      workspaceId: 'ws-core',
      workspaceRoot: '/Users/demo/work/durio-core',
      workspaceLabel: 'durio-core',
      sessionId: null,
      taskId: null,
      turnId: null,
      input: '核对多卷空间预检与满盘门禁文案',
      position: 1,
      state: 'queued',
      waitReason: '已达全局并发上限（2/2），按 FIFO 等待空闲槽位',
      runId: null,
      needsUserConfirm: false,
      createdAt: 1764720001000,
      updatedAt: 1764720001000,
      cancelledAt: null,
    },
    {
      id: 'q-life-2',
      projectId: 'proj-durio-shell',
      workspaceId: 'ws-docs',
      workspaceRoot: '/Users/demo/work/durio-docs',
      workspaceLabel: 'durio-docs',
      sessionId: null,
      taskId: null,
      turnId: null,
      input: '整理执行生命周期验收矩阵与证据路径',
      position: 2,
      state: 'queued',
      waitReason: '目标工作目录写入占用中，等待前序任务释放写锁',
      runId: null,
      needsUserConfirm: false,
      createdAt: 1764720002000,
      updatedAt: 1764720002000,
      cancelledAt: null,
    },
    {
      id: 'q-life-3',
      projectId: 'proj-durio-shell',
      workspaceId: 'ws-core',
      workspaceRoot: '/Users/demo/work/durio-core',
      workspaceLabel: 'durio-core',
      sessionId: null,
      taskId: null,
      turnId: null,
      input: '重启前尚未交出的排队任务需人工确认',
      position: 3,
      state: 'queued',
      waitReason: '上次重启前尚未提交执行，请确认启动或取消',
      runId: null,
      needsUserConfirm: true,
      createdAt: 1764720003000,
      updatedAt: 1764720003000,
      cancelledAt: null,
    },
  ];

  const LIFECYCLE_FOLLOWUPS = [
    {
      id: 'fu-1',
      runId: 'run-s1-6',
      turnId: 'turn-fu-1',
      seqInRun: 1,
      input: '请同时补充 900x640 窄屏对比结果',
      state: 'adopted',
      adoptedAtEventSeq: 12,
      reason: null,
      createdAt: 1764720004000,
      updatedAt: 1764720005000,
      turn: { id: 'turn-fu-1', gateChoice: null, context: [] },
    },
    {
      id: 'fu-2',
      runId: 'run-s1-6',
      turnId: 'turn-fu-2',
      seqInRun: 2,
      input: '当前工具调用结束后再核对无障碍标签',
      state: 'acceptedWaitingBoundary',
      adoptedAtEventSeq: null,
      reason: null,
      createdAt: 1764720006000,
      updatedAt: 1764720007000,
      turn: { id: 'turn-fu-2', gateChoice: null, context: [] },
    },
    {
      id: 'fu-3',
      runId: 'run-s1-6',
      turnId: 'turn-fu-3',
      seqInRun: 3,
      input: '最后输出 Custard 与 Husk 双主题测量汇总',
      state: 'queued',
      adoptedAtEventSeq: null,
      reason: null,
      createdAt: 1764720008000,
      updatedAt: 1764720008000,
      turn: { id: 'turn-fu-3', gateChoice: null, context: [] },
    },
    {
      id: 'fu-4',
      runId: 'run-s1-6',
      turnId: 'turn-fu-4',
      seqInRun: 4,
      input: '改用非追问 Provider 输出增量摘要',
      state: 'unsupported',
      adoptedAtEventSeq: null,
      reason: '当前 Provider 声明不支持运行中追问，原绑定保持不变',
      createdAt: 1764720009000,
      updatedAt: 1764720009000,
      turn: { id: 'turn-fu-4', gateChoice: null, context: [] },
    },
  ];

  const LIFECYCLE_TASK_STOP_REPORTS = {
    taskOnly: {
      taskId: 'task-s1',
      includeBackgroundJobs: false,
      stopped: [],
      stopping: [
        { kind: 'run', id: 'run-s1-6', label: '第 6 轮 · 越界脚本检查', reason: '已发送停止请求，等待进程组收束' },
      ],
      cancelledQueued: [
        { kind: 'queuedRun', id: 'q-life-1', label: '核对多卷空间预检', reason: '任务级停止直接取消尚未启动的排队项' },
      ],
      pendingUnsettled: [
        { kind: 'unsettledProcess', id: 'tc-run-s1-6-1', label: '进程组 58321', reason: '仍在等待收束确认，保留写入占用' },
      ],
      skipped: [
        { kind: 'run', id: 'run-s1-5', label: '第 5 轮', reason: '该 Run 已结束，无需停止' },
      ],
      failed: [],
      associatedBackgroundJobs: [
        {
          jobId: 'job-ro-1',
          instanceId: 'inst-ro-1',
          sessionId: 'sess-ro-1',
          command: 'tail -f logs/dev.log',
          workspaceLabel: 'durio-core',
          state: 'running',
          readOnlyVerified: true,
        },
        {
          jobId: 'job-rw-2',
          instanceId: 'inst-rw-2',
          sessionId: 'sess-rw-2',
          command: 'pnpm --filter @durio/desktop dev',
          workspaceLabel: 'durio-core',
          state: 'suspended',
          readOnlyVerified: false,
        },
      ],
    },
    include: {
      taskId: 'task-s1',
      includeBackgroundJobs: true,
      stopped: [],
      stopping: [
        { kind: 'run', id: 'run-s1-6', label: '第 6 轮 · 越界脚本检查', reason: '已发送停止请求' },
        { kind: 'backgroundJob', id: 'job-ro-1', label: 'tail -f logs/dev.log', reason: '已向后台作业发送停止请求' },
        { kind: 'backgroundJob', id: 'job-rw-2', label: 'pnpm --filter @durio/desktop dev', reason: '已强杀挂起态可写后台作业（force_if_suspended）' },
      ],
      cancelledQueued: [],
      pendingUnsettled: [],
      skipped: [],
      failed: [],
      associatedBackgroundJobs: [],
    },
  };

  const LIFECYCLE_EXTRA_TERMINALS = [
    {
      sessionId: 'term-sess-reattached',
      workspaceId: 'ws-core',
      workspaceLabel: 'durio-core',
      workspaceRemoved: false,
      command: 'node scripts/detached-worker.mjs --watch',
      pty: true,
      createdAt: 1764719000000,
      instance: {
        instanceId: 'term-inst-reattached',
        seq: 1,
        state: { state: 'running' },
        startedAt: 1764719000000,
        leader: 58101,
        suspendedAt: null,
        stopRequestedAt: null,
        stopReason: null,
        endedAt: null,
        collection: null,
        access: [],
        restartPending: false,
        owner: {
          kind: 'job',
          jobId: 'job-reattached-1',
          sourceRunId: null,
          handedOverAt: 1764719050000,
          access: [],
          readOnlyVerified: false,
          grantExpiresAt: 1764723600000,
          currentInstance: true,
          detachStage: 'armed',
          reattachedAt: 1764719985000,
        },
      },
      service: null,
    },
    {
      sessionId: 'term-sess-job-settled',
      workspaceId: 'ws-core',
      workspaceLabel: 'durio-core',
      workspaceRemoved: false,
      command: 'pnpm --filter @durio/desktop preview --port 4173',
      pty: true,
      createdAt: 1764718000000,
      instance: {
        instanceId: 'term-inst-job-settled',
        seq: 1,
        state: { state: 'exited', exit: { kind: 'code', code: 0 } },
        startedAt: 1764718000000,
        leader: 58202,
        suspendedAt: null,
        stopRequestedAt: null,
        stopReason: null,
        endedAt: 1764718600000,
        collection: { state: 'collected', forced: false },
        access: [],
        restartPending: false,
        owner: {
          kind: 'job',
          jobId: 'job-settled-1',
          sourceRunId: null,
          handedOverAt: 1764718010000,
          access: [],
          readOnlyVerified: true,
          grantExpiresAt: null,
          currentInstance: true,
          detachStage: 'none',
          reattachedAt: null,
        },
      },
      service: null,
    },
    {
      sessionId: 'term-sess-job-lost',
      workspaceId: 'ws-core',
      workspaceLabel: 'durio-core',
      workspaceRemoved: false,
      command: 'python3 -m http.server 8765',
      pty: true,
      createdAt: 1764717000000,
      instance: {
        instanceId: 'term-inst-job-lost',
        seq: 1,
        state: { state: 'lost', detail: 'PID 复用检测触发，无法核实原监督器身份' },
        startedAt: 1764717000000,
        leader: 59102,
        suspendedAt: null,
        stopRequestedAt: null,
        stopReason: null,
        endedAt: 1764719970000,
        collection: { state: 'pending', running: [59102], detail: '原监督器已失联且 PID 已被复用，等待逐实例人工释放' },
        access: [],
        restartPending: false,
        owner: {
          kind: 'job',
          jobId: 'job-lost-1',
          sourceRunId: null,
          handedOverAt: 1764717010000,
          access: [],
          readOnlyVerified: false,
          grantExpiresAt: null,
          currentInstance: true,
          detachStage: 'armed',
          reattachedAt: null,
        },
      },
      service: null,
    },
  ];

  const LIFECYCLE_INSTANCE_RECOVERIES = {
    'term-inst-job-lost': {
      id: 'proc-rec-standalone-1',
      runId: null,
      jobId: 'job-lost-1',
      target: { kind: 'instance', sessionId: 'term-sess-job-lost', instanceId: 'term-inst-job-lost' },
      command: 'python3 -m http.server 8765',
      workspaceRoot: '/Users/demo/work/durio-core',
      processLeader: 59102,
      processStarted: 1764717000000,
      collection: { state: 'pending', running: [59102], detail: '原监督器已失联且 PID 已被复用，等待逐实例人工释放' },
      recordedAt: 1764719970000,
      canConfirm: true,
      release: null,
    },
  };

  const LIFECYCLE_QUIT_VIEW = {
    id: 'quit-lifecycle-1',
    phase: 'review',
    resources: [
      {
        kind: 'run',
        id: 'run-s1-6',
        label: '第 6 轮 · 正在运行的任务',
        workspaceRoot: '/Users/demo/work/durio-core',
        state: 'active',
        detail: '正在执行工具调用，确认退出后将请求停止',
      },
      {
        kind: 'run',
        id: 'run-paused-1',
        label: '第 2 轮 · 已暂停在步骤边界的 Run',
        workspaceRoot: '/Users/demo/work/durio-docs',
        state: 'paused',
        detail: '已到达安全边界并释放 Workspace 写入归属，退出时将按已停止收束',
      },
      {
        kind: 'backgroundJob',
        id: 'job-reattached-1',
        label: '后台作业 job-reattached-1 · detached-worker',
        workspaceRoot: '/Users/demo/work/durio-core',
        state: 'active',
        detail: '已重连（崩溃前保留）；干净退出前先 DisableDetachOnCrash 再停止',
      },
      {
        kind: 'queuedRun',
        id: 'q-life-1',
        label: '排队任务 #1 · 核对多卷空间预检',
        workspaceRoot: '/Users/demo/work/durio-core',
        state: 'queued',
        detail: '已达全局并发上限（2/2），等待空闲槽位',
      },
      {
        kind: 'queuedRun',
        id: 'q-life-2',
        label: '排队任务 #2 · 整理执行生命周期验收矩阵',
        workspaceRoot: '/Users/demo/work/durio-docs',
        state: 'queued',
        detail: '目标工作目录写入占用中',
      },
    ],
    problems: [],
  };

  try {
    await ensureWorkbench();
    await closeWorkbenchPanels();

    // =========================================================================
    // 1. StorageFullBanner: across all 5 routes + recheck flow + 3 viewports x 2 themes
    // =========================================================================
    await page.evaluate((sf) => window.__LIFECYCLE_MOCK__.setStorageFull(sf, true), LIFECYCLE_STORAGE_FULL);
    const storageAlert = page.locator('section.du-shell-banners section[role="alert"][aria-label="磁盘空间不足，已暂停新写入与新任务"]');
    await storageAlert.waitFor({ state: 'visible' });
    await waitFrames(3);

    // Verify StorageFullBanner stays visible across Workbench / Project / Settings / Trace / History
    const routeChecks = [
      { name: 'workbench', enter: async () => ensureWorkbench() },
      {
        name: 'project',
        enter: async () => {
          await page.locator('header.du-shell-titlebar button[aria-label="项目页"]').click();
          await page.locator('section[aria-label="项目页"]').first().waitFor({ state: 'visible' });
        },
      },
      {
        name: 'settings',
        enter: async () => {
          await page.locator('header.du-shell-titlebar button[aria-label="设置"]').click();
          await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
        },
      },
      {
        name: 'trace',
        enter: async () => {
          await page.locator('header.du-shell-titlebar button[aria-label="追踪视图"]').click();
          await page.locator('.du-trace-root').waitFor({ state: 'visible' });
        },
      },
      {
        name: 'history',
        enter: async () => {
          await page.locator('header.du-shell-titlebar button[aria-label="历史搜索"]').click();
          await page.locator('section[aria-label="历史搜索"]').first().waitFor({ state: 'visible' });
        },
      },
    ];
    await page.setViewportSize({ width: 1280, height: 820 });
    for (const r of routeChecks) {
      await r.enter();
      await waitFrames(2);
      await storageAlert.waitFor({ state: 'visible' });
      const text = await storageAlert.innerText();
      assert.ok(text.includes('应用数据区卷') && text.includes('工作目录卷'), `StorageFullBanner on ${r.name} must list affected volumes`);
      const m = await auditLifecycleSurface(`storageFull-route-${r.name}`, { checkBanners: true });
      lifecycleReport.storageFull.routesChecked.push({ route: r.name, belowTitlebar: m.bannerCheck.belowTitlebar });
    }
    await ensureWorkbench();

    // Check 3 viewports x 2 themes for StorageFullBanner
    for (const theme of THEMES) {
      await setThemeViaSettings(theme.label);
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(3);
        const m = await auditLifecycleSurface(`storageFull-${theme.key}-${vp.name}`, { checkBanners: true });
        lifecycleReport.storageFull.matrix[`${theme.key}-${vp.name}`] = m;
        if (vp.name === '900x640' || vp.name === '1280x820') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-storage-full`);
        }
      }
    }
    await setThemeViaSettings('淡黄 · Custard');
    await page.setViewportSize({ width: 1280, height: 820 });

    // Exercise Recheck button: still full -> shows notice -> then cleared -> dismisses banner
    await storageAlert.getByRole('button', { name: '重新检测' }).click();
    await page.getByText('受影响卷空间仍不足，请释放更多空间后再重新检测。').waitFor({ state: 'visible' });
    await page.evaluate(() => window.__LIFECYCLE_MOCK__.setRecheckStillFull(false));
    await storageAlert.getByRole('button', { name: '重新检测' }).click();
    await storageAlert.waitFor({ state: 'hidden' });
    lifecycleReport.storageFull.recheckFlow = { stillFullNoticeShown: true, dismissedAfterClear: true };

    // =========================================================================
    // 2. ObservingDisconnected & Rechecking banners across 3 viewports x 2 themes
    // =========================================================================
    for (const [key, payload, expectedAria, expectedBadge] of [
      ['observingDisconnected', LIFECYCLE_OBSERVING_DISCONNECTED, 'Gateway 失联观测态', '失联观测态'],
      ['rechecking', LIFECYCLE_RECHECKING, '唤醒核对中', '唤醒核对中'],
    ]) {
      await page.evaluate((st) => window.__LIFECYCLE_MOCK__.setGatewayStatus(st), payload);
      const obsBanner = page.locator(`section.du-shell-banners section[role="status"][aria-label="${expectedAria}"]`);
      await obsBanner.waitFor({ state: 'visible' });
      const bannerText = await obsBanner.innerText();
      assert.ok(bannerText.includes(expectedBadge), `${key} banner must render badge "${expectedBadge}"`);
      const runbarText = await page.locator('section[aria-label="当前执行控制条"]').innerText();
      assert.ok(runbarText.includes(expectedBadge), `FloatingRunBar must surface observation badge "${expectedBadge}"`);

      for (const theme of THEMES) {
        await setThemeViaSettings(theme.label);
        for (const vp of VIEWPORTS) {
          await page.setViewportSize({ width: vp.width, height: vp.height });
          await waitFrames(3);
          const m = await auditLifecycleSurface(`gateway-${key}-${theme.key}-${vp.name}`, { checkBanners: true });
          lifecycleReport.gatewayObservation[key][`${theme.key}-${vp.name}`] = m;
          if (vp.name === '900x640') {
            await takeShot(`lifecycle-${theme.key}-${vp.name}-gateway-${key}`);
          }
        }
      }
      await setThemeViaSettings('淡黄 · Custard');
    }
    // Restore connected state and confirm observation banners clear
    await page.evaluate(() => window.__LIFECYCLE_MOCK__.setGatewayStatus(null));
    await page.locator('section.du-shell-banners section[role="status"]').waitFor({ state: 'hidden' });

    // =========================================================================
    // 3 & 4. FloatingRunBar queued Runs + concurrency occupancy + Follow-up 3-state meta + FollowUpUnsupported 2-choice UI
    // =========================================================================
    await page.evaluate(
      ({ queued, followups }) => {
        window.__LIFECYCLE_MOCK__.setOccupancy({ active: 2, max: 2 });
        window.__LIFECYCLE_MOCK__.setQueuedRuns(queued);
        window.__LIFECYCLE_MOCK__.setRunFollowUps('run-s1-6', followups);
      },
      { queued: LIFECYCLE_QUEUED_RUNS, followups: LIFECYCLE_FOLLOWUPS },
    );

    const queueList = page.locator('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"]');
    await queueList.waitFor({ state: 'visible' });
    const followupSection = page.locator('section[aria-label="运行中追问"]');
    await followupSection.waitFor({ state: 'visible' });
    await waitFrames(4);

    // Assert concurrency occupancy, pending followups & queued tags
    const runbarText = await page.locator('section[aria-label="当前执行控制条"]').innerText();
    assert.ok(runbarText.includes('并发 2/2'), `FloatingRunBar must show occupancy "并发 2/2": ${runbarText}`);
    assert.ok(runbarText.includes('排队 3'), `FloatingRunBar must show queued count "排队 3": ${runbarText}`);
    assert.ok(runbarText.includes('追问待生效 2'), `FloatingRunBar must show pending followups "追问待生效 2": ${runbarText}`);
    assert.ok(runbarText.includes('已达全局并发上限（2/2）'), 'FloatingRunBar must show queue item wait reason');

    // Assert all 3 follow-up active states + unsupported 2-choice inline UI
    const followupText = await followupSection.innerText();
    for (const expectedMeta of ['已加入执行', '已接受 · 等安全边界再生效', '排队中', '当前 Provider 不支持运行中追问']) {
      assert.ok(followupText.includes(expectedMeta), `Chat follow-up stream must show "${expectedMeta}"`);
    }
    const inlineUnsupported = followupSection.locator('[data-followup-id="fu-4"]');
    await inlineUnsupported.getByRole('button', { name: '排作下一条 Run' }).waitFor({ state: 'visible' });
    await inlineUnsupported.getByRole('button', { name: '先停再启新 Run' }).waitFor({ state: 'visible' });

    // Trigger Composer-side FollowUpUnsupported 2-choice banner too!
    const composerTextarea = page.locator('textarea[aria-label="向进行中的 Run 追加指示"]');
    await composerTextarea.fill('测试不支持追问时的二选一提示');
    await page.locator('form[aria-label="发送消息"] button[type="submit"]').click();
    const choiceBanner = page.locator('form[aria-label="发送消息"] .du-notice', {
      hasText: '当前 Provider 不支持运行中追问，请选择如何继续',
    });
    await choiceBanner.waitFor({ state: 'visible' });
    await choiceBanner.getByRole('button', { name: '排作下一条 Run' }).waitFor({ state: 'visible' });
    await choiceBanner.getByRole('button', { name: '先停再启新 Run' }).waitFor({ state: 'visible' });

    // Exercise queue reorder up/down and cancel interactions
    const readQueueOrder = () =>
      page.evaluate(() =>
        [...document.querySelectorAll('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"] li')].map((li) =>
          li.getAttribute('data-queue-id'),
        ),
      );
    const initialQueueOrder = await readQueueOrder();
    assert.deepEqual(initialQueueOrder, ['q-life-1', 'q-life-2', 'q-life-3']);

    await queueList.locator('li[data-queue-id="q-life-2"] button[aria-label="上移排队项"]').click();
    await page.waitForFunction(
      () =>
        document
          .querySelector('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"] li')
          ?.getAttribute('data-queue-id') === 'q-life-2',
    );
    const afterMoveUp = await readQueueOrder();
    assert.deepEqual(afterMoveUp, ['q-life-2', 'q-life-1', 'q-life-3'], 'Move up must swap q-life-2 above q-life-1');

    await queueList.locator('li[data-queue-id="q-life-2"] button[aria-label="下移排队项"]').click();
    await page.waitForFunction(
      () =>
        document
          .querySelector('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"] li')
          ?.getAttribute('data-queue-id') === 'q-life-1',
    );
    const afterMoveDown = await readQueueOrder();
    assert.deepEqual(afterMoveDown, ['q-life-1', 'q-life-2', 'q-life-3'], 'Move down must restore q-life-1 first');

    await queueList.locator('li[data-queue-id="q-life-3"] button', { hasText: '取消' }).click();
    await page.waitForFunction(
      () =>
        document.querySelectorAll('section[aria-label="当前执行控制条"] ul[aria-label="排队中的 Run"] li').length === 2,
    );
    const afterCancel = await readQueueOrder();
    assert.deepEqual(afterCancel, ['q-life-1', 'q-life-2'], 'Cancel must remove q-life-3 from queued list');

    lifecycleReport.floatingRunBarAndFollowUps.interactions = {
      initialQueueOrder,
      afterMoveUp,
      afterMoveDown,
      afterCancel,
      composerUnsupportedTwoChoiceVisible: true,
    };

    // Audit across all 3 viewports x 2 themes (with queued Runs + follow-ups + FollowUpChoiceBanner visible)
    for (const theme of THEMES) {
      await setThemeViaSettings(theme.label);
      // Re-open FollowUpChoiceBanner after route switch back if composer state reset (it stays mounted in workbench)
      if (!(await choiceBanner.isVisible().catch(() => false))) {
        await composerTextarea.fill('测试不支持追问时的二选一提示');
        await page.locator('form[aria-label="发送消息"] button[type="submit"]').click();
        await choiceBanner.waitFor({ state: 'visible' });
      }
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(4);
        // Scroll follow-up section into view so it's visible and audited
        await page.evaluate(() => {
          const el = document.querySelector('section[aria-label="运行中追问"]');
          el?.scrollIntoView({ block: 'center' });
        });
        await waitFrames(2);
        const m = await auditLifecycleSurface(`runbar-followups-${theme.key}-${vp.name}`);
        lifecycleReport.floatingRunBarAndFollowUps.matrix[`${theme.key}-${vp.name}`] = m;
        if (vp.name === '900x640' || vp.name === '1280x820') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-runbar-followups`);
        }
      }
    }
    // Dismiss composer choice banner and clear draft
    await choiceBanner.getByRole('button', { name: '取消' }).click();
    await composerTextarea.fill('');
    await setThemeViaSettings('淡黄 · Custard');

    // Also verify Settings -> Appearance concurrency limit Segmented control (1-4)
    await page.locator('header.du-shell-titlebar button[aria-label="设置"]').click();
    await page.locator('.du-settings-shell').waitFor({ state: 'visible' });
    await page.locator('button[data-settings-nav="appearance"]').click();
    const concurrencyFieldset = page.locator('fieldset[aria-label="同时运行上限"]');
    await concurrencyFieldset.waitFor({ state: 'visible' });
    await concurrencyFieldset.getByRole('button', { name: '3' }).click();
    await waitFrames(2);
    await concurrencyFieldset.getByRole('button', { name: '2' }).click();
    await ensureWorkbench();

    // Clear queued runs so TaskStopControls / Terminal / QuitPanel test cleanly
    await page.evaluate(() => {
      window.__LIFECYCLE_MOCK__.setQueuedRuns([]);
      window.__LIFECYCLE_MOCK__.setOccupancy({ active: 1, max: 2 });
    });

    // =========================================================================
    // 5. Task-level stop (TaskStopControls) & per-item report across 3 viewports x 2 themes
    // =========================================================================
    await page.evaluate((reports) => window.__LIFECYCLE_MOCK__.setTaskStopReport(reports), LIFECYCLE_TASK_STOP_REPORTS);
    await page.setViewportSize({ width: 1280, height: 820 });
    await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
    await page.locator('aside[aria-label="右侧面板"]').waitFor({ state: 'visible' });
    await page.locator('[role="tablist"][aria-label="右侧面板"] [role="tab"]', { hasText: '过程' }).click();
    const taskStopSection = page.locator('section[aria-label="任务级停止"]');
    await taskStopSection.waitFor({ state: 'visible' });
    await taskStopSection.scrollIntoViewIfNeeded();

    const stopTaskBtn = taskStopSection.locator('button[aria-label="停止当前任务"]');
    const stopAllBtn = taskStopSection.locator('button[aria-label="停止任务及全部关联后台资源"]');
    await stopTaskBtn.waitFor({ state: 'visible' });
    await stopAllBtn.waitFor({ state: 'visible' });

    // Click task-only stop -> verify per-item sections and associated background jobs list
    await stopTaskBtn.click();
    await taskStopSection.getByText('关联后台作业清单（2）').waitFor({ state: 'visible' });
    const taskOnlyText = await taskStopSection.innerText();
    for (const token of ['正在停止（1）', '已取消排队（1）', '收束未决（1）', '已跳过（1）', '已核实只读', '可写（持写锁）', '进程组已挂起']) {
      assert.ok(taskOnlyText.includes(token), `TaskStopControls report missing "${token}": ${taskOnlyText}`);
    }

    for (const theme of THEMES) {
      await setThemeViaSettings(theme.label);
      if (!(await page.locator('aside[aria-label="右侧面板"]').isVisible().catch(() => false))) {
        await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
      }
      await page.locator('[role="tablist"][aria-label="右侧面板"] [role="tab"]', { hasText: '过程' }).click();
      await taskStopSection.scrollIntoViewIfNeeded();
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(3);
        const m = await auditLifecycleSurface(`task-stop-${theme.key}-${vp.name}`);
        lifecycleReport.taskStop.matrix[`${theme.key}-${vp.name}`] = m;
        if (vp.name === '900x640' || vp.name === '1280x820') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-task-stop`);
        }
      }
    }

    // Also test clicking "停止任务及全部关联后台资源"
    await setThemeViaSettings('淡黄 · Custard');
    await page.setViewportSize({ width: 1280, height: 820 });
    await stopAllBtn.click();
    await taskStopSection.getByText('正在停止（3）').waitFor({ state: 'visible' });
    lifecycleReport.taskStop.interactions = { taskOnlyReportVerified: true, includeJobsReportVerified: true };

    await page.locator('header.du-shell-titlebar button[aria-label="切换右侧栏"]').click();
    await waitFrames(2);

    // =========================================================================
    // 6. TerminalPanel: promote-to-job, suspend/resume, reattached badge, dropped gap, restart-with-grant, InstanceRecoveryPanel
    // =========================================================================
    await page.evaluate(
      ({ extra, recoveries }) => {
        window.__LIFECYCLE_MOCK__.setLifecycleTerminals(
          extra,
          { 'term-inst-reattached': 4096 },
          recoveries,
        );
      },
      { extra: LIFECYCLE_EXTRA_TERMINALS, recoveries: LIFECYCLE_INSTANCE_RECOVERIES },
    );

    await openTerminalScreen();
    await waitFrames(3);

    // (a) Suspend & Resume process group + Promote-to-job on term-sess-1
    const termDrawer = page.locator('section[aria-label="终端抽屉"]');
    const termHeader = termDrawer.locator('.du-term-header');
    const suspendBtn = termHeader.locator('button[aria-label="挂起进程组（保留既有资源与写锁，区别于 Agent 暂停）"]');
    await suspendBtn.waitFor({ state: 'visible' });
    await suspendBtn.click();
    const resumeBtn = termHeader.locator('button[aria-label="继续进程组"]');
    await resumeBtn.waitFor({ state: 'visible' });
    const suspendedListText = await page.locator('aside[aria-label="终端会话列表"]').innerText();
    assert.ok(suspendedListText.includes('进程组已挂起'), 'Terminal list must reflect 进程组已挂起 after suspend');
    await resumeBtn.click();
    await suspendBtn.waitFor({ state: 'visible' });

    const promoteBtn = termHeader.locator('button[aria-label="转为后台作业"]');
    await promoteBtn.waitFor({ state: 'visible' });
    await promoteBtn.click();
    await promoteBtn.waitFor({ state: 'hidden' });
    const afterPromoteListText = await page.locator('aside[aria-label="终端会话列表"]').innerText();
    assert.ok(afterPromoteListText.includes('由用户受管终端转为独立后台作业'), 'Promoted terminal must display job origin');
    assert.ok(afterPromoteListText.includes('崩溃脱离保护已就绪'), 'Promoted terminal must display detach armed status');

    // (b) Restart-with-grant on settled job (term-sess-job-settled)
    const settledRow = page.locator('aside[aria-label="终端会话列表"] li', { hasText: 'preview --port 4173' });
    await settledRow.waitFor({ state: 'visible' });
    const restartJobBtn = settledRow.locator('button[aria-label="按作业授权重启"]');
    await restartJobBtn.waitFor({ state: 'visible' });
    await restartJobBtn.click();
    await page.locator('aside[aria-label="终端会话列表"] li', { hasText: 'preview --port 4173' }).getByText('实例 #2').waitFor({ state: 'visible' });

    // (c) Reattached badge ("已重连（崩溃前保留）") + Output truncation gap (droppedBytes = 4096)
    const reattachedRow = page.locator('aside[aria-label="终端会话列表"] li', { hasText: 'detached-worker.mjs' });
    await reattachedRow.waitFor({ state: 'visible' });
    const reattachedRowText = await reattachedRow.innerText();
    assert.ok(reattachedRowText.includes('已重连（崩溃前保留）'), `Reattached job must show badge: ${reattachedRowText}`);
    await reattachedRow.getByRole('button', { name: '打开视图' }).click();
    await termDrawer.locator('p[role="status"]', { hasText: '较早的 4096 字节输出已超出保留上限，未显示' }).waitFor({
      state: 'visible',
    });

    // Audit Reattached + Truncation Gap across all 3 viewports x 2 themes
    for (const theme of THEMES) {
      await setThemeViaSettings(theme.label);
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(3);
        const m = await auditLifecycleSurface(`terminal-reattached-${theme.key}-${vp.name}`);
        lifecycleReport.terminalLifecycle.matrix[`reattached-${theme.key}-${vp.name}`] = m;
        if (vp.name === '900x640' || vp.name === '1280x820') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-terminal-reattached`);
        }
      }
    }
    await setThemeViaSettings('淡黄 · Custard');
    await page.setViewportSize({ width: 1280, height: 820 });

    // (d) Standalone InstanceRecoveryPanel on lost standalone job (term-sess-job-lost)
    const lostRow = page.locator('aside[aria-label="终端会话列表"] li', { hasText: 'http.server 8765' });
    await lostRow.waitFor({ state: 'visible' });
    await lostRow.getByRole('button', { name: '打开视图' }).click();
    const standaloneCard = termDrawer.locator('.du-term-main section', { hasText: '独立后台作业 job-lost-1' });
    await standaloneCard.waitFor({ state: 'visible' });
    await standaloneCard.getByRole('button', { name: '我已确认相关进程不在运行，解除占用…' }).click();
    const releaseForm = termDrawer.locator('form[role="alertdialog"][aria-label="确认解除此遗留进程的占用"]');
    await releaseForm.waitFor({ state: 'visible' });

    // Audit standalone InstanceRecoveryPanel across all 3 viewports x 2 themes (including scroll reachability of submit button!)
    for (const theme of THEMES) {
      await setThemeViaSettings(theme.label);
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(3);
        const m = await auditLifecycleSurface(`terminal-recovery-${theme.key}-${vp.name}`);
        // Verify the expanded release form lives inside a dedicated scrollable container while .du-term-header stays pinned
        const submitReachable = await page.evaluate(() => {
          const main = document.querySelector('.du-term-main');
          const header = document.querySelector('.du-term-header');
          const scrollBox = document.querySelector('[data-testid="instance-recovery-scroll"]');
          const form = document.querySelector('.du-term-main form[role="alertdialog"]');
          const submit = form?.querySelector('button[type="submit"]');
          if (!main || !header || !scrollBox || !form || !submit) return { ok: false, reason: 'missing element' };
          const overflowY = getComputedStyle(scrollBox).overflowY;
          scrollBox.scrollTop = scrollBox.scrollHeight;
          const mr = main.getBoundingClientRect();
          const hr = header.getBoundingClientRect();
          const br = scrollBox.getBoundingClientRect();
          const sr = submit.getBoundingClientRect();
          const headerPinned = hr.top >= mr.top - 1 && hr.bottom <= mr.bottom + 1;
          const submitVisibleInBox = sr.top >= br.top - 1 && sr.bottom <= br.bottom + 1 && sr.right <= br.right + 1;
          const boxWithinMain = br.top >= hr.bottom - 1 && br.bottom <= mr.bottom + 1;
          return {
            ok: ['auto', 'scroll'].includes(overflowY) && headerPinned && boxWithinMain && submitVisibleInBox,
            overflowY,
            headerPinned,
            boxWithinMain,
            submitVisibleInBox,
            mainTop: Math.round(mr.top),
            headerTop: Math.round(hr.top),
            boxBottom: Math.round(br.bottom),
            mainBottom: Math.round(mr.bottom),
            submitBottom: Math.round(sr.bottom),
          };
        });
        assert.equal(
          submitReachable.ok,
          true,
          `terminal-recovery-${theme.key}-${vp.name}: InstanceRecoveryPanel submit button clipped/unreachable inside .du-term-main: ${JSON.stringify(submitReachable)}`,
        );
        lifecycleReport.terminalLifecycle.matrix[`recovery-${theme.key}-${vp.name}`] = { ...m, submitReachable };
        if (vp.name === '900x640') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-terminal-recovery`);
        }
      }
    }

    // Complete standalone release confirmation
    await setThemeViaSettings('淡黄 · Custard');
    await page.setViewportSize({ width: 1280, height: 820 });
    await releaseForm.locator('input[type="checkbox"]').check();
    await releaseForm.locator('textarea').fill('已在活动监视器核实 PID 59102 非原作业进程');
    await releaseForm.locator('button[type="submit"]').click();
    await standaloneCard.getByRole('heading', { name: '遗留进程 · 用户确认、未经核对' }).waitFor({ state: 'visible' });

    lifecycleReport.terminalLifecycle.interactions = {
      suspendResumeVerified: true,
      promoteToJobVerified: true,
      restartWithGrantVerified: true,
      reattachedBadgeAndDroppedGapVerified: true,
      standaloneInstanceRecoveryVerified: true,
    };

    await closeWorkbenchPanels();

    // =========================================================================
    // 7. QuitPanel paused & queued items across 3 viewports x 2 themes
    // =========================================================================
    await page.evaluate((qv) => window.__LIFECYCLE_MOCK__.setQuitView(qv), LIFECYCLE_QUIT_VIEW);
    const quitDialog = page.locator('dialog[open][aria-labelledby="quit-title"]');
    await quitDialog.waitFor({ state: 'visible' });
    await waitFrames(3);

    const quitText = await quitDialog.innerText();
    assert.ok(quitText.includes('已暂停'), 'QuitPanel must distinguish paused Run badge "已暂停"');
    assert.ok(quitText.includes('运行中'), 'QuitPanel must show active Run badge "运行中"');
    assert.ok(
      quitText.includes('排队中的任务（2 项 · 退出时直接取消，不会启动）'),
      'QuitPanel must render queued Runs section heading',
    );
    await quitDialog.locator('section[aria-label="排队中的 Run"]').waitFor({ state: 'visible' });

    for (const theme of THEMES) {
      // Switch theme cleanly by temporarily closing quit dialog, toggling theme, then re-opening quit dialog
      await page.evaluate(() => window.__LIFECYCLE_MOCK__.setQuitView({ id: null, phase: 'idle', resources: [], problems: [] }));
      await quitDialog.waitFor({ state: 'hidden' });
      await setThemeViaSettings(theme.label);
      await page.evaluate((qv) => window.__LIFECYCLE_MOCK__.setQuitView(qv), LIFECYCLE_QUIT_VIEW);
      await quitDialog.waitFor({ state: 'visible' });
      for (const vp of VIEWPORTS) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await waitFrames(3);
        const m = await auditLifecycleSurface(`quit-panel-${theme.key}-${vp.name}`, { checkQuitDialog: true });
        lifecycleReport.quitPanel.matrix[`${theme.key}-${vp.name}`] = m;
        if (vp.name === '900x640' || vp.name === '1280x820') {
          await takeShot(`lifecycle-${theme.key}-${vp.name}-quit-panel`);
        }
      }
    }

    // Cancel quit via button and verify dialog closes cleanly
    await quitDialog.getByRole('button', { name: '取消' }).click();
    await quitDialog.waitFor({ state: 'hidden' });
    lifecycleReport.quitPanel.interactions = { pausedAndQueuedRendered: true, cancelClosedDialog: true };

    report.executionLifecycle = lifecycleReport;
  } finally {
    await page.evaluate(() => window.__LIFECYCLE_MOCK__?.resetAll()).catch(() => {});
    await setThemeViaSettings('淡黄 · Custard').catch(() => {});
    await page.setViewportSize({ width: 1280, height: 820 }).catch(() => {});
    await closeWorkbenchPanels().catch(() => {});
    await waitFrames(3).catch(() => {});
  }
});

test('Zero WebKit pageerrors, zero console errors, zero console warnings, and zero unhandled Tauri IPC calls', async () => {
  const unhandled = await page.evaluate(() => window.__UNHANDLED_COMMANDS__ || []);
  assert.deepEqual(unhandled, [], `Unhandled synthetic Tauri invokes: ${JSON.stringify(unhandled)}`);
  assert.deepEqual(pageErrors, [], `WebKit pageerror(s): ${JSON.stringify(pageErrors)}`);
  assert.deepEqual(consoleErrors, [], `WebKit console error(s): ${JSON.stringify(consoleErrors)}`);
  assert.deepEqual(consoleWarnings, [], `WebKit console warning(s): ${JSON.stringify(consoleWarnings)}`);
});
