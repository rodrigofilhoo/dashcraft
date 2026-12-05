<script lang="ts">
  import { Button, Dialog, EmptyState, ListRow, SearchField, Text, TextField } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'
  import type { JsonValue, QueryEntryOut, QueryPreviewOut, QueryStepOut } from '../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    initialQuery = null,
    oncloseandapply,
    onopengetdata,
    onopenenterdata,
    onopenparams,
  }: {
    open?: boolean
    docId: string
    initialQuery?: string | null
    oncloseandapply?: () => void
    onopengetdata?: () => void
    onopenenterdata?: () => void
    onopenparams?: () => void
  } = $props()

  let queries = $state<QueryEntryOut[]>([])
  let filter = $state('')
  let activeName = $state<string | null>(null)
  let steps = $state<QueryStepOut[]>([])
  let activeStepName = $state<string | null>(null)
  let formulaDraft = $state('')
  let preview = $state<QueryPreviewOut | null>(null)
  let showProfiles = $state(true)
  let loading = $state(false)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let selectedColumn = $state<string | null>(null)

  // Advanced editor sub-dialog
  let advOpen = $state(false)
  let advText = $state('')
  let advDiag = $state<string | null>(null)

  // Inline transform prompt
  let promptKind = $state<null | 'topRows' | 'replace' | 'split' | 'customCol' | 'groupBy' | 'renameCol' | 'newQuery'>(null)
  let pArg1 = $state('')
  let pArg2 = $state('')
  let pArg3 = $state('')

  const activeQuery = $derived(queries.find((q) => q.name === activeName) ?? null)
  const filteredQueries = $derived(
    queries.filter((q) => !filter.trim() || q.name.toLowerCase().includes(filter.trim().toLowerCase())),
  )

  $effect(() => {
    if (open && docId) {
      void loadAll(initialQuery)
    }
  })

  async function loadAll(preferName: string | null = null) {
    loading = true
    error = null
    try {
      const res = await runOp('query.list', { docId })
      queries = res.queries
      const target =
        (preferName ? res.queries.find((q) => q.name === preferName) : null) ??
        (activeName ? res.queries.find((q) => q.name === activeName) : null) ??
        res.queries[0] ??
        null
      if (target) {
        await selectQuery(target)
      } else {
        activeName = null
        steps = []
        preview = null
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function selectQuery(q: QueryEntryOut) {
    activeName = q.name
    steps = q.steps
    const lastStep = q.steps[q.steps.length - 1] ?? null
    activeStepName = lastStep?.name ?? null
    formulaDraft = lastStep?.formula ?? q.mExpression
    selectedColumn = null
    await runPreview(q.mExpression, activeStepName)
  }

  async function selectStep(step: QueryStepOut) {
    activeStepName = step.name
    formulaDraft = step.formula
    if (activeQuery) {
      await runPreview(activeQuery.mExpression, step.name)
    }
  }

  async function runPreview(mExpression: string, stepName: string | null) {
    busy = true
    error = null
    try {
      preview = await runOp('query.preview', {
        docId,
        mExpression,
        stepName: stepName ?? undefined,
        maxRows: 200,
        includeProfiles: showProfiles,
      })
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      preview = null
    } finally {
      busy = false
    }
  }

  async function saveMText(nextM: string, focusLastStep = true) {
    if (!activeQuery) return
    busy = true
    error = null
    try {
      await runOp('query.update', {
        docId,
        name: activeQuery.name,
        mExpression: nextM,
      })
      const stepRes = await runOp('query.steps', { mExpression: nextM })
      queries = queries.map((q) =>
        q.name === activeQuery.name ? { ...q, mExpression: nextM, steps: stepRes.steps } : q,
      )
      steps = stepRes.steps
      const targetStep = focusLastStep
        ? stepRes.steps[stepRes.steps.length - 1]
        : stepRes.steps.find((s) => s.name === activeStepName) ?? stepRes.steps[stepRes.steps.length - 1]
      activeStepName = targetStep?.name ?? null
      formulaDraft = targetStep?.formula ?? nextM
      await runPreview(nextM, activeStepName)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  async function applyTransform(transform: Record<string, unknown>) {
    if (!activeQuery) return
    busy = true
    error = null
    try {
      const res = await runOp('query.applyTransform', {
        mExpression: activeQuery.mExpression,
        transform: transform as JsonValue,
      })
      await saveMText(res.mExpression, true)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      busy = false
    }
  }

  async function deleteQuery(name: string) {
    busy = true
    error = null
    try {
      await runOp('query.delete', { docId, name })
      await loadAll(null)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  function openAdvEditor() {
    if (!activeQuery) return
    advText = activeQuery.mExpression
    advDiag = null
    advOpen = true
  }

  async function formatAdv() {
    try {
      const res = await runOp('m.format', { text: advText })
      advText = res.text
    } catch (e) {
      advDiag = e instanceof Error ? e.message : String(e)
    }
  }

  async function saveAdv() {
    try {
      const diag = await runOp('m.diagnostics', { docId, text: advText })
      const firstErr = diag.diagnostics.find((d) => d.severity === 'error')
      if (firstErr) {
        advDiag = `${firstErr.message} (line ${firstErr.start.line})`
        return
      }
      advOpen = false
      await saveMText(advText, true)
    } catch (e) {
      advDiag = e instanceof Error ? e.message : String(e)
    }
  }

  async function submitPrompt() {
    const kind = promptKind
    promptKind = null
    if (kind === 'newQuery') {
      const name = pArg1.trim() || `Query${queries.length + 1}`
      await runOp('query.create', { docId, name })
      await loadAll(name)
      return
    }
    if (kind === 'topRows') {
      const count = Math.max(1, Number.parseInt(pArg1, 10) || 10)
      await applyTransform({ kind: 'keepTopRows', count })
    } else if (kind === 'replace' && selectedColumn) {
      await applyTransform({ kind: 'replaceValue', column: selectedColumn, oldValue: pArg1, newValue: pArg2 })
    } else if (kind === 'split' && selectedColumn) {
      await applyTransform({
        kind: 'splitColumn',
        column: selectedColumn,
        delimiter: pArg1 || ',',
        parts: Math.max(2, Number.parseInt(pArg2, 10) || 2),
      })
    } else if (kind === 'customCol') {
      await applyTransform({ kind: 'addCustomColumn', name: pArg1.trim() || 'Custom', formula: pArg2.trim() || 'null' })
    } else if (kind === 'renameCol' && selectedColumn) {
      await applyTransform({ kind: 'renameColumn', oldName: selectedColumn, newName: pArg1.trim() || selectedColumn })
    } else if (kind === 'groupBy' && selectedColumn) {
      await applyTransform({
        kind: 'groupBy',
        groupColumns: [selectedColumn],
        aggName: pArg1.trim() || 'Count',
        aggColumn: pArg2.trim() || null,
        aggOp: pArg3 || 'count',
      })
    }
  }

  function profileOf(colName: string) {
    return preview?.profiles.find((p) => p.name === colName) ?? null
  }
</script>

{#if open}
<Dialog title="Power Query Editor" onclose={() => (open = false)}>
  <div class="pq-shell">
    <div class="pq-toolbar">
      <div class="pq-tb-group">
        <Button
          size="sm"
          variant="primary"
          icon="check"
          onclick={() => {
            open = false
            oncloseandapply?.()
          }}
        >
          Close & Apply
        </Button>
        <Button size="sm" variant="secondary" icon="getData" onclick={() => onopengetdata?.()}>New Source</Button>
        <Button size="sm" variant="secondary" icon="enterData" onclick={() => onopenenterdata?.()}>Enter Data</Button>
        <Button size="sm" variant="secondary" icon="parameter" onclick={() => onopenparams?.()}>Parameters</Button>
        <Button
          size="sm"
          variant="secondary"
          icon="refresh"
          disabled={!activeQuery || busy}
          onclick={() => activeQuery && void runPreview(activeQuery.mExpression, activeStepName)}
        >
          Refresh Preview
        </Button>
        <Button size="sm" variant="secondary" icon="queries" disabled={!activeQuery} onclick={openAdvEditor}>
          Advanced Editor
        </Button>
      </div>

      <div class="pq-tb-group">
        <Button size="sm" variant="secondary" disabled={!activeQuery || busy} onclick={() => void applyTransform({ kind: 'promoteHeaders' })}>
          Use First Row as Headers
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!activeQuery || busy}
          onclick={() => {
            pArg1 = '100'
            promptKind = 'topRows'
          }}
        >
          Keep Top Rows
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!activeQuery || busy}
          onclick={() => void applyTransform({ kind: 'removeDuplicates', columns: selectedColumn ? [selectedColumn] : [] })}
        >
          Remove Duplicates
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!selectedColumn || busy}
          onclick={() => void applyTransform({ kind: 'removeColumns', columns: [selectedColumn] })}
        >
          Remove Column
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!selectedColumn || busy}
          onclick={() => {
            pArg1 = selectedColumn ?? ''
            promptKind = 'renameCol'
          }}
        >
          Rename Column
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!selectedColumn || busy}
          onclick={() => {
            pArg1 = ''
            pArg2 = ''
            promptKind = 'replace'
          }}
        >
          Replace Values
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!selectedColumn || busy}
          onclick={() => {
            pArg1 = ','
            pArg2 = '2'
            promptKind = 'split'
          }}
        >
          Split Column
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!selectedColumn || busy}
          onclick={() => {
            pArg1 = 'Count'
            pArg2 = ''
            pArg3 = 'count'
            promptKind = 'groupBy'
          }}
        >
          Group By
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={!activeQuery || busy}
          onclick={() => {
            pArg1 = 'Custom'
            pArg2 = ''
            promptKind = 'customCol'
          }}
        >
          Add Custom Column
        </Button>
        <Button
          size="sm"
          variant="secondary"
          onclick={() => {
            showProfiles = !showProfiles
            if (activeQuery) void runPreview(activeQuery.mExpression, activeStepName)
          }}
        >
          {showProfiles ? 'Hide Quality' : 'Column Quality'}
        </Button>
      </div>
    </div>

    <div class="pq-main">
      <aside class="pq-queries">
        <div class="pane-head">
          <Text role="body-strong">Queries ({queries.length})</Text>
          <Button
            size="sm"
            variant="secondary"
            icon="add"
            onclick={() => {
              pArg1 = `Query${queries.length + 1}`
              promptKind = 'newQuery'
            }}
          >
            New
          </Button>
        </div>
        <SearchField size="sm" placeholder="Filter queries" bind:value={filter} ariaLabel="Filter queries" />
        <div class="q-list">
          {#each filteredQueries as q (q.name)}
            <ListRow
              selected={q.name === activeName}
              icon={q.isParameter ? 'parameter' : 'query'}
              onclick={() => void selectQuery(q)}
            >
              {q.name}
            </ListRow>
          {/each}
        </div>
        {#if activeQuery}
          <Button size="sm" variant="secondary" onclick={() => void deleteQuery(activeQuery.name)} disabled={busy}>
            Delete query
          </Button>
        {/if}
      </aside>

      <section class="pq-center">
        <div class="formula-bar">
          <Text role="label" shade="muted">fx</Text>
          <input
            class="formula-input dc-focus-ring"
            bind:value={formulaDraft}
            readonly
            aria-label="Step M formula"
          />
          {#if selectedColumn}
            <select
              class="type-picker dc-focus-ring"
              aria-label="Change column data type"
              onchange={(e) => {
                const v = e.currentTarget.value
                if (v && selectedColumn) {
                  void applyTransform({ kind: 'changeType', column: selectedColumn, m_type: v })
                }
                e.currentTarget.value = ''
              }}
            >
              <option value="">Type: {selectedColumn}</option>
              <option value="type text">Text</option>
              <option value="Int64.Type">Whole Number</option>
              <option value="type number">Decimal Number</option>
              <option value="type logical">True/False</option>
              <option value="type date">Date</option>
              <option value="type datetime">Date/Time</option>
            </select>
          {/if}
        </div>

        {#if error}
          <div class="err-box"><Text role="label" tone="bad">{error}</Text></div>
        {/if}

        <div class="pq-grid-wrap">
          {#if loading || busy}
            <div class="center-msg"><Text role="body" shade="muted">Evaluating query preview…</Text></div>
          {:else if preview && preview.valueKind === 'scalar'}
            <div class="center-msg"><Text role="heading">{preview.scalarText ?? 'null'}</Text></div>
          {:else if preview && preview.columns.length > 0}
            <table class="pq-table">
              <thead>
                <tr>
                  {#each preview.columns as col (col.name)}
                    {@const prof = profileOf(col.name)}
                    <th
                      class:col-selected={selectedColumn === col.name}
                      onclick={() => (selectedColumn = col.name)}
                    >
                      <div class="col-title">
                        <span>{col.name}</span>
                        <Text role="label" shade="muted">{col.dataType}</Text>
                      </div>
                      {#if showProfiles && prof}
                        <div class="quality-bar" title="Valid: {prof.validCount}, Empty: {prof.emptyCount}, Distinct: {prof.distinctCount}, Unique: {prof.uniqueCount}">
                          <div class="q-segs">
                            <span
                              class="q-valid"
                              style:width="{prof.totalRows ? (prof.validCount / prof.totalRows) * 100 : 100}%"
                            ></span>
                            <span
                              class="q-empty"
                              style:width="{prof.totalRows ? (prof.emptyCount / prof.totalRows) * 100 : 0}%"
                            ></span>
                          </div>
                          <Text role="label" shade="muted">
                            {prof.distinctCount} distinct · {prof.uniqueCount} unique
                          </Text>
                        </div>
                      {/if}
                    </th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each preview.rows as row, rIdx (rIdx)}
                  <tr>
                    {#each row as cell, cIdx (cIdx)}
                      <td class:col-selected={selectedColumn === preview.columns[cIdx]?.name}>
                        {cell === null ? '' : String(cell)}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <EmptyState icon="queries" title="Select a query to preview its steps." />
          {/if}
        </div>
      </section>

      <aside class="pq-steps">
        <Text role="body-strong">Applied Steps</Text>
        <div class="steps-list">
          {#each steps as step (step.name)}
            <div class="step-row">
              <ListRow selected={activeStepName === step.name} onclick={() => void selectStep(step)}>
                {step.name}
              </ListRow>
              {#if steps.length > 1}
                <button
                  type="button"
                  class="step-del dc-focus-ring"
                  title="Delete step"
                  onclick={() => void applyTransform({ kind: 'deleteStep', step_name: step.name })}
                >
                  ×
                </button>
              {/if}
            </div>
          {/each}
        </div>
      </aside>
    </div>
  </div>
</Dialog>
{/if}

{#if advOpen}
<Dialog title="Advanced Editor" onclose={() => (advOpen = false)}>
  <div class="adv-dlg">
    <textarea class="adv-editor dc-focus-ring" bind:value={advText} rows="14" spellcheck="false"></textarea>
    {#if advDiag}
      <Text role="label" tone="bad">{advDiag}</Text>
    {/if}
    <div class="adv-actions">
      <Button variant="secondary" onclick={() => void formatAdv()}>Format M</Button>
      <Button variant="secondary" onclick={() => (advOpen = false)}>Cancel</Button>
      <Button variant="primary" onclick={() => void saveAdv()}>Done</Button>
    </div>
  </div>
</Dialog>
{/if}

{#if promptKind !== null}
<Dialog title="Transform Option" onclose={() => (promptKind = null)}>
  <div class="prompt-dlg">
    {#if promptKind === 'newQuery'}
      <label class="field-lbl"><Text role="label">Query name</Text><TextField bind:value={pArg1} ariaLabel="Query name" /></label>
    {:else if promptKind === 'topRows'}
      <label class="field-lbl"><Text role="label">Number of rows to keep</Text><TextField bind:value={pArg1} ariaLabel="Number of rows to keep" /></label>
    {:else if promptKind === 'renameCol'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
    {:else if promptKind === 'replace'}
      <label class="field-lbl"><Text role="label">Value to find</Text><TextField bind:value={pArg1} ariaLabel="Value to find" /></label>
      <label class="field-lbl"><Text role="label">Replace with</Text><TextField bind:value={pArg2} ariaLabel="Replace with" /></label>
    {:else if promptKind === 'split'}
      <label class="field-lbl"><Text role="label">Delimiter</Text><TextField bind:value={pArg1} ariaLabel="Delimiter" /></label>
      <label class="field-lbl"><Text role="label">Number of columns</Text><TextField bind:value={pArg2} ariaLabel="Number of columns" /></label>
    {:else if promptKind === 'customCol'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
      <label class="field-lbl"><Text role="label">Custom column formula (each …)</Text><TextField bind:value={pArg2} ariaLabel="Custom column formula" /></label>
    {:else if promptKind === 'groupBy'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
      <label class="field-lbl"><Text role="label">Aggregation (count, sum, average, min, max)</Text><TextField bind:value={pArg3} ariaLabel="Aggregation" /></label>
      <label class="field-lbl"><Text role="label">Column to aggregate (optional for count)</Text><TextField bind:value={pArg2} ariaLabel="Column to aggregate" /></label>
    {/if}
    <div class="adv-actions">
      <Button variant="secondary" onclick={() => (promptKind = null)}>Cancel</Button>
      <Button variant="primary" onclick={() => void submitPrompt()}>OK</Button>
    </div>
  </div>
</Dialog>
{/if}

<style>
  .pq-shell {
    --dc-const-pq-w: 1120px;
    --dc-const-pq-h: 580px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-pq-w), 94vw);
    height: min(var(--dc-const-pq-h), 82vh);
  }

  .pq-toolbar {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding-bottom: var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .pq-tb-group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }

  .pq-main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr) 210px;
    gap: var(--dc-space-gap-inline);
  }

  .pq-queries,
  .pq-steps {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
    min-height: 0;
  }

  .pane-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .q-list,
  .steps-list {
    flex: 1;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .step-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .step-row :global(> :first-child) {
    flex: 1;
    min-width: 0;
  }

  .step-del {
    border: none;
    background: transparent;
    color: var(--dc-ink-muted);
    cursor: pointer;
    padding: 0 var(--dc-space-gap-tight);
  }

  .step-del:hover {
    color: var(--dc-status-error);
  }

  .pq-center {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    min-height: 0;
  }

  .formula-bar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .formula-input,
  .type-picker {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
    color: var(--dc-ink-primary);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    font-family: var(--dc-font-mono);
    font-size: var(--dc-font-size-body);
  }

  .formula-input {
    flex: 1;
    min-width: 0;
  }

  .pq-grid-wrap {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .center-msg {
    padding: var(--dc-space-gap-section);
  }

  .err-box {
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-status-error);
    border-radius: var(--dc-radius-control);
  }

  .pq-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-font-size-body);
  }

  .pq-table th,
  .pq-table td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    text-align: left;
    white-space: nowrap;
  }

  .pq-table th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
    cursor: pointer;
    vertical-align: top;
  }

  .pq-table th.col-selected,
  .pq-table td.col-selected {
    background: var(--dc-surface-selected);
  }

  .col-title {
    display: flex;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .quality-bar {
    margin-top: var(--dc-space-gap-tight);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .q-segs {
    display: flex;
    height: 4px;
    border-radius: var(--dc-radius-control);
    overflow: hidden;
    background: var(--dc-line-divider);
  }

  .q-valid {
    background: var(--dc-status-ok);
  }

  .q-empty {
    background: var(--dc-status-warn);
  }

  .adv-dlg {
    --dc-const-adv-w: 680px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-adv-w), 88vw);
  }

  .adv-editor {
    width: 100%;
    font-family: var(--dc-font-mono);
    font-size: var(--dc-font-size-body);
    background: var(--dc-surface-panel);
    color: var(--dc-ink-primary);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
  }

  .prompt-dlg {
    --dc-const-pr-w: 400px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-pr-w), 85vw);
  }

  .adv-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
  }
</style>
