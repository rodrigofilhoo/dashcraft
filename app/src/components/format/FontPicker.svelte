<script module lang="ts">
  import type { SelectOption } from '../../lib/craft'

  export const DEFAULT_FONT_FAMILIES: readonly SelectOption[] = [
    { value: 'Segoe UI', label: 'Segoe UI' },
    { value: 'Segoe UI Semibold', label: 'Segoe UI Semibold' },
    { value: 'Segoe UI Light', label: 'Segoe UI Light' },
    { value: 'Calibri', label: 'Calibri' },
    { value: 'Arial', label: 'Arial' },
    { value: 'DIN', label: 'DIN' },
    { value: 'Consolas', label: 'Consolas' },
    { value: 'Georgia', label: 'Georgia' },
    { value: 'Cambria', label: 'Cambria' },
    { value: 'Tahoma', label: 'Tahoma' },
    { value: 'Trebuchet MS', label: 'Trebuchet MS' },
    { value: 'Verdana', label: 'Verdana' },
    { value: 'Times New Roman', label: 'Times New Roman' },
    { value: 'Courier New', label: 'Courier New' },
  ]
</script>

<script lang="ts">
  import { Select } from '../../lib/craft'

  let {
    value = $bindable('Segoe UI'),
    options = DEFAULT_FONT_FAMILIES,
    size = 'sm',
    disabled = false,
    id,
    ariaLabel = 'Font family',
    onchange,
  }: {
    value?: string
    options?: readonly SelectOption[]
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    ariaLabel?: string
    onchange?: (font: string) => void
  } = $props()

  const resolvedOptions = $derived.by((): SelectOption[] => {
    const trimmed = value.trim()
    if (!trimmed || options.some((o) => o.value === trimmed)) {
      return [...options]
    }
    return [{ value: trimmed, label: trimmed }, ...options]
  })
</script>

<div class="fmt-font-picker">
  <Select
    {id}
    options={resolvedOptions}
    bind:value
    placeholder="Font…"
    {size}
    {disabled}
    {ariaLabel}
    {onchange}
  />
</div>

<style>
  .fmt-font-picker {
    display: flex;
    min-width: 0;
    width: 100%;
  }

  .fmt-font-picker :global(.dc-select) {
    width: 100%;
  }
</style>
