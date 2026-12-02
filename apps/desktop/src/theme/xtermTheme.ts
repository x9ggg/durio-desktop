import type { ITheme } from '@xterm/xterm';
import { THEME_PALETTES } from './palette.ts';
import type { EffectiveTheme } from './theme.ts';

export type XtermThemeTarget = {
  options: {
    theme?: ITheme;
  };
};

type Ansi16 = Required<
  Pick<
    ITheme,
    | 'black'
    | 'red'
    | 'green'
    | 'yellow'
    | 'blue'
    | 'magenta'
    | 'cyan'
    | 'white'
    | 'brightBlack'
    | 'brightRed'
    | 'brightGreen'
    | 'brightYellow'
    | 'brightBlue'
    | 'brightMagenta'
    | 'brightCyan'
    | 'brightWhite'
  >
>;

const ANSI_PALETTES: Record<EffectiveTheme, Ansi16> = {
  light: {
    black: '#29251A',
    red: '#AD372C',
    green: '#2E7240',
    yellow: '#9A6800',
    blue: '#2E5E86',
    magenta: '#8A3F7A',
    cyan: '#246B6D',
    white: '#E6DEC3',
    brightBlack: '#665D45',
    brightRed: '#C8473A',
    brightGreen: '#3F6B1F',
    brightYellow: '#B4530A',
    brightBlue: '#3D74A1',
    brightMagenta: '#A35391',
    brightCyan: '#318486',
    brightWhite: '#FBF8EC',
  },
  dark: {
    black: '#1C1912',
    red: '#F28B87',
    green: '#9CCB7D',
    yellow: '#F0C93E',
    blue: '#93BCE2',
    magenta: '#DDA6D4',
    cyan: '#7EC4BE',
    white: '#D6CEB4',
    brightBlack: '#7A7058',
    brightRed: '#F7A4A1',
    brightGreen: '#B7C77A',
    brightYellow: '#F5DA73',
    brightBlue: '#B2D1EE',
    brightMagenta: '#E9C1E3',
    brightCyan: '#A1DAD5',
    brightWhite: '#F0E9D2',
  },
};

export function createXtermTheme(effective: EffectiveTheme): ITheme {
  const palette = THEME_PALETTES[effective];
  return {
    background: palette.bgRaised,
    foreground: palette.fgBody,
    cursor: palette.fgPrimary,
    cursorAccent: palette.bgRaised,
    selectionBackground: palette.bgSelected,
    selectionForeground: palette.fgPrimary,
    selectionInactiveBackground: palette.bgHover,
    overviewRulerBorder: palette.line,
    ...ANSI_PALETTES[effective],
  };
}

/** 原位更新 xterm 实例的主题配置，不重建缓冲或终端会话。 */
export function applyXtermTheme(target: XtermThemeTarget, effective: EffectiveTheme): ITheme {
  const theme = createXtermTheme(effective);
  target.options.theme = theme;
  return theme;
}
