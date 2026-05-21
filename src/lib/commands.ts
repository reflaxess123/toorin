import { ACTIONS, hotkeyForAction } from './actions';
import { tabs } from './stores/tabs.svelte';
import { palette } from './stores/palette.svelte';

export type Command = {
  id: string;
  label: string;
  hotkey?: string;
  exec: () => void | Promise<void>;
  /** Lower = top of the list. Used to group sources visually. */
  priority?: number;
};

/**
 * A `CommandSource` produces palette entries lazily (every open, or on
 * query change). Built-in sources: static actions, expanded parametric
 * actions, dynamic tab list. Third sources (recents/snippets/plugins) can
 * be registered later by pushing to `sources`.
 */
export interface CommandSource {
  list(query: string): Command[] | Promise<Command[]>;
  /** Lower = earlier in the merged result. Default 100. */
  priority?: number;
}

/** Source 1: every visible action + its `expand()` children. */
const actionsSource: CommandSource = {
  priority: 100,
  list: () => {
    const out: Command[] = [];
    for (const action of Object.values(ACTIONS)) {
      if (action.hidden) continue;
      if (action.expand) {
        // Parametric — expand into one row per param. Hotkey reads the
        // user's live keybinds so palette stays in sync with config.
        for (const item of action.expand()) {
          const fullId = `${action.id}:${item.value}`;
          out.push({
            id: fullId,
            label: item.label,
            hotkey: hotkeyForAction(fullId),
            exec: () => action.exec(item.value)
          });
        }
      } else {
        out.push({
          id: action.id,
          label: action.label,
          hotkey: hotkeyForAction(action.id),
          exec: () => action.exec()
        });
      }
    }
    return out;
  }
};

/** Source 2: every live tab — supports "Switch to tab: foo". */
const tabsSource: CommandSource = {
  priority: 200,
  list: () => {
    return tabs.list.map((tab, idx) => ({
      id: `switch_tab:${idx}`,
      label: `Switch to Tab — ${tab.name}`,
      hotkey: hotkeyForAction(`switch_tab:${idx}`),
      exec: () => tabs.switchTo(idx)
    }));
  }
};

const sources: CommandSource[] = [actionsSource, tabsSource];

/** Push a new source onto the palette. Plugins / future skill packs hook here. */
export function registerSource(src: CommandSource) {
  sources.push(src);
}

function fuzzyScore(query: string, target: string): number {
  if (target.startsWith(query)) return 1000 - target.length;
  let qi = 0;
  let score = 0;
  let lastMatch = -1;
  for (let i = 0; i < target.length && qi < query.length; i++) {
    if (target[i] === query[qi]) {
      score += i === lastMatch + 1 ? 3 : 1;
      lastMatch = i;
      qi++;
    }
  }
  if (qi !== query.length) return 0;
  return score;
}

const RECENTS_BOOST = 500;

/**
 * Cmds-cache: каждый keystroke в палитре раньше вызывал `src.list('')` для
 * всех источников, что для actionsSource означает обход ACTIONS + expand()
 * по каждому параметрическому action (профили, табы). На 50+ командах это
 * ощутимо при быстром вводе. Кэшируем по сигнатуре источников — tabs.list
 * мутируется через push/splice (identity та же), так что чистый ===-чек не
 * работает; считаем дешёвую signature-строку по id+label.
 */
let cmdsCache: Command[] | null = null;
let cmdsCacheKey = '';

function sourcesSignature(): string {
  const tabSig = tabs.list.map((t) => `${t.id}:${t.name}`).join('|');
  const recentsSig = palette.recents.join('|');
  return `${tabSig}#${recentsSig}#${Object.keys(ACTIONS).length}`;
}

function collectCmds(): Command[] {
  const key = sourcesSignature();
  if (cmdsCache !== null && key === cmdsCacheKey) return cmdsCache;
  const cmds: Command[] = [];
  for (const src of sources) {
    const result = src.list('');
    if (Array.isArray(result)) cmds.push(...result);
  }
  cmdsCache = cmds;
  cmdsCacheKey = key;
  return cmds;
}

export function filterCommands(query: string): Command[] {
  const cmds = collectCmds();
  const recents = palette.recents;
  const recencyRank = (id: string) => {
    const idx = recents.indexOf(id);
    return idx === -1 ? 0 : recents.length - idx;
  };
  const q = query.trim().toLowerCase();
  if (!q) {
    return [...cmds].sort((a, b) => recencyRank(b.id) - recencyRank(a.id));
  }
  return cmds
    .map((cmd) => {
      const base = fuzzyScore(q, cmd.label.toLowerCase());
      if (base <= 0) return null;
      const boost = recencyRank(cmd.id) * RECENTS_BOOST;
      return { cmd, score: base + boost };
    })
    .filter((entry): entry is { cmd: Command; score: number } => entry !== null)
    .sort((a, b) => b.score - a.score)
    .map(({ cmd }) => cmd);
}
