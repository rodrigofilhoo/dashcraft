<script lang="ts">
  import type { Snippet } from 'svelte'
  import PaneHeader from './PaneHeader.svelte'

  let {
    title,
    side = 'right',
    width,
    ontogglecollapse,
    onclose,
    headerExtra,
    children,
  }: {
    title: string
    side?: 'left' | 'right'
    width?: number
    ontogglecollapse?: () => void
    onclose?: () => void
    headerExtra?: Snippet
    children: Snippet
  } = $props()
</script>

<section
  class="dc-pane-frame"
  data-side={side}
  style:width={width !== undefined ? `${width}px` : undefined}
  aria-label={title}
>
  <PaneHeader {title} {side} {ontogglecollapse} {onclose} />
  {#if headerExtra}
    <div class="dc-pane-sub">{@render headerExtra()}</div>
  {/if}
  <div class="dc-pane-content">
    {@render children()}
  </div>
</section>

<style>
  .dc-pane-frame {
    display: flex;
    flex: none;
    flex-direction: column;
    width: var(--dc-layout-pane-width);
    min-height: 0;
    border-radius: var(--dc-radius-panel);
    background-color: var(--dc-surface-panel);
    color: var(--dc-text-normal);
  }

  .dc-pane-frame[data-side='right'] {
    border-left: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-pane-frame[data-side='left'] {
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-pane-sub {
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .dc-pane-content {
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
  }
</style>
