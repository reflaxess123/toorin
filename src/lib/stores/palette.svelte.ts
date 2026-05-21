const RECENTS_KEY = 'toorin:palette-recents';
const RECENTS_CAP = 10;

class PaletteStore {
  open = $state(false);
  /** Most recently invoked command ids, newest first. Persists across runs. */
  recents = $state<string[]>(loadRecents());

  show() {
    this.open = true;
  }
  hide() {
    this.open = false;
  }
  toggle() {
    this.open = !this.open;
  }

  /**
   * Records a freshly invoked command id so the palette can boost it next
   * time. Called from CommandPalette.run().
   */
  record(id: string) {
    const next = [id, ...this.recents.filter((x) => x !== id)].slice(0, RECENTS_CAP);
    this.recents = next;
    try {
      localStorage.setItem(RECENTS_KEY, JSON.stringify(next));
    } catch {
      /* ignore */
    }
  }
}

function loadRecents(): string[] {
  if (typeof localStorage === 'undefined') return [];
  try {
    const raw = localStorage.getItem(RECENTS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed) && parsed.every((x) => typeof x === 'string')) {
      return parsed.slice(0, RECENTS_CAP);
    }
  } catch {
    /* corrupt — ignore */
  }
  return [];
}

export const palette = new PaletteStore();
