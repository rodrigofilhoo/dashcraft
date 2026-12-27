<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    IconButton,
    Select,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type { ConditionalClauseParam } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    queryName,
    columns,
    initialColumn = null,
    onapplied,
  }: {
    open?: boolean
    docId: string
    queryName: string
    columns: string[]
    initialColumn?: string | null
    onapplied?: (mExpression: string) => void
  } = $props()

  interface ClauseRow extends ConditionalClauseParam {
    id: number
  }

  let newColumnName = $state('Custom')
  let clauses = $state<ClauseRow[]>([])
  let elseValue = $state('')
  let elseIsColumn = $state(false)
  let nextId = 1
  let submitting = $state(false)
  let error = $state<string | null>(null)

  const colOptions = $derived(columns.map((c) => ({ value: c, label: c })))

  const OP_OPTIONS = [
    { value: 'equals', label: 'equals' },
    { value: 'notEquals', label: 'does not equal' },
    { value: 'greaterThan', label: 'is greater than' },
    { value: 'greaterThanOrEqual', label: 'is greater than or equal to' },
    { value: 'lessThan', label: 'is less than' },
    { value: 'lessThanOrEqual', label: 'is less than or equal to' },
    { value: 'beginsWith', label: 'begins with' },
    { value: 'endsWith', label: 'ends with' },
    { value: 'contains', label: 'contains' },
    { value: 'notContains', label: 'does not contain' },
    { value: 'isNull', label: 'is null' },
    { value: 'isNotNull', label: 'is not null' },
  ]

  function makeClause(): ClauseRow {
    const defaultCol = initialColumn && columns.includes(initialColumn) ? initialColumn : columns[0] ?? ''
    return {
      id: nextId++,
      column: defaultCol,
      operator: 'equals',
      value: '',
      valueIsColumn: false,
      output: '',
      outputIsColumn: false,
    }
  }

  $effect(() => {
    if (open) {
      error = null
      newColumnName = 'Custom'
      clauses = [makeClause()]
      elseValue = ''
      elseIsColumn = false
    }
  })

  function addClause() {
    clauses = [...clauses, makeClause()]
  }

  function removeClause(id: number) {
    if (clauses.length <= 1) return
    clauses = clauses.filter((c) => c.id !== id)
  }

  function needsValue(op: string): boolean {
    return op !== 'isNull' && op !== 'isNotNull'
  }

  const canSubmit = $derived(
    Boolean(newColumnName.trim()) &&
      clauses.length > 0 &&
      clauses.every((c) => Boolean(c.column)) &&
      !submitting,
  )

  async function submit() {
    if (!canSubmit) return
    submitting = true
    error = null
    try {
      const payloadClauses: ConditionalClauseParam[] = clauses.map((c) => ({
        column: c.column,
        operator: c.operator,
        value: needsValue(c.operator) ? c.value : '',
        valueIsColumn: Boolean(c.valueIsColumn),
        output: c.output,
        outputIsColumn: Boolean(c.outputIsColumn),
      }))
      const res = await runOp('query.addConditionalColumn', {
        docId,
        query: queryName,
        newColumnName: newColumnName.trim(),
        clauses: payloadClauses,
        elseValue,
        elseIsColumn,
      })
      open = false
      onapplied?.(res.mExpression)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      submitting = false
    }
  }
</script>

{#if open}
<Dialog title="Add Conditional Column" width={800} onclose={() => (open = false)}>
  <div class="cond-dlg">
    <label class="field-col">
      <Text role="label">New column name</Text>
      <TextField size="sm" bind:value={newColumnName} ariaLabel="New column name" />
    </label>

    <div class="clauses-list">
      {#each clauses as clause, idx (clause.id)}
        <div class="clause-card">
          <div class="clause-head">
            <Text role="body-strong">{idx === 0 ? 'If' : 'Else If'}</Text>
            {#if clauses.length > 1}
              <IconButton size="sm" icon="close" label="Remove clause" onclick={() => removeClause(clause.id)} />
            {/if}
          </div>
          <div class="clause-grid">
            <label class="field-col">
              <Text role="label">Column Name</Text>
              <Select size="sm" ariaLabel="Column Name" options={colOptions} bind:value={clause.column} />
            </label>
            <label class="field-col">
              <Text role="label">Operator</Text>
              <Select size="sm" ariaLabel="Operator" options={OP_OPTIONS} bind:value={clause.operator} />
            </label>
            {#if needsValue(clause.operator)}
              <div class="field-col">
                <Text role="label">Value</Text>
                {#if clause.valueIsColumn}
                  <Select size="sm" ariaLabel="Value column" options={colOptions} bind:value={clause.value} />
                {:else}
                  <TextField size="sm" bind:value={clause.value} ariaLabel="Value" placeholder="Enter a value" />
                {/if}
                <Checkbox bind:checked={clause.valueIsColumn} label="Select a column" />
              </div>
            {/if}
            <div class="field-col">
              <Text role="label">Output</Text>
              {#if clause.outputIsColumn}
                <Select size="sm" ariaLabel="Output column" options={colOptions} bind:value={clause.output} />
              {:else}
                <TextField size="sm" bind:value={clause.output} ariaLabel="Output" placeholder="Enter output" />
              {/if}
              <Checkbox bind:checked={clause.outputIsColumn} label="Select a column" />
            </div>
          </div>
        </div>
      {/each}
    </div>

    <div>
      <Button size="sm" variant="secondary" icon="add" onclick={addClause}>Add Clause</Button>
    </div>

    <div class="else-row">
      <Text role="body-strong">Else</Text>
      <div class="else-input">
        {#if elseIsColumn}
          <Select size="sm" ariaLabel="Else column" options={colOptions} bind:value={elseValue} />
        {:else}
          <TextField size="sm" bind:value={elseValue} ariaLabel="Else value" placeholder="Leave blank for null" />
        {/if}
      </div>
      <Checkbox bind:checked={elseIsColumn} label="Select a column" />
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)} disabled={submitting}>Cancel</Button>
      <Button variant="primary" onclick={() => void submit()} disabled={!canSubmit}>
        {submitting ? 'Applying…' : 'OK'}
      </Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .cond-dlg {
    --dc-const-cond-w: 760px; /* const: largura do diálogo de Conditional Column */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-cond-w), 92vw);
    max-height: 82vh;
  }

  .field-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .clauses-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    overflow: auto;
    min-height: 0;
  }

  .clause-card {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }

  .clause-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .clause-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--dc-space-gap-inline);
    align-items: start;
  }

  .else-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .else-input {
    flex: 1;
  }
</style>
