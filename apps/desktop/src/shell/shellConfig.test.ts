import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const readText = (relativePath: string) => readFileSync(new URL(relativePath, import.meta.url), 'utf8');

test('tauri.conf.json configures main window for macOS Overlay shell (1280x820, min 900x640, hiddenTitle)', () => {
  const conf = JSON.parse(readText('../../src-tauri/tauri.conf.json')) as {
    app: { windows: Array<Record<string, unknown>> };
  };
  const main = conf.app.windows.find((w) => w.label === 'main');
  assert.ok(main, 'main window entry must exist in tauri.conf.json');
  assert.equal(main.width, 1280);
  assert.equal(main.height, 820);
  assert.equal(main.minWidth, 900);
  assert.equal(main.minHeight, 640);
  assert.equal(main.titleBarStyle, 'Overlay');
  assert.equal(main.hiddenTitle, true);
  assert.equal(main.create, false);
});

test('capabilities/default.json grants minimal dragging and theme permissions alongside core defaults', () => {
  const cap = JSON.parse(readText('../../src-tauri/capabilities/default.json')) as {
    windows: string[];
    permissions: string[];
  };
  assert.deepEqual(cap.windows, ['main']);
  assert.deepEqual(cap.permissions, [
    'core:default',
    'core:window:allow-set-title',
    'core:window:allow-start-dragging',
    'core:window:allow-set-theme',
  ]);
});

test('HostGateDialog and CloseDialog are lifted out of collapsible EditorPanel to always-visible shell layer', () => {
  const editorPanelSource = readText('../EditorPanel.tsx');
  const appSource = readText('../App.tsx');

  // EditorPanel must export EditorGlobalGates and not nest CloseDialog/HostGateDialog inside EditorPanel section.
  assert.match(editorPanelSource, /export function EditorGlobalGates\(/);
  const editorPanelBodyMatch = /export function EditorPanel\([\s\S]*?^}/m.exec(editorPanelSource);
  assert.ok(editorPanelBodyMatch, 'EditorPanel function must be present');
  assert.doesNotMatch(
    editorPanelBodyMatch[0],
    /<HostGateDialog\b|<CloseDialog\b/,
    'HostGateDialog and CloseDialog must not be trapped inside collapsible EditorPanel',
  );

  // App.tsx must mount EditorGlobalGates, QuitPanel, QuickOpenDialog, CloneDialog in always-visible overlays.
  assert.match(appSource, /<EditorGlobalGates\b/);
  assert.match(appSource, /<QuitPanel\b/);
  assert.match(appSource, /<QuickOpenDialog\b/);
  assert.match(appSource, /<CloneDialog\b/);
  assert.match(appSource, /<GlobalBanners\b/);
});

test('票 171: StorageFullBanner is mounted in row-2 GlobalBanners across all five pages with readable aria-label', () => {
  const bannersSource = readText('./GlobalBanners.tsx');
  const layoutSource = readText('./ShellLayout.tsx');
  const appSource = readText('../App.tsx');

  // ShellFrame renders banners below titleBar and above main children (all 5 pages), never inside TitleBar.
  assert.match(layoutSource, /\{titleBar\}\s*\{banners\}\s*<div[^>]*>\{children\}<\/div>/);
  // GlobalBanners renders StorageFullBanner with role="alert" and readable Chinese aria-label.
  assert.match(bannersSource, /function StorageFullBanner\(/);
  assert.match(bannersSource, /role="alert"/);
  assert.match(bannersSource, /aria-label=\{banner\.ariaLabel\}/);
  assert.match(bannersSource, /invoke<StorageFullSnapshot>\('recheck_storage_full'\)/);
  // App.tsx wires storageFull state and recheck snapshot updater into GlobalBanners.
  assert.match(appSource, /EVENT_STORAGE_FULL/);
  assert.match(appSource, /storage_full_status/);
  assert.match(appSource, /storageFull=\{storageFull\}/);
});

test('票 175: gateway observation status is subscribed at root ReadyShell and surfaced in GlobalBanners, FloatingRunBar, and ChatStreamView', () => {
  const bannersSource = readText('./GlobalBanners.tsx');
  const runBarSource = readText('../chat/FloatingRunBar.tsx');
  const chatSource = readText('../chat/ChatStreamView.tsx');
  const appSource = readText('../App.tsx');

  // Root ReadyShell subscribes once to EVENT_GATEWAY_STATUS and threads gatewayStatus to GlobalBanners & ChatStreamView.
  assert.match(appSource, /gatewayStatus=\{gatewayStatus\}/);
  assert.match(bannersSource, /function GatewayObservationBannerView\(/);
  assert.match(bannersSource, /describeGatewayObservation\(gatewayStatus\)/);
  assert.match(runBarSource, /model\.observation\.badge/);
  assert.match(chatSource, /describeGatewayObservation\(gatewayStatus\)/);
});
