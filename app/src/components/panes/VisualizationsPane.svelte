<script lang="ts">
  import { Button, Checkbox, EmptyState, Icon, IconButton, Menu, Notice, NumberField, Popover, SearchField, Select, Switch, Tab, TabStrip, Text, TextField, Tooltip, type MenuEntry } from '../../lib/craft'
  import { ColorPicker, EnumSelect, FontPicker, ImagePicker, SliderField, type ImageResourceItem } from '../format'
  import { FIELD_DRAG_MIME, type DragFieldPayload } from './DataPane.svelte'
  import ConditionalFormattingDialog, { type CfApplyPayload, type CfTarget } from '../views/ConditionalFormattingDialog.svelte'
  import * as backend from '../../lib/backend'
  import * as ops from '../../lib/ops'
  import type { FormatCardDto, PageDto, TableDto, VisualDto, VisualFormatDto } from '../../lib/bindings'
  import type {
    AnalyticsItemOut,
    AnalyticsKindParam,
    AnalyticsLineOut,
    ControlKindOut,
    VisualAnalyticsListOut,
  } from '../../lib/ops.gen'
  import type { BookmarkOut } from '../../lib/backend'
  import { fieldTooltip } from '../../lib/model'
  import { CY26SU08_DEFAULTS } from '../../lib/conditionalFormatting'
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
    controlKind?: ControlKindOut
    unit?: string | null
    defaultHint?: string | null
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
    pages = [],
    bookmarks = [],
    canEdit = false,
    tables = [],
    themeColors = [],
    docId = null,
    reportName = null,
    imageResources = [],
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
    onsetpagebinding,
    onsetvisualaction,
    onsetvisualtooltip,
  }: {
    visual: VisualDto | null
    page: PageDto | null
    pages?: PageDto[]
    bookmarks?: BookmarkOut[]
    canEdit?: boolean
    tables?: TableDto[]
    themeColors?: string[]
    docId?: string | null
    reportName?: string | null
    imageResources?: readonly ImageResourceItem[]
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
    onsetpagebinding?: (params: {
      bindingType: 'normal' | 'tooltip' | 'drillthrough'
      fields: Array<{ table: string; field: string; fieldKind?: string }>
      crossReport: boolean
      keepAllFilters: boolean
    }) => void
    onsetvisualaction?: (params: {
      enabled: boolean
      actionType: string
      targetPage?: string | null
      bookmarkId?: string | null
      webUrl?: string | null
      tooltip?: string | null
    }) => void
    onsetvisualtooltip?: (params: { mode: 'default' | 'reportPage' | 'off'; tooltipPage?: string | null }) => void
  } = $props()

  let tab = $state<'build' | 'format' | 'analytics'>('build')
  let formatTab = $state<'visual' | 'general'>('visual')
  let format = $state.raw<VisualFormatDto | null>(null)
  let formatError = $state<string | null>(null)
  let search = $state('')
  let openCards = $state<Record<string, boolean>>({})
  let recentColors = $state<string[]>([])
  let resolvedDocId = $state<string | null>(null)
  let analyticsData = $state.raw<VisualAnalyticsListOut | null>(null)
  let analyticsLoading = $state(false)
  let analyticsError = $state<string | null>(null)
  let analyticsSeq = 0
  let seq = 0

  $effect(() => {
    if (docId) {
      resolvedDocId = docId
      return
    }
    if (!ops.hasBackend) {
      resolvedDocId = null
      return
    }
    void ops.ops.docList().then((r) => {
      if (r.ok && r.value.documents.length > 0) {
        resolvedDocId = r.value.documents[0].docId
      }
    })
  })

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
  let dragOverWell = $state<string | null>(null)
  let dragOverDrill = $state(false)

  function readDroppedField(e: DragEvent): DragFieldPayload | null {
    const raw = e.dataTransfer?.getData(FIELD_DRAG_MIME)
    if (!raw) return null
    try {
      const parsed = JSON.parse(raw) as Partial<DragFieldPayload>
      if (typeof parsed.table === 'string' && typeof parsed.name === 'string' && (parsed.kind === 'column' || parsed.kind === 'measure')) {
        return parsed as DragFieldPayload
      }
    } catch {
      return null
    }
    return null
  }

  function hasFieldDrag(e: DragEvent): boolean {
    return !!e.dataTransfer && Array.from(e.dataTransfer.types).includes(FIELD_DRAG_MIME)
  }

  const pageBinding = $derived(
    page?.binding ?? { bindingType: 'normal', crossReport: false, keepAllFilters: true, fields: [] },
  )
  const tooltipPages = $derived(pages.filter((p) => p.binding?.bindingType === 'tooltip'))
  const flatBookmarks = $derived(bookmarks)
  const ACTION_TYPES = [
    { value: 'Back', label: 'Back' },
    { value: 'Bookmark', label: 'Bookmark' },
    { value: 'Drillthrough', label: 'Drill through' },
    { value: 'PageNavigation', label: 'Page navigation' },
    { value: 'Qna', label: 'Q&A' },
    { value: 'WebUrl', label: 'Web URL' },
    { value: 'ApplyAllSlicers', label: 'Apply all slicers' },
    { value: 'ClearAllSlicers', label: 'Clear all slicers' },
  ]

  function updateBinding(patch: Partial<{
    bindingType: 'normal' | 'tooltip' | 'drillthrough'
    fields: Array<{ table: string; field: string; fieldKind?: string }>
    crossReport: boolean
    keepAllFilters: boolean
  }>) {
    if (!onsetpagebinding) return
    const curType = (pageBinding.bindingType === 'tooltip' || pageBinding.bindingType === 'drillthrough' ? pageBinding.bindingType : 'normal') as 'normal' | 'tooltip' | 'drillthrough'
    onsetpagebinding({
      bindingType: patch.bindingType ?? curType,
      fields: patch.fields ?? pageBinding.fields.map((f) => ({ table: f.table, field: f.field, fieldKind: f.fieldKind })),
      crossReport: patch.crossReport ?? pageBinding.crossReport,
      keepAllFilters: patch.keepAllFilters ?? pageBinding.keepAllFilters,
    })
  }

  function updateAction(patch: Partial<{
    enabled: boolean
    actionType: string
    targetPage: string | null
    bookmarkId: string | null
    webUrl: string | null
    tooltip: string | null
  }>) {
    if (!onsetvisualaction) return
    const cur = visual?.action
    onsetvisualaction({
      enabled: patch.enabled ?? cur?.enabled ?? false,
      actionType: patch.actionType ?? cur?.actionType ?? 'Back',
      targetPage: patch.targetPage !== undefined ? patch.targetPage : (cur?.targetPage ?? null),
      bookmarkId: patch.bookmarkId !== undefined ? patch.bookmarkId : (cur?.bookmarkId ?? null),
      webUrl: patch.webUrl !== undefined ? patch.webUrl : (cur?.webUrl ?? null),
      tooltip: patch.tooltip !== undefined ? patch.tooltip : (cur?.tooltip ?? null),
    })
  }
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

  let appliedCfRaw: Record<string, unknown> = {}

  function cfCacheKey(container: boolean, card: string, property: string): string {
    return `${visual?.id ?? 0}:${container ? 1 : 0}:${card}:${property}`
  }

  function payloadToRawExpr(payload: CfApplyPayload): unknown {
    if (payload.mode === 'dataBars') {
      return {
        positiveColor: payload.positiveColor,
        negativeColor: payload.negativeColor,
        axisColor: payload.axisColor,
        reverseDirection: payload.reverseDirection,
        hideText: payload.hideText,
        minValue: payload.minValue,
        maxValue: payload.maxValue,
      }
    }
    const fieldExpr =
      payload.table && payload.field
        ? payload.isMeasure
          ? { Measure: { Expression: { SourceRef: { Entity: payload.table } }, Property: payload.field } }
          : { Column: { Expression: { SourceRef: { Entity: payload.table } }, Property: payload.field } }
        : undefined
    if (payload.mode === 'fieldValue') return { solid: { color: { expr: fieldExpr } } }
    if (payload.mode === 'gradient') {
      const stop = (s?: { color: string; value?: number }) =>
        s
          ? {
              color: { Literal: { Value: `'${s.color}'` } },
              ...(s.value !== undefined ? { value: { Literal: { Value: `${s.value}D` } } } : {}),
            }
          : undefined
      const gradBody = {
        min: stop(payload.min),
        ...(payload.mid ? { mid: stop(payload.mid) } : {}),
        max: stop(payload.max),
        ...(payload.nullStrategy
          ? {
              nullColoringStrategy: {
                strategy: payload.nullStrategy,
                ...(payload.nullColor ? { color: { Literal: { Value: `'${payload.nullColor}'` } } } : {}),
              },
            }
          : {}),
      }
      return {
        solid: {
          color: {
            expr: {
              FillRule: {
                Input: fieldExpr,
                FillRule: payload.mid ? { linearGradient3: gradBody } : { linearGradient2: gradBody },
              },
            },
          },
        },
      }
    }
    const opMap: Record<string, number> = { '=': 0, '>': 1, '>=': 2, '<': 3, '<=': 4 }
    return {
      solid: {
        color: {
          expr: {
            Conditional: {
              Cases: (payload.cases ?? []).map((c) => ({
                Condition: {
                  Comparison: {
                    ComparisonKind: opMap[c.operator] ?? 2,
                    Left: fieldExpr,
                    Right: { Literal: { Value: typeof c.value === 'number' ? `${c.value}D` : `'${String(c.value)}'` } },
                  },
                },
                Value: { Literal: { Value: `'${c.color ?? c.icon ?? ''}'` } },
              })),
              ...(payload.defaultValue ? { DefaultValue: { Literal: { Value: `'${payload.defaultValue}'` } } } : {}),
            },
          },
        },
      },
    }
  }

  function highlightParts(text: string, query: string): Array<{ text: string; match: boolean }> {
    const trimmed = query.trim()
    if (!trimmed) return [{ text, match: false }]
    const lowerText = text.toLowerCase()
    const lowerQuery = trimmed.toLowerCase()
    const out: Array<{ text: string; match: boolean }> = []
    let idx = 0
    while (idx < text.length) {
      const hit = lowerText.indexOf(lowerQuery, idx)
      if (hit === -1) {
        out.push({ text: text.slice(idx), match: false })
        break
      }
      if (hit > idx) {
        out.push({ text: text.slice(idx, hit), match: false })
      }
      out.push({ text: text.slice(hit, hit + trimmed.length), match: true })
      idx = hit + trimmed.length
    }
    return out
  }

  function resolveControlKind(p: CatalogProp): ControlKindOut {
    if (p.controlKind) return p.controlKind
    if (p.kind === 'bool') return { kind: 'toggle' }
    if (p.kind === 'fill.solid.color') return { kind: 'color' }
    if (p.kind === 'numeric' || p.kind === 'integer' || p.kind === 'formatting.fontSize') {
      return { kind: 'number' }
    }
    if (p.kind === 'dataBars' || p.kind === 'fillRule') return { kind: 'fxColor' }
    if (p.kind === 'icon') return { kind: 'fxIcon' }
    return { kind: 'text' }
  }

  function isFxOnlyControl(p: CatalogProp, ctrl: ControlKindOut): boolean {
    return (
      ctrl.kind === 'fxColor' ||
      ctrl.kind === 'fxText' ||
      ctrl.kind === 'fxIcon' ||
      ctrl.kind === 'fxUrl' ||
      p.kind === 'dataBars' ||
      p.kind === 'icon' ||
      p.kind === 'fillRule'
    )
  }

  const ANALYTICS_KIND_LABELS: Record<AnalyticsKindParam, string> = {
    constant: 'Constant line',
    min: 'Min line',
    max: 'Max line',
    average: 'Average line',
    median: 'Median line',
    percentile: 'Percentile line',
    trend: 'Trend line',
    errorBars: 'Error bars',
    forecast: 'Forecast',
    anomalies: 'Find anomalies',
  }

  const ANALYTICS_LINE_STYLES = [
    { value: 'solid', label: 'Solid' },
    { value: 'dashed', label: 'Dashed' },
    { value: 'dotted', label: 'Dotted' },
  ]

  const CONFIDENCE_OPTIONS = [
    { value: '0.75', label: '75%' },
    { value: '0.85', label: '85%' },
    { value: '0.9', label: '90%' },
    { value: '0.95', label: '95%' },
    { value: '0.99', label: '99%' },
  ]

  function isSingletonAnalyticsKind(kind: AnalyticsKindParam): boolean {
    return kind === 'errorBars' || kind === 'forecast' || kind === 'anomalies'
  }

  function defaultAnalyticsConfig(kind: AnalyticsKindParam): Record<string, unknown> {
    const defaultColor = themeColors[0] ?? CY26SU08_DEFAULTS.maximum
    switch (kind) {
      case 'constant':
        return { displayName: 'Constant line', value: 0, color: defaultColor, transparency: 0, style: 'dashed', dataLabel: false }
      case 'percentile':
        return { displayName: 'Percentile line', percentile: 50, color: defaultColor, transparency: 0, style: 'dashed', dataLabel: false }
      case 'errorBars':
        return { enabled: true, type: 'byField', color: CY26SU08_DEFAULTS.axis, transparency: 0, showBand: false }
      case 'forecast':
        return { forecastLength: 10, ignoreLast: 0, confidenceLevel: 0.95, color: defaultColor, transparency: 25 }
      case 'anomalies':
        return { sensitivity: 70, color: CY26SU08_DEFAULTS.swatches[7], expectedRangeColor: CY26SU08_DEFAULTS.minimum, transparency: 20 }
      default:
        return { displayName: ANALYTICS_KIND_LABELS[kind], color: defaultColor, transparency: 0, style: 'dashed', dataLabel: false }
    }
  }

  function cfgStr(cfg: Record<string, unknown>, key: string, fallback = ''): string {
    const v = cfg[key]
    return typeof v === 'string' ? v.replace(/^'|'$/g, '') : fallback
  }

  function cfgNum(cfg: Record<string, unknown>, key: string, fallback: number): number {
    const v = cfg[key]
    return typeof v === 'number' && Number.isFinite(v) ? v : fallback
  }

  function cfgBool(cfg: Record<string, unknown>, key: string, fallback = false): boolean {
    const v = cfg[key]
    return typeof v === 'boolean' ? v : fallback
  }

  async function loadAnalytics() {
    if (!visual || !resolvedDocId || !ops.hasBackend) {
      analyticsData = null
      return
    }
    const mine = ++analyticsSeq
    analyticsLoading = true
    analyticsError = null
    const r = await ops.ops.reportVisualAnalyticsList({
      docId: resolvedDocId,
      report: reportName ?? null,
      pageId: page?.id ?? null,
      visualId: visual.id,
    })
    if (mine !== analyticsSeq) return
    analyticsLoading = false
    if (r.ok) {
      analyticsData = r.value
    } else {
      analyticsData = null
      analyticsError = r.error
    }
  }

  $effect(() => {
    const wanted = tab === 'analytics'
    const vid = visual?.id ?? null
    const did = resolvedDocId
    if (!wanted || vid == null || !did) return
    void loadAnalytics()
  })

  async function upsertAnalyticsItem(kind: AnalyticsKindParam, id: string | null, config: Record<string, unknown>) {
    if (!visual || !resolvedDocId || !canEdit) return
    analyticsError = null
    const r = await ops.ops.reportVisualAnalyticsUpsert({
      docId: resolvedDocId,
      report: reportName ?? null,
      pageId: page?.id ?? null,
      visualId: visual.id,
      kind,
      id,
      config: config as never,
    })
    if (!r.ok) {
      analyticsError = r.error
      return
    }
    await loadAnalytics()
  }

  async function deleteAnalyticsItem(kind: AnalyticsKindParam, id: string | null) {
    if (!visual || !resolvedDocId || !canEdit) return
    analyticsError = null
    const r = await ops.ops.reportVisualAnalyticsDelete({
      docId: resolvedDocId,
      report: reportName ?? null,
      pageId: page?.id ?? null,
      visualId: visual.id,
      kind,
      id,
    })
    if (!r.ok) {
      analyticsError = r.error
      return
    }
    await loadAnalytics()
  }

  function singletonItemFor(kind: AnalyticsKindParam): AnalyticsItemOut | null {
    if (!analyticsData) return null
    if (kind === 'errorBars') return analyticsData.errorBars ?? null
    if (kind === 'forecast') return analyticsData.forecast ?? null
    if (kind === 'anomalies') return analyticsData.anomalies ?? null
    return null
  }

  function linesForKind(kind: AnalyticsKindParam): AnalyticsLineOut[] {
    return analyticsData?.lines.filter((l) => l.kind === kind) ?? []
  }

  function openFx(card: CatalogCard, prop: CatalogProp) {
    const container = formatTab === 'general'
    const firstField = visual?.fields?.[0]
    const isTextField = firstField ? firstField.kind !== 'measure' && firstField.aggregation == null : false
    cfTarget = {
      container,
      card: card.name,
      cardLabel: card.label,
      property: prop.name,
      propertyLabel: prop.label,
      kind: prop.kind,
      currentRawValue: appliedCfRaw[cfCacheKey(container, card.name, prop.name)],
      isTextField,
    }
    cfOpen = true
  }
