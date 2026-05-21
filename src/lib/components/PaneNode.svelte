<script lang="ts">
  import type { PaneNode } from '$lib/stores/tabs.svelte';
  import { leafRects } from '$lib/stores/leaf_rects.svelte';
  import Splitter from './Splitter.svelte';
  import Self from './PaneNode.svelte';

  type Props = { tabId: string; node: PaneNode };
  let { tabId, node }: Props = $props();

  function trackSlot(el: HTMLElement, leafId: string) {
    let cleanup = leafRects.register(leafId, el);
    return {
      destroy() {
        cleanup();
      },
      update(newLeafId: string) {
        if (newLeafId !== leafId) {
          cleanup();
          leafId = newLeafId;
          cleanup = leafRects.register(leafId, el);
        }
      }
    };
  }
</script>

{#if node.kind === 'leaf'}
  <div class="leaf-slot" use:trackSlot={node.id}></div>
{:else}
  <div class="split" class:horizontal={node.direction === 'h'} class:vertical={node.direction === 'v'}>
    <div class="pane-slot" style:flex={`${node.ratio} 1 0`}>
      <Self {tabId} node={node.first} />
    </div>
    <Splitter {tabId} splitId={node.id} direction={node.direction} />
    <div class="pane-slot" style:flex={`${1 - node.ratio} 1 0`}>
      <Self {tabId} node={node.second} />
    </div>
  </div>
{/if}

<style>
  .leaf-slot {
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }
  .split {
    display: flex;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }
  .split.horizontal {
    flex-direction: row;
  }
  .split.vertical {
    flex-direction: column;
  }
  .pane-slot {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    display: flex;
  }
</style>
