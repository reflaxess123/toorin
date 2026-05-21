<script lang="ts">
  import { tick } from 'svelte';
  import { palette } from '$lib/stores/palette.svelte';
  import { tabs } from '$lib/stores/tabs.svelte';
  import { filterCommands, type Command } from '$lib/commands';

  let query = $state('');
  let highlighted = $state(0);
  let inputEl: HTMLInputElement | null = $state(null);

  const filtered = $derived(filterCommands(query));

  $effect(() => {
    if (highlighted >= filtered.length) highlighted = 0;
  });

  $effect(() => {
    if (palette.open) {
      tick().then(() => inputEl?.focus());
    } else {
      query = '';
      highlighted = 0;
    }
  });

  function close() {
    palette.hide();
    // Без этого keystrokes после закрытия палитры падают на <body> и в
    // xterm попадают только после клика. Тот же приём, что в SearchBar.
    tabs.focusTick += 1;
  }

  function run(cmd: Command) {
    palette.record(cmd.id);
    close();
    cmd.exec();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (filtered.length) highlighted = (highlighted + 1) % filtered.length;
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (filtered.length) highlighted = (highlighted - 1 + filtered.length) % filtered.length;
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (filtered[highlighted]) run(filtered[highlighted]);
      return;
    }
    if (e.key === 'Tab') {
      // Trap focus inside the palette — otherwise Tab AND Shift+Tab leak to
      // Sidebar buttons behind the backdrop and the next keystroke goes
      // there instead of back into the query field. Both directions are
      // handled identically: input is the only interactive element.
      e.preventDefault();
      e.stopPropagation();
      inputEl?.focus();
    }
  }
</script>

{#if palette.open}
  <div
    class="backdrop"
    onmousedown={close}
    role="presentation"
  >
    <div
      class="palette"
      onmousedown={(e) => e.stopPropagation()}
      role="dialog"
      aria-label="Command palette"
      tabindex="-1"
    >
      <input
        bind:this={inputEl}
        bind:value={query}
        onkeydown={onKey}
        placeholder="Type a command…"
        class="input"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        role="combobox"
        aria-controls="palette-listbox"
        aria-autocomplete="list"
        aria-expanded="true"
        aria-activedescendant={filtered[highlighted]
          ? `palette-cmd-${filtered[highlighted].id}`
          : undefined}
      />
      <ul id="palette-listbox" class="list" role="listbox">
        {#each filtered as cmd, i (cmd.id)}
          <li role="presentation">
            <button
              id={`palette-cmd-${cmd.id}`}
              class="row"
              class:active={i === highlighted}
              role="option"
              aria-selected={i === highlighted}
              onmousedown={(e) => {
                e.preventDefault();
                run(cmd);
              }}
              onmouseenter={() => (highlighted = i)}
            >
              <span class="label">{cmd.label}</span>
              {#if cmd.hotkey}
                <span class="hotkey">{cmd.hotkey}</span>
              {/if}
            </button>
          </li>
        {/each}
        {#if filtered.length === 0}
          <li class="empty">No matching commands</li>
        {/if}
      </ul>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.4);
    backdrop-filter: blur(3px);
    display: grid;
    place-items: start center;
    padding-top: 12vh;
    z-index: 100;
    animation: fadeIn 0.18s var(--ease-out);
  }
  .palette {
    width: 580px;
    max-width: 90vw;
    max-height: 60vh;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: paletteIn 0.22s var(--ease-spring);
  }
  .input {
    background: transparent;
    border: 0;
    outline: 0;
    padding: 14px 16px;
    font:
      var(--fw-regular) 14px / 1.2 var(--font-mono);
    color: var(--fg);
    border-bottom: 1px solid var(--border);
  }
  .input::placeholder {
    color: var(--muted);
  }
  .list {
    margin: 0;
    padding: 6px;
    list-style: none;
    overflow-y: auto;
    flex: 1;
  }
  .row {
    width: 100%;
    background: transparent;
    border: 0;
    text-align: left;
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    color: var(--fg);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: pointer;
    font:
      var(--fw-regular) 13px / 1 var(--font-sans);
    transition: background 0.1s var(--ease-out);
  }
  .row:hover,
  .row.active {
    background: var(--accent-soft);
  }
  .hotkey {
    font:
      var(--fw-medium) 11px / 1 var(--font-mono);
    color: var(--muted);
    letter-spacing: 0.2px;
    padding: 3px 6px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .row.active .hotkey {
    color: var(--fg);
    border-color: var(--border-strong);
  }
  .empty {
    color: var(--muted);
    padding: 12px 16px;
    font:
      var(--fw-regular) 13px / 1 var(--font-sans);
  }
  @keyframes fadeIn {
    from {
      opacity: 0;
    }
  }
  @keyframes paletteIn {
    from {
      opacity: 0;
      transform: translateY(-8px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }
</style>