</script>

<div class="viz">
  <div class="tabs">
    <Text role="title" as="span">{tab === 'build' ? 'Build visual' : tab === 'format' ? 'Format visual' : 'Analytics'}</Text>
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
      <Tooltip text="Analytics">
        <div class="tab-icon" class:active={tab === 'analytics'}>
          <IconButton
            icon="analytics"
            label="Analytics"
            iconSize="lg"
            pressed={tab === 'analytics'}
            onclick={() => (tab = 'analytics')}
          />
        </div>
      </Tooltip>
    </div>
  </div>

  {#if tab === 'build'}
    <!-- design: allow-start(primitive/bypass, grade de ícones da galeria de tipos de visuais) -->
    <div class="gallery" role="list" aria-label="Visual types">
      {#each GALLERY as g (g.label)}
        <div role="listitem">
          <Tooltip text={entry === g ? `${g.label} (selected visual)` : canEdit ? (visual ? `Switch to ${g.label}` : `Insert ${g.label}`) : g.label}>
            <button
              type="button"
              class="tile dc-focus-ring"
              class:current={entry === g}
              disabled={!canEdit}
              aria-label={g.label}
              onclick={() => (visual ? onsettype?.(g.types[0]) : oncreatevisual?.(g.types[0]))}
            >
              <Icon name={g.icon} size="lg" />
            </button>
          </Tooltip>
        </div>
      {/each}
      <div role="listitem">
        <Tooltip text={canEdit ? 'Get more visuals (.pbiviz)' : `Get more visuals — ${NOT_AVAILABLE}`}>
          <button
            type="button"
            class="tile dc-focus-ring"
            disabled={!canEdit}
            aria-label="Get more visuals"
            onclick={() => onmorevisuals?.()}
          >
            <Icon name="more" size="lg" />
          </button>
        </Tooltip>
      </div>
    </div>
    <!-- design: allow-end -->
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
            class:drop-over={dragOverWell === role}
            ondragover={(e) => {
              if (!canEdit) return
              if (dragSource || hasFieldDrag(e)) {
                e.preventDefault()
                dragOverWell = role
              }
            }}
            ondragleave={() => {
              if (dragOverWell === role) dragOverWell = null
            }}
            ondrop={(e) => {
              dragOverWell = null
              if (!canEdit) return
              if (dragSource) {
                e.preventDefault()
                const src = dragSource
                dragSource = null
                onmovefield?.(src.role, src.index, role)
                return
              }
              const dropped = readDroppedField(e)
              if (dropped) {
                e.preventDefault()
                onaddfield?.(role, dropped.table, dropped.name, dropped.kind === 'measure')
              }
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
      <div class="toggle-row">
        <Text role="label" shade="muted">Cross-report</Text>
        <Switch
          label=""
          checked={pageBinding.crossReport}
          disabled={!canEdit || !onsetpagebinding}
          onchange={(checked) =>
            updateBinding({
              bindingType: pageBinding.bindingType === 'normal' ? 'drillthrough' : (pageBinding.bindingType as 'tooltip' | 'drillthrough'),
              crossReport: checked,
            })}
        />
      </div>
      <div class="toggle-row">
        <Text role="label" shade="muted">Keep all filters</Text>
        <Switch
          label=""
          checked={pageBinding.keepAllFilters}
          disabled={!canEdit || !onsetpagebinding}
          onchange={(checked) =>
            updateBinding({
              bindingType: pageBinding.bindingType === 'normal' ? 'drillthrough' : (pageBinding.bindingType as 'tooltip' | 'drillthrough'),
              keepAllFilters: checked,
            })}
        />
      </div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="drop"
        class:drop-over={dragOverDrill}
        ondragover={(e) => {
          if (canEdit && onsetpagebinding && hasFieldDrag(e)) {
            e.preventDefault()
            dragOverDrill = true
          }
        }}
        ondragleave={() => (dragOverDrill = false)}
        ondrop={(e) => {
          dragOverDrill = false
          if (!canEdit || !onsetpagebinding) return
          const dropped = readDroppedField(e)
          if (!dropped) return
          e.preventDefault()
          const next = [
            ...pageBinding.fields.filter((f) => !(f.table === dropped.table && f.field === dropped.name)),
            { table: dropped.table, field: dropped.name, fieldKind: dropped.kind },
          ]
          updateBinding({
            bindingType: pageBinding.bindingType === 'tooltip' ? 'tooltip' : 'drillthrough',
            fields: next,
          })
        }}
      >
        {#if pageBinding.fields.length === 0}
          <Text role="label" shade="faint">Add drill-through fields here</Text>
        {:else}
          <div class="drill-chips">
            {#each pageBinding.fields as df, i (`${df.table}.${df.field}`)}
              <div class="chip-wrap">
                <span class="chip-name">{df.field}</span>
                {#if canEdit && onsetpagebinding}
                  <IconButton
                    icon="close"
                    label={`Remove ${df.field}`}
                    size="sm"
                    iconSize="sm"
                    onclick={() => {
                      const next = pageBinding.fields.filter((_, idx) => idx !== i)
                      updateBinding({
                        bindingType: next.length === 0 && pageBinding.bindingType === 'drillthrough' ? 'normal' : (pageBinding.bindingType as 'normal' | 'tooltip' | 'drillthrough'),
                        fields: next,
                      })
                    }}
                  />
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {:else if tab === 'format'}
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
          <details class="card" open>
            <summary>Page information</summary>
            <div class="prop-list">
              <div class="prop-row">
                <span class="prop-label">Page type</span>
                <div class="prop-control">
                  <Select
                    size="sm"
                    ariaLabel="Page type"
                    value={pageBinding.bindingType}
                    disabled={!canEdit || !onsetpagebinding}
                    options={[
                      { value: 'normal', label: 'Standard' },
                      { value: 'tooltip', label: 'Tooltip' },
                      { value: 'drillthrough', label: 'Drillthrough' },
                    ]}
                    onchange={(val) => updateBinding({ bindingType: val as 'normal' | 'tooltip' | 'drillthrough' })}
                  />
                </div>
              </div>
            </div>
          </details>
          {#each activeCatalogCards as c (c.name)}
            <details class="card" open={q !== '' || openCards[c.name]} ontoggle={(e) => (openCards[c.name] = (e.currentTarget as HTMLDetailsElement).open)}>
              <summary>
                <Tooltip text={c.name}>
                  {#each highlightParts(c.label, q) as seg, i (i)}
                    {#if seg.match}<mark class="search-hit">{seg.text}</mark>{:else}{seg.text}{/if}
                  {/each}
                </Tooltip>
              </summary>
              <div class="prop-list">
                {#each c.properties as p (p.name)}
                  {@const ctrl = resolveControlKind(p)}
                  <div class="prop-row">
                    <span class="prop-label">
                      {#each highlightParts(p.label, q) as seg, i (i)}
                        {#if seg.match}<mark class="search-hit">{seg.text}</mark>{:else}{seg.text}{/if}
                      {/each}
                    </span>
                    <div class="prop-control">
                      {#if ctrl.kind === 'toggle'}
                        <Checkbox
                          label=""
                          checked={p.defaultHint === 'true'}
                          disabled={!canEdit}
                          onchange={(checked) => onsetpageformat?.(c.name, p.name, checked, false)}
                        />
                      {:else if ctrl.kind === 'color'}
                        <ColorPicker
                          value={p.defaultHint ?? '#FFFFFF'}
                          themeColors={themeColors.length > 0 ? themeColors : undefined}
                          bind:recentColors
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(color) => onsetpageformat?.(c.name, p.name, color, true)}
                        />
                      {:else if ctrl.kind === 'font'}
                        <FontPicker
                          value={p.defaultHint ?? 'Segoe UI'}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(font) => onsetpageformat?.(c.name, p.name, font, false)}
                        />
                      {:else if ctrl.kind === 'slider'}
                        <SliderField
                          min={ctrl.min}
                          max={ctrl.max}
                          step={ctrl.step}
                          unit={p.unit ?? undefined}
                          value={p.defaultHint != null && Number.isFinite(Number(p.defaultHint)) ? Number(p.defaultHint) : ctrl.min}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetpageformat?.(c.name, p.name, val, false)}
                        />
                      {:else if ctrl.kind === 'enum'}
                        <EnumSelect
                          options={ctrl.options}
                          value={p.defaultHint ?? ctrl.options[0]?.value ?? ''}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetpageformat?.(c.name, p.name, val, false)}
                        />
                      {:else if ctrl.kind === 'image'}
                        <ImagePicker
                          value={p.defaultHint ?? ''}
                          resources={imageResources}
                          docId={resolvedDocId}
                          report={reportName}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetpageformat?.(c.name, p.name, val, false)}
                        />
                      {:else if ctrl.kind === 'number'}
                        <NumberField
                          ariaLabel={p.label}
                          unit={p.unit ?? undefined}
                          disabled={!canEdit}
                          onchange={(val) => onsetpageformat?.(c.name, p.name, Number(val), false)}
                        />
                      {:else}
                        <TextField
                          ariaLabel={p.label}
                          size="sm"
                          disabled={!canEdit}
                          placeholder={p.defaultHint ?? ''}
                          onchange={(e) => onsetpageformat?.(c.name, p.name, e.currentTarget.value, false)}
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
        {#if formatTab === 'general'}
          {@const act = visual.action}
          {@const tipCfg = visual.tooltipConfig}
          {#if onsetvisualaction && (visual.visualType === 'actionButton' || visual.visualType === 'shape' || visual.visualType === 'basicShape' || visual.visualType === 'image' || act)}
            <details class="card" open={!!act?.enabled}>
              <summary>Action</summary>
              <div class="prop-list">
                <div class="prop-row">
                  <span class="prop-label">Enabled</span>
                  <div class="prop-control">
                    <Switch
                      label=""
                      checked={act?.enabled ?? false}
                      disabled={!canEdit}
                      onchange={(checked) => updateAction({ enabled: checked })}
                    />
                  </div>
                </div>
                <div class="prop-row">
                  <span class="prop-label">Type</span>
                  <div class="prop-control">
                    <Select
                      size="sm"
                      ariaLabel="Action type"
                      value={act?.actionType ?? 'Back'}
                      disabled={!canEdit}
                      options={ACTION_TYPES}
                      onchange={(val) => updateAction({ enabled: true, actionType: val })}
                    />
                  </div>
                </div>
                {#if act?.actionType === 'PageNavigation' || act?.actionType === 'Drillthrough'}
                  <div class="prop-row">
                    <span class="prop-label">Destination</span>
                    <div class="prop-control">
                      <Select
                        size="sm"
                        ariaLabel="Destination page"
                        value={act?.targetPage ?? ''}
                        disabled={!canEdit}
                        options={[
                          { value: '', label: 'None' },
                          ...pages.map((p) => ({ value: p.name, label: p.displayName })),
                        ]}
                        onchange={(val) => updateAction({ targetPage: val || null })}
                      />
                    </div>
                  </div>
                {:else if act?.actionType === 'Bookmark'}
                  <div class="prop-row">
                    <span class="prop-label">Bookmark</span>
                    <div class="prop-control">
                      <Select
                        size="sm"
                        ariaLabel="Target bookmark"
                        value={act?.bookmarkId ?? ''}
                        disabled={!canEdit}
                        options={[
                          { value: '', label: 'None' },
                          ...flatBookmarks.map((b) => ({ value: b.name, label: b.displayName || b.name })),
                        ]}
                        onchange={(val) => updateAction({ bookmarkId: val || null })}
                      />
                    </div>
                  </div>
                {:else if act?.actionType === 'WebUrl'}
                  <div class="prop-row">
                    <span class="prop-label">Web URL</span>
                    <div class="prop-control">
                      <TextField
                        size="sm"
                        ariaLabel="Web URL"
                        value={act?.webUrl ?? ''}
                        placeholder="https://..."
                        disabled={!canEdit}
                        onchange={(e) => updateAction({ webUrl: e.currentTarget.value.trim() || null })}
                      />
                    </div>
                  </div>
                {/if}
                <div class="prop-row">
                  <span class="prop-label">Tooltip</span>
                  <div class="prop-control">
                    <TextField
                      size="sm"
                      ariaLabel="Action tooltip"
                      value={act?.tooltip ?? ''}
                      placeholder="Tooltip text"
                      disabled={!canEdit}
                      onchange={(e) => updateAction({ tooltip: e.currentTarget.value.trim() || null })}
                    />
                  </div>
                </div>
              </div>
            </details>
          {/if}
          {#if onsetvisualtooltip}
            <details class="card" open={tipCfg?.mode === 'reportPage'}>
              <summary>Tooltips</summary>
              <div class="prop-list">
                <div class="prop-row">
                  <span class="prop-label">Type</span>
                  <div class="prop-control">
                    <Select
                      size="sm"
                      ariaLabel="Tooltip mode"
                      value={tipCfg?.mode ?? 'default'}
                      disabled={!canEdit}
                      options={[
                        { value: 'default', label: 'Default' },
                        { value: 'reportPage', label: 'Report page' },
                        { value: 'off', label: 'Off' },
                      ]}
                      onchange={(val) =>
                        onsetvisualtooltip({
                          mode: val as 'default' | 'reportPage' | 'off',
                          tooltipPage: val === 'reportPage' ? (tipCfg?.tooltipPage ?? null) : null,
                        })}
                    />
                  </div>
                </div>
                {#if (tipCfg?.mode ?? 'default') === 'reportPage'}
                  <div class="prop-row">
                    <span class="prop-label">Page</span>
                    <div class="prop-control">
                      <Select
                        size="sm"
                        ariaLabel="Tooltip page"
                        value={tipCfg?.tooltipPage ?? ''}
                        disabled={!canEdit}
                        options={[
                          { value: '', label: 'Auto' },
                          ...tooltipPages.map((p) => ({ value: p.name, label: p.displayName })),
                        ]}
                        onchange={(val) => onsetvisualtooltip({ mode: 'reportPage', tooltipPage: val || null })}
                      />
                    </div>
                  </div>
                {/if}
              </div>
            </details>
          {/if}
        {/if}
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
              <summary>
                <Tooltip text={c.name}>
                  {#each highlightParts(c.label, q) as seg, i (i)}
                    {#if seg.match}<mark class="search-hit">{seg.text}</mark>{:else}{seg.text}{/if}
                  {/each}
                </Tooltip>
              </summary>
              <div class="prop-list">
                {#each c.properties as p (p.name)}
                  {@const cur = currentPropValue(c.name, p.name)}
                  {@const ctrl = resolveControlKind(p)}
                  {@const hasCf = Boolean(appliedCfRaw[cfCacheKey(formatTab === 'general', c.name, p.name)])}
                  <div class="prop-row">
                    <span class="prop-label" title={p.name}>
                      {#each highlightParts(p.label, q) as seg, i (i)}
                        {#if seg.match}<mark class="search-hit">{seg.text}</mark>{:else}{seg.text}{/if}
                      {/each}
                    </span>
                    <div class="prop-control">
                      {#if ctrl.kind === 'toggle'}
                        <Checkbox
                          label=""
                          checked={cur.set ? cur.value === 'true' : p.defaultHint === 'true'}
                          disabled={!canEdit}
                          onchange={(checked) => onsetformat?.(formatTab === 'general', c.name, p.name, checked, false)}
                        />
                      {:else if isFxOnlyControl(p, ctrl)}
                        <Button variant="secondary" size="sm" disabled={!canEdit} onclick={() => openFx(c, p)}>
                          Configure fx
                        </Button>
                      {:else if ctrl.kind === 'color'}
                        <ColorPicker
                          value={cur.set && cur.value ? cur.value : (p.defaultHint ?? '#118DFF')}
                          themeColors={themeColors.length > 0 ? themeColors : undefined}
                          bind:recentColors
                          supportsFx={p.supportsFx}
                          hasFx={hasCf}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(color) => onsetformat?.(formatTab === 'general', c.name, p.name, color, true)}
                          onfx={() => openFx(c, p)}
                        />
                      {:else if ctrl.kind === 'font'}
                        <FontPicker
                          value={cur.set && cur.value ? cur.value : (p.defaultHint ?? 'Segoe UI')}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(font) => onsetformat?.(formatTab === 'general', c.name, p.name, font, false)}
                        />
                      {:else if ctrl.kind === 'slider'}
                        <SliderField
                          min={ctrl.min}
                          max={ctrl.max}
                          step={ctrl.step}
                          unit={p.unit ?? undefined}
                          value={cur.set && Number.isFinite(Number(cur.value)) ? Number(cur.value) : (p.defaultHint != null && Number.isFinite(Number(p.defaultHint)) ? Number(p.defaultHint) : ctrl.min)}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetformat?.(formatTab === 'general', c.name, p.name, val, false)}
                        />
                      {:else if ctrl.kind === 'enum'}
                        <EnumSelect
                          options={ctrl.options}
                          value={cur.set ? cur.value : (p.defaultHint ?? ctrl.options[0]?.value ?? '')}
                          supportsFx={p.supportsFx}
                          hasFx={hasCf}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetformat?.(formatTab === 'general', c.name, p.name, val, false)}
                          onfx={() => openFx(c, p)}
                        />
                      {:else if ctrl.kind === 'image'}
                        <ImagePicker
                          value={cur.value}
                          resources={imageResources}
                          docId={resolvedDocId}
                          report={reportName}
                          disabled={!canEdit}
                          ariaLabel={p.label}
                          onchange={(val) => onsetformat?.(formatTab === 'general', c.name, p.name, val, false)}
                        />
                      {:else if ctrl.kind === 'number'}
                        <NumberField
                          ariaLabel={p.label}
                          unit={p.unit ?? undefined}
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
                          placeholder={p.defaultHint ?? ''}
                          onchange={(e) => onsetformat?.(formatTab === 'general', c.name, p.name, e.currentTarget.value, false)}
                        />
                      {/if}
                      {#if p.supportsFx && ctrl.kind !== 'color' && ctrl.kind !== 'enum' && !isFxOnlyControl(p, ctrl)}
                        <Tooltip text="Conditional formatting (fx)">
                          <Button variant={hasCf ? 'primary' : 'subtle'} size="sm" disabled={!canEdit} onclick={() => openFx(c, p)}>fx</Button>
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
  {:else}
    <div class="analytics">
      {#if !visual}
        <EmptyState title="Select a visual on the canvas to configure analytics." />
      {:else if analyticsError}
        <Notice tone="bad">{analyticsError}</Notice>
      {:else if analyticsLoading && !analyticsData}
        <EmptyState title="Loading…" />
      {:else if !analyticsData || analyticsData.supportedKinds.length === 0}
        <EmptyState title="Analytics is not available for this visual type." />
      {:else}
        {#each analyticsData.supportedKinds as aKind (aKind)}
          {@const singleton = isSingletonAnalyticsKind(aKind) ? singletonItemFor(aKind) : null}
          {@const items = isSingletonAnalyticsKind(aKind) ? [] : linesForKind(aKind)}
          <details class="card" open={Boolean(singleton) || items.length > 0}>
            <summary>
              <span class="analytics-summary">
                <span>{ANALYTICS_KIND_LABELS[aKind]}</span>
                {#if !isSingletonAnalyticsKind(aKind) && items.length > 0}
                  <span class="analytics-count">{items.length}</span>
                {:else if singleton}
                  <span class="analytics-count">On</span>
                {/if}
              </span>
            </summary>
            <div class="prop-list">
              {#if isSingletonAnalyticsKind(aKind)}
                {#if !singleton}
                  <div class="analytics-add-row">
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={!canEdit}
                      onclick={() => void upsertAnalyticsItem(aKind, null, defaultAnalyticsConfig(aKind))}
                    >
                      + Add {ANALYTICS_KIND_LABELS[aKind].toLowerCase()}
                    </Button>
                  </div>
                {:else}
                  {@const cfg = singleton.config as unknown as Record<string, unknown>}
                  <div class="analytics-item">
                    <div class="analytics-item-head">
                      <Text role="label" shade="muted">{ANALYTICS_KIND_LABELS[aKind]}</Text>
                      <IconButton
                        icon="close"
                        label={`Remove ${ANALYTICS_KIND_LABELS[aKind]}`}
                        size="sm"
                        iconSize="sm"
                        disabled={!canEdit}
                        onclick={() => void deleteAnalyticsItem(aKind, singleton.id)}
                      />
                    </div>
                    {#if aKind === 'forecast'}
                      <div class="prop-row">
                        <span class="prop-label">Forecast length</span>
                        <NumberField
                          ariaLabel="Forecast length"
                          min={1}
                          value={cfgNum(cfg, 'forecastLength', 10)}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem('forecast', singleton.id, { ...cfg, forecastLength: Math.max(1, Number(v) || 1) })}
                        />
                      </div>
                      <div class="prop-row">
                        <span class="prop-label">Ignore last</span>
                        <NumberField
                          ariaLabel="Ignore last"
                          min={0}
                          max={500}
                          value={cfgNum(cfg, 'ignoreLast', 0)}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem('forecast', singleton.id, { ...cfg, ignoreLast: Math.max(0, Math.min(500, Number(v) || 0)) })}
                        />
                      </div>
                      <div class="prop-row">
                        <span class="prop-label">Confidence interval</span>
                        <EnumSelect
                          ariaLabel="Confidence interval"
                          options={CONFIDENCE_OPTIONS}
                          value={String(cfgNum(cfg, 'confidenceLevel', 0.95))}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem('forecast', singleton.id, { ...cfg, confidenceLevel: Number(v) || 0.95 })}
                        />
                      </div>
                      <div class="prop-row">
                        <span class="prop-label">Seasonality (optional)</span>
                        <NumberField
                          ariaLabel="Seasonality"
                          min={2}
                          value={typeof cfg.seasonality === 'number' ? cfg.seasonality : ''}
                          disabled={!canEdit}
                          onchange={(v) => {
                            const n = Number(v)
                            const next = { ...cfg }
                            if (String(v).trim() !== '' && Number.isFinite(n) && n >= 2) {
                              next.seasonality = n
                            } else {
                              delete next.seasonality
                            }
                            void upsertAnalyticsItem('forecast', singleton.id, next)
                          }}
                        />
                      </div>
                    {:else if aKind === 'anomalies'}
                      <div class="prop-row">
                        <span class="prop-label">Sensitivity</span>
                        <SliderField
                          ariaLabel="Anomaly sensitivity"
                          min={0}
                          max={100}
                          step={1}
                          unit="%"
                          value={cfgNum(cfg, 'sensitivity', 70)}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem('anomalies', singleton.id, { ...cfg, sensitivity: v })}
                        />
                      </div>
                      <div class="prop-row">
                        <span class="prop-label">Expected range color</span>
                        <ColorPicker
                          ariaLabel="Expected range color"
                          value={cfgStr(cfg, 'expectedRangeColor', '#DEEFFF')}
                          themeColors={themeColors.length > 0 ? themeColors : undefined}
                          bind:recentColors
                          disabled={!canEdit}
                          onchange={(c) => void upsertAnalyticsItem('anomalies', singleton.id, { ...cfg, expectedRangeColor: c })}
                        />
                      </div>
                    {:else if aKind === 'errorBars'}
                      <Checkbox
                        label="Enabled"
                        checked={cfgBool(cfg, 'enabled', true)}
                        disabled={!canEdit}
                        onchange={(checked) => void upsertAnalyticsItem('errorBars', singleton.id, { ...cfg, enabled: checked })}
                      />
                      <Checkbox
                        label="Show error band"
                        checked={cfgBool(cfg, 'showBand', false)}
                        disabled={!canEdit}
                        onchange={(checked) => void upsertAnalyticsItem('errorBars', singleton.id, { ...cfg, showBand: checked })}
                      />
                    {/if}
                    <div class="prop-row">
                      <span class="prop-label">Color</span>
                      <ColorPicker
                        ariaLabel={`${ANALYTICS_KIND_LABELS[aKind]} color`}
                        value={cfgStr(cfg, 'color', themeColors[0] ?? '#118DFF')}
                        themeColors={themeColors.length > 0 ? themeColors : undefined}
                        bind:recentColors
                        disabled={!canEdit}
                        onchange={(c) => void upsertAnalyticsItem(aKind, singleton.id, { ...cfg, color: c })}
                      />
                    </div>
                    <div class="prop-row">
                      <span class="prop-label">Transparency</span>
                      <SliderField
                        ariaLabel={`${ANALYTICS_KIND_LABELS[aKind]} transparency`}
                        min={0}
                        max={100}
                        step={1}
                        unit="%"
                        value={cfgNum(cfg, 'transparency', 0)}
                        disabled={!canEdit}
                        onchange={(v) => void upsertAnalyticsItem(aKind, singleton.id, { ...cfg, transparency: v })}
                      />
                    </div>
                  </div>
                {/if}
              {:else}
                {#each items as item (item.id)}
                  {@const cfg = item.config as unknown as Record<string, unknown>}
                  <div class="analytics-item">
                    <div class="analytics-item-head">
                      <TextField
                        size="sm"
                        ariaLabel="Line name"
                        value={cfgStr(cfg, 'displayName', ANALYTICS_KIND_LABELS[aKind])}
                        disabled={!canEdit}
                        onchange={(e) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, displayName: e.currentTarget.value.trim() || ANALYTICS_KIND_LABELS[aKind] })}
                      />
                      <IconButton
                        icon="close"
                        label={`Delete ${cfgStr(cfg, 'displayName', ANALYTICS_KIND_LABELS[aKind])}`}
                        size="sm"
                        iconSize="sm"
                        disabled={!canEdit}
                        onclick={() => void deleteAnalyticsItem(aKind, item.id)}
                      />
                    </div>
                    {#if aKind === 'constant'}
                      <div class="prop-row">
                        <span class="prop-label">Value</span>
                        <NumberField
                          ariaLabel="Constant value"
                          value={cfgNum(cfg, 'value', 0)}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, value: Number(v) || 0 })}
                        />
                      </div>
                    {:else if aKind === 'percentile'}
                      <div class="prop-row">
                        <span class="prop-label">Percentile</span>
                        <SliderField
                          ariaLabel="Percentile"
                          min={0}
                          max={100}
                          step={1}
                          unit="%"
                          value={cfgNum(cfg, 'percentile', 50)}
                          disabled={!canEdit}
                          onchange={(v) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, percentile: v })}
                        />
                      </div>
                    {/if}
                    <div class="prop-row">
                      <span class="prop-label">Color</span>
                      <ColorPicker
                        ariaLabel="Line color"
                        value={cfgStr(cfg, 'color', themeColors[0] ?? '#118DFF')}
                        themeColors={themeColors.length > 0 ? themeColors : undefined}
                        bind:recentColors
                        disabled={!canEdit}
                        onchange={(c) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, color: c })}
                      />
                    </div>
                    <div class="prop-row">
                      <span class="prop-label">Transparency</span>
                      <SliderField
                        ariaLabel="Line transparency"
                        min={0}
                        max={100}
                        step={1}
                        unit="%"
                        value={cfgNum(cfg, 'transparency', 0)}
                        disabled={!canEdit}
                        onchange={(v) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, transparency: v })}
                      />
                    </div>
                    <div class="prop-row">
                      <span class="prop-label">Style</span>
                      <EnumSelect
                        ariaLabel="Line style"
                        options={ANALYTICS_LINE_STYLES}
                        value={cfgStr(cfg, 'style', 'dashed')}
                        disabled={!canEdit}
                        onchange={(s) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, style: s })}
                      />
                    </div>
                    <Checkbox
                      label="Data label"
                      checked={cfgBool(cfg, 'dataLabel', false)}
                      disabled={!canEdit}
                      onchange={(checked) => void upsertAnalyticsItem(aKind, item.id, { ...cfg, dataLabel: checked })}
                    />
                  </div>
                {/each}
                <div class="analytics-add-row">
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={!canEdit}
                    onclick={() => void upsertAnalyticsItem(aKind, null, defaultAnalyticsConfig(aKind))}
                  >
                    + Add line
                  </Button>
                </div>
              {/if}
            </div>
          </details>
        {/each}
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
  {themeColors}
  onapply={(t, payload) => {
    appliedCfRaw[cfCacheKey(t.container, t.card, t.property)] = payloadToRawExpr(payload)
    onsetconditional?.(t, payload)
  }}
  onclear={(t) => {
    delete appliedCfRaw[cfCacheKey(t.container, t.card, t.property)]
    onclearconditional?.(t)
  }}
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
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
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

  .drop-over {
    border-color: var(--dc-accent-border);
    background-color: var(--dc-accent-soft);
  }

  .drill-chips {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    width: 100%;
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

  .search-hit {
    background-color: var(--dc-accent-soft);
    color: var(--dc-accent-text);
    border-radius: var(--dc-radius-sm);
    padding: 0 var(--dc-stroke-thin);
  }

  .analytics {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
  }

  .analytics-summary {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .analytics-count {
    font-size: var(--dc-type-caption-size);
    color: var(--dc-text-muted);
    font-weight: var(--dc-type-label-weight);
  }

  .analytics-item {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .analytics-item-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
  }

  .analytics-add-row {
    display: flex;
    justify-content: flex-start;
  }
</style>
