<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    dragRegion = true,
    left,
    center,
    right,
  }: {
    dragRegion?: boolean
    left?: Snippet
    center?: Snippet
    right?: Snippet
  } = $props()
</script>

<header class="dc-title-bar" data-tauri-drag-region={dragRegion ? '' : undefined}>
  <div class="dc-title-left">
    {#if left}{@render left()}{/if}
  </div>
  <div class="dc-title-center" data-tauri-drag-region={dragRegion ? '' : undefined}>
    {#if center}{@render center()}{/if}
  </div>
  <div class="dc-title-right">
    {#if right}{@render right()}{/if}
  </div>
</header>

<style>
  .dc-title-bar {
    position: relative;
    z-index: var(--dc-layer-sticky);
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: var(--dc-space-gap-item);
    height: var(--dc-layout-titlebar);
    padding: 0 var(--dc-space-pad-regular);
    background-color: var(--dc-surface-chrome);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    color: var(--dc-text-normal);
    user-select: none;
  }

  .dc-title-left {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
  }

  .dc-title-center {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 0;
  }

  .dc-title-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }
</style>
