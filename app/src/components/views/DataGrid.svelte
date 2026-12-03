<script module lang="ts">
  import type { GridColumn } from '../../lib/backend'

  /** What the grid knows about the current query, reported to the parent. */
  export interface GridInfo {
    columns: GridColumn[]
    totalRows: number
    loading: boolean
    error: string | null
  }
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Badge, Icon, IconButton, SIZES, Tooltip, resolved } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { Cell, Sort } from '../../lib/backend'
  import { columnTooltip } from '../../lib/data'

  // Virtualized grid: only the visible rows are in the DOM, and rows arrive from the backend in
  // pages of PAGE_SIZE (sorted and filtered there). Very tall tables scale the scrollbar so the
  // spacer stays under browser height limits.
  let {
    table,
    sort,
    filter,
    version,
    selectedColumn,
    selectedCell = $bindable(null),
    onsort,
    onselectcolumn,
    oncolumnmenu,
    oncellmenu,
    oninfo,
  }: {
    table: string
    sort: Sort | null
    /** Applied SQL filter expression ('' = none). */
    filter: string
    /** Bumped when the table's data changes (refresh, CSV load, derived column). */
    version: number
    selectedColumn: string | null
    selectedCell?: { row: number; col: string } | null
    onsort: (column: string) => void
    onselectcolumn: (column: GridColumn) => void
    oncolumnmenu: (column: GridColumn, x: number, y: number) => void
    oncellmenu?: (row: number, column: GridColumn, x: number, y: number) => void
    oninfo: (info: GridInfo) => void
  } = $props()

  const ROW_HEIGHT = $derived(SIZES[resolved.density].size.control.md)
  const HEADER_HEIGHT = $derived(SIZES[resolved.density].size.control.md)
  const PAGE_SIZE = 200
  const MAX_CACHED_PAGES = 30
  const MAX_SCROLL_PX = 8_000_000

  let scroller = $state<HTMLDivElement | null>(null)
  let scrollTop = $state(0)
  let viewportHeight = $state(0)
  let columns = $state.raw<GridColumn[]>([])
  let total = $state(0)
  let pages = $state.raw(new Map<number, Cell[][]>())
  let inflight = $state(0)
  let error = $state<string | null>(null)
  /** Bumped on every reset; responses of an older epoch are dropped. */
  let epoch = $state(0)
  let widths = $state<Record<string, number>>({})

  let requested = new Set<number>()
  /** End of the last column resize: the click that ends a drag must not sort. */
  let resizedAt = 0
  let lastTable = ''
  let lastQuery = ''
  let prevRowHeight = untrack(() => ROW_HEIGHT)

  const query = $derived(JSON.stringify([table, sort?.column ?? null, sort?.ascending ?? null, filter]))
  const bodyHeight = $derived(Math.max(0, viewportHeight - HEADER_HEIGHT))
  const fullHeight = $derived(total * ROW_HEIGHT)
  const contentHeight = $derived(Math.min(fullHeight, MAX_SCROLL_PX))
  const virtualTop = $derived(
    fullHeight > MAX_SCROLL_PX
      ? (scrollTop * Math.max(0, fullHeight - bodyHeight)) / Math.max(1, contentHeight - bodyHeight)
      : scrollTop,
  )
  const firstRow = $derived(Math.max(0, Math.min(total - 1, Math.floor(virtualTop / ROW_HEIGHT))))
  const lastRow = $derived(Math.min(total, firstRow + Math.ceil(bodyHeight / ROW_HEIGHT) + 2))
  const windowTop = $derived(scrollTop - (virtualTop - firstRow * ROW_HEIGHT))
  const visibleRows = $derived(Array.from({ length: Math.max(0, lastRow - firstRow) }, (_, i) => firstRow + i))
  const rowNumberWidth = $derived(Math.max(44, String(total).length * 8 + 18))
  const totalWidth = $derived(rowNumberWidth + columns.reduce((sum, c) => sum + widthOf(c), 0))

  function widthOf(c: GridColumn): number {
    const min = c.dataType === 'dateTime' ? 150 : c.numeric ? 90 : 110
    const badge = c.kind === 'calculated' || c.kind === 'derived' ? 22 : 0
    return widths[c.name] ?? Math.min(300, Math.max(min, Math.round(c.name.length * 7.5) + 48 + badge))
  }

  function rowAt(row: number): Cell[] | undefined {
    return pages.get(Math.floor(row / PAGE_SIZE))?.[row % PAGE_SIZE]
  }

  // Keep the visible row aligned when UI density changes ROW_HEIGHT / HEADER_HEIGHT.
  $effect(() => {
    const nextH = ROW_HEIGHT
    if (nextH !== prevRowHeight) {
      const prevH = prevRowHeight
      prevRowHeight = nextH
      untrack(() => {
        if (scroller && scrollTop > 0 && prevH > 0) {
          const ratio = nextH / prevH
          const nextMax = Math.max(0, Math.min(total * nextH, MAX_SCROLL_PX) - Math.max(0, viewportHeight - nextH))
          const nextScroll = Math.min(nextMax, Math.round(scrollTop * ratio))
          scroller.scrollTop = nextScroll
          scrollTop = nextScroll
        }
      })
    }
  })

  // Reset the cache when the query or the data changes; a new table/sort/filter also scrolls to
  // the top, a data change keeps the position.
  $effect(() => {
    const q = query
    void version
    untrack(() => {
      const queryChanged = q !== lastQuery
      if (table !== lastTable) {
        columns = []
        total = 0
      }
      lastTable = table
      lastQuery = q
      requested = new Set()
      pages = new Map()
      error = null
      epoch += 1
      if (queryChanged) {
        selectedCell = null
        if (scroller) {
          scroller.scrollTop = 0
          scrollTop = 0
        }
      }
    })
  })

  // Fetch the pages covering the visible rows (page 0 first: it brings the row count).
  $effect(() => {
    const e = epoch
    if (!table) return
    const from = Math.floor(firstRow / PAGE_SIZE)
    const to = total === 0 ? 0 : Math.floor(Math.max(firstRow, lastRow - 1) / PAGE_SIZE)
    untrack(() => {
      for (let p = from; p <= to; p++) void fetchPage(p, e)
    })
  })

  $effect(() => {
    const info: GridInfo = { columns, totalRows: total, loading: inflight > 0, error }
    untrack(() => oninfo(info))
  })

  async function fetchPage(page: number, e: number) {
    if (pages.has(page) || requested.has(page)) return
    requested.add(page)
    inflight += 1
    try {
      const result = await backend.tablePage(table, page * PAGE_SIZE, PAGE_SIZE, sort, filter.trim() || null)
      if (e !== epoch) return
      if (!result.ok) {
        requested.delete(page)
        error = result.error
        return
      }
      const value = result.value
      if (value.columns.length !== columns.length || value.columns.some((c, i) => c.name !== columns[i]?.name || c.kind !== columns[i]?.kind)) {
        columns = value.columns
      }
      total = value.totalRows
      error = null
      const next = new Map(pages)
      next.set(page, value.rows)
      // Evict the pages farthest from the visible one.
      const current = Math.floor(firstRow / PAGE_SIZE)
      const byDistance = [...next.keys()].sort((a, b) => Math.abs(b - current) - Math.abs(a - current))
      for (const p of byDistance.slice(0, Math.max(0, next.size - MAX_CACHED_PAGES))) {
        next.delete(p)
        requested.delete(p)
      }
      pages = next
    } finally {
      inflight -= 1
    }
  }

  function onscroll() {
    if (scroller) scrollTop = scroller.scrollTop
  }

  function startResize(event: PointerEvent, c: GridColumn) {
    event.preventDefault()
    event.stopPropagation()
    const handle = event.currentTarget as HTMLElement
    handle.setPointerCapture(event.pointerId)
    const startX = event.clientX
    const start = widthOf(c)
    const move = (e: PointerEvent) => {
      widths = { ...widths, [c.name]: Math.max(48, Math.round(start + e.clientX - startX)) }
    }
    const up = () => {
      resizedAt = performance.now()
      handle.removeEventListener('pointermove', move)
      handle.removeEventListener('pointerup', up)
    }
    handle.addEventListener('pointermove', move)
    handle.addEventListener('pointerup', up)
  }

  function headerKey(event: KeyboardEvent, c: GridColumn) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      selectedCell = null
      onsort(c.name)
    } else if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault()
      const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
      oncolumnmenu(c, r.left, r.bottom)
    }
  }

  function selectCell(row: number, c: GridColumn) {
    selectedCell = { row, col: c.name }
    onselectcolumn(c)
  }

  async function moveCell(nextRow: number, nextColIdx: number) {
    const col = columns[nextColIdx]
    if (!col || total <= 0) return
    const clampedRow = Math.max(0, Math.min(total - 1, nextRow))
    selectCell(clampedRow, col)
    if (scroller) {
      const top = clampedRow * ROW_HEIGHT
      const viewTop = scroller.scrollTop
      const viewBot = viewTop + bodyHeight
      if (top < viewTop) scroller.scrollTop = top
      else if (top + ROW_HEIGHT > viewBot) scroller.scrollTop = top + ROW_HEIGHT - bodyHeight
    }
    await tick()
    const target = scroller?.querySelector<HTMLElement>(`.td[data-row="${clampedRow}"][data-col-idx="${nextColIdx}"]`)
    target?.focus()
  }

  function cellKey(event: KeyboardEvent, row: number, colIdx: number, c: GridColumn) {
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      void moveCell(row + 1, colIdx)
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      void moveCell(row - 1, colIdx)
    } else if (event.key === 'ArrowRight') {
      event.preventDefault()
      void moveCell(row, Math.min(columns.length - 1, colIdx + 1))
    } else if (event.key === 'ArrowLeft') {
      event.preventDefault()
      void moveCell(row, Math.max(0, colIdx - 1))
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      selectCell(row, c)
    } else if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault()
      selectCell(row, c)
      const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
      oncellmenu?.(row, c, rect.left, rect.bottom)
    }
  }

  /** Copies the selected cell (or column when selected by header/Data pane) as plain text / TSV. */
  export async function copySelection(): Promise<{ text: string; label: string } | null> {
    if (selectedCell) {
      const colIdx = columns.findIndex((c) => c.name === selectedCell?.col)
      if (colIdx < 0) return null
      let row = rowAt(selectedCell.row)
      if (!row) {
        const pageResult = await backend.tablePage(table, selectedCell.row, 1, sort, filter.trim() || null)
        if (!pageResult.ok) return null
        row = pageResult.value.rows[0]
      }
      const cell = row?.[colIdx]
      const text = !cell || cell.isBlank ? '' : cell.text
      return { text, label: `cell ${selectedCell.col} (row ${selectedCell.row + 1})` }
    }
    if (selectedColumn) {
      return copyColumn(selectedColumn)
    }
    return null
  }

  /** Copies a column's header and values as newline-separated text. */
  export async function copyColumn(colName: string): Promise<{ text: string; label: string } | null> {
    const colIdx = columns.findIndex((c) => c.name === colName)
    if (colIdx < 0) return null
    if (total === 0) return { text: colName, label: `column '${colName}'` }
    const limit = Math.min(total, 10_000)
    const result = await backend.tablePage(table, 0, limit, sort, filter.trim() || null)
    if (!result.ok) return null
    const values = result.value.rows.map((r) => (r[colIdx]?.isBlank ? '' : (r[colIdx]?.text ?? '')))
    const suffix = total > limit ? ` (first ${limit.toLocaleString()} rows)` : ''
    return { text: [colName, ...values].join('\n'), label: `column '${colName}'${suffix}` }
  }
