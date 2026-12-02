<script lang="ts">
  import type { Snippet } from 'svelte'

  let { children }: { children: Snippet } = $props()
</script>

<kbd class="dc-kbd">{@render children()}</kbd>

<style>
  .dc-kbd {
    display: inline-flex;
    align-items: center;
    padding: 0 var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-muted);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    white-space: nowrap;
  }
</style>
