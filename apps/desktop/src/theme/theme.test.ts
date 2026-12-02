import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { editor } from 'monaco-editor';
import type { ITheme } from '@xterm/xterm';
import {
  MONACO_THEME_DARK,
  MONACO_THEME_LIGHT,
  createMonacoThemeController,
  createMonacoThemeData,
  monacoThemeName,
} from './monacoTheme.ts';
import {
  THEME_OPTIONS,
  THEME_STORAGE_KEY,
  applyDocumentTheme,
  createThemeController,
  parseThemePreference,
  readThemePreference,
  resolveEffectiveTheme,
  syncHostWindowTheme,
  toHostWindowTheme,
  writeThemePreference,
  type HostWindowTheme,
  type MediaQueryChangeListener,
  type ThemeMediaQueryLike,
  type ThemeRootLike,
  type ThemeState,
  type ThemeStorageLike,
} from './theme.ts';
import { applyXtermTheme, createXtermTheme } from './xtermTheme.ts';

const tokensCss = readFileSync(new URL('../tokens.css', import.meta.url), 'utf8');

function extractTokenSection(selector: string): Record<string, string> {
  const start = tokensCss.indexOf(selector);
  assert.notEqual(start, -1, `tokens.css missing section ${selector}`);
  const open = tokensCss.indexOf('{', start);
  const close = tokensCss.indexOf('}', open);
  const body = tokensCss.slice(open + 1, close);
  const map: Record<string, string> = {};
  for (const match of body.matchAll(/(--[a-z0-9-]+):\s*([^;]+);/g)) {
    map[match[1]!] = match[2]!.trim();
  }
  return map;
}

function resolveCssVar(section: Record<string, string>, name: string): string {
  const raw = section[name];
  assert.ok(raw, `missing token ${name}`);
  const ref = /^var\((--[a-z0-9-]+)\)$/.exec(raw);
  return ref ? resolveCssVar(section, ref[1]!) : raw;
}

function createFakeRoot() {
  let attr: string | null = null;
  const calls: Array<['set' | 'remove', string, string?]> = [];
  const root: ThemeRootLike = {
    setAttribute(name: string, value: string) {
      calls.push(['set', name, value]);
      if (name === 'data-theme') attr = value;
    },
    removeAttribute(name: string) {
      calls.push(['remove', name]);
      if (name === 'data-theme') attr = null;
    },
  };
  return { root, getAttr: () => attr, calls };
}

function createFakeMediaQuery(initialDark: boolean) {
  let matches = initialDark;
  const listeners = new Set<MediaQueryChangeListener>();
  const query: ThemeMediaQueryLike = {
    get matches() {
      return matches;
    },
    addEventListener(_type, listener) {
      listeners.add(listener);
    },
    removeEventListener(_type, listener) {
      listeners.delete(listener);
    },
  };
  return {
    query,
    listenerCount: () => listeners.size,
    emit(nextDark: boolean) {
      matches = nextDark;
      for (const listener of [...listeners]) listener({ matches: nextDark });
    },
  };
}

function createMemoryStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  const storage: ThemeStorageLike = {
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, value);
    },
  };
  return { storage, data };
}

test('theme preference parsing and storage safely fall back to system on invalid or failing storage', () => {
  assert.deepEqual(
    THEME_OPTIONS.map((o) => o.value),
    ['system', 'light', 'dark'],
  );
  assert.equal(parseThemePreference('system'), 'system');
  assert.equal(parseThemePreference('light'), 'light');
  assert.equal(parseThemePreference('dark'), 'dark');
  assert.equal(parseThemePreference('custard'), 'system');
  assert.equal(parseThemePreference(null), 'system');
  assert.equal(parseThemePreference(42), 'system');

  const mem = createMemoryStorage();
  assert.equal(readThemePreference(mem.storage), 'system');
  assert.equal(writeThemePreference('dark', mem.storage), true);
  assert.equal(mem.data.get(THEME_STORAGE_KEY), 'dark');
  assert.equal(readThemePreference(mem.storage), 'dark');

  const throwingStorage: ThemeStorageLike = {
    getItem() {
      throw new Error('storage disabled');
    },
    setItem() {
      throw new Error('quota exceeded');
    },
  };
  assert.equal(readThemePreference(throwingStorage), 'system');
  assert.equal(readThemePreference(null), 'system');
  assert.equal(writeThemePreference('light', throwingStorage), false);
  assert.equal(writeThemePreference('light', null), false);
});

