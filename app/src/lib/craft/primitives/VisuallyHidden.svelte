<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    as = 'span',
    children,
  }: {
    as?: 'span' | 'div'
    children: Snippet
  } = $props()
</script>

<svelte:element this={as} class="dc-sr-only">
  {@render children()}
</svelte:element>

<style>
  .dc-sr-only {
    position: absolute;
    width: var(--dc-stroke-thin);
    height: var(--dc-stroke-thin);
    padding: 0;
    margin: calc(var(--dc-stroke-thin) * -1);
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
</style>
