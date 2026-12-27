<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { toggleSelectionIds } from './lib/canvasLayout'
  import type { ExplainTarget } from './components/ai/ExplainPane.svelte'
  import type { AiSuggestedMeasure, AiSuggestedVisual } from './components/ai/AiAssistantPane.svelte'
  import type { HelpTopicId } from './components/help/HelpDialog.svelte'
  import CsvDialog from './components/CsvDialog.svelte'
  import DiagnosticsPanel from './components/DiagnosticsPanel.svelte'
  import DropOverlay from './components/DropOverlay.svelte'
  import PowerQueryDialog from './components/PowerQueryDialog.svelte'
  import { Button, Dialog, Icon, IconButton, NotificationBar, NumberField, Select, Spinner, Surface, Text, Toolbar, Tooltip } from './lib/craft'
  import { ColorPicker } from './components/format'
  import PropertiesPane, { type PropertyEdit } from './components/PropertiesPane.svelte'
  import RefreshPanel from './components/RefreshPanel.svelte'
  import RelationshipsDialog, { type RelationshipDraft } from './components/views/RelationshipsDialog.svelte'
  import ManageRolesDialog from './components/views/ManageRolesDialog.svelte'
  import NewParameterDialog from './components/views/NewParameterDialog.svelte'
  import QuickMeasureDialog from './components/views/QuickMeasureDialog.svelte'
  import CalcGroupDialog from './components/views/CalcGroupDialog.svelte'
  import QnaSetupDialog from './components/views/QnaSetupDialog.svelte'
  import Toasts, { type Toast } from './components/Toasts.svelte'
  import ViewAsDialog from './components/ViewAsDialog.svelte'
  import DataPane, { fieldKey, type DataTarget, type DragFieldPayload } from './components/panes/DataPane.svelte'
  import BookmarksPane from './components/panes/BookmarksPane.svelte'
  import FiltersPane from './components/panes/FiltersPane.svelte'
  import SelectionPane from './components/panes/SelectionPane.svelte'
  import VisualizationsPane from './components/panes/VisualizationsPane.svelte'
  import Backstage, { type BackstageSection, type ExportReportOptions } from './components/shell/Backstage.svelte'
  import FormulaBar from './components/shell/FormulaBar.svelte'
  import PageTabs from './components/shell/PageTabs.svelte'
  import Pane from './components/shell/Pane.svelte'
  import Ribbon from './components/shell/Ribbon.svelte'
  import StatusBar, { type DataStatus, type StatusZoom } from './components/shell/StatusBar.svelte'
  import TitleBar, { type QatAction, type SearchItem } from './components/shell/TitleBar.svelte'
  import ViewRail from './components/shell/ViewRail.svelte'
  import DaxQueryView, { newTab, type DaxTab } from './components/views/DaxQueryView.svelte'
  import ModelView from './components/views/ModelView.svelte'
  import ReportView from './components/views/ReportView.svelte'
  import TableView, { type TableInfo } from './components/views/TableView.svelte'
  import TmdlView from './components/views/TmdlView.svelte'
  import * as ai from './lib/ai'
  import * as backend from './lib/backend'
  import type { PageSizePresetParam } from './lib/ops.gen'
  import type {
    BlobMapDto,
    BookmarkOut,
    CanvasAction,
    CsvLoad,
    DocumentHistory,
    Edit,
    FilterSpec,
    MeasureDto,
    MeasureValue,
    ModelDiagramDto,
    ObjectDetailsDto,
    PageDto,
    RecentFileDto,
    RefreshSource,
    RenderedPage,
    SecurityRoles,
    SortClauseInput,
    TableDto,
    TableStatus,
    TextParagraphInput,
    TmdlViewDto,
    ViewAsResult,
    ViewAsState,
    VisualDto,
  } from './lib/backend'
  import {
    clipboardShortcut,
    computeClipboardStates,
    parseVisualClipboard,
    serializeVisualClipboard,
    type FocusedTextTarget,
    type FormatPainterSource,
  } from './lib/clipboard'
  import {
    activeTextControl,
    copyFromTextControl,
    cutFromTextControl,
    pasteIntoTextControl,
    probeFocusedTextTarget,
    readSystemClipboard,
    writeSystemClipboard,
  } from './lib/clipboardDom'
  import { applyProgress, applyReport, newRun, runProgress, stopRun, type RefreshRun } from './lib/data'
  import * as editing from './lib/editing'
  import { baseName, formatTimestamp, plural } from './lib/format'
  import { daxColumnRef, daxTableRef, ownerTables, type LoadedDocument, type SelectedId } from './lib/model'
  import { execute, ops, type AiPreviewParams, type AiStatusOut, type DataGroupSpecParam, type StructuredFormatParam } from './lib/ops'
  import SyncSlicersPane from './components/panes/SyncSlicersPane.svelte'
  import PerformanceAnalyzerPane from './components/panes/PerformanceAnalyzerPane.svelte'
  import VisualCalcBar, { type VisualCalcEntry } from './components/views/VisualCalcBar.svelte'
  import SparklineDialog, { type SparklineItem } from './components/views/SparklineDialog.svelte'
  import type { CfApplyPayload, CfTarget } from './components/views/ConditionalFormattingDialog.svelte'
  import { commands, events, type ColumnDto } from './lib/bindings'
  import { ModelChangeQueue } from './lib/modelDebounce'
  import ModelingDialogs, { type ModelingDialogRequest } from './components/views/ModelingDialogs.svelte'
  import ThemeDialogs, { type BuiltInThemeItem } from './components/views/ThemeDialogs.svelte'
  import EnterDataDialog from './components/views/EnterDataDialog.svelte'
  import GetDataDialog, { type LocalConnectorKind } from './components/views/GetDataDialog.svelte'
  import RecentSourcesDialog from './components/views/RecentSourcesDialog.svelte'
  import EditParametersDialog from './components/views/EditParametersDialog.svelte'
  import PowerQueryEditor from './components/views/PowerQueryEditor.svelte'
  import NetworkConnectorsDialog from './components/views/NetworkConnectorsDialog.svelte'
  import PublishDialog from './components/views/PublishDialog.svelte'
  import SensitivityDialog from './components/views/SensitivityDialog.svelte'
  import { governanceOps, type NetConnectorKind } from './lib/net'
  import type { RecentSourceEntry } from './lib/ops.gen'
  import { buildRibbon, type RibbonSelection } from './lib/ribbon'
  import { tabButtons, type MenuItem, type ViewId, type ZoomMode } from './lib/shell'
  import { visualKind } from './lib/visuals'

  // ---------------------------------------------------------------------------------------------
  // State
  // ---------------------------------------------------------------------------------------------

  // DTOs are replaced wholesale, never mutated: no deep reactivity needed.
  let doc = $state.raw<LoadedDocument | null>(null)
  let activeView = $state<ViewId>('report')
  let selected = $state<SelectedId>(null)
  let lastTableId = $state<number | null>(null)
  let details = $state.raw<ObjectDetailsDto | null>(null)
  let detailsLoading = $state(false)
  let detailsError = $state<string | null>(null)
  let busy = $state(false)
  let busyLabel = $state('')
  let dragActive = $state(false)
  let diagnosticsOpen = $state(false)
  let version = $state('')
  let status = $state<{ message: string; isError: boolean }>({ message: 'Ready', isError: false })
  let toasts = $state<Toast[]>([])

  // Shell: ribbon, backstage (File), panes.
  let ribbonTab = $state('home')
  let ribbonCollapsed = $state(false)
  let backstage = $state<BackstageSection | null>(null)
  let recent = $state.raw<RecentFileDto[]>([])
  let panes = $state({ filters: true, bookmarks: false, selection: false, properties: false, syncSlicers: false, performanceAnalyzer: false })
  let collapsed = $state({ filters: false, viz: false, data: false, bookmarks: false, selection: false, properties: false, explain: false, syncSlicers: false, performanceAnalyzer: false })
  let editInteractionsMode = $state(false)
  let mobileLayoutMode = $state(false)
  let visualsPaused = $state(false)
  let optimizationPreset = $state<'queryReduction' | 'interactivity' | 'customize'>('interactivity')
  let perfRecording = $state(false)
  let visualCalcOpen = $state(false)
  let visualCalcsByVisual = $state<Record<string, VisualCalcEntry[]>>({})
  let sparklineOpen = $state(false)
  let sparklinesByVisual = $state<Record<string, SparklineItem[]>>({})

  // Data session: table statuses, a version bumped on every data change, the refresh run.
  let statuses = $state.raw<TableStatus[]>([])
  let dataVersion = $state(0)
  let run = $state.raw<RefreshRun | null>(null)
  let refreshPanelOpen = $state(false)
  let blobMap = $state.raw<BlobMapDto | null>(null)
  let csvTarget = $state<{ table: string; reason: string | null } | null>(null)
  // The data shown comes from the PBIP local data cache (`.pbi/cache.abf`), loaded on open.
  let cacheNote = $state<{ asOf: string | null } | null>(null)
  // A template (PBIT) with parameters was refreshed on open with the values saved in it.
  let templateNote = $state(false)

  // Report view.
  let reportId = $state<number | null>(null)
  let pageId = $state<number | null>(null)
  let selectedVisualIds = $state<number[]>([])
  const selectedVisualId = $derived(selectedVisualIds.length > 0 ? selectedVisualIds[selectedVisualIds.length - 1] : null)
  let zoomMode = $state<ZoomMode>('fitPage')
  let zoomPercent = $state(100)
  let effectiveZoom = $state(100)
  let canvasMode = $state<'wireframe' | 'outline'>('wireframe')
  let pageFilters = $state.raw<FilterSpec | null>(null)
  let measureValues = $state.raw<Map<number, string> | null>(null)
  // Interactive canvas: the last render of the current page (selections, effective filters,
  // Reset to default), a render made outside the canvas, the page navigation history (Back
  // buttons) and a web link waiting for the user (never opened automatically).
  let canvasInfo = $state.raw<RenderedPage | null>(null)
  let canvasIncoming = $state.raw<RenderedPage | null>(null)
  let canvasFilters = $state.raw<FilterSpec | null>(null)
  /** Pages left by navigation and drillthrough, for Back (a cross-report drillthrough changes the report). */
  let navHistory = $state<{ report: number; page: number }[]>([])
  let webLink = $state<string | null>(null)
  let pageCanvasDialog = $state<{
    section: 'size' | 'background' | 'wallpaper'
    preset: PageSizePresetParam
    width: number
    height: number
    bgColor: string
    bgTransparency: number
    wpColor: string
    wpTransparency: number
  } | null>(null)
  // Bookmarks pane: the report's bookmarks (loaded when the pane opens), the last one applied and
  // the slideshow's position.
  let bookmarks = $state.raw<BookmarkOut[] | null>(null)
  let bookmarksError = $state<string | null>(null)
  let bookmarksKey: string | null = null
  let activeBookmark = $state<string | null>(null)
  let slideshow = $state<number | null>(null)
  let slideshowBar = $state<HTMLDivElement | null>(null)

  // Table view.
  let tableMode = $state<'grid' | 'schema'>('grid')
  let tableInfo = $state.raw<TableInfo | null>(null)
  let parsePeopleRequest = $state<string | null>(null)
  let tableView = $state<ReturnType<typeof TableView>>()

  // Model view.
  let diagram = $state.raw<ModelDiagramDto | null>(null)
  let modelZoom = $state(100)
  let modelFitToken = $state(0)

  // DAX query view (tabs survive view switches).
  let daxTabs = $state<DaxTab[]>([])
  let daxActive = $state(1)
  let daxSeq = 0
  let daxView = $state<ReturnType<typeof DaxQueryView>>()

  // TMDL view.
  let tmdl = $state.raw<TmdlViewDto | null>(null)
  let tmdlError = $state<string | null>(null)
  let tmdlLoading = $state(false)
  let tmdlPath = $state<string | null>(null)
  let tmdlView = $state<ReturnType<typeof TmdlView>>()

  // Clipboard & Format Painter.
  let hasWorkspaceVisualClipboard = $state(false)
  let lastWrittenVisualJson: string | null = null
  let osClipboardNeedsGesture = $state(false)
  let osHasVisualClipboard = $state(false)
  let lastTextClipboard: string | null = null
  let formatPainterSource = $state.raw<FormatPainterSource | null>(null)
  let textFocus = $state.raw<FocusedTextTarget | null>(null)
  let domSelectionText = $state('')

  // Dialogs.
  let powerQuery = $state<{ initial: number | null } | null>(null)
  let pqOpen = $state(false)
  let pqInitialQuery = $state<string | null>(null)

  async function openPowerQuery(initialQuery: string | null) {
    if (!doc) return
    if (backend.hasBackend) {
      try {
        const res = await commands.openPowerQueryWindow(doc.summary.docId, doc.summary.fileName, initialQuery)
        if (res.status === 'error') {
          toast('error', `Could not open Power Query window: ${res.error.message}`)
        }
      } catch (e) {
        toast('error', `Could not open Power Query window: ${String(e)}`)
      }
      return
    }
    pqInitialQuery = initialQuery
    pqOpen = true
  }
  let enterDataOpen = $state(false)
  let getDataOpen = $state(false)
  let netConnOpen = $state(false)
  let netConnKind = $state<NetConnectorKind>('onelake')
  let publishOpen = $state(false)
  let sensitivityOpen = $state(false)
  let getDataKind = $state<LocalConnectorKind>('csv')
  let getDataPath = $state('')
  let recentSourcesOpen = $state(false)
  let editParamsOpen = $state(false)
  let recentSources = $state<RecentSourceEntry[]>([])
  let gridlines = $state(false)
  let snapToGrid = $state(false)
  let lockObjects = $state(false)
  let themeGalleryOpen = $state(false)
  let themeCustomizeOpen = $state(false)
  let builtInThemes = $state<BuiltInThemeItem[]>([])
  let relationshipsOpen = $state(false)
  let relationshipDraft = $state<RelationshipDraft | null>(null)
  let manageRolesOpen = $state(false)
  let newParameterOpen = $state(false)
  let quickMeasureOpen = $state(false)
  let calcGroupOpen = $state(false)
  let qnaSetupTab = $state<'synonyms' | 'language' | 'yaml' | null>(null)

  // Editing: undo / redo and unsaved edits (`doc.history`), a save in progress, and a question
  // waiting for the user (save before closing, a file changed on disk, Save as).
  type Choice = { id: string; label: string; primary?: boolean }
  let history = $state.raw<DocumentHistory | null>(null)
  let saving = $state(false)
  let question = $state.raw<{ title: string; text: string[]; choices: Choice[]; resolve: (id: string | null) => void } | null>(null)
  let stepping = false

  /** The formula bar's object: a measure, a calculated column or a calculated table. */
  type Formula = { id: number; target: 'measure' | 'column' | 'table'; name: string; expression: string; kind: string }
  type PropertyField = Parameters<PropertyEdit['commit']>[0]
  const FIELD_NAMES: Record<PropertyField, string> = { description: 'description', displayFolder: 'display folder', formatString: 'format string' }

  function fieldPatch(field: PropertyField, value: string): { description?: string; displayFolder?: string; formatString?: string } {
    return { [field]: value }
  }

  // Row-level security (Modeling → View as): the model's roles and the view in effect.
  let security = $state.raw<SecurityRoles | null>(null)
  let viewAsOpen = $state(false)
  let modelingDialog = $state<ModelingDialogRequest | null>(null)
  const modelQueue = new ModelChangeQueue()
  let stoppingViewAs = $state(false)

  // Opt-in AI (pbi-ai; off by default): status, Options → AI, the Explain pane, Suggest a measure
  // and the consent dialog (the only place a consent is granted, after showing the request).
  let aiStatus = $state.raw<AiStatusOut | null>(null)
  let aiDemo = $state(false)
  let optionsOpen = $state(false)
  let optionsPage = $state<'ai' | 'autoRecovery'>('ai')
  /** Unsaved edits of an earlier session that ended without saving (Document recovery). */
  let recovery = $state.raw<backend.RecoveryJournal[] | null>(null)
  /** The journal being restored or discarded. */
  let recoveryPending = $state<string | null>(null)
  /** Project files of the open PBIP project changed on disk by another program (the notification bar). */
  let external = $state.raw<{ docId: string; changes: backend.FileChange[]; key: string } | null>(null)
  /** The external changes "Keep mine" dismissed (their key); the bar comes back when others appear. */
  let externalKept = $state<string | null>(null)
  let reloading = $state(false)
  /** Compare: the document against its files on disk or another file or folder (`against`, its
   *  name shown); `diff` is `null` while it runs. */
  let compare = $state.raw<{ docId: string; against: string | null; diff: backend.DocumentDiff | null; error: string | null } | null>(null)
  let externalChecking = false
  let externalEpoch = 0
  /** A document that does not track its files (not a PBIP project folder): not polled again. */
  let externalUntracked: string | null = null
  const EXTERNAL_POLL_MS = 1500
  /** How long after a focus move an outcome goes to the status bar (`announce`). */
  const ANNOUNCE_DELAY_MS = 500
  let explainTarget = $state.raw<ExplainTarget | null>(null)
  let explainSeq = 0
  let suggestOpen = $state(false)
  let aiPaneOpen = $state(false)
  let aiPrepOpen = $state(false)
  let verifiedAnswersOpen = $state(false)
  let helpTopic = $state<HelpTopicId | null>(null)
  let consentRequest = $state.raw<{ need: ai.ConsentNeeded; preview: AiPreviewParams; resolve: (granted: boolean) => void } | null>(null)

  // Monotonic request counters: responses for superseded requests are dropped.
  let openSeq = 0
  let detailsSeq = 0
  let toastSeq = 0
  let filterSeq = 0

  // ---------------------------------------------------------------------------------------------
  // Derived
  // ---------------------------------------------------------------------------------------------

  const owners = $derived(doc ? ownerTables(doc.tree) : new Map<number, TableDto>())
  const tree = $derived(doc?.tree ?? null)
  const dataTable = $derived(doc ? (doc.tree.tables.find((t) => t.id === lastTableId) ?? doc.tree.tables[0] ?? null) : null)
  const modelStatus = $derived(doc?.summary.modelStatus ?? null)
  const localModel = $derived(modelStatus?.availability === 'local')
  const refreshing = $derived(run?.outcome === 'running')
  const canRefresh = $derived(backend.hasBackend && !busy && localModel && (doc?.summary.counts.tables ?? 0) > 0)
  const dataLoaded = $derived(statuses.some((s) => s.loaded))
  const hasMeasures = $derived((doc?.summary.counts.measures ?? 0) > 0 && localModel)
  const runCounts = $derived(run ? runProgress(run) : null)

  const reports = $derived(doc?.reports ?? [])
  const report = $derived(reports.find((r) => r.id === reportId) ?? reports[0] ?? null)
  const page = $derived.by((): PageDto | null => {
    if (!report) return null
    return report.pages.find((p) => p.id === pageId) ?? report.pages.find((p) => p.name === report.startPage) ?? report.pages[0] ?? null
  })
  const pageIndex = $derived(report && page ? report.pages.indexOf(page) : -1)
  const selectedVisual = $derived(page?.visuals.find((v) => v.id === selectedVisualId) ?? null)
  const usedFields = $derived.by(() => {
    if (activeView !== 'report') return null
    const set = new Set<string>()
    for (const f of selectedVisual?.fields ?? []) if (f.table && f.field) set.add(fieldKey(f.table, f.field))
    return set
  })

  /** The selected model object, for the contextual tabs and the formula bar. */
  const selection = $derived.by((): RibbonSelection | null => {
    if (selected == null) return null
    const table = owners.get(selected)
    if (!table) return null
    if (table.id === selected) return { kind: 'table', table }
    const measure = table.measures.find((m) => m.id === selected)
    if (measure) return { kind: 'measure', measure, table }
    const column = table.columns.find((c) => c.id === selected)
    return column ? { kind: 'column', column, table } : null
  })

  const formula = $derived.by((): Formula | null => {
    if (activeView !== 'report' && activeView !== 'table') return null
    const s = selection
    if (s?.kind === 'measure') return { id: s.measure.id, target: 'measure', name: s.measure.name, expression: s.measure.expression, kind: 'Measure' }
    if (s?.kind === 'column' && s.column.kind === 'calculated' && s.column.expression != null) {
      return { id: s.column.id, target: 'column', name: s.column.name, expression: s.column.expression, kind: 'Calculated column' }
    }
    if (s?.kind === 'table' && s.table.expression != null) return { id: s.table.id, target: 'table', name: s.table.name, expression: s.table.expression, kind: 'Calculated table' }
    return null
  })

  /** Edits go through the registry's `model.*` / `doc.*` commands: they need a local model. */
  const canEdit = $derived(backend.hasBackend && localModel && doc !== null)
  /** Document-level editing (report clipboard, Format Painter, undo/redo, save). */
  const canEditDoc = $derived(backend.hasBackend && doc !== null && (localModel || (doc.summary.counts.reports ?? 0) > 0))
  const canEditReport = $derived(backend.hasBackend && doc !== null && report !== null && page !== null)
  const visualLabel = (v: VisualDto) => v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label

  /** The Properties pane's editable fields of the selected measure, column or table. */
  const propertyEdit = $derived.by((): PropertyEdit | null => {
    const s = selection
    if (!canEdit || !s) return null
    if (s.kind === 'measure') {
      const m = s.measure
      const commit = (field: PropertyField, value: string) => applyEdits([{ type: 'updateMeasure', measureId: m.id, ...fieldPatch(field, value) }], `Change the ${FIELD_NAMES[field]} of measure '${m.name}'`)
      return { id: m.id, description: m.description, displayFolder: m.displayFolder, formatString: m.formatString, commit }
    }
    if (s.kind === 'column') {
      const c = s.column
      if (c.kind === 'rowNumber') return null
      const commit = (field: PropertyField, value: string) => applyEdits([{ type: 'updateColumn', columnId: c.id, ...fieldPatch(field, value) }], `Change the ${FIELD_NAMES[field]} of column '${c.name}'`)
      return { id: c.id, description: c.description, displayFolder: c.displayFolder, formatString: c.formatString, commit }
    }
    const t = s.table
    const commit = (_field: PropertyField, value: string) => applyEdits([{ type: 'updateTable', tableId: t.id, description: value }], `Change the description of table '${t.name}'`)
    return { id: t.id, description: t.description, commit }
  })

  const isMac = typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac')

  /** The Quick Access Toolbar: Save, Undo and Redo with the step they act on. */
  const qat = $derived.by((): { save: QatAction; undo: QatAction; redo: QatAction } => {
    const titles = editing.historyTitles(history, isMac)
    return {
      save: { enabled: canEditDoc && !saving, title: `Save (${isMac ? '⌘S' : 'Ctrl+S'})`, run: () => void saveDocument() },
      undo: { enabled: canEditDoc && !saving && (history?.canUndo ?? false), title: titles.undo, run: () => void stepHistory('undo') },
      redo: { enabled: canEditDoc && !saving && (history?.canRedo ?? false), title: titles.redo, run: () => void stepHistory('redo') },
    }
  })

  const aiAvailability = $derived(ai.availability(aiStatus))

  /** "Explain with AI" for a measure: enabled once AI is on with a provider and the model is local. */
  function explainAction(measure: MeasureDto, table: TableDto): { enabled: boolean; title: string; run: () => void } {
    const enabled = aiAvailability.ready && localModel
    const title = !aiAvailability.ready ? (aiAvailability.reason ?? ai.AI_OFF_TITLE) : localModel ? `Explain ${measure.name} with AI` : 'Needs a document with a local model'
    return { enabled, title, run: () => explainMeasure(measure, table) }
  }

  const measureExplain = $derived(selection?.kind === 'measure' ? explainAction(selection.measure, selection.table) : null)

  /** "East, West as bob@contoso.com": who the data is viewed as. */
  function viewAsLabel(view: ViewAsState): string {
    const roles = view.roles.join(', ')
    if (view.userName) return roles ? `${roles} as ${view.userName}` : view.userName
    return roles || 'a user'
  }

  const viewing = $derived(security?.viewAs.active ? security.viewAs : null)

  const csvTables = $derived(statuses.filter((s) => s.canLoadCsv).map((s) => s.name))
  const tableStatus = $derived(dataTable ? (statuses.find((s) => s.name === dataTable.name) ?? null) : null)
  const activeDaxTab = $derived(daxTabs.find((t) => t.id === daxActive) ?? daxTabs[0] ?? null)
  const clipboardStates = $derived(
    computeClipboardStates({
      view: activeView,
      hasDoc: doc !== null,
      hasBackend: backend.hasBackend,
      isMac,
      textFocus,
      report: {
        hasPage: report !== null && page !== null,
        selectedVisual: selectedVisual
          ? { name: selectedVisual.name, isGroup: selectedVisual.isGroup, label: visualLabel(selectedVisual) }
          : null,
        hasVisualClipboard: hasWorkspaceVisualClipboard || osHasVisualClipboard,
        osClipboardNeedsGesture,
        formatPainterSource,
      },
      dax: {
        hasTab: activeDaxTab !== null,
        hasText: (activeDaxTab?.text.length ?? 0) > 0,
      },
      tmdl: {
        hasScript: tmdl !== null && tmdl.files.length > 0,
        hasSelection: activeView === 'tmdl' && domSelectionText.length > 0,
      },
      table: {
        mode: tableMode,
        hasCellSelection: tableInfo?.hasCellSelection ?? false,
        hasColumnSelection: tableInfo?.column != null,
        hasSchemaSelection: tableInfo?.hasSchemaSelection ?? false,
      },
    }),
  )

  const ribbonTabs = $derived(
    buildRibbon({
      view: activeView,
      hasDoc: doc !== null,
      hasBackend: backend.hasBackend,
      localModel,
      canRefresh,
      refreshing,
      blobMap,
      recentSources,
      csvTables,
      hasParameters: (doc?.tree.expressions ?? []).some((e) => e.isParameter),
      hasReport: report !== null && page !== null,
      theme: report?.theme ?? null,
      zoomMode,
      panes,
      selectedVisual: selectedVisual
        ? {
            id: selectedVisual.id,
            name: selectedVisual.name,
            visualType: selectedVisual.visualType,
            isGroup: selectedVisual.visualType === '' || selectedVisual.visualType === 'group',
            drillFilterOtherVisuals: selectedVisual.drillFilterOtherVisuals,
          }
        : null,
      selectedVisualCount: selectedVisualIds.length,
      editInteractionsMode,
      mobileLayoutMode,
      canvasMode,
      canReset: canvasInfo !== null && !canvasInfo.isDefault,
      selection,
      table: activeView === 'table' ? dataTable : null,
      modelTables: doc?.tree.tables ?? [],
      tableCanLoadCsv: tableStatus?.canLoadCsv ?? false,
      tableMode,
      column: tableInfo?.column
        ? { name: tableInfo.column.name, dataType: tableInfo.column.dataType, derived: tableInfo.column.kind === 'derived', formatString: tableInfo.column.formatString }
        : null,
      ai: aiAvailability,
      aiPaneOpen,
      security: { roles: security ? security.roles.length : null, active: viewing !== null, label: viewing ? viewAsLabel(viewing) : '' },
      clipboard: clipboardStates,
      act: {
        paste: () => void handlePaste(),
        cut: () => void handleCut(),
        copy: () => void handleCopy(),
        toggleFormatPainter: () => toggleFormatPainter(),
        refresh: () => void startRefresh(null),
        refreshWithMode: (mode) => void startRefreshWithMode(mode),
        openGetData: (kind = 'csv', path = '') => {
          getDataKind = kind
          getDataPath = path
          getDataOpen = true
        },
        openEnterData: () => {
          enterDataOpen = true
        },
        openRecentSources: () => {
          void refreshRecentSources()
          recentSourcesOpen = true
        },
        transformData: () => {
          void openPowerQuery(null)
        },
        editParameters: () => {
          editParamsOpen = true
        },
        chooseBlobMap: () => void chooseBlobMap(),
        clearBlobMap: () => void clearBlobMap(),
        loadCsv: (table) => (csvTarget = { table, reason: reasonOf(table) }),
        manageRelationships: () => {
          relationshipDraft = null
          relationshipsOpen = true
        },
        openManageRoles: () => (manageRolesOpen = true),
        openNetworkConnector: (kind = 'onelake') => {
          netConnKind = kind
          netConnOpen = true
        },
        openPublish: () => (publishOpen = true),
        openSensitivity: () => (sensitivityOpen = true),
        enableLocalModeling: () => {
          if (!doc) return
          void (async () => {
            try {
              const out = await governanceOps.enableLocalModeling(doc.summary.docId)
              await dataChanged()
              await refreshHistory()
              toast('info', `Converted ${out.convertedReports} report(s) to local composite model.`)
            } catch (e) {
              toast('error', e instanceof Error ? e.message : String(e))
            }
          })()
        },
        openNewParameter: () => (newParameterOpen = true),
        openQuickMeasure: () => (quickMeasureOpen = true),
        openCalcGroup: () => (calcGroupOpen = true),
        openQnaSetup: (tab = 'synonyms') => (qnaSetupTab = tab),
        editorFormat: () => {
          if (activeView === 'dax') void daxView?.format()
          else if (activeView === 'tmdl') void tmdlView?.format()
        },
        editorFind: () => {
          if (activeView === 'dax') daxView?.openFind()
          else if (activeView === 'tmdl') tmdlView?.openFind()
        },
        editorReplace: () => {
          if (activeView === 'dax') daxView?.openReplace()
          else if (activeView === 'tmdl') tmdlView?.openReplace()
        },
        openCommandPalette: () => {
          window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))
        },
        setZoomMode: (m) => (zoomMode = m),
        togglePane: (p) => {
          panes = { ...panes, [p]: !panes[p] }
          if (panes[p]) collapsed = { ...collapsed, [p]: false }
        },
        toggleEditInteractions: () => (editInteractionsMode = !editInteractionsMode),
        toggleMobileLayout: () => (mobileLayoutMode = !mobileLayoutMode),
        setDrillFilterOtherVisuals: (enabled) => void setDrillFilterOtherVisuals(enabled),
        reorderVisualZ: (mode) => void reorderVisualZ(mode),
        alignVisuals: (dir) => void alignVisuals(dir),
        distributeVisuals: (axis) => void distributeVisuals(axis),
        groupVisuals: () => void groupVisuals(),
        ungroupVisuals: () => void ungroupVisuals(),
        mergeVisualGroups: () => void mergeVisualGroups(),
        seeVisualData: () => void seeVisualData(),
        drillToDetails: () => void seeVisualData(),
        drillUp: () => void drillVisual('up'),
        drillDown: () => void drillVisual('down'),
        switchToNextLevel: () => void drillVisual('next'),
        expandNextLevel: () => void drillVisual('expand'),
        setCanvasMode: (m) => (canvasMode = m),
        resetToDefault: () => void resetCanvas(),
        daxComment: (add) => daxView?.comment(add),
        refreshTable: (name) => void startRefresh([name]),
        setTableMode: (m) => (tableMode = m),
        columnStats: (name) => {
          const id = dataTable?.columns.find((c) => c.name === name)?.id
          if (id != null) void select(id)
        },
        parsePeople: (name) => (parsePeopleRequest = name),
        about: () => (backstage = 'about'),
        suggestMeasure: () => (suggestOpen = true),
        explainMeasure: (m, t) => explainMeasure(m, t),
        aiOptions: () => openAiOptions(),
        openAiPane: () => (aiPaneOpen = !aiPaneOpen),
        openAiPrep: () => (aiPrepOpen = true),
        openVerifiedAnswers: () => (verifiedAnswersOpen = true),
        openHelp: (topic) => (helpTopic = topic),
        viewAs: () => (viewAsOpen = true),
        newMeasure: (t) => void createNewMeasure(t),
        newColumn: (t) => void createNewColumn(t),
        newTable: () => void createNewTable(),
        renameModelObject: (id, name, immediate) => renameModelObject(id, name, immediate),
        moveMeasure: (id, toTable) => void moveMeasureToTable(id, toTable),
        setColumnDataType: (id, dt) => void updateColumnDataType(id, dt),
        setObjectFormat: (id, fmt) => void updateObjectFormat(id, fmt),
        setColumnSummarizeBy: (id, s) => void updateColumnSummarizeBy(id, s),
        setObjectDataCategory: (id, cat) => void updateObjectDataCategory(id, cat),
        setSortByColumn: (id, col) => void updateSortByColumn(id, col),
        openDateTableDialog: (table, focusCalendarOptions) => {
          modelingDialog = { kind: 'dateTable', table, focusCalendarOptions }
        },
        openDataGroupDialog: (table, column, edit) => {
          modelingDialog = { kind: 'dataGroup', table, column, edit }
        },
        newPage: () => void createReportPage(),
        newVisual: (visualType) => void createReportVisual(visualType ?? 'clusteredColumnChart'),
        moreVisuals: () => void insertPbivizVisual(),
        insertButton: (visualType, buttonType) => void createReportVisual(visualType, buttonType ? { buttonType } : undefined),
        insertShape: (shapeType) => void createReportVisual('shape', { shapeType }),
        insertImage: () => void insertImageVisual(),
        openThemeGallery: () => void openThemesGallery(),
        customizeTheme: () => {
          themeCustomizeOpen = true
        },
        downloadTheme: () => void exportActiveTheme(),
        importTheme: () => void importCustomTheme(),
        toggleGridlines: () => {
          gridlines = !gridlines
        },
        toggleSnapToGrid: () => {
          snapToGrid = !snapToGrid
        },
        toggleLockObjects: () => {
          lockObjects = !lockObjects
        },
        togglePauseVisuals: () => void togglePauseVisuals(),
        refreshVisuals: () => void refreshVisuals(),
        setOptimizationPreset: (preset) => void setOptimizationPreset(preset),
        openVisualCalc: () => {
          visualCalcOpen = !visualCalcOpen
        },
        openSparklineDialog: () => {
          sparklineOpen = true
        },
        setPageCanvasSize: (preset) => void setPageCanvasSize(preset),
        openPageCanvasDialog: (section) => openPageCanvasDialog(section),
        toggleVisualAnalytics: (kind) => void toggleVisualAnalytics(kind),
      },
      pageOptions: { gridlines, snapToGrid, lockObjects },
      visualsPaused,
      optimizationPreset,
    }),
  )

  // Keep the ribbon on an existing tab when the view or the selection changes.
  $effect(() => {
    const ids = ribbonTabs.map((t) => t.id)
    if (!ids.includes(untrack(() => ribbonTab))) ribbonTab = 'home'
  })

  const windowTitle = $derived(editing.windowTitle(doc?.summary.fileName ?? null, history?.dirty ?? false))
  $effect(() => {
    void backend.setWindowTitle(windowTitle)
  })

  // External changes: poll the open project's files (a cheap stat scan in the backend) while the
  // window is visible, so a change by Git, an editor or Desktop shows within two seconds.
  $effect(() => {
    const docId = doc?.summary.docId
    if (!docId || !backend.hasBackend) return
    const timer = setInterval(() => {
      if (!document.hidden) void checkExternal(docId)
    }, EXTERNAL_POLL_MS)
    return () => clearInterval(timer)
  })
  // A save rewrites the files and the baseline: drop checks that started before it changed.
  $effect(() => {
    void saving
    externalEpoch += 1
  })
  const externalBar = $derived(external && external.docId === doc?.summary.docId && external.key !== externalKept ? external : null)

  const searchItems = $derived.by((): SearchItem[] => {
    const items: SearchItem[] = [
      { kind: 'command', label: 'Open…', detail: 'File', icon: 'open', enabled: backend.hasBackend, run: () => void pickAndOpen('file') },
      { kind: 'command', label: 'Open folder…', detail: 'File', icon: 'folder', enabled: backend.hasBackend, run: () => void pickAndOpen('folder') },
      { kind: 'command', label: 'Save', detail: 'File', icon: 'save', enabled: canEditDoc && !saving, run: () => void saveDocument() },
      { kind: 'command', label: 'Save as…', detail: 'File', icon: 'save', enabled: canEditDoc && !saving, run: () => void saveAsProject() },
      { kind: 'command', label: 'Report view', detail: 'Views', icon: 'report', enabled: true, run: () => setView('report') },
      { kind: 'command', label: 'Table view', detail: 'Views', icon: 'data', enabled: doc !== null, run: () => setView('table') },
      { kind: 'command', label: 'Model view', detail: 'Views', icon: 'model', enabled: doc !== null, run: () => setView('model') },
      { kind: 'command', label: 'DAX query view', detail: 'Views', icon: 'document', enabled: doc !== null, run: () => setView('dax') },
      { kind: 'command', label: 'TMDL view', detail: 'Views', icon: 'document', enabled: doc !== null, run: () => setView('tmdl') },
    ]
    const seen = new Set<string>()
    for (const tab of ribbonTabs) {
      for (const b of tabButtons(tab)) {
        if (seen.has(b.label)) continue
        seen.add(b.label)
        items.push({ kind: 'command', label: b.label, detail: tab.label, icon: b.icon, enabled: b.enabled && !!(b.onclick ?? b.menu), run: () => (b.onclick ? b.onclick() : (ribbonTab = tab.id)) })
      }
    }
    for (const t of doc?.tree.tables ?? []) {
      items.push({ kind: 'field', label: t.name, detail: 'Table', icon: 'table', enabled: true, run: () => void select(t.id) })
      for (const m of t.measures) items.push({ kind: 'field', label: m.name, detail: `Measure · ${t.name}`, icon: 'measure', enabled: true, run: () => void select(m.id) })
      for (const c of t.columns) {
        if (c.kind !== 'rowNumber') items.push({ kind: 'field', label: c.name, detail: `Column · ${t.name}`, icon: c.kind === 'calculated' ? 'calcColumn' : 'column', enabled: true, run: () => void select(c.id) })
      }
    }
    return items
  })

  const statusText = $derived.by(() => {
    if (!doc) return ''
    switch (activeView) {
      case 'report':
        return report && page ? `Page ${pageIndex + 1} of ${report.pages.length}` : ''
      case 'table': {
        if (!dataTable) return ''
        const rows = tableInfo ? `${tableInfo.totalRows.toLocaleString()} ${tableInfo.filtered ? 'matching rows' : 'rows'}` : ''
        const col = tableInfo?.column ? `   Column: ${tableInfo.column.name}${tableInfo.distinct != null ? ` (${tableInfo.distinct.toLocaleString()} distinct values)` : ''}` : ''
        return `Table: ${dataTable.name}${rows ? ` (${rows})` : ''}${col}`
      }
      case 'model':
        return `${plural(doc.summary.counts.tables, 'table')}, ${plural(doc.summary.counts.relationships, 'relationship')}`
      case 'dax': {
        const t = daxTabs.find((x) => x.id === daxActive)
        if (!t) return ''
        if (t.running) return `${t.name}: running…`
        if (t.error) return `${t.name}: error`
        if (t.cancelled) return `${t.name}: cancelled`
        const r = t.result?.tables[t.resultIndex] ?? t.result?.tables[0]
        return r && t.result ? `${t.name}: ${plural(r.totalRows, 'row')} in ${t.result.durationMs.toLocaleString()} ms` : t.name
      }
      case 'tmdl':
        return tmdlPath ?? ''
    }
  })

  const statusZoom = $derived.by((): StatusZoom | null => {
    if (activeView === 'report' && page && canvasMode === 'wireframe') {
      return {
        percent: effectiveZoom,
        onzoom: (p) => {
          zoomPercent = p
          zoomMode = 'custom'
        },
        onfit: () => (zoomMode = 'fitPage'),
        fitTitle: 'Fit to page',
      }
    }
    if (activeView === 'model' && localModel) {
      return { percent: modelZoom, onzoom: (p) => (modelZoom = p), onfit: () => (modelFitToken += 1), fitTitle: 'Fit to screen' }
    }
    return null
  })

  const dataStatus = $derived.by((): DataStatus | null => {
    if (!doc || !localModel) return null
    if (run && refreshing) {
      return { label: `Refreshing ${runCounts?.done ?? 0}/${runCounts?.total || '…'}`, title: 'Refresh in progress: show the details', tone: 'warn', onclick: () => (refreshPanelOpen = true) }
    }
    if (run && (run.outcome === 'failed' || run.outcome === 'error')) {
      const failed = run.entries.filter((e) => e.state === 'error' || e.state === 'partial').length
      return { label: `Refresh: ${plural(failed || 1, 'error')}`, title: 'The last refresh had errors: show them', tone: 'error', onclick: () => (refreshPanelOpen = true) }
    }
    if (cacheNote) return { label: 'Cached data', title: `Loaded from .pbi/cache.abf${cacheNote.asOf ? ` (as of ${cacheNote.asOf})` : ''}`, tone: 'warn' }
    if (dataLoaded) {
      const loaded = statuses.filter((s) => s.loaded)
      return { label: 'Data loaded', title: loaded.map((s) => `${s.name}: ${s.rows.toLocaleString()} rows`).join('\n'), tone: 'ok' }
    }
    return { label: 'No data loaded', title: 'Use Home → Refresh to load the data offline', tone: 'none' }
  })

  // ---------------------------------------------------------------------------------------------
  // Documents
  // ---------------------------------------------------------------------------------------------

  function toast(kind: Toast['kind'], message: string) {
    const id = ++toastSeq
    toasts = [...toasts, { id, kind, message }]
    setTimeout(() => dismiss(id), kind === 'error' ? 10_000 : 6_000)
  }

  function dismiss(id: number) {
    toasts = toasts.filter((t) => t.id !== id)
  }

  function fail(message: string) {
    status = { message, isError: true }
    toast('error', message)
  }

  function defaultQuery(): string {
    const t = doc?.tree.tables.find((x) => x.measures.length > 0) ?? null
    const m = t?.measures[0]
    const first = doc?.tree.tables[0]
    const body = m ? `ROW("${m.name.replaceAll('"', '""')}", [${m.name.replaceAll(']', ']]')}])` : first ? `ROW("Rows", COUNTROWS(${daxTableRef(first.name)}))` : '{ 1 }'
    return `// Write a DAX query and press Run (F5 or Ctrl+Enter). Right-click a table, column or measure\n// in the Data pane for quick queries. Queries are read-only.\nEVALUATE\n\t${body}\n`
  }

  function resetViews() {
    selected = null
    lastTableId = null
    details = null
    detailsError = null
    reportId = null
    pageId = null
    selectedVisualIds = []
    pageFilters = null
    measureValues = null
    canvasInfo = null
    canvasIncoming = null
    canvasFilters = null
    navHistory = []
    webLink = null
    tableInfo = null
    diagram = null
    tmdl = null
    tmdlError = null
    tmdlPath = null
    daxSeq = 1
    daxTabs = [newTab(1, defaultQuery())]
    daxActive = 1
    powerQuery = null
    relationshipsOpen = false
    relationshipDraft = null
    manageRolesOpen = false
    newParameterOpen = false
    quickMeasureOpen = false
    calcGroupOpen = false
    qnaSetupTab = null
    viewAsOpen = false
    explainTarget = null
    suggestOpen = false
    aiPaneOpen = false
    aiPrepOpen = false
    verifiedAnswersOpen = false
    formatPainterSource = null
  }

  /** Shows an opened document; the previously shown one is closed in the backend. */
  function showDocument(views: LoadedDocument) {
    const summary = views.summary
    const previous = doc?.summary.docId
    backend.setCurrent(views)
    doc = views
    // The user already chose to save or discard the previous document's edits (`confirmDiscard`).
    if (previous && previous !== summary.docId) void backend.closeDocument(previous, true)
    resetViews()
    clearExternal()
    externalUntracked = null
    compare = null
    history = null
    void refreshHistory()
    run = null
    refreshPanelOpen = false
    csvTarget = null
    cacheNote = null
    templateNote = false
    backstage = null
    statuses = []
    security = null
    dataVersion += 1
    void loadStatuses(summary.docId)
    void loadSecurity(summary.docId)
    void loadDiagram(summary.docId)
    void refreshRecent()
    void refreshRecentSources()
    if (summary.format === 'pbit' && (views.tree.expressions ?? []).some((e) => e.isParameter)) {
      editParamsOpen = true
    }
    const c = summary.counts
    status = {
      message: `Opened ${summary.fileName}: ${plural(c.tables, 'table')}, ${plural(c.measures, 'measure')}, ${plural(c.reports, 'report')}`,
      isError: false,
    }
    if (summary.diagnostics.errors > 0) {
      toast('warning', `${plural(summary.diagnostics.errors, 'error')} while reading ${summary.fileName}. See the diagnostics panel.`)
    }
    if (c.reports === 0 && activeView === 'report') activeView = 'model'
    // Load what Power BI Desktop shows on open: a PBIX's saved data and a PBIP's local data cache
    // (no M), or a template's refresh (a PBIT saves no data). A PBIP without a cache stays empty.
    if (backend.hasBackend && summary.onOpen !== 'none') {
      templateNote = summary.onOpen === 'query' && views.tree.expressions.some((e) => e.isParameter)
      void startRefresh(null, summary.onOpen === 'query' ? 'query' : 'cache')
    }
  }

  /** Creates a new blank PBIP report in memory (`doc.new`); asks first about unsaved edits. */
  async function newBlankReport() {
    if (!backend.hasBackend) return
    if (!(await confirmDiscard())) return
    const seq = ++openSeq
    busy = true
    busyLabel = 'Creating blank report…'
    status = { message: busyLabel, isError: false }
    try {
      const created = await backend.newBlankDocument()
      if (seq !== openSeq) {
        if (created.ok) void backend.closeDocument(created.value.summary.docId, true)
        return
      }
      if (!created.ok) {
        fail(created.error)
        return
      }
      activeView = 'report'
      showDocument(created.value)
    } finally {
      if (seq === openSeq) busy = false
    }
  }

  /** Opens `path`; asks first about unsaved edits unless the caller did (`confirmed`). */
  async function openPath(path: string, confirmed = false) {
    if (!confirmed && !(await confirmDiscard())) return
    const seq = ++openSeq
    busy = true
    busyLabel = `Opening ${baseName(path)}…`
    status = { message: busyLabel, isError: false }
    try {
      const opened = await backend.openDocument(path)
      if (seq !== openSeq) {
        // A newer open (or a close) superseded this one: drop its document.
        if (opened.ok) void backend.closeDocument(opened.value.summary.docId)
        return
      }
      if (!opened.ok) {
        fail(opened.error)
        return
      }
      showDocument(opened.value)
    } finally {
      if (seq === openSeq) busy = false
    }
  }

  async function closeDocument() {
    if (!(await confirmDiscard())) return
    ++openSeq
    busy = false
    backstage = null
    await backend.closeDocument(undefined, true)
    doc = null
    history = null
    resetViews()
    clearExternal()
    compare = null
    diagnosticsOpen = false
    statuses = []
    security = null
    run = null
    refreshPanelOpen = false
    csvTarget = null
    cacheNote = null
    templateNote = false
    status = { message: 'Ready', isError: false }
  }

  async function refreshRecent() {
    recent = await backend.recentFiles()
  }

  async function removeRecent(path: string | null) {
    recent = await backend.removeRecentFile(path)
  }

  async function loadStatuses(docId = doc?.summary.docId) {
    const result = await backend.tableStatus()
    if (docId !== doc?.summary.docId) return
    if (result.ok) statuses = result.value
  }

  /** The model's roles and the "View as" state (`security.roles`; no data needed). */
  async function loadSecurity(docId = doc?.summary.docId) {
    if (!docId || !backend.hasBackend || doc?.summary.modelStatus.availability !== 'local') return
    const result = await backend.securityRoles()
    if (docId === doc?.summary.docId) security = result.ok ? result.value : null
  }

  async function loadDiagram(docId: string) {
    const result = await backend.modelDiagram()
    if (docId === doc?.summary.docId && result.ok) diagram = result.value
  }

  async function loadTmdl() {
    if (!doc || tmdl || tmdlLoading) return
    const docId = doc.summary.docId
    tmdlLoading = true
    const result = await backend.tmdlView()
    tmdlLoading = false
    if (docId !== doc?.summary.docId) return
    if (result.ok) {
      tmdl = result.value
      tmdlError = null
      const table = owners.get(selected ?? -1)
      tmdlPath = (table && result.value.files.find((f) => f.table === table.name)?.path) ?? tmdlPath
    } else tmdlError = result.error
  }

  /** Table data changed (refresh, CSV load, derived column, View as): reload statuses and views. */
  async function dataChanged() {
    dataVersion += 1
    // A refresh re-applies an active view; it may now fail closed (`viewAs.error`).
    if (security?.viewAs.active) void loadSecurity()
    await loadStatuses()
  }

  // ---------------------------------------------------------------------------------------------
  // Editing: formula bar, Properties pane, undo / redo, File → Save / Save as
  // ---------------------------------------------------------------------------------------------

  async function refreshHistory() {
    const docId = doc?.summary.docId
    if (!docId || !backend.hasBackend) return
    const result = await backend.history()
    if (docId === doc?.summary.docId) history = result.ok ? result.value : null
  }

  /** The document changed (edit, undo, redo, Save as): reload its views and keep the selection. */
  async function afterEdit() {
    if (!doc) return
    const docId = doc.summary.docId
    const views = await backend.loadViews(docId)
    if (docId !== doc?.summary.docId) return
    if (!views.ok) {
      fail(views.error)
      return
    }
    backend.setCurrent(views.value)
    doc = views.value
    const activeReport = views.value.reports.find((r) => r.id === reportId) ?? views.value.reports[0] ?? null
    const activePage =
      activeReport?.pages.find((p) => p.id === pageId) ??
      activeReport?.pages.find((p) => p.name === activeReport.startPage) ??
      activeReport?.pages[0] ??
      null
    const valid = selectedVisualIds.filter((id) => activePage?.visuals.some((v) => v.id === id))
    if (valid.length !== selectedVisualIds.length) {
      selectedVisualIds = valid
    }
    tmdl = null
    tmdlError = null
    if (activeView === 'tmdl') void loadTmdl()
    void loadDiagram(docId)
    void loadSecurity(docId)
    if (selected != null) {
      const stillInReport = views.value.reports.some((r) => r.pages.some((p) => p.visuals.some((v) => v.id === selected)))
      if (owners.has(selected) || stillInReport) void select(selected)
      else {
        selected = null
        details = null
        detailsError = null
      }
    }
    await Promise.all([refreshHistory(), dataChanged()])
  }

  /** Applies `edits` as one undo step; resolves an error message, or `null` once the views show it. */
  async function applyEdits(edits: Edit[], label: string): Promise<string | null> {
    if (!canEdit) return 'This document cannot be edited: it has no local model.'
    const result = await backend.applyEdits(edits, label)
    if (!result.ok) return result.error
    const warnings = result.value.warnings ?? []
    status = { message: label, isError: false }
    if (warnings.length > 0) toast('warning', `${label}.${warnings.map((w) => ` Note: ${w}.`).join('')}`)
    await afterEdit()
    return null
  }

  /** The formula bar's `Name = expression`: a rename and the new expression as one undo step. */
  async function commitFormula(text: string): Promise<string | null> {
    const f = formula
    if (!f) return 'Select a measure, calculated column or calculated table first.'
    const parsed = editing.parseFormula(text)
    if (!parsed.ok) return parsed.error
    const before = editing.parseFormula(editing.formulaText(f.name, f.expression))
    const renamed = parsed.name !== f.name
    const edits: Edit[] = renamed ? [{ type: 'renameObject', objectId: f.id, newName: parsed.name }] : []
    if (!before.ok || before.expression !== parsed.expression) {
      const expression = parsed.expression
      edits.push(
        f.target === 'measure'
          ? { type: 'updateMeasure', measureId: f.id, expression }
          : f.target === 'column'
            ? { type: 'updateColumn', columnId: f.id, expression }
            : { type: 'updateTable', tableId: f.id, expression },
      )
    }
    if (edits.length === 0) return null
    const what = f.kind.toLowerCase()
    return applyEdits(edits, renamed && edits.length === 1 ? `Rename ${what} '${f.name}'` : `Edit ${what} '${f.name}'`)
  }

  function nextUniqueName(base: string, taken: (candidate: string) => boolean): string {
    if (!taken(base)) return base
    let i = 2
    while (taken(`${base} ${i}`)) i++
    return `${base} ${i}`
  }

  function defaultHomeTable(explicit?: TableDto): TableDto | null {
    if (explicit) return explicit
    const tables = doc?.tree.tables ?? []
    const visible = tables.filter((t) => !t.hidden).sort((a, b) => a.name.localeCompare(b.name))
    return visible[0] ?? tables[0] ?? null
  }

  async function createNewMeasure(explicit?: TableDto) {
    if (!doc || !canEdit) return
    const target = defaultHomeTable(explicit)
    if (!target) return
    const allMeasures = doc.tree.tables.flatMap((t) => t.measures.map((m) => m.name.toLowerCase()))
    const colNames = target.columns.map((c) => c.name.toLowerCase())
    const name = nextUniqueName('Measure', (c) => allMeasures.includes(c.toLowerCase()) || colNames.includes(c.toLowerCase()))
    const res = await ops.modelMeasureCreate({
      docId: doc.summary.docId,
      table: target.name,
      name,
      expression: '0',
      formatString: '0',
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
    const created = doc?.tree.tables.find((t) => t.name === target.name)?.measures.find((m) => m.name === name)
    if (created) void select(created.id)
    status = { message: `Created measure '${name}'`, isError: false }
  }

  async function createNewColumn(explicit?: TableDto) {
    if (!doc || !canEdit) return
    const target = defaultHomeTable(explicit)
    if (!target) return
    const taken = new Set([
      ...target.columns.map((c) => c.name.toLowerCase()),
      ...target.measures.map((m) => m.name.toLowerCase()),
      ...target.hierarchies.map((h) => h.name.toLowerCase()),
    ])
    const name = nextUniqueName('Column', (c) => taken.has(c.toLowerCase()))
    const res = await ops.modelColumnCreate({
      docId: doc.summary.docId,
      table: target.name,
      name,
      expression: '0',
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
    const created = doc?.tree.tables.find((t) => t.name === target.name)?.columns.find((c) => c.name === name)
    if (created) void select(created.id)
    status = { message: `Created column '${name}'`, isError: false }
  }

  async function createNewTable() {
    if (!doc || !canEdit) return
    const taken = new Set([
      ...doc.tree.tables.map((t) => t.name.toLowerCase()),
      ...doc.tree.expressions.map((e) => e.name.toLowerCase()),
    ])
    const name = nextUniqueName('Table', (c) => taken.has(c.toLowerCase()))
    const res = await ops.modelTableCreate({
      docId: doc.summary.docId,
      name,
      expression: '{ 1 }',
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
    const created = doc?.tree.tables.find((t) => t.name === name)
    if (created) void select(created.id)
    status = { message: `Created table '${name}'`, isError: false }
  }

  function renameModelObject(objectId: number, newName: string, immediate = false) {
    if (!doc || !canEdit) return
    const docId = doc.summary.docId
    const key = `rename-${objectId}`
    const run = async () => {
      const trimmed = newName.trim()
      if (!trimmed) return
      const res = await ops.modelObjectRename({ docId, objectId, newName: trimmed })
      if (!res.ok) {
        fail(res.error)
        return
      }
      await afterEdit()
    }
    if (immediate) {
      modelQueue.cancel(key)
      void run()
    } else {
      modelQueue.schedule(key, run)
    }
  }

  async function moveMeasureToTable(measureId: number, toTable: string) {
    if (!doc || !canEdit) return
    const res = await ops.modelMeasureMove({ docId: doc.summary.docId, measureId, toTable })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
    status = { message: `Moved measure to '${toTable}'`, isError: false }
  }

  async function createReportPage() {
    if (!doc || !report) return
    const res = await execute('report.page.create' as never, { docId: doc.summary.docId, report: report.name } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    const createdId = (res.value as { pageId?: number }).pageId
    if (createdId) selectPage(createdId)
  }

  async function duplicateReportPage(pageId: number) {
    if (!doc || !report) return
    const res = await execute('report.page.duplicate' as never, { docId: doc.summary.docId, report: report.name, pageId } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    const createdId = (res.value as { pageId?: number }).pageId
    if (createdId) selectPage(createdId)
  }

  async function renameReportPage(pageId: number, displayName: string) {
    if (!doc || !report) return
    const res = await execute('report.page.rename' as never, { docId: doc.summary.docId, report: report.name, pageId, displayName } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function deleteReportPage(pageId: number) {
    if (!doc || !report) return
    const res = await execute('report.page.delete' as never, { docId: doc.summary.docId, report: report.name, pageId } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function reorderReportPages(pageOrder: number[]) {
    if (!doc || !report) return
    const res = await execute('report.page.reorder' as never, { docId: doc.summary.docId, report: report.name, pageOrder } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setReportPageVisibility(pageId: number, hidden: boolean) {
    if (!doc || !report) return
    const res = await execute('report.page.setVisibility' as never, { docId: doc.summary.docId, report: report.name, pageId, hidden } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function createReportVisual(visualType: string, extra: Record<string, unknown> = {}) {
    if (!doc || !report || !page) return
    const res = await execute(
      'report.visual.create' as never,
      { docId: doc.summary.docId, report: report.name, pageId: page.id, visualType, ...extra } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
    const vid = (res.value as { visualId?: number }).visualId
    if (vid) selectVisual(vid)
  }

  async function insertPbivizVisual() {
    if (!doc || !report || !page) return
    const path = await backend.pickFile('Import custom visual (.pbiviz)', [{ name: 'Power BI Visual', extensions: ['pbiviz'] }])
    if (!path) return
    await createReportVisual('customVisual', { pbivizPath: path })
  }

  async function insertImageVisual() {
    if (!doc || !report || !page) return
    const path = await backend.pickFile('Insert image', [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'svg', 'webp'] }])
    if (!path) return
    const addRes = await execute('report.resource.addImage' as never, { docId: doc.summary.docId, report: report.name, path } as never)
    if (!addRes.ok) return fail(addRes.error)
    const resourceName = (addRes.value as { resourceName: string }).resourceName
    await createReportVisual('image', { resourceName })
  }

  async function moveVisualPosition(visualName: string, x: number, y: number) {
    if (!doc || !report || !page) return
    const res = await execute('report.visual.move' as never, { docId: doc.summary.docId, report: report.name, page: page.name, visual: visualName, x, y } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function resizeVisualPosition(visualName: string, x: number, y: number, width: number, height: number) {
    if (!doc || !report || !page) return
    const res = await execute('report.visual.resize' as never, { docId: doc.summary.docId, report: report.name, page: page.name, visual: visualName, x, y, width, height } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function moveVisualsBatch(
    edits: Array<{ visualName: string; x: number; y: number; width?: number; height?: number }>,
    label: string,
  ) {
    if (!doc || !report || !page || edits.length === 0) return
    const res = await backend.applyEdits(
      edits.map((e) => ({
        type: 'setVisualPosition' as const,
        report: report.name,
        page: page.name,
        visual: e.visualName,
        x: e.x,
        y: e.y,
        ...(e.width !== undefined ? { width: e.width } : {}),
        ...(e.height !== undefined ? { height: e.height } : {}),
      })),
      label,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function switchVisualType(visualType: string) {
    if (!doc || !selectedVisual) return
    const res = await execute('report.visual.setType' as never, { docId: doc.summary.docId, visualId: selectedVisual.id, visualType } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function addVisualField(role: string, table: string, field: string, isMeasure: boolean) {
    if (!doc || !selectedVisual) return
    const res = await execute(
      'report.visual.projection.add' as never,
      { docId: doc.summary.docId, visualId: selectedVisual.id, role, table, field, isMeasure } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function removeVisualField(role: string, index: number) {
    if (!doc || !selectedVisual) return
    const res = await execute(
      'report.visual.projection.remove' as never,
      { docId: doc.summary.docId, visualId: selectedVisual.id, role, index } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function moveVisualField(fromRole: string, fromIndex: number, toRole: string, toIndex?: number) {
    if (!doc || !selectedVisual) return
    const res = await execute(
      'report.visual.projection.move' as never,
      { docId: doc.summary.docId, visualId: selectedVisual.id, fromRole, fromIndex, toRole, toIndex } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setVisualFieldAggregation(role: string, index: number, aggregation: string | null) {
    if (!doc || !selectedVisual) return
    const res = await execute(
      'report.visual.projection.setAggregation' as never,
      { docId: doc.summary.docId, visualId: selectedVisual.id, role, index, aggregation } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function renameVisualField(role: string, index: number, displayName: string | null) {
    if (!doc || !selectedVisual) return
    const res = await execute(
      'report.visual.projection.rename' as never,
      { docId: doc.summary.docId, visualId: selectedVisual.id, role, index, displayName } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  /** Power BI Data-pane checkbox toggle: binds to selected visual or auto-creates a visual; unchecks removes from selected visual. */
  async function toggleDataPaneField(payload: DragFieldPayload, isUsed: boolean) {
    if (!doc || !report || !page || !canEditReport) return
    if (selectedVisual && isUsed) {
      const byRole = new Map<string, number>()
      for (const f of selectedVisual.fields) {
        const idx = byRole.get(f.role) ?? 0
        if (f.table === payload.table && f.field === payload.name) {
          await removeVisualField(f.role, idx)
          return
        }
        byRole.set(f.role, idx + 1)
      }
    }
    const res = await backend.autoBindField(report.id, page.id, {
      visual: selectedVisual?.name ?? null,
      table: payload.table,
      field: payload.name,
      fieldKind: payload.kind,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
    selectVisual(res.value.visualId)
  }

  /** Dragging a field from the Data pane onto the empty report canvas auto-creates the best visual at the drop position. */
  async function autoBindFieldOnCanvas(payload: DragFieldPayload, pos: { x: number; y: number }) {
    if (!doc || !report || !page || !canEditReport) return
    const res = await backend.autoBindField(report.id, page.id, {
      visual: null,
      table: payload.table,
      field: payload.name,
      fieldKind: payload.kind,
      position: pos,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
    selectVisual(res.value.visualId)
  }

  async function saveTextboxParagraphs(visualName: string, paragraphs: TextParagraphInput[]) {
    if (!doc || !report || !page || !canEditReport) return
    const res = await backend.setVisualTextbox(report.id, page.id, visualName, paragraphs)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function persistVisualSort(visualName: string, clauses: SortClauseInput[]) {
    if (!doc || !report || !page || !canEditReport) return
    const res = await backend.setVisualSort(report.id, page.id, visualName, clauses, false)
    if (!res.ok) return fail(res.error)
    status = { message: 'Saved default sort', isError: false }
    await afterEdit()
  }

  async function updatePageBinding(params: {
    bindingType: 'normal' | 'tooltip' | 'drillthrough'
    fields: Array<{ table: string; field: string; fieldKind?: string }>
    crossReport: boolean
    keepAllFilters: boolean
  }) {
    if (!doc || !report || !page || !canEditReport) return
    const res = await backend.setPageBinding(report.id, page.id, params)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function updateVisualAction(params: {
    enabled: boolean
    actionType: string
    targetPage?: string | null
    bookmarkId?: string | null
    webUrl?: string | null
    tooltip?: string | null
  }) {
    if (!doc || !report || !page || !selectedVisual || !canEditReport) return
    const res = await backend.setVisualAction(report.id, page.id, selectedVisual.name, params)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function updateVisualTooltip(params: { mode: 'default' | 'reportPage' | 'off'; tooltipPage?: string | null }) {
    if (!doc || !report || !page || !selectedVisual || !canEditReport) return
    const res = await backend.setVisualTooltip(report.id, page.id, selectedVisual.name, params)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function openThemesGallery() {
    if (builtInThemes.length === 0) {
      const res = await execute('report.theme.listBuiltIn' as never, {} as never)
      if (!res.ok) return fail(res.error)
      builtInThemes = ((res.value as { builtIn?: BuiltInThemeItem[] }).builtIn ?? [])
    }
    themeGalleryOpen = true
  }

  async function applyBuiltInTheme(themeId: string) {
    if (!doc || !report) return
    const res = await execute('report.theme.setBuiltIn' as never, { docId: doc.summary.docId, report: report.name, themeId } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    status = { message: `Applied theme '${themeId}'`, isError: false }
  }

  async function customizeActiveTheme(name: string, patch: Record<string, unknown>) {
    if (!doc || !report) return
    const res = await execute('report.theme.customize' as never, { docId: doc.summary.docId, report: report.name, name, patch } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    status = { message: `Updated theme '${name}'`, isError: false }
  }

  async function exportActiveTheme() {
    if (!doc || !report) return
    const outPath = await backend.pickSavePath('Download current theme', `${report.theme?.name ?? 'theme'}.json`, [{ name: 'JSON', extensions: ['json'] }])
    if (!outPath) return
    const res = await execute('report.theme.export' as never, { docId: doc.summary.docId, report: report.name, outputPath: outPath, overwrite: true } as never)
    if (!res.ok) return fail(res.error)
    status = { message: `Exported theme to ${outPath}`, isError: false }
  }

  async function importCustomTheme() {
    if (!doc || !report) return
    const path = await backend.pickFile('Import custom theme', [{ name: 'Power BI Theme', extensions: ['json'] }])
    if (!path) return
    const res = await execute('report.theme.import' as never, { docId: doc.summary.docId, report: report.name, path } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    status = { message: `Imported theme`, isError: false }
  }

  async function setVisualFormat(
    container: boolean,
    card: string,
    property: string,
    value: unknown,
    isColor: boolean,
    selectorMetadata?: string | null,
  ) {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.format.set' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId: selectedVisual.id,
      container,
      card,
      property,
      selectorMetadata: selectorMetadata ?? null,
      value,
      isColor,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function resetVisualFormat(
    container: boolean,
    card: string,
    property: string,
    selectorMetadata?: string | null,
  ) {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.format.reset' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId: selectedVisual.id,
      container,
      card,
      property,
      selectorMetadata: selectorMetadata ?? null,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setVisualConditionalFormat(target: CfTarget, payload: CfApplyPayload) {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.format.setConditional' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId: selectedVisual.id,
      container: target.container,
      card: target.card,
      property: target.property,
      selectorMetadata: target.selectorMetadata ?? null,
      ...payload,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function clearVisualConditionalFormat(target: CfTarget) {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.format.clearConditional' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId: selectedVisual.id,
      container: target.container,
      card: target.card,
      property: target.property,
      selectorMetadata: target.selectorMetadata ?? null,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setPageFormat(card: string, property: string, value: unknown, isColor: boolean) {
    if (!doc || !report || !page) return
    const res = await execute('report.page.format.set' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      card,
      property,
      value,
      isColor,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setPageCanvasSize(preset: PageSizePresetParam) {
    if (!doc || !report || !page) return
    const res = await backend.setPageCanvas(report.id, page.id, { preset })
    if (!res.ok) return fail(res.error)
    await afterEdit()
    await refreshVisuals()
  }

  function readCssToken(name: string): string {
    return typeof getComputedStyle !== 'undefined'
      ? getComputedStyle(document.documentElement).getPropertyValue(name).trim()
      : ''
  }

  function openPageCanvasDialog(section: 'size' | 'background' | 'wallpaper') {
    if (!page) return
    pageCanvasDialog = {
      section,
      preset: '16:9',
      width: page.width ?? 1280,
      height: page.height ?? 720,
      bgColor: readCssToken('--dc-report-page-bg'),
      bgTransparency: 0,
      wpColor: readCssToken('--dc-report-surface-hover'),
      wpTransparency: 0,
    }
  }

  async function applyPageCanvasDialog() {
    if (!doc || !report || !page || !pageCanvasDialog) return
    const d = pageCanvasDialog
    const payload: Parameters<typeof backend.setPageCanvas>[2] = {}
    if (d.section === 'size') {
      payload.preset = d.preset
      if (d.preset === 'custom') {
        payload.width = Math.max(100, Number(d.width) || 1280)
        payload.height = Math.max(100, Number(d.height) || 720)
      }
    } else if (d.section === 'background') {
      payload.background = { color: d.bgColor, transparency: Math.min(100, Math.max(0, Number(d.bgTransparency) || 0)) }
    } else {
      payload.wallpaper = { color: d.wpColor, transparency: Math.min(100, Math.max(0, Number(d.wpTransparency) || 0)) }
    }
    const res = await backend.setPageCanvas(report.id, page.id, payload)
    if (!res.ok) return fail(res.error)
    pageCanvasDialog = null
    await afterEdit()
    await refreshVisuals()
  }

  async function toggleVisualAnalytics(kind: 'anomalies' | 'forecast') {
    if (!doc || !report || !page || !selectedVisual) return
    const listed = await backend.listVisualAnalytics(report.id, page.id, selectedVisual.name)
    if (!listed.ok) return fail(listed.error)
    if (!listed.value.supportedKinds.includes(kind)) {
      toast('info', `${kind === 'anomalies' ? 'Find anomalies' : 'Forecast'} is not supported for ${selectedVisual.visualType}.`)
      return
    }
    const existing = kind === 'anomalies' ? listed.value.anomalies : listed.value.forecast
    if (existing) {
      const del = await backend.deleteVisualAnalytics(report.id, page.id, selectedVisual.name, { kind, id: existing.id })
      if (!del.ok) return fail(del.error)
      toast('info', `${kind === 'anomalies' ? 'Find anomalies' : 'Forecast'} removed from ${selectedVisual.name}.`)
    } else {
      const config =
        kind === 'forecast'
          ? { show: true, forecastLength: 10, confidenceLevel: 0.95 }
          : { show: true, sensitivity: 70 }
      const up = await backend.upsertVisualAnalytics(report.id, page.id, selectedVisual.name, { kind, config })
      if (!up.ok) return fail(up.error)
      toast('info', `${kind === 'anomalies' ? 'Find anomalies' : 'Forecast'} enabled on ${selectedVisual.name}.`)
    }
    await afterEdit()
    await refreshVisuals()
  }

  async function setVisualInteraction(sourceVisual: string, targetVisual: string, mode: 'filter' | 'highlight' | 'none') {
    if (!doc || !report || !page) return
    const res = await execute('report.interactions.set' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      sourceVisual,
      targetVisual,
      mode,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setDrillFilterOtherVisuals(enabled: boolean) {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.setDrillFilterOtherVisuals' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId: selectedVisual.id,
      enabled,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function reorderVisualZ(mode: 'forward' | 'front' | 'backward' | 'back') {
    if (!doc || !report || !page || selectedVisualIds.length === 0) return
    const res = await execute('report.visual.reorderZ' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds: selectedVisualIds,
      mode,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function alignVisuals(direction: 'left' | 'center' | 'right' | 'top' | 'middle' | 'bottom') {
    if (!doc || !report || !page || selectedVisualIds.length === 0) return
    const res = await execute('report.visual.align' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds: selectedVisualIds,
      direction,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function distributeVisuals(axis: 'horizontal' | 'vertical') {
    if (!doc || !report || !page || selectedVisualIds.length < 3) return
    const res = await execute('report.visual.distribute' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds: selectedVisualIds,
      axis,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function groupVisuals() {
    if (!doc || !report || !page || selectedVisualIds.length < 2) return
    const res = await execute('report.visual.group' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds: selectedVisualIds,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function ungroupVisuals() {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await execute('report.visual.ungroup' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      groupId: selectedVisual.id,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function mergeVisualGroups() {
    if (!doc || !report || !page || selectedVisualIds.length < 2) return
    const res = await execute('report.visual.mergeGroups' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      groupIds: selectedVisualIds,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function saveMobileLayout(layout: {
    visuals: Array<{ name: string; x: number; y: number; width: number; height: number; z?: number; tabOrder?: number | null; hidden: boolean }>
    autoStack?: boolean
  }) {
    if (!doc || !report || !page) return
    const res = await execute('report.page.setMobileLayout' as never, {
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      ...(layout.autoStack ? { autoStack: true } : { placed: layout.visuals }),
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
    status = { message: 'Saved mobile layout', isError: false }
  }

  async function createBookmark(displayName: string) {
    if (!doc || !report) return
    const res = await execute('report.bookmark.create' as never, {
      docId: doc.summary.docId,
      report: report.name,
      displayName,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function updateBookmark(bookmark: string) {
    if (!doc || !report) return
    const res = await execute('report.bookmark.update' as never, {
      docId: doc.summary.docId,
      report: report.name,
      bookmark,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function renameBookmark(bookmark: string, newName: string) {
    if (!doc || !report) return
    const res = await execute('report.bookmark.rename' as never, {
      docId: doc.summary.docId,
      report: report.name,
      bookmark,
      newName,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function deleteBookmark(bookmark: string) {
    if (!doc || !report) return
    const res = await execute('report.bookmark.delete' as never, {
      docId: doc.summary.docId,
      report: report.name,
      bookmark,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function groupBookmarks(groupName: string, bms: string[]) {
    if (!doc || !report) return
    const res = await execute('report.bookmark.group' as never, {
      docId: doc.summary.docId,
      report: report.name,
      groupName,
      bookmarks: bms,
    } as never)
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function ungroupBookmarks(groupId: string) {
    if (!doc || !report) return
    const res = await ops.reportBookmarkUngroup({ docId: doc.summary.docId, report: report.name, groupId })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function reorderBookmarks(orderedIds: string[], groupId?: string | null) {
    if (!doc || !report) return
    const res = await ops.reportBookmarkReorder({
      docId: doc.summary.docId,
      report: report.name,
      orderedIds,
      groupId: groupId ?? null,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setBookmarkOptions(
    bookmark: string,
    patch: { captureData?: boolean; captureDisplay?: boolean; captureCurrentPage?: boolean; targetVisuals?: 'all' | { selected: string[] } },
  ) {
    if (!doc || !report) return
    const res = await ops.reportBookmarkSetOptions({
      docId: doc.summary.docId,
      report: report.name,
      bookmark,
      ...patch,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function loadSlicerSyncMatrix(pageName: string, visualName: string) {
    if (!doc || !report) return null
    const res = await ops.reportSlicerGetSyncMatrix({
      docId: doc.summary.docId,
      report: report.name,
      page: pageName,
      visual: visualName,
    })
    if (!res.ok) {
      fail(res.error)
      return null
    }
    return {
      groupName: res.value.groupName ?? null,
      suggestedGroupName: res.value.suggestedGroupName,
      fieldChanges: res.value.fieldChanges,
      filterChanges: res.value.filterChanges,
      rows: res.value.rows.map((r) => ({
        pageName: r.pageName,
        pageDisplayName: r.pageDisplayName,
        sync: r.sync,
        visible: r.visible,
        disabledReason: r.disabledReason ?? null,
      })),
    }
  }

  async function applySlicerSyncMatrix(
    pageName: string,
    visualName: string,
    groupName: string,
    fieldChanges: boolean,
    filterChanges: boolean,
    pages: { pageId: string; sync: boolean; visible: boolean }[],
  ) {
    if (!doc || !report) return
    const res = await ops.reportSlicerApplySyncMatrix({
      docId: doc.summary.docId,
      report: report.name,
      sourcePage: pageName,
      sourceVisual: visualName,
      groupName,
      fieldChanges,
      filterChanges,
      pages: pages.map((p) => ({ page: p.pageId, sync: p.sync, visible: p.visible })),
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionSetVisibility(visualIds: number[], hidden: boolean) {
    if (!doc || !report || !page) return
    const res = await ops.reportSelectionSetVisibility({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds,
      hidden,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionRename(visualId: number, displayName: string) {
    if (!doc || !report || !page) return
    const res = await ops.reportSelectionRename({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualId,
      displayName,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionSetZOrder(orderedVisualIds: number[]) {
    if (!doc || !report || !page) return
    const res = await ops.reportSelectionSetZOrder({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      orderedVisualIds,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionSetTabOrder(opts: {
    orderedVisualIds?: number[]
    entries?: { visualId: number; tabOrder: number }[]
    resetByPosition?: boolean
  }) {
    if (!doc || !report || !page) return
    const res = await ops.reportSelectionSetTabOrder({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      ...opts,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionMoveInTree(visualIds: number[], targetGroupId: number | null, merge?: boolean) {
    if (!doc || !report || !page) return
    const res = await ops.reportSelectionMoveInTree({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds,
      targetGroupId,
      merge,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionGroupVisuals(visualIds: number[]) {
    if (!doc || !report || !page) return
    const res = await ops.reportVisualGroup({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      visualIds,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionUngroupVisual(groupId: number) {
    if (!doc || !report || !page) return
    const res = await ops.reportVisualUngroup({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      groupId,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function selectionMergeGroups(visualIds: number[]) {
    if (!doc || !report || !page) return
    const res = await ops.reportVisualMergeGroups({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page.id,
      groupIds: visualIds,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function createReportFilter(
    scope: 'report' | 'page' | 'visual',
    table: string,
    field: string,
    fieldKind: 'column' | 'measure' | 'hierarchyLevel',
  ) {
    if (!doc || !report) return
    const res = await ops.reportFilterCreate({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
      table,
      field,
      fieldKind,
      filterType: 'categorical',
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function updateReportFilter(
    scope: 'report' | 'page' | 'visual',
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
  ) {
    if (!doc || !report) return
    const res = await ops.reportFilterUpdate({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
      filterName,
      filterType: (patch.filterType ?? null) as never,
      config: (patch.config ?? null) as never,
      clearCondition: patch.clearCondition,
      displayName: patch.displayName ?? null,
      isLocked: patch.isLocked ?? null,
      isHidden: patch.isHidden ?? null,
      requireSingleSelection: patch.requireSingleSelection ?? null,
      isInvertedSelectionMode: patch.isInvertedSelectionMode ?? null,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function deleteReportFilter(scope: 'report' | 'page' | 'visual', filterName: string) {
    if (!doc || !report) return
    const res = await ops.reportFilterDelete({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
      filterName,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function reorderReportFilters(scope: 'report' | 'page' | 'visual', orderedNames: string[]) {
    if (!doc || !report) return
    const res = await ops.reportFilterReorder({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
      orderedNames,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function setFilterSortOrder(scope: 'report' | 'page' | 'visual', sortOrder: 'ascending' | 'descending' | 'custom') {
    if (!doc || !report) return
    const res = await ops.reportFilterSetSortOrder({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
      sortOrder,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function clearAllReportFilters(scope: 'report' | 'page' | 'visual') {
    if (!doc || !report) return
    const res = await ops.reportFilterClearAll({
      docId: doc.summary.docId,
      report: report.name,
      scope,
      pageId: scope === 'report' ? null : (page?.id ?? null),
      visualId: scope === 'visual' ? (selectedVisual?.id ?? null) : null,
    })
    if (!res.ok) return fail(res.error)
    await afterEdit()
  }

  async function loadFilterValues(table: string, column: string, search: string, offset: number, limit: number) {
    if (!doc || !report) return { values: [], totalDistinct: 0, hasMore: false }
    const res = await ops.reportFilterValues({
      docId: doc.summary.docId,
      report: report.name,
      pageId: page?.id ?? null,
      visualId: selectedVisual?.id ?? null,
      table,
      column,
      search,
      offset,
      limit,
      applyContextFilters: false,
    })
    if (!res.ok) throw new Error(res.error)
    return {
      values: res.value.values.map((v) => ({ value: v.value, label: v.label, count: v.count })),
      totalDistinct: res.value.totalDistinct,
      hasMore: res.value.hasMore,
    }
  }

  async function seeVisualData() {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await ops.canvasShowAsTable({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visual: selectedVisual.name,
    })
    if (!res.ok) return fail(res.error)
    canvasIncoming = res.value as unknown as RenderedPage
  }

  async function drillVisual(action: 'up' | 'down' | 'next' | 'expand') {
    if (!doc || !report || !page || !selectedVisual) return
    const res = await ops.canvasDrill({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visual: selectedVisual.name,
      action,
    })
    if (!res.ok) return fail(res.error)
    canvasIncoming = res.value as unknown as RenderedPage
  }

  async function updateColumnDataType(columnId: number, dataType: string) {
    if (!doc || !canEdit) return
    const res = await ops.modelColumnSetDataType({
      docId: doc.summary.docId,
      columnId,
      dataType: dataType as 'string' | 'int64' | 'double' | 'decimal' | 'dateTime' | 'boolean',
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
  }

  async function updateObjectFormat(objectId: number, format: StructuredFormatParam) {
    if (!doc || !canEdit) return
    const res = await ops.modelObjectSetFormat({ docId: doc.summary.docId, objectId, format })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
  }

  async function updateColumnSummarizeBy(columnId: number, summarizeBy: string | null) {
    if (!doc || !canEdit) return
    const res = await ops.modelColumnSetSummarizeBy({
      docId: doc.summary.docId,
      columnId,
      summarizeBy: summarizeBy as 'default' | 'none' | 'sum' | 'min' | 'max' | 'count' | 'average' | 'distinctCount' | null,
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
  }

  async function updateObjectDataCategory(objectId: number, dataCategory: string | null) {
    if (!doc || !canEdit) return
    const res = await ops.modelObjectSetDataCategory({ docId: doc.summary.docId, objectId, dataCategory })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
  }

  async function updateSortByColumn(columnId: number, sortByColumn: string | null) {
    if (!doc || !canEdit) return
    const res = await ops.modelColumnSetSortByColumn({ docId: doc.summary.docId, columnId, sortByColumn })
    if (!res.ok) {
      fail(res.error)
      return
    }
    await afterEdit()
  }

  async function applyDateTable(
    table: TableDto,
    dateColumn: string | null,
    calendarOptions: { calendarType: string | null; startMonth: number | null },
  ): Promise<string | null> {
    if (!doc || !canEdit) return 'This document cannot be edited.'
    const res = await ops.modelTableMarkAsDateTable({
      docId: doc.summary.docId,
      tableId: table.id,
      dateColumn,
      calendarOptions,
    })
    if (!res.ok) return res.error
    await afterEdit()
    status = {
      message: dateColumn ? `Marked '${table.name}' as date table` : `Cleared date table on '${table.name}'`,
      isError: false,
    }
    return null
  }

  async function applyDataGroup(
    _table: TableDto,
    column: ColumnDto,
    edit: boolean,
    name: string | null,
    spec: DataGroupSpecParam,
  ): Promise<string | null> {
    if (!doc || !canEdit) return 'This document cannot be edited.'
    const res = edit
      ? await ops.modelDataGroupUpdate({ docId: doc.summary.docId, columnId: column.id, name, spec })
      : await ops.modelDataGroupCreate({ docId: doc.summary.docId, columnId: column.id, name, spec })
    if (!res.ok) return res.error
    await afterEdit()
    status = { message: edit ? 'Updated data group' : 'Created data group', isError: false }
    return null
  }

  /** Undo / Redo (Quick Access Toolbar, Ctrl+Z, Ctrl+Y) of the newest step. */
  async function stepHistory(direction: 'undo' | 'redo') {
    const h = history
    if (!canEditDoc || saving || stepping || !(direction === 'undo' ? h?.canUndo : h?.canRedo)) return
    stepping = true
    const label = (direction === 'undo' ? h?.undoLabel : h?.redoLabel) ?? 'the last edit'
    const result = direction === 'undo' ? await backend.undo() : await backend.redo()
    if (result.ok) {
      status = { message: `${direction === 'undo' ? 'Undid' : 'Redid'} ${label}`, isError: false }
      await afterEdit()
    } else fail(result.error)
    stepping = false
  }

  /** Shows a question dialog; resolves the chosen id, or `null` when it is dismissed (Esc, ✕). */
  function ask(title: string, text: string[], choices: Choice[]): Promise<string | null> {
    backstage = null
    return new Promise((resolve) => {
      question?.resolve(null)
      question = { title, text, choices, resolve }
    })
  }

  function answer(id: string | null) {
    const q = question
    question = null
    q?.resolve(id)
  }

  /**
   * Before unsaved edits would be lost (close, open another file, quit) asks Save, Don't save or
   * Cancel, as Desktop does. Resolves `true` to go on: saved, or the edits are to be discarded.
   */
  async function confirmDiscard(): Promise<boolean> {
    if (!doc || !backend.hasBackend) return true
    const docId = doc.summary.docId
    const result = await backend.history()
    if (!result.ok || !result.value.dirty || docId !== doc?.summary.docId) return true
    history = result.value
    const choice = await ask('Unsaved changes', [`Do you want to save your changes to ${doc.summary.fileName}?`, "Don't save discards every edit since the last save."], [
      { id: 'save', label: 'Save', primary: true },
      { id: 'discard', label: "Don't save" },
      { id: 'cancel', label: 'Cancel' },
    ])
    if (choice === 'save') return saveDocument()
    return choice === 'discard'
  }

  /** Edits were written to disk: the TMDL view shows the files again, the title loses its `*`. */
  async function documentSaved() {
    clearExternal()
    tmdl = null
    tmdlError = null
    if (activeView === 'tmdl') void loadTmdl()
    await refreshHistory()
  }

  /**
   * File → Save (Ctrl+S): writes the edits into the opened PBIP project; any other format is saved
   * as a new project (Save as) after saying so. Resolves `true` once saved.
   */
  async function saveDocument(): Promise<boolean> {
    if (!doc || !canEditDoc || saving) return false
    if (!doc.summary.hasDiskPath) return saveAsProject(false)
    if (!editing.canSaveInPlace(doc.summary.format)) return saveAsProject(true)
    const fileName = doc.summary.fileName
    saving = true
    status = { message: `Saving ${fileName}…`, isError: false }
    // Like Desktop, the file keeps the slicer and filter state it is saved with.
    const state = await backend.persistState()
    if (!state.ok) {
      saving = false
      fail(state.error)
      return false
    }
    let result = await backend.save()
    if (!result.ok && result.kind === 'conflict') {
      const choice = await ask(
        'Files changed on disk',
        [result.error, 'Overwrite replaces them with this document. Cancel keeps them; your edits stay unsaved here.'],
        [
          { id: 'overwrite', label: 'Overwrite' },
          { id: 'cancel', label: 'Cancel', primary: true },
        ],
      )
      if (choice !== 'overwrite') {
        saving = false
        status = { message: 'Save cancelled', isError: false }
        return false
      }
      result = await backend.save(true)
    }
    saving = false
    if (!result.ok) {
      if (editing.needsSaveAs(result)) return saveAsProject(true)
      fail(result.error)
      return false
    }
    const saved = result.value
    const deleted = saved.deleted.length > 0 ? `, ${plural(saved.deleted.length, 'file')} deleted` : ''
    status = { message: `Saved ${fileName}: ${plural(saved.written.length, 'file')} written${deleted}`, isError: false }
    await documentSaved()
    return true
  }

  /**
   * File → Save as (Ctrl+Shift+S): the document, edits included, as a new PBIP project, which it
   * then is. With `explain`, says first why (File → Save of a PBIX, PBIT, BIM, …).
   */
  async function saveAsProject(explain = false): Promise<boolean> {
    if (!doc || !canEditDoc || saving) return false
    const summary = doc.summary
    if (explain) {
      const choice = await ask(
        'Save as a Power BI project',
        [
          `DashCraft saves edits as a Power BI project (PBIP) folder; ${summary.fileName} stays unchanged.`,
          'Data imported into the file is not carried over: refresh the project to load it.',
        ],
        [
          { id: 'saveAs', label: 'Save as project…', primary: true },
          { id: 'cancel', label: 'Cancel' },
        ],
      )
      if (choice !== 'saveAs') return false
    }
    let folder: string | null
    try {
      folder = await backend.pickFolder('Save as a Power BI project: choose an empty folder')
    } catch (e) {
      fail(`Folder dialog failed: ${String(e)}`)
      return false
    }
    if (!folder) return false
    saving = true
    status = { message: `Saving as a project in ${folder}…`, isError: false }
    const state = await backend.persistState()
    if (!state.ok) {
      saving = false
      fail(state.error)
      return false
    }
    let result = await backend.saveAs(folder)
    if (!result.ok && editing.folderNotEmpty(result)) {
      const choice = await ask(
        'Folder not empty',
        [`${folder} is not empty.`, 'Saving into it replaces the files the project writes and keeps the other files.'],
        [
          { id: 'overwrite', label: 'Save into it' },
          { id: 'cancel', label: 'Cancel', primary: true },
        ],
      )
      if (choice !== 'overwrite') {
        saving = false
        status = { message: 'Save cancelled', isError: false }
        return false
      }
      result = await backend.saveAs(folder, true)
    }
    saving = false
    if (!result.ok) {
      fail(result.error)
      return false
    }
    const saved = result.value
    clearExternal()
    externalUntracked = null
    await afterEdit()
    void refreshRecent()
    status = { message: `Saved as ${saved.pbipFile} in ${saved.projectDir}`, isError: false }
    toast(saved.warnings.length > 0 ? 'warning' : 'info', `Saved as ${saved.pbipFile}.${saved.warnings.map((w) => ` Note: ${w}.`).join('')}`)
    return true
  }

  // ---------------------------------------------------------------------------------------------
  // Row-level security: View as
  // ---------------------------------------------------------------------------------------------

  /** A view was applied or stopped: every view re-queries (canvas, grid, measures, Data pane). */
  function viewAsApplied(result: ViewAsResult) {
    viewAsOpen = false
    if (security) security = { ...security, viewAs: result.viewAs }
    const view = result.viewAs
    status = { message: view.active ? `Now viewing as ${viewAsLabel(view)}` : 'Stopped viewing as roles: all rows are shown again', isError: false }
    toast('info', status.message)
    void dataChanged()
  }

  async function stopViewAs() {
    if (stoppingViewAs) return
    stoppingViewAs = true
    const result = await backend.viewAs([], null)
    stoppingViewAs = false
    if (result.ok) viewAsApplied(result.value)
    else fail(result.error)
  }

  function reasonOf(table: string): string | null {
    const s = statuses.find((x) => x.name === table)?.lastRefresh?.status
    return s && s.state === 'error' ? (s.message ?? null) : null
  }

  // ---------------------------------------------------------------------------------------------
  // Refresh, blob map, CSV
  // ---------------------------------------------------------------------------------------------

  async function refreshRecentSources() {
    if (!backend.hasBackend) return
    const res = await execute('data.recentSources.list', {})
    if (res.ok) recentSources = res.value.sources
  }

  async function startRefreshWithMode(mode: 'schemaAndData' | 'schemaOnly' | 'dataOnly') {
    if (!doc || refreshing) return
    if (mode === 'schemaAndData') {
      await startRefresh(null, 'query')
      return
    }
    const docId = doc.summary.docId
    run = newRun(docId, null)
    status = {
      message: mode === 'schemaOnly' ? 'Refreshing schema only…' : 'Refreshing data only…',
      isError: false,
    }
    const res = await execute('data.refresh', { docId, source: 'query', mode })
    if (!res.ok) {
      status = { message: res.error, isError: true }
      run = null
      return
    }
    const report = res.value
    await refreshHistory()
    await dataChanged()
    const seconds = (report.durationMs / 1000).toFixed(1)
    status = {
      message: `${mode === 'schemaOnly' ? 'Schema refreshed' : 'Data refreshed'}: ${plural(report.tables.length, 'table')} in ${seconds} s`,
      isError: !report.ok,
    }
    run = null
  }

  async function startRefresh(tables: string[] | null, source: RefreshSource = 'query') {
    if (!doc || refreshing) return
    const docId = doc.summary.docId
    const fromCache = source === 'cache'
    // `cache` without a PBIP cache is the data saved in a PBIX: Desktop shows it without a note.
    const pbipCache = fromCache && doc.summary.cache !== null
    const asOf = formatTimestamp(doc.summary.cache?.modified)
    run = newRun(docId, tables)
    // Loading saved data is quick and quiet: the panel opens only if something fails.
    refreshPanelOpen = !fromCache
    status = {
      message: pbipCache ? 'Loading cached data…' : fromCache ? 'Loading data…' : tables ? `Refreshing ${tables.join(', ')}…` : 'Refreshing all tables…',
      isError: false,
    }
    const result = await backend.refresh(tables, source, (event) => {
      if (run && run.outcome === 'running' && run.docId === docId) run = applyProgress(run, event)
    })
    if (!run || run.docId !== docId || doc?.summary.docId !== docId) return
    if (result.ok) {
      const report = result.value
      run = applyReport(run, report)
      const failed = report.tables.filter((t) => t.status.state !== 'ok' || t.columns.some((c) => c.status.state !== 'ok')).length
      const seconds = (report.durationMs / 1000).toFixed(1)
      if (pbipCache) cacheNote = { asOf }
      else if (report.ok && tables === null) cacheNote = null
      const done = pbipCache
        ? `Loaded cached data${asOf ? ` (as of ${asOf})` : ''}: ${plural(report.tables.length, 'table')} in ${seconds} s`
        : fromCache
          ? `Loaded ${plural(report.tables.length, 'table')} in ${seconds} s`
          : `Refreshed ${plural(report.tables.length, 'table')} in ${seconds} s`
      if (report.ok) {
        status = { message: done, isError: false }
        refreshPanelOpen = false
        toast('info', status.message)
      } else {
        status = {
          message: `${pbipCache ? 'Cached data loaded' : fromCache ? 'Data loaded' : 'Refresh finished'} in ${seconds} s: ${plural(failed, 'table')} with errors`,
          isError: true,
        }
        refreshPanelOpen = true
      }
    } else if (result.kind === 'cancelled') {
      run = stopRun(run, 'cancelled')
      status = { message: 'Refresh cancelled — the previous data is kept', isError: false }
    } else {
      run = stopRun(run, 'error', result.error)
      fail(result.error)
    }
    await dataChanged()
  }

  async function cancelRefresh() {
    if (!run || run.outcome !== 'running') return
    run = { ...run, cancelling: true }
    const result = await backend.cancelRefresh()
    if (!result.ok) fail(result.error)
  }

  async function chooseBlobMap() {
    try {
      const path = await backend.pickFile('Choose a blob map (blob-map.json)', [{ name: 'Blob map', extensions: ['json'] }])
      if (!path) return
      const result = await backend.setBlobMap(path)
      if (!result.ok) {
        fail(result.error)
        return
      }
      blobMap = result.value
      toast('info', `Blob map ${baseName(path)} will be used by the next refresh.`)
    } catch (e) {
      fail(`Open dialog failed: ${String(e)}`)
    }
  }

  async function clearBlobMap() {
    const result = await backend.setBlobMap(null)
    if (result.ok) {
      blobMap = result.value
      toast('info', 'Blob map cleared: blob sources are offline.')
    } else fail(result.error)
  }

  function csvLoaded(table: string, result: CsvLoad) {
    csvTarget = null
    if (run) run = applyReport(run, result.report, false)
    const warnings = result.report.diagnostics.filter((d) => d.severity !== 'info')
    const message = `Loaded ${plural(result.rows, 'row')} into ${table} from CSV`
    status = { message, isError: false }
    toast(warnings.length > 0 ? 'warning' : 'info', `${message}${warnings.length > 0 ? ` (${plural(warnings.length, 'warning')}: ${warnings[0].message})` : ''}.`)
    void dataChanged()
  }

  // ---------------------------------------------------------------------------------------------
  // Selection and navigation
  // ---------------------------------------------------------------------------------------------

  function setView(view: ViewId) {
    if (view !== 'report' && formatPainterSource) formatPainterSource = null
    activeView = view
    backstage = null
    if (view === 'tmdl') void loadTmdl()
    if (view === 'report') void probeOsClipboard()
  }

  // ---------------------------------------------------------------------------------------------
  // Clipboard (Paste, Cut, Copy, Format Painter)
  // ---------------------------------------------------------------------------------------------

  function refreshFocusContext() {
    textFocus = probeFocusedTextTarget()
    domSelectionText = typeof window !== 'undefined' ? (window.getSelection()?.toString() ?? '') : ''
  }

  async function probeOsClipboard() {
    if (activeView !== 'report' || !doc) return
    const read = await readSystemClipboard()
    if (!read.ok) {
      osClipboardNeedsGesture = read.denied
      return
    }
    osClipboardNeedsGesture = false
    osHasVisualClipboard = parseVisualClipboard(read.text) !== null
  }

  async function copyVisual(target: VisualDto | null = selectedVisual) {
    if (!doc || !report || !page || !target || !backend.hasBackend) return
    const res = await ops.reportClipboardCopy({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visuals: [target.name],
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    hasWorkspaceVisualClipboard = true
    osHasVisualClipboard = true
    const json = serializeVisualClipboard(res.value.payload)
    lastWrittenVisualJson = json
    void writeSystemClipboard(json)
    const count = res.value.visuals.length
    status = { message: `Copied ${count === 1 ? visualLabel(target) : `${count} visuals`}`, isError: false }
  }

  async function cutVisual(target: VisualDto | null = selectedVisual) {
    if (!doc || !report || !page || !target || !backend.hasBackend) return
    const label = visualLabel(target)
    const res = await ops.reportClipboardCut({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visuals: [target.name],
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    hasWorkspaceVisualClipboard = true
    osHasVisualClipboard = true
    const json = serializeVisualClipboard(res.value.payload)
    lastWrittenVisualJson = json
    void writeSystemClipboard(json)
    if (selectedVisualIds.includes(target.id) || res.value.visuals.includes(selectedVisual?.name ?? '')) {
      selectedVisualIds = []
      if (selected === target.id) {
        selected = null
        details = null
        detailsError = null
      }
    }
    await afterEdit()
    const count = res.value.visuals.length
    status = { message: `Cut ${count === 1 ? label : `${count} visuals`}`, isError: false }
  }

  async function pasteVisual() {
    if (!doc || !report || !page || !backend.hasBackend) return
    const read = await readSystemClipboard()
    const osText = read.ok ? read.text : null
    const osPayload = osText ? parseVisualClipboard(osText) : null

    let useWorkspace = false
    if (osPayload) {
      useWorkspace = hasWorkspaceVisualClipboard && osText === lastWrittenVisualJson
    } else if (hasWorkspaceVisualClipboard) {
      useWorkspace = true
    } else {
      if (osText && osText.trim().length > 0) {
        toast('info', 'Clipboard contains text, not DashCraft visuals.')
        status = { message: 'Clipboard does not contain DashCraft visuals', isError: false }
      } else {
        toast('info', 'Nothing to paste: copy or cut a visual first.')
        status = { message: 'Clipboard is empty', isError: false }
      }
      return
    }

    const res = await ops.reportClipboardPaste({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      ...(useWorkspace || !osPayload ? {} : { payload: osPayload }),
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    const pastedNames = res.value.visuals
    const warnings = res.value.warnings ?? []
    await afterEdit()
    const firstPasted = pastedNames[0] ? page?.visuals.find((v) => v.name === pastedNames[0]) : undefined
    if (firstPasted) selectVisual(firstPasted.id)
    const message = `Pasted ${plural(pastedNames.length, 'visual')}`
    status = { message, isError: false }
    if (warnings.length > 0) toast('warning', `${message}. ${warnings.join('; ')}`)
  }

  async function deleteVisual(target: VisualDto | null = selectedVisual) {
    if (!doc || !report || !page || !target || !backend.hasBackend) return
    const label = visualLabel(target)
    const res = await ops.reportVisualDelete({
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visuals: [target.name],
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    if (selectedVisualIds.includes(target.id) || res.value.deleted.includes(selectedVisual?.name ?? '')) {
      selectedVisualIds = []
      if (selected === target.id) {
        selected = null
        details = null
        detailsError = null
      }
    }
    await afterEdit()
    const count = res.value.deleted.length
    status = { message: `Deleted ${count === 1 ? label : `${count} visuals`}`, isError: false }
  }

  function armFormatPainter(source: VisualDto | null = selectedVisual) {
    if (!report || !page || !source || source.isGroup) return
    const label = visualLabel(source)
    formatPainterSource = {
      report: report.name,
      page: page.name,
      visual: source.name,
      visualId: source.id,
      label,
    }
    status = {
      message: `Format painter active from '${label}': click a visual or group to apply formatting, or press Esc to cancel`,
      isError: false,
    }
  }

  function cancelFormatPainter() {
    if (!formatPainterSource) return
    formatPainterSource = null
    status = { message: 'Format painter cancelled', isError: false }
  }

  function toggleFormatPainter() {
    if (formatPainterSource) cancelFormatPainter()
    else armFormatPainter(selectedVisual)
  }

  async function applyFormatPainter(target: VisualDto) {
    const src = formatPainterSource
    formatPainterSource = null
    if (!src || !doc || !report || !page || !backend.hasBackend) return
    const res = await ops.reportFormatPainterApply({
      docId: doc.summary.docId,
      sourceReport: src.report,
      sourcePage: src.page,
      sourceVisual: src.visual,
      targetReport: report.name,
      targetPage: page.name,
      targetVisual: target.name,
    })
    if (!res.ok) {
      fail(res.error)
      return
    }
    selectVisual(target.id)
    if (res.value.changed) {
      await afterEdit()
      const count = res.value.appliedTo.length
      status = {
        message: `Applied formatting to ${count === 1 ? visualLabel(target) : `${count} visuals`}`,
        isError: false,
      }
    } else {
      status = { message: 'Formatting already matches source visual', isError: false }
    }
  }

  function visualContextAction(action: 'cut' | 'copy' | 'paste' | 'formatPainter' | 'delete', visual: VisualDto | null) {
    switch (action) {
      case 'cut':
        if (visual) void cutVisual(visual)
        break
      case 'copy':
        if (visual) void copyVisual(visual)
        break
      case 'paste':
        void pasteVisual()
        break
      case 'formatPainter':
        if (visual && !visual.isGroup) armFormatPainter(visual)
        break
      case 'delete':
        if (visual) void deleteVisual(visual)
        break
    }
  }

  async function handleCopy() {
    const input = activeTextControl()
    if (input) {
      const text = copyFromTextControl(input)
      if (text != null) {
        lastTextClipboard = text
        void writeSystemClipboard(text)
        status = { message: 'Copied text', isError: false }
      }
      return
    }
    switch (activeView) {
      case 'report':
        await copyVisual(selectedVisual)
        break
      case 'dax': {
        const text = daxView?.copy() ?? null
        if (text != null) {
          lastTextClipboard = text
          void writeSystemClipboard(text)
          status = { message: 'Copied DAX query text', isError: false }
        }
        break
      }
      case 'tmdl': {
        const payload = tmdlView?.getCopyPayload() ?? null
        if (payload) {
          lastTextClipboard = payload.text
          void writeSystemClipboard(payload.text)
          status = { message: `Copied ${payload.label}`, isError: false }
        }
        break
      }
      case 'table': {
        const payload = (await tableView?.copySelection()) ?? null
        if (payload) {
          lastTextClipboard = payload.text
          void writeSystemClipboard(payload.text)
          status = { message: `Copied ${payload.label}`, isError: false }
        }
        break
      }
    }
  }

  async function handleCut() {
    const input = activeTextControl()
    if (input) {
      const text = cutFromTextControl(input)
      if (text != null) {
        lastTextClipboard = text
        void writeSystemClipboard(text)
        refreshFocusContext()
        status = { message: 'Cut text', isError: false }
      }
      return
    }
    if (activeView === 'report') {
      await cutVisual(selectedVisual)
    } else if (activeView === 'dax') {
      const text = daxView?.cut() ?? null
      if (text != null) {
        lastTextClipboard = text
        void writeSystemClipboard(text)
        status = { message: 'Cut DAX query text', isError: false }
      }
    }
  }

  async function handlePaste() {
    const input = activeTextControl()
    if (input) {
      const read = await readSystemClipboard()
      const text = read.ok ? read.text : lastTextClipboard
      if (text != null && text.length > 0) {
        pasteIntoTextControl(input, text)
        refreshFocusContext()
        status = { message: 'Pasted text', isError: false }
      } else if (!read.ok) {
        toast('info', 'Clipboard access is blocked here; use Ctrl+V / ⌘V inside the field.')
      }
      return
    }
    if (activeView === 'report') {
      await pasteVisual()
    } else if (activeView === 'dax') {
      const read = await readSystemClipboard()
      const text = read.ok ? read.text : lastTextClipboard
      if (text != null && text.length > 0) {
        daxView?.paste(text)
        status = { message: 'Pasted text into DAX query', isError: false }
      } else if (!read.ok) {
        toast('info', 'Clipboard access is blocked here; use Ctrl+V / ⌘V in the editor.')
      }
    }
  }

  function copyGridText(text: string, label: string) {
    lastTextClipboard = text
    void writeSystemClipboard(text)
    status = { message: `Copied ${label}`, isError: false }
  }

  function showTable(name: string) {
    const table = doc?.tree.tables.find((t) => t.name === name)
    if (!table) return
    setView('table')
    void select(table.id)
  }

  async function select(id: number) {
    selected = id
    const owner = owners.get(id)
    if (owner) {
      lastTableId = owner.id
      if (activeView === 'tmdl' && tmdl) tmdlPath = tmdl.files.find((f) => f.table === owner.name)?.path ?? tmdlPath
    }
    const seq = ++detailsSeq
    detailsLoading = true
    detailsError = null
    const result = await backend.objectDetails(id)
    if (seq !== detailsSeq) return
    detailsLoading = false
    if (result.ok) {
      details = result.value
    } else {
      details = null
      detailsError = result.error
    }
  }

  function selectVisual(id: number | null, additive = false) {
    selectedVisualIds = toggleSelectionIds(selectedVisualIds, id, additive)
    const primary = selectedVisualIds.length > 0 ? selectedVisualIds[selectedVisualIds.length - 1] : null
    if (primary != null) void select(primary)
  }

  function setSelectedVisualIds(ids: number[]) {
    selectedVisualIds = [...ids]
    const primary = selectedVisualIds.length > 0 ? selectedVisualIds[selectedVisualIds.length - 1] : null
    if (primary != null) void select(primary)
  }

  /** Shows a page of the current report; the page left is pushed on the Back history. */
  function selectPage(id: number, remember = true) {
    showPage(report?.id ?? null, id, remember)
  }

  /** Shows page `id` of report `toReport` (another report after a cross-report drillthrough). */
  function showPage(toReport: number | null, id: number, remember = true) {
    const current = report && page ? { report: report.id, page: page.id } : null
    if (remember && current && (current.page !== id || current.report !== toReport)) navHistory = [...navHistory.slice(-49), current]
    if (toReport != null) reportId = toReport
    pageId = id
    selectedVisualIds = []
  }

  function selectReport(id: number) {
    reportId = id
    pageId = null
    selectedVisualIds = []
    navHistory = []
  }

  // ---------------------------------------------------------------------------------------------
  // Interactive canvas
  // ---------------------------------------------------------------------------------------------

  // A new page starts without canvas state until its first render.
  $effect(() => {
    void page?.id
    void report?.id
    untrack(() => {
      canvasInfo = null
      canvasIncoming = null
      canvasFilters = null
    })
  })

  function canvasRendered(dto: RenderedPage) {
    if (dto.report !== report?.name || dto.page !== page?.name) return
    if (!canvasInfo && dto.warnings.length > 0) toast('warning', `Saved slicer selection not applied: ${dto.warnings[0]}`)
    canvasInfo = dto
    const ext = dto as RenderedPage & { paused?: boolean; optimizationPreset?: 'queryReduction' | 'interactivity' | 'customize' }
    if (typeof ext.paused === 'boolean') visualsPaused = ext.paused
    if (ext.optimizationPreset) optimizationPreset = ext.optimizationPreset
    // Only a changed filter context re-evaluates the Measures panel (not every scroll).
    if (JSON.stringify(dto.effectiveFilters) !== JSON.stringify(canvasFilters)) canvasFilters = dto.effectiveFilters
  }

  async function togglePauseVisuals() {
    if (!doc) return
    const next = !visualsPaused
    const r = await execute('canvas.setPaused', {
      docId: doc.summary.docId,
      report: report?.name,
      paused: next,
    })
    if (!r.ok) return fail(r.error)
    visualsPaused = next
    toast('info', next ? 'Visual queries paused.' : 'Visual queries resumed.')
    if (!next) await refreshVisuals()
  }

  async function refreshVisuals() {
    if (!doc || !report || !page) return
    const r = await execute('canvas.refreshVisuals', {
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
    })
    if (!r.ok) return fail(r.error)
    const rendered = r.value as unknown as RenderedPage
    canvasIncoming = rendered
    canvasRendered(rendered)
  }

  async function setOptimizationPreset(preset: 'queryReduction' | 'interactivity' | 'customize') {
    if (!doc || !report) return
    const r = await execute('report.settings.setOptimizationPreset', {
      docId: doc.summary.docId,
      report: report.name,
      preset,
    })
    if (!r.ok) return fail(r.error)
    optimizationPreset = preset
    await afterEdit()
    await refreshVisuals()
    toast('info', `Optimization preset set to ${preset === 'queryReduction' ? 'Query reduction' : preset === 'interactivity' ? 'Interactivity' : 'Customize'}.`)
  }

  async function saveVisualCalcs(visualName: string, calculations: VisualCalcEntry[]) {
    if (!doc || !report || !page) return
    const r = await execute('report.visual.calc.set', {
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visual: visualName,
      calculations: calculations.map((c) => ({
        name: c.name,
        expression: c.expression,
        formatString: c.formatString ?? null,
        hidden: c.hidden ?? false,
      })),
    })
    if (!r.ok) return fail(r.error)
    visualCalcsByVisual = { ...visualCalcsByVisual, [visualName]: calculations }
    await afterEdit()
    await refreshVisuals()
  }

  async function saveSparklines(visualName: string, sparklines: SparklineItem[]) {
    if (!doc || !report || !page) return
    const r = await execute('report.visual.sparkline.set', {
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      visual: visualName,
      sparklines: sparklines.map((s) => ({
        name: s.name,
        yField: s.yField,
        xField: s.xField,
        chartType: s.chartType,
        color: s.color ?? null,
      })),
    })
    if (!r.ok) return fail(r.error)
    sparklinesByVisual = { ...sparklinesByVisual, [visualName]: sparklines }
    await afterEdit()
    await refreshVisuals()
  }

  function canvasAction(action: CanvasAction) {
    switch (action.kind) {
      case 'back': {
        const previous = navHistory.at(-1)
        if (previous == null || !reports.some((r) => r.id === previous.report && r.pages.some((p) => p.id === previous.page))) {
          toast('info', 'There is no previous page to go back to.')
          return
        }
        navHistory = navHistory.slice(0, -1)
        showPage(previous.report, previous.page, false)
        break
      }
      case 'navigate': {
        const target = report ? backend.pageIdOf(report.id, action.page) : null
        if (target != null) selectPage(target)
        else toast('info', `The page ${action.displayName} is not in this report.`)
        break
      }
      case 'webUrl':
        if (backend.isSafeWebUrl(action.url)) {
          webLink = action.url
        } else {
          toast('warning', 'Blocked unsafe web URL scheme.')
        }
        break
      case 'bookmark': {
        // The backend has already applied the bookmark's slicer and cross-filter state.
        if (action.page != null && action.page !== page?.name) {
          const target = report ? backend.pageIdOf(report.id, action.page) : null
          if (target != null) selectPage(target)
        }
        activeBookmark = action.name
        status = { message: bookmarkMessage(action.displayName, action.notApplied ?? []), isError: false }
        break
      }
      case 'drillthrough': {
        // The backend has already filtered the drillthrough page; Back returns to this one.
        const toReport = action.report ? backend.reportIdOf(action.report) : (report?.id ?? null)
        const target = toReport != null ? backend.pageIdOf(toReport, action.page) : null
        if (toReport == null || target == null) {
          toast('info', `The page ${action.displayName} is not in ${action.report ? `the report ${action.report}` : 'this report'}.`)
          break
        }
        showPage(toReport, target)
        const skipped = action.notApplied ?? []
        status = {
          message: `Drilled through to ${action.displayName}${skipped.length > 0 ? `; filters not kept: ${skipped.join(', ')}` : ''}`,
          isError: false,
        }
        break
      }
      case 'notAvailable':
        toast('info', action.message)
        break
    }
  }

  function bookmarkMessage(name: string, skipped: string[]): string {
    return `Bookmark ${name} applied${skipped.length > 0 ? `; not applied yet: ${skipped.join(', ')}` : ''}`
  }

  // The Bookmarks pane lists the current report's bookmarks; they are read when it opens.
  $effect(() => {
    const key = doc && report ? `${doc.summary.docId}:${report.id}` : null
    const open = panes.bookmarks
    untrack(() => {
      if (key !== bookmarksKey) {
        bookmarksKey = key
        bookmarks = null
        bookmarksError = null
        activeBookmark = null
        slideshow = null
      }
      if (key != null && open && bookmarks == null && bookmarksError == null && report) void loadBookmarks(report.id, key)
    })
  })

  async function loadBookmarks(reportId: number, key: string) {
    const result = await backend.reportBookmarks(reportId)
    if (key !== bookmarksKey || bookmarks != null) return
    if (result.ok) bookmarks = result.value
    else if (result.kind !== 'cancelled') bookmarksError = result.error
  }

  /** Applies a bookmark from the Bookmarks pane or the slideshow (as a bookmark button does). */
  async function applyBookmark(name: string) {
    if (!report || !page) return
    const result = await backend.applyBookmark(report.id, page.id, name)
    if (!result.ok) {
      if (result.kind !== 'cancelled') fail(result.error)
      return
    }
    const out = result.value
    activeBookmark = out.bookmark
    const target = out.navigated ? backend.pageIdOf(report.id, out.rendered.page) : null
    // A new page renders itself with the bookmark's state; the current one takes the render.
    if (target != null) selectPage(target)
    else canvasIncoming = out.rendered
    status = { message: bookmarkMessage(out.displayName, out.notApplied), isError: false }
  }

  /** View: shows the bookmarks one after the other from the first, with a bar to step through them. */
  async function startSlideshow() {
    if (!bookmarks || bookmarks.length === 0) return
    slideshow = 0
    await applyBookmark(bookmarks[0].name)
    await tick()
    slideshowBar?.querySelector<HTMLButtonElement>('button.next:not(:disabled), button.exit')?.focus()
  }

  async function stepSlideshow(delta: number) {
    if (slideshow == null || !bookmarks) return
    const next = slideshow + delta
    if (next < 0 || next >= bookmarks.length) return
    slideshow = next
    await tick()
    // At the first or last bookmark the pressed button turns disabled: keep the focus in the bar.
    const focused = document.activeElement
    if (slideshowBar && (!slideshowBar.contains(focused) || (focused as HTMLButtonElement).disabled)) slideshowBar.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus()
    await applyBookmark(bookmarks[next].name)
  }

  function exitSlideshow() {
    slideshow = null
    status = { message: 'Bookmark slideshow closed', isError: false }
    document.querySelector<HTMLButtonElement>('.bookmarks button.view')?.focus()
  }

  function slideshowKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      event.preventDefault()
      exitSlideshow()
    }
  }

  async function resetCanvas() {
    if (!report || !page) return
    const result = await backend.resetPage(report.id, page.id)
    if (result.ok) {
      canvasIncoming = result.value
      status = { message: 'Reset to default: the report’s saved slicer selections', isError: false }
    } else if (result.kind !== 'cancelled') fail(result.error)
  }

  async function clearCanvasSelection(visual: string) {
    if (!report || !page) return
    const result = await backend.clearSelections(report.id, page.id, visual)
    if (result.ok) canvasIncoming = result.value
    else if (result.kind !== 'cancelled') fail(result.error)
  }

  function selectVisualByName(name: string) {
    const v = page?.visuals.find((x) => x.name === name)
    if (v) selectVisual(v.id)
  }

  async function copyLink(url: string) {
    try {
      await navigator.clipboard.writeText(url)
      toast('info', 'Link copied.')
    } catch {
      toast('warning', 'The link could not be copied; select it and copy it manually.')
    }
  }

  /** A field chip of the Visualizations pane: select the model object it refers to. */
  function selectField(table: string | null, field: string | null) {
    if (!table || !field) return
    const t = doc?.tree.tables.find((x) => x.name.toLowerCase() === table.toLowerCase())
    const item = t?.measures.find((m) => m.name.toLowerCase() === field.toLowerCase()) ?? t?.columns.find((c) => c.name.toLowerCase() === field.toLowerCase())
    if (item) void select(item.id)
  }

  // The page's filter state (report + page filters) for the canvas (renderer slot).
  $effect(() => {
    const r = report?.id ?? null
    const p = page?.id ?? null
    const mine = ++filterSeq
    pageFilters = null
    if (r == null || !localModel || !backend.hasBackend) return
    void backend.reportFilters(r, p).then((result) => {
      if (mine === filterSeq && result.ok) pageFilters = result.value
    })
  })

  // The page's own Page view setting is the default zoom mode.
  $effect(() => {
    const option = page?.displayOption ?? ''
    untrack(() => {
      if (zoomMode === 'custom') return
      zoomMode = option === 'FitToWidth' ? 'fitWidth' : option === 'ActualSize' ? 'actual' : 'fitPage'
    })
  })

  function onMeasures(values: MeasureValue[]) {
    measureValues = new Map(values.filter((m) => m.id != null && m.error == null).map((m) => [m.id as number, m.formatted ?? '']))
  }

  function quickQuery(text: string) {
    if (activeView !== 'dax') setView('dax')
    queueMicrotask(() => daxView?.addQuery(text, true))
  }

  function dataContext(target: DataTarget): MenuItem[] {
    const items: MenuItem[] = []
    if (target.kind === 'table') {
      const t = target.table
      const s = statuses.find((x) => x.name === t.name)
      items.push(
        ...properties(t.id),
        { label: 'Refresh data', icon: 'refresh', enabled: canRefresh && !refreshing && t.kind !== 'remote', onclick: () => void startRefresh([t.name]) },
        { label: 'Load CSV manually…', icon: 'csv', enabled: (s?.canLoadCsv ?? false) && backend.hasBackend && !refreshing, onclick: () => (csvTarget = { table: t.name, reason: reasonOf(t.name) }) },
        { label: 'View data', icon: 'data', onclick: () => showTable(t.name) },
        { separator: true, label: '' },
        { header: true, label: 'Quick queries' },
        { label: 'Show top 100 rows', icon: 'play', enabled: localModel, onclick: () => quickQuery(`EVALUATE\n\tTOPN(100, ${daxTableRef(t.name)})\n`) },
      )
    } else if (target.field.kind === 'measure') {
      const m = target.field.item
      const name = m.name.replaceAll(']', ']]')
      const explain = explainAction(m, target.table)
      items.push(
        ...properties(m.id),
        { label: 'Explain with AI', icon: 'ai', enabled: explain.enabled, title: explain.title, onclick: explain.run },
        { separator: true, label: '' },
        { header: true, label: 'Quick queries' },
        { label: 'Evaluate', icon: 'play', enabled: localModel, onclick: () => quickQuery(`EVALUATE\n\tROW("${m.name.replaceAll('"', '""')}", [${name}])\n`) },
        {
          label: 'Define and evaluate',
          icon: 'play',
          enabled: localModel,
          onclick: () => quickQuery(`DEFINE\n\tMEASURE ${daxColumnRef(target.table.name, m.name)} =\n\t\t${m.expression.trim().replaceAll('\n', '\n\t\t')}\n\nEVALUATE\n\tROW("${m.name.replaceAll('"', '""')}", [${name}])\n`),
        },
      )
    } else if (target.field.kind === 'column') {
      const c = target.field.item
      items.push(
        ...properties(c.id),
        { label: 'View data', icon: 'data', onclick: () => showTable(target.table.name) },
        { separator: true, label: '' },
        { header: true, label: 'Quick queries' },
        { label: 'Show data preview', icon: 'play', enabled: localModel, onclick: () => quickQuery(`EVALUATE\n\tTOPN(100, DISTINCT(${daxColumnRef(target.table.name, c.name)}))\n`) },
      )
    } else {
      items.push(...properties(target.field.item.id))
    }
    return items
  }

  /** "Properties" for the Data pane context menu (the Model view always shows the pane). */
  function properties(id: number): MenuItem[] {
    if (activeView === 'model') return []
    return [
      {
        label: 'Properties',
        icon: 'settings',
        onclick: () => {
          void select(id)
          panes = { ...panes, properties: true }
          collapsed = { ...collapsed, properties: false }
        },
      },
      { separator: true, label: '' },
    ]
  }

  // ---------------------------------------------------------------------------------------------
  // AI (opt-in)
  // ---------------------------------------------------------------------------------------------

  async function refreshAi() {
    aiStatus = await ai.loadStatus()
  }

  function openAiOptions() {
    backstage = null
    optionsPage = 'ai'
    optionsOpen = true
  }

  // ---------------------------------------------------------------------------------------------
  // Document recovery (Auto recovery journals of a session that ended without saving)
  // ---------------------------------------------------------------------------------------------

  /** Shows Document recovery when an earlier session left unsaved edits; hides it when none are left. */
  async function checkRecovery() {
    if (!backend.hasBackend) return
    const listed = await backend.recoverableEdits()
    recovery = listed.ok && listed.value.journals.length > 0 ? listed.value.journals : null
  }

  async function restoreRecovery(id: string) {
    if (!(await confirmDiscard())) return
    const seq = ++openSeq
    recoveryPending = id
    let done: string | null = null
    busy = true
    busyLabel = 'Restoring unsaved edits…'
    status = { message: busyLabel, isError: false }
    try {
      const restored = await backend.restoreRecovery(id)
      if (seq !== openSeq) {
        if (restored.ok) void backend.closeDocument(restored.value.views.summary.docId, true)
        return
      }
      if (!restored.ok) {
        fail(restored.error)
        return
      }
      const { views, failed, replayed, edits } = restored.value
      showDocument(views)
      const name = views.summary.fileName
      if (failed) {
        toast('warning', `Restored ${replayed} of ${plural(edits, 'edit')} of ${name}: ${failed.command} failed (${failed.message}). Its recovery file is kept until you discard it.`)
      } else {
        done = `Restored ${plural(edits, 'unsaved edit')} of ${name}: save to keep them`
      }
    } finally {
      recoveryPending = null
      if (seq === openSeq) busy = false
      await checkRecovery()
    }
    // Said once Document recovery has closed and the focus has moved.
    if (done && seq === openSeq) {
      await focusAfterBar()
      void announce(done)
    }
  }

  async function discardRecovery(journal: backend.RecoveryJournal) {
    const name = journal.path ? baseName(journal.path) : 'this file'
    const choice = await ask('Discard unsaved edits', [`Delete the ${plural(journal.edits, 'unsaved edit')} of ${name}?`, 'They cannot be restored afterwards.'], [
      { id: 'discard', label: 'Discard', primary: true },
      { id: 'cancel', label: 'Cancel' },
    ])
    if (choice !== 'discard') return
    recoveryPending = journal.recoveryId
    try {
      const discarded = await backend.discardRecovery(journal.recoveryId)
      if (!discarded.ok) fail(discarded.error)
    } finally {
      recoveryPending = null
      await checkRecovery()
    }
  }

  // ---------------------------------------------------------------------------------------------
  // External changes (another program changed the open project's files): Reload, Keep mine, Compare
  // ---------------------------------------------------------------------------------------------

  function clearExternal() {
    external = null
    externalKept = null
    externalEpoch += 1
  }

  /** Checks the open project's files for external changes and shows or hides the notification bar. */
  async function checkExternal(docId: string) {
    if (externalChecking || saving || reloading || externalUntracked === docId || docId !== doc?.summary.docId) return
    externalChecking = true
    const epoch = externalEpoch
    try {
      const result = await backend.externalChanges(docId)
      if (epoch !== externalEpoch || docId !== doc?.summary.docId || !result.ok) return
      if (result.value === null) {
        externalUntracked = docId
        return
      }
      const changes = result.value
      if (changes.length === 0) {
        if (external) clearExternal()
        return
      }
      const key = changes.map((c) => `${c.change}:${c.path}`).join('\n')
      if (external?.key !== key) {
        external = { docId, changes, key }
        // The bar's own status role is not announced when it appears with its text: the status
        // bar's live region says it, once the bar is in place (NVDA may drop a live-region change
        // made in the same frame as the bar's insertion).
        const what = changes.length === 1 ? `${changes[0].path} was` : `${changes.length} project files were`
        const message = `Files changed on disk: ${what} changed by another program. Reload, Keep mine or Compare in the bar below the ribbon.`
        void (async () => {
          await new Promise((resolve) => setTimeout(resolve, ANNOUNCE_DELAY_MS))
          if (external?.key === key) status = { message, isError: false }
        })()
      }
    } finally {
      externalChecking = false
    }
  }

  /** Reload: rereads the project from disk (asking first when unsaved edits would be discarded). */
  async function reloadFromDisk() {
    if (!doc || reloading || saving) return
    const docId = doc.summary.docId
    const fileName = doc.summary.fileName
    compare = null
    const h = await backend.history()
    if (docId !== doc?.summary.docId) return
    const dirty = h.ok && h.value.dirty
    if (dirty) {
      const choice = await ask(
        'Reload from disk',
        [`Reloading rereads ${fileName} from disk and discards your unsaved edits.`, 'Keep mine keeps them instead; Save then asks before overwriting the files on disk.'],
        [
          { id: 'reload', label: 'Reload and discard edits' },
          { id: 'cancel', label: 'Cancel', primary: true },
        ],
      )
      if (choice !== 'reload' || docId !== doc?.summary.docId) return
    }
    const seq = ++openSeq
    reloading = true
    externalEpoch += 1
    busy = true
    busyLabel = `Reloading ${fileName}…`
    status = { message: busyLabel, isError: false }
    try {
      const result = await backend.reloadDocument(dirty)
      if (seq !== openSeq) return
      if (!result.ok) {
        fail(result.error)
        return
      }
      showDocument(result.value)
      await focusAfterBar()
      if (seq === openSeq) void announce(`Reloaded ${fileName} from disk`)
    } finally {
      reloading = false
      if (seq === openSeq) busy = false
    }
  }

  /** Keep mine: hides the bar for these changes; Save asks before overwriting them. */
  function keepMine() {
    compare = null
    externalKept = external?.key ?? null
    status = { message: 'Kept your version: Save asks before overwriting the files changed on disk', isError: false }
    void focusAfterBar()
  }

  /**
   * The bar or a dialog left with the focused button: focus goes to the ribbon tab (before the
   * bar), not the page.
   */
  async function focusAfterBar() {
    await new Promise((resolve) => setTimeout(resolve))
    const now = document.activeElement
    if (now && now !== document.body && now.isConnected) return
    document.querySelector<HTMLElement>('.ribbon [role="tab"][aria-selected="true"]')?.focus()
  }

  /**
   * Shows an outcome in the status bar once a focus move has been spoken: VoiceOver and Orca drop
   * a live-region change made just before the focus moves.
   */
  async function announce(message: string) {
    await new Promise((resolve) => setTimeout(resolve, ANNOUNCE_DELAY_MS))
    status = { message, isError: false }
  }

  /** Compare: the document, unsaved edits included, object by object with its files on disk. */
  async function compareWithDisk() {
    if (!doc) return
    backstage = null
    const request = { docId: doc.summary.docId, against: null, diff: null, error: null }
    compare = request
    const result = await backend.diffWithDisk()
    if (compare !== request) return
    compare = result.ok ? { ...request, diff: result.value } : { ...request, error: result.error }
  }

  /** File > Compare: the document, unsaved edits included, with another file or folder the user picks. */
  async function compareWithPath(kind: 'file' | 'folder') {
    if (!doc) return
    const docId = doc.summary.docId
    let path: string | null
    try {
      path = await backend.pickPath(kind, kind === 'folder' ? 'Compare with a PBIP or TMDL folder' : 'Compare with a Power BI file')
    } catch (e) {
      fail(`Open dialog failed: ${String(e)}`)
      return
    }
    if (!path || docId !== doc?.summary.docId) return
    backstage = null
    // The other side's label: its name, with its folder when it is named as this document.
    const parts = path.split(/[\\/]/).filter((s) => s)
    const base = parts.at(-1) ?? path
    const name = base === doc.summary.fileName && parts.length > 1 ? `${parts.at(-2)}/${base}` : base
    const request = { docId, against: name, diff: null, error: null }
    compare = request
    const result = await backend.diffWithPath(path)
    if (compare !== request) return
    compare = result.ok ? { ...request, diff: result.value } : { ...request, error: result.error }
  }

  /** Opens the Explain with AI pane for `measure` (a new request each time). */
  function explainMeasure(measure: MeasureDto, table: TableDto) {
    if (!doc) return
    explainTarget = { docId: doc.summary.docId, table: table.name, measure: measure.name, expression: measure.expression, seq: ++explainSeq }
    collapsed = { ...collapsed, explain: false }
  }

  async function addAiSuggestedVisual(vis: AiSuggestedVisual) {
    if (!doc || !report || !page) {
      toast('info', 'Open a report page to add the suggested visual.')
      return
    }
    const created = await execute(
      'report.visual.create' as never,
      { docId: doc.summary.docId, report: report.name, pageId: page.id, visualType: vis.visualType, title: vis.title } as never,
    )
    if (!created.ok) return fail(created.error)
    const visualId = (created.value as { visualId?: number }).visualId
    if (visualId) {
      for (const f of vis.fields) {
        await execute(
          'report.visual.projection.add' as never,
          {
            docId: doc.summary.docId,
            report: report.name,
            pageId: page.id,
            visualId,
            role: f.role,
            table: f.table,
            field: f.field,
            isMeasure: f.isMeasure,
          } as never,
        )
      }
      await afterEdit()
      selectVisual(visualId)
    } else {
      await afterEdit()
    }
    toast('info', `Added ${vis.title} to ${page.displayName}.`)
  }

  async function createAiSuggestedMeasure(m: AiSuggestedMeasure) {
    if (!doc) return
    const res = await execute(
      'model.measure.create' as never,
      { docId: doc.summary.docId, table: m.table, name: m.name, expression: m.expression } as never,
    )
    if (!res.ok) return fail(res.error)
    await afterEdit()
    toast('info', `Created measure ${m.table}[${m.name}].`)
  }

  /** Shows the consent dialog; resolves `true` only after "Allow and send" recorded the consent. */
  const askConsent: ai.AskConsent = (need, preview) =>
    new Promise<boolean>((resolve) => {
      consentRequest?.resolve(false)
      consentRequest = { need, preview, resolve }
    })

  function consentDone(granted: boolean) {
    const request = consentRequest
    consentRequest = null
    request?.resolve(granted)
    if (granted) void refreshAi()
  }

  /** File → Export: PBIP, PBIT, PDF, or PowerPoint (.pptx). */
  async function exportDocument(kind: 'pbip' | 'pbit' | 'pdf' | 'pptx', opts?: ExportReportOptions) {
    if (!doc) return
    const stem = doc.summary.fileName.replace(/\.[^.]+$/, '')
    const useMobile = opts?.mobile ?? mobileLayoutMode
    const selectedPages = opts?.pages
      ? opts.pages.split(',').map((s) => s.trim()).filter(Boolean)
      : []
    const pagesParam = selectedPages.length > 0 ? selectedPages : null
    try {
      if (kind === 'pbip') {
        const folder = await backend.pickFolder('Export as a Power BI project: choose an empty folder')
        if (!folder) return
        const result = await backend.exportPbip(folder)
        if (result.ok) toast('info', `Exported ${plural(result.value.files.length, 'file')} to ${folder}.`)
        else fail(result.error)
      } else if (kind === 'pbit') {
        const path = await backend.pickSavePath('Export as a Power BI template', `${stem}.pbit`, [{ name: 'Power BI template', extensions: ['pbit'] }])
        if (!path) return
        const result = await backend.exportPbit(path, report?.id ?? null)
        if (result.ok) toast('info', `Exported the template of ${result.value.report} to ${baseName(path)}.`)
        else fail(result.error)
      } else if (kind === 'pdf') {
        const path = await backend.pickSavePath('Export report to PDF', `${stem}.pdf`, [{ name: 'PDF document', extensions: ['pdf'] }])
        if (!path) return
        busy = true
        busyLabel = 'Exporting report to PDF…'
        const result = await execute('export.pdf' as never, {
          docId: doc.summary.docId,
          report: report?.name ?? null,
          outputPath: path,
          overwrite: true,
          pages: pagesParam,
          includeHidden: opts?.includeHidden ?? false,
          currentPageFirst: opts?.currentPageFirst ?? true,
          activePage: page?.name ?? null,
          useCurrentState: opts?.useCurrentState ?? true,
          dpi: opts?.dpi ?? 192,
          layout: useMobile ? 'mobile' : 'desktop',
        } as never)
        busy = false
        if (result.ok) {
          const out = result.value as { pageCount?: number }
          toast('info', `Exported ${plural(out.pageCount ?? 1, 'page')} to ${baseName(path)}.`)
        } else {
          fail(result.error)
        }
      } else {
        const path = await backend.pickSavePath('Export report to PowerPoint', `${stem}.pptx`, [{ name: 'PowerPoint presentation', extensions: ['pptx'] }])
        if (!path) return
        busy = true
        busyLabel = 'Exporting report to PowerPoint…'
        const result = await execute('export.pptx' as never, {
          docId: doc.summary.docId,
          report: report?.name ?? null,
          outputPath: path,
          overwrite: true,
          pages: pagesParam,
          includeHidden: opts?.includeHidden ?? false,
          currentPageFirst: opts?.currentPageFirst ?? true,
          activePage: page?.name ?? null,
          useCurrentState: opts?.useCurrentState ?? true,
          coverSlide: opts?.coverSlide ?? false,
          dpi: opts?.dpi ?? 192,
          layout: useMobile ? 'mobile' : 'desktop',
        } as never)
        busy = false
        if (result.ok) {
          const out = result.value as { slideCount?: number }
          toast('info', `Exported ${plural(out.slideCount ?? 1, 'slide')} to ${baseName(path)}.`)
        } else {
          fail(result.error)
        }
      }
      backstage = null
    } catch (e) {
      busy = false
      fail(`Export failed: ${String(e)}`)
    }
  }

  async function printReport(opts?: ExportReportOptions) {
    if (!doc || !report) return
    const useMobile = opts?.mobile ?? mobileLayoutMode
    const selectedPages = opts?.pages
      ? opts.pages.split(',').map((s) => s.trim()).filter(Boolean)
      : []
    const pagesParam = selectedPages.length > 0 ? selectedPages : null
    try {
      busy = true
      busyLabel = 'Preparing print PDF…'
      const result = await execute('export.print' as never, {
        docId: doc.summary.docId,
        report: report.name,
        pages: pagesParam,
        includeHidden: opts?.includeHidden ?? false,
        currentPageFirst: opts?.currentPageFirst ?? true,
        activePage: page?.name ?? null,
        useCurrentState: opts?.useCurrentState ?? true,
        dpi: opts?.dpi ?? 192,
        layout: useMobile ? 'mobile' : 'desktop',
        openAfterExport: true,
      } as never)
      busy = false
      if (result.ok) {
        const out = result.value as { pageCount?: number; outputPath?: string }
        toast('info', `Prepared print PDF (${plural(out.pageCount ?? 1, 'page')}) at ${out.outputPath ?? 'print job'}.`)
        backstage = null
      } else {
        fail(result.error)
      }
    } catch (e) {
      busy = false
      fail(`Print failed: ${String(e)}`)
    }
  }

  let printSvg = $state<string | null>(null)

  async function printCurrentPage() {
    if (!doc || !report || !page) return
    const res = await execute('render.page' as never, {
      docId: doc.summary.docId,
      report: report.name,
      page: page.name,
      format: 'svg',
      layout: mobileLayoutMode ? 'mobile' : 'desktop',
    } as never)
    if (!res.ok) return fail(res.error)
    const svg = (res.value as { svg?: string }).svg
    if (!svg) return
    printSvg = svg
    backstage = null
    requestAnimationFrame(() => {
      window.print()
      setTimeout(() => {
        printSvg = null
      }, 500)
    })
  }

  async function pickAndOpen(kind: 'file' | 'folder') {
    if (!(await confirmDiscard())) return
    try {
      const path = await backend.pickPath(kind)
      if (path) await openPath(path, true)
    } catch (e) {
      fail(`Open dialog failed: ${String(e)}`)
    }
  }

  function openBackstage(section: BackstageSection = doc ? 'open' : 'home') {
    backstage = section
    void refreshRecent()
  }

  function handleKeydown(event: KeyboardEvent) {
    const mod = event.metaKey || event.ctrlKey
    const shortcut = editing.editShortcut(event)
    const modalOpen = Boolean(backstage || question || document.querySelector('[aria-modal="true"]'))
    const editable = editing.isEditableTarget(event.target)
    const clip = modalOpen ? null : clipboardShortcut(event, editable, domSelectionText)
    if (shortcut) {
      // Ctrl+S never reaches the webview; Ctrl+Z / Ctrl+Y stay with a text field (`editShortcut`).
      if (shortcut === 'save' || shortcut === 'saveAs' || canEditDoc) event.preventDefault()
      if (!canEditDoc || question) return
      if (shortcut === 'save') void saveDocument()
      else if (shortcut === 'saveAs') void saveAsProject()
      else void stepHistory(shortcut)
    } else if (clip) {
      if (clip === 'copy' && ((activeView === 'report' && selectedVisual && backend.hasBackend) || (activeView === 'table' && clipboardStates.copy.enabled) || (activeView === 'tmdl' && clipboardStates.copy.enabled))) {
        event.preventDefault()
        void handleCopy()
      } else if (clip === 'cut' && activeView === 'report' && selectedVisual && backend.hasBackend) {
        event.preventDefault()
        void handleCut()
      } else if (clip === 'paste' && activeView === 'report' && canEditReport) {
        event.preventDefault()
        void handlePaste()
      }
    } else if (
      !modalOpen &&
      !editable &&
      activeView === 'report' &&
      selectedVisual &&
      backend.hasBackend &&
      (event.key === 'Delete' || event.key === 'Backspace')
    ) {
      event.preventDefault()
      void deleteVisual(selectedVisual)
    } else if (mod && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'n') {
      event.preventDefault()
      if (backend.hasBackend) void newBlankReport()
    } else if (mod && !event.altKey && event.key.toLowerCase() === 'o') {
      event.preventDefault()
      if (backend.hasBackend) void pickAndOpen(event.shiftKey ? 'folder' : 'file')
    } else if (event.ctrlKey && event.key === 'F1') {
      event.preventDefault()
      ribbonCollapsed = !ribbonCollapsed
    } else if (mod && (event.key === 'PageDown' || event.key === 'PageUp') && activeView === 'report' && report && pageIndex >= 0) {
      event.preventDefault()
      const next = report.pages[pageIndex + (event.key === 'PageDown' ? 1 : -1)]
      if (next) selectPage(next.id)
    } else if (event.key === 'F5' && activeView === 'dax') {
      event.preventDefault()
      void daxView?.run()
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'p') {
      if (report && page) {
        event.preventDefault()
        void printCurrentPage()
      }
    } else if (event.key === 'Escape') {
      if (backstage) backstage = null
      else if (diagnosticsOpen) diagnosticsOpen = false
      else if (formatPainterSource && !event.defaultPrevented && !document.querySelector('[aria-modal="true"]')) {
        event.preventDefault()
        cancelFormatPainter()
      }
    }
  }

  onMount(() => {
    let disposed = false
    let unlisten: (() => void) | undefined
    let unlistenOpen: (() => void) | undefined
    let unlistenClose: (() => void) | undefined
    let unlistenPqApplied: (() => void) | undefined
    daxTabs = [newTab(1, defaultQuery())]
    daxSeq = 1

    void (async () => {
      try {
        version = await backend.appVersion()
        aiDemo = await ai.demoMode()
        void refreshAi()
        const stopOpen = await backend.onOpenFileRequested((path) => void openPath(path))
        if (disposed) stopOpen()
        else unlistenOpen = stopOpen
        // Closing the window (✕, Alt+F4) asks about unsaved edits first.
        const stopClose = await backend.onCloseRequested(() => confirmDiscard())
        if (disposed) stopClose()
        else unlistenClose = stopClose
        if (backend.hasBackend) {
          const stopPq = await events.powerQueryApplied.listen((event) => {
            if (!event.payload.applied) return
            if (doc && event.payload.docId !== doc.summary.docId) return
            void refreshHistory()
            void dataChanged()
            void startRefresh(null, 'query')
          })
          if (disposed) stopPq()
          else unlistenPqApplied = stopPq
        }
        blobMap = await backend.blobMap()
        if (blobMap?.error) toast('warning', `Blob map not used: ${blobMap.error}`)
        if (!backend.hasBackend) {
          status = { message: 'Browser preview: start with `npm run tauri dev` to open files.', isError: false }
        }
        void refreshRecent()
        const fn = await backend.onFileDrop({
          hover: (active) => (dragActive = active),
          drop: (paths) => {
            // One document at a time: take the first dropped path.
            if (paths.length > 0) void openPath(paths[0])
          },
        })
        if (disposed) fn()
        else unlisten = fn
        // After a webview reload the backend workspace still holds the document: show it
        // without reparsing.
        const current = await backend.currentDocument()
        if (disposed) return
        if (current) {
          ++openSeq
          showDocument(current)
        } else {
          const startup = await backend.startupPath()
          if (startup && !disposed) await openPath(startup)
        }
        // Unsaved edits left by a session that ended without saving (Auto recovery).
        if (!disposed) await checkRecovery()
      } catch (e) {
        fail(`Startup failed: ${String(e)}`)
      }
    })()

    return () => {
      disposed = true
      unlisten?.()
      unlistenOpen?.()
      unlistenClose?.()
      unlistenPqApplied?.()
    }
  })
</script>

<svelte:window
  onkeydown={handleKeydown}
  onfocusin={refreshFocusContext}
  onfocusout={() => queueMicrotask(refreshFocusContext)}
  onpointerup={() => queueMicrotask(refreshFocusContext)}
  onkeyup={() => queueMicrotask(refreshFocusContext)}
  onfocus={() => void probeOsClipboard()}
/>
<svelte:document onselectionchange={refreshFocusContext} oninput={refreshFocusContext} />

{#snippet propertiesPane(closable: boolean)}
  <Pane
    title="Properties"
    icon="settings"
    collapsed={collapsed.properties}
    ontogglecollapse={() => (collapsed = { ...collapsed, properties: !collapsed.properties })}
    onclose={closable ? () => (panes = { ...panes, properties: false }) : undefined}
    width={280}
  >
    <PropertiesPane {details} loading={detailsLoading} error={detailsError} explain={measureExplain} edit={propertyEdit} />
  </Pane>
{/snippet}

{#snippet explainPane()}
  {#if explainTarget}
    <Pane
      title="Explain with AI"
      icon="ai"
      collapsed={collapsed.explain}
      ontogglecollapse={() => (collapsed = { ...collapsed, explain: !collapsed.explain })}
      onclose={() => (explainTarget = null)}
      width={340}
    >
      <!-- The AI UI is a separate chunk, loaded on first use. -->
      {#await import('./components/ai/ExplainPane.svelte') then { default: ExplainPane }}
        <ExplainPane target={explainTarget} ask={askConsent} onoptions={openAiOptions} />
      {/await}
    </Pane>
  {/if}
{/snippet}

{#snippet dataPane(initialShowHidden: boolean)}
  <Pane title="Data" icon="getData" collapsed={collapsed.data} ontogglecollapse={() => (collapsed = { ...collapsed, data: !collapsed.data })}>
    {#key doc?.summary.docId}
      <DataPane
        {tree}
        {selected}
        onselect={(id) => void select(id)}
        {statuses}
        used={usedFields}
        values={measureValues}
        current={activeView === 'table' ? (dataTable?.name ?? null) : null}
        contextItems={dataContext}
        {initialShowHidden}
        canEdit={canEditReport}
        ontogglefield={(payload, isUsed) => void toggleDataPaneField(payload, isUsed)}
      />
    {/key}
  </Pane>
{/snippet}

<div class="shell">
  <TitleBar title={windowTitle} items={searchItems} {qat} />
  <Ribbon tabs={ribbonTabs} active={ribbonTab} collapsed={ribbonCollapsed} onselect={(id) => (ribbonTab = id)} onfile={() => openBackstage()} ontogglecollapse={() => (ribbonCollapsed = !ribbonCollapsed)} />

  {#if externalBar && doc}
    <div aria-label="Files changed on disk">
      <NotificationBar tone="warn" icon="warning">
        <span>
          <strong>Files changed on disk.</strong>
          {externalBar.changes.length === 1 ? `${externalBar.changes[0].path} was` : `${externalBar.changes.length} project files were`} changed by another program since {history?.dirty ? 'the last save; you also have unsaved edits' : 'you opened or saved the project'}.
        </span>
        {#snippet actions()}
          <Tooltip text={history?.dirty ? 'Reread the project from disk (asks first: your unsaved edits are discarded)' : 'Reread the project from disk'}>
            <Button variant="secondary" size="sm" icon="refresh" onclick={() => void reloadFromDisk()} disabled={reloading || saving}>Reload</Button>
          </Tooltip>
          <Tooltip text="Keep this version; Save asks before overwriting the files changed on disk">
            <Button variant="subtle" size="sm" onclick={keepMine} disabled={reloading}>Keep mine</Button>
          </Tooltip>
          <Tooltip text="Compare this document with the files on disk, object by object">
            <Button variant="subtle" size="sm" onclick={() => void compareWithDisk()} disabled={reloading}>Compare</Button>
          </Tooltip>
        {/snippet}
      </NotificationBar>
    </div>
  {/if}
  {#if viewing && doc}
    <NotificationBar tone="warn" icon="viewAs">
      <span title="Every visual, table, measure and DAX query shows only the rows these roles allow (row-level security). Nothing is saved.">
        <strong>Now viewing as: {viewing.roles.length > 0 ? viewing.roles.join(', ') : (viewing.userName ?? 'no role')}</strong>
        {#if viewing.userName && viewing.roles.length > 0}<span class="view-as-user">Other user: <code>{viewing.userName}</code></span>{/if}
        {#if viewing.error}<span class="view-as-error">The role filters could not be applied, so every table is shown empty: {viewing.error}</span>{/if}
      </span>
      {#snippet actions()}
        <Tooltip text="Change the roles or the user">
          <Button variant="secondary" size="sm" icon="viewAs" onclick={() => (viewAsOpen = true)} disabled={stoppingViewAs}>View as…</Button>
        </Tooltip>
        <Tooltip text="Show all rows again">
          <Button variant="subtle" size="sm" onclick={() => void stopViewAs()} disabled={stoppingViewAs}>Stop viewing</Button>
        </Tooltip>
      {/snippet}
    </NotificationBar>
  {/if}

  {#if modelStatus?.availability === 'remote'}
    <NotificationBar tone="info" icon="remote">
      <span title={modelStatus.description ?? ''}>
        <strong>Remote model — not available offline.</strong>
        The report is bound to a semantic model in the Power BI service (<code>byConnection</code>). Pages, visuals and fields are shown; data and the model need a local model.
      </span>
    </NotificationBar>
  {:else if modelStatus?.availability === 'missing' && (doc?.summary.counts.reports ?? 0) > 0}
    <NotificationBar tone="info" icon="info">
      No semantic model was found next to this report; only the report layout is available.
    </NotificationBar>
  {/if}
  {#if cacheNote && doc}
    <NotificationBar tone="info" icon="info" ondismiss={() => (cacheNote = null)}>
      <span title={doc.summary.cache?.entry ?? ''}>
        <strong>Loaded cached data{cacheNote.asOf ? ` (as of ${cacheNote.asOf})` : ''}.</strong>
        These are the values of Power BI Desktop's last refresh, stored in <code>.pbi/cache.abf</code>; no queries were run.
      </span>
      {#snippet actions()}
        <Tooltip text="Run the M queries offline (through the blob map) and recompute the calculated columns and tables">
          <Button variant="secondary" size="sm" icon="refresh" onclick={() => startRefresh(null, 'query')} disabled={!canRefresh || refreshing}>
            Refresh from source
          </Button>
        </Tooltip>
      {/snippet}
    </NotificationBar>
  {/if}

  {#if templateNote && doc}
    <NotificationBar tone="info" icon="info" ondismiss={() => (templateNote = false)}>
      <span>
        <strong>Loaded with the template's saved parameter values.</strong>
        Power BI Desktop asks for them when it opens a template; DashCraft does not edit parameters yet.
      </span>
      {#snippet actions()}
        <Tooltip text="Show the parameters and their values">
          <Button variant="secondary" size="sm" onclick={() => (powerQuery = { initial: doc?.tree.expressions.find((e) => e.isParameter)?.id ?? null })}>
            View parameters
          </Button>
        </Tooltip>
      {/snippet}
    </NotificationBar>
  {/if}

  {#if formula}
    {#key formula.id}
      <FormulaBar
        name={formula.name}
        expression={formula.expression}
        kind={formula.kind}
        explain={formula.kind === 'Measure' ? measureExplain : null}
        oncommit={canEdit ? commitFormula : null}
        service={canEdit ? backend.daxService : null}
      />
    {/key}
  {/if}

  <div class="workspace" aria-busy={busy}>
    <ViewRail active={activeView} onselect={setView} disabled={doc ? [] : ['table', 'model', 'dax', 'tmdl']} />

    <main class="center">
      {#if !doc}
        <div class="welcome">
          <Surface level="panel" elevation="popup" radius="window" border>
            <div class="welcome-card">
              <h2>Open a Power BI file</h2>
              <Text as="p" role="body" shade="muted">PBIX, PBIT, PBIP, BIM and TMDL files or a PBIP / TMDL folder — read offline, nothing leaves this computer.</Text>
              <div class="welcome-actions">
                <Tooltip text="Ctrl+N">
                  <Button variant="secondary" onclick={() => void newBlankReport()} disabled={!backend.hasBackend}>
                    <Icon name="report" size="lg" />
                    <span>Blank report</span>
                  </Button>
                </Tooltip>
                <Tooltip text="Ctrl+O">
                  <Button variant="secondary" onclick={() => pickAndOpen('file')} disabled={!backend.hasBackend}>
                    <Icon name="open" size="lg" />
                    <span>Open file</span>
                  </Button>
                </Tooltip>
                <Tooltip text="Ctrl+Shift+O">
                  <Button variant="secondary" onclick={() => pickAndOpen('folder')} disabled={!backend.hasBackend}>
                    <Icon name="folder" size="lg" />
                    <span>Open folder</span>
                  </Button>
                </Tooltip>
                <Button variant="secondary" onclick={() => openBackstage('home')}>
                  <Icon name="recent" size="lg" />
                  <span>Recent files</span>
                </Button>
              </div>
              <Text as="p" role="label" shade="muted">Or drop a file on the window, or start with <code>dashcraft-app &lt;path&gt;</code>.</Text>
            </div>
          </Surface>
        </div>
      {:else}
        {#key doc.summary.docId}
          {#if activeView === 'report'}
            {#if visualCalcOpen && selectedVisual}
              <VisualCalcBar
                visual={selectedVisual}
                calculations={visualCalcsByVisual[selectedVisual.name] ?? []}
                onsave={(calcs) => void saveVisualCalcs(selectedVisual.name, calcs)}
                onclose={() => (visualCalcOpen = false)}
              />
            {/if}
            <ReportView
              docId={doc.summary.docId}
              {report}
              {page}
              {selectedVisualId}
              {selectedVisualIds}
              onselectvisual={selectVisual}
              onselectvisuals={setSelectedVisualIds}
              onselect={(id) => void select(id)}
              {zoomMode}
              {zoomPercent}
              onzoom={(p) => (effectiveZoom = p)}
              onzoomrequest={(p) => {
                zoomPercent = p
                zoomMode = 'custom'
              }}
              {canvasMode}
              filters={pageFilters}
              {dataVersion}
              {dataLoaded}
              {hasMeasures}
              onmeasures={onMeasures}
              {canvasIncoming}
              {canvasFilters}
              formatPainterActive={formatPainterSource !== null}
              formatPainterSourceVisual={formatPainterSource?.visual ?? null}
              canPasteVisual={hasWorkspaceVisualClipboard || osHasVisualClipboard || osClipboardNeedsGesture}
              {canEditReport}
              {gridlines}
              {snapToGrid}
              {lockObjects}
              {editInteractionsMode}
              {mobileLayoutMode}
              onsetinteraction={(s, t, m) => void setVisualInteraction(s, t, m)}
              onsavemobilelayout={(layout) => void saveMobileLayout(layout)}
              oncanvasrendered={canvasRendered}
              oncanvasaction={canvasAction}
              oncanvaserror={fail}
              onformatpainterapply={(v) => void applyFormatPainter(v)}
              onformatpaintercancel={cancelFormatPainter}
              onvisualcontextaction={visualContextAction}
              onmovevisual={(name, x, y) => void moveVisualPosition(name, x, y)}
              onmovevisuals={(edits, label) => void moveVisualsBatch(edits, label)}
              onresizevisual={(name, x, y, w, h) => void resizeVisualPosition(name, x, y, w, h)}
              ondropfield={(payload, pos) => void autoBindFieldOnCanvas(payload, pos)}
              onsavetextbox={(name, paragraphs) => void saveTextboxParagraphs(name, paragraphs)}
              onpersistsort={(name, clauses) => void persistVisualSort(name, clauses)}
            />
          {:else if activeView === 'table'}
            <TableView
              bind:this={tableView}
              tables={doc.tree.tables}
              table={dataTable}
              {statuses}
              version={dataVersion}
              {refreshing}
              {selected}
              mode={tableMode}
              onselect={(id) => void select(id)}
              onloadcsv={(table, reason) => (csvTarget = { table, reason })}
              ondatachanged={dataChanged}
              onerror={fail}
              oninfo={(i) => (tableInfo = i)}
              oncopytext={copyGridText}
              bind:parsePeople={parsePeopleRequest}
            />
          {:else if activeView === 'model'}
            <ModelView
              tree={doc.tree}
              {diagram}
              {selected}
              onselect={(id) => void select(id)}
              zoom={modelZoom}
              onzoom={(p) => (modelZoom = p)}
              fitToken={modelFitToken}
              oncreateRelationship={(fromTable, fromColumn, toTable, toColumn) => {
                relationshipDraft = { fromTable, fromColumn, toTable, toColumn }
                relationshipsOpen = true
              }}
            />
          {:else if activeView === 'dax'}
            <DaxQueryView bind:this={daxView} bind:tabs={daxTabs} bind:active={daxActive} hasData={dataLoaded} nextId={() => ++daxSeq} />
          {:else}
            <TmdlView bind:this={tmdlView} docId={doc.summary.docId} {tmdl} error={tmdlError} loading={tmdlLoading} bind:path={tmdlPath} onapplied={afterEdit} />
          {/if}
        {/key}
      {/if}
      {#if activeView === 'report' && report && slideshow != null && bookmarks?.[slideshow]}
        {@const current = bookmarks[slideshow]}
        <div class="slideshow" bind:this={slideshowBar}>
          <Toolbar ariaLabel="Bookmark slideshow">
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span class="slide-prev" onkeydown={slideshowKey}>
              <Tooltip text="Previous bookmark">
                <IconButton icon="chevronLeft" label="Previous bookmark" size="md" iconSize="md" disabled={slideshow === 0} onclick={() => void stepSlideshow(-1)} />
              </Tooltip>
            </span>
            <span class="slide-name"><Text role="body-strong" truncate>{current.displayName}</Text></span>
            <span class="slide-count"><Text role="label" shade="muted">{slideshow + 1} of {bookmarks.length}</Text></span>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span class="slide-next" onkeydown={slideshowKey}>
              <Tooltip text="Next bookmark">
                <IconButton icon="chevron" label="Next bookmark" size="md" iconSize="md" disabled={slideshow === bookmarks.length - 1} onclick={() => void stepSlideshow(1)} />
              </Tooltip>
            </span>
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span class="slide-exit" onkeydown={slideshowKey}>
              <Tooltip text="Exit (Esc)">
                <IconButton icon="close" label="Exit the bookmark slideshow" size="md" iconSize="md" onclick={exitSlideshow} />
              </Tooltip>
            </span>
          </Toolbar>
        </div>
      {/if}
      {#if activeView === 'report' && report}
        <div class="page-nav">
          {#if reports.length > 1}
            <div class="report-pick">
              <Tooltip text="This project has several reports" placement="top">
                <span class="report-pick-icon"><Icon name="report" size="sm" /></span>
              </Tooltip>
              <Select
                size="sm"
                ariaLabel="Report"
                options={reports.map((r) => ({ value: String(r.id), label: r.name }))}
                value={String(report.id)}
                onchange={(v) => selectReport(Number(v))}
              />
            </div>
          {/if}
          <PageTabs
            pages={report.pages}
            activeId={page?.id ?? null}
            canEdit={canEditReport}
            {mobileLayoutMode}
            ontogglelayout={(mobile) => (mobileLayoutMode = mobile)}
            onselect={selectPage}
            oncreate={() => void createReportPage()}
            onduplicate={(id) => void duplicateReportPage(id)}
            onrename={(id, name) => void renameReportPage(id, name)}
            ondelete={(id) => void deleteReportPage(id)}
            onreorder={(order) => void reorderReportPages(order)}
            onsetvisibility={(id, hidden) => void setReportPageVisibility(id, hidden)}
          />
        </div>
      {/if}
    </main>

  {#if doc}
      {@render explainPane()}
      {#if aiPaneOpen}
        <Pane
          title="AI Assistant"
          icon="ai"
          collapsed={false}
          ontogglecollapse={() => (aiPaneOpen = false)}
          onclose={() => (aiPaneOpen = false)}
          width={340}
        >
          {#await import('./components/ai/AiAssistantPane.svelte') then { default: AiAssistantPane }}
            <AiAssistantPane
              docId={doc.summary.docId}
              aiReady={aiAvailability.ready}
              onaddvisual={addAiSuggestedVisual}
              oncreatemeasure={createAiSuggestedMeasure}
              onopenprep={() => (aiPrepOpen = true)}
              onopenverified={() => (verifiedAnswersOpen = true)}
              onoptions={openAiOptions}
            />
          {/await}
        </Pane>
      {/if}
      {#if activeView === 'report'}
        {#if panes.properties}{@render propertiesPane(true)}{/if}
        {#if panes.bookmarks}
          <Pane title="Bookmarks" icon="bookmarks" collapsed={collapsed.bookmarks} ontogglecollapse={() => (collapsed = { ...collapsed, bookmarks: !collapsed.bookmarks })} onclose={() => (panes = { ...panes, bookmarks: false })}>
            <BookmarksPane
              {bookmarks}
              error={bookmarksError}
              active={activeBookmark}
              canEdit={canEditReport}
              selectedVisualNames={selectedVisual ? [selectedVisual.name] : []}
              onapply={(name) => void applyBookmark(name)}
              onview={() => void startSlideshow()}
              oncreate={(name) => void createBookmark(name)}
              onupdate={(bm) => void updateBookmark(bm)}
              onrename={(bm, n) => void renameBookmark(bm, n)}
              ondelete={(bm) => void deleteBookmark(bm)}
              ongroup={(gn, bms) => void groupBookmarks(gn, bms)}
              onungroup={(gid) => void ungroupBookmarks(gid)}
              onreorder={(ids, gid) => void reorderBookmarks(ids, gid)}
              onsetoptions={(bm, patch) => void setBookmarkOptions(bm, patch)}
            />
          </Pane>
        {/if}
        {#if panes.syncSlicers}
          <Pane title="Sync slicers" icon="syncSlicers" collapsed={collapsed.syncSlicers} ontogglecollapse={() => (collapsed = { ...collapsed, syncSlicers: !collapsed.syncSlicers })} onclose={() => (panes = { ...panes, syncSlicers: false })}>
            <SyncSlicersPane
              {page}
              {selectedVisual}
              canEdit={canEditReport}
              onloadmatrix={loadSlicerSyncMatrix}
              onapplymatrix={applySlicerSyncMatrix}
            />
          </Pane>
        {/if}
        {#if panes.performanceAnalyzer}
          <Pane title="Performance analyzer" icon="performance" collapsed={collapsed.performanceAnalyzer} ontogglecollapse={() => (collapsed = { ...collapsed, performanceAnalyzer: !collapsed.performanceAnalyzer })} onclose={() => (panes = { ...panes, performanceAnalyzer: false })}>
            <PerformanceAnalyzerPane
              rendered={canvasInfo}
              paused={visualsPaused}
              recording={perfRecording}
              ontogglerecording={() => (perfRecording = !perfRecording)}
              onrefreshvisuals={() => void refreshVisuals()}
            />
          </Pane>
        {/if}
        {#if panes.selection}
          <Pane title="Selection" icon="selection" collapsed={collapsed.selection} ontogglecollapse={() => (collapsed = { ...collapsed, selection: !collapsed.selection })} onclose={() => (panes = { ...panes, selection: false })}>
            <SelectionPane
              {page}
              selectedId={selectedVisualId}
              canEdit={canEditReport}
              onselect={(id) => {
                const v = page?.visuals.find((x) => x.id === id)
                if (formatPainterSource && v) void applyFormatPainter(v)
                else selectVisual(id)
              }}
              onsetvisibility={selectionSetVisibility}
              onrename={selectionRename}
              onsetzorder={selectionSetZOrder}
              onsettaborder={selectionSetTabOrder}
              onmoveintree={selectionMoveInTree}
              ongroup={selectionGroupVisuals}
              onungroup={selectionUngroupVisual}
              onmergegroups={selectionMergeGroups}
              ondeletevisual={(id) => {
                const v = page?.visuals.find((x) => x.id === id)
                if (v) void deleteVisual(v)
              }}
            />
          </Pane>
        {/if}
        {#if panes.filters}
          <Pane title="Filters" icon="filter" collapsed={collapsed.filters} ontogglecollapse={() => (collapsed = { ...collapsed, filters: !collapsed.filters })} width={232}>
            <FiltersPane
              {report}
              {page}
              visual={selectedVisual}
              tables={doc.tree.tables}
              {selected}
              canEdit={canEditReport}
              onselect={(id) => void select(id)}
              selections={canvasInfo?.selections ?? []}
              onclearselection={(v) => void clearCanvasSelection(v)}
              onselectvisualname={selectVisualByName}
              oncreatefilter={createReportFilter}
              onupdatefilter={updateReportFilter}
              ondeletefilter={deleteReportFilter}
              onreorderfilters={reorderReportFilters}
              onsetsortorder={setFilterSortOrder}
              onclearallfilters={clearAllReportFilters}
              onloadvalues={loadFilterValues}
            />
          </Pane>
        {/if}
        <Pane title="Visualizations" icon="report" collapsed={collapsed.viz} ontogglecollapse={() => (collapsed = { ...collapsed, viz: !collapsed.viz })} width={248}>
          <VisualizationsPane
            visual={selectedVisual}
            {page}
            pages={report?.pages ?? []}
            bookmarks={bookmarks ?? []}
            canEdit={canEditReport}
            tables={doc.tree.tables}
            themeColors={report?.theme?.dataColors ?? []}
            onselectfield={selectField}
            oncreatevisual={(vt) => void createReportVisual(vt)}
            onsettype={(vt) => void switchVisualType(vt)}
            onmorevisuals={() => void insertPbivizVisual()}
            onaddfield={(role, table, field, isMeasure) => void addVisualField(role, table, field, isMeasure)}
            onremovefield={(role, idx) => void removeVisualField(role, idx)}
            onmovefield={(fr, fi, tr, ti) => void moveVisualField(fr, fi, tr, ti)}
            onsetaggregation={(role, idx, agg) => void setVisualFieldAggregation(role, idx, agg)}
            onrenamefield={(role, idx, name) => void renameVisualField(role, idx, name)}
            onsetformat={(c, card, prop, val, col, sm) => void setVisualFormat(c, card, prop, val, col, sm)}
            onresetformat={(c, card, prop, sm) => void resetVisualFormat(c, card, prop, sm)}
            onsetconditional={(t, p) => void setVisualConditionalFormat(t, p)}
            onclearconditional={(t) => void clearVisualConditionalFormat(t)}
            onsetpageformat={(card, prop, val, col) => void setPageFormat(card, prop, val, col)}
            onsetpagebinding={(p) => void updatePageBinding(p)}
            onsetvisualaction={(p) => void updateVisualAction(p)}
            onsetvisualtooltip={(p) => void updateVisualTooltip(p)}
          />
        </Pane>
        {@render dataPane(false)}
      {:else if activeView === 'model'}
        {@render propertiesPane(false)}
        {@render dataPane(true)}
      {:else}
        {#if panes.properties}{@render propertiesPane(true)}{/if}
        {@render dataPane(false)}
      {/if}
    {/if}
  </div>

  {#if run && refreshPanelOpen}
    <RefreshPanel
      {run}
      oncancel={cancelRefresh}
      onclose={() => (refreshPanelOpen = false)}
      onloadcsv={(table, reason) => (csvTarget = { table, reason })}
      onselecttable={showTable}
    />
  {/if}

  {#if csvTarget}
    {@const target = csvTarget}
    <CsvDialog table={target.table} reason={target.reason} onclose={() => (csvTarget = null)} onloaded={(result) => csvLoaded(target.table, result)} />
  {/if}

  {#if powerQuery && doc}
    <PowerQueryDialog tree={doc.tree} initial={powerQuery.initial} onclose={() => (powerQuery = null)} />
  {/if}

  {#if doc}
    <PowerQueryEditor
      bind:open={pqOpen}
      docId={doc.summary.docId}
      initialQuery={pqInitialQuery}
      oncloseandapply={(applied) => {
        if (!applied) return
        void refreshHistory()
        void dataChanged()
        void startRefresh(null, 'query')
      }}
      onopengetdata={() => {
        getDataKind = 'csv'
        getDataPath = ''
        getDataOpen = true
      }}
      onopenenterdata={() => (enterDataOpen = true)}
      onopenparams={() => (editParamsOpen = true)}
    />
    <EnterDataDialog
      bind:open={enterDataOpen}
      docId={doc.summary.docId}
      onloaded={(table, n) => {
        void refreshHistory()
        void dataChanged()
        toast('info', `Loaded table ${table} (${n} rows).`)
      }}
      onedit={(table) => {
        void openPowerQuery(table)
      }}
    />
    <GetDataDialog
      bind:open={getDataOpen}
      docId={doc.summary.docId}
      initialKind={getDataKind}
      initialPath={getDataPath}
      onimported={(table, n) => {
        void refreshRecentSources()
        void refreshHistory()
        void dataChanged()
        toast('info', `Imported ${table} (${n} rows).`)
      }}
      ontransform={(table) => {
        void openPowerQuery(table)
      }}
      onblankquery={async () => {
        if (!doc) return
        const res = await execute('query.create', { docId: doc.summary.docId, name: 'Query1' })
        if (res.ok) {
          await openPowerQuery(res.value.name)
        }
      }}
      onselectnetwork={(kind) => {
        netConnKind = kind
        netConnOpen = true
      }}
    />
    <RecentSourcesDialog
      bind:open={recentSourcesOpen}
      sources={recentSources}
      onupdated={(list) => (recentSources = list)}
      onconnect={(src) => {
        getDataKind = src.kind as LocalConnectorKind
        getDataPath = src.path
        getDataOpen = true
      }}
    />
    <EditParametersDialog
      bind:open={editParamsOpen}
      docId={doc.summary.docId}
      onapplied={(refreshAfter) => {
        void refreshHistory()
        if (refreshAfter) void startRefresh(null, 'query')
      }}
    />
    <NetworkConnectorsDialog
      bind:open={netConnOpen}
      docId={doc.summary.docId}
      initialKind={netConnKind}
      onimported={(table, rows) => {
        void dataChanged()
        void refreshHistory()
        toast('info', `Imported ${table} (${rows} rows) via network connector.`)
      }}
    />
    <PublishDialog bind:open={publishOpen} docId={doc.summary.docId} />
    <SensitivityDialog
      bind:open={sensitivityOpen}
      docId={doc.summary.docId}
      onupdated={() => {
        void refreshHistory()
        toast('info', 'Updated sensitivity & change detection settings.')
      }}
    />
  {/if}

  {#if viewAsOpen && doc && security}
    <ViewAsDialog roles={security.roles} current={security.viewAs} onclose={() => (viewAsOpen = false)} onapplied={viewAsApplied} />
  {/if}

  {#if modelingDialog && doc}
    <ModelingDialogs
      request={modelingDialog}
      onclose={() => (modelingDialog = null)}
      onapplyDateTable={applyDateTable}
      onapplyDataGroup={applyDataGroup}
    />
  {/if}

  {#if doc}
    <SparklineDialog
      bind:open={sparklineOpen}
      visual={selectedVisual}
      tables={doc.tree.tables}
      sparklines={selectedVisual ? (sparklinesByVisual[selectedVisual.name] ?? []) : []}
      onsave={(vn, sp) => void saveSparklines(vn, sp)}
    />

    <ThemeDialogs
      bind:galleryOpen={themeGalleryOpen}
      bind:customizeOpen={themeCustomizeOpen}
      {builtInThemes}
      currentThemeName={report?.theme?.customTheme ?? report?.theme?.baseTheme ?? 'CY26SU08'}
      activeTheme={report?.theme ?? null}
      onapplybuiltin={(id) => void applyBuiltInTheme(id)}
      oncustomize={(name, patch) => void customizeActiveTheme(name, patch)}
    />
  {/if}

  {#if relationshipsOpen && doc}
    <RelationshipsDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      initialDraft={relationshipDraft}
      onclose={() => {
        relationshipsOpen = false
        relationshipDraft = null
      }}
      onchanged={afterEdit}
    />
  {/if}

  {#if manageRolesOpen && doc}
    <ManageRolesDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      onclose={() => (manageRolesOpen = false)}
      onchanged={afterEdit}
    />
  {/if}

  {#if newParameterOpen && doc}
    <NewParameterDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      hasReport={Boolean(report)}
      onclose={() => (newParameterOpen = false)}
      oncreated={afterEdit}
    />
  {/if}

  {#if quickMeasureOpen && doc}
    <QuickMeasureDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      defaultTable={selection?.table.name ?? null}
      onclose={() => (quickMeasureOpen = false)}
      oncreated={afterEdit}
    />
  {/if}

  {#if calcGroupOpen && doc}
    <CalcGroupDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      onclose={() => (calcGroupOpen = false)}
      onchanged={afterEdit}
    />
  {/if}

  {#if qnaSetupTab && doc}
    <QnaSetupDialog
      docId={doc.summary.docId}
      tree={doc.tree}
      initialTab={qnaSetupTab}
      onclose={() => (qnaSetupTab = null)}
      onchanged={afterEdit}
    />
  {/if}

  {#if suggestOpen && doc}
    {@const current = doc}
    {#await import('./components/ai/SuggestMeasureDialog.svelte') then { default: SuggestMeasureDialog }}
      <SuggestMeasureDialog
        docId={current.summary.docId}
        tables={current.tree.tables.filter((t) => t.kind !== 'remote').map((t) => t.name)}
        initialTable={selection?.table.name ?? null}
        status={aiStatus}
        ask={askConsent}
        onclose={() => (suggestOpen = false)}
        onoptions={openAiOptions}
        onopenquery={(query) => {
          suggestOpen = false
          quickQuery(query)
        }}
        ondatachanged={() => void dataChanged()}
      />
    {/await}
  {/if}

  {#if optionsOpen}
    {#await import('./components/ai/OptionsDialog.svelte') then { default: OptionsDialog }}
      <OptionsDialog status={aiStatus} demo={aiDemo} page={optionsPage} onstatus={(s) => (aiStatus = s)} onclose={() => (optionsOpen = false)} />
    {/await}
  {/if}

  {#if aiPrepOpen && doc}
    {@const current = doc}
    {#await import('./components/ai/AiPrepDialog.svelte') then { default: AiPrepDialog }}
      <AiPrepDialog
        docId={current.summary.docId}
        onopenqna={() => (qnaSetupTab = 'synonyms')}
        onapplied={() => void afterEdit()}
        onclose={() => (aiPrepOpen = false)}
      />
    {/await}
  {/if}

  {#if verifiedAnswersOpen && doc}
    {@const current = doc}
    {#await import('./components/ai/VerifiedAnswersDialog.svelte') then { default: VerifiedAnswersDialog }}
      <VerifiedAnswersDialog
        docId={current.summary.docId}
        tables={current.tree.tables}
        onapplied={() => void afterEdit()}
        onclose={() => (verifiedAnswersOpen = false)}
      />
    {/await}
  {/if}

  {#if helpTopic}
    {#await import('./components/help/HelpDialog.svelte') then { default: HelpDialog }}
      <HelpDialog
        topic={helpTopic}
        docName={doc?.summary.fileName ?? null}
        aiEnabled={aiAvailability.ready}
        onopensample={(path) => openPath(path)}
        onclose={() => (helpTopic = null)}
      />
    {/await}
  {/if}

  {#if recovery}
    {@const journals = recovery}
    {#await import('./components/RecoveryDialog.svelte') then { default: RecoveryDialog }}
      <RecoveryDialog
        {journals}
        pending={recoveryPending}
        onrestore={(id) => void restoreRecovery(id)}
        onopensaved={(id) => {
          const path = journals.find((j) => j.recoveryId === id)?.path
          if (!path) return
          recovery = null
          void openPath(path)
        }}
        ondiscard={(id) => {
          const journal = journals.find((j) => j.recoveryId === id)
          if (journal) void discardRecovery(journal)
        }}
        onclose={() => (recovery = null)}
      />
    {/await}
  {/if}

  {#if compare && doc && compare.docId === doc.summary.docId}
    {@const c = compare}
    {#await import('./components/CompareDialog.svelte') then { default: CompareDialog }}
      <CompareDialog
        fileName={doc.summary.fileName}
        against={c.against}
        changes={c.against === null && external?.docId === c.docId ? external.changes : []}
        diff={c.diff}
        error={c.error}
        onreload={c.against === null && external?.docId === c.docId ? () => void reloadFromDisk() : null}
        onkeep={c.against === null && external?.docId === c.docId ? keepMine : null}
        onclose={() => (compare = null)}
      />
    {/await}
  {/if}

  {#if consentRequest}
    {@const request = consentRequest}
    {#key request}
      {#await import('./components/ai/ConsentDialog.svelte') then { default: ConsentDialog }}
        <ConsentDialog need={request.need} preview={request.preview} ondone={consentDone} />
      {/await}
    {/key}
  {/if}

  {#if webLink}
    {@const url = webLink}
    <Dialog title="Web link" width={480} onclose={() => (webLink = null)}>
      <p>This visual or link points to a web page. DashCraft works offline and does not open links automatically; copy it to open it in your browser if you trust it:</p>
      <p class="web-link"><code>{url}</code></p>
      {#snippet footer()}
        <Button variant="secondary" onclick={() => void copyLink(url)}>Copy link</Button>
        <Button variant="primary" onclick={() => (webLink = null)}>Close</Button>
      {/snippet}
    </Dialog>
  {/if}

  {#if pageCanvasDialog}
    {@const pcd = pageCanvasDialog}
    <Dialog
      title={pcd.section === 'size' ? 'Page size' : pcd.section === 'background' ? 'Page background' : 'Wallpaper'}
      width={400}
      onclose={() => (pageCanvasDialog = null)}
    >
      {#if pcd.section === 'size'}
        <div class="dialog-grid">
          <label for="pcd-preset">Type</label>
          <Select
            id="pcd-preset"
            value={pcd.preset}
            options={[
              { value: '16:9', label: '16:9 (1280 × 720)' },
              { value: '4:3', label: '4:3 (960 × 720)' },
              { value: 'letter', label: 'Letter (816 × 1056)' },
              { value: 'tooltip', label: 'Tooltip (320 × 240)' },
              { value: 'custom', label: 'Custom' },
            ]}
            onchange={(val) => {
              const preset = val as PageSizePresetParam
              const dims: Record<string, [number, number]> = {
                '16:9': [1280, 720],
                '4:3': [960, 720],
                letter: [816, 1056],
                tooltip: [320, 240],
              }
              const [w, h] = dims[preset] ?? [pcd.width, pcd.height]
              pageCanvasDialog = { ...pcd, preset, width: w, height: h }
            }}
          />
          {#if pcd.preset === 'custom'}
            <label for="pcd-w">Width (px)</label>
            <NumberField id="pcd-w" min={100} max={10000} value={pcd.width} oninput={(v) => (pageCanvasDialog = { ...pcd, width: Number(v) })} />
            <label for="pcd-h">Height (px)</label>
            <NumberField id="pcd-h" min={100} max={10000} value={pcd.height} oninput={(v) => (pageCanvasDialog = { ...pcd, height: Number(v) })} />
          {/if}
        </div>
      {:else if pcd.section === 'background'}
        <div class="dialog-grid">
          <label for="pcd-bg-color">Color</label>
          <ColorPicker id="pcd-bg-color" ariaLabel="Page background color" value={pcd.bgColor} onchange={(c) => (pageCanvasDialog = { ...pcd, bgColor: c })} />
          <label for="pcd-bg-trans">Transparency (%)</label>
          <NumberField id="pcd-bg-trans" min={0} max={100} value={pcd.bgTransparency} oninput={(v) => (pageCanvasDialog = { ...pcd, bgTransparency: Number(v) })} />
        </div>
      {:else}
        <div class="dialog-grid">
          <label for="pcd-wp-color">Color</label>
          <ColorPicker id="pcd-wp-color" ariaLabel="Wallpaper color" value={pcd.wpColor} onchange={(c) => (pageCanvasDialog = { ...pcd, wpColor: c })} />
          <label for="pcd-wp-trans">Transparency (%)</label>
          <NumberField id="pcd-wp-trans" min={0} max={100} value={pcd.wpTransparency} oninput={(v) => (pageCanvasDialog = { ...pcd, wpTransparency: Number(v) })} />
        </div>
      {/if}
      {#snippet footer()}
        <Button variant="secondary" onclick={() => (pageCanvasDialog = null)}>Cancel</Button>
        <Button variant="primary" onclick={() => void applyPageCanvasDialog()}>Apply</Button>
      {/snippet}
    </Dialog>
  {/if}

  {#if question}
    {@const q = question}
    {#key q}
      <Dialog title={q.title} width={460} onclose={() => answer(null)}>
        {#each q.text as line, i (i)}<p>{line}</p>{/each}
        {#snippet footer()}
          {#each q.choices as choice (choice.id)}
            <Button variant={choice.primary ? 'primary' : 'secondary'} onclick={() => answer(choice.id)}>{choice.label}</Button>
          {/each}
        {/snippet}
      </Dialog>
    {/key}
  {/if}

  {#if diagnosticsOpen && doc}
    <DiagnosticsPanel diagnostics={doc.diagnostics} detection={doc.detection} onselect={(id) => void select(id)} onclose={() => (diagnosticsOpen = false)} />
  {/if}

  <StatusBar
    text={statusText}
    message={status.message}
    isError={status.isError}
    summary={doc?.summary ?? null}
    data={dataStatus}
    zoom={statusZoom}
    {version}
    hasBackend={backend.hasBackend}
    {diagnosticsOpen}
    ontoggleDiagnostics={() => (diagnosticsOpen = !diagnosticsOpen)}
  />
</div>

{#if backstage}
  <Backstage
    section={backstage}
    {recent}
    {blobMap}
    {version}
    hasDoc={doc !== null}
    hasBackend={backend.hasBackend}
    onsection={(s) => (backstage = s)}
    onback={() => (backstage = null)}
    onnew={() => void newBlankReport()}
    onopen={(kind) => void pickAndOpen(kind)}
    onopenpath={(path) => void openPath(path)}
    onremoverecent={(path) => void removeRecent(path)}
    onchooseblobmap={() => void chooseBlobMap()}
    onclearblobmap={() => void clearBlobMap()}
    onclosedoc={() => void closeDocument()}
    onsave={canEditDoc && !saving ? () => void saveDocument() : null}
    onsaveas={canEditDoc && !saving ? () => void saveAsProject() : null}
    canExport={localModel}
    onexport={(kind, opts) => void exportDocument(kind, opts)}
    onprint={report && page ? () => void printCurrentPage() : null}
    onprintreport={report && page ? (opts) => void printReport(opts) : null}
    oncompare={doc ? (kind) => void (kind === 'disk' ? compareWithDisk() : compareWithPath(kind)) : null}
    onpublish={doc ? () => { backstage = null; publishOpen = true } : null}
    onoptions={openAiOptions}
    aiEnabled={aiStatus?.enabled ?? false}
  />
{/if}

{#if printSvg}
  <div class="print-sheet" aria-hidden="true">
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    {@html printSvg}
  </div>
{/if}

{#if busy}
  <div class="busy" role="progressbar" aria-label={busyLabel}>
    <Surface level="panel" elevation="popup" radius="window" pad="roomy" border>
      <div class="busy-card">
        <Spinner size="md" label={busyLabel} />
        <Text role="body">{busyLabel}</Text>
      </div>
    </Surface>
  </div>
{/if}

<DropOverlay active={dragActive} />
<Toasts {toasts} ondismiss={dismiss} />

<style>
  .shell {
    --dc-const-report-pick-max-w: 220px; /* const: largura máxima do seletor de relatório */
    --dc-const-welcome-max-w: 640px; /* const: largura máxima do cartão de boas-vindas */
    --dc-const-welcome-pad-x: 40px; /* const: preenchimento horizontal do cartão de boas-vindas */
    --dc-const-welcome-pad-y: 32px; /* const: preenchimento vertical do cartão de boas-vindas */
    --dc-const-welcome-title-size: 22px; /* const: tamanho de título de destaque no cartão inicial */
    --dc-const-welcome-btn-w: 140px; /* const: largura fixa dos cartões de ação inicial */
    --dc-const-welcome-btn-h: 96px; /* const: altura fixa dos cartões de ação inicial */
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .web-link code {
    display: block;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    background: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    word-break: break-all;
    user-select: all;
  }

  .view-as-user,
  .view-as-error {
    margin-left: var(--dc-space-gap-item);
  }

  .view-as-error {
    color: var(--dc-status-bad-fg);
  }

  .workspace {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .center {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--dc-surface-canvas);
  }

  .center > :global(:not(.slideshow):not(.page-nav)) {
    flex: 1;
    min-height: 0;
  }

  .page-nav {
    display: flex;
    flex: none;
    min-width: 0;
  }

  .slideshow {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-item);
    min-width: 0;
    padding: var(--dc-space-pad-chip) var(--dc-space-gap-section);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-raised);
  }

  .slide-exit {
    margin-left: var(--dc-space-pad-roomy);
  }

  .slide-name {
    display: inline-flex;
    min-width: 0;
  }

  .slide-count {
    display: inline-flex;
    flex: none;
  }

  .page-nav :global(.dc-doc-tabs) {
    flex: 1;
    min-width: 0;
  }

  .report-pick {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    padding: 0 var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-chrome);
    color: var(--dc-text-muted);
  }

  .report-pick-icon {
    display: inline-flex;
  }

  .report-pick :global(.dc-select) {
    max-width: var(--dc-const-report-pick-max-w);
  }

  .welcome {
    display: grid;
    place-items: center;
    height: 100%;
    background: var(--dc-surface-canvas);
  }

  .welcome-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-item);
    max-width: var(--dc-const-welcome-max-w);
    padding: var(--dc-const-welcome-pad-y) var(--dc-const-welcome-pad-x);
    text-align: center;
  }

  .welcome-card h2 {
    margin: 0;
    font-size: var(--dc-const-welcome-title-size);
    font-weight: var(--dc-type-heading-weight);
  }

  .welcome-actions {
    display: flex;
    gap: var(--dc-space-gap-section);
    margin: var(--dc-space-pad-roomy) 0 var(--dc-space-pad-regular);
  }

  .welcome-actions :global(.dc-button) {
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-item);
    width: var(--dc-const-welcome-btn-w);
    height: var(--dc-const-welcome-btn-h);
    border-radius: var(--dc-radius-window);
    background: var(--dc-surface-panel);
  }

  .welcome-actions :global(.dc-button:hover:not(:disabled)) {
    border-color: var(--dc-accent-border);
    background: var(--dc-accent-soft);
  }

  .busy {
    position: fixed;
    inset: var(--dc-layout-titlebar) 0 var(--dc-layout-statusbar);
    z-index: var(--dc-layer-dialog);
    display: grid;
    place-items: center;
    background: var(--dc-surface-scrim);
  }

  .busy-card {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-section);
  }

  .print-sheet {
    display: none;
  }

  @media print {
    :global(body > :not(.print-sheet)) {
      display: none;
    }
    .print-sheet {
      display: block;
      position: fixed;
      inset: 0;
      background: var(--dc-surface-panel);
    }
    .print-sheet :global(svg) {
      width: 100%;
      height: auto;
    }
  }
</style>
