<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  let {
    level = 0,
    expandable = false,
    expanded = false,
    selected = false,
    disabled = false,
    icon,
    draggable = false,
    ontoggle,
    onclick,
    ondblclick,
    oncontextmenu,
    ondragstart,
    ondragend,
    trailing,
    children,
  }: {
    level?: number
    expandable?: boolean
    expanded?: boolean
    selected?: boolean
    disabled?: boolean
    icon?: IconName
    draggable?: boolean
    ontoggle?: () => void
    onclick?: (event: MouseEvent) => void
    ondblclick?: (event: MouseEvent) => void
    oncontextmenu?: (event: MouseEvent) => void
    ondragstart?: (event: DragEvent) => void
    ondragend?: (event: DragEvent) => void
    trailing?: Snippet
    children: Snippet
  } = $props()
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="dc-tree-row"
  role="treeitem"
  tabindex={disabled ? -1 : 0}
  aria-level={level + 1}
  aria-expanded={expandable ? expanded : undefined}
  aria-selected={selected}
  aria-disabled={disabled ? 'true' : undefined}
  style:--_tree-level={level}
  {draggable}
  {onclick}
  {ondblclick}
  {oncontextmenu}
  {ondragstart}
  {ondragend}
>
  {#if expandable}
    <button
      type="button"
      class="dc-tree-chevron dc-focus-ring"
      tabindex="-1"
      aria-label={expanded ? 'Collapse' : 'Expand'}
      onclick={(e) => {
        e.stopPropagation()
        ontoggle?.()
      }}
    >
      <Icon name={expanded ? 'chevronDown' : 'chevron'} size="glyph-sm" />
    </button>
  {:else}
    <span class="dc-tree-spacer" aria-hidden="true"></span>
  {/if}
  {#if icon}
    <span class="dc-tree-icon" aria-hidden="true"><Icon name={icon} size="sm" /></span>
  {/if}
  <span class="dc-tree-label">{@render children()}</span>
  {#if trailing}
    <span class="dc-tree-trailing">{@render trailing()}</span>
  {/if}
</div>

<style>
  .dc-tree-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control) 0
      calc(var(--dc-space-pad-control) + var(--dc-space-gap-item) * var(--_tree-level, 0));
    border-radius: var(--dc-radius-control);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    cursor: pointer;
    user-select: none;
  }

  .dc-tree-row:hover:not([aria-disabled='true']) {
    background-color: var(--dc-state-hover);
  }

  .dc-tree-row[aria-selected='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  .dc-tree-row[aria-selected='true']:hover:not([aria-disabled='true']) {
    background-color: var(--dc-state-selected-hover);
  }

  .dc-tree-row:focus-visible {
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-tree-row[aria-disabled='true'] {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-tree-chevron {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    padding: 0;
    border: 0;
    border-radius: var(--dc-radius-sm);
    background: transparent;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .dc-tree-chevron:hover {
    background-color: var(--dc-state-pressed);
    color: var(--dc-text-normal);
  }

  .dc-tree-spacer {
    flex: none;
    width: var(--dc-size-icon-md);
  }

  .dc-tree-icon {
    display: inline-flex;
    flex: none;
    color: var(--dc-text-muted);
  }

  .dc-tree-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-tree-trailing {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    flex: none;
    opacity: 0;
  }

  .dc-tree-row:hover .dc-tree-trailing,
  .dc-tree-row:focus-within .dc-tree-trailing,
  .dc-tree-row[aria-selected='true'] .dc-tree-trailing {
    opacity: 1;
  }
</style>
