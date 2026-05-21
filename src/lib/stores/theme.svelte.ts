import { config } from './config.svelte';
import { themes, getTheme, applyThemeVars } from '$lib/themes';

const STORAGE_KEY = 'toorin:theme';

class ThemeStore {
  current = $state<string>('dark');

  init() {
    let initial: string = 'dark';
    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      if (saved && saved in themes) {
        initial = saved;
      } else if (config.current.theme in themes) {
        initial = config.current.theme;
      }
    } catch {
      /* localStorage unavailable */
    }
    this.apply(initial);
  }

  /**
   * Binary dark/light toggle — used by the titlebar button so a user who
   * just wants "dark vs light" doesn't get a 5-step rotation when they
   * install more themes.
   */
  toggleDarkLight() {
    const cur = getTheme(this.current);
    // Prefer the first registered theme of the opposite mode.
    const target = Object.values(themes).find((t) => t.mode !== cur.mode);
    if (target) this.set(target.name);
  }

  /**
   * Cycle through every registered theme — used by the `cycle_theme`
   * palette command. Adding themes to the registry automatically extends
   * the cycle.
   */
  cycle() {
    const names = Object.keys(themes);
    const idx = names.indexOf(this.current);
    this.set(names[(idx + 1) % names.length]);
  }

  /** Back-compat alias — keeps `toggle_theme` action label "Toggle Dark/Light". */
  toggle() {
    this.toggleDarkLight();
  }

  set(name: string) {
    if (!(name in themes)) return;
    if (name === this.current) return;
    this.apply(name);
    try {
      localStorage.setItem(STORAGE_KEY, name);
    } catch {
      /* ignore */
    }
  }

  private apply(name: string) {
    this.current = name;
    if (typeof document !== 'undefined') {
      const t = getTheme(name);
      for (const known of Object.keys(themes)) {
        document.documentElement.classList.remove(known);
      }
      document.documentElement.classList.remove('light', 'dark');
      document.documentElement.classList.add(t.mode);
      document.documentElement.classList.add(name);
      applyThemeVars(t);
    }
  }
}

export const theme = new ThemeStore();
