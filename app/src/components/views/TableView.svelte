<script module lang="ts">
  import type { GridColumn } from '../../lib/backend'

  /** What the Table view shows, for the status bar. */
  export interface TableInfo {
    totalRows: number
    filtered: boolean
    column: GridColumn | null
    distinct: number | null
    hasCellSelection: boolean
    hasSchemaSelection: boolean
  }
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import {
    Button,
    EmptyState,
    Icon,
    IconButton,
    Link,
    Menu,
    Notice,
    Spinner,
    Text,
    TextField,
    Tooltip,
    type MenuEntry,
  } from '../../lib/craft'
  import ColumnStatsPanel from './ColumnStatsPanel.svelte'
  import DataGrid, { type GridInfo } from './DataGrid.svelte'
  import PeopleDialog from './PeopleDialog.svelte'
  import * as backend from '../../lib/backend'
  import type { Sort, TableDto, TableStatus } from '../../lib/backend'
  import { csvFallback, quoteIdent, statusHint, statusMessage } from '../../lib/data'
  import { nameTooltip, type SelectedId } from '../../lib/model'

  // Table view: the selected table's rows in a virtualized grid (paged, sorted and filtered by
  // the backend), column statistics, the "Parse people field" transform (column menu), and the
  // schema. The table is chosen in the Data pane; Refresh table, Load CSV and Rows / Schema are
  // on the Table tools ribbon tab.
  let {
    tables,
    table,
    statuses,
    version,
    refreshing,
    selected,
    mode,
    onselect,
    onloadcsv,
    ondatachanged,
    onerror,
    oninfo,
    oncopytext,
    parsePeople = $bindable(null),
  }: {
    tables: TableDto[]
    table: TableDto | null
    statuses: TableStatus[]
    /** Bumped whenever table data changes. */
    version: number
    refreshing: boolean
    selected: SelectedId
    mode: 'grid' | 'schema'
    onselect: (id: number) => void
    onloadcsv: (table: string, reason: string | null) => void
    /** A derived column was added or removed (statuses and grid need reloading). */
    ondatachanged: () => void
    onerror: (message: string) => void
    oninfo: (info: TableInfo) => void
    oncopytext?: (text: string, label: string) => void
    /** Set by the parent (Column tools → Parse people field…) to open the dialog. */
    parsePeople?: string | null
  } = $props()

  let sort = $state<Sort | null>(null)
  let filterInput = $state('')
  let appliedFilter = $state('')
  let helpOpen = $state(false)
  let info = $state.raw<GridInfo>({ columns: [], totalRows: 0, loading: false, error: null })
  let grid = $state<ReturnType<typeof DataGrid> | null>(null)
  let selectedColumn = $state<string | null>(null)
  let selectedCell = $state<{ row: number; col: string } | null>(null)
  let distinct = $state<number | null>(null)
  let menu = $state<{ column: GridColumn; row?: number; x: number; y: number } | null>(null)
  let peopleColumn = $state<string | null>(null)

  $effect(() => {
    const requested = parsePeople
    if (requested) {
      untrack(() => {
        peopleColumn = requested
        parsePeople = null
      })
    }
  })

  const schemaColumn = $derived(table?.columns.find((c) => c.id === selected) ?? null)

  $effect(() => {
    const column = info.columns.find((c) => c.name === selectedColumn) ?? null
    const next: TableInfo = {
      totalRows: info.totalRows,
      filtered: appliedFilter !== '',
      column,
      distinct: column ? distinct : null,
      hasCellSelection: selectedCell !== null,
      hasSchemaSelection: schemaColumn !== null,
    }
    untrack(() => oninfo(next))
  })

  const status = $derived(table ? (statuses.find((s) => s.name === table.name) ?? null) : null)
  const lastStatus = $derived(status?.lastRefresh?.status ?? null)
  const statsColumn = $derived(info.columns.find((c) => c.name === selectedColumn) ?? null)

  const tableName = $derived(table?.name ?? '')

  // A different table starts unsorted and unfiltered.
  $effect(() => {
    void tableName
    untrack(() => {
      sort = null
      filterInput = ''
      appliedFilter = ''
      selectedColumn = null
      selectedCell = null
      distinct = null
      menu = null
    })
  })

  // Selecting a column anywhere (Data pane, diagnostics) shows its statistics.
  $effect(() => {
    const id = selected
    untrack(() => {
      const column = table?.columns.find((c) => c.id === id)
      if (column) {
        if (selectedColumn !== column.name) selectedCell = null
        selectedColumn = column.name
      }
    })
  })

  function cycleSort(column: string) {
    if (sort?.column !== column) sort = { column, ascending: true }
    else if (sort.ascending) sort = { column, ascending: false }
    else sort = null
  }

  function selectColumn(c: GridColumn) {
    selectedColumn = c.name
    if (c.id != null) onselect(c.id)
  }

  function applyFilter() {
    appliedFilter = filterInput.trim()
  }

  function clearFilter() {
    filterInput = ''
    appliedFilter = ''
  }

  function filterKey(event: KeyboardEvent) {
    if (event.key === 'Enter') applyFilter()
    else if (event.key === 'Escape') clearFilter()
  }

  function insertColumn(name: string) {
    const ident = quoteIdent(name)
    filterInput = filterInput.trim() ? `${filterInput.trimEnd()} AND ${ident} ` : `${ident} `
  }

  function menuAction(action: () => void) {
    // The action may read the menu's column, so it runs before the menu closes.
    action()
    menu = null
  }

  async function removeDerived(column: string) {
    if (!table) return
    const result = await backend.removeDerivedColumn(table.name, column)
    if (!result.ok) {
      onerror(result.error)
      return
    }
    if (selectedColumn === column) selectedColumn = null
    if (sort?.column === column) sort = null
    ondatachanged()
  }

  /** Copies the selected cell (or column when selected by header/Data pane, or schema row). */
  export async function copySelection(): Promise<{ text: string; label: string } | null> {
    if (mode === 'grid') return (await grid?.copySelection()) ?? null
    const c = schemaColumn
    if (!c) return null
    const text = [c.name, c.dataType, KIND[c.kind] ?? c.kind, c.sourceColumn ?? '', c.formatString ?? '', c.summarizeBy ?? '', c.hidden ? 'Yes' : 'No'].join('\t')
    return { text, label: `column '${c.name}'` }
  }

  async function copyFromMenu(kind: 'cell' | 'column', colName: string) {
    if (!grid) return
    const res = kind === 'cell' ? await grid.copySelection() : await grid.copyColumn(colName)
    if (res) oncopytext?.(res.text, res.label)
  }

  const menuItems = $derived.by<MenuEntry[]>(() => {
    if (!menu || !table) return []
    const c = menu.column
    const entries: MenuEntry[] = [
      { label: c.name, header: true },
      ...(menu.row != null
        ? [{ label: 'Copy cell', icon: 'copy' as const, onclick: () => menuAction(() => void copyFromMenu('cell', c.name)) }]
        : []),
      { label: 'Copy column', icon: 'copy', onclick: () => menuAction(() => void copyFromMenu('column', c.name)) },
      { label: '', separator: true },
      { label: 'Sort ascending', icon: 'sortAsc', onclick: () => menuAction(() => (sort = { column: c.name, ascending: true })) },
      { label: 'Sort descending', icon: 'sortDesc', onclick: () => menuAction(() => (sort = { column: c.name, ascending: false })) },
      { label: 'Clear sort', icon: 'close', enabled: sort?.column === c.name, onclick: () => menuAction(() => (sort = null)) },
      { label: '', separator: true },
      { label: 'Column statistics', icon: 'stats', onclick: () => menuAction(() => selectColumn(c)) },
      { label: 'Filter on this column…', icon: 'filter', onclick: () => menuAction(() => insertColumn(c.name)) },
    ]
    if (c.dataType === 'string' && c.kind !== 'derived') {
      entries.push({ label: 'Parse people field…', icon: 'people', onclick: () => menuAction(() => (peopleColumn = c.name)) })
    }
    if (c.kind === 'derived') {
      entries.push({ label: 'Remove derived column', icon: 'close', onclick: () => menuAction(() => void removeDerived(c.name)) })
    }
    return entries
  })

  const KIND: Record<string, string> = {
    data: 'Data',
    calculated: 'Calculated (DAX)',
    calculatedTableColumn: 'Calculated table',
    rowNumber: 'Row number',
  }
