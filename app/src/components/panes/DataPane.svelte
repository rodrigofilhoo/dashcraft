<script module lang="ts">
  import type { TableDto } from '../../lib/bindings'
  import type { TreeField } from '../../lib/model'

  /** What a Data pane context menu is about. */
  export type DataTarget = { kind: 'table'; table: TableDto } | { kind: 'field'; table: TableDto; field: TreeField }

  /** MIME type for dragging fields from DataPane to VisualizationsPane wells or ReportCanvas. */
  export const FIELD_DRAG_MIME = 'application/x-dashcraft-field'

  /** Typed drag payload for fields dragged from the Data pane. */
  export interface DragFieldPayload {
    table: string
    name: string
    kind: 'column' | 'measure'
    dataType?: string
    dataCategory?: string | null
  }

  /** Key of a field for `used`: lower-cased `table`, NUL, `field`. */
  export function fieldKey(table: string, field: string): string {
    return `${table.toLowerCase()}\u0000${field.toLowerCase()}`
  }
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { Badge, EmptyState, Icon, IconButton, Menu, Notice, SearchField, Text, Tooltip, TreeRow, type IconName } from '../../lib/craft'
  import type { ModelTreeDto, TableStatus } from '../../lib/backend'
  import { compactCount, dataTypeLabel, tableState, tableTooltip } from '../../lib/data'
  import { nameTooltip, treeTables, type SelectedId } from '../../lib/model'
  import type { MenuItem } from '../../lib/shell'

  // Data pane (Desktop's field list): search, tables with their measures, columns and
  // hierarchies sorted by name, Desktop field icons (Σ numeric, calculator measure, fx
  // calculated column, calendar date, globe geography, hierarchy), hidden objects greyed (shown
  // with "View hidden"), the fields of the selected visual checked, table data chips, and
  // context menus (refresh, CSV, quick queries).
  let {
    tree,
    selected,
    onselect,
    statuses = [],
    used = null,
    values = null,
    current = null,
    contextItems,
    initialShowHidden = false,
    canEdit = false,
    ontogglefield,
  }: {
    tree: ModelTreeDto | null
    selected: SelectedId
    onselect: (id: number) => void
    statuses?: TableStatus[]
    /** Fields of the selected visual (Report view): shown with a checked box. `null`: no boxes. */
    used?: Set<string> | null
    /** Measure ID → evaluated value, for tooltips. */
    values?: Map<number, string> | null
    /** Table shown in Table view (highlighted). */
    current?: string | null
    contextItems?: (target: DataTarget) => MenuItem[]
    /** Start with hidden objects shown (Model view), as Desktop does. */
    initialShowHidden?: boolean
    /** Enables dragging fields and toggling checkboxes to bind/unbind fields. */
    canEdit?: boolean
    /** Checkbox toggled on a column or measure in Report view. */
    ontogglefield?: (payload: DragFieldPayload, currentlyUsed: boolean) => void
  } = $props()

  const statusByName = $derived(new Map(statuses.map((s) => [s.name, s])))

  let filter = $state('')
  let showHidden = $state(untrack(() => initialShowHidden))
  let expanded = $state<Record<number, boolean>>({})
  let menu = $state<{ items: MenuItem[]; x: number; y: number } | null>(null)

  const rows = $derived(tree ? treeTables(tree, filter, showHidden) : [])
  const searching = $derived(filter.trim() !== '')
  const startExpanded = $derived((tree?.tables.length ?? 0) <= 4)
  const hiddenCount = $derived(
    tree ? tree.tables.reduce((n, t) => n + (t.hidden ? 1 : 0) + t.columns.filter((c) => c.hidden && c.kind !== 'rowNumber').length + t.measures.filter((m) => m.hidden).length, 0) : 0,
  )

  function isOpen(table: TableDto): boolean {
    return searching || (expanded[table.id] ?? startExpanded)
  }

  function toggle(table: TableDto) {
    expanded[table.id] = !isOpen(table)
  }

  function setAll(open: boolean) {
    if (!tree) return
    expanded = Object.fromEntries(tree.tables.map((t) => [t.id, open]))
  }

  function tableIcon(table: TableDto): IconName {
    if (table.kind === 'calculatedTable') return 'calcTable'
    if (table.kind === 'remote') return 'remote'
    return 'table'
  }

  const GEO = new Set(['address', 'city', 'continent', 'country', 'county', 'latitude', 'longitude', 'place', 'postalcode', 'stateorprovince'])
  const NUMERIC = new Set(['int64', 'double', 'decimal'])

  function fieldIcon(f: TreeField): IconName | null {
    if (f.kind === 'measure') return 'measure'
    if (f.kind === 'hierarchy') return 'hierarchy'
    const c = f.item
    if (c.kind === 'calculated') return 'calcColumn'
    if (c.dataCategory && GEO.has(c.dataCategory.toLowerCase())) return 'geo'
    if (c.dataType === 'dateTime') return 'date'
    if (NUMERIC.has(c.dataType) && c.summarizeBy?.toLowerCase() !== 'none') return 'numeric'
    return null
  }

  function fieldTooltip(f: TreeField): string {
    switch (f.kind) {
      case 'measure': {
        const value = values?.get(f.item.id)
        return nameTooltip(
          f.item.name,
          null,
          'Measure (DAX)',
          value !== undefined ? `Value: ${value || '(Blank)'}` : null,
          f.item.formatString ? `Format: ${f.item.formatString}` : null,
          f.item.description,
        )
      }
      case 'hierarchy':
        return nameTooltip(f.item.name, null, `Hierarchy: ${f.item.levels.join(' › ')}`)
      case 'column':
        return nameTooltip(
          f.item.name,
          f.item.sourceColumn,
          `${f.item.kind === 'calculated' ? 'Calculated column (DAX)' : 'Column'} · ${dataTypeLabel(f.item.dataType)}`,
          f.item.description,
        )
    }
  }

  function openMenu(event: MouseEvent, target: DataTarget) {
    if (!contextItems) return
    event.preventDefault()
    const items = contextItems(target)
    if (items.length > 0) menu = { items, x: event.clientX, y: event.clientY }
  }

  function buildDragPayload(table: TableDto, f: TreeField): DragFieldPayload | null {
    if (f.kind === 'measure') {
      return { table: table.name, name: f.item.name, kind: 'measure' }
    }
    if (f.kind === 'column') {
      return {
        table: table.name,
        name: f.item.name,
        kind: 'column',
        dataType: f.item.dataType,
        dataCategory: f.item.dataCategory ?? null,
      }
    }
    return null
  }

  function handleDragStart(event: DragEvent, table: TableDto, f: TreeField) {
    if (!canEdit || !event.dataTransfer) return
    const payload = buildDragPayload(table, f)
    if (!payload) return
    event.dataTransfer.setData(FIELD_DRAG_MIME, JSON.stringify(payload))
    event.dataTransfer.setData('text/plain', `${payload.table}[${payload.name}]`)
    event.dataTransfer.effectAllowed = 'copy'
  }

  function moreMenu(event: MouseEvent) {
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
    menu = {
      x: r.left,
      y: r.bottom + 2,
      items: [
        { label: 'View hidden', checked: showHidden, title: `${hiddenCount} hidden object(s)`, onclick: () => (showHidden = !showHidden) },
        { separator: true, label: '' },
        { label: 'Expand all', icon: 'chevronDown', onclick: () => setAll(true) },
        { label: 'Collapse all', icon: 'chevron', onclick: () => setAll(false) },
      ],
    }
  }
