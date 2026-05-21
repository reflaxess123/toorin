import { beforeEach, describe, expect, test, vi } from 'vitest';

// Mock the Tauri api so tests don't blow up on import (no Tauri bridge in jsdom).
vi.mock('$lib/tauri', () => ({
  api: {
    ptyKill: vi.fn().mockResolvedValue(undefined),
    ptyWrite: vi.fn(),
    ptyResize: vi.fn(),
    ptySpawn: vi.fn()
  }
}));

import { tabs, collectLeaves } from './tabs.svelte';
import { api } from '$lib/tauri';

function reset() {
  tabs.list = [];
  tabs.activeId = null;
  tabs.ptyByLeaf = {};
  tabs.focusTick = 0;
  vi.clearAllMocks();
}

describe('TabsStore', () => {
  beforeEach(reset);

  test('add creates a tab with default profile', () => {
    const t = tabs.add();
    expect(tabs.list).toHaveLength(1);
    expect(tabs.activeId).toBe(t.id);
    expect(t.profileId).toBe('pwsh');
    expect(t.root.kind).toBe('leaf');
  });

  test('add with explicit profile', () => {
    const t = tabs.add(undefined, 'cmd');
    expect(t.profileId).toBe('cmd');
  });

  test('activate sets activeId and bumps focusTick', () => {
    const a = tabs.add();
    const b = tabs.add();
    const before = tabs.focusTick;
    tabs.activate(a.id);
    expect(tabs.activeId).toBe(a.id);
    expect(tabs.focusTick).toBeGreaterThan(before);
  });

  test('splitActive grows the tree and focuses new leaf', () => {
    const t = tabs.add();
    tabs.splitActive('h');
    const leaves = collectLeaves(t.root);
    expect(leaves).toHaveLength(2);
    expect(t.activeLeafId).toBe(leaves[1].id);
  });

  test('close kills every pty in the closed tab', () => {
    // Open two tabs so closing the first one doesn't trigger the
    // "last tab → spawn a fresh one" behaviour, which would otherwise
    // confound this test's PTY-kill assertions.
    const guard = tabs.add();
    const t = tabs.add();
    tabs.splitActive('h');
    const leaves = collectLeaves(t.root);
    tabs.setPtyId(leaves[0].id, 'pty-a');
    tabs.setPtyId(leaves[1].id, 'pty-b');

    tabs.close(t.id);

    expect(api.ptyKill).toHaveBeenCalledWith('pty-a');
    expect(api.ptyKill).toHaveBeenCalledWith('pty-b');
    expect(tabs.list).toHaveLength(1);
    expect(tabs.list[0].id).toBe(guard.id);
  });

  test('close on the last tab auto-spawns a replacement', () => {
    const t = tabs.add();
    tabs.close(t.id);
    expect(tabs.list).toHaveLength(1);
    expect(tabs.list[0].id).not.toBe(t.id);
  });

  test('closeActiveLeaf collapses split when one leaf remains', () => {
    const t = tabs.add();
    tabs.splitActive('h');
    const leaves = collectLeaves(t.root);
    const survivor = leaves[0].id;
    tabs.activate(t.id);
    t.activeLeafId = leaves[1].id;

    tabs.closeActiveLeaf();

    expect(t.root.kind).toBe('leaf');
    if (t.root.kind === 'leaf') {
      expect(t.root.id).toBe(survivor);
    }
  });

  test('changeProfile rotates leaf ids and updates profileId', () => {
    const t = tabs.add(undefined, 'powershell');
    tabs.splitActive('v');
    const oldIds = collectLeaves(t.root).map((l) => l.id);
    tabs.setPtyId(oldIds[0], 'pty-x');
    tabs.setPtyId(oldIds[1], 'pty-y');

    tabs.changeProfile(t.id, 'cmd');

    const newIds = collectLeaves(t.root).map((l) => l.id);
    expect(newIds).toHaveLength(2);
    // Every old id should have been rotated.
    for (const id of oldIds) {
      expect(newIds).not.toContain(id);
    }
    expect(t.profileId).toBe('cmd');
    // Old PTYs were killed and their map entries cleared.
    expect(api.ptyKill).toHaveBeenCalledWith('pty-x');
    expect(api.ptyKill).toHaveBeenCalledWith('pty-y');
    expect(tabs.ptyByLeaf[oldIds[0]]).toBeUndefined();
  });

  test('focusLeaf updates active leaf and bumps focusTick', () => {
    const t = tabs.add();
    tabs.splitActive('h');
    const leaves = collectLeaves(t.root);
    const before = tabs.focusTick;
    tabs.focusLeaf(t.id, leaves[0].id);
    expect(t.activeLeafId).toBe(leaves[0].id);
    expect(tabs.focusTick).toBeGreaterThan(before);
  });
});
