export type ThemePreference = 'system' | 'light' | 'dark';
export type EffectiveTheme = 'light' | 'dark';
export type HostWindowTheme = 'light' | 'dark' | null;

export type ThemeState = {
  readonly preference: ThemePreference;
  readonly effective: EffectiveTheme;
};

export type ThemeOption = {
  readonly value: ThemePreference;
  readonly label: string;
};

export const THEME_STORAGE_KEY = 'durio.theme.preference';
export const DARK_MEDIA_QUERY = '(prefers-color-scheme: dark)';

export const THEME_OPTIONS: readonly ThemeOption[] = [
  { value: 'system', label: '跟随系统' },
  { value: 'light', label: '淡黄 · Custard' },
  { value: 'dark', label: '夜 · Husk' },
] as const;

export type ThemeStorageLike = Pick<Storage, 'getItem' | 'setItem'>;
export type ThemeRootLike = Pick<HTMLElement, 'setAttribute' | 'removeAttribute'>;
export type MediaQueryChangeListener = (event: { matches: boolean }) => void;

export type ThemeMediaQueryLike = {
  readonly matches: boolean;
  addEventListener: (type: 'change', listener: MediaQueryChangeListener) => void;
  removeEventListener: (type: 'change', listener: MediaQueryChangeListener) => void;
};

export type ThemeControllerEnv = {
  storage?: ThemeStorageLike | null;
  root?: ThemeRootLike | null;
  matchMedia?: ((query: string) => ThemeMediaQueryLike) | null;
  setHostTheme?: ((theme: HostWindowTheme) => Promise<void> | void) | null;
};

export type ThemeController = {
  getState: () => ThemeState;
  init: () => ThemeState;
  setPreference: (next: ThemePreference) => ThemeState;
  subscribe: (listener: (state: ThemeState) => void) => () => void;
  dispose: () => void;
};

/** 在边界解析外部存储值，非法值一律安全回退为 'system'。 */
export function parseThemePreference(raw: unknown): ThemePreference {
  if (raw === 'light' || raw === 'dark' || raw === 'system') return raw;
  return 'system';
}

export function readThemePreference(storage?: ThemeStorageLike | null): ThemePreference {
  if (!storage) return 'system';
  try {
    return parseThemePreference(storage.getItem(THEME_STORAGE_KEY));
  } catch {
    return 'system';
  }
}

export function writeThemePreference(preference: ThemePreference, storage?: ThemeStorageLike | null): boolean {
  if (!storage) return false;
  try {
    storage.setItem(THEME_STORAGE_KEY, preference);
    return true;
  } catch {
    return false;
  }
}

export function resolveEffectiveTheme(preference: ThemePreference, systemPrefersDark: boolean): EffectiveTheme {
  if (preference === 'light' || preference === 'dark') return preference;
  return systemPrefersDark ? 'dark' : 'light';
}

/**
 * 显式浅/深色写入 `<html data-theme="...">`；
 * `'system'` 移除属性覆盖，交由 `tokens.css` 的 `@media (prefers-color-scheme: dark)` 生效。
 */
export function applyDocumentTheme(preference: ThemePreference, root?: ThemeRootLike | null): void {
  if (!root) return;
  if (preference === 'system') {
    root.removeAttribute('data-theme');
    return;
  }
  root.setAttribute('data-theme', preference);
}

export function toHostWindowTheme(preference: ThemePreference): HostWindowTheme {
  return preference === 'system' ? null : preference;
}

/** 同步宿主窗口主题；非 Tauri 环境或未授权 `core:window:allow-set-theme` 时安全降级。 */
export async function syncHostWindowTheme(
  preference: ThemePreference,
  setHostTheme?: ((theme: HostWindowTheme) => Promise<void> | void) | null,
): Promise<void> {
  if (!setHostTheme) return;
  try {
    await setHostTheme(toHostWindowTheme(preference));
  } catch {
    // 宿主窗口外观同步为尽力而为，不阻断前端主题切换。
  }
}

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function setTauriWindowTheme(theme: HostWindowTheme): Promise<void> {
  if (!isTauriRuntime()) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().setTheme(theme);
}

function defaultStorage(): ThemeStorageLike | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch {
    return null;
  }
}

function defaultRoot(): ThemeRootLike | null {
  return typeof document !== 'undefined' ? document.documentElement : null;
}

function defaultMatchMedia(): ((query: string) => ThemeMediaQueryLike) | null {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return null;
  return (query) => window.matchMedia(query);
}

function resolveEnv(env: ThemeControllerEnv): Required<ThemeControllerEnv> {
  return {
    storage: env.storage === undefined ? defaultStorage() : env.storage,
    root: env.root === undefined ? defaultRoot() : env.root,
    matchMedia: env.matchMedia === undefined ? defaultMatchMedia() : env.matchMedia,
    setHostTheme: env.setHostTheme === undefined ? setTauriWindowTheme : env.setHostTheme,
  };
}

export function createThemeController(env: ThemeControllerEnv = {}): ThemeController {
  const resolved = resolveEnv(env);
  let media: ThemeMediaQueryLike | null = null;
  let initialized = false;
  let systemPrefersDark = false;
  let state: ThemeState = { preference: 'system', effective: 'light' };
  const listeners = new Set<(next: ThemeState) => void>();

  const notify = () => {
    for (const listener of [...listeners]) listener(state);
  };

  const commit = (preference: ThemePreference, dark: boolean) => {
    const effective = resolveEffectiveTheme(preference, dark);
    const changed = state.preference !== preference || state.effective !== effective;
    state = { preference, effective };
    if (changed) notify();
  };

  const onMediaChange: MediaQueryChangeListener = (event) => {
    systemPrefersDark = event.matches;
    if (state.preference === 'system') commit('system', systemPrefersDark);
  };

  const ensureMedia = () => {
    if (media || !resolved.matchMedia) return;
    media = resolved.matchMedia(DARK_MEDIA_QUERY);
    systemPrefersDark = media.matches;
    media.addEventListener('change', onMediaChange);
  };

  const init = (): ThemeState => {
    if (initialized) return state;
    initialized = true;
    ensureMedia();
    const preference = readThemePreference(resolved.storage);
    applyDocumentTheme(preference, resolved.root);
    void syncHostWindowTheme(preference, resolved.setHostTheme);
    commit(preference, systemPrefersDark);
    return state;
  };

  const setPreference = (next: ThemePreference): ThemeState => {
    const preference = parseThemePreference(next);
    ensureMedia();
    writeThemePreference(preference, resolved.storage);
    applyDocumentTheme(preference, resolved.root);
    void syncHostWindowTheme(preference, resolved.setHostTheme);
    commit(preference, systemPrefersDark);
    return state;
  };

  const subscribe = (listener: (next: ThemeState) => void): (() => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };

  const dispose = () => {
    if (media) {
      media.removeEventListener('change', onMediaChange);
      media = null;
    }
    initialized = false;
    listeners.clear();
  };

  return {
    getState: () => state,
    init,
    setPreference,
    subscribe,
    dispose,
  };
}

let singleton: ThemeController | null = null;

export function getAppThemeController(): ThemeController {
  if (!singleton) singleton = createThemeController();
  return singleton;
}

/** 在 `main.tsx` 首绘之前同步调用：消除首屏闪烁且无需内联脚本。 */
export function initAppTheme(): ThemeState {
  return getAppThemeController().init();
}
