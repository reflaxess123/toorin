<script lang="ts">
  import { tabs } from '$lib/stores/tabs.svelte';

  /** 1-based slot; wraps at 8 so the 9th+ tab cycles back to slot 1. */
  function tabSlot(index: number): number {
    return (index % 8) + 1;
  }
</script>

<aside class="sidebar">
  <ul class="tab-list" role="tablist" aria-label="Terminal tabs">
    {#each tabs.list as tab, i (tab.id)}
      <li role="presentation">
        <button
          type="button"
          class="tab"
          class:active={tab.id === tabs.activeId}
          role="tab"
          aria-label={`${tab.name}, slot ${i + 1}`}
          aria-selected={tab.id === tabs.activeId}
          style:--tab-color="var(--tab-{tabSlot(i)})"
          onclick={() => tabs.activate(tab.id)}
          oncontextmenu={(e) => {
            e.preventDefault();
            tabs.close(tab.id);
          }}
          title={`${tab.name} — Alt+${i + 1}, Ctrl+Shift+W to close, right-click to close`}
        >
          <span class="tab-num">{i + 1}</span>
        </button>
      </li>
    {/each}
  </ul>
  <button
    type="button"
    class="add-btn"
    onclick={() => tabs.add()}
    title="New tab — Ctrl+Shift+T"
    aria-label="New tab"
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 5v14" />
      <path d="M5 12h14" />
    </svg>
  </button>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-w, 44px);
    flex: 0 0 var(--sidebar-w, 44px);
    background: var(--bg);
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: var(--space-8) 0 var(--space-8) 0;
    gap: var(--space-4);
    -webkit-user-select: none;
    user-select: none;
  }
  .tab-list {
    list-style: none;
    margin: 0;
    padding: 0;
    flex: 1;
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
  }
  .tab-list::-webkit-scrollbar {
    display: none;
  }
  .tab {
    width: 32px;
    height: 32px;
    background: transparent;
    border: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    color: var(--tab-color, var(--muted));
    cursor: pointer;
    font: 700 var(--text-sm) / 1 var(--font-mono);
    display: grid;
    place-items: center;
    position: relative;
    /* On light backgrounds, the saturated palette colours already imply
     * inactivity through luminance against `--bg` — heavy opacity fade
     * just makes them grey mush. Keep inactive tabs at 0.72 so the hue
     * survives. */
    opacity: 0.72;
    transition:
      opacity 0.12s var(--ease-out),
      background 0.12s var(--ease-out);
  }
  .tab:hover {
    opacity: 0.95;
    background: var(--hover);
  }
  .tab:focus-visible {
    outline: 2px solid var(--tab-color, var(--accent));
    outline-offset: 2px;
    opacity: 1;
  }
  .tab.active {
    opacity: 1;
  }
  .tab.active::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 50%;
    transform: translateY(-50%);
    width: 2px;
    height: 16px;
    background: var(--tab-color, var(--accent));
    border-radius: 99px;
    box-shadow: 0 0 8px var(--tab-color, var(--accent));
  }
  /* На light bg saturated tab-color даёт неестественный ореол вокруг бара —
   * snimaем glow целиком и оставляем чистую вертикаль. На dark теме
   * lime-glow всё ещё работает как brand-сигнал. */
  :global(html.theme-light) .tab.active::before {
    box-shadow: none;
  }
  .tab-num {
    font-variant-numeric: tabular-nums;
  }
  .add-btn {
    width: 32px;
    height: 32px;
    background: transparent;
    border: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    color: var(--muted);
    cursor: pointer;
    display: grid;
    place-items: center;
    transition:
      color 0.12s var(--ease-out),
      background 0.12s var(--ease-out);
  }
  .add-btn:hover {
    background: var(--hover);
    color: var(--accent);
  }
  .add-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
