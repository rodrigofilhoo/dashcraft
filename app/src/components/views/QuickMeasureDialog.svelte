<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    FieldRow,
    Notice,
    NumberField,
    Select,
    Stack,
    Text,
    TextField,
  } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { ops, type QuickTemplateOut } from '../../lib/ops'

  let {
    docId,
    tree,
    defaultTable = null,
    onclose,
    oncreated,
  }: {
    docId: string
    tree: ModelTreeDto
    defaultTable?: string | null
    onclose: () => void
    oncreated: () => Promise<void>
  } = $props()

  const tables = $derived(tree.tables.filter((t) => t.kind !== 'calculationGroup'))
  const allFields = $derived.by(() => {
    const out: Array<{ key: string; table: string; field: string; label: string; isDate: boolean }> = []
    for (const t of tables) {
      for (const m of t.measures) {
        out.push({ key: `${t.name}::${m.name}`, table: t.name, field: m.name, label: `${t.name}[${m.name}] (measure)`, isDate: false })
      }
      for (const c of t.columns) {
        if (c.kind === 'rowNumber') continue
        out.push({
          key: `${t.name}::${c.name}`,
          table: t.name,
          field: c.name,
          label: `${t.name}[${c.name}]`,
          isDate: c.dataType === 'dateTime',
        })
      }
    }
    return out
  })
  const dateFields = $derived(allFields.filter((f) => f.isDate))

  let templates = $state<QuickTemplateOut[]>([])
  let templateId = $state('yoyPct')
  let homeTable = $state('')
  let measureName = $state('')
  let baseKey = $state('')
  let baseAgg = $state('SUM')
  let categoryKey = $state('')
  let dateKey = $state('')
  let secondKey = $state('')
  let filterValue = $state('')
  let periods = $state(3)
  let previewDax = $state('')

  let saving = $state(false)
  let error = $state<string | null>(null)

  const currentTemplate = $derived(templates.find((t) => t.id === templateId) ?? null)

  function splitKey(k: string): { table: string; field: string; aggregation?: string } | null {
    const idx = k.indexOf('::')
    if (idx < 0) return null
    return { table: k.slice(0, idx), field: k.slice(idx + 2) }
  }

  $effect(() => {
    if (!homeTable) homeTable = defaultTable ?? tables[0]?.name ?? ''
    if (!baseKey && allFields.length > 0) baseKey = allFields[0].key
    if (!categoryKey && allFields.length > 0) categoryKey = allFields[0].key
    if (!dateKey && dateFields.length > 0) dateKey = dateFields[0].key
    if (!secondKey && allFields.length > 1) secondKey = allFields[1].key
  })

  $effect(() => {
    void (async () => {
      const res = await ops.modelMeasureQuickTemplates({})
      if (res.ok) {
        templates = res.value.templates
        if (!templates.some((t) => t.id === templateId) && templates[0]) {
          templateId = templates[0].id
        }
      }
    })()
  })

  $effect(() => {
    const t = currentTemplate
    const b = splitKey(baseKey)
    if (t && b && !measureName) {
      measureName = `${b.field} ${t.name}`
    }
  })

  async function refreshPreview() {
    const base = splitKey(baseKey)
    if (!base || !homeTable) return
    base.aggregation = baseAgg
    const res = await ops.modelMeasureCreateQuick({
      docId,
      templateId,
      table: homeTable,
      name: measureName.trim() || 'Quick Measure',
      base,
      category: currentTemplate?.needsCategory ? splitKey(categoryKey) : null,
      date: currentTemplate?.needsDate ? splitKey(dateKey) : null,
      second: currentTemplate?.needsSecond ? splitKey(secondKey) : null,
      filterValue: currentTemplate?.needsFilterValue ? filterValue : null,
      periods: currentTemplate?.needsPeriods ? Number(periods) : null,
      previewOnly: true,
    })
    if (res.ok) {
      previewDax = res.value.expression
      error = null
    } else {
      previewDax = ''
      error = res.error
    }
  }

  async function submit() {
    const base = splitKey(baseKey)
    if (!base || !homeTable) {
      error = 'Select a home table and base field.'
      return
    }
    base.aggregation = baseAgg
    saving = true
    error = null
    try {
      const res = await ops.modelMeasureCreateQuick({
        docId,
        templateId,
        table: homeTable,
        name: measureName.trim() || 'Quick Measure',
        base,
        category: currentTemplate?.needsCategory ? splitKey(categoryKey) : null,
        date: currentTemplate?.needsDate ? splitKey(dateKey) : null,
        second: currentTemplate?.needsSecond ? splitKey(secondKey) : null,
        filterValue: currentTemplate?.needsFilterValue ? filterValue : null,
        periods: currentTemplate?.needsPeriods ? Number(periods) : null,
        previewOnly: false,
      })
      if (!res.ok) {
        error = res.error
        return
      }
      await oncreated()
      onclose()
    } finally {
      saving = false
    }
  }
