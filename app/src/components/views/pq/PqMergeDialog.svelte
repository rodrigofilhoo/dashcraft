<script lang="ts">
  import {
    Badge,
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    Disclosure,
    NumberField,
    Select,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type {
    QueryEntryOut,
    QueryFuzzyMergeParam,
    QueryMergeJoinKindParam,
    QueryPreviewOut,
  } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    queries,
    initialLeftQuery,
    onmerged,
  }: {
    open?: boolean
    docId: string
    queries: QueryEntryOut[]
    initialLeftQuery: string | null
    onmerged?: (queryName: string, mExpression: string) => void
  } = $props()

  let leftQuery = $state('')
  let rightQuery = $state('')
  let leftKeys = $state<string[]>([])
  let rightKeys = $state<string[]>([])
  let joinKind = $state<QueryMergeJoinKindParam>('leftOuter')
  let newColumnName = $state('')
  let asNew = $state(false)
  let asNewName = $state('Merge1')

  // Fuzzy options
  let useFuzzy = $state(false)
  let threshold = $state('0.8')
  let ignoreCase = $state(true)
  let ignoreSpace = $state(true)
  let numberOfMatches = $state('')
  let similarityColumnName = $state('')
  let transformationTable = $state('')

  let leftPreview = $state<QueryPreviewOut | null>(null)
  let rightPreview = $state<QueryPreviewOut | null>(null)
  let loadingPreviews = $state(false)
  let submitting = $state(false)
  let error = $state<string | null>(null)

  const tableQueries = $derived(queries.filter((q) => !q.isParameter))
  const queryOptions = $derived(tableQueries.map((q) => ({ value: q.name, label: q.name })))

  const JOIN_OPTIONS: { value: QueryMergeJoinKindParam; label: string }[] = [
    { value: 'leftOuter', label: 'Left Outer (all from first, matching from second)' },
    { value: 'rightOuter', label: 'Right Outer (all from second, matching from first)' },
    { value: 'fullOuter', label: 'Full Outer (all rows from both)' },
    { value: 'inner', label: 'Inner (only matching rows)' },
    { value: 'leftAnti', label: 'Left Anti (rows only in first)' },
    { value: 'rightAnti', label: 'Right Anti (rows only in second)' },
  ]

  $effect(() => {
    if (open) {
      error = null
      leftQuery = initialLeftQuery && tableQueries.some((q) => q.name === initialLeftQuery)
        ? initialLeftQuery
        : tableQueries[0]?.name ?? ''
      rightQuery = tableQueries.find((q) => q.name !== leftQuery)?.name ?? leftQuery
      leftKeys = []
      rightKeys = []
      joinKind = 'leftOuter'
      newColumnName = rightQuery || 'Merged'
      asNew = false
      asNewName = `Merge${tableQueries.length + 1}`
      useFuzzy = false
      threshold = '0.8'
      ignoreCase = true
      ignoreSpace = true
      numberOfMatches = ''
      similarityColumnName = ''
      transformationTable = ''
    }
  })

  $effect(() => {
    if (!open || !docId) return
    const lq = tableQueries.find((q) => q.name === leftQuery)
    const rq = tableQueries.find((q) => q.name === rightQuery)
    void loadSidePreviews(lq?.mExpression ?? null, rq?.mExpression ?? null)
  })

  async function loadSidePreviews(leftM: string | null, rightM: string | null) {
    loadingPreviews = true
    try {
      const [lp, rp] = await Promise.all([
        leftM ? runOp('query.preview', { docId, mExpression: leftM, maxRows: 25, includeProfiles: false }) : null,
        rightM ? runOp('query.preview', { docId, mExpression: rightM, maxRows: 25, includeProfiles: false }) : null,
      ])
      leftPreview = lp
      rightPreview = rp
    } catch {
      // Preview errors are surfaced if user tries to submit
    } finally {
      loadingPreviews = false
    }
  }

  function toggleLeftKey(col: string) {
    const idx = leftKeys.indexOf(col)
    if (idx >= 0) {
      leftKeys = leftKeys.filter((_, i) => i !== idx)
      if (rightKeys.length > idx) {
        rightKeys = rightKeys.filter((_, i) => i !== idx)
      }
    } else {
      leftKeys = [...leftKeys, col]
    }
  }

  function toggleRightKey(col: string) {
    const idx = rightKeys.indexOf(col)
    if (idx >= 0) {
      rightKeys = rightKeys.filter((_, i) => i !== idx)
    } else {
      rightKeys = [...rightKeys, col]
    }
  }

  const estimatedMatches = $derived.by(() => {
    if (!leftPreview || !rightPreview || leftKeys.length === 0 || leftKeys.length !== rightKeys.length) {
      return null
    }
    const lIndices = leftKeys.map((k) => leftPreview!.columns.findIndex((c) => c.name === k))
    const rIndices = rightKeys.map((k) => rightPreview!.columns.findIndex((c) => c.name === k))
    if (lIndices.some((i) => i < 0) || rIndices.some((i) => i < 0)) return null
    const rightSet = new Set(
      rightPreview.rows.map((r) => rIndices.map((i) => String(r[i] ?? '')).join('\u0000')),
    )
    let count = 0
    for (const row of leftPreview.rows) {
      const key = lIndices.map((i) => String(row[i] ?? '')).join('\u0000')
      if (rightSet.has(key)) count += 1
    }
    return { matched: count, sampleTotal: leftPreview.rows.length }
  })

  const canSubmit = $derived(
    Boolean(leftQuery && rightQuery && leftKeys.length > 0 && leftKeys.length === rightKeys.length && !submitting),
  )

  async function submit() {
    if (!canSubmit) return
    submitting = true
    error = null
    try {
      let fuzzy: QueryFuzzyMergeParam | null = null
      if (useFuzzy) {
        const parsedThresh = Number.parseFloat(threshold)
        const parsedMax = Number.parseInt(numberOfMatches, 10)
        fuzzy = {
          threshold: Number.isFinite(parsedThresh) ? Math.min(1, Math.max(0, parsedThresh)) : 0.8,
          ignoreCase,
          ignoreSpace,
          numberOfMatches: Number.isFinite(parsedMax) && parsedMax > 0 ? parsedMax : null,
          similarityColumnName: similarityColumnName.trim() || null,
          transformationTable: transformationTable.trim() || null,
        }
      }
      const res = await runOp('query.merge', {
        docId,
        leftQuery,
        rightQuery,
        leftKeys,
        rightKeys,
        joinKind,
        newColumnName: newColumnName.trim() || null,
        fuzzy,
        asNewQuery: asNew ? (asNewName.trim() || 'Merge1') : null,
      })
      open = false
      onmerged?.(res.queryName, res.mExpression)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      submitting = false
    }
  }
