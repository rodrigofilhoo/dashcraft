<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    FieldRow,
    IconButton,
    ListRow,
    Notice,
    Select,
    Stack,
    Text,
  } from '../../lib/craft'
  import type { ModelTreeDto, RelationshipDto } from '../../lib/bindings'
  import { ops } from '../../lib/ops'
  import { CARDINALITY, CROSS_FILTER } from '../../lib/model'

  export interface RelationshipDraft {
    fromTable: string
    fromColumn: string
    toTable: string
    toColumn: string
  }

  let {
    docId,
    tree,
    initialDraft = null,
    onclose,
    onchanged,
  }: {
    docId: string
    tree: ModelTreeDto
    initialDraft?: RelationshipDraft | null
    onclose: () => void
    onchanged: () => Promise<void>
  } = $props()

  const tables = $derived(tree.tables.filter((t) => t.kind !== 'calculationGroup'))
  const relationships = $derived(tree.relationships)

  let editing = $state<'new' | RelationshipDto | null>(null)
  let fromTable = $state('')
  let fromColumn = $state('')
  let toTable = $state('')
  let toColumn = $state('')
  let fromCard = $state<'many' | 'one'>('many')
  let toCard = $state<'many' | 'one'>('one')
  let crossFilter = $state<'oneDirection' | 'bothDirections'>('oneDirection')
  let isActive = $state(true)

  let busy = $state(false)
  let error = $state<string | null>(null)
  let info = $state<string | null>(null)

  const fromCols = $derived(tables.find((t) => t.name === fromTable)?.columns.filter((c) => c.kind !== 'rowNumber') ?? [])
  const toCols = $derived(tables.find((t) => t.name === toTable)?.columns.filter((c) => c.kind !== 'rowNumber') ?? [])

  $effect(() => {
    if (initialDraft) {
      editing = 'new'
      fromTable = initialDraft.fromTable
      fromColumn = initialDraft.fromColumn
      toTable = initialDraft.toTable
      toColumn = initialDraft.toColumn
      fromCard = 'many'
      toCard = 'one'
      crossFilter = 'oneDirection'
      isActive = true
    }
  })

  function startNew() {
    error = null
    info = null
    editing = 'new'
    fromTable = tables[0]?.name ?? ''
    fromColumn = tables[0]?.columns.find((c) => c.kind !== 'rowNumber')?.name ?? ''
    toTable = tables[1]?.name ?? tables[0]?.name ?? ''
    toColumn = tables.find((t) => t.name === toTable)?.columns.find((c) => c.kind !== 'rowNumber')?.name ?? ''
    fromCard = 'many'
    toCard = 'one'
    crossFilter = 'oneDirection'
    isActive = true
  }

  function startEdit(r: RelationshipDto) {
    error = null
    info = null
    editing = r
    fromTable = r.fromTable
    fromColumn = r.fromColumn
    toTable = r.toTable
    toColumn = r.toColumn
    fromCard = r.cardinality === 'oneToOne' || r.cardinality === 'oneToMany' ? 'one' : 'many'
    toCard = r.cardinality === 'oneToMany' || r.cardinality === 'manyToMany' ? 'many' : 'one'
    crossFilter = r.crossFilter === 'both' ? 'bothDirections' : 'oneDirection'
    isActive = r.active
  }

  async function saveRelationship() {
    if (!fromTable || !fromColumn || !toTable || !toColumn) {
      error = 'Select both From and To columns.'
      return
    }
    busy = true
    error = null
    info = null
    try {
      if (editing === 'new') {
        const res = await ops.modelRelationshipCreate({
          docId,
          from: { table: fromTable, column: fromColumn },
          to: { table: toTable, column: toColumn },
          fromCardinality: fromCard,
          toCardinality: toCard,
          crossFilteringBehavior: crossFilter,
          isActive,
        })
        if (!res.ok) {
          error = res.error
          return
        }
      } else if (editing) {
        const res = await ops.modelRelationshipUpdate({
          docId,
          relationshipId: editing.id,
          fromCardinality: fromCard,
          toCardinality: toCard,
          crossFilteringBehavior: crossFilter,
          isActive,
        })
        if (!res.ok) {
          error = res.error
          return
        }
      }
      editing = null
      await onchanged()
    } finally {
      busy = false
    }
  }

  async function removeRelationship(r: RelationshipDto) {
    busy = true
    error = null
    info = null
    try {
      const res = await ops.modelRelationshipDelete({ docId, relationshipId: r.id })
      if (!res.ok) error = res.error
      else await onchanged()
    } finally {
      busy = false
    }
  }

  async function autodetect() {
    busy = true
    error = null
    info = null
    try {
      const res = await ops.modelRelationshipAutodetect({ docId, apply: true })
      if (!res.ok) {
        error = res.error
        return
      }
      const n = res.value.createdCount
      info = n > 0 ? `Created ${n} detected relationship${n === 1 ? '' : 's'}.` : 'No new non-conflicting relationships detected.'
      if (n > 0) await onchanged()
    } finally {
      busy = false
    }
  }
