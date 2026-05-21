<script lang="ts">
  import type { Snippet } from 'svelte';

  type Variant = 'default' | 'close' | 'accent';

  let {
    variant = 'default',
    label,
    title,
    onClick,
    children
  }: {
    variant?: Variant;
    label: string;
    title?: string;
    onClick: () => void;
    children: Snippet;
  } = $props();
</script>

<button
  type="button"
  class="win-btn"
  class:close={variant === 'close'}
  class:accent={variant === 'accent'}
  onclick={onClick}
  aria-label={label}
  title={title ?? label}
>
  {@render children()}
</button>

<style>
  .win-btn {
    width: 46px;
    height: 100%;
    background: transparent;
    border: 0;
    color: var(--muted);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    transition:
      background-color 0.15s var(--ease-out),
      color 0.15s var(--ease-out);
  }
  .win-btn:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .win-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .win-btn.accent:hover {
    color: var(--accent);
  }
  .win-btn.close:hover {
    background: var(--danger);
    color: #fff;
  }
</style>
