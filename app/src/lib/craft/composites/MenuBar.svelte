<script lang="ts">
  import type { Snippet } from 'svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    ariaLabel = 'Menu bar',
    children,
  }: {
    ariaLabel?: string
    children: Snippet
  } = $props()
</script>

<div
  class="dc-menubar"
  role="menubar"
  aria-label={ariaLabel}
  use:rovingFocus={{ orientation: 'horizontal', selector: '[role="menuitem"], button:not([disabled])' }}
>
  {@render children()}
</div>

<style>
  .dc-menubar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    height: var(--dc-size-bar-tab);
    padding: 0 var(--dc-space-pad-control);
    background-color: var(--dc-surface-chrome);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }
</style>
