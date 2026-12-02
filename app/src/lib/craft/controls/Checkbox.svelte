<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../primitives/Icon.svelte'
  import { uid } from '../behavior/ids'

  let {
    checked = $bindable(false),
    indeterminate = false,
    disabled = false,
    label,
    id = uid('chk'),
    onchange,
    children,
  }: {
    checked?: boolean
    indeterminate?: boolean
    disabled?: boolean
    label?: string
    id?: string
    onchange?: (checked: boolean) => void
    children?: Snippet
  } = $props()

  let inputEl = $state<HTMLInputElement | null>(null)

  $effect(() => {
    if (inputEl) inputEl.indeterminate = indeterminate
  })

  function handleChange(event: Event & { currentTarget: HTMLInputElement }) {
    checked = event.currentTarget.checked
    onchange?.(checked)
  }
</script>

<label class="dc-checkbox" for={id} data-disabled={disabled ? 'true' : undefined}>
  <span class="dc-checkbox-control">
    <input
      {id}
      bind:this={inputEl}
      type="checkbox"
      class="dc-checkbox-input"
      {checked}
      {disabled}
      aria-checked={indeterminate ? 'mixed' : checked}
      onchange={handleChange}
    />
    <span
      class="dc-checkbox-box"
      data-checked={checked ? 'true' : undefined}
      data-indeterminate={indeterminate ? 'true' : undefined}
      aria-hidden="true"
    >
      {#if indeterminate}
        <Icon name="subtract" size="glyph-sm" />
      {:else if checked}
        <Icon name="check" size="glyph-sm" />
      {/if}
    </span>
  </span>
  {#if children}
    <span class="dc-checkbox-label">{@render children()}</span>
  {:else if label}
    <span class="dc-checkbox-label">{label}</span>
  {/if}
</label>

<style>
  .dc-checkbox {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-height: var(--dc-size-control-sm);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    cursor: pointer;
    user-select: none;
  }

  .dc-checkbox[data-disabled='true'] {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-checkbox-control {
    position: relative;
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
  }

  .dc-checkbox-input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
    cursor: inherit;
  }

  .dc-checkbox-box {
    display: grid;
    place-items: center;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-on-strong);
    transition-property: background-color, border-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-checkbox:hover:not([data-disabled='true']) .dc-checkbox-box {
    border-color: var(--dc-line-outline);
  }

  .dc-checkbox-box[data-checked='true'],
  .dc-checkbox-box[data-indeterminate='true'] {
    background-color: var(--dc-accent-strong);
    border-color: var(--dc-accent-strong);
  }

  .dc-checkbox-input:focus-visible + .dc-checkbox-box {
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: var(--dc-stroke-thin);
  }

  .dc-checkbox[data-disabled='true'] .dc-checkbox-box {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-checkbox-label {
    min-width: 0;
  }
</style>