test('effective theme resolution, document attribute override, and host window theme mapping', async () => {
  assert.equal(resolveEffectiveTheme('light', true), 'light');
  assert.equal(resolveEffectiveTheme('dark', false), 'dark');
  assert.equal(resolveEffectiveTheme('system', false), 'light');
  assert.equal(resolveEffectiveTheme('system', true), 'dark');

  assert.equal(toHostWindowTheme('system'), null);
  assert.equal(toHostWindowTheme('light'), 'light');
  assert.equal(toHostWindowTheme('dark'), 'dark');

  const fake = createFakeRoot();
  applyDocumentTheme('dark', null);
  applyDocumentTheme('dark', fake.root);
  assert.equal(fake.getAttr(), 'dark');
  applyDocumentTheme('light', fake.root);
  assert.equal(fake.getAttr(), 'light');
  applyDocumentTheme('system', fake.root);
  assert.equal(fake.getAttr(), null);
  assert.deepEqual(fake.calls.at(-1), ['remove', 'data-theme']);

  const hostCalls: HostWindowTheme[] = [];
  await syncHostWindowTheme('system', null);
  await syncHostWindowTheme('system', (value) => {
    hostCalls.push(value);
  });
  assert.deepEqual(hostCalls, [null]);

  await assert.doesNotReject(() =>
    syncHostWindowTheme('dark', () => Promise.reject(new Error('missing allow-set-theme permission'))),
  );
  await assert.doesNotReject(() =>
    syncHostWindowTheme('light', () => {
      throw new Error('non-tauri runtime');
    }),
  );
});

test('theme controller initializes synchronously, follows matchMedia only in system mode, and cleans up on dispose', () => {
  const mem = createMemoryStorage();
  const fakeRoot = createFakeRoot();
  const media = createFakeMediaQuery(false);
  const hostThemes: HostWindowTheme[] = [];
  const seen: ThemeState[] = [];

  const controller = createThemeController({
    storage: mem.storage,
    root: fakeRoot.root,
    matchMedia: () => media.query,
    setHostTheme: (t) => {
      hostThemes.push(t);
    },
  });

  const unsub = controller.subscribe((next) => seen.push(next));

  const initial = controller.init();
  assert.deepEqual(initial, { preference: 'system', effective: 'light' });
  assert.equal(fakeRoot.getAttr(), null);
  assert.deepEqual(hostThemes, [null]);
  assert.equal(media.listenerCount(), 1);

  // Calling init twice is idempotent: no duplicate listeners or duplicate host theme sync.
  controller.init();
  assert.equal(media.listenerCount(), 1);
  assert.equal(hostThemes.length, 1);

  // In system mode, OS dark-mode switch updates effective theme and notifies subscribers.
  media.emit(true);
  assert.deepEqual(controller.getState(), { preference: 'system', effective: 'dark' });
  assert.deepEqual(seen.at(-1), { preference: 'system', effective: 'dark' });

  // Explicit light override pins data-theme="light", persists, syncs host, and ignores OS flips.
  const lightState = controller.setPreference('light');
  assert.deepEqual(lightState, { preference: 'light', effective: 'light' });
  assert.equal(fakeRoot.getAttr(), 'light');
  assert.equal(mem.data.get(THEME_STORAGE_KEY), 'light');
  assert.equal(hostThemes.at(-1), 'light');

  const countBeforeFlip = seen.length;
  controller.setPreference('light');
  media.emit(false);
  media.emit(true);
  assert.equal(seen.length, countBeforeFlip);
  assert.deepEqual(controller.getState(), { preference: 'light', effective: 'light' });

  // Returning to system removes data-theme and reflects current OS dark preference.
  const systemState = controller.setPreference('system');
  assert.deepEqual(systemState, { preference: 'system', effective: 'dark' });
  assert.equal(fakeRoot.getAttr(), null);
  assert.equal(hostThemes.at(-1), null);

  unsub();
  controller.dispose();
  assert.equal(media.listenerCount(), 0);
  media.emit(false);
  assert.deepEqual(controller.getState(), { preference: 'system', effective: 'dark' });

  // After dispose(), init() can re-initialize and re-attach the media query listener.
  controller.init();
  assert.equal(media.listenerCount(), 1);
  controller.dispose();

  // Without DOM/browser globals (Node/headless), default controller safely falls back to system/light.
  const headless = createThemeController();
  assert.deepEqual(headless.init(), { preference: 'system', effective: 'light' });
  assert.deepEqual(headless.setPreference('dark'), { preference: 'dark', effective: 'dark' });
  headless.dispose();
});

