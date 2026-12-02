<script lang="ts">
  import { PropertyRow, TextArea, TextField, Tooltip } from '../lib/craft'
  import { changedValue } from '../lib/editing'

  // One editable Properties pane field (description, display folder, format string). A single-line
  // field commits on Enter or when it loses focus; a multi-line one on Ctrl+Enter or focus loss.
  // Esc reverts. Empty text clears the property.
  let {
    id,
    label,
    value,
    multiline = false,
    mono = false,
    placeholder = '',
    oncommit,
  }: {
    id: string
    label: string
    value: string | null
    multiline?: boolean
    mono?: boolean
    placeholder?: string
    /** Applies the new value; resolves an error message, or `null` once it is applied. */
    oncommit: (value: string) => Promise<string | null>
  } = $props()

  // The draft follows the property until the user types; a new value resets it.
  let draft = $derived(value ?? '')
  let error = $derived.by((): string | null => {
    void value
    return null
  })
  let saving = $state(false)

  async function commit() {
    const next = changedValue(value, draft)
    if (next === undefined || saving) return
    saving = true
    error = await oncommit(next)
    saving = false
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && (draft !== (value ?? '') || error)) {
      event.preventDefault()
      event.stopPropagation()
      draft = value ?? ''
      error = null
    } else if (event.key === 'Enter' && (!multiline || event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      void commit()
    }
  }
</script>

<div class="prop-field">
  <PropertyRow {label} forId={id} layout="stacked">
    {#if multiline}
      <Tooltip text={`${label}: Ctrl+Enter or leave the field to apply, Esc to revert`} placement="left">
        <TextArea
          {id}
          {mono}
          rows={3}
          bind:value={draft}
          {placeholder}
          readonly={saving}
          invalid={!!error}
          message={error ?? undefined}
          onkeydown={keydown}
          onblur={() => void commit()}
        />
      </Tooltip>
    {:else}
      <Tooltip text={`${label}: Enter or leave the field to apply, Esc to revert`} placement="left">
        <TextField
          {id}
          {mono}
          size="sm"
          bind:value={draft}
          {placeholder}
          readonly={saving}
          spellcheck={false}
          invalid={!!error}
          message={error ?? undefined}
          onkeydown={keydown}
          onblur={() => void commit()}
        />
      </Tooltip>
    {/if}
  </PropertyRow>
</div>

<style>
  .prop-field :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .prop-field :global(.dc-field-wrap),
  .prop-field :global(.dc-textarea-wrap) {
    width: 100%;
  }
</style>
