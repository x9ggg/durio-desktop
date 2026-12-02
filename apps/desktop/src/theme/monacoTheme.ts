import type { editor } from 'monaco-editor';
import { THEME_PALETTES, type ThemePalette } from './palette.ts';
import type { EffectiveTheme } from './theme.ts';

export const MONACO_THEME_LIGHT = 'durio-light';
export const MONACO_THEME_DARK = 'durio-dark';

export type MonacoThemeName = typeof MONACO_THEME_LIGHT | typeof MONACO_THEME_DARK;

export type MonacoThemeTarget = {
  defineTheme: (themeName: string, themeData: editor.IStandaloneThemeData) => void;
  setTheme: (themeName: string) => void;
};

export type MonacoThemeController = {
  apply: (effective: EffectiveTheme) => MonacoThemeName;
};

const stripHash = (hex: string): string => (hex.startsWith('#') ? hex.slice(1) : hex);

export function monacoThemeName(effective: EffectiveTheme): MonacoThemeName {
  return effective === 'dark' ? MONACO_THEME_DARK : MONACO_THEME_LIGHT;
}

function buildRules(p: ThemePalette): editor.ITokenThemeRule[] {
  return [
    { token: 'comment', foreground: stripHash(p.synComment), fontStyle: 'italic' },
    { token: 'keyword', foreground: stripHash(p.synKeyword) },
    { token: 'string', foreground: stripHash(p.synString) },
    { token: 'number', foreground: stripHash(p.synNumber) },
    { token: 'type', foreground: stripHash(p.synType) },
    { token: 'type.identifier', foreground: stripHash(p.synType) },
    { token: 'identifier.function', foreground: stripHash(p.synFunction) },
    { token: 'entity.name.function', foreground: stripHash(p.synFunction) },
    { token: 'delimiter', foreground: stripHash(p.fgMuted) },
  ];
}

function buildColors(p: ThemePalette): editor.IColors {
  return {
    'editor.background': p.bgRaised,
    'editor.foreground': p.fgBody,
    'editorCursor.foreground': p.fgPrimary,
    'editor.lineHighlightBackground': p.bgSubtle,
    'editor.selectionBackground': p.bgSelected,
    'editor.inactiveSelectionBackground': p.bgHover,
    'editorLineNumber.foreground': p.fgFaint,
    'editorLineNumber.activeForeground': p.fgPrimary,
    'editorGutter.background': p.bgRaised,
    'editorIndentGuide.background1': p.line,
    'editorIndentGuide.activeBackground1': p.lineStrong,
    'editorWidget.background': p.bgRaised,
    'editorWidget.foreground': p.fgBody,
    'editorWidget.border': p.line,
    'editorHoverWidget.background': p.bgRaised,
    'editorHoverWidget.border': p.line,
    'editorSuggestWidget.background': p.bgRaised,
    'editorSuggestWidget.border': p.line,
    'editorSuggestWidget.selectedBackground': p.bgSelected,
    'diffEditor.insertedLineBackground': p.bgDiffAdd,
    'diffEditor.insertedTextBackground': p.bgDiffAdd,
    'diffEditor.removedLineBackground': p.bgDiffDel,
    'diffEditor.removedTextBackground': p.bgDiffDel,
    focusBorder: p.focusRing,
  };
}

export function createMonacoThemeData(effective: EffectiveTheme): editor.IStandaloneThemeData {
  const palette = THEME_PALETTES[effective];
  return {
    base: effective === 'dark' ? 'vs-dark' : 'vs',
    inherit: true,
    rules: buildRules(palette),
    colors: buildColors(palette),
  };
}

/** 保证 `durio-light` 与 `durio-dark` 各自只调用一次 `defineTheme`，切换时原位 `setTheme`。 */
export function createMonacoThemeController(target: MonacoThemeTarget): MonacoThemeController {
  const registered = new Set<MonacoThemeName>();

  return {
    apply(effective: EffectiveTheme): MonacoThemeName {
      const name = monacoThemeName(effective);
      if (!registered.has(name)) {
        target.defineTheme(name, createMonacoThemeData(effective));
        registered.add(name);
      }
      target.setTheme(name);
      return name;
    },
  };
}