</script>

<div class="scroller" bind:this={scroller} bind:clientHeight={viewportHeight} {onscroll} role="grid" aria-rowcount={total} aria-colcount={columns.length}>
  <div class="header" style:width={`${totalWidth}px`} style:height={`${HEADER_HEIGHT}px`} role="row">
    <div class="corner rownum" style:width={`${rowNumberWidth}px`} role="columnheader">#</div>
    {#each columns as c (c.name)}
      {@const sorted = sort?.column === c.name ? (sort.ascending ? 'ascending' : 'descending') : 'none'}
      <div
        class="th"
        class:num={c.numeric}
        class:derived={c.kind === 'derived'}
        class:hidden-col={c.hidden}
        class:selected-col={selectedColumn === c.name}
        style:width={`${widthOf(c)}px`}
        role="columnheader"
        aria-sort={sorted}
        tabindex="0"
        onclick={() => {
          if (performance.now() - resizedAt > 250) {
            selectedCell = null
            onsort(c.name)
          }
        }}
        onkeydown={(e) => headerKey(e, c)}
        oncontextmenu={(e) => {
          e.preventDefault()
          oncolumnmenu(c, e.clientX, e.clientY)
        }}
      >
        <Tooltip text={columnTooltip(c)}>
          <span class="th-name">{c.name}</span>
        </Tooltip>
        {#if c.kind === 'calculated'}
          <Tooltip text="Calculated column (DAX)">
            <Badge size="sm">fx</Badge>
          </Tooltip>
        {/if}
        {#if c.kind === 'derived'}
          <Tooltip text="Derived column (session only)">
            <Badge tone="info" size="sm">⇢</Badge>
          </Tooltip>
        {/if}
        {#if sorted !== 'none'}<Icon name={sorted === 'ascending' ? 'sortAsc' : 'sortDesc'} size="sm" />{/if}
        <span class="menu-btn">
          <Tooltip text="Column actions">
            <IconButton
              icon="chevronDown"
              label={`Actions for ${c.name}`}
              size="sm"
              iconSize="sm"
              onclick={(e) => {
                e.stopPropagation()
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
                oncolumnmenu(c, r.left, r.bottom)
              }}
            />
          </Tooltip>
        </span>
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="resize" aria-hidden="true" title="Drag to resize" onpointerdown={(e) => startResize(e, c)}></span>
      </div>
    {/each}
  </div>
  <div class="body" style:height={`${contentHeight}px`} style:width={`${totalWidth}px`}>
    <div class="window" style:transform={`translateY(${windowTop}px)`}>
      {#each visibleRows as r (r)}
        {@const row = rowAt(r)}
        <div class="row" class:odd={r % 2 === 1} style:height={`${ROW_HEIGHT}px`} role="row" aria-rowindex={r + 1}>
          <div class="rownum" style:width={`${rowNumberWidth}px`}>{(r + 1).toLocaleString()}</div>
          {#each columns as c, i (c.name)}
            {@const cell = row?.[i]}
            {@const isCellSelected = selectedCell?.row === r && selectedCell?.col === c.name}
            <div
              class="td"
              class:num={c.numeric}
              class:blank={cell?.isBlank}
              class:pending={!row}
              class:selected-col={selectedColumn === c.name}
              class:selected-cell={isCellSelected}
              style:width={`${widthOf(c)}px`}
              role="gridcell"
              aria-selected={isCellSelected ? 'true' : undefined}
              tabindex={isCellSelected || (!selectedCell && r === firstRow && i === 0) ? 0 : -1}
              data-row={r}
              data-col-idx={i}
              onclick={(e) => {
                selectCell(r, c)
                ;(e.currentTarget as HTMLElement).focus()
              }}
              onkeydown={(e) => cellKey(e, r, i, c)}
              oncontextmenu={(e) => {
                e.preventDefault()
                selectCell(r, c)
                oncellmenu?.(r, c, e.clientX, e.clientY)
              }}
            >
              {#if cell}
                {#if !cell.isBlank && cell.text.length > 24}
                  <Tooltip text={cell.text}>
                    <span class="td-text">{cell.text}</span>
                  </Tooltip>
                {:else}
                  <span class="td-text">{cell.isBlank ? '(Blank)' : cell.text}</span>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .scroller {
    --dc-const-resize-w: 6px; /* const: largura da zona de redimensionamento de coluna */
    --dc-const-resize-offset: -3px; /* const: deslocamento da zona de redimensionamento sobre a borda */
    --dc-const-focus-inset: -1px; /* const: deslocamento interno do contorno de foco no cabeçalho */
    --dc-const-cell-focus-inset: -2px; /* const: deslocamento interno do contorno de foco da célula */
    position: relative;
    height: 100%;
    overflow: auto;
    font-size: var(--dc-type-body-size);
    background: var(--dc-surface-panel);
  }

  .header {
    position: sticky;
    top: 0;
    z-index: var(--dc-layer-overlay);
    display: flex;
    background: var(--dc-surface-chrome);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
  }

  .th,
  .corner {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: 0 var(--dc-space-pad-control) 0 var(--dc-space-pad-regular);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    font-weight: var(--dc-type-body-strong-weight);
    white-space: nowrap;
    user-select: none;
  }

  .th {
    cursor: pointer;
  }

  .th:hover {
    background: var(--dc-state-hover);
  }

  .th:focus-visible {
    outline: var(--dc-stroke-thin) solid var(--dc-line-focus);
    outline-offset: var(--dc-const-focus-inset);
  }

  .th.num {
    justify-content: flex-end;
  }

  .th :global(.dc-tooltip-trigger) {
    min-width: 0;
    overflow: hidden;
  }

  .th-name {
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .th.num :global(.dc-tooltip-trigger) {
    order: 1;
  }

  .th.num .menu-btn {
    order: -1;
    margin-left: 0;
    margin-right: auto;
  }

  .th.hidden-col .th-name {
    color: var(--dc-text-faint);
  }

  .th.derived {
    background: var(--dc-status-info-bg);
  }

  .th.selected-col {
    background: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .th.selected-col .menu-btn {
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
    color: var(--dc-text-normal);
  }

  .menu-btn {
    display: inline-flex;
    flex: none;
    margin-left: auto;
  }

  .resize {
    position: absolute;
    top: 0;
    right: var(--dc-const-resize-offset);
    z-index: var(--dc-layer-sticky);
    width: var(--dc-const-resize-w);
    height: 100%;
    cursor: col-resize;
  }

  .rownum {
    position: sticky;
    left: 0;
    z-index: var(--dc-layer-sticky);
    flex: none;
    padding: 0 var(--dc-space-pad-control);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    background: var(--dc-surface-chrome);
    color: var(--dc-text-faint);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .corner {
    z-index: var(--dc-layer-overlay);
    justify-content: flex-end;
    color: var(--dc-text-faint);
  }

  .body {
    position: relative;
    overflow: clip;
  }

  .window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    will-change: transform;
  }

  .row {
    display: flex;
    align-items: stretch;
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .row.odd {
    background: var(--dc-state-stripe);
  }

  .row:hover {
    background: var(--dc-state-hover);
  }

  .row .rownum {
    display: flex;
    align-items: center;
    justify-content: flex-end;
  }

  .td {
    flex: none;
    padding: 0 var(--dc-space-pad-regular);
    overflow: hidden;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    line-height: var(--dc-size-control-md);
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: default;
  }

  .td :global(.dc-tooltip-trigger),
  .td-text {
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .td.num {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .td.blank {
    color: var(--dc-text-faint);
    font-style: italic;
    background: var(--dc-state-stripe);
  }

  .td.selected-col {
    background: var(--dc-state-selected);
  }

  .td.selected-cell {
    background: var(--dc-accent-soft);
    color: var(--dc-accent-on-soft);
    outline: var(--dc-stroke-thin) solid var(--dc-accent-border);
    outline-offset: var(--dc-const-focus-inset);
  }

  .td:focus-visible {
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: var(--dc-const-cell-focus-inset);
  }

  .td.pending {
    background-image: linear-gradient(90deg, transparent var(--dc-space-pad-regular), var(--dc-surface-chrome) var(--dc-space-pad-regular), var(--dc-surface-chrome) 60%, transparent 60%);
    background-repeat: no-repeat;
    background-position: center;
    background-size: 100% var(--dc-space-pad-regular);
  }
</style>
