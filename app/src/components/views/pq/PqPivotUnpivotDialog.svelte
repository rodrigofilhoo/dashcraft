<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    Radio,
    RadioGroup,
    Select,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type { QueryPivotAggregationParam, QueryUnpivotModeParam } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    mode = 'pivot',
    docId,
    queryName,
    columns,
    initialColumn = null,
    onapplied,
  }: {
    open?: boolean
    mode?: 'pivot' | 'unpivot'
    docId: string
    queryName: string
    columns: string[]
    initialColumn?: string | null
    onapplied?: (mExpression: string) => void
  } = $props()

  // Pivot state
  let namesColumn = $state('')
  let valuesColumn = $state('')
  let aggregation = $state<QueryPivotAggregationParam>('sum')

  // Unpivot state
  let unpivotMode = $state<QueryUnpivotModeParam>('selected')
  let selectedCols = $state<string[]>([])
  let attributeName = $state('Attribute')
  let valueName = $state('Value')

  let submitting = $state(false)
  let error = $state<string | null>(null)

  const colOptions = $derived(columns.map((c) => ({ value: c, label: c })))

  const AGG_OPTIONS: { value: QueryPivotAggregationParam; label: string }[] = [
    { value: 'sum', label: 'Sum' },
    { value: 'count', label: 'Count (all)' },
    { value: 'min', label: 'Minimum' },
    { value: 'max', label: 'Maximum' },
    { value: 'avg', label: 'Average' },
    { value: 'median', label: 'Median' },
    { value: 'dontAggregate', label: "Don't Aggregate" },
  ]

  $effect(() => {
    if (open) {
      error = null
      namesColumn = initialColumn && columns.includes(initialColumn) ? initialColumn : columns[0] ?? ''
      valuesColumn = columns.find((c) => c !== namesColumn) ?? columns[0] ?? ''
      aggregation = 'sum'
      unpivotMode = 'selected'
      selectedCols = initialColumn && columns.includes(initialColumn) ? [initialColumn] : columns.slice(0, 1)
      attributeName = 'Attribute'
      valueName = 'Value'
    }
  })

  function toggleCol(col: string, checked: boolean) {
    if (checked) {
      if (!selectedCols.includes(col)) selectedCols = [...selectedCols, col]
    } else {
      selectedCols = selectedCols.filter((c) => c !== col)
    }
  }

  const canSubmit = $derived(
    !submitting &&
      (mode === 'pivot'
        ? Boolean(namesColumn && valuesColumn)
        : selectedCols.length > 0),
  )

  async function submit() {
    if (!canSubmit) return
    submitting = true
    error = null
    try {
      if (mode === 'pivot') {
        const res = await runOp('query.pivot', {
          docId,
          query: queryName,
          namesColumn,
          valuesColumn,
          aggregation,
        })
        open = false
        onapplied?.(res.mExpression)
      } else {
        const res = await runOp('query.unpivot', {
          docId,
          query: queryName,
          mode: unpivotMode,
          columns: selectedCols,
          attributeName: attributeName.trim() || 'Attribute',
          valueName: valueName.trim() || 'Value',
        })
        open = false
        onapplied?.(res.mExpression)
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      submitting = false
    }
  }
</script>

{#if open}
<Dialog title={mode === 'pivot' ? 'Pivot Column' : 'Unpivot Columns'} width={480} onclose={() => (open = false)}>
  <div class="pv-dlg">
    {#if mode === 'pivot'}
      <Text role="label" shade="muted">
        Use the names in a column to create new columns, aggregating the values column.
      </Text>
      <label class="field-col">
        <Text role="label">Names column</Text>
        <Select size="sm" ariaLabel="Names column" options={colOptions} bind:value={namesColumn} />
      </label>
      <label class="field-col">
        <Text role="label">Values column</Text>
        <Select size="sm" ariaLabel="Values column" options={colOptions} bind:value={valuesColumn} />
      </label>
      <label class="field-col">
        <Text role="label">Aggregate Value Function</Text>
        <Select
          size="sm"
          ariaLabel="Aggregate Value Function"
          options={AGG_OPTIONS}
          value={aggregation}
          onchange={(v) => (aggregation = v as QueryPivotAggregationParam)}
        />
      </label>
    {:else}
      <Text role="label" shade="muted">
        Translate columns into attribute-value pairs.
      </Text>
      <RadioGroup name="unpivot-mode" bind:value={unpivotMode}>
        <Radio value="selected" label="Unpivot selected columns" />
        <Radio value="other" label="Unpivot other columns (keep selected)" />
        <Radio value="onlySelected" label="Unpivot only selected columns" />
      </RadioGroup>
      <div class="col-checks">
        {#each columns as col (col)}
          <Checkbox
            checked={selectedCols.includes(col)}
            label={col}
            onchange={(checked) => toggleCol(col, checked)}
          />
        {/each}
      </div>
      <div class="two-grid">
        <label class="field-col">
          <Text role="label">Attribute column name</Text>
          <TextField size="sm" bind:value={attributeName} ariaLabel="Attribute column name" />
        </label>
        <label class="field-col">
          <Text role="label">Value column name</Text>
          <TextField size="sm" bind:value={valueName} ariaLabel="Value column name" />
        </label>
      </div>
    {/if}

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
  .pv-dlg {
    --dc-const-pv-w: 440px; /* const: largura do diálogo de Pivot/Unpivot */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-pv-w), 90vw);
  }

  .field-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .col-checks {
    --dc-const-checks-h: 160px; /* const: altura máxima da lista de colunas */
    max-height: var(--dc-const-checks-h);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .two-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }
</style>
