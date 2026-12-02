<script lang="ts">
  import { uid } from '../behavior/ids'

  let {
    value = $bindable(''),
    placeholder = '',
    invalid = false,
    message,
    rows = 3,
    mono = false,
    disabled = false,
    readonly = false,
    spellcheck,
    maxlength,
    resize = 'vertical',
    id,
    ariaLabel,
    ariaDescribedby,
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
    rows?: number
    mono?: boolean
    disabled?: boolean
    readonly?: boolean
    spellcheck?: boolean
    maxlength?: number
    resize?: 'none' | 'vertical' | 'both'
    id?: string
    ariaLabel?: string
    ariaDescribedby?: string
    oninput?: (event: Event & { currentTarget: HTMLTextAreaElement }) => void
    onchange?: (event: Event & { currentTarget: HTMLTextAreaElement }) => void
    onkeydown?: (event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) => void
    onblur?: (event: FocusEvent & { currentTarget: HTMLTextAreaElement }) => void
    onfocus?: (event: FocusEvent & { currentTarget: HTMLTextAreaElement }) => void
  } = $props()

  const fallbackMsgId = uid('ta-msg')
  const msgId = $derived(message ? `${id ?? fallbackMsgId}-msg` : undefined)
  const describedBy = $derived([ariaDescribedby, msgId].filter(Boolean).join(' ') || undefined)
</script>

<div class="dc-textarea-wrap">
  <textarea
    {id}
    class="dc-textarea"
    class:mono
    data-invalid={invalid ? 'true' : undefined}
    data-resize={resize}
    {rows}
    bind:value
    {placeholder}
    {disabled}
    {readonly}
    {spellcheck}
    {maxlength}
    aria-label={ariaLabel}
    aria-invalid={invalid ? 'true' : undefined}
    aria-describedby={describedBy}
    {oninput}
    {onchange}
    {onkeydown}
    {onblur}
    {onfocus}
  ></textarea>
  {#if message}
    <p class="dc-textarea-message" id={msgId} data-invalid={invalid ? 'true' : undefined} role={invalid ? 'alert' : undefined}>
      {message}
    </p>
  {/if}
</div>

<style>
  .dc-textarea-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-textarea {
    width: 100%;
    min-width: 0;
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom-color: var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    transition-property: border-color, box-shadow, background-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-textarea.mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .dc-textarea[data-resize='none'] {
    resize: none;
  }

  .dc-textarea[data-resize='vertical'] {
    resize: vertical;
  }

  .dc-textarea[data-resize='both'] {
    resize: both;
  }

  .dc-textarea::placeholder {
    color: var(--dc-text-faint);
  }

  .dc-textarea::selection {
    background-color: var(--dc-state-text-selection);
  }

  .dc-textarea:focus:not(:disabled) {
    border-color: var(--dc-line-focus);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-textarea[data-invalid='true'] {
    border-color: var(--dc-status-bad-border);
    border-bottom-color: var(--dc-status-bad-solid);
  }

  .dc-textarea[data-invalid='true']:focus {
    outline-color: var(--dc-status-bad-solid);
  }

  .dc-textarea:disabled {
    background-color: var(--dc-state-disabled-fill);
    border-color: var(--dc-line-border);
    color: var(--dc-text-disabled);
  }

  .dc-textarea-message {
    margin: 0;
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    color: var(--dc-text-muted);
  }

  .dc-textarea-message[data-invalid='true'] {
    color: var(--dc-status-bad-fg);
  }
</style>
