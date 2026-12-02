<script lang="ts">
  import Icon, { type IconName, type IconSize } from '../primitives/Icon.svelte'
  import type { ButtonSize, ButtonVariant } from './Button.svelte'

  let {
    icon,
    label,
    variant = 'subtle',
    size = 'md',
    iconSize,
    shape = 'control',
    pressed,
    disabled = false,
    type = 'button',
    onclick,
  }: {
    icon: IconName
    label: string
    variant?: ButtonVariant
    size?: ButtonSize
    iconSize?: IconSize
    shape?: 'control' | 'pill'
    pressed?: boolean
    disabled?: boolean
    type?: 'button' | 'submit' | 'reset'
    onclick?: (event: MouseEvent) => void
  } = $props()

  const resolvedIconSize: IconSize = $derived(iconSize ?? (size === 'sm' ? 'glyph-sm' : 'glyph-md'))
</script>

<button
  {type}
  class="dc-icon-button dc-focus-ring"
  data-variant={variant}
  data-size={size}
  data-shape={shape}
  aria-label={label}
  aria-pressed={pressed}
  {disabled}
  {onclick}
>
  <Icon name={icon} size={resolvedIconSize} />
</button>

<style>
  .dc-icon-button {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-button);
    height: var(--dc-size-button);
    padding: 0;
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-control);
    cursor: pointer;
    transition-property: background-color, border-color, color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-icon-button[data-size='sm'] {
    width: var(--dc-size-control-sm);
    height: var(--dc-size-control-sm);
  }

  .dc-icon-button[data-shape='pill'] {
    border-radius: var(--dc-radius-button);
  }

  .dc-icon-button[data-variant='primary'] {
    background-color: var(--dc-accent-strong);
    border-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .dc-icon-button[data-variant='primary']:hover:not(:disabled) {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-icon-button[data-variant='primary']:active:not(:disabled) {
    background-color: var(--dc-accent-strong-pressed);
  }

  .dc-icon-button[data-variant='secondary'] {
    background-color: var(--dc-surface-control);
    border-color: var(--dc-line-control-edge);
    color: var(--dc-text-normal);
  }

  .dc-icon-button[data-variant='secondary']:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-icon-button[data-variant='secondary']:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-icon-button[data-variant='subtle'] {
    background-color: transparent;
    color: var(--dc-text-muted);
  }

  .dc-icon-button[data-variant='subtle']:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-icon-button[data-variant='subtle']:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-icon-button[data-variant='danger'] {
    background-color: var(--dc-status-bad-solid);
    border-color: var(--dc-status-bad-border);
    color: var(--dc-text-on-status);
  }

  .dc-icon-button[data-variant='danger']:hover:not(:disabled) {
    background-color: var(--dc-status-bad-solid-hover);
  }

  .dc-icon-button[aria-pressed='true'] {
    background-color: var(--dc-accent-soft);
    border-color: var(--dc-accent-border);
    color: var(--dc-accent-on-soft);
  }

  .dc-icon-button:disabled {
    background-color: transparent;
    border-color: transparent;
    color: var(--dc-text-disabled);
    cursor: default;
  }
</style>
