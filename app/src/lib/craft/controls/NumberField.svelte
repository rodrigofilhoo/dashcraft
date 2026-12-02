<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import { uid } from '../behavior/ids'

  let {
    value = $bindable(''),
    min,
    max,
    step = 1,
    unit,
    placeholder = '',
    invalid = false,
    message,
    size = 'md',
    disabled = false,
    readonly = false,
    id,
    ariaLabel,
    oninput,
    onchange,
    onkeydown,
    onblur,
  }: {
    value?: string | number
    min?: number
    max?: number
    step?: number
    unit?: string
    placeholder?: string
    invalid?: boolean
    message?: string
    size?: 'sm' | 'md'
    disabled?: boolean
    readonly?: boolean
    id?: string
    ariaLabel?: string
    oninput?: (value: string) => void
    onchange?: (value: string) => void
    onkeydown?: (event: KeyboardEvent) => void
    onblur?: (event: FocusEvent) => void
  } = $props()

  const fallbackMsgId = uid('nf-msg')
  const msgId = $derived(message ? `${id ?? fallbackMsgId}-msg` : undefined)

  function nudge(delta: number) {
    if (disabled || readonly) return
    const parsed = Number(value)
    const base = Number.isFinite(parsed) ? parsed : (min ?? 0)
    let next = base + delta * step
    if (min !== undefined) next = Math.max(min, next)
    if (max !== undefined) next = Math.min(max, next)
    const nextStr = String(Number(next.toPrecision(12)))
    value = typeof value === 'number' ? Number(nextStr) : nextStr
    oninput?.(nextStr)
    onchange?.(nextStr)
  }

  function handleKeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (event.key === 'ArrowUp') {
      event.preventDefault()
      nudge(1)
    } else if (event.key === 'ArrowDown') {
      event.preventDefault()
      nudge(-1)
    }
    onkeydown?.(event)
  }
</script>

<div class="dc-number-wrap" data-size={size}>
  <div
    class="dc-number-field"
    data-size={size}
    data-invalid={invalid ? 'true' : undefined}
    data-disabled={disabled ? 'true' : undefined}
  >
    <input
      {id}
      type="text"
      inputmode="decimal"
      class="dc-number-input"
      value={String(value)}
      {placeholder}
      {disabled}
      {readonly}
      aria-label={ariaLabel}
      aria-invalid={invalid ? 'true' : undefined}
      aria-describedby={msgId}
      oninput={(e) => {
        const next = e.currentTarget.value
        value = typeof value === 'number' && next !== '' && !Number.isNaN(Number(next)) ? Number(next) : next
        oninput?.(next)
      }}
      onchange={(e) => onchange?.(e.currentTarget.value)}
      onkeydown={handleKeydown}
      {onblur}
    />
    {#if unit}
      <span class="dc-number-unit">{unit}</span>
    {/if}
    {#if !readonly}
      <div class="dc-number-steppers">
        <button
          type="button"
          class="dc-step-btn"
          tabindex="-1"
          aria-label="Increment"
          {disabled}
          onclick={() => nudge(1)}
        >
          <Icon name="chevronUp" size="glyph-sm" />
        </button>
        <button
          type="button"
          class="dc-step-btn"
          tabindex="-1"
          aria-label="Decrement"
          {disabled}
          onclick={() => nudge(-1)}
        >
          <Icon name="chevronDown" size="glyph-sm" />
        </button>
      </div>
    {/if}
  </div>
  {#if message}
    <p class="dc-number-message" id={msgId} data-invalid={invalid ? 'true' : undefined} role={invalid ? 'alert' : undefined}>
      {message}
    </p>
  {/if}
</div>

<style>
  .dc-number-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-number-field {
    display: flex;
    align-items: stretch;
    gap: var(--dc-space-gap-tight);
    height: var(--dc-size-control-md);
    padding-left: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom-color: var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    overflow: hidden;
  }

  .dc-number-field[data-size='sm'] {
    height: var(--dc-size-control-sm);
  }

  .dc-number-field:focus-within:not([data-disabled='true']) {
    border-color: var(--dc-line-focus);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-number-field[data-invalid='true'] {
    border-color: var(--dc-status-bad-border);
    border-bottom-color: var(--dc-status-bad-solid);
  }

  .dc-number-field[data-disabled='true'] {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-number-input {
    flex: 1 1 auto;
    min-width: 0;
    width: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    font-variant-numeric: tabular-nums;
    outline: none;
  }

  .dc-number-input::selection {
    background-color: var(--dc-state-text-selection);
  }

  .dc-number-unit {
    display: inline-flex;
    align-items: center;
    padding-right: var(--dc-space-gap-inline);
    color: var(--dc-text-muted);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
  }

  .dc-number-steppers {
    display: flex;
    flex-direction: column;
    flex: none;
    border-left: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .dc-step-btn {
    flex: 1 1 0;
    display: grid;
    place-items: center;
    width: var(--dc-size-icon-md);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .dc-step-btn:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-step-btn:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-number-message {
    margin: 0;
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    color: var(--dc-text-muted);
  }

  .dc-number-message[data-invalid='true'] {
    color: var(--dc-status-bad-fg);
  }
</style>