test('Monaco theme factory matches tokens.css Custard/Husk palette and defines each theme at most once', () => {
  const lightTokens = extractTokenSection(':root, [data-theme="light"]');
  const darkTokens = extractTokenSection(':root[data-theme="dark"], [data-theme="dark"]');

  assert.equal(monacoThemeName('light'), MONACO_THEME_LIGHT);
  assert.equal(monacoThemeName('dark'), MONACO_THEME_DARK);

  const lightData = createMonacoThemeData('light');
  const darkData = createMonacoThemeData('dark');

  assert.equal(lightData.base, 'vs');
  assert.equal(darkData.base, 'vs-dark');
  assert.equal(lightData.inherit, true);
  assert.equal(darkData.inherit, true);

  for (const [data, tokens, label] of [
    [lightData, lightTokens, 'light'],
    [darkData, darkTokens, 'dark'],
  ] as const) {
    assert.equal(data.colors['editor.background'], resolveCssVar(tokens, '--bg-raised'), `${label} editor.background`);
    assert.equal(data.colors['editor.foreground'], resolveCssVar(tokens, '--fg-body'), `${label} editor.foreground`);
    assert.equal(data.colors['editorCursor.foreground'], resolveCssVar(tokens, '--fg-primary'), `${label} cursor`);
    assert.equal(
      data.colors['editor.lineHighlightBackground'],
      resolveCssVar(tokens, '--bg-subtle'),
      `${label} lineHighlight`,
    );
    assert.equal(
      data.colors['editor.selectionBackground'],
      resolveCssVar(tokens, '--bg-selected'),
      `${label} selection`,
    );
    assert.equal(
      data.colors['diffEditor.insertedLineBackground'],
      resolveCssVar(tokens, '--bg-diff-add'),
      `${label} diff add`,
    );
    assert.equal(
      data.colors['diffEditor.removedLineBackground'],
      resolveCssVar(tokens, '--bg-diff-del'),
      `${label} diff del`,
    );
    assert.equal(data.colors.focusBorder, resolveCssVar(tokens, '--focus-ring'), `${label} focusBorder`);

    const byToken = new Map(data.rules.map((r) => [r.token, r.foreground]));
    assert.equal(byToken.get('keyword'), resolveCssVar(tokens, '--syn-keyword').slice(1));
    assert.equal(byToken.get('string'), resolveCssVar(tokens, '--syn-string').slice(1));
    assert.equal(byToken.get('number'), resolveCssVar(tokens, '--syn-number').slice(1));
    assert.equal(byToken.get('type'), resolveCssVar(tokens, '--syn-type').slice(1));
    assert.equal(byToken.get('comment'), resolveCssVar(tokens, '--syn-comment').slice(1));
    assert.equal(byToken.get('identifier.function'), resolveCssVar(tokens, '--syn-function').slice(1));
    for (const rule of data.rules) {
      if (rule.foreground) assert.doesNotMatch(rule.foreground, /^#/, 'Monaco rule foreground must omit leading #');
    }
  }

  const defined: Array<{ name: string; data: editor.IStandaloneThemeData }> = [];
  const applied: string[] = [];
  const monacoCtrl = createMonacoThemeController({
    defineTheme(name, data) {
      defined.push({ name, data });
    },
    setTheme(name) {
      applied.push(name);
    },
  });

  assert.equal(monacoCtrl.apply('light'), MONACO_THEME_LIGHT);
  assert.equal(monacoCtrl.apply('dark'), MONACO_THEME_DARK);
  assert.equal(monacoCtrl.apply('light'), MONACO_THEME_LIGHT);
  assert.deepEqual(
    defined.map((d) => d.name),
    [MONACO_THEME_LIGHT, MONACO_THEME_DARK],
  );
  assert.deepEqual(applied, [MONACO_THEME_LIGHT, MONACO_THEME_DARK, MONACO_THEME_LIGHT]);
});

test('xterm theme factory matches Custard/Husk palette with complete ANSI 16 colors and updates terminal in place', () => {
  const lightTokens = extractTokenSection(':root, [data-theme="light"]');
  const darkTokens = extractTokenSection(':root[data-theme="dark"], [data-theme="dark"]');

  const ansiKeys: ReadonlyArray<keyof ITheme> = [
    'black',
    'red',
    'green',
    'yellow',
    'blue',
    'magenta',
    'cyan',
    'white',
    'brightBlack',
    'brightRed',
    'brightGreen',
    'brightYellow',
    'brightBlue',
    'brightMagenta',
    'brightCyan',
    'brightWhite',
  ];

  for (const [mode, tokens] of [
    ['light', lightTokens],
    ['dark', darkTokens],
  ] as const) {
    const theme = createXtermTheme(mode);
    assert.equal(theme.background, resolveCssVar(tokens, '--bg-raised'), `${mode} background`);
    assert.equal(theme.foreground, resolveCssVar(tokens, '--fg-body'), `${mode} foreground`);
    assert.equal(theme.cursor, resolveCssVar(tokens, '--fg-primary'), `${mode} cursor`);
    assert.equal(theme.cursorAccent, resolveCssVar(tokens, '--bg-raised'), `${mode} cursorAccent`);
    assert.equal(theme.selectionBackground, resolveCssVar(tokens, '--bg-selected'), `${mode} selectionBackground`);
    assert.equal(theme.selectionForeground, resolveCssVar(tokens, '--fg-primary'), `${mode} selectionForeground`);
    assert.equal(
      theme.selectionInactiveBackground,
      resolveCssVar(tokens, '--bg-hover'),
      `${mode} selectionInactiveBackground`,
    );
    assert.equal(theme.overviewRulerBorder, resolveCssVar(tokens, '--line'), `${mode} overviewRulerBorder`);
    for (const key of ansiKeys) {
      const value = theme[key];
      assert.equal(typeof value, 'string', `${mode} missing ANSI ${key}`);
      assert.match(value as string, /^#[0-9A-Fa-f]{6}$/, `${mode} ANSI ${key} must be #RRGGBB`);
    }
  }

  const fakeTerminal: { options: { theme?: ITheme } } = { options: {} };
  const appliedDark = applyXtermTheme(fakeTerminal, 'dark');
  assert.deepEqual(fakeTerminal.options.theme, appliedDark);
  assert.equal(fakeTerminal.options.theme?.background, resolveCssVar(darkTokens, '--bg-raised'));
});

test('pre-first-paint theme init runs before createRoot, index.html has zero inline scripts, and styles.css bridges all semantic tokens', () => {
  const indexHtml = readFileSync(new URL('../../index.html', import.meta.url), 'utf8');
  const scriptTags = [...indexHtml.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)];
  assert.equal(scriptTags.length, 1, 'index.html should keep only the module entry script');
  assert.match(scriptTags[0]![1] ?? '', /\bsrc=["']\/src\/main\.tsx["']/);
  assert.equal((scriptTags[0]![2] ?? '').trim(), '', 'index.html must contain zero inline script body');

  const mainTsx = readFileSync(new URL('../main.tsx', import.meta.url), 'utf8');
  const initAt = mainTsx.indexOf('initAppTheme()');
  const renderAt = mainTsx.indexOf('createRoot(');
  assert.ok(initAt > -1 && renderAt > -1 && initAt < renderAt, 'main.tsx must call initAppTheme() before createRoot()');

  const stylesCss = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');
  for (const requiredToken of [
    '--bg-sidebar',
    '--bg-hover',
    '--bg-selected',
    '--bg-diff-add',
    '--bg-diff-del',
    '--line-strong',
    '--durio-edge',
    '--durio-soft',
    '--husk',
    '--focus-ring',
    '--logo-crust',
    '--logo-filling',
    '--logo-line',
    '--chart-input',
    '--chart-output',
    '--syn-keyword',
    '--syn-string',
    '--syn-number',
    '--syn-function',
    '--syn-type',
    '--syn-comment',
    '--shadow-composer',
    '--shadow-pop',
    '--shadow-window',
    '--layout-titlebar',
    '--layout-sidebar',
    '--layout-panel',
    '--layout-panel-wide',
    '--layout-stream',
    '--layout-composer',
    '--layout-settings',
    '--layout-row',
  ]) {
    assert.ok(stylesCss.includes(`var(${requiredToken})`), `styles.css missing bridge for ${requiredToken}`);
  }
  assert.match(stylesCss, /outline:\s*3px\s+solid\s+var\(--focus-ring\)/);
  assert.match(stylesCss, /@media\s*\(prefers-reduced-motion:\s*reduce\)/);
});
