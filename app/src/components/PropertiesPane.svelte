<script lang="ts">
  import { Button, EmptyState, Notice, Text, Tooltip } from '../lib/craft'
  import CodeView from './CodeView.svelte'
  import PropertyField from './PropertyField.svelte'
  import type { ObjectDetailsDto, ObjectKindDto } from '../lib/bindings'

  let {
    details,
    loading,
    error,
    explain = null,
    edit = null,
  }: {
    details: ObjectDetailsDto | null
    loading: boolean
    error: string | null
    /** "Explain with AI" for the selected measure (opt-in AI; disabled with a reason until it is on). */
    explain?: { enabled: boolean; title: string; run: () => void } | null
    /** Editable fields of the selected object; read-only without. */
    edit?: PropertyEdit | null
  } = $props()

  // The edited object's fields replace their read-only rows.
  const editing = $derived(edit && details && edit.id === details.id ? edit : null)
  const EDITED_LABELS = ['Format string', 'Display folder']
  const properties = $derived(editing ? (details?.properties ?? []).filter((p) => !EDITED_LABELS.includes(p.label)) : (details?.properties ?? []))

  const KIND_LABELS: Record<ObjectKindDto, string> = {
    model: 'Model',
    database: 'Database',
    table: 'Table',
    column: 'Column',
    measure: 'Measure',
    partition: 'Partition',
    hierarchy: 'Hierarchy',
    level: 'Level',
    relationship: 'Relationship',
    expression: 'Expression',
    queryGroup: 'Query group',
    role: 'Role',
    tablePermission: 'Table permission',
    culture: 'Culture',
    perspective: 'Perspective',
    report: 'Report',
    page: 'Page',
    visual: 'Visual',
    filter: 'Filter',
  }
</script>

<script module lang="ts">
  /** The editable properties of the selected measure, column or table (`model.*.update`). */
  export interface PropertyEdit {
    /** The object's id (`details.id`): the fields belong to this object. */
    id: number
    description: string | null
    /** Shown for a measure or column; `undefined` hides the field (tables). */
    displayFolder?: string | null
    formatString?: string | null
    /** Applies one changed field (`''` clears it); resolves an error message or `null`. */
    commit: (field: 'description' | 'displayFolder' | 'formatString', value: string) => Promise<string | null>
  }
</script>

<section class="properties" aria-label="Properties" aria-busy={loading}>
  {#if error}
    <div class="pad">
      <Notice tone="bad">{error}</Notice>
    </div>
  {:else if !details}
    <EmptyState title={loading ? 'Loading…' : 'Select a table, field, query, page, visual or filter.'} />
  {:else}
    <header class="object-header" class:stale={loading}>
      <span class="kind"><Text role="caption" tone="accent">{KIND_LABELS[details.kind]}</Text></span>
      <h3 title={details.name}><Text role="heading" as="span">{details.name}</Text></h3>
      {#if details.parent}
        <span class="parent" title={details.parent}>
          <Text role="label" shade="muted" truncate>in {details.parent}</Text>
        </span>
      {/if}
      {#if explain && details.kind === 'measure'}
        <div class="explain-wrap">
          <Tooltip text={explain.title} placement="left">
            <Button size="sm" icon="ai" disabled={!explain.enabled} onclick={explain.run}>
              Explain with AI
            </Button>
          </Tooltip>
        </div>
      {/if}
    </header>

    {#if editing}
      {#key editing.id}
        <div class="edit" role="group" aria-label={`Edit ${details.name}`}>
          <PropertyField id="prop-description" label="Description" value={editing.description} multiline placeholder="Add a description" oncommit={(v) => editing.commit('description', v)} />
          {#if editing.displayFolder !== undefined}
            <PropertyField id="prop-display-folder" label="Display folder" value={editing.displayFolder} placeholder="None" oncommit={(v) => editing.commit('displayFolder', v)} />
          {/if}
          {#if editing.formatString !== undefined}
            <PropertyField id="prop-format-string" label="Format string" value={editing.formatString} mono placeholder="None" oncommit={(v) => editing.commit('formatString', v)} />
          {/if}
        </div>
      {/key}
    {:else if details.description}
      <p class="description"><Text role="body" shade="muted">{details.description}</Text></p>
    {/if}

    {#if properties.length > 0}
      <dl class="props">
        {#each properties as p, i (i)}
          <dt>{p.label}</dt>
          <dd class:mono={p.mono} title={p.tooltip ?? undefined}>{p.value}</dd>
        {/each}
      </dl>
    {/if}

    {#each details.code as block, i (i)}
      <div class="code-block">
        <CodeView text={block.text} language={block.language} label={block.label} compact />
      </div>
    {/each}

    {#if details.annotations.length > 0}
      <details class="section">
        <summary>Annotations ({details.annotations.length})</summary>
        <dl class="props">
          {#each details.annotations as a, i (i)}
            <dt class="mono">{a.label}</dt>
            <dd class="mono">{a.value}</dd>
          {/each}
        </dl>
      </details>
    {/if}

    {#if details.extra.length > 0}
      <details class="section">
        <summary><Tooltip text="Properties DashCraft does not model yet; kept for lossless round-tripping">Other properties ({details.extra.length})</Tooltip></summary>
        <dl class="props">
          {#each details.extra as a, i (i)}
            <dt class="mono">{a.label}</dt>
            <dd class="mono">{a.value}</dd>
          {/each}
        </dl>
      </details>
    {/if}

    {#if details.origin}
      <p class="origin" title="Source file in the opened folder or archive">
        <Text role="label" shade="muted">Source</Text>
        <code>{details.origin}</code>
      </p>
    {/if}
  {/if}
</section>

<style>
  .properties {
    height: 100%;
    overflow: auto;
    padding-bottom: var(--dc-space-pad-roomy);
  }

  .pad {
    padding: var(--dc-space-pad-regular);
  }

  .object-header {
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .object-header.stale {
    opacity: var(--dc-opacity-disabled);
  }

  .kind {
    display: block;
    font-weight: var(--dc-type-body-strong-weight);
    text-transform: uppercase;
  }

  h3 {
    margin: var(--dc-space-gap-tight) 0 0;
    overflow-wrap: anywhere;
  }

  .parent {
    display: block;
    overflow: hidden;
  }

  .explain-wrap {
    margin-top: var(--dc-space-gap-stack);
  }

  .edit {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment) var(--dc-space-gap-tight);
  }

  .description {
    margin: var(--dc-space-gap-item) var(--dc-space-pad-segment) 0;
    white-space: pre-wrap;
  }

  .props {
    --dc-const-prop-label-col: 80px; /* const: largura mínima da coluna de rótulos em Propriedades */
    display: grid;
    grid-template-columns: minmax(var(--dc-const-prop-label-col), max-content) 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-section);
    margin: 0;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
  }

  dt {
    color: var(--dc-text-muted);
    overflow-wrap: anywhere;
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  dd[title] {
    text-decoration: underline dotted var(--dc-text-faint);
    text-underline-offset: var(--dc-stroke-heavy);
    cursor: help;
  }

  .mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .code-block {
    margin: 0 var(--dc-space-pad-segment) var(--dc-space-gap-item);
  }

  .section {
    margin: 0 var(--dc-space-pad-segment) var(--dc-space-gap-stack);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .section summary {
    padding: var(--dc-space-pad-control) 0;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .section .props {
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .origin {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    margin: var(--dc-space-gap-stack) var(--dc-space-pad-segment) 0;
    padding-top: var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .origin code {
    overflow-wrap: anywhere;
  }
</style>
