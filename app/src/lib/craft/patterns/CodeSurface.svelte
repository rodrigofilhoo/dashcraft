<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    lines,
    bordered = true,
    radius = 'control',
    pad = 'regular',
    children,
  }: {
    lines?: number
    bordered?: boolean
    radius?: 'none' | 'control' | 'surface'
    pad?: 'none' | 'control' | 'regular'
    children: Snippet
  } = $props()
</script>

<div
  class="dc-code-surface"
  data-bordered={bordered ? 'true' : undefined}
  data-radius={radius}
  data-pad={pad}
>
  {#if lines && lines > 0}
    <div class="dc-code-gutter" aria-hidden="true">
      {#each Array.from({ length: lines }, (_, i) => i + 1) as n (n)}
        <span>{n}</span>
      {/each}
    </div>
  {/if}
  <div class="dc-code-body">
    {@render children()}
  </div>
</div>

<style>
  .dc-code-surface {
    display: flex;
    align-items: stretch;
    min-width: 0;
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    overflow: auto;
  }

  .dc-code-surface[data-bordered='true'] {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-code-surface[data-radius='control'] {
    border-radius: var(--dc-radius-control);
  }

  .dc-code-surface[data-radius='surface'] {
    border-radius: var(--dc-radius-surface);
  }

  .dc-code-gutter {
    display: flex;
    flex: none;
    flex-direction: column;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-control);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    background-color: var(--dc-surface-chrome);
    color: var(--dc-text-faint);
    text-align: right;
    font-variant-numeric: tabular-nums;
    user-select: none;
  }

  .dc-code-body {
    flex: 1 1 auto;
    min-width: 0;
  }

  .dc-code-surface[data-pad='control'] .dc-code-body {
    padding: var(--dc-space-pad-control);
  }

  .dc-code-surface[data-pad='regular'] .dc-code-body {
    padding: var(--dc-space-pad-regular);
  }

  .dc-code-body :global(::selection) {
    background-color: var(--dc-state-text-selection);
  }

  .dc-code-body :global(.dc-code-match) {
    background-color: var(--dc-state-match);
    border-radius: var(--dc-radius-sm);
  }

  .dc-code-body :global(.dc-code-match-current) {
    background-color: var(--dc-state-match-current);
    border-radius: var(--dc-radius-sm);
  }
</style>
