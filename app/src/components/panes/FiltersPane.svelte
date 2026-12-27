<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Checkbox, EmptyState, Icon, IconButton, SearchField, Select, Stack, Text, TextField, Tooltip } from '../../lib/craft'
  import type { FilterDto, PageDto, ReportDto, TableDto, VisualDto } from '../../lib/bindings'
  import type { SelectionOut } from '../../lib/ops'
  import { FIELD_DRAG_MIME, type DragFieldPayload } from './DataPane.svelte'
  import type { SelectedId } from '../../lib/model'
  import {
    FILTER_TYPE_OPTIONS,
    RELATIVE_DATE_UNITS,
    RELATIVE_QUALIFIERS,
    RELATIVE_TIME_UNITS,
    SORT_ORDER_OPTIONS,
    clampDuration,
    durationMax,
    friendlyFilterSummary,
    inferDataKind,
    normalizeFilterType,
    operatorNeedsValue,
    operatorsForKind,
    parsePastedValues,
    relativeRangePreview,
    type FilterTypeKey,
  } from '../../lib/filters'

  type Scope = 'visual' | 'page' | 'report'

  export interface FilterValueItem {
    value: unknown
    label: string
    count: number
  }

  export interface FilterValuesPage {
    values: FilterValueItem[]
    totalDistinct: number
    hasMore: boolean
  }

  interface CardDraft {
    filterType: FilterTypeKey
    dirty: boolean
    // Categorical
    catValues: string[]
    catInverted: boolean
    requireSingleSelect: boolean
    // Advanced
    logical: 'and' | 'or'
    clauses: { operator: string; value: string }[]
    // Top N
    isTop: boolean
    itemCount: string
    orderByKey: string // "Table::Field::kind"
    // Relative
    qualifier: string
    relCount: string
    unit: string
    includeToday: boolean
  }

  interface ValuesState {
    search: string
    loading: boolean
    error: string | null
    items: FilterValueItem[]
    totalDistinct: number
    hasMore: boolean
  }

  let {
    report,
    page,
    visual,
    tables = [],
    selected,
    canEdit = false,
    selections = [],
    onselect,
    onclearselection,
    onselectvisualname,
    oncreatefilter,
    onupdatefilter,
    ondeletefilter,
    onreorderfilters,
    onsetsortorder,
    onclearallfilters,
    onloadvalues,
  }: {
    report: ReportDto | null
    page: PageDto | null
    visual: VisualDto | null
    tables?: TableDto[]
    selected: SelectedId
    canEdit?: boolean
    selections?: SelectionOut[]
    onselect: (id: number) => void
    onclearselection?: (visual: string) => void
    onselectvisualname?: (name: string) => void
    oncreatefilter?: (scope: Scope, table: string, field: string, fieldKind: 'column' | 'measure' | 'hierarchyLevel') => Promise<void> | void
    onupdatefilter?: (
      scope: Scope,
      filterName: string,
      patch: {
        filterType?: string
        config?: Record<string, unknown> | null
        clearCondition?: boolean
        displayName?: string
        isLocked?: boolean
        isHidden?: boolean
        requireSingleSelection?: boolean
        isInvertedSelectionMode?: boolean
      },
    ) => Promise<void> | void
    ondeletefilter?: (scope: Scope, filterName: string) => Promise<void> | void
    onreorderfilters?: (scope: Scope, orderedNames: string[]) => Promise<void> | void
    onsetsortorder?: (scope: Scope, sortOrder: 'ascending' | 'descending' | 'custom') => Promise<void> | void
    onclearallfilters?: (scope: Scope) => Promise<void> | void
    onloadvalues?: (table: string, column: string, search: string, offset: number, limit: number) => Promise<FilterValuesPage>
  } = $props()

  let search = $state('')
  let open = $state<Record<number, boolean>>({})
  let collapsedScope = $state<Record<Scope, boolean>>({ visual: false, page: false, report: false })
  let showHidden = $state(false)
  let renamingKey = $state<string | null>(null)
  let renameValue = $state('')
  let dropTargetScope = $state<Scope | null>(null)
  let pickerScope = $state<Scope | null>(null)
  let pickerFieldKey = $state('')
  let dragCard = $state<{ scope: Scope; name: string } | null>(null)

  let drafts = $state<Record<string, CardDraft>>({})
  let valuesByCard = $state<Record<string, ValuesState>>({})

  const visible = (f: FilterDto) => showHidden || !f.hidden
  const hiddenCount = $derived([...(visual?.filters ?? []), ...(page?.filters ?? []), ...(report?.filters ?? [])].filter((f) => f.hidden).length)
  const q = $derived(search.trim().toLowerCase())
  const shownSelections = $derived(selections.filter((s) => !q || s.label.toLowerCase().includes(q) || s.summary.toLowerCase().includes(q)))
  const title = (f: FilterDto) => f.displayName ?? f.field?.replace(/^'?([^'[]*)'?\[(.*)\]$/, '$2') ?? f.name
  const matches = (f: FilterDto) => !q || title(f).toLowerCase().includes(q) || (f.field?.toLowerCase().includes(q) ?? false)

  const allFieldOptions = $derived.by(() => {
    const out: { value: string; label: string; table: string; field: string; kind: 'column' | 'measure'; dataType?: string | null }[] = []
    for (const t of tables) {
      for (const c of t.columns) {
        if (c.kind === 'rowNumber') continue
        out.push({ value: `${t.name}::${c.name}::column`, label: `${t.name}[${c.name}]`, table: t.name, field: c.name, kind: 'column', dataType: c.dataType })
      }
      for (const m of t.measures) {
        out.push({ value: `${t.name}::${m.name}::measure`, label: `${t.name}[${m.name}]`, table: t.name, field: m.name, kind: 'measure', dataType: 'double' })
      }
    }
    return out
  })

  const valueMeasureOptions = $derived(allFieldOptions.map((o) => ({ value: o.value, label: o.label })))

  function fieldDataKind(f: FilterDto) {
    if (!f.table || !f.fieldName) return 'text' as const
    const t = tables.find((x) => x.name === f.table)
    const c = t?.columns.find((x) => x.name === f.fieldName)
    return inferDataKind(c?.dataType)
  }

  function cardKey(scope: Scope, f: FilterDto): string {
    return `${scope}:${f.name}`
  }

  function initialDraft(f: FilterDto): CardDraft {
    const ft = normalizeFilterType(f.filterType)
    const cfg = f.config
    const clauses = (cfg?.clauses ?? []).map((c) => ({
      operator: c.operator,
      value: c.value === null || c.value === undefined ? '' : String(c.value),
    }))
    while (clauses.length < 2) clauses.push({ operator: 'is', value: '' })
    const orderByKey =
      cfg?.orderByTable && cfg?.orderByField
        ? `${cfg.orderByTable}::${cfg.orderByField}::${cfg.orderByKind ?? 'measure'}`
        : (allFieldOptions.find((o) => o.kind === 'measure')?.value ?? allFieldOptions[0]?.value ?? '')
    return {
      filterType: ft,
      dirty: false,
      catValues: (cfg?.values ?? []).map((v) => (v === null ? '' : String(v))),
      catInverted: cfg?.inverted ?? f.isInvertedSelectionMode,
      requireSingleSelect: f.requireSingleSelect,
      logical: cfg?.logical === 'or' ? 'or' : 'and',
      clauses: clauses.slice(0, 2),
      isTop: cfg?.isTop ?? true,
      itemCount: String(cfg?.itemCount ?? 10),
      orderByKey,
      qualifier: cfg?.qualifier ?? 'last',
      relCount: String(cfg?.count ?? 1),
      unit: cfg?.unit ?? (ft === 'relativeTime' ? 'hour' : 'day'),
      includeToday: cfg?.includeToday ?? false,
    }
  }

  function draftFor(scope: Scope, f: FilterDto): CardDraft {
    const k = cardKey(scope, f)
    return drafts[k] ?? initialDraft(f)
  }

  function setDraft(scope: Scope, f: FilterDto, patch: Partial<CardDraft>) {
    const k = cardKey(scope, f)
    const base = drafts[k] ?? initialDraft(f)
    drafts = { ...drafts, [k]: { ...base, ...patch, dirty: true } }
  }

  async function ensureValuesLoaded(scope: Scope, f: FilterDto, reset = false) {
    if (!onloadvalues || !f.table || !f.fieldName) return
    const k = cardKey(scope, f)
    const prev = valuesByCard[k]
    if (!reset && prev && (prev.loading || prev.items.length > 0)) return
    const searchQ = prev?.search ?? ''
    const offset = reset ? 0 : (prev?.items.length ?? 0)
    valuesByCard = {
      ...valuesByCard,
      [k]: { search: searchQ, loading: true, error: null, items: reset ? [] : (prev?.items ?? []), totalDistinct: prev?.totalDistinct ?? 0, hasMore: prev?.hasMore ?? false },
    }
    try {
      const res = await onloadvalues(f.table, f.fieldName, searchQ, offset, 100)
      const merged = reset ? res.values : [...(valuesByCard[k]?.items ?? []), ...res.values]
      valuesByCard = {
        ...valuesByCard,
        [k]: { search: searchQ, loading: false, error: null, items: merged, totalDistinct: res.totalDistinct, hasMore: res.hasMore },
      }
    } catch (e) {
      valuesByCard = {
        ...valuesByCard,
        [k]: { search: searchQ, loading: false, error: e instanceof Error ? e.message : String(e), items: prev?.items ?? [], totalDistinct: 0, hasMore: false },
      }
    }
  }

  function toggleExpand(scope: Scope, f: FilterDto) {
    const next = !(open[f.id] ?? false)
    open = { ...open, [f.id]: next }
    if (next && normalizeFilterType(f.filterType) === 'categorical') {
      void ensureValuesLoaded(scope, f, false)
    }
  }

  function buildUpdateConfig(d: CardDraft): Record<string, unknown> | null {
    if (d.filterType === 'categorical') {
      return {
        values: d.catValues.map((v) => (v === '' ? null : v)),
        inverted: d.catInverted,
      }
    }
    if (d.filterType === 'advanced') {
      const activeClauses = d.clauses
        .filter((c) => !operatorNeedsValue(c.operator) || c.value.trim() !== '')
        .map((c) => ({
          operator: c.operator,
          value: operatorNeedsValue(c.operator) ? c.value : null,
        }))
      if (activeClauses.length === 0) return null
      return { logical: d.logical, clauses: activeClauses }
    }
    if (d.filterType === 'topN') {
      const [orderByTable, orderByField, orderByKind] = d.orderByKey.split('::')
      const itemCount = Math.max(1, Math.floor(Number(d.itemCount) || 10))
      return {
        isTop: d.isTop,
        itemCount,
        orderByTable: orderByTable || '',
        orderByField: orderByField || '',
        orderByKind: orderByKind || 'measure',
      }
    }
    const n = clampDuration(d.unit, Number(d.relCount) || 1)
    return {
      qualifier: d.qualifier,
      count: n,
      unit: d.unit,
      includeToday: d.includeToday,
      anchor: 'today',
    }
  }

  async function applyDraft(scope: Scope, f: FilterDto) {
    if (!onupdatefilter) return
    const k = cardKey(scope, f)
    const d = draftFor(scope, f)
    const cfg = buildUpdateConfig(d)
    await onupdatefilter(scope, f.name, {
      filterType: d.filterType,
      config: cfg,
      clearCondition: cfg === null,
      requireSingleSelection: d.requireSingleSelect,
      isInvertedSelectionMode: d.catInverted,
    })
    drafts = { ...drafts, [k]: { ...d, dirty: false } }
  }

  function toggleCatValue(scope: Scope, f: FilterDto, valStr: string) {
    const d = draftFor(scope, f)
    if (d.requireSingleSelect) {
      setDraft(scope, f, { catInverted: false, catValues: [valStr] })
      return
    }
    const exists = d.catValues.includes(valStr)
    const next = exists ? d.catValues.filter((v) => v !== valStr) : [...d.catValues, valStr]
    setDraft(scope, f, { catValues: next })
  }

  function handleCatPaste(e: ClipboardEvent, scope: Scope, f: FilterDto) {
    const text = e.clipboardData?.getData('text/plain')
    if (!text || !text.includes('\n')) return
    e.preventDefault()
    const pasted = parsePastedValues(text, 2000)
    if (pasted.length === 0) return
    const d = draftFor(scope, f)
    const merged = Array.from(new Set([...d.catValues, ...pasted])).slice(0, 2000)
    setDraft(scope, f, { catInverted: false, catValues: merged })
  }

  function handleFieldDrop(e: DragEvent, scope: Scope) {
    e.preventDefault()
    dropTargetScope = null
    if (!canEdit || !oncreatefilter || !e.dataTransfer) return
    const raw = e.dataTransfer.getData(FIELD_DRAG_MIME)
    if (!raw) return
    try {
      const payload = JSON.parse(raw) as DragFieldPayload
      if (payload.table && payload.name) {
        void oncreatefilter(scope, payload.table, payload.name, payload.kind === 'measure' ? 'measure' : 'column')
      }
    } catch {
      // ignore invalid drag payload
    }
  }

  function handleCardDrop(e: DragEvent, scope: Scope, targetName: string, list: FilterDto[]) {
    e.preventDefault()
    if (!canEdit || !onreorderfilters || !dragCard || dragCard.scope !== scope || dragCard.name === targetName) {
      dragCard = null
      return
    }
    const names = list.map((f) => f.name)
    const fromIdx = names.indexOf(dragCard.name)
    const toIdx = names.indexOf(targetName)
    dragCard = null
    if (fromIdx < 0 || toIdx < 0) return
    const next = [...names]
    const [moved] = next.splice(fromIdx, 1)
    next.splice(toIdx, 0, moved)
    void onreorderfilters(scope, next)
  }

  function moveFilterBy(scope: Scope, name: string, delta: -1 | 1, list: FilterDto[]) {
    if (!onreorderfilters) return
    const names = list.map((f) => f.name)
    const idx = names.indexOf(name)
    const target = idx + delta
    if (idx < 0 || target < 0 || target >= names.length) return
    const next = [...names]
    const [moved] = next.splice(idx, 1)
    next.splice(target, 0, moved)
    void onreorderfilters(scope, next)
  }

  function sortOrderValue(raw: string): 'ascending' | 'descending' | 'custom' {
    const l = raw.toLowerCase()
    if (l === 'descending') return 'descending'
    if (l === 'custom') return 'custom'
    return 'ascending'
  }

  const sections = $derived([
    ...(visual
      ? [{ id: 'visual' as Scope, label: 'Filters on this visual', filters: visual.filters, sortOrder: sortOrderValue(visual.filterSortOrder) }]
      : []),
    ...(page ? [{ id: 'page' as Scope, label: 'Filters on this page', filters: page.filters, sortOrder: sortOrderValue(page.filterSortOrder) }] : []),
    ...(report
      ? [{ id: 'report' as Scope, label: 'Filters on all pages', filters: report.filters, sortOrder: sortOrderValue(report.filterSortOrder) }]
      : []),
  ])

  $effect(() => {
    // Keep drafts clean when filter summary/type changes from external undo/redo or bookmark apply.
    const seen = new Set<string>()
    for (const s of sections) {
      for (const f of s.filters) seen.add(cardKey(s.id, f))
    }
    untrack(() => {
      const next: Record<string, CardDraft> = {}
      for (const [k, d] of Object.entries(drafts)) {
        if (seen.has(k) && d.dirty) next[k] = d
      }
      if (Object.keys(next).length !== Object.keys(drafts).length) drafts = next
    })
  })
