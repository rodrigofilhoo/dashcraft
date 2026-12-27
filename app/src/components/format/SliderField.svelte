<script lang="ts">
  import { NumberField, Slider } from '../../lib/craft'

  let {
    value = $bindable(0),
    min = 0,
    max = 100,
    step = 1,
    unit,
    size = 'sm',
    disabled = false,
    id,
    ariaLabel,
    oninput,
    onchange,
  }: {
    value?: number
    min?: number
    max?: number
    step?: number
    unit?: string
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    ariaLabel?: string
    oninput?: (value: number) => void
    onchange?: (value: number) => void
  } = $props()

  function clamp(next: number): number {
    if (!Number.isFinite(next)) return min
    return Math.min(max, Math.max(min, next))
  }

  function handleSliderInput(next: number) {
    const clamped = clamp(next)
    value = clamped
    oninput?.(clamped)
  }

  function handleSliderChange(next: number) {
    const clamped = clamp(next)
    value = clamped
    onchange?.(clamped)
  }

  function handleNumberInput(raw: string) {
    const parsed = Number(raw)
    if (raw.trim() !== '' && Number.isFinite(parsed)) {
      const clamped = clamp(parsed)
      value = clamped
      oninput?.(clamped)
    }
  }

  function handleNumberChange(raw: string) {
    const parsed = Number(raw)
    const clamped = clamp(parsed)
    value = clamped
    onchange?.(clamped)
  }
</script>

<div class="fmt-slider-field">
  <div class="fmt-slider-track">
    <Slider
      {min}
      {max}
      {step}
      {disabled}
      {ariaLabel}
      value={clamp(value)}
      oninput={handleSliderInput}
      onchange={handleSliderChange}
    />
  </div>
  <div class="fmt-slider-number">
    <NumberField
      {id}
      {min}
      {max}
      {step}
      {unit}
      {size}
      {disabled}
      {ariaLabel}
      value={clamp(value)}
      oninput={handleNumberInput}
      onchange={handleNumberChange}
    />
  </div>
</div>

<style>
  .fmt-slider-field {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
    width: 100%;
  }

  .fmt-slider-track {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: center;
  }

  .fmt-slider-number {
    flex: 0 0 auto;
    width: var(--dc-size-length-number-sm);
  }
</style>
