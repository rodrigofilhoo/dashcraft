<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  let {
    selected = false,
    disabled = false,
    icon,
    onclick,
    ondblclick,
    onmousedown,
    trailing,
    children,
  }: {
    selected?: boolean
    disabled?: boolean
    icon?: IconName
    onclick?: (event: MouseEvent) => void
    ondblclick?: (event: MouseEvent) => void
    onmousedown?: (event: MouseEvent) => void
    trailing?: Snippet
    children: Snippet
  } = $props()
</script>

<button
  type="button"
  role="option"
  class="dc-list-row dc-focus-ring"
  aria-selected={selected}
  {disabled}
  {onclick}
  {ondblclick}
  {onmousedown}
>
  {#if icon}
    <Icon name={icon} size="sm" />
  {/if}
  <span class="dc-list-row-content">{@render children()}</span>
  {#if trailing}
    <span class="dc-list-row-trailing">{@render trailing()}</span>
  {/if}
</button>

<style>
  .dc-list-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    width: 100%;
    min-height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control);
    border: 0;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
  }

  :global(.dc-list[data-density='text']) .dc-list-row {
    min-height: var(--dc-size-row-text);
  }

  .dc-list-row:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-list-row[aria-selected='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  .dc-list-row[aria-selected='true']:hover:not(:disabled) {
    background-color: var(--dc-state-selected-hover);
  }

  .dc-list-row:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-list-row-content {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-list-row-trailing {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    flex: none;
  }
</style>
