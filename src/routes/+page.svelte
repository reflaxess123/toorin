<script lang="ts">
  import { onMount } from 'svelte';
  import Titlebar from '$lib/components/Titlebar.svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import PaneNode from '$lib/components/PaneNode.svelte';
  import Terminal from '$lib/components/Terminal.svelte';
  import CommandPalette from '$lib/components/CommandPalette.svelte';
  import SearchBar from '$lib/components/SearchBar.svelte';
  import Toast from '$lib/components/Toast.svelte';
  import { tabs, collectLeaves } from '$lib/stores/tabs.svelte';
  import { config } from '$lib/stores/config.svelte';
  import { theme } from '$lib/stores/theme.svelte';
  import { leafRects } from '$lib/stores/leaf_rects.svelte';
  import { handleGlobalKeydown } from '$lib/keybinds';
  import { api } from '$lib/tauri';

  let ready = $state(false);
  let panesEl: HTMLElement | undefined = $state();
  let mountedLeafIds = $state<Record<string, true>>({});

  $effect(() => {
    leafRects.setContainer(panesEl ?? null);
  });

  const allLeaves = $derived(
    tabs.list.flatMap((tab) =>
      collectLeaves(tab.root).map((leaf) => ({
        tabId: tab.id,
        leafId: leaf.id,
        profileId: tab.profileId
      }))
    )
  );
  const activeLeaves = $derived(
    tabs.active
      ? collectLeaves(tabs.active.root).map((leaf) => ({
          tabId: tabs.active!.id,
          leafId: leaf.id,
          profileId: tabs.active!.profileId
        }))
      : []
  );
  const mountedLeaves = $derived(allLeaves.filter((leaf) => mountedLeafIds[leaf.leafId]));

  $effect(() => {
    if (!ready) return;

    // Idempotent writes — `tabs.focusTick++` fires this effect because
    // `activeLeaves` reads `tabs.active`, but most of the time the
    // mounted-set is already up to date. Skipping no-op writes breaks
    // the propagation chain into the per-Terminal `$effect`s downstream.
    for (const leaf of activeLeaves) {
      if (!mountedLeafIds[leaf.leafId]) mountedLeafIds[leaf.leafId] = true;
    }

    const alive = new Set(allLeaves.map((leaf) => leaf.leafId));
    for (const leafId of Object.keys(mountedLeafIds)) {
      if (!alive.has(leafId)) delete mountedLeafIds[leafId];
    }
  });

  onMount(() => {
    (async () => {
      // theme.init() must run AFTER config.load() — see the comment in
      // +layout.svelte. If we initialised earlier we'd read FALLBACK_CONFIG
      // and miss a user's `theme = "tokyonight"` in config.toml.
      await config.load();
      theme.init();
      if (tabs.list.length === 0) tabs.add();
      ready = true;
    })();

    const onKey = (e: KeyboardEvent) => handleGlobalKeydown(e);
    document.addEventListener('keydown', onKey, true);
    return () => document.removeEventListener('keydown', onKey, true);
  });
</script>

<div class="app">
  <Titlebar />
  <div class="main">
    <Sidebar />
    <section class="panes" bind:this={panesEl}>
      {#if ready}
        {#each tabs.list as tab (tab.id)}
          <div class="pane" class:active={tab.id === tabs.activeId}>
            <PaneNode tabId={tab.id} node={tab.root} />
          </div>
        {/each}

        <div class="terminal-layer">
          {#each mountedLeaves as leaf (`${leaf.leafId}:${leaf.profileId}`)}
            {@const r = leafRects.rects[leaf.leafId]}
            {@const visible = leaf.tabId === tabs.activeId && r !== undefined}
            {@const focused =
              visible &&
              tabs.active?.activeLeafId === leaf.leafId &&
              (tabs.active?.root.kind === 'split' || false)}
            <div
              class="terminal-host"
              class:visible
              class:focused
              style:transform={r ? `translate(${r.x}px, ${r.y}px)` : 'translate(-9999px,-9999px)'}
              style:width={r ? `${r.w}px` : '0'}
              style:height={r ? `${r.h}px` : '0'}
            >
              <Terminal tabId={leaf.tabId} leafId={leaf.leafId} profileId={leaf.profileId} />
            </div>
          {/each}
        </div>

        {#if tabs.active}
          <SearchBar />
        {/if}
      {/if}
    </section>
  </div>
  <CommandPalette />
  {#if config.error}
    <Toast
      tone="error"
      message={config.error}
      actionLabel="Open config.toml"
      onAction={() => api.openConfigFile().catch(console.error)}
      onDismiss={() => config.dismissError()}
    />
  {:else if config.bridgeUnreachable}
    <Toast
      tone="warn"
      message="Tauri bridge unreachable — running with built-in defaults until reconnect."
      actionLabel="Retry"
      onAction={() => config.reload().catch(console.error)}
      onDismiss={() => {
        config.bridgeUnreachable = false;
      }}
    />
  {/if}
</div>

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    color: var(--fg);
    overflow: hidden;
    border-radius: 8px;
    border: 1px solid var(--border);
    position: relative;
  }
  .main {
    flex: 1;
    min-height: 0;
    display: flex;
    background: transparent;
    position: relative;
    z-index: 1;
  }
  .panes {
    flex: 1;
    min-width: 0;
    position: relative;
    background: transparent;
  }
  .pane {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .pane.active {
    pointer-events: auto;
    z-index: 1;
  }
  .terminal-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 2;
  }
  .terminal-host {
    position: absolute;
    top: 0;
    left: 0;
    visibility: hidden;
    pointer-events: none;
    will-change: transform;
  }
  .terminal-host.visible {
    visibility: visible;
    pointer-events: auto;
  }
  /* Active-pane indicator: only shows in split layouts (single-leaf tabs
   * have no ambiguity about where keystrokes go). 1px inset accent ring
   * survives the xterm-viewport's transparent background. */
  .terminal-host.focused::after {
    content: '';
    position: absolute;
    inset: 0;
    pointer-events: none;
    box-shadow: inset 0 0 0 1px var(--accent);
    border-radius: 4px;
  }
</style>
