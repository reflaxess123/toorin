export type CursorStyle = 'bar' | 'block' | 'underline';

export interface ProfileEntry {
  id: string;
  label?: string | null;
  shell: string;
  'shell-args'?: string[];
  cwd?: string | null;
  env?: Record<string, string> | null;
  icon?: string | null;
}

export interface Config {
  'font-family': string;
  'font-size': number;
  'line-height': number;
  'cursor-style': CursorStyle;
  'cursor-blink': boolean;
  'scrollback': number;
  'shell': string;
  'shell-args': string[];
  'theme': string;
  'background'?: string | null;
  'foreground'?: string | null;
  'cursor-color'?: string | null;
  'accent'?: string | null;
  'padding-x': number;
  'padding-y': number;
  'keybinds': Record<string, string>;
  /** User-defined profiles from `[[profiles]]` TOML tables. */
  'profiles'?: ProfileEntry[];
}

export const FALLBACK_CONFIG: Config = {
  'font-family': 'JetBrainsMono NFM',
  'font-size': 16,
  'line-height': 1.2,
  'cursor-style': 'bar',
  'cursor-blink': true,
  'scrollback': 10_000,
  'shell': 'pwsh.exe',
  'shell-args': ['-NoLogo'],
  'theme': 'dark',
  'padding-x': 12,
  'padding-y': 8,
  'keybinds': {
    'ctrl+shift+t': 'new_tab',
    'ctrl+shift+w': 'close_pane',
    'ctrl+w': 'close_pane',
    'ctrl+shift+d': 'split_h',
    'ctrl+shift+e': 'split_v',
    'ctrl+shift+p': 'palette_open',
    'ctrl+f': 'search',
    'ctrl+,': 'open_config',
    'ctrl+shift+r': 'reload_config',
    'ctrl+shift+l': 'toggle_theme',
    'ctrl+tab': 'next_tab',
    'ctrl+shift+tab': 'prev_tab',
    'alt+1': 'switch_tab:0',
    'alt+2': 'switch_tab:1',
    'alt+3': 'switch_tab:2',
    'alt+4': 'switch_tab:3',
    'alt+5': 'switch_tab:4',
    'alt+6': 'switch_tab:5',
    'alt+7': 'switch_tab:6',
    'alt+8': 'switch_tab:7',
    'alt+9': 'switch_tab:8'
  },
  'profiles': []
};
