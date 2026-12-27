<script lang="ts">
  import {
    Badge,
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type { JsonValue, QueryPreviewOut } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    queryName,
    mExpression,
    preview,
    onapplied,
  }: {
    open?: boolean
    docId: string
    queryName: string
    mExpression: string
    preview: QueryPreviewOut | null
    onapplied?: (nextMExpression: string) => void
  } = $props()

  let newColumnName = $state('Column')
  let sourceColumns = $state<string[]>([])
  let examples = $state<Record<number, string>>({})
  let inferredFormula = $state<string | null>(null)
  let previewValues = $state<Array<string | null>>([])
  let confidence = $state<number>(0)
  let inferring = $state(false)
  let submitting = $state(false)
  let error = $state<string | null>(null)
  let debounceTimer: ReturnType<typeof setTimeout> | null = null

  const visibleRows = $derived((preview?.rows ?? []).slice(0, 20))
  const columns = $derived(preview?.columns ?? [])

  $effect(() => {
    if (open && preview) {
      newColumnName = 'Column'
      sourceColumns = preview.columns.map((c) => c.name)
      examples = {}
      inferredFormula = null
      previewValues = []
      confidence = 0
      error = null
    }
  })

  function toggleSourceCol(col: string, checked: boolean) {
    if (checked) {
      if (!sourceColumns.includes(col)) sourceColumns = [...sourceColumns, col]
    } else {
      sourceColumns = sourceColumns.filter((c) => c !== col)
    }
    scheduleInfer()
  }

  function setExample(rowIndex: number, val: string) {
    const next = { ...examples }
    if (val === '') {
      delete next[rowIndex]
    } else {
      next[rowIndex] = val
    }
    examples = next
    scheduleInfer()
  }

  function scheduleInfer() {
    if (debounceTimer) clearTimeout(debounceTimer)
    const entries = Object.entries(examples)
      .map(([k, v]) => ({ rowIndex: Number(k), expected: v }))
      .filter((e) => e.expected.length > 0)
    if (entries.length === 0) {
      inferredFormula = null
      previewValues = []
      confidence = 0
      return
    }
    debounceTimer = setTimeout(() => {
      void runInfer(entries)
    }, 220)
  }

  async function runInfer(entries: { rowIndex: number; expected: string }[]) {
    inferring = true
    error = null
    try {
      const res = await runOp('query.columnFromExamples.infer', {
        docId,
        query: queryName,
        sourceColumns: sourceColumns.length > 0 ? sourceColumns : null,
        examples: entries,
      })
      inferredFormula = res.inferredMExpression
      previewValues = res.previewValues
      confidence = res.confidence
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      inferring = false
    }
  }

  async function submit() {
    if (!inferredFormula || submitting) return
    submitting = true
    error = null
    try {
      const res = await runOp('query.applyTransform', {
        mExpression,
        transform: {
          kind: 'addCustomColumn',
          name: newColumnName.trim() || 'Column',
          formula: inferredFormula,
        } as JsonValue,
      })
      await runOp('query.update', {
        docId,
        name: queryName,
        mExpression: res.mExpression,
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
<Dialog title="Add Column From Examples" width={920} onclose={() => (open = false)}>
  <div class="cfe-dlg">
    <div class="cfe-top">
      <label class="field-col">
        <Text role="label">New column name</Text>
        <TextField size="sm" bind:value={newColumnName} ariaLabel="New column name" />
      </label>
      <div class="cfe-formula">
        <div class="formula-head">
          <Text role="label" shade="muted">Inferred M formula</Text>
          {#if inferredFormula}
            <Badge tone={confidence >= 0.8 ? 'good' : 'warn'} size="sm">
              {Math.round(confidence * 100)}% confidence
            </Badge>
          {/if}
        </div>
        <TextField
          size="sm"
          readonly
          value={inferring ? 'Synthesizing formula…' : (inferredFormula ?? 'Type an example in the right-most column below…')}
          ariaLabel="Inferred M formula"
        />
      </div>
    </div>

    <div class="source-cols">
      <Text role="label" shade="muted">Source columns:</Text>
      {#each columns as col (col.name)}
        <Checkbox
          checked={sourceColumns.includes(col.name)}
          label={col.name}
          onchange={(c) => toggleSourceCol(col.name, c)}
        />
      {/each}
    </div>

    <div class="cfe-grid-wrap">
      <table class="cfe-table">
        <thead>
          <tr>
            {#each columns.slice(0, 6) as col (col.name)}
              <th>{col.name}</th>
            {/each}
            <th class="example-col">{newColumnName || 'Column'} (Example)</th>
          </tr>
        </thead>
        <tbody>
          {#each visibleRows as row, rIdx (rIdx)}
            <tr>
              {#each row.slice(0, 6) as cell, cIdx (cIdx)}
                <td>{cell === null ? '' : String(cell)}</td>
              {/each}
              <td class="example-col">
                <TextField
                  size="sm"
                  value={examples[rIdx] ?? ''}
                  placeholder={previewValues[rIdx] ?? 'Enter sample value…'}
                  ariaLabel={`Example for row ${rIdx + 1}`}
                  oninput={(e) => setExample(rIdx, e.currentTarget.value)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)} disabled={submitting}>Cancel</Button>
      <Button variant="primary" onclick={() => void submit()} disabled={!inferredFormula || submitting}>
        {submitting ? 'Applying…' : 'OK'}
      </Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .cfe-dlg {
    --dc-const-cfe-w: 880px; /* const: largura do diálogo Column From Examples */
    --dc-const-cfe-h: 560px; /* const: altura do diálogo Column From Examples */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-cfe-w), 94vw);
    height: min(var(--dc-const-cfe-h), 84vh);
  }

  .cfe-top {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: var(--dc-space-gap-inline);
    align-items: end;
  }

  .field-col,
  .cfe-formula {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .formula-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .source-cols {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }

  .cfe-grid-wrap {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .cfe-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-type-label-size);
  }

  .cfe-table th,
  .cfe-table td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    text-align: left;
    white-space: nowrap;
  }

  .cfe-table th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
    z-index: var(--dc-layer-sticky);
  }

  .cfe-table th.example-col,
  .cfe-table td.example-col {
    --dc-const-ex-col-w: 220px; /* const: largura mínima da coluna de exemplos */
    min-width: var(--dc-const-ex-col-w);
    background: var(--dc-state-selected);
  }
</style>
