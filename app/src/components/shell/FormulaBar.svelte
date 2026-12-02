<script lang="ts">
  import { IconButton, Text, Tooltip } from '../../lib/craft'
  import DaxEditor from '../DaxEditor.svelte'
  import { expressionStart, formulaText } from '../../lib/editing'
  import type { DaxService } from '../../lib/daxEditor'

  // Desktop's formula bar, shown under the ribbon when a measure, calculated column or calculated
  // table is selected: `Name = expression`. With `oncommit` it is editable, with DAX IntelliSense
  // (DaxEditor: colours, suggestions, parameter info, descriptions, squiggles, Shift+Alt+F
  // format): Enter or ✓ commits (the name and the expression as one undo step), Shift+Enter
  // starts a new line, Esc or ✕ cancels. Without it (no local model) it is read-only.
  let {
    name,
    expression,
    kind,
    explain = null,
    oncommit = null,
    service = null,
  }: {
    name: string
    expression: string
    kind: string
    /** "Explain with AI" for a measure (opt-in AI; disabled with a reason until it is on). */
    explain?: { enabled: boolean; title: string; run: () => void } | null
    /** Applies the edited formula; resolves an error message, or `null` once it is applied. */
    oncommit?: ((text: string) => Promise<string | null>) | null
    /** The DAX language services of the editable formula. */
    service?: DaxService | null
  } = $props()

  let expanded = $state(false)
  let saving = $state(false)
  let editor = $state<ReturnType<typeof DaxEditor> | null>(null)
  // A textarea's value has `\n` line breaks only; the editor's ranges are offsets into it.
  const text = $derived(formulaText(name, expression).replace(/\r\n?/g, '\n'))
  // The draft follows the selected object until the user types; a new object resets it.
  let draft = $derived(text)
  let error = $derived.by((): string | null => {
    void text
    return null
  })
  const lines = $derived((oncommit ? draft : text).split('\n'))
  const changed = $derived(draft !== text)
  const rows = $derived(expanded ? Math.min(Math.max(lines.length, 3), 14) : 1)
  const errorId = `formula-error-${Math.random().toString(36).slice(2)}`

  function cancel() {
    draft = text
    error = null
  }

  async function commit() {
    if (!oncommit || saving || !changed) return
    saving = true
    const failure = await oncommit(draft)
    saving = false
    if (failure) {
      error = failure
      editor?.focus()
    } else {
      draft = text
      error = null
    }
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.shiftKey && !event.altKey && !event.ctrlKey && !event.metaKey) {
      event.preventDefault()
      void commit()
    } else if (event.key === 'Enter' && event.shiftKey && !expanded) {
      expanded = true
    } else if (event.key === 'Escape' && (changed || error)) {
      event.preventDefault()
      event.stopPropagation()
      cancel()
    }
  }

  function formatted() {
    if (draft.includes('\n')) expanded = true
  }
</script>

<div class="formula-bar" class:expanded class:editable={!!oncommit} title={oncommit ? undefined : `${kind} (read-only)`}>
  <Tooltip text={oncommit ? 'Cancel (Esc)' : `${kind} (read-only)`}>
    <IconButton
      icon="close"
      label="Cancel"
      size="sm"
      iconSize="md"
      disabled={!oncommit || !changed || saving}
      onclick={cancel}
    />
  </Tooltip>
  <Tooltip text={oncommit ? 'Commit (Enter)' : `${kind} (read-only)`}>
    <IconButton
      icon="check"
      label="Commit"
      size="sm"
      iconSize="md"
      disabled={!oncommit || !changed || saving}
      onclick={() => void commit()}
    />
  </Tooltip>
  {#if oncommit}
    <div class="editor-wrap">
      <DaxEditor
        bind:this={editor}
        bind:value={draft}
        {rows}
        label={`${kind} formula`}
        {service}
        start={expressionStart}
        readonly={saving}
        invalid={!!error}
        describedby={error ? errorId : undefined}
        onkeydown={keydown}
        onformat={formatted}
      />
      <div class="error" id={errorId} aria-live="polite">
        {#if error}<Text role="label" tone="bad">{error}</Text>{/if}
      </div>
    </div>
  {:else}
    <div
      class="formula"
      role="textbox"
      aria-readonly="true"
      aria-multiline="true"
      aria-label={`${kind} formula`}
      tabindex="0"
    >
      {#each expanded ? lines : lines.slice(0, 1) as line, i (i)}<span class="line"><span class="no">{i + 1}</span>{line}</span>{/each}
    </div>
  {/if}
  {#if explain}
    <Tooltip text={explain.title}>
      <IconButton
        icon="ai"
        label="Explain with AI"
        size="sm"
        iconSize="md"
        disabled={!explain.enabled}
        onclick={explain.run}
      />
    </Tooltip>
  {/if}
  {#if lines.length > 1 || oncommit}
    <Tooltip text={expanded ? 'Collapse the formula bar' : 'Expand the formula bar'}>
      <IconButton
        icon={expanded ? 'chevronUp' : 'chevronDown'}
        label={expanded ? 'Collapse the formula bar' : 'Expand the formula bar'}
        size="sm"
        iconSize="sm"
        pressed={expanded}
        onclick={() => (expanded = !expanded)}
      />
    </Tooltip>
  {/if}
</div>

<style>
  .formula-bar {
    display: flex;
    flex: none;
    align-items: flex-start;
    gap: var(--dc-space-gap-tight);
    min-height: var(--dc-size-bar-title);
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-panel);
  }

  .formula {
    --dc-const-formula-max-h: 220px; /* const: altura máxima da barra de fórmulas expandida */
    flex: 1;
    min-width: 0;
    max-height: var(--dc-const-formula-max-h);
    margin: 0 0 0 var(--dc-space-gap-stack);
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .formula-bar:not(.expanded) .formula {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .line {
    display: block;
    white-space: pre;
  }

  .no {
    display: inline-block;
    width: 2.5ch;
    margin-right: var(--dc-space-gap-item);
    color: var(--dc-text-muted);
    text-align: right;
    user-select: none;
    -webkit-user-select: none;
  }

  .editor-wrap {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    margin-left: var(--dc-space-gap-stack);
  }

  .formula-bar:not(.expanded) .editor-wrap :global(textarea) {
    overflow: hidden;
  }

  .error:empty {
    display: none;
  }
</style>
