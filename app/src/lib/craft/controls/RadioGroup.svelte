<script module lang="ts">
  export const RADIO_GROUP_CTX = Symbol('dc-radio-group')

  export interface RadioGroupContext {
    getValue: () => string
    getName: () => string
    isDisabled: () => boolean
    select: (value: string) => void
  }
</script>

<script lang="ts">
  import { setContext, type Snippet } from 'svelte'
  import { rovingFocus } from '../behavior/roving'
  import { uid } from '../behavior/ids'

  let {
    value = $bindable(''),
    name = uid('rg'),
    orientation = 'vertical',
    disabled = false,
    ariaLabel,
    onchange,
    children,
  }: {
    value?: string
    name?: string
    orientation?: 'vertical' | 'horizontal'
    disabled?: boolean
    ariaLabel?: string
    onchange?: (value: string) => void
    children: Snippet
  } = $props()

  function select(next: string) {
    if (disabled || next === value) return
    value = next
    onchange?.(next)
  }

  setContext<RadioGroupContext>(RADIO_GROUP_CTX, {
    getValue: () => value,
    getName: () => name,
    isDisabled: () => disabled,
    select,
  })
</script>

<div
  class="dc-radio-group"
  role="radiogroup"
  aria-label={ariaLabel}
  aria-disabled={disabled ? 'true' : undefined}
  data-orientation={orientation}
  use:rovingFocus={{
    orientation,
    selector: '[role="radio"]',
    onSelect: (el) => {
      const next = el.getAttribute('data-value')
      if (next !== null) select(next)
    },
  }}
>
  {@render children()}
</div>

<style>
  .dc-radio-group {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-row);
  }

  .dc-radio-group[data-orientation='horizontal'] {
    flex-direction: row;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-item);
  }
</style>
