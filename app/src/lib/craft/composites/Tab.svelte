<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import Badge from '../controls/Badge.svelte'

  let {
    selected = false,
    disabled = false,
    icon,
    badge,
    accent = false,
    controls,
    onclick,
    ondblclick,
    children,
  }: {
    selected?: boolean
    disabled?: boolean
    icon?: IconName
    badge?: string | number
    accent?: boolean
    controls?: string
    onclick?: (event: MouseEvent) => void
    ondblclick?: (event: MouseEvent) => void
    children: Snippet
  } = $props()
</script>

<button
  type="button"
  role="tab"
  class="dc-tab dc-focus-ring"
  aria-selected={selected}
  aria-controls={controls}
  data-accent={accent ? 'true' : undefined}
  {disabled}
  {onclick}
  {ondblclick}
>
  {#if icon}
    <Icon name={icon} size="sm" />
  {/if}
  <span class="dc-tab-label">{@render children()}</span>
  {#if badge !== undefined}
    <Badge size="sm" tone={selected ? 'accent' : 'neutral'}>{badge}</Badge>
  {/if}
</button>

<style>
  .dc-tab {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-size-bar-tab);
    padding: 0 var(--dc-space-pad-regular);
    border: 0;
    border-bottom: var(--dc-stroke-thick) solid transparent;
    border-radius: var(--dc-radius-sm) var(--dc-radius-sm) 0 0;
    background: transparent;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    white-space: nowrap;
    cursor: pointer;
    transition-property: background-color, color, border-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-tab:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-tab[aria-selected='true'] {
    border-bottom-color: var(--dc-accent-border);
    color: var(--dc-text-normal);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-tab[data-accent='true'] {
    color: var(--dc-accent-text);
  }

  .dc-tab[data-accent='true'][aria-selected='true'] {
    border-bottom-color: var(--dc-accent-strong);
    color: var(--dc-accent-text);
  }

  .dc-tab:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
