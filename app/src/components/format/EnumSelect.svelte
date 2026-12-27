<script module lang="ts">
  import type { SelectOption } from '../../lib/craft'

  export type EnumSelectOption = string | SelectOption

  export function normalizeEnumOptions(options: readonly EnumSelectOption[]): SelectOption[] {
    return options.map((opt) => (typeof opt === 'string' ? { value: opt, label: opt } : opt))
  }
</script>

<script lang="ts">
  import { Button, Select, Tooltip } from '../../lib/craft'

  let {
    options,
    value = $bindable(''),
    placeholder = 'Select…',
    size = 'sm',
    disabled = false,
    supportsFx = false,
    hasFx = false,
    id,
    ariaLabel,
    onchange,
    onfx,
  }: {
    options: readonly EnumSelectOption[]
    value?: string
    placeholder?: string
    size?: 'sm' | 'md'
    disabled?: boolean
    supportsFx?: boolean
    hasFx?: boolean
    id?: string
    ariaLabel?: string
    onchange?: (value: string) => void
    onfx?: () => void
  } = $props()

  const normalizedOptions = $derived(normalizeEnumOptions(options))
</script>

<div class="fmt-enum-select">
  <div class="fmt-enum-control">
    <Select
      {id}
      options={normalizedOptions}
      bind:value
      {placeholder}
      {size}
      {disabled}
      {ariaLabel}
      {onchange}
    />
  </div>
  {#if supportsFx}
    <Tooltip text="Conditional formatting (fx)">
      <Button
        variant={hasFx ? 'primary' : 'subtle'}
        size="sm"
        ariaLabel="Conditional formatting"
        {disabled}
        onclick={() => onfx?.()}
      >
        fx
      </Button>
    </Tooltip>
  {/if}
</div>

<style>
  .fmt-enum-select {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    width: 100%;
  }

  .fmt-enum-control {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
  }

  .fmt-enum-control :global(.dc-select) {
    width: 100%;
  }
</style>
