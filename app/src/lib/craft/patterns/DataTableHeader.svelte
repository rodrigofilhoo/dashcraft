<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../primitives/Icon.svelte'

  let {
    label,
    sort = null,
    selected = false,
    filtered = false,
    numeric = false,
    width,
    onclick,
    oncontextmenu,
    actions,
  }: {
    label: string
    sort?: 'asc' | 'desc' | null
    selected?: boolean
    filtered?: boolean
    numeric?: boolean
    width?: number
    onclick?: (event: MouseEvent) => void
    oncontextmenu?: (event: MouseEvent) => void
    actions?: Snippet
  } = $props()
</script>

<div
  class="dc-dt-header"
  role="columnheader"
  tabindex={-1}
  aria-sort={sort === 'asc' ? 'ascending' : sort === 'desc' ? 'descending' : 'none'}
  data-selected={selected ? 'true' : undefined}
  data-numeric={numeric ? 'true' : undefined}
  style:width={width !== undefined ? `${width}px` : undefined}
  {oncontextmenu}
>
  <button type="button" class="dc-dt-header-btn dc-focus-ring" {onclick}>
    <span class="dc-dt-header-label">{label}</span>
    {#if sort === 'asc'}
      <Icon name="sortAsc" size="sm" />
    {:else if sort === 'desc'}
      <Icon name="sortDesc" size="sm" />
    {/if}
    {#if filtered}
      <Icon name="filter" size="sm" />
    {/if}
  </button>
  {#if actions}
    <div class="dc-dt-header-actions">{@render actions()}</div>
  {/if}
</div>

<style>
  .dc-dt-header {
    display: flex;
    align-items: center;
    flex: none;
    min-width: 0;
    height: var(--dc-size-control-md);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    background-color: var(--dc-surface-chrome);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    line-height: var(--dc-type-body-strong-line);
    font-weight: var(--dc-type-body-strong-weight);
    user-select: none;
  }

  .dc-dt-header[data-selected='true'] {
    background-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .dc-dt-header-btn {
    flex: 1 1 auto;
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    height: 100%;
    padding: 0 var(--dc-space-pad-control);
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .dc-dt-header[data-numeric='true'] .dc-dt-header-btn {
    justify-content: flex-end;
    text-align: right;
  }

  .dc-dt-header-btn:hover {
    background-color: var(--dc-state-hover);
  }

  .dc-dt-header[data-selected='true'] .dc-dt-header-btn:hover {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-dt-header-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-dt-header-actions {
    display: inline-flex;
    align-items: center;
    flex: none;
    padding-right: var(--dc-space-gap-tight);
  }
</style>
