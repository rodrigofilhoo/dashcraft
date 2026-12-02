<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import type { ButtonSize } from './Button.svelte'

  let {
    variant = 'secondary',
    size = 'md',
    icon,
    disabled = false,
    menuOpen = false,
    menuLabel = 'More options',
    onclick,
    onmenu,
    children,
  }: {
    variant?: 'primary' | 'secondary' | 'subtle'
    size?: ButtonSize
    icon?: IconName
    disabled?: boolean
    menuOpen?: boolean
    menuLabel?: string
    onclick?: (event: MouseEvent) => void
    onmenu?: (anchor: HTMLElement, event: MouseEvent) => void
    children?: Snippet
  } = $props()

  let groupEl = $state<HTMLDivElement | null>(null)
</script>

<div class="dc-split-button" bind:this={groupEl} data-variant={variant} data-size={size} data-disabled={disabled ? 'true' : undefined}>
  <button
    type="button"
    class="dc-split-main dc-focus-ring"
    {disabled}
    {onclick}
  >
    {#if icon}
      <Icon name={icon} size={size === 'sm' ? 'sm' : 'md'} />
    {/if}
    {#if children}
      <span class="dc-split-label">{@render children()}</span>
    {/if}
  </button>
  <span class="dc-split-divider" aria-hidden="true"></span>
  <button
    type="button"
    class="dc-split-arrow dc-focus-ring"
    aria-label={menuLabel}
    aria-haspopup="menu"
    aria-expanded={menuOpen}
    {disabled}
    onclick={(event) => {
      if (!disabled && groupEl) onmenu?.(groupEl, event)
    }}
  >
    <Icon name="chevronDown" size="glyph-sm" />
  </button>
</div>

<style>
  .dc-split-button {
    display: inline-flex;
    align-items: stretch;
    height: var(--dc-size-button);
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-button);
    overflow: hidden;
  }

  .dc-split-button[data-size='sm'] {
    height: var(--dc-size-control-sm);
  }

  .dc-split-button[data-variant='primary'] {
    background-color: var(--dc-accent-strong);
    border-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .dc-split-button[data-variant='secondary'] {
    background-color: var(--dc-surface-control);
    border-color: var(--dc-line-control-edge);
    color: var(--dc-text-normal);
  }

  .dc-split-button[data-variant='subtle'] {
    background-color: transparent;
    border-color: transparent;
    color: var(--dc-text-normal);
  }

  .dc-split-button[data-disabled='true'] {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-split-main,
  .dc-split-arrow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition-property: background-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-split-main {
    gap: var(--dc-space-gap-inline);
    padding: 0 var(--dc-space-pad-regular) 0 var(--dc-space-pad-segment);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-split-button[data-size='sm'] .dc-split-main {
    padding: 0 var(--dc-space-pad-control) 0 var(--dc-space-pad-regular);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
  }

  .dc-split-arrow {
    padding: 0 var(--dc-space-pad-control);
  }

  .dc-split-divider {
    flex: none;
    width: var(--dc-stroke-thin);
    background-color: var(--dc-line-divider);
  }

  .dc-split-button[data-variant='primary'] .dc-split-divider {
    background-color: var(--dc-text-on-strong);
    opacity: var(--dc-opacity-disabled);
  }

  .dc-split-main:hover:not(:disabled),
  .dc-split-arrow:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-split-button[data-variant='primary'] .dc-split-main:hover:not(:disabled),
  .dc-split-button[data-variant='primary'] .dc-split-arrow:hover:not(:disabled) {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-split-main:disabled,
  .dc-split-arrow:disabled {
    cursor: default;
  }

  .dc-split-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
