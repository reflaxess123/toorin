import { api } from '$lib/tauri';
import {
  collectLeaves,
  firstLeaf,
  removeLeaf,
  replaceLeaf,
  setRatio,
  type LeafNode,
  type PaneNode,
  type SplitNode
} from '$lib/tabs/tree';
import { DEFAULT_PROFILE_ID } from '$lib/profiles';

export { collectLeaves };
export type { LeafNode, PaneNode, SplitNode };

const FOCUS_HISTORY_CAP = 32;

export type Tab = {
  id: string;
  name: string;
  root: PaneNode;
  activeLeafId: string;
  focusHistory: string[];
  profileId: string;
};

function pushHistory(history: string[], id: string): string[] {
  const next = history.filter((h) => h !== id);
  next.push(id);
  return next.length > FOCUS_HISTORY_CAP ? next.slice(-FOCUS_HISTORY_CAP) : next;
}

class TabsStore {
  list = $state<Tab[]>([]);
  activeId = $state<string | null>(null);
  ptyByLeaf = $state<Record<string, string>>({});
  /**
   * Monotonically increasing focus signal. `+page.svelte` watches this and
   * dispatches `term.focus()` to the matching Terminal — gives us a way to
   * focus the xterm when only `visibility` changed (IntersectionObserver
   * doesn't fire for that).
   */
  focusTick = $state(0);

  get active(): Tab | null {
    return this.list.find((t) => t.id === this.activeId) ?? null;
  }

  add(name?: string, profileId: string = DEFAULT_PROFILE_ID): Tab {
    const leafId = crypto.randomUUID();
    const tab: Tab = {
      id: crypto.randomUUID(),
      name: name ?? `tab ${this.list.length + 1}`,
      root: { kind: 'leaf', id: leafId },
      activeLeafId: leafId,
      focusHistory: [leafId],
      profileId
    };
    this.list.push(tab);
    this.activate(tab.id);
    return tab;
  }

  /** Sets activeId AND signals a focus event so listeners can refocus. */
  activate(tabId: string) {
    if (this.list.findIndex((t) => t.id === tabId) === -1) return;
    this.activeId = tabId;
    this.focusTick += 1;
  }

  close(tabId: string) {
    const idx = this.list.findIndex((t) => t.id === tabId);
    if (idx === -1) return;

    const tab = this.list[idx];
    for (const leaf of collectLeaves(tab.root)) {
      const ptyId = this.ptyByLeaf[leaf.id];
      if (ptyId) {
        api.ptyKill(ptyId).catch(() => {});
        delete this.ptyByLeaf[leaf.id];
      }
    }

    this.list.splice(idx, 1);
    // Don't leave the user with an empty window — spawn a fresh tab on the
    // default profile if they just closed the last one. They can always
    // Alt+F4 / close the window if they actually want to exit.
    if (this.list.length === 0) {
      this.activeId = null;
      this.add();
      return;
    }
    if (this.activeId === tabId) {
      const next = this.list[Math.min(idx, this.list.length - 1)]?.id ?? null;
      this.activeId = next;
      if (next) this.focusTick += 1;
    }
  }

  closeActive() {
    if (this.activeId) this.close(this.activeId);
  }

  switchTo(idx: number) {
    if (idx < 0 || idx >= this.list.length) return;
    this.activate(this.list[idx].id);
  }

  next() {
    if (this.list.length < 2) return;
    const cur = this.list.findIndex((t) => t.id === this.activeId);
    this.activate(this.list[cur === -1 ? 0 : (cur + 1) % this.list.length].id);
  }

  prev() {
    if (this.list.length < 2) return;
    const cur = this.list.findIndex((t) => t.id === this.activeId);
    this.activate(this.list[cur === -1 ? 0 : (cur - 1 + this.list.length) % this.list.length].id);
  }

