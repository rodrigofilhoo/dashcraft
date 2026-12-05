<script lang="ts">
  import { Button, Dialog, Text, TextField } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'

  let {
    open = $bindable(false),
    docId,
    onloaded,
    onedit,
  }: {
    open?: boolean
    docId: string
    onloaded?: (tableName: string, rows: number) => void
    onedit?: (tableName: string) => void
  } = $props()

  let tableName = $state('Table')
  let columns = $state<string[]>(['Column1', 'Column2'])
  let colTypes = $state<string[]>(['text', 'text'])
  let rows = $state<string[][]>([
    ['', ''],
    ['', ''],
  ])
  let busy = $state(false)
  let error = $state<string | null>(null)

  function addColumn() {
    const idx = columns.length + 1
    columns = [...columns, `Column${idx}`]
    colTypes = [...colTypes, 'text']
    rows = rows.map((r) => [...r, ''])
  }

  function removeColumn(colIdx: number) {
    if (columns.length <= 1) return
    columns = columns.filter((_, i) => i !== colIdx)
    colTypes = colTypes.filter((_, i) => i !== colIdx)
    rows = rows.map((r) => r.filter((_, i) => i !== colIdx))
  }

  function addRow() {
    rows = [...rows, columns.map(() => '')]
  }

  function removeRow(rowIdx: number) {
    if (rows.length <= 1) return
    rows = rows.filter((_, i) => i !== rowIdx)
  }

  function handlePaste(e: ClipboardEvent, startRow: number, startCol: number) {
    const text = e.clipboardData?.getData('text/plain')
    if (!text || (!text.includes('\t') && !text.includes('\n'))) return
    e.preventDefault()
    const lines = text
      .replace(/\r\n/g, '\n')
      .replace(/\r/g, '\n')
      .split('\n')
      .filter((l, i, arr) => i < arr.length - 1 || l.length > 0)
    const parsed = lines.map((l) => l.split('\t'))
    const neededCols = startCol + Math.max(...parsed.map((r) => r.length), 1)
    while (columns.length < neededCols) {
      columns = [...columns, `Column${columns.length + 1}`]
      colTypes = [...colTypes, 'text']
      rows = rows.map((r) => [...r, ''])
    }
    const nextRows = rows.map((r) => [...r])
    while (nextRows.length < startRow + parsed.length) {
      nextRows.push(columns.map(() => ''))
    }
    for (let r = 0; r < parsed.length; r++) {
      for (let c = 0; c < parsed[r].length; c++) {
        nextRows[startRow + r][startCol + c] = parsed[r][c] ?? ''
      }
    }
    rows = nextRows
  }

  async function submit(andEdit: boolean) {
    const name = tableName.trim()
    if (!name) {
      error = 'Table name cannot be empty.'
      return
    }
    busy = true
    error = null
    try {
      const nonEmptyRows = rows.filter((r) => r.some((cell) => cell !== ''))
      const payloadRows = (nonEmptyRows.length > 0 ? nonEmptyRows : rows).map((r) =>
        r.map((cell, cIdx) => {
          if (cell === '') return null
          const dt = colTypes[cIdx]
          if (dt === 'int64') {
            const n = Number.parseInt(cell, 10)
            return Number.isNaN(n) ? cell : n
          }
          if (dt === 'double') {
            const n = Number(cell)
            return Number.isNaN(n) ? cell : n
          }
          if (dt === 'boolean') {
            if (cell.toLowerCase() === 'true') return true
            if (cell.toLowerCase() === 'false') return false
          }
          return cell
        }),
      )
      const res = await runOp('query.enterData', {
        docId,
        tableName: name,
        columns: columns.map((c, i) => ({ name: c.trim() || `Column${i + 1}`, dataType: colTypes[i] })),
        rows: payloadRows,
      })
      open = false
      onloaded?.(res.table, res.rows)
      if (andEdit) onedit?.(res.table)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }
</script>

{#if open}
<Dialog title="Create Table (Enter Data)" onclose={() => (open = false)}>
  <div class="enter-data">
    <div class="toolbar">
      <label class="field-lbl">
        <Text role="label">Table name</Text>
        <TextField bind:value={tableName} ariaLabel="Table name" />
      </label>
      <div class="toolbar-btns">
        <Button size="sm" variant="secondary" icon="add" onclick={addColumn}>Add column</Button>
        <Button size="sm" variant="secondary" icon="add" onclick={addRow}>Add row</Button>
      </div>
    </div>

    <Text role="label" shade="muted">
      Click any cell to edit, or paste tabular data (TSV) from Excel/clipboard.
    </Text>

    <div class="grid-scroll">
      <table class="data-grid">
        <thead>
          <tr>
            <th class="row-num">#</th>
            {#each columns as _, cIdx (cIdx)}
              <th>
                <div class="col-head">
                  <input
                    class="head-input dc-focus-ring"
                    bind:value={columns[cIdx]}
                    aria-label="Column {cIdx + 1} name"
                  />
                  <select
                    class="type-select dc-focus-ring"
                    bind:value={colTypes[cIdx]}
                    aria-label="Column {cIdx + 1} type"
                  >
                    <option value="text">Text</option>
                    <option value="int64">Whole number</option>
                    <option value="double">Decimal</option>
                    <option value="boolean">True/False</option>
                    <option value="datetime">Date/Time</option>
                  </select>
                  {#if columns.length > 1}
                    <button
                      type="button"
                      class="mini-del dc-focus-ring"
                      title="Remove column"
                      onclick={() => removeColumn(cIdx)}
                    >
                      ×
                    </button>
                  {/if}
                </div>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as row, rIdx (rIdx)}
            <tr>
              <td class="row-num">
                <span>{rIdx + 1}</span>
                {#if rows.length > 1}
                  <button
                    type="button"
                    class="mini-del dc-focus-ring"
                    title="Remove row"
                    onclick={() => removeRow(rIdx)}
                  >
                    ×
                  </button>
                {/if}
              </td>
              {#each row as _, cIdx (cIdx)}
                <td>
                  <input
                    class="cell-input dc-focus-ring"
                    bind:value={rows[rIdx][cIdx]}
                    onpaste={(e) => handlePaste(e, rIdx, cIdx)}
                    aria-label="Row {rIdx + 1} column {cIdx + 1}"
                  />
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if error}
      <div class="err-banner"><Text role="label" tone="bad">{error}</Text></div>
    {/if}

    <div class="actions">
      <Button variant="secondary" onclick={() => (open = false)} disabled={busy}>Cancel</Button>
      <Button variant="secondary" onclick={() => void submit(true)} disabled={busy}>Edit</Button>
      <Button variant="primary" onclick={() => void submit(false)} disabled={busy}>
        {busy ? 'Loading…' : 'Load'}
      </Button>
    </div>
  </div>
</Dialog>
{/if}

<style>
  .enter-data {
    --dc-const-ed-w: 680px;
    --dc-const-ed-max-h: 360px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-ed-w), 88vw);
  }

  .toolbar {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--dc-space-gap-section);
    flex-wrap: wrap;
  }

  .toolbar-btns {
    display: flex;
    gap: var(--dc-space-gap-inline);
  }

  .grid-scroll {
    max-height: var(--dc-const-ed-max-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .data-grid {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-font-size-body);
  }

  .data-grid th,
  .data-grid td {
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    padding: var(--dc-space-gap-tight);
  }

  .data-grid th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
    z-index: 1;
  }

  .row-num {
    width: 44px;
    text-align: center;
    color: var(--dc-ink-muted);
    background: var(--dc-surface-chrome);
  }

  .col-head {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .head-input,
  .cell-input,
  .type-select {
    background: var(--dc-surface-panel);
    color: var(--dc-ink-primary);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    font: inherit;
    min-width: 88px;
  }

  .head-input {
    font-weight: 600;
    flex: 1;
  }

  .cell-input {
    width: 100%;
    border-color: transparent;
  }

  .cell-input:focus {
    border-color: var(--dc-accent-primary);
  }

  .mini-del {
    border: none;
    background: transparent;
    color: var(--dc-ink-muted);
    cursor: pointer;
    padding: 0 var(--dc-space-gap-tight);
    font-size: var(--dc-font-size-body);
  }

  .mini-del:hover {
    color: var(--dc-status-error);
  }

  .err-banner {
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-status-error);
    border-radius: var(--dc-radius-control);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
  }
</style>
