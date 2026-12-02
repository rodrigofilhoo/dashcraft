<script lang="ts">
  import type { Snippet } from 'svelte'
  import { uid } from '../behavior/ids'

  let {
    value = $bindable(''),
    placeholder = '',
    invalid = false,
    message,
    size = 'md',
    type = 'text',
    mono = false,
    disabled = false,
    readonly = false,
    spellcheck,
    maxlength,
    id,
    role,
    ariaLabel,
    ariaDescribedby,
    ariaExpanded,
    ariaControls,
    leading,
    trailing,
    oninput,
    onchange,
    onkeydown,
    onblur,
    onfocus,
  }: {
    value?: string
    placeholder?: string
    invalid?: boolean
    message?: string
    size?: 'sm' | 'md'
    type?: 'text' | 'password' | 'email' | 'url'
    mono?: boolean
    disabled?: boolean
    readonly?: boolean
    spellcheck?: boolean
    maxlength?: number
    id?: string
    role?: string
    ariaLabel?: string
    ariaDescribedby?: string
    ariaExpanded?: boolean
    ariaControls?: string
    leading?: Snippet
    trailing?: Snippet
    oninput?: (event: Event & { currentTarget: HTMLInputElement }) => void
    onchange?: (event: Event & { currentTarget: HTMLInputElement }) => void
    onkeydown?: (event: KeyboardEvent & { currentTarget: HTMLInputElement }) => void
    onblur?: (event: FocusEvent & { currentTarget: HTMLInputElement }) => void
    onfocus?: (event: FocusEvent & { currentTarget: HTMLInputElement }) => void
  } = $props()

  let inputEl = $state<HTMLInputElement | null>(null)

  export function focus() {
    inputEl?.focus()
  }

  export function blur() {
    inputEl?.blur()
  }

  const fallbackMsgId = uid('tf-msg')
  const msgId = $derived(message ? `${id ?? fallbackMsgId}-msg` : undefined)
  const describedBy = $derived([ariaDescribedby, msgId].filter(Boolean).join(' ') || undefined)
</script>

<div class="dc-field-wrap" data-size={size}>
  <div
    class="dc-text-field"
    data-size={size}
    data-invalid={invalid ? 'true' : undefined}
    data-disabled={disabled ? 'true' : undefined}
    data-readonly={readonly ? 'true' : undefined}
  >
    {#if leading}
      <span class="dc-field-affix">{@render leading()}</span>
    {/if}
    <input
      {id}
      bind:this={inputEl}
      {type}
      class="dc-field-input"
      class:mono
      bind:value
      {placeholder}
      {disabled}
      {readonly}
      {spellcheck}
      {maxlength}
      {role}
      aria-label={ariaLabel}
      aria-invalid={invalid ? 'true' : undefined}
      aria-describedby={describedBy}
      aria-expanded={ariaExpanded}
      aria-controls={ariaControls}
      {oninput}
      {onchange}
      {onkeydown}
      {onblur}
      {onfocus}
    />
    {#if trailing}
      <span class="dc-field-affix">{@render trailing()}</span>
    {/if}
  </div>
  {#if message}
    <p class="dc-field-message" id={msgId} data-invalid={invalid ? 'true' : undefined} role={invalid ? 'alert' : undefined}>
      {message}
    </p>
  {/if}
</div>

<style>
  .dc-field-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-text-field {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
    height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom-color: var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    transition-property: border-color, box-shadow, background-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-text-field[data-size='sm'] {
    height: var(--dc-size-control-sm);
  }

  .dc-text-field:focus-within:not([data-disabled='true']) {
    border-color: var(--dc-line-focus);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-text-field[data-invalid='true'] {
    border-color: var(--dc-status-bad-border);
    border-bottom-color: var(--dc-status-bad-solid);
  }

  .dc-text-field[data-invalid='true']:focus-within {
    outline-color: var(--dc-status-bad-solid);
  }

  .dc-text-field[data-disabled='true'] {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-field-input {
    flex: 1 1 auto;
    min-width: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    outline: none;
  }

  .dc-text-field[data-size='sm'] .dc-field-input {
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-field-input.mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .dc-field-input::placeholder {
    color: var(--dc-text-faint);
  }

  .dc-field-input:disabled::placeholder {
    color: var(--dc-text-disabled);
  }

  .dc-field-input::selection {
    background-color: var(--dc-state-text-selection);
  }

  .dc-field-affix {
    display: inline-flex;
    align-items: center;
    flex: none;
    color: var(--dc-text-muted);
  }

  .dc-field-message {
    margin: 0;
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    color: var(--dc-text-muted);
  }

  .dc-field-message[data-invalid='true'] {
    color: var(--dc-status-bad-fg);
  }
</style>
