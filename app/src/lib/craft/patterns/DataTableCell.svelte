<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    numeric = false,
    nullish = false,
    selected = false,
    striped = false,
    width,
    children,
  }: {
    numeric?: boolean
    nullish?: boolean
    selected?: boolean
    striped?: boolean
    width?: number
    children: Snippet
  } = $props()
</script>

<div
  class="dc-dt-cell"
  role="gridcell"
  data-numeric={numeric ? 'true' : undefined}
  data-nullish={nullish ? 'true' : undefined}
  data-selected={selected ? 'true' : undefined}
  data-striped={striped ? 'true' : undefined}
  style:width={width !== undefined ? `${width}px` : undefined}
>
  <span class="dc-dt-cell-text">{@render children()}</span>
</div>

<style>
  .dc-dt-cell {
    display: flex;
    align-items: center;
    flex: none;
    min-width: 0;
    height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
  }

  .dc-dt-cell[data-striped='true'] {
    background-color: var(--dc-state-stripe);
  }

  .dc-dt-cell[data-selected='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  .dc-dt-cell[data-numeric='true'] {
    justify-content: flex-end;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .dc-dt-cell[data-nullish='true'] {
    color: var(--dc-text-faint);
    font-style: italic;
  }

  .dc-dt-cell-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
