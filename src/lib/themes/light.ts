import type { ToorinTheme } from './index';

export const lightTheme: ToorinTheme = {
  name: 'light',
  label: 'Light',
  mode: 'light',
  xterm: {
    background: '#eceef2',
    foreground: '#0a0a0c',
    cursor: '#0a0a0c',
    cursorAccent: '#eceef2',
    black: '#27272a',
    red: '#c0392b',
    green: '#2f7d3a',
    yellow: '#b45309',
    blue: '#1d4ed8',
    magenta: '#6d28d9',
    cyan: '#0e7490',
    white: '#52525b',
    brightBlack: '#71717a',
    brightRed: '#dc2626',
    brightGreen: '#10b981',
    brightYellow: '#d97706',
    brightBlue: '#2563eb',
    brightMagenta: '#7c3aed',
    brightCyan: '#0891b2',
    brightWhite: '#0a0a0c'
  },
  selectionBackground: 'rgba(24, 24, 27, 0.18)',
  search: {
    matchOverviewRuler: '#1f1f23',
    activeMatchColorOverviewRuler: '#1f1f23',
    matchBackground: 'rgba(24, 24, 27, 0.18)',
    activeMatchBackground: 'rgba(245, 158, 11, 0.55)'
  },
  cssVars: {
    '--bg': '#e6e8ec',
    '--bg-elevated': '#f1f3f6',
    '--surface': '#dcdfe4',
    '--fg': '#1f1f23',
    '--muted': '#52525b',
    '--subtle': '#7a7a83',
    '--border': '#c2c5cc',
    '--border-strong': '#a8abb3',
    /* Brand lime stays the spirit of toorin but `#d9ff42` is invisible on
     * white. `#4d6b00` is the same hue rotated darker — it reads as a
     * crisp olive-green on light backgrounds and still pairs with the
     * dark theme's neon-lime visually. */
    '--accent': '#4d6b00',
    '--accent-fg': '#ffffff',
    '--accent-soft': 'rgba(77, 107, 0, 0.16)',
    '--ok': '#15803d',
    '--warn': '#b45309',
    '--danger': '#b91c1c',
    '--hover': '#d3d6dc',
    '--pressed': '#bfc2c9',
    '--shadow-card': '0 1px 2px rgba(15, 23, 42, 0.08), 0 6px 16px -4px rgba(15, 23, 42, 0.12)',
    '--shadow-pop': '0 10px 32px rgba(15, 23, 42, 0.18)',
    '--md-blue': '#1d4ed8',
    '--md-purple': '#6d28d9',
    /* Tab palette tuned for legibility on light `--bg`: deeper, more
     * saturated hues than the dark theme uses. Same slot order so
     * Alt+1 / Alt+2 keep their identity colours across themes. */
    '--tab-1': '#4d6b00',
    '--tab-2': '#0369a1',
    '--tab-3': '#c2410c',
    '--tab-4': '#6d28d9',
    '--tab-5': '#047857',
    '--tab-6': '#be185d',
    '--tab-7': '#a16207',
    '--tab-8': '#b91c1c'
  }
};
