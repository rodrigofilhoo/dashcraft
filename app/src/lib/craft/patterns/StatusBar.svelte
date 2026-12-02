<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    children,
  }: {
    children: Snippet
  } = $props()
</script>

<footer class="dc-status-bar">
  {@render children()}
</footer>

<style>
  .dc-status-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-layout-statusbar);
    padding: 0 var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    white-space: nowrap;
  }
</style>
