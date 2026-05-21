<script lang="ts">
  import { tick } from 'svelte';
  import { search } from '$lib/stores/search.svelte';
  import { tabs } from '$lib/stores/tabs.svelte';

  let inputEl: HTMLInputElement | null = $state(null);

  $effect(() => {
    if (search.open) {
      tick().then(() => {
        inputEl?.focus();
        inputEl?.select();
      });
    }
  });

  function onInput(e: Event) {
    const v = (e.currentTarget as HTMLInputElement).value;
    search.search(v);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      search.hide();
      // Without this, keystrokes after closing search land on <body> until
      // the user clicks the terminal. Bumping focusTick re-fires the
      // Terminal's focus $effect just like an Alt+N tab switch would.
      tabs.focusTick += 1;
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      if (e.shiftKey) search.prev();
      else search.next();
      return;
    }
  }
</script>

{#if search.open}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="search-bar" onmousedown={(e) => e.stopPropagation()} role="search">
    <svg
      class="icon"
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <circle cx="11" cy="11" r="7" />
      <path d="m21 21-4.3-4.3" />
    </svg>
    <input
      bind:this={inputEl}
      value={search.query}
      oninput={onInput}
      onkeydown={onKey}
      placeholder="Find…"
      spellcheck="false"
      autocomplete="off"
    />
    <span class="counter" class:empty={search.total === 0}>
      {#if search.query && search.total === 0}
        no matches
      {:else if search.total > 0}
        {search.current} / {search.total}
      {/if}
    </span>
    <button class="ctrl" onclick={() => search.prev()} title="Previous (Shift+Enter)" aria-label="Previous match">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="m18 15-6-6-6 6" />
      </svg>
    </button>
    <button class="ctrl" onclick={() => search.next()} title="Next (Enter)" aria-label="Next match">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="m6 9 6 6 6-6" />
      </svg>
    </button>
    <button class="ctrl close" onclick={() => { search.hide(); tabs.focusTick += 1; }} title="Close (Esc)" aria-label="Close search">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M18 6 6 18" />
        <path d="m6 6 12 12" />
      </svg>
    </button>
  </div>
{/if}

<style>
  .search-bar {
    position: absolute;
    top: 10px;
    right: 14px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px 6px 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-pop);
    z-index: 50;
    font: var(--fw-regular) 12px/1 var(--font-mono);
    animation: searchIn 0.16s var(--ease-out);
  }
  .icon {
    color: var(--muted);
    flex-shrink: 0;
  }
  input {
    background: transparent;
    border: 0;
    outline: 0;
    padding: 4px 0;
    width: 200px;
    color: var(--fg);
    font: var(--fw-regular) 13px var(--font-mono);
  }
  input::placeholder {
    color: var(--muted);
  }
  .counter {
    color: var(--muted);
    font: var(--fw-medium) 11px var(--font-mono);
    letter-spacing: 0.2px;
    min-width: 50px;
    text-align: right;
    padding: 0 4px;
  }
  .counter.empty {
    min-width: 0;
  }
  .ctrl {
    width: 24px;
    height: 24px;
    background: transparent;
    border: 0;
    border-radius: var(--radius-sm);
    color: var(--muted);
    cursor: pointer;
    display: grid;
    place-items: center;
    padding: 0;
    transition:
      background 0.12s var(--ease-out),
      color 0.12s;
  }
  .ctrl:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .ctrl:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
    color: var(--fg);
  }
  .ctrl.close:hover {
    background: var(--danger);
    color: #fff;
  }
  @keyframes searchIn {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
</style>
