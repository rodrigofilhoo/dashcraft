<script lang="ts">
  let {
    value = $bindable(0),
    min = 0,
    max = 100,
    step = 1,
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
    disabled?: boolean
    id?: string
    ariaLabel?: string
    oninput?: (value: number) => void
    onchange?: (value: number) => void
  } = $props()
</script>

<input
  {id}
  type="range"
  class="dc-slider dc-focus-ring"
  {min}
  {max}
  {step}
  {disabled}
  aria-label={ariaLabel}
  bind:value
  oninput={(e) => {
    const next = Number(e.currentTarget.value)
    value = next
    oninput?.(next)
  }}
  onchange={(e) => onchange?.(Number(e.currentTarget.value))}
/>

<style>
  .dc-slider {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    min-width: var(--dc-size-length-track);
    height: var(--dc-size-control-sm);
    margin: 0;
    background: transparent;
    cursor: pointer;
  }

  .dc-slider:disabled {
    opacity: var(--dc-opacity-disabled);
    cursor: default;
  }

  .dc-slider::-webkit-slider-runnable-track {
    height: var(--dc-size-groove);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
  }

  .dc-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    margin-top: calc((var(--dc-size-groove) - var(--dc-size-icon-md)) / 2 - var(--dc-stroke-thin));
    border: var(--dc-stroke-thin) solid var(--dc-line-knob-edge);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-knob);
    box-shadow: var(--dc-shadow-knob);
  }

  .dc-slider::-moz-range-track {
    height: var(--dc-size-groove);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
  }

  .dc-slider::-moz-range-thumb {
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-knob-edge);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-knob);
    box-shadow: var(--dc-shadow-knob);
  }
</style>