</script>

<Dialog title={editing ? (editing === 'new' ? 'Create relationship' : 'Edit relationship') : 'Manage relationships'} width={620} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
    {#if info}
      <Notice tone="good">{info}</Notice>
    {/if}

    {#if editing}
      <FieldRow label="From table (Many)">
        <Select
          ariaLabel="From table"
          value={fromTable}
          disabled={editing !== 'new'}
          options={tables.map((t) => ({ value: t.name, label: t.name }))}
          onchange={(v) => {
            fromTable = v
            fromColumn = tables.find((t) => t.name === v)?.columns.find((c) => c.kind !== 'rowNumber')?.name ?? ''
          }}
        />
      </FieldRow>
      <FieldRow label="From column">
        <Select
          ariaLabel="From column"
          value={fromColumn}
          disabled={editing !== 'new'}
          options={fromCols.map((c) => ({ value: c.name, label: c.name }))}
          onchange={(v) => (fromColumn = v)}
        />
      </FieldRow>
      <FieldRow label="To table (One)">
        <Select
          ariaLabel="To table"
          value={toTable}
          disabled={editing !== 'new'}
          options={tables.map((t) => ({ value: t.name, label: t.name }))}
          onchange={(v) => {
            toTable = v
            toColumn = tables.find((t) => t.name === v)?.columns.find((c) => c.kind !== 'rowNumber')?.name ?? ''
          }}
        />
      </FieldRow>
      <FieldRow label="To column">
        <Select
          ariaLabel="To column"
          value={toColumn}
          disabled={editing !== 'new'}
          options={toCols.map((c) => ({ value: c.name, label: c.name }))}
          onchange={(v) => (toColumn = v)}
        />
      </FieldRow>
      <FieldRow label="Cardinality">
        <Select
          ariaLabel="Cardinality"
          value={`${fromCard}:${toCard}`}
          options={[
            { value: 'many:one', label: 'Many to one (*:1)' },
            { value: 'one:one', label: 'One to one (1:1)' },
            { value: 'one:many', label: 'One to many (1:*)' },
            { value: 'many:many', label: 'Many to many (*:*)' },
          ]}
          onchange={(v) => {
            const [f, t] = v.split(':')
            fromCard = f === 'one' ? 'one' : 'many'
            toCard = t === 'many' ? 'many' : 'one'
          }}
        />
      </FieldRow>
      <FieldRow label="Cross-filter">
        <Select
          ariaLabel="Cross-filter direction"
          value={crossFilter}
          options={[
            { value: 'oneDirection', label: 'Single' },
            { value: 'bothDirections', label: 'Both' },
          ]}
          onchange={(v) => (crossFilter = v === 'bothDirections' ? 'bothDirections' : 'oneDirection')}
        />
      </FieldRow>
      <FieldRow label="Active">
        <Checkbox bind:checked={isActive} label="Make this relationship active" />
      </FieldRow>
    {:else}
      <div class="toolbar">
        <Button variant="secondary" size="sm" icon="add" disabled={busy || tables.length < 2} onclick={startNew}>New…</Button>
        <Button variant="secondary" size="sm" icon="search" disabled={busy || tables.length < 2} onclick={autodetect}>Autodetect…</Button>
      </div>
      <div class="rel-list" role="list" aria-label="Model relationships">
        {#each relationships as r (r.id)}
          <ListRow>
            <div class="rel-row">
              <div class="rel-main">
                <Text role="body">{r.fromTable}[{r.fromColumn}] → {r.toTable}[{r.toColumn}]</Text>
                <Text role="label" shade="muted">
                  {CARDINALITY[r.cardinality].short} · {CROSS_FILTER[r.crossFilter]} · {r.active ? 'Active' : 'Inactive'}
                </Text>
              </div>
              <div class="rel-actions">
                <IconButton icon="settings" label="Edit relationship" size="sm" disabled={busy} onclick={() => startEdit(r)} />
                <IconButton icon="close" label="Delete relationship" size="sm" disabled={busy} onclick={() => removeRelationship(r)} />
              </div>
            </div>
          </ListRow>
        {:else}
          <Text role="body" shade="muted">No relationships in this model. Click New… or Autodetect… to create one.</Text>
        {/each}
      </div>
    {/if}
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      {#if editing}
        <Button variant="secondary" disabled={busy} onclick={() => (editing = null)}>Back</Button>
        <Button variant="primary" disabled={busy} onclick={saveRelationship}>{busy ? 'Saving…' : 'Save'}</Button>
      {:else}
        <Button variant="primary" onclick={onclose}>Close</Button>
      {/if}
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .toolbar {
    display: flex;
    gap: var(--dc-space-gap-stack);
  }
  .rel-list {
    --dc-const-rel-list-h: 280px; /* const: altura máxima da lista de relacionamentos */
    max-height: var(--dc-const-rel-list-h);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .rel-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-stack);
    width: 100%;
  }
  .rel-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .rel-actions {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }
</style>
