<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    FieldRow,
    IconButton,
    Notice,
    Select,
    Stack,
    Text,
    TextField,
  } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { ops, type QnaSynonymEntry } from '../../lib/ops'

  let {
    docId,
    tree,
    initialTab = 'synonyms',
    onclose,
    onchanged,
  }: {
    docId: string
    tree: ModelTreeDto
    initialTab?: 'synonyms' | 'language' | 'yaml'
    onclose: () => void
    onchanged: () => Promise<void>
  } = $props()

  const tables = $derived(tree.tables.filter((t) => t.kind !== 'calculationGroup'))
  let tab = $state<'synonyms' | 'language' | 'yaml'>('synonyms')
  let culture = $state('en-US')
  let synonyms = $state<QnaSynonymEntry[]>([])
  let yamlText = $state('')

  let addTable = $state('')
  let addField = $state('')
  let addTerms = $state('')

  let loading = $state(true)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let info = $state<string | null>(null)

  const addFields = $derived.by(() => {
    const t = tables.find((x) => x.name === addTable)
    if (!t) return []
    return [
      ...t.columns.filter((c) => c.kind !== 'rowNumber').map((c) => c.name),
      ...t.measures.map((m) => m.name),
    ]
  })

  async function load() {
    loading = true
    error = null
    const res = await ops.qnaSchemaGet({ docId })
    loading = false
    if (!res.ok) {
      error = res.error
      return
    }
    culture = res.value.culture
    synonyms = res.value.synonyms
    if (!addTable && tables[0]) addTable = tables[0].name
    const exp = await ops.qnaSchemaExportYaml({ docId, culture })
    if (exp.ok) yamlText = exp.value.yaml
  }

  $effect(() => {
    tab = initialTab
    void load()
  })

  function addSynonymRow() {
    const terms = addTerms
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
    if (!addTable || terms.length === 0) return
    const field = addField.trim() || null
    const idx = synonyms.findIndex((s) => s.table === addTable && (s.field ?? null) === field)
    if (idx >= 0) {
      const merged = [...new Set([...synonyms[idx].terms, ...terms])]
      synonyms = synonyms.map((s, i) => (i === idx ? { ...s, terms: merged } : s))
    } else {
      synonyms = [...synonyms, { table: addTable, field, terms }]
    }
    addTerms = ''
  }

  function removeSynonym(idx: number) {
    synonyms = synonyms.filter((_, i) => i !== idx)
  }

  async function saveSynonyms() {
    saving = true
    error = null
    info = null
    try {
      const res = await ops.qnaSchemaUpdate({
        docId,
        culture,
        synonyms,
        reviewedTerms: [],
      })
      if (!res.ok) {
        error = res.error
        return
      }
      info = 'Q&A linguistic schema updated.'
      await onchanged()
    } finally {
      saving = false
    }
  }

  async function importYaml() {
    saving = true
    error = null
    info = null
    try {
      const res = await ops.qnaSchemaImportYaml({ docId, culture, yaml: yamlText })
      if (!res.ok) {
        error = res.error
        return
      }
      info = 'Imported YAML linguistic schema.'
      await load()
      await onchanged()
    } finally {
      saving = false
    }
  }
</script>

<Dialog title="Q&A setup & linguistic schema" width={620} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
    {#if info}
      <Notice tone="good">{info}</Notice>
    {/if}

    <div class="tab-row">
      <Button variant={tab === 'synonyms' ? 'primary' : 'secondary'} size="sm" onclick={() => (tab = 'synonyms')}>Synonyms</Button>
      <Button variant={tab === 'language' ? 'primary' : 'secondary'} size="sm" onclick={() => (tab = 'language')}>Language</Button>
      <Button variant={tab === 'yaml' ? 'primary' : 'secondary'} size="sm" onclick={() => (tab = 'yaml')}>Linguistic schema (YAML)</Button>
    </div>

    {#if loading}
      <Text role="body" shade="muted">Loading linguistic schema…</Text>
    {:else if tab === 'language'}
      <FieldRow label="Q&A Language / Culture">
        <Select
          ariaLabel="Q&A language"
          value={culture}
          options={[
            { value: 'en-US', label: 'English (United States) — en-US' },
            { value: 'pt-BR', label: 'Portuguese (Brazil) — pt-BR' },
            { value: 'es-ES', label: 'Spanish (Spain) — es-ES' },
            { value: 'fr-FR', label: 'French (France) — fr-FR' },
            { value: 'de-DE', label: 'German (Germany) — de-DE' },
          ]}
          onchange={(v) => (culture = v)}
        />
      </FieldRow>
    {:else if tab === 'synonyms'}
      <div class="syn-add">
        <Select
          ariaLabel="Table"
          value={addTable}
          options={tables.map((t) => ({ value: t.name, label: t.name }))}
          onchange={(v) => {
            addTable = v
            addField = ''
          }}
        />
        <Select
          ariaLabel="Field (optional)"
          value={addField}
          options={[{ value: '', label: '(Whole table)' }, ...addFields.map((f) => ({ value: f, label: f }))]}
          onchange={(v) => (addField = v)}
        />
        <TextField bind:value={addTerms} ariaLabel="Synonyms (comma-separated)" placeholder="e.g. Shop, Branch" />
        <Button variant="secondary" size="sm" onclick={addSynonymRow}>Add</Button>
      </div>
      <div class="syn-list">
        {#each synonyms as s, idx (idx)}
          <div class="syn-row">
            <Text role="body-strong">{s.field ? `${s.table}[${s.field}]` : s.table}</Text>
            <Text role="body" shade="muted">{s.terms.join(', ')}</Text>
            <IconButton icon="close" label="Remove synonym" size="sm" onclick={() => removeSynonym(idx)} />
          </div>
        {:else}
          <Text role="body" shade="muted">No synonyms defined yet.</Text>
        {/each}
      </div>
    {:else}
      <FieldRow label="YAML linguistic schema">
        <!-- design: allow(primitive/bypass, editor multilinha de esquema linguístico YAML) -->
        <textarea
          class="dc-textarea"
          rows="10"
          aria-label="YAML linguistic schema"
          bind:value={yamlText}
        ></textarea>
      </FieldRow>
    {/if}
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" disabled={saving} onclick={onclose}>Close</Button>
      {#if tab === 'yaml'}
        <Button variant="primary" disabled={saving} onclick={importYaml}>{saving ? 'Importing…' : 'Import YAML'}</Button>
      {:else}
        <Button variant="primary" disabled={saving} onclick={saveSynonyms}>{saving ? 'Saving…' : 'Save'}</Button>
      {/if}
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .tab-row {
    display: flex;
    gap: var(--dc-space-gap-stack);
  }
  .syn-add {
    display: grid;
    grid-template-columns: 1fr 1fr 1.2fr auto;
    gap: var(--dc-space-gap-stack);
    align-items: center;
  }
  .syn-list {
    --dc-const-syn-list-h: 220px; /* const: altura máxima da lista de sinônimos */
    max-height: var(--dc-const-syn-list-h);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .syn-row {
    --dc-const-syn-key-w: 180px; /* const: largura da coluna objeto */
    display: grid;
    grid-template-columns: var(--dc-const-syn-key-w) minmax(0, 1fr) auto;
    gap: var(--dc-space-gap-stack);
    align-items: center;
    padding: var(--dc-space-pad-chip) 0;
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }
  .dc-textarea {
    width: 100%;
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-label-size);
    resize: vertical;
  }
</style>
