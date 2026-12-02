<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    collapsed = false,
    floating = false,
    tabs,
    body,
  }: {
    collapsed?: boolean
    floating?: boolean
    tabs: Snippet
    body?: Snippet
  } = $props()

  const showBody = $derived(!collapsed || floating)
</script>

<div class="dc-ribbon" data-collapsed={collapsed ? 'true' : undefined}>
  {@render tabs()}
  {#if showBody && body}
    <div class="dc-ribbon-body" data-floating={floating ? 'true' : undefined}>
      {@render body()}
    </div>
  {/if}
</div>

<style>
  .dc-ribbon {
    position: relative;
    z-index: var(--dc-layer-sticky);
    display: flex;
    flex: none;
    flex-direction: column;
    background-color: var(--dc-surface-panel);
    color: var(--dc-text-normal);
  }

  .dc-ribbon-body {
    display: flex;
    align-items: stretch;
    height: var(--dc-layout-ribbon-body);
    padding: 0 var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-panel);
    overflow: hidden;
  }

  .dc-ribbon-body[data-floating='true'] {
    position: absolute;
    top: 100%;
    right: 0;
    left: 0;
    z-index: var(--dc-layer-popup);
    box-shadow: var(--dc-shadow-popup);
  }
</style>
