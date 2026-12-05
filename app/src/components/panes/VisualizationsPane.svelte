<script lang="ts">
  import { Badge, Button, Checkbox, EmptyState, Icon, IconButton, Menu, Notice, NumberField, Popover, SearchField, Tab, TabStrip, Text, TextField, Tooltip, type MenuEntry } from '../../lib/craft'
  import ConditionalFormattingDialog, { type CfApplyPayload, type CfTarget } from '../views/ConditionalFormattingDialog.svelte'
  import * as backend from '../../lib/backend'
  import * as ops from '../../lib/ops'
  import type { FormatCardDto, PageDto, TableDto, VisualDto, VisualFormatDto } from '../../lib/bindings'
  import { fieldTooltip } from '../../lib/model'
  import { NOT_AVAILABLE } from '../../lib/shell'
  import { GALLERY, galleryEntry, visualKind } from '../../lib/visuals'

  interface RoleCapability {
    name: string
    kind: 'grouping' | 'measure' | 'groupingOrMeasure'
    label: string
    description: string
  }

  interface CatalogProp {
    name: string
    label: string
    kind: string
    supportsFx: boolean
    suppressFormatPainter: boolean
  }

  interface CatalogCard {
    name: string
    label: string
    properties: CatalogProp[]
  }

  // Visualizations pane: "Build visual" shows the gallery (click to create or switch type)
  // and its interactive field wells (role -> fields with add/remove/move/aggregation/rename);
  // "Format visual" shows its formatting objects as cards (Visual / General).
  let {
    visual,
    page,
    canEdit = false,
    tables = [],
    onselectfield,
    oncreatevisual,
    onsettype,
    onmorevisuals,
    onaddfield,
    onremovefield,
    onmovefield,
    onsetaggregation,
    onrenamefield,
    onsetformat,
    onresetformat,
    onsetconditional,
    onclearconditional,
    onsetpageformat,
  }: {
    visual: VisualDto | null
    page: PageDto | null
    canEdit?: boolean
    tables?: TableDto[]
    /** A field chip was clicked: select the model object (by `Table[Field]`). */
    onselectfield?: (table: string | null, field: string | null) => void
    oncreatevisual?: (visualType: string) => void
    onsettype?: (visualType: string) => void
    onmorevisuals?: () => void
    onaddfield?: (role: string, table: string, field: string, isMeasure: boolean) => void
    onremovefield?: (role: string, index: number) => void
    onmovefield?: (fromRole: string, fromIndex: number, toRole: string, toIndex?: number) => void
    onsetaggregation?: (role: string, index: number, aggregation: string | null) => void
    onrenamefield?: (role: string, index: number, displayName: string | null) => void
    onsetformat?: (container: boolean, card: string, property: string, value: unknown, isColor: boolean, selectorMetadata?: string | null) => void
    onresetformat?: (container: boolean, card: string, property: string, selectorMetadata?: string | null) => void
    onsetconditional?: (target: CfTarget, payload: CfApplyPayload) => void
    onclearconditional?: (target: CfTarget) => void
    onsetpageformat?: (card: string, property: string, value: unknown, isColor: boolean) => void
  } = $props()

  let tab = $state<'build' | 'format'>('build')
  let formatTab = $state<'visual' | 'general'>('visual')
  let format = $state.raw<VisualFormatDto | null>(null)
  let formatError = $state<string | null>(null)
  let search = $state('')
  let openCards = $state<Record<string, boolean>>({})
  let seq = 0

  let roleDefs = $state<RoleCapability[]>([])
  let addPickerRole = $state<string | null>(null)
  let addPickerAnchor = $state<HTMLElement | null>(null)
  let addPickerQuery = $state('')
  let fieldMenuOpen = $state(false)
  let fieldMenuPoint = $state<{ x: number; y: number } | null>(null)
  let fieldMenuAnchor = $state<HTMLElement | null>(null)
  let fieldMenuTarget = $state<{
    role: string
    index: number
    isColumn: boolean
    aggregation: string | null
    currentName: string
    totalInRole: number
  } | null>(null)
  let renameTarget = $state<{ role: string; index: number } | null>(null)
  let renameValue = $state('')
  let renameDone = false
  let dragSource = $state<{ role: string; index: number } | null>(null)
  let catalogVisual = $state<CatalogCard[]>([])
  let catalogGeneral = $state<CatalogCard[]>([])
  let catalogPage = $state<CatalogCard[]>([])
  let cfOpen = $state(false)
  let cfTarget = $state<CfTarget | null>(null)

  const entry = $derived(visual ? galleryEntry(visual.visualType) : null)
  const kind = $derived(visual ? visualKind(visual.visualType) : null)

  $effect(() => {
    const vtype = visual?.visualType ?? null
    if (!vtype || !ops.hasBackend) {
      roleDefs = []
      return
    }
    void ops.execute('report.visual.capabilities' as never, { visualType: vtype } as never).then((r) => {
      if (r.ok) {
        const list = (r.value as { visuals?: Array<{ roles?: RoleCapability[] }> }).visuals ?? []
        roleDefs = list[0]?.roles ?? []
      } else {
        roleDefs = []
      }
    })
  })

  const roles = $derived.by(() => {
    if (!visual) return [] as Array<{ role: string; label: string; fields: VisualDto['fields'] }>
    const byRole = new Map<string, VisualDto['fields']>()
    for (const f of visual.fields) byRole.set(f.role, [...(byRole.get(f.role) ?? []), f])
    if (roleDefs.length > 0) {
      const out = roleDefs.map((rd) => ({
        role: rd.name,
        label: rd.label || rd.name,
        fields: byRole.get(rd.name) ?? [],
      }))
      for (const [r, fields] of byRole.entries()) {
        if (!roleDefs.some((rd) => rd.name === r)) out.push({ role: r, label: r, fields })
      }
      return out
    }
    return [...byRole.entries()].map(([role, fields]) => ({ role, label: role, fields }))
  })

  const pickerTables = $derived.by(() => {
    const pq = addPickerQuery.trim().toLowerCase()
    const out: Array<{ table: string; items: Array<{ field: string; isMeasure: boolean }> }> = []
    for (const t of tables) {
      const tableMatch = !pq || t.name.toLowerCase().includes(pq)
      const items: Array<{ field: string; isMeasure: boolean }> = []
      for (const m of t.measures) {
        if (tableMatch || m.name.toLowerCase().includes(pq)) {
          items.push({ field: m.name, isMeasure: true })
        }
      }
      for (const c of t.columns) {
        if (tableMatch || c.name.toLowerCase().includes(pq)) {
          items.push({ field: c.name, isMeasure: false })
        }
      }
      if (items.length > 0) out.push({ table: t.name, items })
    }
    return out
  })

  function openFieldMenu(
    role: string,
    index: number,
    f: VisualDto['fields'][number],
    totalInRole: number,
    via: { point: { x: number; y: number } } | { anchor: HTMLElement },
  ) {
    fieldMenuTarget = {
      role,
      index,
      isColumn: f.kind !== 'measure',
      aggregation: f.aggregation ?? null,
      currentName: f.displayName,
      totalInRole,
    }
    if ('point' in via) {
      fieldMenuPoint = via.point
      fieldMenuAnchor = null
    } else {
      fieldMenuPoint = null
      fieldMenuAnchor = via.anchor
    }
    fieldMenuOpen = true
  }

  function startInlineRename(node: HTMLElement) {
    renameDone = false
    node.querySelector('input')?.focus()
  }

  function commitInlineRename(role: string, index: number, value: string | null) {
    if (renameDone) return
    renameDone = true
    renameTarget = null
    if (value !== null) {
      onrenamefield?.(role, index, value.trim() || null)
    }
  }

  const fieldMenuItems = $derived.by<MenuEntry[]>(() => {
    const t = fieldMenuTarget
    if (!t || !canEdit) return []
    const items: MenuEntry[] = [
      {
        label: 'Remove field',
        onclick: () => onremovefield?.(t.role, t.index),
      },
      {
        label: 'Rename for this visual',
        onclick: () => {
          renameTarget = { role: t.role, index: t.index }
          renameValue = t.currentName
        },
      },
      {
        label: 'Move',
        submenu: [
          {
            label: 'Up',
            enabled: t.index > 0,
            onclick: () => onmovefield?.(t.role, t.index, t.role, t.index - 1),
          },
          {
            label: 'Down',
            enabled: t.index < t.totalInRole - 1,
            onclick: () => onmovefield?.(t.role, t.index, t.role, t.index + 1),
          },
          {
            label: 'To top',
            enabled: t.index > 0,
            onclick: () => onmovefield?.(t.role, t.index, t.role, 0),
          },
          {
            label: 'To bottom',
            enabled: t.index < t.totalInRole - 1,
            onclick: () => onmovefield?.(t.role, t.index, t.role, t.totalInRole - 1),
          },
        ],
      },
    ]
    if (t.isColumn) {
      items.push({ label: '', separator: true })
      for (const [agg, label] of [
        [null, "Don't summarize"],
        ['sum', 'Sum'],
        ['avg', 'Average'],
        ['min', 'Minimum'],
        ['max', 'Maximum'],
        ['distinctCount', 'Count (Distinct)'],
        ['countNonNull', 'Count'],
        ['stdDev', 'Standard deviation'],
        ['var', 'Variance'],
        ['median', 'Median'],
      ] as const) {
        items.push({
          label,
          checked: t.aggregation === agg,
          onclick: () => onsetaggregation?.(t.role, t.index, agg),
        })
      }
    }
    items.push(
      { label: '', separator: true },
      { label: 'Show value as', enabled: false, title: NOT_AVAILABLE },
      { label: 'New quick measure', enabled: false, title: NOT_AVAILABLE },
      { label: 'Show items with no data', enabled: false, title: NOT_AVAILABLE },
    )
    return items
  })

  $effect(() => {
    const id = visual?.id ?? null
    const vtype = visual?.visualType ?? 'clusteredBarChart'
    const wanted = tab === 'format'
    if (!wanted) return
    if (ops.hasBackend) {
      void ops.execute('report.visual.format.catalog' as never, { visualType: vtype } as never).then((r) => {
        if (r.ok) {
          const out = r.value as { visual?: CatalogCard[]; general?: CatalogCard[]; page?: CatalogCard[] }
          catalogVisual = out.visual ?? []
          catalogGeneral = out.general ?? []
          catalogPage = out.page ?? []
        }
      })
    }
    if (id == null) return
    const mine = ++seq
    formatError = null
    void backend.visualFormat(id).then((r) => {
      if (mine !== seq) return
      if (r.ok) format = r.value
      else {
        format = null
        formatError = r.error
      }
    })
  })

  const q = $derived(search.trim().toLowerCase())

  function currentPropValue(cardName: string, propName: string): { value: string; set: boolean } {
    const list = formatTab === 'visual' ? (format?.visual ?? []) : (format?.general ?? [])
    const card = list.find((c) => c.name === cardName)
    if (!card) return { value: '', set: false }
    for (const e of card.entries) {
      const found = e.properties.find((p) => p.label.toLowerCase() === propName.toLowerCase() || (p as { name?: string }).name === propName)
      if (found) return { value: found.value.replace(/^'|'$/g, ''), set: true }
    }
    return { value: '', set: false }
  }

  const activeCatalogCards = $derived.by((): CatalogCard[] => {
    const base = !visual ? catalogPage : formatTab === 'visual' ? catalogVisual : catalogGeneral
    if (!q) return base
    return base
      .map((c) => ({
        ...c,
        properties: c.properties.filter(
          (p) => c.label.toLowerCase().includes(q) || p.label.toLowerCase().includes(q) || p.name.toLowerCase().includes(q),
        ),
      }))
      .filter((c) => c.properties.length > 0)
  })

  function cards(list: FormatCardDto[]): FormatCardDto[] {
    if (!q) return list
    return list
      .map((c) => ({
        ...c,
        entries: c.entries
          .map((e) => ({ ...e, properties: e.properties.filter((p) => c.label.toLowerCase().includes(q) || p.label.toLowerCase().includes(q)) }))
          .filter((e) => e.properties.length > 0),
      }))
      .filter((c) => c.entries.length > 0)
  }
  const shownCards = $derived(format ? cards(formatTab === 'visual' ? format.visual : format.general) : [])

  function openFx(card: CatalogCard, prop: CatalogProp) {
    cfTarget = {
      container: formatTab === 'general',
      card: card.name,
      cardLabel: card.label,
      property: prop.name,
      propertyLabel: prop.label,
      kind: prop.kind,
    }
    cfOpen = true
  }