</script>

<div class="data-pane">
  <div class="search-row">
    <div class="search-wrap">
      <SearchField size="sm" placeholder="Search" bind:value={filter} ariaLabel="Search tables and fields" />
    </div>
    <Tooltip text="More options (View hidden, expand / collapse)" placement="left">
      <IconButton icon="more" label="More options" size="sm" onclick={moreMenu} />
    </Tooltip>
  </div>

  <div class="tree-scroll">
    {#if !tree}
      <EmptyState title="Open a file to see its tables, columns and measures." />
    {:else if tree.status.availability === 'remote'}
      <Tooltip text={tree.status.description ?? ''} disabled={!tree.status.description} placement="left">
        <div class="notice-wrap">
          <Notice tone="warn" icon="remote">
            <strong>Remote model</strong> — not available offline. The report is bound to a semantic model in the Power BI service.
          </Notice>
        </div>
      </Tooltip>
    {:else if tree.status.availability === 'missing'}
      <EmptyState title="No semantic model in this file." />
    {:else if rows.length === 0}
      <EmptyState title={searching ? `No fields match “${filter}”.` : 'The model has no tables.'} />
    {/if}

    {#if tree && rows.length > 0}
      <ul class="tree" role="tree" aria-label={tree.name ?? 'Model'}>
        {#each rows as { table, fields } (table.id)}
          {@const open = isOpen(table)}
          {@const status = statusByName.get(table.name)}
          <li class="table-item" class:current={current === table.name}>
            <Tooltip
              text={nameTooltip(
                table.name,
                null,
                table.kind === 'calculatedTable'
                  ? 'Calculated table (DAX)'
                  : table.kind === 'remote'
                    ? 'Remote table (not available offline)'
                    : 'Table',
                table.description,
              )}
              placement="left"
            >
              <TreeRow
                level={0}
                expandable
                expanded={open}
                selected={selected === table.id}
                icon={tableIcon(table)}
                ontoggle={() => toggle(table)}
                onclick={() => onselect(table.id)}
                ondblclick={() => toggle(table)}
                oncontextmenu={(e) => openMenu(e, { kind: 'table', table })}
              >
                <span class="row-label">
                  <Text role="body-strong" shade={table.hidden ? 'faint' : 'normal'} truncate>{table.name}</Text>
                  {#if table.hidden}
                    <span class="hidden-flag" title="Hidden"><Icon name="hidden" size="sm" /></span>
                  {/if}
                </span>
                {#snippet trailing()}
                  {#if status}
                    {@const dataState = tableState(status)}
                    <Tooltip text={tableTooltip(status)} placement="left">
                      <Badge
                        size="sm"
                        tone={dataState === 'ok'
                          ? 'accent'
                          : dataState === 'error'
                            ? 'bad'
                            : dataState === 'partial' || dataState === 'skipped'
                              ? 'warn'
                              : 'neutral'}
                        variant={dataState === 'notLoaded' ? 'outline' : 'soft'}
                      >
                        {#if dataState === 'error'}
                          <Icon name="error" size="sm" />
                        {:else if dataState === 'partial' || dataState === 'skipped'}
                          <Icon name="warning" size="sm" />
                        {/if}
                        <span class="tabular">{dataState === 'notLoaded' ? '—' : compactCount(status.rows)}</span>
                      </Badge>
                    </Tooltip>
                  {/if}
                {/snippet}
              </TreeRow>
            </Tooltip>
            {#if open}
              <ul role="group">
                {#each fields as f (f.item.id)}
                  {@const icon = fieldIcon(f)}
                  {@const isUsed = used?.has(fieldKey(table.name, f.item.name)) ?? false}
                  {@const payload = buildDragPayload(table, f)}
                  <li
                    draggable={canEdit && payload !== null}
                    ondragstart={(e) => handleDragStart(e, table, f)}
                  >
                    <Tooltip text={fieldTooltip(f)} placement="left">
                      <TreeRow
                        level={1}
                        selected={selected === f.item.id}
                        onclick={() => onselect(f.item.id)}
                        oncontextmenu={(e) => openMenu(e, { kind: 'field', table, field: f })}
                      >
                        <span class="leaf-inner">
                          {#if used}
                            {#if canEdit && ontogglefield && payload}
                              <span
                                class="box box-btn"
                                class:checked={isUsed}
                                role="checkbox"
                                tabindex="0"
                                aria-checked={isUsed}
                                aria-label={`${isUsed ? 'Remove' : 'Add'} ${f.item.name}`}
                                onclick={(e) => {
                                  e.stopPropagation()
                                  ontogglefield(payload, isUsed)
                                }}
                                onkeydown={(e) => {
                                  if (e.key === ' ' || e.key === 'Enter') {
                                    e.preventDefault()
                                    e.stopPropagation()
                                    ontogglefield(payload, isUsed)
                                  }
                                }}
                              >
                                {#if isUsed}<Icon name="check" size="glyph-sm" />{/if}
                              </span>
                            {:else}
                              <span class="box" class:checked={isUsed} aria-hidden="true">
                                {#if isUsed}<Icon name="check" size="glyph-sm" />{/if}
                              </span>
                            {/if}
                          {/if}
                          <span class="ficon" aria-hidden="true">
                            {#if icon}<Icon name={icon} size="md" />{/if}
                          </span>
                          <Text role="body" shade={f.item.hidden ? 'faint' : 'normal'} truncate>{f.item.name}</Text>
                          {#if f.item.hidden}
                            <span class="hidden-flag" title="Hidden"><Icon name="hidden" size="sm" /></span>
                          {/if}
                        </span>
                      </TreeRow>
                    </Tooltip>
                  </li>
                {/each}
                {#if fields.length === 0}
                  <li class="empty-leaf">
                    <Text role="label" shade="faint" italic>No fields</Text>
                  </li>
                {/if}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

{#if menu}
  <Menu items={menu.items} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
{/if}

<style>
  .data-pane {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .search-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-control) var(--dc-space-pad-segment);
  }

  .search-wrap {
    flex: 1;
    min-width: 0;
  }

  .tree-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .notice-wrap {
    padding: var(--dc-space-pad-regular);
  }

  .tree,
  .tree ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .tree :global(.dc-tooltip-trigger),
  .tree :global(.dc-tree-row) {
    width: 100%;
  }

  .table-item.current > :global(.dc-tooltip-trigger > .dc-tree-row) {
    box-shadow: inset var(--dc-stroke-heavy) 0 0 var(--dc-accent-strong);
  }

  .row-label,
  .leaf-inner {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
  }

  .hidden-flag {
    display: inline-flex;
    flex: none;
    color: var(--dc-text-faint);
  }

  .tabular {
    font-variant-numeric: tabular-nums;
  }

  .box {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-on-strong);
  }

  .box.checked {
    border-color: var(--dc-accent-strong);
    background-color: var(--dc-accent-strong);
  }

  .box-btn {
    padding: 0;
    cursor: pointer;
  }

  .box-btn:hover {
    border-color: var(--dc-accent-strong);
  }

  .ficon {
    display: inline-flex;
    flex: none;
    width: var(--dc-size-icon-md);
    color: var(--dc-text-muted);
  }

  .empty-leaf {
    padding: var(--dc-space-gap-tight) 0 var(--dc-space-gap-inline) calc(var(--dc-space-pad-roomy) * 2);
  }
</style>
