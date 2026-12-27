<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    IconButton,
    ListRow,
    Radio,
    RadioGroup,
    Select,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type { QueryEntryOut } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    queries,
    initialQuery,
    onappended,
  }: {
    open?: boolean
    docId: string
    queries: QueryEntryOut[]
    initialQuery: string | null
    onappended?: (queryName: string, mExpression: string) => void
  } = $props()

  let mode = $state<'two' | 'many'>('two')
  let firstQuery = $state('')
  let secondQuery = $state('')
  let selectedMany = $state<string[]>([])
  let availableToAdd = $state('')
  let asNew = $state(false)
  let asNewName = $state('Append1')
  let submitting = $state(false)
  let error = $state<string | null>(null)

  const tableQueries = $derived(queries.filter((q) => !q.isParameter))
  const queryOptions = $derived(tableQueries.map((q) => ({ value: q.name, label: q.name })))

  $effect(() => {
    if (open) {
      error = null
      mode = 'two'
      const first = initialQuery && tableQueries.some((q) => q.name === initialQuery)
        ? initialQuery
        : tableQueries[0]?.name ?? ''
      const second = tableQueries.find((q) => q.name !== first)?.name ?? first
      firstQuery = first
      secondQuery = second
      selectedMany = first ? (second && second !== first ? [first, second] : [first]) : []
      availableToAdd = tableQueries.find((q) => !selectedMany.includes(q.name))?.name ?? first
      asNew = false
      asNewName = `Append${tableQueries.length + 1}`
    }
  })

  function addTable() {
    if (!availableToAdd) return
    selectedMany = [...selectedMany, availableToAdd]
  }

  function removeAt(idx: number) {
    selectedMany = selectedMany.filter((_, i) => i !== idx)
  }

  function moveUp(idx: number) {
    if (idx <= 0) return
    const next = [...selectedMany]
    const item = next[idx]!
    next[idx] = next[idx - 1]!
    next[idx - 1] = item
    selectedMany = next
  }

  function moveDown(idx: number) {
    if (idx >= selectedMany.length - 1) return
    const next = [...selectedMany]
    const item = next[idx]!
    next[idx] = next[idx + 1]!
    next[idx + 1] = item
    selectedMany = next
  }

  const targetList = $derived(mode === 'two' ? [firstQuery, secondQuery].filter(Boolean) : selectedMany)
  const canSubmit = $derived(targetList.length >= 2 && !submitting)

  async function submit() {
    if (!canSubmit) return
    submitting = true
    error = null
    try {
      const res = await runOp('query.append', {
        docId,
        queries: targetList,
        asNewQuery: asNew ? (asNewName.trim() || 'Append1') : null,
      })
      open = false
      onappended?.(res.queryName, res.mExpression)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      submitting = false
    }
  }
</script>

{#if open}
<Dialog title="Append Queries" width={520} onclose={() => (open = false)}>
  <div class="append-dlg">
    <Text role="label" shade="muted">Concatenate rows from two or more tables into a single table.</Text>

    <RadioGroup name="append-mode" orientation="horizontal" bind:value={mode}>
      <Radio value="two" label="Two tables" />
      <Radio value="many" label="Three or more tables" />
    </RadioGroup>

    {#if mode === 'two'}
      <div class="two-grid">
        <label class="field-col">
          <Text role="label">First table</Text>
          <Select size="sm" ariaLabel="First table" options={queryOptions} bind:value={firstQuery} />
        </label>
        <label class="field-col">
          <Text role="label">Second table</Text>
          <Select size="sm" ariaLabel="Second table" options={queryOptions} bind:value={secondQuery} />
        </label>
      </div>
    {:else}
      <div class="many-wrap">
        <div class="add-row">
          <Select size="sm" ariaLabel="Table to append" options={queryOptions} bind:value={availableToAdd} />
          <Button size="sm" variant="secondary" icon="add" onclick={addTable} disabled={!availableToAdd}>Add</Button>
        </div>
        <div class="many-list">
          {#each selectedMany as qName, idx (`${qName}-${idx}`)}
            <div class="many-item">
              <ListRow icon="table">{qName}</ListRow>
              <div class="many-actions">
                <IconButton size="sm" icon="chevronUp" label="Move up" disabled={idx === 0} onclick={() => moveUp(idx)} />
                <IconButton size="sm" icon="chevronDown" label="Move down" disabled={idx === selectedMany.length - 1} onclick={() => moveDown(idx)} />
                <IconButton size="sm" icon="close" label="Remove" onclick={() => removeAt(idx)} />
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <div class="as-new-row">
      <Checkbox bind:checked={asNew} label="Append queries as new" />
      {#if asNew}
        <TextField size="sm" bind:value={asNewName} ariaLabel="New appended query name" placeholder="Append1" />
      {/if}
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)} disabled={submitting}>Cancel</Button>
      <Button variant="primary" onclick={() => void submit()} disabled={!canSubmit}>
        {submitting ? 'Appending…' : 'OK'}
      </Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .append-dlg {
    --dc-const-app-w: 480px; /* const: largura do diálogo de Append Queries */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-app-w), 90vw);
  }

  .two-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }

  .field-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .many-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .add-row {
    display: flex;
    gap: var(--dc-space-gap-inline);
  }

  .many-list {
    --dc-const-many-h: 180px; /* const: altura máxima da lista de tabelas no Append */
    max-height: var(--dc-const-many-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-gap-tight);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .many-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
  }

  .many-actions {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .as-new-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
</style>
