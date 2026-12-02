<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    ariaLabel = 'Gallery',
    children,
  }: {
    ariaLabel?: string
    children: Snippet
  } = $props()
</script>

<div class="dc-ribbon-gallery" role="region" aria-label={ariaLabel}>
  {@render children()}
</div>

<style>
  .dc-ribbon-gallery {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: 100%;
    padding: var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    overflow-x: auto;
    overflow-y: hidden;
  }
</style>
