<script module lang="ts">
  export interface SelectOption {
    value: string
    label: string
    disabled?: boolean
  }
</script>

<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import Popover from '../patterns/Popover.svelte'
  import { createTypeahead, findTypeaheadMatch } from '../behavior/typeahead'
  import { uid } from '../behavior/ids'

  let {
    options,
    value = $bindable(''),
    placeholder = 'Select…',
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
  let triggerEl = $state<HTMLButtonElement | null>(null)

  const listId = uid('select-list')
  const typeahead = createTypeahead()

  const selectedOption = $derived(options.find((o) => o.value === value) ?? null)

  function openList() {
    if (disabled) return
    open = true
    const idx = options.findIndex((o) => o.value === value && !o.disabled)
    highlighted = idx >= 0 ? idx : options.findIndex((o) => !o.disabled)
  }

  function closeList(restoreFocus = true) {
    open = false
    typeahead.reset()
    if (restoreFocus) triggerEl?.focus()
  }

  function selectIndex(idx: number) {
    const opt = options[idx]
    if (!opt || opt.disabled) return
    value = opt.value
    onchange?.(opt.value)
    closeList(true)
  }

  function stepHighlight(delta: 1 | -1) {
    if (options.length === 0) return
    let idx = highlighted
    for (let i = 0; i < options.length; i++) {
      idx = (idx + delta + options.length) % options.length
      if (!options[idx]?.disabled) {
        highlighted = idx
        return
      }
    }
  }

  function handleTriggerKeydown(event: KeyboardEvent) {
    if (disabled) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp' || event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      if (!open) {
        openList()
      } else if (event.key === 'ArrowDown') {
        stepHighlight(1)
      } else if (event.key === 'ArrowUp') {
        stepHighlight(-1)
      } else if (highlighted >= 0) {
        selectIndex(highlighted)
      }
      return
    }
    if (event.key === 'Home' && open) {
      event.preventDefault()
      highlighted = options.findIndex((o) => !o.disabled)
      return
    }
    if (event.key === 'End' && open) {
      event.preventDefault()
      for (let i = options.length - 1; i >= 0; i--) {
        if (!options[i]?.disabled) {
          highlighted = i
          break
        }
      }
      return
    }
    if (event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey) {
      const q = typeahead.push(event.key)
      const enabledOptions = options.filter((o) => !o.disabled)
      const start = Math.max(0, highlighted)
      const idx = findTypeaheadMatch(options, (o) => (o.disabled ? '' : o.label), q, start)
      if (idx >= 0) {
        if (open) {
          highlighted = idx
        } else if (enabledOptions.length > 0) {
          value = options[idx].value
          onchange?.(value)
        }
      }
    }
  }
</script>

<button
  {id}
  bind:this={triggerEl}
  type="button"
  role="combobox"
  class="dc-select dc-focus-ring"
  data-size={size}
  data-open={open ? 'true' : undefined}
  aria-label={ariaLabel}
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={open ? listId : undefined}
  {disabled}
  onclick={() => (open ? closeList(true) : openList())}
  onkeydown={handleTriggerKeydown}
>
  <span class="dc-select-value" data-placeholder={selectedOption ? undefined : 'true'}>
    {selectedOption ? selectedOption.label : placeholder}
  </span>
  <Icon name="chevronDown" size="glyph-sm" />
</button>

<Popover
  id={listId}
  {open}
  anchor={triggerEl}
  placement="bottom-start"
  matchWidth
  role="listbox"
  {ariaLabel}
  ondismiss={() => closeList(true)}
>
  {#each options as opt, i (opt.value)}
    <button
      type="button"
      role="option"
      class="dc-select-option"
      aria-selected={opt.value === value}
      data-highlighted={i === highlighted ? 'true' : undefined}
      disabled={opt.disabled}
      onmouseenter={() => {
        if (!opt.disabled) highlighted = i
      }}
      onclick={() => selectIndex(i)}
    >
      <span class="dc-select-check" aria-hidden="true">
        {#if opt.value === value}
          <Icon name="check" size="glyph-sm" />
        {/if}
      </span>
      <span class="dc-select-opt-label">{opt.label}</span>
    </button>
  {/each}
</Popover>

<style>
  .dc-select {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    min-width: var(--dc-size-length-short);
    height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom-color: var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
  }

  .dc-select[data-size='sm'] {
    height: var(--dc-size-control-sm);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-select:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-select:disabled {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-select-value {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-select-value[data-placeholder='true'] {
    color: var(--dc-text-faint);
  }

  .dc-select-option {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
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

  .dc-select-option[data-highlighted='true']:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-select-option[aria-selected='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  .dc-select-option[aria-selected='true'][data-highlighted='true'] {
    background-color: var(--dc-state-selected-hover);
  }

  .dc-select-option:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-select-check {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dc-size-icon-sm);
    flex: none;
    color: var(--dc-accent-text);
  }

  .dc-select-opt-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
