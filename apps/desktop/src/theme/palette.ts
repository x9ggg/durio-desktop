import type { EffectiveTheme } from './theme.ts';

/**
 * Custard（浅）与 Husk（暗）单一色板真值，与 `apps/desktop/src/tokens.css` 一一对应。
 * Monaco 与 xterm 主题工厂共享此表，避免在多处复制色值。
 */
export type ThemePalette = {
  readonly bgBase: string;
  readonly bgSidebar: string;
  readonly bgRaised: string;
  readonly bgSubtle: string;
  readonly bgHover: string;
  readonly bgSelected: string;
  readonly bgDiffAdd: string;
  readonly bgDiffDel: string;
  readonly line: string;
  readonly lineStrong: string;
  readonly fgPrimary: string;
  readonly fgBody: string;
  readonly fgMuted: string;
  readonly fgFaint: string;
  readonly durio: string;
  readonly husk: string;
  readonly acBrand: string;
  readonly acActive: string;
  readonly acOk: string;
  readonly acErr: string;
  readonly focusRing: string;
  readonly synKeyword: string;
  readonly synString: string;
  readonly synNumber: string;
  readonly synFunction: string;
  readonly synType: string;
  readonly synComment: string;
};

export const THEME_PALETTES: Record<EffectiveTheme, ThemePalette> = {
  light: {
    bgBase: '#FBF8EC',
    bgSidebar: '#F3EDD8',
    bgRaised: '#FFFDF6',
    bgSubtle: '#F2EBD2',
    bgHover: '#ECE5CA',
    bgSelected: '#E5DBB6',
    bgDiffAdd: '#E1EED3',
    bgDiffDel: '#F8E0DA',
    line: '#E6DEC3',
    lineStrong: '#8F8259',
    fgPrimary: '#29251A',
    fgBody: '#3B3726',
    fgMuted: '#5E5640',
    fgFaint: '#665D45',
    durio: '#F0C93E',
    husk: '#4A581C',
    acBrand: '#4A581C',
    acActive: '#B4530A',
    acOk: '#2E7240',
    acErr: '#AD372C',
    focusRing: '#4A581C',
    synKeyword: '#8A3F7A',
    synString: '#3F6B1F',
    synNumber: '#9A4A08',
    synFunction: '#2E5E86',
    synType: '#765800',
    synComment: '#665D45',
  },
  dark: {
    bgBase: '#16140D',
    bgSidebar: '#1C1912',
    bgRaised: '#221F17',
    bgSubtle: '#26221A',
    bgHover: '#2A261C',
    bgSelected: '#322D21',
    bgDiffAdd: '#17301B',
    bgDiffDel: '#3B1715',
    line: '#2C281E',
    lineStrong: '#7A7058',
    fgPrimary: '#F0E9D2',
    fgBody: '#D6CEB4',
    fgMuted: '#A89F84',
    fgFaint: '#A0977C',
    durio: '#F0C93E',
    husk: '#B7C77A',
    acBrand: '#F0C93E',
    acActive: '#F0A04B',
    acOk: '#9CCB7D',
    acErr: '#F28B87',
    focusRing: '#F0C93E',
    synKeyword: '#DDA6D4',
    synString: '#A8C985',
    synNumber: '#EFA56B',
    synFunction: '#93BCE2',
    synType: '#E3C46A',
    synComment: '#A0977C',
  },
};
