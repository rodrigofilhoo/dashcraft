<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import type { ButtonSize } from './Button.svelte'

  let {
    pressed = $bindable(false),
    variant = 'secondary',
    size = 'md',
    icon,
    disabled = false,
    ariaLabel,
    ontoggle,
    onclick,
    children,
  }: {
    pressed?: boolean
    variant?: 'secondary' | 'subtle'
    size?: ButtonSize
    icon?: IconName
    disabled?: boolean
    ariaLabel?: string
    ontoggle?: (pressed: boolean) => void
    onclick?: (event: MouseEvent) => void
    children?: Snippet
  } = $props()

  function handleClick(event: MouseEvent) {
    if (disabled) return
    pressed = !pressed
    ontoggle?.(pressed)
    onclick?.(event)
  }
</script>

<button
  type="button"
  class="dc-toggle-button dc-focus-ring"
  data-variant={variant}
  data-size={size}
  aria-pressed={pressed}
  aria-label={ariaLabel}
  {disabled}
  onclick={handleClick}
>
  {#if icon}
    <Icon name={icon} size={size === 'sm' ? 'sm' : 'md'} />
  {/if}
  {#if children}
    <span class="dc-toggle-label">{@render children()}</span>
  {/if}
</button>

<style>
  .dc-toggle-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-size-button);
    padding: 0 var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-button);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    line-height: var(--dc-type-body-strong-line);
    font-weight: var(--dc-type-body-strong-weight);
    white-space: nowrap;
    cursor: pointer;
    transition-property: background-color, border-color, color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-toggle-button[data-size='sm'] {
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-pad-regular);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-toggle-button[data-variant='secondary'] {
    background-color: var(--dc-surface-control);
    border-color: var(--dc-line-control-edge);
    color: var(--dc-text-normal);
  }

  .dc-toggle-button[data-variant='subtle'] {
    background-color: transparent;
    color: var(--dc-text-normal);
  }

  .dc-toggle-button:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-toggle-button:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-toggle-button[aria-pressed='true'] {
    background-color: var(--dc-accent-soft);
    border-color: var(--dc-accent-border);
    color: var(--dc-accent-on-soft);
  }

  .dc-toggle-button[aria-pressed='true']:hover:not(:disabled) {
    background-color: var(--dc-state-selected-hover);
  }

  .dc-toggle-button:disabled {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-toggle-button[data-variant='subtle']:disabled {
    background-color: transparent;
    border-color: transparent;
  }

  .dc-toggle-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
