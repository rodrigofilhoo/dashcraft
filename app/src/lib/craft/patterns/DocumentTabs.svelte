<script module lang="ts">
  export interface DocumentTabItem {
    id: string | number
    label: string
    hidden?: boolean
    detail?: string
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../primitives/Icon.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    items,
    activeId,
    ariaLabel = 'Pages',
    leading,
    trailing,
    onselect,
  }: {
    items: readonly DocumentTabItem[]
    activeId: string | number | null
    ariaLabel?: string
    leading?: Snippet
    trailing?: Snippet
    onselect: (id: string | number) => void
  } = $props()

  let stripEl = $state<HTMLDivElement | null>(null)

  $effect(() => {
    void activeId
    stripEl?.querySelector<HTMLElement>('.dc-doc-tab[aria-selected="true"]')?.scrollIntoView({
      block: 'nearest',
      inline: 'nearest',
    })
  })
</script>

<nav class="dc-doc-tabs" aria-label={ariaLabel}>
  {#if leading}
    <div class="dc-doc-tabs-leading">{@render leading()}</div>
  {/if}
  <div
    bind:this={stripEl}
    class="dc-doc-tabs-strip"
    role="tablist"
    use:rovingFocus={{ orientation: 'horizontal', selector: '[role="tab"]' }}
  >
    {#each items as item (item.id)}
      <Tooltip text={item.detail ?? ''} disabled={!item.detail} placement="top">
        <button
          type="button"
          role="tab"
          class="dc-doc-tab dc-focus-ring"
          aria-selected={item.id === activeId}
          data-hidden={item.hidden ? 'true' : undefined}
          onclick={() => onselect(item.id)}
        >
          {#if item.hidden}
            <Icon name="hidden" size="sm" />
          {/if}
          <span class="dc-doc-tab-label">{item.label}</span>
        </button>
      </Tooltip>
    {/each}
    {#if trailing}
      <div class="dc-doc-tabs-trailing">{@render trailing()}</div>
    {/if}
  </div>
</nav>

<style>
  .dc-doc-tabs {
    display: flex;
    flex: none;
    align-items: stretch;
    height: var(--dc-layout-pagetabs);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
    color: var(--dc-text-normal);
  }

  .dc-doc-tabs-leading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: 0 var(--dc-space-pad-control);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-doc-tabs-strip {
    display: flex;
    flex: 1 1 auto;
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .dc-doc-tab {
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    max-width: var(--dc-size-plot-width);
    padding: 0 var(--dc-space-pad-roomy);
    border: 0;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: transparent;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    white-space: nowrap;
    cursor: pointer;
  }

  .dc-doc-tab:hover {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-doc-tab[aria-selected='true'] {
    background-color: var(--dc-surface-panel);
    color: var(--dc-text-normal);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-doc-tab[aria-selected='true']::after {
    content: '';
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: var(--dc-stroke-heavy);
    background-color: var(--dc-accent-strong);
  }

  .dc-doc-tab[data-hidden='true'] {
    font-style: italic;
  }

  .dc-doc-tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dc-doc-tabs-trailing {
    display: flex;
    align-items: center;
    padding: 0 var(--dc-space-pad-control);
  }
</style>
