<script lang="ts">
  import { untrack } from 'svelte'
  import {
    Button,
    DocumentTabs,
    EmptyState,
    Icon,
    IconButton,
    ListRow,
    Tooltip,
    type DocumentTabItem,
    type IconName,
  } from '../../lib/craft'
  import type { ModelDiagramDto, ModelTreeDto, RelationshipDto, TableDto } from '../../lib/bindings'
  import { CARDINALITY, CROSS_FILTER, daxColumnRef, nameTooltip, type SelectedId } from '../../lib/model'
  import { NOT_AVAILABLE } from '../../lib/shell'

  // Model view: the diagram of table cards and relationship lines (cardinality at both ends,
  // cross-filter direction arrows in the middle, inactive dashed). Positions come from the
  // model's diagramLayout.json when it has one, else from a layered auto-layout (fact tables
  // left, the tables they look up to the right). Drag the background to pan, Ctrl/⌘ + wheel to
  // zoom; the layout tabs (All tables + saved layouts) are at the bottom.
  let {
    tree,
    diagram,
    selected,
    onselect,
    zoom,
    onzoom,
    fitToken,
    oncreateRelationship,
  }: {
    tree: ModelTreeDto | null
    diagram: ModelDiagramDto | null
    selected: SelectedId
    onselect: (id: number) => void
    /** Percent (100 = 100%). */
    zoom: number
    onzoom: (percent: number) => void
    /** Bumped by the status bar's "Fit to screen". */
    fitToken: number
    oncreateRelationship?: (fromTable: string, fromColumn: string, toTable: string, toColumn: string) => void
  } = $props()

  const CARD_W = 220
  const HEADER_H = 34
  const ROW_H = 22
  const FOOTER_H = 22
  const MAX_ROWS = 12

  let layoutName = $state<string | null>(null)
  let collapsed = $state<Record<number, boolean>>({})
  let pan = $state({ x: 0, y: 0 })
  let viewport = $state<HTMLDivElement | null>(null)
  let vw = $state(0)
  let vh = $state(0)

  const layouts = $derived(diagram?.diagrams ?? [])
  const layout = $derived(layouts.find((d) => d.name === layoutName) ?? layouts.find((d) => d.name === diagram?.defaultDiagram) ?? layouts[0] ?? null)
  const tables = $derived(tree?.tables ?? [])
  const scale = $derived(zoom / 100)
  const layoutTabItems = $derived<DocumentTabItem[]>(
    layouts.length > 0
      ? layouts.map((d) => ({
          id: d.name,
          label: d.name,
          detail: `Saved layout (diagramLayout.json): ${d.nodes.length} tables`,
        }))
      : [
          {
            id: '__all__',
            label: 'All tables',
            detail: 'Every table, arranged automatically (the model has no diagramLayout.json)',
          },
        ],
  )
  const activeLayoutId = $derived(layouts.length > 0 ? (layout?.name ?? null) : '__all__')

  interface Card {
    table: TableDto
    x: number
    y: number
    w: number
    h: number
    rows: Array<{ id: number; name: string; icon: IconName | null; hidden: boolean; key: boolean; measure: boolean }>
    collapsed: boolean
  }

  /** Columns used by a relationship, per table (lower-cased). */
  const keys = $derived.by(() => {
    const k = new Map<string, Set<string>>()
    for (const r of tree?.relationships ?? []) {
      for (const [t, c] of [[r.fromTable, r.fromColumn], [r.toTable, r.toColumn]]) {
        const set = k.get(t.toLowerCase()) ?? new Set<string>()
        set.add(c.toLowerCase())
        k.set(t.toLowerCase(), set)
      }
    }
    return k
  })

  function rowsOf(t: TableDto): Card['rows'] {
    const k = keys.get(t.name.toLowerCase())
    const cols = t.columns
      .filter((c) => c.kind !== 'rowNumber')
      .map((c) => ({
        id: c.id,
        name: c.name,
        icon: (c.kind === 'calculated' ? 'calcColumn' : c.dataType === 'dateTime' ? 'date' : ['int64', 'double', 'decimal'].includes(c.dataType) ? 'numeric' : null) as IconName | null,
        hidden: c.hidden,
        key: k?.has(c.name.toLowerCase()) ?? false,
        measure: false,
      }))
    const measures = t.measures.map((m) => ({ id: m.id, name: m.name, icon: 'measure' as IconName, hidden: m.hidden, key: false, measure: true }))
    const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true })
    return [...cols.sort(byName), ...measures.sort(byName)]
  }

  /** Layered auto-layout: rank = longest chain of many → one relationships leading to a table. */
  function autoLayout(list: TableDto[]): Map<string, { x: number; y: number }> {
    const rank = new Map<string, number>(list.map((t) => [t.name.toLowerCase(), 0]))
    const edges = (tree?.relationships ?? []).map((r) =>
      r.cardinality === 'oneToMany' ? [r.toTable.toLowerCase(), r.fromTable.toLowerCase()] : [r.fromTable.toLowerCase(), r.toTable.toLowerCase()],
    )
    for (let i = 0; i < list.length; i++) {
      let changed = false
      for (const [from, to] of edges) {
        const next = (rank.get(from) ?? 0) + 1
        if (rank.has(to) && next > (rank.get(to) ?? 0) && next < list.length) {
          rank.set(to, next)
          changed = true
        }
      }
      if (!changed) break
    }
    const linked = new Set(edges.flat())
    const columns = new Map<number, TableDto[]>()
    const loose: TableDto[] = []
    for (const t of list) {
      if (!linked.has(t.name.toLowerCase())) loose.push(t)
      else {
        const r = rank.get(t.name.toLowerCase()) ?? 0
        columns.set(r, [...(columns.get(r) ?? []), t])
      }
    }
    const pos = new Map<string, { x: number; y: number }>()
    const height = (t: TableDto) => HEADER_H + Math.min(MAX_ROWS, rowsOf(t).length) * ROW_H + FOOTER_H
    let maxRank = -1
    for (const [r, ts] of [...columns.entries()].sort((a, b) => a[0] - b[0])) {
      let y = 40
      for (const t of ts) {
        pos.set(t.name, { x: 40 + r * (CARD_W + 140), y })
        y += height(t) + 48
      }
      maxRank = Math.max(maxRank, r)
    }
    const startX = 40 + (maxRank + 1) * (CARD_W + 140)
    loose.forEach((t, i) => {
      const col = i % 3
      const row = Math.floor(i / 3)
      pos.set(t.name, { x: startX + col * (CARD_W + 48), y: 40 + row * (HEADER_H + MAX_ROWS * ROW_H + FOOTER_H + 48) })
    })
    return pos
  }

  const cards = $derived.by((): Card[] => {
    const fromLayout = new Map((layout?.nodes ?? []).map((n) => [n.table.toLowerCase(), n]))
    // The main layout ("All tables") shows every table, placing new ones to the right of the
    // saved ones; other saved layouts show only their tables.
    const isMain = !layout || layout === layouts[0] || layout.name.toLowerCase() === 'all tables'
    const placed = tables.filter((t) => fromLayout.has(t.name.toLowerCase()))
    const unplaced = tables.filter((t) => !fromLayout.has(t.name.toLowerCase()))
    const list = isMain || placed.length === 0 ? tables : placed
    const offsetX = placed.length > 0 ? Math.max(...(layout?.nodes ?? []).map((n) => n.x + Math.max(n.width, CARD_W))) + 80 : 0
    const auto = new Map([...autoLayout(placed.length > 0 ? unplaced : tables)].map(([k, p]) => [k, { x: p.x + offsetX, y: p.y }]))
    return list.map((t) => {
      const node = fromLayout.get(t.name.toLowerCase())
      const rows = rowsOf(t)
      const isCollapsed = collapsed[t.id] ?? node?.collapsed ?? false
      const natural = HEADER_H + Math.min(MAX_ROWS, rows.length) * ROW_H + FOOTER_H
      const p = node ? { x: node.x, y: node.y } : (auto.get(t.name) ?? { x: 40, y: 40 })
      return {
        table: t,
        x: p.x,
        y: p.y,
        w: node && node.width > 80 ? node.width : CARD_W,
        h: isCollapsed ? HEADER_H + FOOTER_H : node && node.height > HEADER_H ? Math.max(node.height, HEADER_H + FOOTER_H) : natural,
        rows,
        collapsed: isCollapsed,
      }
    })
  })

  const byName = $derived(new Map(cards.map((c) => [c.table.name.toLowerCase(), c])))
  const extent = $derived({
    w: Math.max(400, ...cards.map((c) => c.x + c.w + 60)),
    h: Math.max(300, ...cards.map((c) => c.y + c.h + 60)),
  })

  /** y of a column's row in a card (its header when collapsed or scrolled out of the visible rows). */
  function anchorY(card: Card, column: string): number {
    if (card.collapsed) return card.y + HEADER_H / 2
    const i = card.rows.findIndex((r) => !r.measure && r.name.toLowerCase() === column.toLowerCase())
    if (i < 0 || i >= MAX_ROWS) return card.y + HEADER_H / 2
    return card.y + HEADER_H + i * ROW_H + ROW_H / 2
  }

  interface Line {
    r: RelationshipDto
    path: string
    from: { x: number; y: number }
    to: { x: number; y: number }
    mid: { x: number; y: number }
    fromLeft: boolean
    toLeft: boolean
  }

  const lines = $derived.by((): Line[] => {
    const out: Line[] = []
    for (const r of tree?.relationships ?? []) {
      const a = byName.get(r.fromTable.toLowerCase())
      const b = byName.get(r.toTable.toLowerCase())
      if (!a || !b) continue
      const ay = anchorY(a, r.fromColumn)
      const by = anchorY(b, r.toColumn)
      let ax: number, bx: number, fromLeft: boolean, toLeft: boolean
      if (a.x + a.w < b.x) {
        ;[ax, bx, fromLeft, toLeft] = [a.x + a.w, b.x, false, true]
      } else if (b.x + b.w < a.x) {
        ;[ax, bx, fromLeft, toLeft] = [a.x, b.x + b.w, true, false]
      } else {
        ;[ax, bx, fromLeft, toLeft] = [a.x + a.w, b.x + b.w, false, false]
      }
      const midX = fromLeft === toLeft ? Math.max(ax, bx) + 40 : (ax + bx) / 2
      out.push({
        r,
        path: `M ${ax} ${ay} H ${midX} V ${by} H ${bx}`,
        from: { x: ax, y: ay },
        to: { x: bx, y: by },
        mid: { x: midX, y: (ay + by) / 2 },
        fromLeft,
        toLeft,
      })
    }
    return out
  })

  function ends(r: RelationshipDto) {
    const c = CARDINALITY[r.cardinality].short.split(':')
    return { from: c[0] ?? '?', to: c[1] ?? '?' }
  }

  function lineTitle(r: RelationshipDto): string {
    const dir = r.crossFilter === 'both' ? `${r.fromTable} and ${r.toTable} filter each other` : `${r.toTable} filters ${r.fromTable}`
    return `${daxColumnRef(r.fromTable, r.fromColumn)} ${CARDINALITY[r.cardinality].short} ${daxColumnRef(r.toTable, r.toColumn)}\n${CARDINALITY[r.cardinality].long} · ${CROSS_FILTER[r.crossFilter]} (${dir})${r.active ? '' : '\nInactive'}`
  }

  // Panning: drag the background.
  let drag = $state<{ x: number; y: number; px: number; py: number } | null>(null)
  let colDrag = $state<{
    fromTable: string
    fromColumn: string
    startX: number
    startY: number
    curX: number
    curY: number
  } | null>(null)

  function toWorld(clientX: number, clientY: number): { x: number; y: number } {
    const rect = viewport?.getBoundingClientRect()
    if (!rect) return { x: 0, y: 0 }
    return {
      x: (clientX - rect.left - pan.x) / scale,
      y: (clientY - rect.top - pan.y) / scale,
    }
  }

  function startColDrag(event: PointerEvent, tableName: string, colName: string) {
    if (!oncreateRelationship || event.button !== 0) return
    const pt = toWorld(event.clientX, event.clientY)
    colDrag = {
      fromTable: tableName,
      fromColumn: colName,
      startX: pt.x,
      startY: pt.y,
      curX: pt.x,
      curY: pt.y,
    }
  }

  function pointerdown(event: PointerEvent) {
    if ((event.target as Element).closest('.card, .rel-hit') || event.button !== 0) return
    drag = { x: event.clientX, y: event.clientY, px: pan.x, py: pan.y }
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  }
  function pointermove(event: PointerEvent) {
    if (colDrag) {
      const pt = toWorld(event.clientX, event.clientY)
      colDrag = { ...colDrag, curX: pt.x, curY: pt.y }
      return
    }
    if (!drag) return
    pan = { x: drag.px + event.clientX - drag.x, y: drag.py + event.clientY - drag.y }
  }
  function pointerup(event: PointerEvent) {
    if (colDrag) {
      const moved = Math.hypot(colDrag.curX - colDrag.startX, colDrag.curY - colDrag.startY)
      if (moved > 8) {
        const hit = document.elementFromPoint(event.clientX, event.clientY)?.closest('[data-column]') as HTMLElement | null
        const toTable = hit?.dataset.table
        const toColumn = hit?.dataset.column
        if (toTable && toColumn && toTable !== colDrag.fromTable) {
          oncreateRelationship?.(colDrag.fromTable, colDrag.fromColumn, toTable, toColumn)
        }
      }
      colDrag = null
    }
    drag = null
  }

  $effect(() => {
    const el = viewport
    if (!el) return
    const wheel = (event: WheelEvent) => {
      event.preventDefault()
      if (event.ctrlKey || event.metaKey) {
        const factor = event.deltaY < 0 ? 1.1 : 1 / 1.1
        onzoom(Math.max(10, Math.min(400, zoom * factor)))
      } else {
        pan = { x: pan.x - event.deltaX, y: pan.y - event.deltaY }
      }
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })

  function fit() {
    if (vw <= 0 || vh <= 0 || cards.length === 0) return
    const minX = Math.min(...cards.map((c) => c.x)) - 20
    const minY = Math.min(...cards.map((c) => c.y)) - 20
    const w = extent.w - minX
    const h = extent.h - minY
    const s = Math.max(0.1, Math.min(1.5, vw / w, vh / h))
    onzoom(Math.round(s * 100))
    pan = { x: (vw - w * s) / 2 - minX * s, y: (vh - h * s) / 2 - minY * s }
  }

  // Fit on first show, on layout change and on request.
  let fittedFor = ''
  $effect(() => {
    const key = `${layout?.name ?? ''}|${fitToken}|${tables.length}`
    if (vw > 0 && key !== fittedFor) {
      untrack(() => {
        fittedFor = key
        if (layout && fitToken === 0) {
          onzoom(Math.round(layout.zoom))
          pan = { x: 0, y: 0 }
        } else fit()
      })
    }
  })
</script>

<div class="model-view">
  {#if !tree || tree.status.availability !== 'local'}
    <EmptyState
      icon="model"
      title={tree?.status.availability === 'remote' ? 'Remote model — not available offline.' : 'No semantic model loaded.'}
    />
  {:else}
    <div
      class="viewport"
      class:panning={drag !== null}
      bind:this={viewport}
      bind:clientWidth={vw}
      bind:clientHeight={vh}
      onpointerdown={pointerdown}
      onpointermove={pointermove}
      onpointerup={pointerup}
      role="application"
      aria-label="Model diagram"
    >
      <div class="world" style:transform={`translate(${pan.x}px, ${pan.y}px) scale(${scale})`} style:width={`${extent.w}px`} style:height={`${extent.h}px`}>
        <svg class="lines" width={extent.w} height={extent.h} aria-hidden="false">
          {#each lines as l (l.r.id)}
            {@const e = ends(l.r)}
            {@const sel = selected === l.r.id}
            <g class="rel" class:inactive={!l.r.active} class:selected={sel}>
              <path class="rel-line" d={l.path} />
              <path
                class="rel-hit"
                d={l.path}
                role="button"
                tabindex="0"
                aria-label={lineTitle(l.r)}
                onclick={() => onselect(l.r.id)}
                onkeydown={(ev) => (ev.key === 'Enter' || ev.key === ' ') && onselect(l.r.id)}
              >
                <title>{lineTitle(l.r)}</title>
              </path>
              <text class="end" x={l.from.x + (l.fromLeft ? -12 : 8)} y={l.from.y - 5}>{e.from}</text>
              <text class="end" x={l.to.x + (l.toLeft ? -12 : 8)} y={l.to.y - 5}>{e.to}</text>
              <g transform={`translate(${l.mid.x} ${l.mid.y})`} class="arrows">
                <rect x="-9" y="-12" width="18" height="24" />
                {#if l.r.crossFilter === 'both'}
                  <path d="M -4 -3 L 0 -8 L 4 -3 M -4 3 L 0 8 L 4 3" />
                {:else}
                  <path d={l.from.y > l.to.y ? 'M -4 -1 L 0 4 L 4 -1' : 'M -4 1 L 0 -4 L 4 1'} transform={l.from.y > l.to.y ? 'translate(0 2)' : 'translate(0 -2)'} />
                {/if}
              </g>
            </g>
          {/each}
          {#if colDrag && Math.hypot(colDrag.curX - colDrag.startX, colDrag.curY - colDrag.startY) > 8}
            <line
              class="rel-line preview"
              x1={colDrag.startX}
              y1={colDrag.startY}
              x2={colDrag.curX}
              y2={colDrag.curY}
            />
          {/if}
        </svg>
        {#each cards as c (c.table.id)}
          <div class="card" class:selected={selected === c.table.id} class:hidden-table={c.table.hidden} style:left={`${c.x}px`} style:top={`${c.y}px`} style:width={`${c.w}px`} style:height={`${c.h}px`}>
            <div class="card-header">
              <Tooltip text={nameTooltip(c.table.name, null, c.table.description)}>
                <Button variant="subtle" onclick={() => onselect(c.table.id)}>
                  <Icon name={c.table.kind === 'calculatedTable' ? 'calcTable' : c.table.kind === 'remote' ? 'remote' : 'table'} size="md" />
                  <span class="name">{c.table.name}</span>
                  {#if c.table.hidden}
                    <Icon name="hidden" size="sm" title="Hidden" />
                  {:else}
                    <Icon name="eye" size="sm" />
                  {/if}
                </Button>
              </Tooltip>
            </div>
            {#if !c.collapsed}
              <ul class="fields">
                {#each c.rows as row (row.id)}
                  <li
                    data-table={!row.measure ? c.table.name : undefined}
                    data-column={!row.measure ? row.name : undefined}
                    onpointerdown={(ev) => !row.measure && startColDrag(ev, c.table.name, row.name)}
                  >
                    <Tooltip text={row.name} placement="right">
                      <ListRow
                        selected={selected === row.id}
                        icon={row.key ? 'key' : (row.icon ?? undefined)}
                        onclick={() => onselect(row.id)}
                      >
                        <span class:hidden-row={row.hidden}>{row.name}</span>
                        {#snippet trailing()}
                          {#if row.hidden}<Icon name="hidden" size="sm" />{/if}
                        {/snippet}
                      </ListRow>
                    </Tooltip>
                  </li>
                {/each}
              </ul>
            {/if}
            <div class="collapse-wrap">
              <Button variant="subtle" size="sm" onclick={() => (collapsed[c.table.id] = !c.collapsed)}>
                <span>{c.collapsed ? 'Expand' : 'Collapse'}</span>
                <Icon name={c.collapsed ? 'chevronDown' : 'chevronUp'} size="sm" />
              </Button>
            </div>
          </div>
        {/each}
      </div>
    </div>
    <DocumentTabs
      items={layoutTabItems}
      activeId={activeLayoutId}
      ariaLabel="Layouts"
      onselect={(id) => {
        if (layouts.length > 0) layoutName = String(id)
      }}
    >
      {#snippet trailing()}
        <Tooltip text={`New layout — ${NOT_AVAILABLE}`} placement="top">
          <IconButton icon="add" label="New layout" size="sm" iconSize="md" disabled />
        </Tooltip>
      {/snippet}
    </DocumentTabs>
  {/if}
</div>

<style>
  .model-view {
    --dc-const-grid-dot: 1px; /* const: tamanho do ponto da grade do diagrama */
    --dc-const-grid-step: 16px; /* const: espaçamento da grade pontilhada */
    --dc-const-card-header-h: 34px; /* const: altura fixa do cabeçalho de cartão (sincronizada com HEADER_H) */
    --dc-const-card-row-h: 22px; /* const: altura fixa da linha do cartão (sincronizada com ROW_H) */
    --dc-const-card-footer-h: 22px; /* const: altura fixa do rodapé do cartão (sincronizada com FOOTER_H) */
    --dc-const-rel-hit-w: 12; /* const: largura da zona de clique invisível na linha de relação */
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--dc-surface-canvas);
  }

  .viewport {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    background-color: var(--dc-surface-raised);
    background-image: radial-gradient(var(--dc-overlay-grid) var(--dc-const-grid-dot), transparent var(--dc-const-grid-dot));
    background-size: var(--dc-const-grid-step) var(--dc-const-grid-step);
    cursor: grab;
    touch-action: none;
  }

  .viewport.panning {
    cursor: grabbing;
  }

  .world {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
  }

  .lines {
    position: absolute;
    top: 0;
    left: 0;
    overflow: visible;
  }

  .rel-line {
    fill: none;
    stroke: var(--dc-line-mark);
    stroke-width: var(--dc-stroke-medium);
  }

  .rel.inactive .rel-line {
    stroke-dasharray: var(--dc-stroke-dash) var(--dc-stroke-dash-gap);
  }

  .rel.selected .rel-line {
    stroke: var(--dc-accent-strong);
    stroke-width: var(--dc-stroke-thick);
  }

  .rel-hit {
    fill: none;
    stroke: transparent;
    stroke-width: var(--dc-const-rel-hit-w);
    cursor: pointer;
    pointer-events: stroke;
  }

  .rel-hit:focus-visible {
    outline: none;
    stroke: var(--dc-accent-soft);
  }

  .end {
    fill: var(--dc-text-normal);
    font-size: var(--dc-type-body-size);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .arrows rect {
    fill: var(--dc-surface-raised);
    stroke: var(--dc-line-mark);
    rx: var(--dc-radius-sm);
  }

  .arrows path {
    fill: none;
    stroke: var(--dc-text-normal);
    stroke-width: var(--dc-stroke-medium);
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .card {
    position: absolute;
    display: flex;
    flex-direction: column;
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-surface);
    background: var(--dc-surface-panel);
    box-shadow: var(--dc-shadow-popup);
    cursor: default;
  }

  .card.selected {
    border-color: var(--dc-accent-border);
    outline: var(--dc-stroke-thin) solid var(--dc-accent-border);
    box-shadow: var(--dc-shadow-popup);
  }

  .hidden-table {
    opacity: 0.75;
  }

  .card-header {
    flex: none;
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .card-header :global(.dc-tooltip-trigger) {
    display: block;
    width: 100%;
  }

  .card-header :global(.dc-button) {
    width: 100%;
    height: var(--dc-const-card-header-h);
    justify-content: flex-start;
    gap: var(--dc-space-gap-stack);
    padding: 0 var(--dc-space-pad-segment);
    border-radius: var(--dc-radius-surface) var(--dc-radius-surface) 0 0;
    color: var(--dc-text-normal);
    font-weight: var(--dc-type-body-strong-weight);
    text-align: left;
  }

  .card-header :global(.dc-button svg:last-child) {
    color: var(--dc-text-muted);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .fields {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  .fields :global(.dc-tooltip-trigger) {
    display: block;
    width: 100%;
  }

  .fields :global(.dc-list-row) {
    height: var(--dc-const-card-row-h);
    min-height: var(--dc-const-card-row-h);
    padding: 0 var(--dc-space-pad-segment);
    border-radius: 0;
  }

  .hidden-row {
    color: var(--dc-text-faint);
  }

  .collapse-wrap {
    flex: none;
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .collapse-wrap :global(.dc-button) {
    width: 100%;
    height: var(--dc-const-card-footer-h);
    justify-content: flex-start;
    gap: var(--dc-space-gap-tight);
    padding: 0 var(--dc-space-pad-segment);
    border-radius: 0 0 var(--dc-radius-surface) var(--dc-radius-surface);
    color: var(--dc-accent-strong);
    font-size: var(--dc-type-caption-size);
  }
</style>
