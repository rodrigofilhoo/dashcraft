<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../primitives/Icon.svelte'

  let {
    open = $bindable(false),
    label,
    disabled = false,
    ontoggle,
    actions,
    children,
  }: {
    open?: boolean
    label: string
    disabled?: boolean
    ontoggle?: (open: boolean) => void
    actions?: Snippet
    children: Snippet
  } = $props()

  function toggle() {
    if (disabled) return
    open = !open
    ontoggle?.(open)
  }
</script>

<div class="dc-disclosure">
  <div class="dc-disclosure-bar">
    <button
      type="button"
      class="dc-disclosure-trigger dc-focus-ring"
      aria-expanded={open}
      {disabled}
      onclick={toggle}
    >
      <span class="dc-disclosure-chevron" data-open={open ? 'true' : undefined} aria-hidden="true">
        <Icon name="chevron" size="glyph-sm" />
      </span>
      <span class="dc-disclosure-label">{label}</span>
    </button>
    {#if actions}
      <div class="dc-disclosure-actions">{@render actions()}</div>
    {/if}
  </div>
  {#if open}
    <div class="dc-disclosure-body">
      {@render children()}
    </div>
  {/if}
</div>

<style>
  .dc-disclosure {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .dc-disclosure-bar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-height: var(--dc-size-control-md);
  }

  .dc-disclosure-trigger {
    flex: 1 1 auto;
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
    height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-chip);
    border: 0;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    line-height: var(--dc-type-body-strong-line);
    font-weight: var(--dc-type-body-strong-weight);
    text-align: left;
    cursor: pointer;
  }

  .dc-disclosure-trigger:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-disclosure-trigger:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-disclosure-chevron {
    display: inline-flex;
    align-items: center;
    transition: transform var(--dc-motion-hover) var(--dc-motion-hover-ease);
  }

  .dc-disclosure-chevron[data-open='true'] {
    transform: rotate(90deg);
  }

  .dc-disclosure-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-disclosure-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    flex: none;
  }

  .dc-disclosure-body {
    padding: var(--dc-space-gap-inline) 0 var(--dc-space-gap-inline) var(--dc-space-pad-regular);
  }
</style>
