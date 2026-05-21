<script lang="ts">
  type Tone = 'error' | 'warn' | 'info';

  let {
    message,
    tone = 'error',
    onDismiss,
    actionLabel,
    onAction
  }: {
    message: string;
    tone?: Tone;
    onDismiss: () => void;
    actionLabel?: string;
    onAction?: () => void;
  } = $props();
</script>

<!--
  role/aria-live picked by tone: error должен прерывать screen reader сразу
  (assertive, через role="alert"), warn/info — после паузы (polite, через
  role="status"). aria-atomic гарантирует, что при подмене текста SR озвучит
  весь тост, а не только diff.
-->
<div
  class="toast"
  class:error={tone === 'error'}
  class:warn={tone === 'warn'}
  class:info={tone === 'info'}
  role={tone === 'error' ? 'alert' : 'status'}
  aria-live={tone === 'error' ? 'assertive' : 'polite'}
  aria-atomic="true"
>
  <span class="msg">{message}</span>
  {#if actionLabel && onAction}
    <button class="action" onclick={onAction} type="button">{actionLabel}</button>
  {/if}
  <button class="dismiss" onclick={onDismiss} aria-label="Dismiss" type="button">
    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M18 6 6 18" />
      <path d="m6 6 12 12" />
    </svg>
  </button>
</div>

<style>
  .toast {
    position: fixed;
    bottom: 14px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 80vw;
    padding: 10px 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-pop);
    /* Stay below CommandPalette (z=100) so the palette isn't blocked
       while the user dismisses a parse error toast. */
    z-index: 90;
    font:
      var(--fw-regular) 13px / 1.3 var(--font-sans);
    color: var(--fg);
    animation: toastIn 0.2s var(--ease-out);
  }
  .toast.error {
    border-color: var(--danger);
  }
  .toast.warn {
    border-color: var(--warn);
  }
  .msg {
    flex: 1;
    min-width: 0;
  }
  .action {
    background: var(--accent);
    color: var(--accent-fg);
    border: 0;
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    font:
      var(--fw-medium) 12px / 1 var(--font-mono);
  }
  .action:hover {
    filter: brightness(1.05);
  }
  .action:focus-visible {
    outline: 2px solid var(--fg);
    outline-offset: 2px;
  }
  .dismiss {
    background: transparent;
    border: 0;
    color: var(--muted);
    cursor: pointer;
    padding: 4px;
    border-radius: var(--radius-sm);
    display: grid;
    place-items: center;
  }
  .dismiss:hover {
    background: var(--hover);
    color: var(--fg);
  }
  .dismiss:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
    color: var(--fg);
  }
  @keyframes toastIn {
    from {
      opacity: 0;
      transform: translate(-50%, 10px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }
</style>