</script>

<div class="filters-pane">
  <Stack gap="stack">
    <SearchField size="sm" placeholder="Search" bind:value={search} ariaLabel="Search filter cards" />

    {#if !report}
      <EmptyState title="No report." />
    {/if}

    {#each sections as s (s.id)}
      {@const shown = s.filters.filter((f) => visible(f) && matches(f))}
      {@const isCollapsed = collapsedScope[s.id]}
      <section>
        <div class="section-heading">
          <Button
            variant="subtle"
            size="sm"
            icon={isCollapsed ? 'chevron' : 'chevronDown'}
            ariaExpanded={!isCollapsed}
            onclick={() => (collapsedScope = { ...collapsedScope, [s.id]: !isCollapsed })}
          >
            <Text as="h3" role="title">{s.label}</Text>
          </Button>
          {#if canEdit && s.filters.length > 0}
            <div class="section-tools">
              <div class="sort-select">
                <Select
                  size="sm"
                  ariaLabel={`${s.label} sort order`}
                  options={SORT_ORDER_OPTIONS}
                  value={s.sortOrder}
                  onchange={(v) => onsetsortorder?.(s.id, v as 'ascending' | 'descending' | 'custom')}
                />
              </div>
              <Tooltip text="Clear all filters in this scope">
                <IconButton icon="close" label={`Clear all ${s.label}`} size="sm" onclick={() => onclearallfilters?.(s.id)} />
              </Tooltip>
            </div>
          {/if}
        </div>

        {#if !isCollapsed}
          {#if s.id === 'page'}
            {#each shownSelections as sel (`${sel.kind}:${sel.visual}`)}
              <div class="card selection-card">
                <div class="card-head">
                  <div class="card-title-wrap">
                    <Tooltip text={`${sel.fields.join(', ')}\n${sel.summary}`} placement="left">
                      <Button variant="subtle" onclick={() => onselectvisualname?.(sel.visual)}>
                        <span class="card-title-inner">
                          <Text role="body-strong" truncate>{sel.kind === 'slicer' ? 'Slicer' : 'Selection'}: {sel.label}</Text>
                          <Text role="label" shade="muted" truncate>{sel.summary}</Text>
                        </span>
                      </Button>
                    </Tooltip>
                  </div>
                  <span class="flags">
                    <Tooltip text={sel.kind === 'slicer' ? 'Clear selections' : 'Clear the selection'}>
                      <IconButton icon="close" label="Clear" size="sm" onclick={() => onclearselection?.(sel.visual)} />
                    </Tooltip>
                  </span>
                </div>
              </div>
            {/each}
          {/if}

          {#each shown as f, idx (f.id)}
            {@const expanded = open[f.id] ?? false}
            {@const k = cardKey(s.id, f)}
            {@const d = draftFor(s.id, f)}
            {@const valState = valuesByCard[k]}
            {@const ops = operatorsForKind(fieldDataKind(f))}
            <div
              class="card"
              class:selected={selected === f.id}
              class:hidden-card={f.hidden}
              class:dirty-card={d.dirty}
              role="listitem"
              draggable={canEdit}
              ondragstart={() => (dragCard = { scope: s.id, name: f.name })}
              ondragover={(e) => { if (dragCard?.scope === s.id) e.preventDefault() }}
              ondrop={(e) => handleCardDrop(e, s.id, f.name, s.filters)}
            >
              <div class="card-head">
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="card-title-wrap"
                  ondblclick={() => {
                    if (!canEdit) return
                    renamingKey = k
                    renameValue = title(f)
                  }}
                >
                  {#if renamingKey === k}
                    <div class="rename-wrap">
                      <TextField
                        size="sm"
                        ariaLabel="Rename filter"
                        bind:value={renameValue}
                        onkeydown={(e) => {
                          if (e.key === 'Enter') {
                            void onupdatefilter?.(s.id, f.name, { displayName: renameValue.trim() })
                            renamingKey = null
                          } else if (e.key === 'Escape') {
                            renamingKey = null
                          }
                        }}
                        onblur={() => {
                          void onupdatefilter?.(s.id, f.name, { displayName: renameValue.trim() })
                          renamingKey = null
                        }}
                      />
                    </div>
                  {:else}
                    <Tooltip text={`${f.field ?? f.name}\n${f.summary}`} placement="left">
                      <Button variant="subtle" onclick={() => onselect(f.id)}>
                        <span class="card-title-inner">
                          <Text role="body-strong" shade={f.hidden ? 'muted' : 'normal'} truncate>{title(f)}</Text>
                          <Text role="label" shade="muted" truncate>{friendlyFilterSummary(f)}</Text>
                        </span>
                      </Button>
                    </Tooltip>
                  {/if}
                </div>
                <span class="flags">
                  {#if canEdit}
                    <Tooltip text={f.locked ? 'Unlock filter' : 'Lock filter'}>
                      <IconButton
                        icon="lock"
                        label={f.locked ? 'Unlock filter' : 'Lock filter'}
                        size="sm"
                        pressed={f.locked}
                        onclick={() => onupdatefilter?.(s.id, f.name, { isLocked: !f.locked })}
                      />
                    </Tooltip>
                    <Tooltip text={f.hidden ? 'Show filter' : 'Hide filter'}>
                      <IconButton
                        icon={f.hidden ? 'hidden' : 'eye'}
                        label={f.hidden ? 'Show filter' : 'Hide filter'}
                        size="sm"
                        pressed={f.hidden}
                        onclick={() => onupdatefilter?.(s.id, f.name, { isHidden: !f.hidden })}
                      />
                    </Tooltip>
                    <Tooltip text="Clear filter condition">
                      <IconButton
                        icon="subtract"
                        label="Clear filter"
                        size="sm"
                        onclick={() => onupdatefilter?.(s.id, f.name, { clearCondition: true })}
                      />
                    </Tooltip>
                    <Tooltip text="Remove filter card">
                      <IconButton icon="close" label="Remove filter" size="sm" onclick={() => ondeletefilter?.(s.id, f.name)} />
                    </Tooltip>
                  {:else}
                    {#if f.locked}
                      <Tooltip text="Locked: report readers cannot change this filter">
                        <span class="flag-icon"><Icon name="lock" size="sm" /></span>
                      </Tooltip>
                    {/if}
                    {#if f.hidden}
                      <Tooltip text="Hidden: report readers do not see this filter">
                        <span class="flag-icon"><Icon name="hidden" size="sm" /></span>
                      </Tooltip>
                    {/if}
                  {/if}
                  <IconButton
                    icon={expanded ? 'chevronUp' : 'chevronDown'}
                    label={expanded ? 'Collapse the filter card' : 'Expand the filter card'}
                    size="sm"
                    pressed={expanded}
                    onclick={() => toggleExpand(s.id, f)}
                  />
                </span>
              </div>

              {#if expanded}
                <div class="card-body">
                  {#if canEdit}
                    <div class="row-between">
                      <Text role="label" shade="muted">Filter type</Text>
                      <div class="reorder-btns">
                        <IconButton icon="chevronUp" label="Move filter up" size="sm" disabled={idx === 0} onclick={() => moveFilterBy(s.id, f.name, -1, s.filters)} />
                        <IconButton icon="chevronDown" label="Move filter down" size="sm" disabled={idx === shown.length - 1} onclick={() => moveFilterBy(s.id, f.name, 1, s.filters)} />
                      </div>
                    </div>
                    <Select
                      size="sm"
                      ariaLabel="Filter type"
                      options={FILTER_TYPE_OPTIONS}
                      value={d.filterType}
                      onchange={(v) => {
                        const ft = v as FilterTypeKey
                        setDraft(s.id, f, {
                          filterType: ft,
                          unit: ft === 'relativeTime' ? 'hour' : ft === 'relativeDate' ? 'day' : d.unit,
                        })
                        if (ft === 'categorical') void ensureValuesLoaded(s.id, f, false)
                      }}
                    />

                    {#if d.filterType === 'categorical'}
                      <SearchField
                        size="sm"
                        placeholder="Search values"
                        value={valState?.search ?? ''}
                        ariaLabel="Search filter values"
                        oninput={(e) => {
                          const v = e.currentTarget.value
                          valuesByCard = { ...valuesByCard, [k]: { ...(valState ?? { loading: false, error: null, items: [], totalDistinct: 0, hasMore: false }), search: v } }
                          void ensureValuesLoaded(s.id, f, true)
                        }}
                      />
                      <div class="cat-options">
                        <Checkbox
                          label="Select all"
                          checked={d.catInverted && d.catValues.length === 0}
                          onchange={(checked) => {
                            if (checked) setDraft(s.id, f, { catInverted: true, catValues: [], requireSingleSelect: false })
                            else setDraft(s.id, f, { catInverted: false, catValues: [] })
                          }}
                        />
                        <Checkbox
                          label="Require single selection"
                          checked={d.requireSingleSelect}
                          onchange={(checked) => {
                            const kept = checked && d.catValues.length > 1 ? [d.catValues[0]] : d.catValues
                            setDraft(s.id, f, { requireSingleSelect: checked, catInverted: false, catValues: kept })
                          }}
                        />
                      </div>
                      <div class="cat-list" onpaste={(e) => handleCatPaste(e, s.id, f)}>
                        {#if valState?.loading && (valState.items.length === 0)}
                          <Text role="label" shade="muted">Loading values…</Text>
                        {:else if valState?.error}
                          <Text role="label" shade="muted">{valState.error}</Text>
                        {:else}
                          {#each valState?.items ?? [] as item (`${String(item.value)}:${item.label}`)}
                            {@const valStr = item.value === null ? '' : String(item.value)}
                            {@const checked = d.catInverted ? !d.catValues.includes(valStr) : d.catValues.includes(valStr)}
                            <div class="cat-row">
                              <Checkbox
                                label={item.label || '(Blank)'}
                                {checked}
                                onchange={() => toggleCatValue(s.id, f, valStr)}
                              />
                              <Text role="label" shade="faint">{item.count}</Text>
                            </div>
                          {:else}
                            <Text role="label" shade="faint">Paste newline values or load values.</Text>
                          {/each}
                          {#if valState?.hasMore}
                            <Button size="sm" variant="subtle" onclick={() => void ensureValuesLoaded(s.id, f, false)}>
                              Load more ({valState.items.length}/{valState.totalDistinct})
                            </Button>
                          {/if}
                        {/if}
                      </div>
                    {:else if d.filterType === 'advanced'}
                      <Text role="label" shade="muted">Show items when the value:</Text>
                      <Select
                        size="sm"
                        ariaLabel="First operator"
                        options={ops.map((o) => ({ value: o.value, label: o.label }))}
                        value={d.clauses[0]?.operator ?? 'is'}
                        onchange={(v) => {
                          const next = [...d.clauses]
                          next[0] = { ...next[0], operator: v }
                          setDraft(s.id, f, { clauses: next })
                        }}
                      />
                      {#if operatorNeedsValue(d.clauses[0]?.operator ?? 'is')}
                        <TextField
                          size="sm"
                          ariaLabel="First value"
                          placeholder="Enter value"
                          value={d.clauses[0]?.value ?? ''}
                          oninput={(e) => {
                            const next = [...d.clauses]
                            next[0] = { ...next[0], value: e.currentTarget.value }
                            setDraft(s.id, f, { clauses: next })
                          }}
                        />
                      {/if}
                      <div class="logic-row">
                        <Button size="sm" variant={d.logical === 'and' ? 'secondary' : 'subtle'} onclick={() => setDraft(s.id, f, { logical: 'and' })}>And</Button>
                        <Button size="sm" variant={d.logical === 'or' ? 'secondary' : 'subtle'} onclick={() => setDraft(s.id, f, { logical: 'or' })}>Or</Button>
                      </div>
                      <Select
                        size="sm"
                        ariaLabel="Second operator"
                        options={ops.map((o) => ({ value: o.value, label: o.label }))}
                        value={d.clauses[1]?.operator ?? 'is'}
                        onchange={(v) => {
                          const next = [...d.clauses]
                          next[1] = { ...next[1], operator: v }
                          setDraft(s.id, f, { clauses: next })
                        }}
                      />
                      {#if operatorNeedsValue(d.clauses[1]?.operator ?? 'is')}
                        <TextField
                          size="sm"
                          ariaLabel="Second value"
                          placeholder="Enter value (optional)"
                          value={d.clauses[1]?.value ?? ''}
                          oninput={(e) => {
                            const next = [...d.clauses]
                            next[1] = { ...next[1], value: e.currentTarget.value }
                            setDraft(s.id, f, { clauses: next })
                          }}
                        />
                      {/if}
                    {:else if d.filterType === 'topN'}
                      <div class="topn-row">
                        <Select
                          size="sm"
                          ariaLabel="Top or bottom"
                          options={[{ value: 'top', label: 'Top' }, { value: 'bottom', label: 'Bottom' }]}
                          value={d.isTop ? 'top' : 'bottom'}
                          onchange={(v) => setDraft(s.id, f, { isTop: v === 'top' })}
                        />
                        <TextField
                          size="sm"
                          ariaLabel="Item count"
                          value={d.itemCount}
                          oninput={(e) => setDraft(s.id, f, { itemCount: e.currentTarget.value })}
                        />
                      </div>
                      <Text role="label" shade="muted">By value</Text>
                      <Select
                        size="sm"
                        ariaLabel="By value field"
                        options={valueMeasureOptions}
                        value={d.orderByKey}
                        onchange={(v) => setDraft(s.id, f, { orderByKey: v })}
                      />
                    {:else}
                      <Select
                        size="sm"
                        ariaLabel="Relative qualifier"
                        options={[...RELATIVE_QUALIFIERS]}
                        value={d.qualifier}
                        onchange={(v) => setDraft(s.id, f, { qualifier: v })}
                      />
                      <div class="topn-row">
                        <TextField
                          size="sm"
                          ariaLabel="Relative count"
                          disabled={d.qualifier === 'this'}
                          value={d.relCount}
                          oninput={(e) => setDraft(s.id, f, { relCount: String(clampDuration(d.unit, Number(e.currentTarget.value) || 1)) })}
                        />
                        <Select
                          size="sm"
                          ariaLabel="Relative unit"
                          options={d.filterType === 'relativeTime' ? [...RELATIVE_TIME_UNITS] : [...RELATIVE_DATE_UNITS]}
                          value={d.unit}
                          onchange={(v) => setDraft(s.id, f, { unit: v, relCount: String(clampDuration(v, Number(d.relCount) || 1)) })}
                        />
                      </div>
                      {#if d.filterType === 'relativeDate' && d.qualifier !== 'this' && !d.unit.startsWith('calendar')}
                        <Checkbox
                          label="Include today"
                          checked={d.includeToday}
                          onchange={(checked) => setDraft(s.id, f, { includeToday: checked })}
                        />
                      {/if}
                      <Text role="label" shade="faint">
                        Max {durationMax(d.unit)} · {relativeRangePreview(d.qualifier, Number(d.relCount) || 1, d.unit, d.includeToday)}
                      </Text>
                    {/if}

                    <div class="apply-row">
                      {#if d.dirty}
                        <Text role="label" shade="muted">Unapplied changes</Text>
                      {/if}
                      <Button size="sm" variant={d.dirty ? 'primary' : 'secondary'} onclick={() => void applyDraft(s.id, f)}>
                        Apply filter
                      </Button>
                    </div>
                  {:else}
                    <dl class="details">
                      <dt>Filter type</dt>
                      <dd>{f.filterType}</dd>
                      {#if f.field}<dt>Field</dt><dd class="mono">{f.field}</dd>{/if}
                      <dt>Condition</dt>
                      <dd class="mono">{f.summary || '—'}</dd>
                    </dl>
                  {/if}
                </div>
              {/if}
            </div>
          {:else}
            {#if q && s.filters.length > 0 && !(s.id === 'page' && shownSelections.length > 0)}
              <Text as="p" role="label" shade="faint">No matching filters.</Text>
            {/if}
          {/each}

          {#if canEdit}
            <div
              class="drop"
              class:drop-active={dropTargetScope === s.id}
              role="region"
              aria-label={`Add filter to ${s.label}`}
              ondragover={(e) => {
                if (e.dataTransfer?.types.includes(FIELD_DRAG_MIME)) {
                  e.preventDefault()
                  dropTargetScope = s.id
                }
              }}
              ondragleave={() => {
                if (dropTargetScope === s.id) dropTargetScope = null
              }}
              ondrop={(e) => handleFieldDrop(e, s.id)}
            >
              <Text role="label" shade="faint">Add data fields here</Text>
              {#if allFieldOptions.length > 0}
                <IconButton
                  icon="add"
                  label={`Add field to ${s.label}`}
                  size="sm"
                  onclick={() => {
                    pickerScope = pickerScope === s.id ? null : s.id
                    pickerFieldKey = allFieldOptions[0]?.value ?? ''
                  }}
                />
              {/if}
            </div>
            {#if pickerScope === s.id}
              <div class="picker-row">
                <Select
                  size="sm"
                  ariaLabel={`Select field for ${s.label}`}
                  options={allFieldOptions.map((o) => ({ value: o.value, label: o.label }))}
                  bind:value={pickerFieldKey}
                />
                <Button
                  size="sm"
                  variant="primary"
                  onclick={() => {
                    const chosen = allFieldOptions.find((o) => o.value === pickerFieldKey)
                    if (chosen) void oncreatefilter?.(s.id, chosen.table, chosen.field, chosen.kind)
                    pickerScope = null
                  }}
                >
                  Add
                </Button>
              </div>
            {/if}
          {:else}
            <div class="drop">
              <Text role="label" shade="faint">Add data fields here</Text>
            </div>
          {/if}
        {/if}
      </section>
    {/each}

    {#if hiddenCount > 0}
      <Tooltip text="Filter cards hidden in reading view (isHiddenInViewMode) still apply">
        <Checkbox bind:checked={showHidden}>
          <Text role="label" shade="muted">Show {hiddenCount} hidden filter card{hiddenCount === 1 ? '' : 's'}</Text>
        </Checkbox>
      </Tooltip>
    {/if}
  </Stack>
</div>

<style>
  .filters-pane {
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-roomy);
  }

  .section-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
    margin: var(--dc-space-gap-stack) 0 var(--dc-space-gap-stack);
  }

  .section-tools {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .sort-select {
    --dc-const-sort-w: 96px; /* const: largura compacta do seletor de ordenação de filtros */
    width: var(--dc-const-sort-w);
  }

  .card {
    margin-bottom: var(--dc-space-gap-stack);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-raised);
  }

  .card.selected {
    border-color: var(--dc-accent-border);
    box-shadow: 0 0 0 var(--dc-stroke-thin) var(--dc-accent-border);
  }

  .card.dirty-card {
    border-left: var(--dc-stroke-heavy) solid var(--dc-accent-solid);
  }

  .selection-card {
    border-left: var(--dc-stroke-heavy) solid var(--dc-accent-strong);
  }

  .card-head {
    display: flex;
    align-items: flex-start;
  }

  .card-title-wrap {
    flex: 1;
    min-width: 0;
  }

  .rename-wrap {
    padding: var(--dc-space-gap-tight);
  }

  .card-title-wrap :global(.dc-tooltip-trigger),
  .card-title-wrap :global(.dc-button) {
    width: 100%;
  }

  .card-title-wrap :global(.dc-button) {
    height: auto;
    justify-content: flex-start;
    padding: var(--dc-space-pad-control) var(--dc-space-gap-inline) var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border-radius: var(--dc-radius-control);
    text-align: left;
  }

  .card-title-wrap :global(.dc-button-label) {
    flex: 1;
    min-width: 0;
  }

  .card-title-inner {
    display: flex;
    flex-direction: column;
    gap: var(--dc-stroke-thin);
    min-width: 0;
  }

  .flags {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-gap-inline) var(--dc-space-gap-inline) 0 0;
    color: var(--dc-text-muted);
  }

  .flag-icon {
    display: inline-flex;
    align-items: center;
  }

  .card-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular) var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .row-between {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .reorder-btns {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .cat-options {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .cat-list {
    --dc-const-cat-max-h: 160px; /* const: altura máxima da lista paginada de valores categóricos */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    max-height: var(--dc-const-cat-max-h);
    overflow-y: auto;
    padding: var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .cat-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
  }

  .logic-row,
  .topn-row,
  .picker-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .apply-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
    margin-top: var(--dc-space-gap-tight);
  }

  .details {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--dc-space-gap-tight) var(--dc-space-gap-item);
    margin: 0;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .drop {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) dashed var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
  }

  .drop.drop-active {
    border-color: var(--dc-accent-border);
    background-color: var(--dc-surface-control);
  }
</style>
