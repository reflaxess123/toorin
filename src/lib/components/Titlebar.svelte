<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import type { Window as TauriWindow } from '@tauri-apps/api/window';
  import { theme } from '$lib/stores/theme.svelte';
  import WindowButton from './WindowButton.svelte';

  let appWindow = $state<TauriWindow | null>(null);
  let maximized = $state(false);
  let unlistenResize: (() => void) | null = null;
  let unmounted = false;

  onMount(() => {
    appWindow = getCurrentWindow();
    refreshMax();
    appWindow.onResized(() => refreshMax()).then((fn) => {
      if (unmounted) fn();
      else unlistenResize = fn;
    });
    return () => {
      unmounted = true;
      unlistenResize?.();
    };
  });

  async function refreshMax() {
    if (!appWindow) return;
    maximized = await appWindow.isMaximized();
  }
  async function minimize() {
    await appWindow?.minimize();
  }
  async function toggleMax() {
    await appWindow?.toggleMaximize();
    await refreshMax();
  }
  async function close() {
    await appWindow?.close();
  }
</script>

<div class="drag-strip" data-tauri-drag-region>
  <div class="lead" data-tauri-drag-region>
    <img class="app-icon" src="/icon.png" alt="" draggable="false" />
  </div>
  <div class="controls">
    <WindowButton variant="accent" label="Toggle theme" title="Toggle theme" onClick={() => theme.toggleDarkLight()}>
      {#if theme.current === 'dark'}
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2" />
          <path d="M12 20v2" />
          <path d="m4.93 4.93 1.41 1.41" />
          <path d="m17.66 17.66 1.41 1.41" />
          <path d="M2 12h2" />
          <path d="M20 12h2" />
          <path d="m6.34 17.66-1.41 1.41" />
          <path d="m19.07 4.93-1.41 1.41" />
        </svg>
      {:else}
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
        </svg>
      {/if}
    </WindowButton>
    <WindowButton label="Minimize" onClick={minimize}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M5 12h14" />
      </svg>
    </WindowButton>
    <WindowButton label={maximized ? 'Restore' : 'Maximize'} onClick={toggleMax}>
      {#if maximized}
        <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="7" width="14" height="14" rx="1" />
          <path d="M7 7V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-2" />
        </svg>
      {:else}
        <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="3" width="18" height="18" rx="1" />
        </svg>
      {/if}
    </WindowButton>
    <WindowButton variant="close" label="Close" onClick={close}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M18 6 6 18" />
        <path d="m6 6 12 12" />
      </svg>
    </WindowButton>
  </div>
</div>

<style>
  .drag-strip {
    flex: 0 0 var(--titlebar-h);
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0;
    user-select: none;
    -webkit-user-select: none;
    background: var(--bg);
    z-index: 2;
  }
  .lead {
    width: var(--sidebar-w, 44px);
    height: 100%;
    display: grid;
    place-items: center;
    flex: 0 0 var(--sidebar-w, 44px);
  }
  .app-icon {
    width: 16px;
    height: 16px;
    border-radius: 4px;
    pointer-events: none;
    -webkit-user-drag: none;
  }
  .controls {
    display: flex;
    height: 100%;
  }
</style>