</script>

<div class="viz">
  <div class="tabs">
    <Text role="title" as="span">{tab === 'build' ? 'Build visual' : 'Format visual'}</Text>
    <div class="icons" role="tablist" aria-label="Visualizations">
      <Tooltip text="Build visual">
        <div class="tab-icon" class:active={tab === 'build'}>
          <IconButton
            icon="build"
            label="Build visual"
            iconSize="lg"
            pressed={tab === 'build'}
            onclick={() => (tab = 'build')}
          />
        </div>
      </Tooltip>
      <Tooltip text="Format visual">
        <div class="tab-icon" class:active={tab === 'format'}>
          <IconButton
            icon="format"
            label="Format visual"
            iconSize="lg"
            pressed={tab === 'format'}
            onclick={() => (tab = 'format')}
          />
        </div>
      </Tooltip>
      <Tooltip text={`Analytics — ${NOT_AVAILABLE}`}>
        <div class="tab-icon">
          <IconButton
            icon="analytics"
            label="Analytics"
            iconSize="lg"
            disabled
          />
        </div>
      </Tooltip>
    </div>
  </div>

  {#if tab === 'build'}
    <div class="gallery" role="list" aria-label="Visual types">
      {#each GALLERY as g (g.label)}
        <Tooltip text={entry === g ? `${g.label} (selected visual)` : canEdit ? (visual ? `Switch to ${g.label}` : `Insert ${g.label}`) : g.label}>
          <button
            type="button"
            role="listitem"
            class="tile dc-focus-ring"
            class:current={entry === g}
            disabled={!canEdit}
            aria-label={g.label}
            onclick={() => (visual ? onsettype?.(g.types[0]) : oncreatevisual?.(g.types[0]))}
          >
            <Icon name={g.icon} size="lg" />
          </button>
        </Tooltip>
      {/each}
      <Tooltip text={canEdit ? 'Get more visuals (.pbiviz)' : `Get more visuals — ${NOT_AVAILABLE}`}>
        <button
          type="button"
          role="listitem"
          class="tile dc-focus-ring"
          disabled={!canEdit}
          aria-label="Get more visuals"
          onclick={() => onmorevisuals?.()}
        >
          <Icon name="more" size="lg" />
        </button>
      </Tooltip>
    </div>
    {#if visual && !entry && kind}
      <p class="other">
        <Icon name={kind.icon} size="md" />
        <Text role="label" shade="muted">
          {kind.label}{kind.label !== visual.visualType ? ` (${visual.visualType})` : ' (custom or element)'}
        </Text>
      </p>
    {/if}

    <div class="wells">
      {#if !visual}
        <EmptyState title="Select a visual on the canvas to see its fields." />
      {:else if roles.length === 0}
        <EmptyState title="This visual has no data fields." />
      {:else}
        {#each roles as { role, label, fields } (role)}
          <div class="well-heading">
            <Text as="h4" role="body-strong">{label}</Text>
            {#if canEdit && tables.length > 0}
              <IconButton
                icon="add"
                label={`Add field to ${label}`}
                size="sm"
                iconSize="sm"
                onclick={(e) => {
                  addPickerAnchor = e.currentTarget as HTMLElement
                  addPickerRole = role
                  addPickerQuery = ''
                }}
              />
            {/if}
          </div>
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="well"
            ondragover={(e) => {
              if (canEdit && dragSource) e.preventDefault()
            }}
            ondrop={(e) => {
              if (!canEdit || !dragSource) return
              e.preventDefault()
              const src = dragSource
              dragSource = null
              onmovefield?.(src.role, src.index, role)
            }}
          >
            {#if fields.length === 0}
              <Text role="label" shade="faint">Add data fields here</Text>
            {:else}
              {#each fields as f, i (i)}
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="chip-wrap"
                  class:measure={f.kind === 'measure'}
                  draggable={canEdit && !(renameTarget?.role === role && renameTarget?.index === i)}
                  ondragstart={() => (dragSource = { role, index: i })}
                  ondragend={() => (dragSource = null)}
                  oncontextmenu={(e) => {
                    if (!canEdit || (renameTarget?.role === role && renameTarget?.index === i)) return
                    e.preventDefault()
                    openFieldMenu(role, i, f, fields.length, { point: { x: e.clientX, y: e.clientY } })
                  }}
                >
                  {#if renameTarget?.role === role && renameTarget?.index === i}
                    <div class="chip-rename" use:startInlineRename>
                      <TextField
                        size="sm"
                        bind:value={renameValue}
                        ariaLabel="Rename field for this visual"
                        placeholder="Leave blank for default"
                        spellcheck={false}
                        onfocus={(e) => e.currentTarget.select()}
                        onkeydown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault()
                            commitInlineRename(role, i, e.currentTarget.value)
                          } else if (e.key === 'Escape') {
                            e.preventDefault()
                            e.stopPropagation()
                            commitInlineRename(role, i, null)
                          }
                          e.stopPropagation()
                        }}
                        onblur={(e) => commitInlineRename(role, i, e.currentTarget.value)}
                      />
                    </div>
                  {:else}
                    <Tooltip text={fieldTooltip(f)} placement="left">
                      <Button
                        variant="secondary"
                        size="sm"
                        onclick={() => onselectfield?.(f.table, f.field)}
                      >
                        <span class="chip-inner">
                          <span class="chip-name" class:renamed={f.renamed}>{f.displayName}</span>
                          {#if f.aggregation}<span class="agg">{f.aggregation}</span>{/if}
                        </span>
                      </Button>
                    </Tooltip>
                    {#if canEdit}
                      <IconButton
                        icon="chevronDown"
                        label={`Field options for ${f.displayName}`}
                        size="sm"
                        iconSize="sm"
                        onclick={(e) => openFieldMenu(role, i, f, fields.length, { anchor: e.currentTarget as HTMLElement })}
                      />
                      <IconButton
                        icon="close"
                        label={`Remove ${f.displayName}`}
                        size="sm"
                        iconSize="sm"
                        onclick={() => onremovefield?.(role, i)}
                      />
                    {/if}
                  {/if}
                </div>
              {/each}
            {/if}
          </div>
        {/each}
      {/if}
      <div class="drill-heading">
        <Text as="h4" role="body-strong">Drill through</Text>
      </div>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="toggle-row">
          <Text role="label" shade="muted">Cross-report</Text>
          <Badge size="sm" variant="outline" tone="neutral">Off</Badge>
        </div>
      </Tooltip>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="toggle-row">
          <Text role="label" shade="muted">Keep all filters</Text>
          <Badge size="sm" variant="solid" tone="neutral">On</Badge>
        </div>
      </Tooltip>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="drop">
          <Text role="label" shade="faint">Add drill-through fields here</Text>
        </div>
      </Tooltip>
    </div>
  {:else}
    <div class="format">
      <SearchField size="sm" placeholder="Search" bind:value={search} ariaLabel="Search format settings" />
      {#if !visual}
        {#if page}
          <div class="page-head">
            <Text as="h4" role="body-strong">Format page</Text>
          </div>
          <dl class="props">
            <dt>Page name</dt><dd>{page.displayName}</dd>
            <dt>Canvas size</dt><dd>{Math.round(page.width)} × {Math.round(page.height)}</dd>
            <dt>Page view</dt><dd>{page.displayOption}</dd>
            <dt>Hidden</dt><dd>{page.hidden ? 'Yes' : 'No'}</dd>
            <dt>Visuals</dt><dd>{page.visuals.length}</dd>
          </dl>
          {#each activeCatalogCards as c (c.name)}
            <details class="card" open={q !== '' || openCards[c.name]} ontoggle={(e) => (openCards[c.name] = (e.currentTarget as HTMLDetailsElement).open)}>
              <summary><Tooltip text={c.name}>{c.label}</Tooltip></summary>
              <div class="prop-list">
                {#each c.properties as p (p.name)}
                  <div class="prop-row">
                    <span class="prop-label">{p.label}</span>
                    <div class="prop-control">
                      {#if p.kind === 'bool'}
                        <Checkbox
                          label=""
                          checked={false}
                          disabled={!canEdit}
                          onchange={(checked) => onsetpageformat?.(c.name, p.name, checked, false)}
                        />
                      {:else if p.kind === 'numeric' || p.kind === 'integer'}
                        <NumberField
                          ariaLabel={p.label}
                          disabled={!canEdit}
                          onchange={(val) => onsetpageformat?.(c.name, p.name, Number(val), false)}
                        />
                      {:else}
                        <TextField
                          ariaLabel={p.label}
                          size="sm"
                          disabled={!canEdit}
                          placeholder={p.kind === 'fill.solid.color' ? '#FFFFFF' : ''}
                          onchange={(e) => onsetpageformat?.(c.name, p.name, e.currentTarget.value, p.kind === 'fill.solid.color')}
                        />
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            </details>
          {/each}
        {:else}
          <EmptyState title="Select a visual on the canvas." />
        {/if}
      {:else}
        <div class="subtabs">
          <TabStrip ariaLabel="Format section">
            <Tab selected={formatTab === 'visual'} onclick={() => (formatTab = 'visual')}>Visual</Tab>
            <Tab selected={formatTab === 'general'} onclick={() => (formatTab = 'general')}>General</Tab>
          </TabStrip>
        </div>
        {#if formatError}
          <Notice tone="bad">{formatError}</Notice>
        {:else if !format}
          <EmptyState title="Loading…" />
        {:else}
          {#if formatTab === 'general'}
            <details class="card" open>
              <summary>Properties</summary>
              <dl class="props">
                {#each format.layout as p (p.label)}
                  <dt>{p.label}</dt><dd>{p.value}</dd>
                {/each}
              </dl>
            </details>
          {/if}
          {#each activeCatalogCards as c (c.name)}
            <details class="card" open={q !== '' || openCards[c.name]} ontoggle={(e) => (openCards[c.name] = (e.currentTarget as HTMLDetailsElement).open)}>
              <summary><Tooltip text={c.name}>{c.label}</Tooltip></summary>
              <div class="prop-list">
                {#each c.properties as p (p.name)}
                  {@const cur = currentPropValue(c.name, p.name)}
                  <div class="prop-row">
                    <span class="prop-label" title={p.name}>{p.label}</span>
                    <div class="prop-control">
                      {#if p.kind === 'bool'}
                        <Checkbox
                          label=""
                          checked={cur.value === 'true'}
                          disabled={!canEdit}
                          onchange={(checked) => onsetformat?.(formatTab === 'general', c.name, p.name, checked, false)}
                        />
                      {:else if p.kind === 'dataBars' || p.kind === 'icon' || p.kind === 'fillRule'}
                        <Button variant="secondary" size="sm" disabled={!canEdit} onclick={() => openFx(c, p)}>
                          Configure fx
                        </Button>
                      {:else if p.kind === 'numeric' || p.kind === 'integer' || p.kind === 'formatting.fontSize'}
                        <NumberField
                          ariaLabel={p.label}
                          value={cur.set && Number.isFinite(Number(cur.value)) ? Number(cur.value) : ''}
                          disabled={!canEdit}
                          onchange={(val) => onsetformat?.(formatTab === 'general', c.name, p.name, Number(val), false)}
                        />
                      {:else}
                        <TextField
                          ariaLabel={p.label}
                          size="sm"
                          value={cur.value}
                          disabled={!canEdit}
                          placeholder={p.kind === 'fill.solid.color' ? '#118DFF' : ''}
                          onchange={(e) => onsetformat?.(formatTab === 'general', c.name, p.name, e.currentTarget.value, p.kind === 'fill.solid.color')}
                        />
                      {/if}
                      {#if p.supportsFx && p.kind !== 'dataBars' && p.kind !== 'icon' && p.kind !== 'fillRule'}
                        <Tooltip text="Conditional formatting (fx)">
                          <Button variant="subtle" size="sm" disabled={!canEdit} onclick={() => openFx(c, p)}>fx</Button>
                        </Tooltip>
                      {/if}
                      {#if cur.set}
                        <Tooltip text="Reset to default">
                          <IconButton
                            icon="undo"
                            label="Reset to default"
                            disabled={!canEdit}
                            onclick={() => onresetformat?.(formatTab === 'general', c.name, p.name)}
                          />
                        </Tooltip>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            </details>
          {:else}
            {#each shownCards as c (c.name)}
              <details class="card" open={q !== '' || openCards[c.name]} ontoggle={(e) => (openCards[c.name] = (e.currentTarget as HTMLDetailsElement).open)}>
                <summary><Tooltip text={c.name}>{c.label}</Tooltip></summary>
                {#each c.entries as e, i (i)}
                  {#if e.selector}<div class="selector" title="Applies to">{e.selector}</div>{/if}
                  <dl class="props">
                    {#each e.properties as p, j (j)}
                      <dt title={p.tooltip ?? ''}>{p.label}</dt>
                      <dd>
                        {#if /^#[0-9A-Fa-f]{6}$/.test(p.value.replace(/^'|'$/g, ''))}<span class="swatch" style:background={p.value.replace(/^'|'$/g, '')}></span>{/if}
                        {p.value}
                      </dd>
                    {/each}
                  </dl>
                {/each}
              </details>
            {:else}
              <EmptyState
                title={q
                  ? 'No matching settings.'
                  : formatTab === 'visual'
                    ? 'No visual formatting set: the theme defaults apply.'
                    : 'No general formatting set.'}
              />
            {/each}
          {/each}
        {/if}
      {/if}
    </div>
  {/if}
</div>

{#if fieldMenuOpen && fieldMenuItems.length > 0}
  <Menu
    items={fieldMenuItems}
    anchor={fieldMenuAnchor ?? undefined}
    x={fieldMenuPoint?.x}
    y={fieldMenuPoint?.y}
    label="Field"
    onclose={() => {
      fieldMenuOpen = false
      fieldMenuAnchor = null
      fieldMenuPoint = null
    }}
  />
{/if}

<ConditionalFormattingDialog
  bind:open={cfOpen}
  target={cfTarget}
  {tables}
  onapply={(t, payload) => onsetconditional?.(t, payload)}
  onclear={(t) => onclearconditional?.(t)}
/>

<Popover
  open={addPickerRole !== null && addPickerAnchor !== null}
  anchor={addPickerAnchor}
  placement="left-start"
  pad="regular"
  ariaLabel={`Add field to ${addPickerRole ?? ''}`}
  ondismiss={() => {
    addPickerRole = null
    addPickerAnchor = null
  }}
>
  <div class="picker-body">
    <SearchField size="sm" placeholder="Filter columns and measures…" bind:value={addPickerQuery} ariaLabel="Filter fields" />
    <div class="picker-list">
      {#each pickerTables as pt (pt.table)}
        <div class="picker-group">
          <div class="picker-table">
            <Icon name="table" size="sm" />
            <Text role="label" as="span" truncate>{pt.table}</Text>
          </div>
          {#each pt.items as pf (`${pt.table}.${pf.field}`)}
            <Button
              variant="subtle"
              size="sm"
              onclick={() => {
                if (addPickerRole) onaddfield?.(addPickerRole, pt.table, pf.field, pf.isMeasure)
                addPickerRole = null
                addPickerAnchor = null
              }}
            >
              <span class="picker-item">
                <Icon name={pf.isMeasure ? 'measure' : 'column'} size="sm" />
                <span>{pf.field}</span>
              </span>
            </Button>
          {/each}
        </div>
      {:else}
        <EmptyState title="No matching fields." />
      {/each}
    </div>
  </div>
</Popover>

<style>
  .viz {
    padding: 0 0 var(--dc-space-pad-roomy);
  }

  .tabs {
    padding: 0 var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .icons {
    display: flex;
    gap: var(--dc-space-gap-item);
    padding-top: var(--dc-space-gap-inline);
  }

  .tab-icon {
    position: relative;
  }

  .tab-icon :global(.dc-icon-button) {
    width: var(--dc-size-rail-width);
    height: var(--dc-size-bar-options);
  }

  .tab-icon.active::after {
    content: '';
    position: absolute;
    right: var(--dc-space-gap-item);
    bottom: 0;
    left: var(--dc-space-gap-item);
    height: var(--dc-stroke-heavy);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-accent-strong);
  }

  .gallery {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .gallery :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .tile {
    display: grid;
    place-items: center;
    width: 100%;
    height: var(--dc-size-rail-button);
    padding: 0;
    border: none;
    background: transparent;
    border-radius: var(--dc-radius-control);
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .tile:hover:not(:disabled) {
    background-color: var(--dc-surface-hover);
    color: var(--dc-text-primary);
  }

  .tile:disabled {
    cursor: default;
    opacity: 0.6;
  }

  .tile.current {
    background-color: var(--dc-accent-soft);
    box-shadow: inset 0 0 0 var(--dc-stroke-thin) var(--dc-accent-border);
    color: var(--dc-accent-text);
  }

  .other {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    margin: var(--dc-space-gap-stack) var(--dc-space-pad-regular) 0;
  }

  .wells {
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular);
  }

  .well-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: var(--dc-space-gap-item) 0 var(--dc-space-gap-inline);
  }

  .chip-wrap {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .chip-rename {
    flex: 1 1 auto;
    min-width: 0;
  }

  .picker-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    min-width: var(--dc-size-float-width);
  }

  .picker-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    max-height: var(--dc-size-float-height);
    overflow-y: auto;
  }

  .picker-group {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .picker-table {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control) 0;
    color: var(--dc-text-muted);
  }

  .picker-item {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .drill-heading {
    margin: var(--dc-space-pad-roomy) 0 var(--dc-space-gap-inline);
  }

  .well {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .chip-wrap :global(.dc-tooltip-trigger),
  .chip-wrap :global(.dc-button) {
    width: 100%;
  }

  .chip-wrap :global(.dc-button) {
    justify-content: flex-start;
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-chrome);
    text-align: left;
  }

  .chip-wrap :global(.dc-button-label) {
    flex: 1;
    min-width: 0;
  }

  .chip-wrap.measure :global(.dc-button) {
    border-left: var(--dc-stroke-heavy) solid var(--dc-brand-yellow);
  }

  .chip-inner {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    min-width: 0;
  }

  .chip-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .renamed {
    text-decoration: underline dotted var(--dc-text-faint);
  }

  .agg {
    color: var(--dc-text-faint);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
  }

  .wells :global(.dc-tooltip-trigger):has(> .toggle-row),
  .wells :global(.dc-tooltip-trigger):has(> .drop) {
    width: 100%;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: var(--dc-space-gap-tight) 0;
  }

  .drop {
    width: 100%;
    margin-top: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) dashed var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
  }

  .format {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
  }

  .subtabs {
    margin-top: var(--dc-space-gap-inline);
  }

  .card {
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  summary {
    padding: var(--dc-space-pad-regular) var(--dc-space-gap-tight);
    font-weight: var(--dc-type-body-strong-weight);
    cursor: pointer;
  }

  .selector {
    margin: var(--dc-space-gap-tight) 0 var(--dc-space-gap-tight) var(--dc-space-gap-item);
    color: var(--dc-text-muted);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    font-style: italic;
    overflow-wrap: anywhere;
  }

  .props {
    --dc-const-viz-prop-col: 70px; /* const: largura mínima da coluna de rótulos de formatação */
    display: grid;
    grid-template-columns: minmax(var(--dc-const-viz-prop-col), max-content) 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-item);
    margin: 0;
    padding: var(--dc-space-gap-tight) var(--dc-space-gap-inline) var(--dc-space-pad-regular) var(--dc-space-gap-item);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .swatch {
    flex: none;
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
  }

  .page-head {
    margin-top: var(--dc-space-gap-inline);
  }

  .prop-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
  }

  .prop-row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .prop-label {
    font-size: var(--dc-type-caption-size);
    color: var(--dc-text-muted);
  }

  .prop-control {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }
</style>
