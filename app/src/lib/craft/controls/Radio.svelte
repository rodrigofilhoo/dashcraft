<script lang="ts">
  import { getContext, type Snippet } from 'svelte'
  import { RADIO_GROUP_CTX, type RadioGroupContext } from './RadioGroup.svelte'

  let {
    value,
    checked = false,
    disabled = false,
    label,
    onselect,
    children,
  }: {
    value: string
    checked?: boolean
    disabled?: boolean
    label?: string
    onselect?: (value: string) => void
    children?: Snippet
  } = $props()

  const group = getContext<RadioGroupContext | undefined>(RADIO_GROUP_CTX)

  const isDisabled = $derived(disabled || (group?.isDisabled() ?? false))
  const isChecked = $derived(group ? group.getValue() === value : checked)

  function handleClick() {
    if (isDisabled) return
    group?.select(value)
    onselect?.(value)
  }

  function handleKeydown(event: KeyboardEvent) {
    if (isDisabled) return
    if (event.key === ' ' || event.key === 'Enter') {
      event.preventDefault()
      handleClick()
    }
  }
</script>

<button
  type="button"
  role="radio"
  class="dc-radio dc-focus-ring"
  aria-checked={isChecked}
  aria-disabled={isDisabled ? 'true' : undefined}
  disabled={isDisabled}
  data-value={value}
  data-checked={isChecked ? 'true' : undefined}
  onclick={handleClick}
  onkeydown={handleKeydown}
>
  <span class="dc-radio-circle" aria-hidden="true">
    {#if isChecked}
      <span class="dc-radio-dot"></span>
    {/if}
  </span>
  {#if children}
    <span class="dc-radio-label">{@render children()}</span>
  {:else if label}
    <span class="dc-radio-label">{label}</span>
  {/if}
</button>

<style>
  .dc-radio {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-height: var(--dc-size-control-sm);
    padding: 0;
    border: 0;
    border-radius: var(--dc-radius-sm);
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
    user-select: none;
  }

  .dc-radio:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-radio-circle {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-sunken);
    transition-property: border-color, background-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-radio:hover:not(:disabled) .dc-radio-circle {
    border-color: var(--dc-line-outline);
  }

  .dc-radio[data-checked='true'] .dc-radio-circle {
    border-color: var(--dc-accent-strong);
  }

  .dc-radio-dot {
    width: var(--dc-size-handle-md);
    height: var(--dc-size-handle-md);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-accent-strong);
  }

  .dc-radio:disabled .dc-radio-circle {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
  }

  .dc-radio:disabled .dc-radio-dot {
    background-color: var(--dc-text-disabled);
  }
</style>
