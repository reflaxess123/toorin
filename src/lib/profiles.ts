import { SHELLS, type ShellDef } from './shells';
import { config } from './stores/config.svelte';

/**
 * Profile = "named launch config for a new tab".
 *
 * Extra fields (`env`, `themeOverride`, `fontOverride`, `icon`) are reserved
 * for upcoming features (per-profile theme, font, SSH/WSL templates). They
 * are passed through `lib/tauri.ts::ptySpawn` unmodified so adding UI for
 * them later is a single-file change.
 */
export type Profile = {
  id: string;
  label: string;
  shell: string;
  shellArgs: string[];
  cwd?: string;
  /** Extra env vars merged into the spawned shell. */
  env?: Record<string, string>;
  /** Theme id to apply while this tab is focused. (Unwired in UI yet.) */
  themeOverride?: string;
  /** Font overrides. (Unwired in UI yet.) */
  fontOverride?: { family?: string; size?: number };
  /** Icon name for sidebar / picker. (Unwired in UI yet.) */
  icon?: string;
};

/** Hardcoded shells from `shells.ts` — always available regardless of config. */
const BUILTIN_PROFILES: Profile[] = SHELLS.map((s: ShellDef) => ({
  id: s.id,
  label: s.label,
  shell: s.command,
  shellArgs: [...s.defaultArgs]
}));

/**
 * Returns every profile reachable to the user: built-in shells + any
 * `[[profiles]]` entries declared in their `config.toml`. User entries
 * with the same `id` as a built-in take precedence (they can override the
 * label / args / env / cwd of `wsl` etc. by re-declaring it).
 *
 * Re-evaluated on every change of `config.current.profiles` (Ctrl+Shift+R
 * reload writes a new array reference). Identity-keyed memoization saves
 * the per-call O(n) merge — callers like `filterCommands` and `findProfile`
 * hit this dozens of times per keystroke through the command palette.
 */
let cache: Profile[] | null = null;
let lastUserRef: unknown = Symbol('uninitialised');

export function getProfiles(): Profile[] {
  const userEntries = config.current.profiles ?? [];
  if (cache !== null && userEntries === lastUserRef) {
    return cache;
  }
  lastUserRef = userEntries;
  const userIds = new Set(userEntries.map((p) => p.id));
  const userProfiles: Profile[] = userEntries.map((p) => ({
    id: p.id,
    label: p.label ?? p.id,
    shell: p.shell,
    shellArgs: p['shell-args'] ?? [],
    cwd: p.cwd ?? undefined,
    env: p.env ?? undefined,
    icon: p.icon ?? undefined
  }));
  cache = [...BUILTIN_PROFILES.filter((p) => !userIds.has(p.id)), ...userProfiles];
  return cache;
}

/** Legacy alias — kept so tests/imports continue to work. */
export const PROFILES = BUILTIN_PROFILES;

export function findProfile(id: string): Profile | undefined {
  return getProfiles().find((p) => p.id === id);
}

export const DEFAULT_PROFILE_ID = 'pwsh';
