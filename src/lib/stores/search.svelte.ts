import type { SearchAddon } from '@xterm/addon-search';
import { tabs } from './tabs.svelte';
import { theme } from './theme.svelte';
import { getTheme } from '$lib/themes';

class SearchStore {
  open = $state(false);
  query = $state('');
  total = $state(0);
  current = $state(0);

  private addons = new Map<string, SearchAddon>();
  /** Disposables for `onDidChangeResults` listeners — kept so unregister
   *  actually detaches. Without this, HMR / profile changes leak listeners
   *  on disposed addons and stale `current/total` writes from previously
   *  active leaves continue updating the search-bar counter. */
  private disposers = new Map<string, () => void>();

  registerAddon(leafId: string, addon: SearchAddon) {
    // If a previous addon for this leafId is still around (re-register on
    // remount), dispose it first before overwriting the map entry.
    this.disposers.get(leafId)?.();
    this.addons.set(leafId, addon);
    const d = addon.onDidChangeResults(({ resultIndex, resultCount }) => {
      // Stale-fire guard — another addon may have replaced this one in the
      // window between dispose call and listener removal.
      if (this.addons.get(leafId) !== addon) return;
      this.current = resultIndex + 1;
      this.total = resultCount;
    });
    this.disposers.set(leafId, () => d.dispose());
  }

  unregisterAddon(leafId: string) {
    this.disposers.get(leafId)?.();
    this.disposers.delete(leafId);
    this.addons.delete(leafId);
  }

  show() {
    this.open = true;
  }

  hide() {
    this.open = false;
    this.query = '';
    this.current = 0;
    this.total = 0;
    for (const addon of this.addons.values()) {
      try {
        addon.clearDecorations();
      } catch {
        /* */
      }
    }
  }

  toggle() {
    if (this.open) this.hide();
    else this.show();
  }

  private decorations() {
    return getTheme(theme.current).search;
  }

  private active(): SearchAddon | null {
    const tab = tabs.active;
    if (!tab) return null;
    return this.addons.get(tab.activeLeafId) ?? null;
  }

  search(q: string) {
    this.query = q;
    const addon = this.active();
    if (!addon) return;
    if (!q) {
      try {
        addon.clearDecorations();
      } catch {
        /* */
      }
      this.current = 0;
      this.total = 0;
      return;
    }
    addon.findNext(q, { decorations: this.decorations(), incremental: true });
  }

  next() {
    const addon = this.active();
    if (!addon || !this.query) return;
    addon.findNext(this.query, { decorations: this.decorations() });
  }

  prev() {
    const addon = this.active();
    if (!addon || !this.query) return;
    addon.findPrevious(this.query, { decorations: this.decorations() });
  }
}

export const search = new SearchStore();
