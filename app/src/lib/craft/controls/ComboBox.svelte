<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import Popover from '../patterns/Popover.svelte'
  import { uid } from '../behavior/ids'
  import type { SelectOption } from './Select.svelte'

  let {
    options,
    value = $bindable(''),
    placeholder = '',
    size = 'md',
    disabled = false,
    id,
    ariaLabel,
    onchange,
  }: {
    options: readonly SelectOption[]
    value?: string
    placeholder?: string
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    ariaLabel?: string
    onchange?: (value: string) => void
  } = $props()

  let open = $state(false)
  let highlighted = $state(-1)
  let wrapEl = $state<HTMLDivElement | null>(null)
  let inputEl = $state<HTMLInputElement | null>(null)

  const listId = uid('combo-list')

  const filtered = $derived.by(() => {
    const q = value.trim().toLowerCase()
    if (!q) return options
    const matched = options.filter((o) => o.label.toLowerCase().includes(q) || o.value.toLowerCase().includes(q))
    return matched.length > 0 ? matched : options
  })

  function openMenu() {
    if (disabled) return
    open = true
    highlighted = filtered.findIndex((o) => !o.disabled)
  }

  function closeMenu() {
    open = false
  }

  function choose(opt: SelectOption) {
    if (opt.disabled) return
    value = opt.value
    onchange?.(opt.value)
    closeMenu()
    inputEl?.focus()
  }

  function handleKeydown(event: KeyboardEvent) {
    if (disabled) return
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      if (!open) openMenu()
      else if (filtered.length > 0) highlighted = (highlighted + 1) % filtered.length
    } else if (event.key === 'ArrowUp' && open) {
      event.preventDefault()
      if (filtered.length > 0) highlighted = (highlighted - 1 + filtered.length) % filtered.length
    } else if (event.key === 'Enter' && open && highlighted >= 0 && filtered[highlighted]) {
      event.preventDefault()
      choose(filtered[highlighted])
    } else if (event.key === 'Escape' && open) {
      event.preventDefault()
      event.stopPropagation()
      closeMenu()
    }
  }
</script>

<div
  bind:this={wrapEl}
  class="dc-combobox"
  data-size={size}
  data-disabled={disabled ? 'true' : undefined}
>
  <input
    {id}
    bind:this={inputEl}
    type="text"
    role="combobox"
    class="dc-combobox-input"
    bind:value
    {placeholder}
    {disabled}
    aria-label={ariaLabel}
    aria-expanded={open}
    aria-controls={open ? listId : undefined}
    aria-autocomplete="list"
    oninput={() => {
      if (!open) openMenu()
      onchange?.(value)
    }}
    onkeydown={handleKeydown}
  />
  <button
    type="button"
    class="dc-combobox-trigger"
    tabindex="-1"
    aria-label="Toggle options"
    {disabled}
    onclick={() => (open ? closeMenu() : openMenu())}
  >
    <Icon name="chevronDown" size="glyph-sm" />
  </button>
</div>

<Popover
  id={listId}
  {open}
  anchor={wrapEl}
  placement="bottom-start"
  matchWidth
  role="listbox"
  {ariaLabel}
  ondismiss={closeMenu}
>
  {#each filtered as opt, i (opt.value)}
    <button
      type="button"
      role="option"
      class="dc-combobox-option"
      aria-selected={opt.value === value}
      data-highlighted={i === highlighted ? 'true' : undefined}
      disabled={opt.disabled}
      onmouseenter={() => {
        if (!opt.disabled) highlighted = i
      }}
      onclick={() => choose(opt)}
    >
      {opt.label}
    </button>
  {/each}
</Popover>

<style>
  .dc-combobox {
    display: flex;
    align-items: stretch;
    min-width: var(--dc-size-length-field-sm);
    height: var(--dc-size-control-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom-color: var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    overflow: hidden;
  }

  .dc-combobox[data-size='sm'] {
    height: var(--dc-size-control-sm);
  }

  .dc-combobox:focus-within:not([data-disabled='true']) {
    border-color: var(--dc-line-focus);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-combobox[data-disabled='true'] {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-combobox-input {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 var(--dc-space-pad-control);
    border: 0;
    background: transparent;
    color: inherit;
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    outline: none;
  }

  .dc-combobox-input::placeholder {
    color: var(--dc-text-faint);
  }

  .dc-combobox-input::selection {
    background-color: var(--dc-state-text-selection);
  }

  .dc-combobox-trigger {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-control-sm);
    padding: 0;
    border: 0;
    border-left: var(--dc-stroke-thin) solid var(--dc-line-divider);
    background: transparent;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .dc-combobox-trigger:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-combobox-trigger:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-combobox-option {
    display: flex;
    align-items: center;
    min-height: var(--dc-size-row-menu);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-regular);
    border: 0;
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
  }

  .dc-combobox-option[data-highlighted='true']:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-combobox-option[aria-selected='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }
</style>
