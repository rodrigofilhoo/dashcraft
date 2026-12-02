<script lang="ts">
  import type { Snippet } from 'svelte'
  import { uid } from '../behavior/ids'

  let {
    checked = $bindable(false),
    disabled = false,
    label,
    id = uid('sw'),
    onchange,
    children,
  }: {
    checked?: boolean
    disabled?: boolean
    label?: string
    id?: string
    onchange?: (checked: boolean) => void
    children?: Snippet
  } = $props()

  function toggle() {
    if (disabled) return
    checked = !checked
    onchange?.(checked)
  }
</script>

<div class="dc-switch-row" data-disabled={disabled ? 'true' : undefined}>
  <button
    {id}
    type="button"
    role="switch"
    class="dc-switch dc-focus-ring-outer"
    aria-checked={checked}
    aria-labelledby={children || label ? `${id}-label` : undefined}
    aria-label={!children && !label ? 'Toggle' : undefined}
    {disabled}
    onclick={toggle}
  >
    <span class="dc-switch-knob" aria-hidden="true"></span>
  </button>
  {#if children}
    <label id={`${id}-label`} class="dc-switch-label" for={id}>{@render children()}</label>
  {:else if label}
    <label id={`${id}-label`} class="dc-switch-label" for={id}>{label}</label>
  {/if}
</div>

<style>
  .dc-switch-row {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    min-height: var(--dc-size-control-sm);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
  }

  .dc-switch-row[data-disabled='true'] {
    color: var(--dc-text-disabled);
  }

  .dc-switch {
    position: relative;
    display: inline-flex;
    align-items: center;
    flex: none;
    width: calc(var(--dc-size-icon-md) * 2);
    height: var(--dc-size-icon-md);
    padding: var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-control);
    cursor: pointer;
    transition-property: background-color, border-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-switch[aria-checked='true'] {
    background-color: var(--dc-accent-strong);
    border-color: var(--dc-accent-strong);
  }

  .dc-switch:disabled {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    cursor: default;
  }

  .dc-switch-knob {
    width: var(--dc-size-icon-glyph-md);
    height: var(--dc-size-icon-glyph-md);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-knob);
    box-shadow: var(--dc-shadow-knob);
    transition-property: transform;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-switch[aria-checked='true'] .dc-switch-knob {
    transform: translateX(calc(var(--dc-size-icon-md) - var(--dc-stroke-thin) * 2));
  }

  .dc-switch:disabled .dc-switch-knob {
    background-color: var(--dc-text-disabled);
    box-shadow: none;
  }

  .dc-switch-label {
    cursor: pointer;
    user-select: none;
  }

  .dc-switch-row[data-disabled='true'] .dc-switch-label {
    cursor: default;
  }
</style>