  splitActive(dir: 'h' | 'v') {
    const tab = this.active;
    if (!tab) return;
    const newLeafId = crypto.randomUUID();
    tab.root = replaceLeaf(tab.root, tab.activeLeafId, {
      kind: 'split',
      id: crypto.randomUUID(),
      direction: dir,
      ratio: 0.5,
      first: { kind: 'leaf', id: tab.activeLeafId },
      second: { kind: 'leaf', id: newLeafId }
    });
    tab.activeLeafId = newLeafId;
    tab.focusHistory = pushHistory(tab.focusHistory, newLeafId);
    this.focusTick += 1;
  }

  closeActiveLeaf() {
    const tab = this.active;
    if (!tab) return;
    if (tab.root.kind === 'leaf' && tab.root.id === tab.activeLeafId) {
      this.close(tab.id);
      return;
    }
    const closingId = tab.activeLeafId;
    const closingPty = this.ptyByLeaf[closingId];
    if (closingPty) {
      api.ptyKill(closingPty).catch(() => {});
      delete this.ptyByLeaf[closingId];
    }
    const newRoot = removeLeaf(tab.root, closingId);
    if (newRoot === null) {
      this.close(tab.id);
      return;
    }
    tab.root = newRoot;
    const surviving = new Set(collectLeaves(newRoot).map((l) => l.id));
    tab.focusHistory = tab.focusHistory.filter((id) => id !== closingId && surviving.has(id));
    const last = tab.focusHistory[tab.focusHistory.length - 1];
    tab.activeLeafId = last ?? firstLeaf(newRoot).id;
    if (!last) tab.focusHistory.push(tab.activeLeafId);
    this.focusTick += 1;
  }

  focusLeaf(tabId: string, leafId: string) {
    const tab = this.list.find((t) => t.id === tabId);
    if (!tab) return;
    tab.activeLeafId = leafId;
    tab.focusHistory = pushHistory(tab.focusHistory, leafId);
    this.focusTick += 1;
  }

  setSplitRatio(tabId: string, splitId: string, ratio: number) {
    const tab = this.list.find((t) => t.id === tabId);
    if (!tab) return;
    tab.root = setRatio(tab.root, splitId, ratio);
  }

  setPtyId(leafId: string, ptyId: string) {
    this.ptyByLeaf[leafId] = ptyId;
  }

  clearPtyId(leafId: string) {
    delete this.ptyByLeaf[leafId];
  }

  /**
   * Changes the shell profile for `tabId`. Kills every existing PTY in the
   * tab's leaves and rotates each leaf id so the next mount cycle picks up
   * the new profile. The Terminal component is keyed on `${leafId}:${profileId}`
   * in `+page.svelte`, which re-keys the rotated leaves and triggers a fresh
   * `pty_spawn` with the new shell.
   */
  changeProfile(tabId: string, profileId: string) {
    const tab = this.list.find((t) => t.id === tabId);
    if (!tab) return;
    for (const leaf of collectLeaves(tab.root)) {
      const ptyId = this.ptyByLeaf[leaf.id];
      if (ptyId) api.ptyKill(ptyId).catch(() => {});
      delete this.ptyByLeaf[leaf.id];
    }
    // Rotate every leaf id so Svelte unmounts/remounts each Terminal with
    // fresh state. The tree shape (splits + ratios) is preserved.
    const idMap = new Map<string, string>();
    const rotate = (node: PaneNode): PaneNode => {
      if (node.kind === 'leaf') {
        const fresh = crypto.randomUUID();
        idMap.set(node.id, fresh);
        return { kind: 'leaf', id: fresh };
      }
      return { ...node, first: rotate(node.first), second: rotate(node.second) };
    };
    tab.root = rotate(tab.root);
    tab.activeLeafId = idMap.get(tab.activeLeafId) ?? firstLeaf(tab.root).id;
    tab.focusHistory = tab.focusHistory
      .map((id) => idMap.get(id))
      .filter((id): id is string => Boolean(id));
    if (tab.focusHistory.length === 0) tab.focusHistory.push(tab.activeLeafId);
    tab.profileId = profileId;
    this.focusTick += 1;
  }
}

export const tabs = new TabsStore();
