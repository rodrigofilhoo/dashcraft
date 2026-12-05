<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    FieldRow,
    IconButton,
    Notice,
    NumberField,
    Select,
    Stack,
    Text,
    TextField,
  } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { ops } from '../../lib/ops'

  let {
    docId,
    tree,
    onclose,
    onchanged,
  }: {
    docId: string
    tree: ModelTreeDto
    onclose: () => void
    onchanged: () => Promise<void>
  } = $props()

  const existingGroups = $derived(tree.tables.filter((t) => t.kind === 'calculationGroup'))

  let mode = $state<'create' | 'edit'>('create')
  let selectedGroupTable = $state('')
  let name = $state('Calculation group')
  let columnName = $state('Calculation item')
  let precedence = $state(0)
  let items = $state<Array<{ name: string; expression: string }>>([
    { name: 'Current', expression: 'SELECTEDMEASURE()' },
    { name: 'YTD', expression: "TOTALYTD(SELECTEDMEASURE(), 'Date'[Date])" },
  ])

  let saving = $state(false)
  let error = $state<string | null>(null)

  $effect(() => {
    if (existingGroups.length > 0 && !selectedGroupTable) {
      selectedGroupTable = existingGroups[0].name
    }
  })

  function addItem() {
    items = [...items, { name: `Item ${items.length + 1}`, expression: 'SELECTEDMEASURE()' }]
  }

  function removeItem(idx: number) {
    items = items.filter((_, i) => i !== idx)
  }

  async function submit() {
    if (items.length === 0) {
      error = 'Add at least one calculation item.'
      return
    }
    saving = true
    error = null
    try {
      if (mode === 'create') {
        const res = await ops.modelCalcGroupCreate({
          docId,
          name: name.trim(),
          columnName: columnName.trim() || 'Calculation item',
          precedence: Number(precedence) || 0,
          items: items.map((it, idx) => ({
            name: it.name.trim() || `Item ${idx + 1}`,
            expression: it.expression,
            ordinal: idx,
          })),
        })
        if (!res.ok) {
          error = res.error
          return
        }
      } else {
        const res = await ops.modelCalcGroupUpdate({
          docId,
          table: selectedGroupTable,
          precedence: Number(precedence) || 0,
          items: items.map((it, idx) => ({
            name: it.name.trim() || `Item ${idx + 1}`,
            expression: it.expression,
            ordinal: idx,
          })),
        })
        if (!res.ok) {
          error = res.error
          return
        }
      }
      await onchanged()
      onclose()
    } finally {
      saving = false
    }
  }
</script>

<Dialog title="Calculation group" width={580} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}

    {#if existingGroups.length > 0}
      <div class="mode-row">
        <Button variant={mode === 'create' ? 'primary' : 'secondary'} size="sm" onclick={() => (mode = 'create')}>Create new</Button>
        <Button variant={mode === 'edit' ? 'primary' : 'secondary'} size="sm" onclick={() => (mode = 'edit')}>Update existing ({existingGroups.length})</Button>
      </div>
    {/if}

    {#if mode === 'create'}
      <div class="cg-grid">
        <FieldRow label="Calculation group name">
          <TextField bind:value={name} ariaLabel="Calculation group name" />
        </FieldRow>
        <FieldRow label="Column name">
          <TextField bind:value={columnName} ariaLabel="Calculation group column name" />
        </FieldRow>
      </div>
    {:else}
      <FieldRow label="Existing calculation group">
        <Select
          ariaLabel="Calculation group table"
          value={selectedGroupTable}
          options={existingGroups.map((g) => ({ value: g.name, label: g.name }))}
          onchange={(v) => (selectedGroupTable = v)}
        />
      </FieldRow>
    {/if}

    <FieldRow label="Precedence">
      <NumberField bind:value={precedence} ariaLabel="Precedence" />
    </FieldRow>

    <div class="items-header">
      <Text role="body-strong">Calculation items</Text>
      <Button variant="secondary" size="sm" icon="add" onclick={addItem}>Add item</Button>
    </div>

    <div class="items-list">
      {#each items as item, idx (idx)}
        <div class="item-row">
          <TextField bind:value={item.name} ariaLabel={`Item ${idx + 1} name`} placeholder="Item name" />
          <TextField bind:value={item.expression} ariaLabel={`Item ${idx + 1} DAX`} placeholder="SELECTEDMEASURE()" />
          <IconButton icon="close" label="Remove item" size="sm" onclick={() => removeItem(idx)} />
        </div>
      {/each}
    </div>
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" disabled={saving} onclick={onclose}>Cancel</Button>
      <Button variant="primary" disabled={saving} onclick={submit}>{saving ? 'Saving…' : mode === 'create' ? 'Create' : 'Save'}</Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .mode-row,
  .items-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-stack);
  }
  .cg-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--dc-space-gap-stack);
  }
  .items-list {
    --dc-const-cg-items-h: 220px; /* const: altura máxima da lista de itens */
    max-height: var(--dc-const-cg-items-h);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }
  .item-row {
    --dc-const-cg-name-w: 160px; /* const: largura da coluna nome do item */
    display: grid;
    grid-template-columns: var(--dc-const-cg-name-w) minmax(0, 1fr) auto;
    gap: var(--dc-space-gap-stack);
    align-items: center;
  }
</style>
