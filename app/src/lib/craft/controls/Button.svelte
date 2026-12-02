<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  export type ButtonVariant = 'primary' | 'secondary' | 'subtle' | 'danger'
  export type ButtonSize = 'sm' | 'md'

  let {
    variant = 'secondary',
    size = 'md',
    icon,
    iconEnd,
    loading = false,
    disabled = false,
    type = 'button',
    ariaLabel,
    ariaExpanded,
    onclick,
    children,
  }: {
    variant?: ButtonVariant
    size?: ButtonSize
    icon?: IconName
    iconEnd?: IconName
    loading?: boolean
    disabled?: boolean
    type?: 'button' | 'submit' | 'reset'
    ariaLabel?: string
    ariaExpanded?: boolean
    onclick?: (event: MouseEvent) => void
    children?: Snippet
  } = $props()

  const isDisabled = $derived(disabled || loading)
  const iconSize = $derived(size === 'sm' ? 'sm' : 'md')
</script>

<button
  {type}
  class="dc-button dc-focus-ring"
  data-variant={variant}
  data-size={size}
  data-loading={loading ? 'true' : undefined}
  disabled={isDisabled}
  aria-busy={loading ? 'true' : undefined}
  aria-label={ariaLabel}
  aria-expanded={ariaExpanded}
  {onclick}
>
  {#if loading}
    <span class="dc-button-spinner" aria-hidden="true"></span>
  {:else if icon}
    <Icon name={icon} size={iconSize} />
  {/if}
  {#if children}
    <span class="dc-button-label">{@render children()}</span>
  {/if}
  {#if iconEnd && !loading}
    <Icon name={iconEnd} size={iconSize} />
  {/if}
</button>

<style>
  .dc-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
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

  .dc-button[data-size='sm'] {
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-pad-regular);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-button[data-variant='primary'] {
    background-color: var(--dc-accent-strong);
    border-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .dc-button[data-variant='primary']:hover:not(:disabled) {
    background-color: var(--dc-accent-strong-hover);
    border-color: var(--dc-accent-strong-hover);
  }

  .dc-button[data-variant='primary']:active:not(:disabled) {
    background-color: var(--dc-accent-strong-pressed);
    border-color: var(--dc-accent-strong-pressed);
  }

  .dc-button[data-variant='secondary'] {
    background-color: var(--dc-surface-control);
    border-color: var(--dc-line-control-edge);
    color: var(--dc-text-normal);
  }

  .dc-button[data-variant='secondary']:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-button[data-variant='secondary']:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-button[data-variant='subtle'] {
    background-color: transparent;
    border-color: transparent;
    color: var(--dc-text-normal);
  }

  .dc-button[data-variant='subtle']:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-button[data-variant='subtle']:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-button[data-variant='danger'] {
    background-color: var(--dc-status-bad-solid);
    border-color: var(--dc-status-bad-border);
    color: var(--dc-text-on-status);
  }

  .dc-button[data-variant='danger']:hover:not(:disabled) {
    background-color: var(--dc-status-bad-solid-hover);
  }

  .dc-button[data-variant='danger']:active:not(:disabled) {
    background-color: var(--dc-status-bad-solid-pressed);
  }

  .dc-button:disabled {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-button[data-variant='subtle']:disabled {
    background-color: transparent;
    border-color: transparent;
  }

  .dc-button-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dc-button-spinner {
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-medium) solid currentColor;
    border-right-color: transparent;
    border-radius: var(--dc-radius-pill);
    animation: dc-btn-spin var(--dc-motion-open) linear infinite;
  }

  @keyframes dc-btn-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