</script>

<div class="table-view">
  {#if !table}
    <EmptyState icon="table" title={tables.length === 0 ? 'No tables to show.' : 'Select a table in the Data pane.'} />
  {:else}
    {#if table.kind === 'remote'}
      <div class="banner-wrap">
        <Notice tone="warn" icon="remote">
          Remote table: its data lives in the Power BI service and is not available offline.
        </Notice>
      </div>
    {:else if lastStatus && lastStatus.state !== 'ok'}
      <div class="banner-wrap" role="status">
        <Notice tone={lastStatus.state === 'error' ? 'bad' : 'warn'}>
          <span class="banner-text">
            <strong>{lastStatus.state === 'error' ? 'Refresh failed' : 'Not refreshed'}:</strong>
            {statusMessage(lastStatus)}
            {#if statusHint(lastStatus)}<span class="hint"><Text role="label" shade="muted">{statusHint(lastStatus)}</Text></span>{/if}
            {#if status?.loaded}<span class="hint"><Text role="label" shade="muted">Showing the data loaded earlier.</Text></span>{/if}
          </span>
          {#snippet actions()}
            {#if csvFallback(lastStatus) && table}
              {@const name = table.name}
              <Button variant="secondary" size="sm" icon="csv" onclick={() => onloadcsv(name, statusMessage(lastStatus))} disabled={refreshing}>
                Load CSV manually…
              </Button>
            {/if}
          {/snippet}
        </Notice>
      </div>
    {:else if status && !status.loaded}
      <div class="banner-wrap">
        <Notice tone="info">
          No data loaded yet. Use <strong>Refresh</strong> to run the table's queries{status.canLoadCsv ? ', or load a CSV' : ''}.
        </Notice>
      </div>
    {/if}

    {#if mode === 'grid'}
      <div class="filter-bar" title="DashCraft: filter the rows with a SQL WHERE expression">
        <Icon name="filter" size="sm" />
        <div class="filter-input">
          <TextField
            mono
            spellcheck={false}
            size="sm"
            invalid={info.error != null && appliedFilter !== ''}
            placeholder={'SQL filter, e.g. "Region" = \'West\''}
            bind:value={filterInput}
            onkeydown={filterKey}
            ariaLabel="SQL filter (WHERE expression)"
            ariaDescribedby="filter-help"
          />
        </div>
        <Tooltip text="Apply the filter (Enter)">
          <Button variant="secondary" size="sm" onclick={applyFilter} disabled={filterInput.trim() === appliedFilter}>Apply</Button>
        </Tooltip>
        {#if appliedFilter || filterInput}
          <Tooltip text="Clear the filter (Esc)">
            <IconButton icon="close" label="Clear the filter" size="sm" iconSize="sm" onclick={clearFilter} />
          </Tooltip>
        {/if}
        <Tooltip text="Filter syntax">
          <IconButton icon="info" label="Filter syntax" size="sm" iconSize="sm" pressed={helpOpen} onclick={() => (helpOpen = !helpOpen)} />
        </Tooltip>
        <span class="count" aria-live="polite">
          {#if info.loading}<Spinner size="sm" label="Loading" />{/if}
          <Text role="label" shade="muted">{info.totalRows.toLocaleString()} {appliedFilter ? 'matching rows' : 'rows'}</Text>
        </span>
      </div>
      <p id="filter-help" class="help" class:open={helpOpen}>
        {#if helpOpen}
          A SQL <code>WHERE</code> expression over this table's columns. Quote column names in double quotes
          (<code>"Product Name"</code>), text in single quotes (<code>'West'</code>). Examples:
          <code>"Amount" &gt; 100</code> · <code>"Product Name" LIKE 'A%'</code> · <code>"Owner" IS NULL</code> ·
          <code>lower("Status") = 'done' AND "Year" IN (2025, 2026)</code>. Insert a column:
          {#each info.columns as c (c.name)}
            <span class="col-chip">
              <Button variant="secondary" size="sm" onclick={() => insertColumn(c.name)}>{c.name}</Button>
            </span>
          {/each}
        {/if}
      </p>
      {#if info.error}
        <div class="banner-wrap" role="alert">
          <Notice tone="bad">{info.error}</Notice>
        </div>
      {/if}
      <div class="grid-area">
        <div class="grid-wrap">
          <DataGrid
            bind:this={grid}
            table={table.name}
            {sort}
            filter={appliedFilter}
            {version}
            {selectedColumn}
            bind:selectedCell
            onsort={cycleSort}
            onselectcolumn={selectColumn}
            oncolumnmenu={(column, x, y) => {
              selectedCell = null
              selectedColumn = column.name
              menu = { column, x, y }
            }}
            oncellmenu={(row, column, x, y) => (menu = { column, row, x, y })}
            oninfo={(i) => (info = i)}
          />
        </div>
        {#if statsColumn}
          <ColumnStatsPanel
            table={table.name}
            column={statsColumn}
            {version}
            onclose={() => (selectedColumn = null)}
            onparsepeople={(c) => (peopleColumn = c)}
            onstats={(st) => (distinct = st?.distinct ?? null)}
          />
        {/if}
      </div>
    {:else}
      <div class="grid-scroll">
        <table class="schema">
          <thead>
            <tr>
              <th scope="col">Column</th>
              <th scope="col">Data type</th>
              <th scope="col">Kind</th>
              <th scope="col">Source column</th>
              <th scope="col">Format</th>
              <th scope="col">Summarize by</th>
              <th scope="col">Hidden</th>
            </tr>
          </thead>
          <tbody>
            {#each table.columns as c (c.id)}
              <tr class:selected={selected === c.id} class:hidden-row={c.hidden}>
                <td>
                  <Tooltip text={nameTooltip(c.name, c.sourceColumn, c.description)}>
                    <Link size="sm" onclick={() => onselect(c.id)}>{c.name}</Link>
                  </Tooltip>
                </td>
                <td class="mono">{c.dataType}</td>
                <td>{KIND[c.kind] ?? c.kind}</td>
                <td class="mono" class:differs={c.sourceColumn != null && c.sourceColumn !== c.name}>{c.sourceColumn ?? ''}</td>
                <td class="mono">{c.formatString ?? ''}</td>
                <td class="mono">{c.summarizeBy ?? ''}</td>
                <td>{c.hidden ? 'Yes' : ''}</td>
              </tr>
            {/each}
            {#each status?.derivedColumns ?? [] as name (name)}
              <tr class="derived-row">
                <td><strong>{name}</strong></td>
                <td class="mono">string</td>
                <td>Derived (session only)</td>
                <td colspan="4"><Text role="label" shade="muted">Parse people field</Text></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</div>

{#if menu && table}
  <Menu items={menuItems} x={menu.x} y={menu.y} label={`Actions for ${menu.column.name}`} onclose={() => (menu = null)} />
{/if}

{#if peopleColumn && table}
  <PeopleDialog
    table={table.name}
    column={peopleColumn}
    onclose={() => (peopleColumn = null)}
    onadded={(_, column) => {
      peopleColumn = null
      selectedColumn = column
      ondatachanged()
    }}
  />
{/if}

<style>
  .table-view {
    --dc-const-count-min-w: 110px; /* const: largura mínima do indicador de contagem de linhas */
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--dc-surface-panel);
  }

  .banner-wrap {
    padding: var(--dc-space-pad-chip) var(--dc-space-gap-section);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .banner-text {
    display: block;
    overflow-wrap: anywhere;
  }

  .hint {
    display: block;
  }

  .filter-bar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-control) var(--dc-space-gap-section);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    color: var(--dc-text-muted);
  }

  .filter-input {
    flex: 1;
    min-width: 0;
  }

  .count {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    min-width: var(--dc-const-count-min-w);
    justify-content: flex-end;
  }

  .help {
    display: none;
    margin: 0;
    padding: var(--dc-space-pad-control) var(--dc-space-gap-section) var(--dc-space-pad-regular) var(--dc-space-inset-page-margin);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-sunken);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-heading-line);
  }

  .help.open {
    display: block;
  }

  .col-chip {
    display: inline-flex;
    margin: 0 var(--dc-space-gap-tight);
  }

  .grid-area {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .grid-wrap {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .grid-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .schema {
    border-collapse: collapse;
    font-size: var(--dc-type-body-size);
    white-space: nowrap;
  }

  .schema th,
  .schema td {
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-segment);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
  }

  .schema th {
    position: sticky;
    top: 0;
    background: var(--dc-surface-chrome);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .schema tbody tr:hover {
    background: var(--dc-state-hover);
  }

  tr.selected {
    background: var(--dc-state-selected);
  }

  .hidden-row {
    color: var(--dc-text-faint);
  }

  .derived-row {
    background: var(--dc-status-info-bg);
  }

  .mono {
    font-family: var(--dc-type-mono-family);
  }

  .differs {
    color: var(--dc-accent-strong);
  }
</style>
