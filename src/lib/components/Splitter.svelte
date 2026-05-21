<script lang="ts">
  import { onDestroy } from 'svelte';
  import { tabs } from '$lib/stores/tabs.svelte';

  type Props = { tabId: string; splitId: string; direction: 'h' | 'v' };
  let { tabId, splitId, direction }: Props = $props();
  let dragging = $state(false);
  // AbortController lets us tear down `pointermove`/`pointerup` listeners
  // in one shot — including the case where the splitter unmounts mid-drag
  // (HMR, tab close), which would otherwise leak.
  let dragAborter: AbortController | null = null;

  function start(e: PointerEvent) {
    e.preventDefault();
    const splitter = e.currentTarget as HTMLElement;
    const container = splitter.parentElement;
    if (!container) return;

    // Cancel any previous drag still in flight before starting a new one.
    dragAborter?.abort();
    dragAborter = new AbortController();
    const { signal } = dragAborter;

    dragging = true;
    const pointerId = e.pointerId;
    splitter.setPointerCapture(pointerId);

    function move(ev: PointerEvent) {
      const rect = container!.getBoundingClientRect();
      const raw =
        direction === 'h'
          ? (ev.clientX - rect.left) / rect.width
          : (ev.clientY - rect.top) / rect.height;
      const clamped = Math.max(0.08, Math.min(0.92, raw));
      tabs.setSplitRatio(tabId, splitId, clamped);
    }
    function up() {
      dragging = false;
      // Explicit release — some browsers can leave capture active after
      // listener removal, stealing the next pointerdown on a sibling.
      try {
        splitter.releasePointerCapture(pointerId);
      } catch {
        /* already released */
      }
      dragAborter?.abort();
      dragAborter = null;
    }
    window.addEventListener('pointermove', move, { signal });
    window.addEventListener('pointerup', up, { signal });
    // Pen lift, touch cancel, focus loss — without this the splitter would
    // stay stuck in `dragging=true` (accent-coloured) until the next
    // pointerdown released the orphan capture.
    window.addEventListener('pointercancel', up, { signal });
  }

  onDestroy(() => {
    dragAborter?.abort();
    dragAborter = null;
  });
</script>

<div
  class="splitter"
  class:horizontal={direction === 'h'}
  class:vertical={direction === 'v'}
  class:dragging
  onpointerdown={start}
  role="separator"
  aria-orientation={direction === 'h' ? 'vertical' : 'horizontal'}
></div>

<style>
  .splitter {
    position: relative;
    z-index: 3;
    background: var(--border);
    transition: background 0.15s var(--ease-out);
  }
  .splitter.horizontal {
    flex: 0 0 1px;
    cursor: col-resize;
  }
  .splitter.vertical {
    flex: 0 0 1px;
    cursor: row-resize;
  }
  /* invisible hit-area on top of the 1px line to make dragging easier */
  .splitter::before {
    content: '';
    position: absolute;
    inset: 0;
  }
  .splitter.horizontal::before {
    left: -3px;
    right: -3px;
  }
  .splitter.vertical::before {
    top: -3px;
    bottom: -3px;
  }
  .splitter:hover,
  .splitter.dragging {
    background: var(--accent);
  }
</style>