</script>

<Dialog title="Quick measure" width={580} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}

    <FieldRow label="Calculation">
      <Select
        ariaLabel="Quick measure calculation"
        value={templateId}
        options={templates.map((t) => ({ value: t.id, label: `${t.category} — ${t.name}` }))}
        onchange={(v) => {
          templateId = v
          measureName = ''
        }}
      />
    </FieldRow>

    {#if currentTemplate}
      <Text role="label" shade="muted">{currentTemplate.description}</Text>
    {/if}

    <div class="qm-grid">
      <FieldRow label="Home table">
        <Select
          ariaLabel="Home table"
          value={homeTable}
          options={tables.map((t) => ({ value: t.name, label: t.name }))}
          onchange={(v) => (homeTable = v)}
        />
      </FieldRow>
      <FieldRow label="Measure name">
        <TextField bind:value={measureName} ariaLabel="Measure name" />
      </FieldRow>
    </div>

    <div class="qm-grid">
      <FieldRow label="Base value">
        <Select
          ariaLabel="Base value"
          value={baseKey}
          options={allFields.map((f) => ({ value: f.key, label: f.label }))}
          onchange={(v) => (baseKey = v)}
        />
      </FieldRow>
      <FieldRow label="Aggregation (if column)">
        <Select
          ariaLabel="Base aggregation"
          value={baseAgg}
          options={[
            { value: 'SUM', label: 'Sum' },
            { value: 'AVERAGE', label: 'Average' },
            { value: 'MIN', label: 'Minimum' },
            { value: 'MAX', label: 'Maximum' },
            { value: 'COUNT', label: 'Count' },
            { value: 'DISTINCTCOUNT', label: 'Count (Distinct)' },
          ]}
          onchange={(v) => (baseAgg = v)}
        />
      </FieldRow>
    </div>

    {#if currentTemplate?.needsCategory}
      <FieldRow label="Category">
        <Select
          ariaLabel="Category field"
          value={categoryKey}
          options={allFields.map((f) => ({ value: f.key, label: f.label }))}
          onchange={(v) => (categoryKey = v)}
        />
      </FieldRow>
    {/if}

    {#if currentTemplate?.needsDate}
      <FieldRow label="Date">
        <Select
          ariaLabel="Date field"
          value={dateKey}
          options={(dateFields.length > 0 ? dateFields : allFields).map((f) => ({ value: f.key, label: f.label }))}
          onchange={(v) => (dateKey = v)}
        />
      </FieldRow>
    {/if}

    {#if currentTemplate?.needsSecond}
      <FieldRow label="Second value / Weight">
        <Select
          ariaLabel="Second value"
          value={secondKey}
          options={allFields.map((f) => ({ value: f.key, label: f.label }))}
          onchange={(v) => (secondKey = v)}
        />
      </FieldRow>
    {/if}

    {#if currentTemplate?.needsFilterValue}
      <FieldRow label="Filter value">
        <TextField bind:value={filterValue} ariaLabel="Filter value" placeholder="e.g. West" />
      </FieldRow>
    {/if}

    {#if currentTemplate?.needsPeriods}
      <FieldRow label="Periods (months)">
        <NumberField bind:value={periods} ariaLabel="Periods" />
      </FieldRow>
    {/if}

    <div class="preview-row">
      <Button variant="secondary" size="sm" onclick={refreshPreview}>Preview DAX</Button>
    </div>

    {#if previewDax}
      <pre class="dax-preview">{previewDax}</pre>
    {/if}
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" disabled={saving} onclick={onclose}>Cancel</Button>
      <Button variant="primary" disabled={saving} onclick={submit}>{saving ? 'Adding…' : 'Add'}</Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .qm-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--dc-space-gap-stack);
  }
  .preview-row {
    display: flex;
    justify-content: flex-start;
  }
  .dax-preview {
    margin: 0;
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-label-size);
    white-space: pre-wrap;
    overflow-x: auto;
  }
</style>
