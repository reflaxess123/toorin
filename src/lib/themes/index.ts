import type { ITheme } from '@xterm/xterm';

import { darkTheme } from './dark';
import { lightTheme } from './light';

/**
 * CSS variables driven by themes. Order is alphabetical; add new tokens
 * here AND in each theme's `cssVars` map.
 */
export type ThemeCssVars = {
  '--bg': string;
  '--bg-elevated': string;
  '--surface': string;
  '--fg': string;
  '--muted': string;
  '--subtle': string;
  '--border': string;
  '--border-strong': string;
  '--accent': string;
  '--accent-fg': string;
  '--accent-soft': string;
  '--ok': string;
  '--warn': string;
  '--danger': string;
  '--hover': string;
  '--pressed': string;
  '--shadow-card': string;
  '--shadow-pop': string;
  '--md-blue': string;
  '--md-purple': string;
  /* 8-slot sidebar tab palette. Each theme picks colours that are
   * legible on its `--bg` (light tabs on dark bg, dark tabs on light bg). */
  '--tab-1': string;
  '--tab-2': string;
  '--tab-3': string;
  '--tab-4': string;
  '--tab-5': string;
  '--tab-6': string;
  '--tab-7': string;
  '--tab-8': string;
};

export type ToorinTheme = {
  /** stable key (matches `config.theme`) */
  name: string;
  /** display label for settings */
  label: string;
  /** "dark" or "light" base — used by browser color-scheme media queries */
  mode: 'dark' | 'light';
  /** xterm-compatible color palette */
  xterm: ITheme;
  /** xterm selection background */
  selectionBackground: string;
  /** search decoration colors (xterm-addon-search) */
  search: {
    matchOverviewRuler: string;
    activeMatchColorOverviewRuler: string;
    matchBackground: string;
    activeMatchBackground: string;
  };
  /** Maps token name → CSS color string. Applied via setProperty on <html>. */
  cssVars: ThemeCssVars;
};

export const themes: Record<string, ToorinTheme> = {
  dark: darkTheme,
  light: lightTheme
};

export function getTheme(name: string): ToorinTheme {
  return themes[name] ?? themes.dark;
}

/**
 * Writes every token from the theme's cssVars map onto :root via
 * setProperty. This replaces the static `.dark { ... }` / `.light { ... }`
 * blocks that used to live in tokens.css — themes are now fully owned by TS.
 *
 * Also toggles `theme-dark`/`theme-light` classes on the root so CSS rules
 * that need to differ by mode (font smoothing in particular) can target
 * them. setProperty('color-scheme') alone isn't queryable from CSS.
 */
export function applyThemeVars(t: ToorinTheme) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  for (const [key, value] of Object.entries(t.cssVars)) {
    root.style.setProperty(key, value);
  }
  root.style.setProperty('color-scheme', t.mode);
  root.classList.toggle('theme-dark', t.mode === 'dark');
  root.classList.toggle('theme-light', t.mode === 'light');
}

export const themeOptions = Object.values(themes).map((t) => ({
  value: t.name,
  label: t.label
}));