</script>

{#if open}
<Dialog title="Merge Queries" width={820} onclose={() => (open = false)}>
  <div class="merge-dlg">
    <div class="side-block">
      <div class="side-head">
        <Text role="body-strong">Left table</Text>
        <Select
          size="sm"
          ariaLabel="Left query"
          options={queryOptions}
          value={leftQuery}
          onchange={(v) => {
            leftQuery = v
            leftKeys = []
          }}
        />
      </div>
      <div class="preview-box">
        {#if loadingPreviews && !leftPreview}
          <div class="msg-pad"><Text role="label" shade="muted">Loading preview…</Text></div>
        {:else if leftPreview && leftPreview.columns.length > 0}
          <table class="mini-table">
            <thead>
              <tr>
                {#each leftPreview.columns as col (col.name)}
                  {@const keyIdx = leftKeys.indexOf(col.name)}
                  <th class:key-col={keyIdx >= 0}>
                    <!-- design: allow(primitive/bypass, cabeçalho de coluna selecionável para chave de merge) -->
                    <button type="button" class="col-btn dc-focus-ring" onclick={() => toggleLeftKey(col.name)}>
                      <span>{col.name}</span>
                      {#if keyIdx >= 0}
                        <Badge tone="accent" size="sm">{keyIdx + 1}</Badge>
                      {/if}
                    </button>
                  </th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#each leftPreview.rows.slice(0, 6) as row, rIdx (rIdx)}
                <tr>
                  {#each row as cell, cIdx (cIdx)}
                    <td class:key-col={leftKeys.includes(leftPreview.columns[cIdx]?.name ?? '')}>
                      {cell === null ? '' : String(cell)}
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <div class="msg-pad"><Text role="label" shade="muted">No columns available.</Text></div>
        {/if}
      </div>
    </div>

    <div class="side-block">
      <div class="side-head">
        <Text role="body-strong">Right table</Text>
        <Select
          size="sm"
          ariaLabel="Right query"
          options={queryOptions}
          value={rightQuery}
          onchange={(v) => {
            rightQuery = v
            rightKeys = []
            if (!newColumnName.trim()) newColumnName = v
          }}
        />
      </div>
      <div class="preview-box">
        {#if loadingPreviews && !rightPreview}
          <div class="msg-pad"><Text role="label" shade="muted">Loading preview…</Text></div>
        {:else if rightPreview && rightPreview.columns.length > 0}
          <table class="mini-table">
            <thead>
              <tr>
                {#each rightPreview.columns as col (col.name)}
                  {@const keyIdx = rightKeys.indexOf(col.name)}
                  <th class:key-col={keyIdx >= 0}>
                    <!-- design: allow(primitive/bypass, cabeçalho de coluna selecionável para chave de merge) -->
                    <button type="button" class="col-btn dc-focus-ring" onclick={() => toggleRightKey(col.name)}>
                      <span>{col.name}</span>
                      {#if keyIdx >= 0}
                        <Badge tone="accent" size="sm">{keyIdx + 1}</Badge>
                      {/if}
                    </button>
                  </th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#each rightPreview.rows.slice(0, 6) as row, rIdx (rIdx)}
                <tr>
                  {#each row as cell, cIdx (cIdx)}
                    <td class:key-col={rightKeys.includes(rightPreview.columns[cIdx]?.name ?? '')}>
                      {cell === null ? '' : String(cell)}
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <div class="msg-pad"><Text role="label" shade="muted">No columns available.</Text></div>
        {/if}
      </div>
    </div>

    <div class="merge-opts">
      <label class="field-col">
        <Text role="label">Join Kind</Text>
        <Select
          size="sm"
          ariaLabel="Join Kind"
          options={JOIN_OPTIONS}
          value={joinKind}
          onchange={(v) => (joinKind = v as QueryMergeJoinKindParam)}
        />
      </label>

      <label class="field-col">
        <Text role="label">New column name</Text>
        <TextField size="sm" bind:value={newColumnName} ariaLabel="New column name" />
      </label>
    </div>

    <div class="key-summary">
      <Text role="label" shade="muted">
        Click column headers in order to pair join keys ({leftKeys.length} left / {rightKeys.length} right).
      </Text>
      {#if leftKeys.length > 0 || rightKeys.length > 0}
        <Button
          size="sm"
          variant="subtle"
          onclick={() => {
            leftKeys = []
            rightKeys = []
          }}
        >
          Clear keys
        </Button>
      {/if}
    </div>

    {#if estimatedMatches !== null}
      <Text role="label" tone="good">
        Selection matches {estimatedMatches.matched} of {estimatedMatches.sampleTotal} previewed rows from left table.
      </Text>
    {/if}

    <Disclosure label="Fuzzy matching options">
      <div class="fuzzy-box">
        <Checkbox bind:checked={useFuzzy} label="Use fuzzy matching to perform the merge" />
        {#if useFuzzy}
          <div class="fuzzy-grid">
            <label class="field-col">
              <Text role="label">Similarity threshold (0.0 – 1.0)</Text>
              <NumberField size="sm" bind:value={threshold} min={0} max={1} step={0.05} ariaLabel="Similarity threshold" />
            </label>
            <label class="field-col">
              <Text role="label">Maximum number of matches</Text>
              <NumberField size="sm" bind:value={numberOfMatches} min={1} step={1} placeholder="All" ariaLabel="Maximum number of matches" />
            </label>
            <label class="field-col">
              <Text role="label">Similarity column name (optional)</Text>
              <TextField size="sm" bind:value={similarityColumnName} placeholder="Similarity" ariaLabel="Similarity column name" />
            </label>
            <label class="field-col">
              <Text role="label">Transformation table (optional)</Text>
              <Select
                size="sm"
                ariaLabel="Transformation table"
                options={[{ value: '', label: '(None)' }, ...queryOptions]}
                value={transformationTable}
                onchange={(v) => (transformationTable = v)}
              />
            </label>
          </div>
          <div class="fuzzy-flags">
            <Checkbox bind:checked={ignoreCase} label="Ignore case" />
            <Checkbox bind:checked={ignoreSpace} label="Match by combining text parts (ignore space)" />
          </div>
        {/if}
      </div>
    </Disclosure>

    <div class="as-new-row">
      <Checkbox bind:checked={asNew} label="Merge queries as new" />
      {#if asNew}
        <TextField size="sm" bind:value={asNewName} ariaLabel="New merged query name" placeholder="Merge1" />
      {/if}
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)} disabled={submitting}>Cancel</Button>
      <Button variant="primary" onclick={() => void submit()} disabled={!canSubmit}>
        {submitting ? 'Merging…' : 'OK'}
      </Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .merge-dlg {
    --dc-const-merge-w: 760px; /* const: largura do diálogo de Merge Queries */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-merge-w), 92vw);
    max-height: 82vh;
    overflow: auto;
  }

  .side-block {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .preview-box {
    --dc-const-preview-h: 136px; /* const: altura máxima da prévia por lado no Merge */
    max-height: var(--dc-const-preview-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .msg-pad {
    padding: var(--dc-space-pad-regular);
  }

  .mini-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-type-label-size);
  }

  .mini-table th,
  .mini-table td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    white-space: nowrap;
    text-align: left;
  }

  .mini-table th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
  }

  .mini-table th.key-col,
  .mini-table td.key-col {
    background: var(--dc-state-selected);
  }

  .col-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    background: transparent;
    border: none;
    color: inherit;
    font: inherit;
    font-weight: var(--dc-type-body-strong-weight);
    cursor: pointer;
    padding: 0;
  }

  .merge-opts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }

  .field-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .key-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .fuzzy-box {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding-top: var(--dc-space-gap-tight);
  }

  .fuzzy-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }

  .fuzzy-flags {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-section);
  }

  .as-new-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
</style>
