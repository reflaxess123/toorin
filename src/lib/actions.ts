import { tabs } from './stores/tabs.svelte';
import { palette } from './stores/palette.svelte';
import { theme } from './stores/theme.svelte';
import { search } from './stores/search.svelte';
import { config } from './stores/config.svelte';
import { api } from './tauri';
import { getProfiles, findProfile } from './profiles';

type ParametricAction = {
  base: string;
  arg?: string;
};

export function parseAction(id: string): ParametricAction {
  const colon = id.indexOf(':');
  if (colon < 0) return { base: id };
  return { base: id.slice(0, colon), arg: id.slice(colon + 1) };
}

/**
 * Semantic kind of the optional `:arg` for parametric actions. Used by the
 * future keybind editor UI to render the right control (profile picker /
 * integer field / free-form text).
 */
type ArgKind = 'none' | 'profile' | 'integer' | 'string';

export type Action = {
  id: string;
  label: string;
  exec: (arg?: string) => void | Promise<void>;
  hidden?: boolean;
  argKind?: ArgKind;
  expand?: () => Array<{ value: string; label: string }>;
};

export const ACTIONS: Record<string, Action> = {
  new_tab: {
    id: 'new_tab',
    label: 'New Tab',
    argKind: 'profile',
    exec: (profileId) => {
      tabs.add(undefined, profileId);
    },
    expand: () =>
      getProfiles().map((p) => ({ value: p.id, label: `New Tab — ${p.label}` }))
  },
  change_profile: {
    id: 'change_profile',
    label: 'Change Tab Shell',
    argKind: 'profile',
    exec: (profileId) => {
      const tab = tabs.active;
      if (!tab || !profileId) return;
      tabs.changeProfile(tab.id, profileId);
    },
    expand: () =>
      getProfiles().map((p) => ({ value: p.id, label: `Change Tab Shell — ${p.label}` }))
  },
  close_tab: {
    id: 'close_tab',
    label: 'Close Tab',
    exec: () => {
      tabs.closeActive();
    },
    hidden: true
  },
  close_pane: {
    id: 'close_pane',
    label: 'Close Pane',
    exec: () => {
      tabs.closeActiveLeaf();
    }
  },
  split_h: {
    id: 'split_h',
    label: 'Split Pane Horizontally',
    exec: () => {
      tabs.splitActive('h');
    }
  },
  split_v: {
    id: 'split_v',
    label: 'Split Pane Vertically',
    exec: () => {
      tabs.splitActive('v');
    }
  },
  palette_open: {
    id: 'palette_open',
    label: 'Open Command Palette',
    exec: () => {
      palette.toggle();
    },
    hidden: true
  },
  search: {
    id: 'search',
    label: 'Find in Scrollback',
    exec: () => {
      search.show();
    }
  },
  toggle_theme: {
    id: 'toggle_theme',
    label: 'Toggle Dark / Light',
    exec: () => {
      theme.toggleDarkLight();
    }
  },
  cycle_theme: {
    id: 'cycle_theme',
    label: 'Cycle Theme',
    exec: () => {
      theme.cycle();
    }
  },
  next_tab: {
    id: 'next_tab',
    label: 'Next Tab',
    exec: () => {
      tabs.next();
    }
  },
  prev_tab: {
    id: 'prev_tab',
    label: 'Previous Tab',
    exec: () => {
      tabs.prev();
    }
  },
  switch_tab: {
    id: 'switch_tab',
    label: 'Switch Tab',
    argKind: 'integer',
    exec: (arg) => {
      const idx = parseInt(arg ?? '', 10);
      if (Number.isFinite(idx)) tabs.switchTo(idx);
    },
    hidden: true
  },
  reload_config: {
    id: 'reload_config',
    label: 'Reload Config from Disk',
    exec: async () => {
      await config.reload();
    }
  },
  open_config: {
    id: 'open_config',
    label: 'Open Config File in Editor',
    exec: async () => {
      try {
        await api.openConfigFile();
      } catch (e) {
        console.error('[toorin] open_config_file failed:', e);
      }
    }
  }
};

const ALIASES: Record<string, string> = {
  split_horizontal: 'split_h',
  split_vertical: 'split_v',
  open_palette: 'palette_open',
  command_palette: 'palette_open',
  find: 'search',
  search_open: 'search',
  open_settings: 'open_config',
  settings: 'open_config'
};

// NOTE: Default keybinds live in three sources now:
//   1. Rust `default_keybinds()` (src-tauri/src/config.rs) — authoritative
//      for fresh-install seed.
//   2. SAMPLE_CONFIG in the same file — what users see in their generated
//      config.toml; must mirror #1.
//   3. FALLBACK_CONFIG.keybinds in src/lib/config.ts — what the frontend
//      uses if the Tauri bridge fails to deliver a config.
// We previously had a 4th copy here, but it was never imported and rotted
// silently into drift. Removed — see the three sources above for the truth.

export function resolveAction(id: string): string {
  return ALIASES[id] ?? id;
}

export function executeAction(rawId: string): boolean {
  const resolved = resolveAction(rawId);
  const { base, arg } = parseAction(resolved);
  const action = ACTIONS[base];
  if (!action) return false;
  void action.exec(arg);
  return true;
}

export function hotkeyForAction(actionId: string): string | undefined {
  const target = resolveAction(actionId);
  const tp = parseAction(target);
  const combo = Object.entries(config.current.keybinds).find(([, action]) => {
    const p = parseAction(resolveAction(action));
    return p.base === tp.base && p.arg === tp.arg;
  })?.[0];
  if (!combo) return undefined;
  return combo
    .split('+')
    .map((part) => {
      if (part.length === 1) return part.toUpperCase();
      return part.charAt(0).toUpperCase() + part.slice(1);
    })
    .join('+');
}

/**
 * Maps `switch_tab:0` → `"Switch Tab — 1"`, `new_tab:wsl` → `"New Tab — WSL"`,
 * `close_pane` → `"Close Pane"`. Used by settings to render the keybind list
 * legibly.
 */
export function describeActionId(id: string): string {
  const { base, arg } = parseAction(resolveAction(id));
  const action = ACTIONS[base];
  if (!action) return id;
  if (arg === undefined) return action.label;
  if (action.argKind === 'integer') {
    const idx = parseInt(arg, 10);
    if (Number.isFinite(idx)) return `${action.label} — ${idx + 1}`;
  }
  if (action.argKind === 'profile') {
    const profile = findProfile(arg);
    if (profile) return `${action.label} — ${profile.label}`;
  }
  return `${action.label} — ${arg}`;
}
