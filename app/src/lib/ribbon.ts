// The ribbon of each view, as in Power BI Desktop (tab, group and button names and order from
// Microsoft Learn: see app/docs/desktop-ui-reference.md). Commands DashCraft implements are
// enabled and wired to `RibbonContext.act`; everything else is shown disabled with the "Not
// available in DashCraft (yet)" tooltip.

import type { BlobMapDto, ColumnDto, MeasureDto, ReportThemeDto, TableDto } from './bindings'
import type { ClipboardStates } from './clipboard'
import { dataTypeLabel } from './data'
import type { PageSizePresetParam, RecentSourceEntry } from './ops.gen'
import type { HelpTopicId } from '../components/help/HelpDialog.svelte'
import { button, field, group, small, stack, type MenuItem, type RibbonGroup, type RibbonTab, type ViewId, type ZoomMode } from './shell'
import { BUTTON_PRESETS, SHAPE_PRESETS } from './visuals'

/** The model object selected in the Data pane, for the contextual tabs. */
export type RibbonSelection =
  | { kind: 'measure'; measure: MeasureDto; table: TableDto }
  | { kind: 'column'; column: ColumnDto; table: TableDto }
  | { kind: 'table'; table: TableDto }

export interface RibbonActions {
  paste: () => void
  cut: () => void
  copy: () => void
  toggleFormatPainter: () => void
  refresh: () => void
  refreshWithMode?: (mode: 'schemaAndData' | 'schemaOnly' | 'dataOnly') => void
  openGetData?: (kind?: 'csv' | 'excel' | 'json' | 'xml' | 'parquet' | 'folder' | 'blank', path?: string) => void
  openEnterData?: () => void
  openRecentSources?: () => void
  transformData: () => void
  editParameters: () => void
  chooseBlobMap: () => void
  clearBlobMap: () => void
  loadCsv: (table: string) => void
  manageRelationships: () => void
  setZoomMode: (mode: ZoomMode) => void
  togglePane: (pane: 'filters' | 'bookmarks' | 'selection' | 'properties' | 'syncSlicers' | 'performanceAnalyzer') => void
  setCanvasMode: (mode: 'wireframe' | 'outline') => void
  /** "Reset to default": the report's saved slicer selections, no cross-filter. */
  resetToDefault: () => void
  daxComment: (add: boolean) => void
  refreshTable: (table: string) => void
  setTableMode: (mode: 'grid' | 'schema') => void
  columnStats: (column: string) => void
  parsePeople: (column: string) => void
  about: () => void
  /** AI: the Suggest a measure dialog. */
  suggestMeasure: () => void
  /** AI: the Explain with AI pane for a measure. */
  explainMeasure: (measure: MeasureDto, table: TableDto) => void
  /** File → Options and settings → Options → AI. */
  aiOptions: () => void
  /** AI: toggle AI Assistant pane. */
  openAiPane: () => void
  /** AI: open Prep model for AI dialog. */
  openAiPrep: () => void
  /** AI: open Verified answers dialog. */
  openVerifiedAnswers: () => void
  /** Help tab: open a Help topic dialog. */
  openHelp: (topic: HelpTopicId) => void
  /** Modeling → View as: the "View as roles" dialog. */
  viewAs: () => void
  /** Home / Modeling / Contextual: create a new measure, calculated column, or calculated table. */
  newMeasure: (table?: TableDto) => void
  newColumn: (table?: TableDto) => void
  newTable: () => void
  /** Rename a model object (debounced 300 ms on input, or immediate on commit). */
  renameModelObject: (objectId: number, newName: string, immediate?: boolean) => void
  /** Move a measure to a new home table. */
  moveMeasure: (measureId: number, toTable: string) => void
  /** Set a column's data type. */
  setColumnDataType: (columnId: number, dataType: string) => void
  /** Set a column or measure's structured format. */
  setObjectFormat: (
    objectId: number,
    format:
      | { kind: 'general' }
      | { kind: 'currency' }
      | { kind: 'percentage' }
      | { kind: 'comma' }
      | { kind: 'decimalDigits'; decimals: number; preserveStyle: boolean }
      | { kind: 'custom'; formatString: string | null },
  ) => void
  /** Set a column's default summarization. */
  setColumnSummarizeBy: (columnId: number, summarizeBy: string | null) => void
  /** Set a column or measure's data category. */
  setObjectDataCategory: (objectId: number, dataCategory: string | null) => void
  /** Set a column's sort-by column. */
  setSortByColumn: (columnId: number, sortByColumn: string | null) => void
  /** Open the Mark as date table / Calendar options dialog. */
  openDateTableDialog: (table: TableDto, focusCalendarOptions?: boolean) => void
  /** Open the New / Edit data group dialog. */
  openDataGroupDialog: (table: TableDto, column: ColumnDto, edit: boolean) => void
  /** Create a new blank page in the active report. */
  newPage: () => void
  /** Insert a visual onto the active page. */
  newVisual: (visualType?: string) => void
  /** Open the Get more visuals (.pbiviz) picker. */
  moreVisuals: () => void
  /** Insert one of the 13 button/navigator presets. */
  insertButton: (visualType: 'actionButton' | 'pageNavigator' | 'bookmarkNavigator', buttonType?: string) => void
  /** Insert a shape preset. */
  insertShape: (shapeType: string) => void
  /** Insert an image from file. */
  insertImage: () => void
  /** Open the built-in Themes gallery dialog. */
  openThemeGallery: () => void
  /** Open the Customize theme dialog. */
  customizeTheme: () => void
  /** Download / export the current theme JSON. */
  downloadTheme: () => void
  /** Import a custom theme JSON file. */
  importTheme: () => void
  /** Toggle report canvas gridlines. */
  toggleGridlines: () => void
  /** Toggle snap to grid on move/resize. */
  toggleSnapToGrid: () => void
  /** Toggle lock objects on the canvas. */
  toggleLockObjects: () => void
  /** Contextual Format & Data/Drill actions. */
  toggleEditInteractions?: () => void
  toggleMobileLayout?: () => void
  setDrillFilterOtherVisuals?: (enabled: boolean) => void
  reorderVisualZ?: (mode: 'forward' | 'front' | 'backward' | 'back') => void
  alignVisuals?: (direction: 'left' | 'center' | 'right' | 'top' | 'middle' | 'bottom') => void
  distributeVisuals?: (axis: 'horizontal' | 'vertical') => void
  groupVisuals?: () => void
  ungroupVisuals?: () => void
  mergeVisualGroups?: () => void
  seeVisualData?: () => void
  drillToDetails?: () => void
  drillUp?: () => void
  drillDown?: () => void
  switchToNextLevel?: () => void
  expandNextLevel?: () => void
  /** Optimize tab actions. */
  togglePauseVisuals?: () => void
  refreshVisuals?: () => void
  setOptimizationPreset?: (preset: 'queryReduction' | 'interactivity' | 'customize') => void
  /** Open the Visual Calculation editor for the selected visual. */
  openVisualCalc?: () => void
  /** Open the Add Sparkline dialog for the selected table/matrix visual. */
  openSparklineDialog?: () => void
  /** Wave 5 modeling & editor actions. */
  openQuickMeasure?: () => void
  openCalcGroup?: () => void
  openNewParameter?: () => void
  openManageRoles?: () => void
  openQnaSetup?: (tab?: 'synonyms' | 'language' | 'yaml') => void
  editorFormat?: () => void
  editorFind?: () => void
  editorReplace?: () => void
  openCommandPalette?: () => void
  /** Design → Customize page: set page canvas preset or open canvas settings. */
  setPageCanvasSize?: (preset: PageSizePresetParam) => void
  openPageCanvasDialog?: (section: 'size' | 'background' | 'wallpaper') => void
  /** Data/Drill → Analyze: toggle or configure Forecast / Find anomalies. */
  toggleVisualAnalytics?: (kind: 'anomalies' | 'forecast') => void
  /** Wave 8 opt-in network/cloud connectors, publish, sensitivity & composite modeling. */
  openNetworkConnector?: (kind?: 'web' | 'odata' | 'sqlServer' | 'googleSheets' | 'dataverse' | 'analysisServices' | 'onelake' | 'dataflows') => void
  openPublish?: () => void
  openSensitivity?: () => void
  enableLocalModeling?: () => void
}

export interface RibbonContext {
  view: ViewId
  hasDoc: boolean
  hasBackend: boolean
  /** A local semantic model is loaded. */
  localModel: boolean
  canRefresh: boolean
  refreshing: boolean
  blobMap: BlobMapDto | null
  recentSources?: RecentSourceEntry[]
  /** Tables "Load CSV manually…" can fill. */
  csvTables: string[]
  hasParameters: boolean
  hasReport: boolean
  theme: ReportThemeDto | null
  zoomMode: ZoomMode
  panes: { filters: boolean; bookmarks: boolean; selection: boolean; properties: boolean; syncSlicers?: boolean; performanceAnalyzer?: boolean }
  pageOptions?: { gridlines: boolean; snapToGrid: boolean; lockObjects: boolean }
  visualsPaused?: boolean
  optimizationPreset?: 'queryReduction' | 'interactivity' | 'customize'
  selectedVisual?: { id: number; name: string; visualType: string; isGroup?: boolean; drillFilterOtherVisuals?: boolean } | null
  selectedVisualCount?: number
  editInteractionsMode?: boolean
  mobileLayoutMode?: boolean
  canvasMode: 'wireframe' | 'outline'
  /** The canvas has slicer selections or a cross-filter that differ from the report's saved state. */
  canReset: boolean
  /** Data pane selection (contextual tabs in the Report view). */
  selection: RibbonSelection | null
  /** Table view: the table shown, its grid mode and the selected grid column. */
  table: TableDto | null
  /** All tables of the local semantic model (for Home table & Sort by column pickers). */
  modelTables: TableDto[]
  tableCanLoadCsv: boolean
  tableMode: 'grid' | 'schema'
  column: { name: string; dataType: string; derived: boolean; formatString: string | null } | null
  /** The opt-in AI features can run (enabled with a provider); else why not (tooltip). */
  ai: { ready: boolean; reason: string | null }
  /** Whether the AI Assistant pane is currently open. */
  aiPaneOpen?: boolean
  /** Row-level security: the model's role count (`null` until known) and whether "View as" is active. */
  security: { roles: number | null; active: boolean; label: string }
  /** Home → Clipboard button states. */
  clipboard: ClipboardStates
  act: RibbonActions
}

const off = (id: string, label: string, icon: Parameters<typeof button>[2]) => button(id, label, icon)

function clipboard(ctx: RibbonContext): RibbonGroup {
  const { clipboard: cb, act } = ctx
  return group(
    'clipboard',
    'Clipboard',
    button('paste', 'Paste', 'paste', {
      enabled: cb.paste.enabled,
      title: cb.paste.title,
      preserveFocus: true,
      onclick: act.paste,
    }),
    stack(
      'clip-stack',
      small('cut', 'Cut', 'cut', {
        enabled: cb.cut.enabled,
        title: cb.cut.title,
        preserveFocus: true,
        onclick: act.cut,
      }),
      small('copy', 'Copy', 'copy', {
        enabled: cb.copy.enabled,
        title: cb.copy.title,
        preserveFocus: true,
        onclick: act.copy,
      }),
      small('format-painter', 'Format painter', 'formatPainter', {
        enabled: cb.formatPainter.enabled,
        pressed: cb.formatPainter.pressed,
        title: cb.formatPainter.title,
        preserveFocus: true,
        onclick: act.toggleFormatPainter,
      }),
    ),
  )
}

function data(ctx: RibbonContext): RibbonGroup {
  const { act } = ctx
  const canImport = ctx.localModel && ctx.hasBackend && !ctx.refreshing
  const getDataMenu: MenuItem[] = [
    { label: 'Text/CSV', icon: 'csv', enabled: canImport, onclick: () => act.openGetData?.('csv') },
    { label: 'Excel workbook', icon: 'excel', enabled: canImport, onclick: () => act.openGetData?.('excel') },
    { label: 'JSON', icon: 'queries', enabled: canImport, onclick: () => act.openGetData?.('json') },
    { label: 'XML', icon: 'queries', enabled: canImport, onclick: () => act.openGetData?.('xml') },
    { label: 'Parquet', icon: 'table', enabled: canImport, onclick: () => act.openGetData?.('parquet') },
    { label: 'Folder', icon: 'folder', enabled: canImport, onclick: () => act.openGetData?.('folder') },
    { separator: true, label: '' },
    { label: 'Blank query', icon: 'query', enabled: canImport, onclick: () => act.openGetData?.('blank') },
    { separator: true, label: '' },
    { header: true, label: 'Cloud & Network (Opt-in)' },
    { label: 'OneLake catalog', icon: 'onelake', enabled: canImport, onclick: () => act.openNetworkConnector?.('onelake') },
    { label: 'SQL Server', icon: 'sqlServer', enabled: canImport, onclick: () => act.openNetworkConnector?.('sqlServer') },
    { label: 'Google Sheets', icon: 'excel', enabled: canImport, onclick: () => act.openNetworkConnector?.('googleSheets') },
    { label: 'Dataverse', icon: 'dataverse', enabled: canImport, onclick: () => act.openNetworkConnector?.('dataverse') },
    { label: 'Analysis Services', icon: 'model', enabled: canImport, onclick: () => act.openNetworkConnector?.('analysisServices') },
    { label: 'OData feed', icon: 'getData', enabled: canImport, onclick: () => act.openNetworkConnector?.('odata') },
    { label: 'Web', icon: 'getData', enabled: canImport, onclick: () => act.openNetworkConnector?.('web') },
    { label: 'Dataflows', icon: 'queries', enabled: canImport, onclick: () => act.openNetworkConnector?.('dataflows') },
    { separator: true, label: '' },
    { label: 'More…', icon: 'getData', enabled: canImport, onclick: () => act.openGetData?.() },
  ]
  const recent = ctx.recentSources ?? []
  const recentMenu: MenuItem[] = [
    ...(recent.length > 0
      ? recent.slice(0, 15).map((r): MenuItem => ({
          label: r.title,
          title: r.tooltip,
          icon: 'recent',
          enabled: canImport,
          onclick: () => act.openGetData?.(r.kind as 'csv' | 'excel' | 'json' | 'xml' | 'parquet' | 'folder', r.path),
        }))
      : [{ label: 'No recent sources', enabled: false }]),
    { separator: true, label: '' },
    { label: 'More…', icon: 'recentSources', enabled: canImport, onclick: () => act.openRecentSources?.() },
  ]
  return group(
    'data',
    'Data',
    button('get-data', 'Get data', 'getData', {
      enabled: canImport,
      split: true,
      menu: getDataMenu,
      title: 'Import data from local files (CSV, Excel, JSON, XML, Parquet, Folder) or a blank query',
      onclick: () => act.openGetData?.(),
    }),
    button('excel', 'Excel workbook', 'excel', {
      enabled: canImport,
      title: 'Import data from a Microsoft Excel workbook (.xlsx)',
      onclick: () => act.openGetData?.('excel'),
    }),
    button('onelake', 'OneLake catalog', 'onelake', {
      enabled: canImport,
      title: 'Browse OneLake / Fabric catalog (opt-in)',
      onclick: () => act.openNetworkConnector?.('onelake'),
    }),
    button('sql-server', 'SQL Server', 'sqlServer', {
      enabled: canImport,
      title: 'Connect to SQL Server (opt-in)',
      onclick: () => act.openNetworkConnector?.('sqlServer'),
    }),
    button('enter-data', 'Enter data', 'enterData', {
      enabled: canImport,
      title: 'Create a new table by typing or pasting data into a grid',
      onclick: () => act.openEnterData?.(),
    }),
    button('dataverse', 'Dataverse', 'dataverse', {
      enabled: canImport,
      title: 'Connect to Microsoft Dataverse (opt-in)',
      onclick: () => act.openNetworkConnector?.('dataverse'),
    }),
    button('recent-sources', 'Recent sources', 'recentSources', {
      enabled: canImport,
      menu: recentMenu,
      title: 'Connect to a recently used local data source',
      onclick: () => act.openRecentSources?.(),
    }),
  )
}

function queries(ctx: RibbonContext): RibbonGroup {
  const { act } = ctx
  const menu: MenuItem[] = [
    { label: 'Transform data', icon: 'transformData', enabled: ctx.localModel, title: 'Open Power Query Editor', onclick: act.transformData },
    { label: 'Data source settings', icon: 'blob', enabled: ctx.hasBackend && !ctx.refreshing, title: 'Blob map…: AzureStorage.Blobs URLs → local files (no network)', onclick: act.chooseBlobMap },
    ...(ctx.blobMap?.path ? [{ label: 'Stop using the blob map', icon: 'close' as const, enabled: !ctx.refreshing, onclick: act.clearBlobMap }] : []),
    { label: 'Edit parameters', icon: 'parameter', enabled: ctx.hasParameters, title: 'Edit Power Query parameters', onclick: act.editParameters },
    { separator: true, label: '' },
    { header: true, label: 'Load CSV manually…' },
    ...(ctx.csvTables.length > 0
      ? ctx.csvTables.map((t): MenuItem => ({ label: t, icon: 'csv', enabled: ctx.hasBackend && !ctx.refreshing, onclick: () => act.loadCsv(t) }))
      : [{ label: 'No table can load a CSV', enabled: false }]),
  ]
  const refreshMenu: MenuItem[] = [
    { label: 'Refresh (Schema + Data)', icon: 'refresh', enabled: ctx.canRefresh && !ctx.refreshing, onclick: () => (act.refreshWithMode ? act.refreshWithMode('schemaAndData') : act.refresh()) },
    { label: 'Refresh schema only', icon: 'table', enabled: ctx.canRefresh && !ctx.refreshing, onclick: () => act.refreshWithMode?.('schemaOnly') },
    { label: 'Refresh data only', icon: 'refresh', enabled: ctx.canRefresh && !ctx.refreshing, onclick: () => act.refreshWithMode?.('dataOnly') },
  ]
  return group(
    'queries',
    'Queries',
    button('transform-data', 'Transform data', 'transformData', {
      enabled: ctx.localModel,
      split: true,
      menu,
      title: 'Transform data: open Power Query Editor, Data source settings, Edit parameters, or Load CSV manually',
      onclick: act.transformData,
    }),
    button('refresh', 'Refresh', 'refresh', {
      enabled: ctx.canRefresh && !ctx.refreshing,
      split: true,
      menu: refreshMenu,
      title: ctx.refreshing ? 'A refresh is running' : 'Refresh all tables (Schema + Data, Schema only, or Data only)',
      onclick: act.refresh,
    }),
  )
}

function defaultSelectedTable(ctx: RibbonContext, explicit?: TableDto): { target: TableDto | undefined; hasExplicit: boolean } {
  const explicitTarget =
    explicit ??
    (ctx.selection?.kind === 'measure' || ctx.selection?.kind === 'column' || ctx.selection?.kind === 'table'
      ? ctx.selection.table
      : ctx.view === 'table'
        ? (ctx.table ?? undefined)
        : undefined)
  if (explicitTarget) return { target: explicitTarget, hasExplicit: true }
  const visible = ctx.modelTables
    .filter((t) => !t.hidden)
    .sort((a, b) => a.name.localeCompare(b.name))
  return { target: visible[0] ?? ctx.modelTables[0], hasExplicit: false }
}

function calculations(ctx: RibbonContext, full: boolean, table?: TableDto): RibbonGroup {
  const canCreate = ctx.localModel && ctx.hasBackend
  const { target: targetTable, hasExplicit } = defaultSelectedTable(ctx, table)
  const canCreateColumn = canCreate && (hasExplicit || ctx.modelTables.length === 1)
  return group(
    'calculations',
    'Calculations',
    button('new-measure', 'New measure', 'newMeasure', {
      enabled: canCreate,
      title: canCreate ? 'Create a new DAX measure and open the formula bar' : 'Needs a local model',
      onclick: () => ctx.act.newMeasure(targetTable),
    }),
    ...(ctx.view === 'report'
      ? [
          button('new-visual-calc', 'New visual calculation', 'newMeasure', {
            enabled: ctx.hasReport && Boolean(ctx.selectedVisual),
            title: ctx.selectedVisual
              ? 'Add or edit a visual calculation on the selected visual'
              : 'Select a visual first',
            onclick: () => ctx.act.openVisualCalc?.(),
          }),
        ]
      : []),
    button('quick-measure', 'Quick measure', 'quickMeasure', {
      enabled: canCreate,
      title: canCreate ? 'Create a quick measure from 30 DAX templates' : 'Needs a local model',
      onclick: () => ctx.act.openQuickMeasure?.(),
    }),
    ...(full
      ? [
          button('new-column', 'New column', 'newColumn', {
            enabled: canCreateColumn,
            title: canCreateColumn
              ? 'Create a new calculated column'
              : 'Select a table in the Data pane (or open a single-table model)',
            onclick: () => ctx.act.newColumn(targetTable),
          }),
          button('new-table', 'New table', 'newTable', {
            enabled: canCreate,
            title: canCreate ? 'Create a new calculated table' : 'Needs a local model',
            onclick: ctx.act.newTable,
          }),
        ]
      : []),
  )
}

/**
 * DashCraft's opt-in AI features (pbi-ai; neutral name, Fluent "Sparkle" icon). Visible but
 * disabled until AI is turned on with a provider in Options; "AI options" always opens them.
 */
function aiGroup(ctx: RibbonContext, measure: { measure: MeasureDto; table: TableDto } | null): RibbonGroup {
  const { act } = ctx
  const offTitle = ctx.ai.reason ?? undefined
  const suggestTitle = !ctx.ai.ready
    ? offTitle
    : ctx.localModel
      ? 'Suggest a measure (AI): describe it in plain language and get DAX, checked locally. Never written to the model.'
      : 'Needs a document with a local model'
  const explainTitle = !ctx.ai.ready
    ? offTitle
    : !ctx.localModel
      ? 'Needs a document with a local model'
      : measure
        ? `Explain ${measure.measure.name} with AI: what it computes, filter context, dependencies, caveats`
        : 'Select a measure in the Data pane first'
  return group(
    'ai',
    'AI',
    button('ai-pane', 'AI Pane', 'ai', {
      enabled: ctx.localModel && ctx.hasBackend,
      pressed: ctx.aiPaneOpen,
      title: ctx.localModel ? 'Open AI Assistant pane (local analysis + opt-in AI)' : 'Needs a document with a local model',
      onclick: act.openAiPane,
    }),
    button('ai-suggest-measure', 'Suggest a measure', 'ai', { enabled: ctx.ai.ready && ctx.localModel, title: suggestTitle, onclick: act.suggestMeasure }),
    stack(
      'ai-stack',
      small('ai-explain-measure', 'Explain measure', 'ai', {
        enabled: ctx.ai.ready && ctx.localModel && measure !== null,
        title: explainTitle,
        onclick: () => measure && act.explainMeasure(measure.measure, measure.table),
      }),
      small('ai-prep', 'Prep model for AI', 'qnaSetup', {
        enabled: ctx.localModel && ctx.hasBackend,
        title: ctx.localModel ? 'Configure AI instructions, table scope, and Q&A synonyms' : 'Needs a document with a local model',
        onclick: act.openAiPrep,
      }),
      small('ai-verified-answers', 'Verified answers', 'check', {
        enabled: ctx.localModel && ctx.hasBackend,
        title: ctx.localModel ? 'Manage verified answers for local Q&A and AI' : 'Needs a document with a local model',
        onclick: act.openVerifiedAnswers,
      }),
    ),
    small('ai-options', 'AI options', 'settings', { enabled: ctx.hasBackend, title: 'File → Options and settings → Options → AI: turn AI on, providers, keys, consents', onclick: act.aiOptions }),
  )
}

function selectedMeasure(ctx: RibbonContext): { measure: MeasureDto; table: TableDto } | null {
  return ctx.selection?.kind === 'measure' ? { measure: ctx.selection.measure, table: ctx.selection.table } : null
}

function manageRelationships(ctx: RibbonContext) {
  return button('manage-relationships', 'Manage relationships', 'manageRelationships', {
    enabled: ctx.localModel,
    title: 'Create, edit, delete, or autodetect model relationships',
    onclick: ctx.act.manageRelationships,
  })
}

/** Security: Manage roles (`security.role.*`) and View as (`security.viewAs`). */
function security(ctx: RibbonContext): RibbonGroup {
  const { roles, active, label } = ctx.security
  const enabled = ctx.hasBackend && ctx.localModel && (roles ?? 0) > 0
  const title = !ctx.hasBackend
    ? undefined
    : !ctx.localModel
      ? 'View as: needs a document with a local model'
      : roles == null
        ? 'View as: reading the roles…'
        : roles === 0
          ? 'View as: this model has no roles (row-level security)'
          : active
            ? `View as roles: now viewing as ${label}. Change the roles or the user, or stop viewing`
            : 'View as roles: see the report and the data as members of security roles and / or another user (row-level security; nothing is saved)'
  return group(
    'security',
    'Security',
    button('manage-roles', 'Manage roles', 'manageRoles', {
      enabled: ctx.hasBackend && ctx.localModel,
      title: ctx.localModel ? 'Create, edit, and delete RLS/OLS security roles' : 'Needs a local model',
      onclick: () => ctx.act.openManageRoles?.(),
    }),
    button('view-as', 'View as', 'viewAs', { enabled, pressed: active, title, onclick: ctx.act.viewAs }),
    ...(!ctx.localModel
      ? [
          button('make-changes', 'Make changes to this model', 'model', {
            enabled: ctx.hasBackend,
            title: 'Convert live-connected report into a local editable composite model',
            onclick: () => ctx.act.enableLocalModeling?.(),
          }),
        ]
      : []),
  )
}

function share(ctx: RibbonContext): RibbonGroup[] {
  const canSensitivity = ctx.hasBackend && ctx.localModel
  const canPublish = ctx.hasBackend && ctx.localModel
  return [
    group(
      'sensitivity',
      'Sensitivity',
      button('sensitivity', 'Sensitivity', 'sensitivity', {
        enabled: canSensitivity,
        title: 'Assign a Microsoft Purview sensitivity label and configure change detection',
        onclick: () => ctx.act.openSensitivity?.(),
      }),
    ),
    group(
      'share',
      'Share',
      button('publish', 'Publish', 'publish', {
        enabled: canPublish,
        title: 'Publish model and reports to Power BI / Fabric (opt-in)',
        onclick: () => ctx.act.openPublish?.(),
      }),
    ),
  ]
}

function homeTab(ctx: RibbonContext): RibbonTab {
  const groups: RibbonGroup[] = [clipboard(ctx)]
  switch (ctx.view) {
    case 'report':
      const canInsert = ctx.hasReport && ctx.hasBackend
      groups.push(
        data(ctx),
        queries(ctx),
        group(
          'insert',
          'Insert',
          button('new-visual', 'New visual', 'newVisual', {
            enabled: canInsert,
            title: 'Insert a clustered column chart on the current page',
            onclick: () => ctx.act.newVisual('clusteredColumnChart'),
          }),
          button('text-box', 'Text box', 'textBox', {
            enabled: canInsert,
            title: 'Insert a text box',
            onclick: () => ctx.act.newVisual('textbox'),
          }),
          button('more-visuals', 'More visuals', 'moreVisuals', {
            enabled: canInsert,
            title: 'Import a custom visual (.pbiviz) metadata container',
            onclick: ctx.act.moreVisuals,
          }),
        ),
        calculations(ctx, false),
        aiGroup(ctx, selectedMeasure(ctx)),
        ...share(ctx),
      )
      break
    case 'table':
      groups.push(data(ctx), queries(ctx), calculations(ctx, false), aiGroup(ctx, selectedMeasure(ctx)), ...share(ctx))
      break
    case 'model':
      groups.push(
        data(ctx),
        queries(ctx),
        group('relationships', 'Relationships', manageRelationships(ctx)),
        calculations(ctx, false),
        aiGroup(ctx, selectedMeasure(ctx)),
        security(ctx),
        ...share(ctx),
      )
      break
    case 'dax':
    case 'tmdl': {
      const editable = ctx.view === 'dax'
      const canCodeEdit = ctx.hasDoc
      groups.push(
        group(
          'editing',
          'Editing',
          button('format', 'Format', 'format', {
            enabled: canCodeEdit,
            title: ctx.view === 'dax' ? 'Format DAX query' : 'Format TMDL script',
            onclick: () => ctx.act.editorFormat?.(),
          }),
          button('comment', 'Comment', 'comment', { enabled: editable, title: editable ? 'Comment the selected lines (Ctrl+/)' : undefined, onclick: () => ctx.act.daxComment(true) }),
          button('uncomment', 'Uncomment', 'uncomment', { enabled: editable, title: editable ? 'Uncomment the selected lines (Ctrl+/)' : undefined, onclick: () => ctx.act.daxComment(false) }),
          button('find', 'Find', 'find', {
            enabled: canCodeEdit,
            title: 'Find in script',
            onclick: () => ctx.act.editorFind?.(),
          }),
          button('replace', 'Replace', 'replace', {
            enabled: canCodeEdit,
            title: 'Find and replace in script',
            onclick: () => ctx.act.editorReplace?.(),
          }),
          button('command-palette', 'Command palette', 'commandPalette', {
            enabled: true,
            title: 'Open Command palette (Ctrl+K)',
            onclick: () => ctx.act.openCommandPalette?.(),
          }),
        ),
      )
      break
    }
  }
  return { id: 'home', label: 'Home', groups }
}

function insertTab(ctx: RibbonContext): RibbonTab {
  const canEdit = ctx.hasReport && ctx.hasBackend
  const { act } = ctx
  return {
    id: 'insert',
    label: 'Insert',
    groups: [
      group(
        'pages',
        'Pages',
        button('new-page', 'New page', 'newPage', {
          enabled: canEdit,
          title: 'Add a new blank page',
          onclick: act.newPage,
        }),
      ),
      group(
        'visuals',
        'Visuals',
        button('new-visual', 'New visual', 'newVisual', {
          enabled: canEdit,
          title: 'Insert a clustered column chart on the current page',
          onclick: () => act.newVisual('clusteredColumnChart'),
        }),
        button('more-visuals', 'More visuals', 'moreVisuals', {
          enabled: canEdit,
          title: 'Import a custom visual (.pbiviz) metadata container',
          onclick: act.moreVisuals,
        }),
      ),
      group(
        'ai-visuals',
        'AI visuals',
        button('key-influencers', 'Key influencers', 'keyInfluencers', {
          enabled: canEdit,
          title: 'Insert Key influencers visual',
          onclick: () => act.newVisual('keyDriversVisual'),
        }),
        button('decomposition-tree', 'Decomposition tree', 'decompositionTree', {
          enabled: canEdit,
          title: 'Insert Decomposition tree visual',
          onclick: () => act.newVisual('decompositionTreeVisual'),
        }),
        button('qna', 'Q&A', 'qna', {
          enabled: canEdit,
          title: 'Insert Q&A visual',
          onclick: () => act.newVisual('qnaVisual'),
        }),
        button('narrative', 'Narrative', 'narrative', {
          enabled: canEdit,
          title: 'Insert Narrative visual',
          onclick: () => act.newVisual('aiNarratives'),
        }),
      ),
      group(
        'power-platform',
        'Power Platform',
        button('paginated', 'Paginated report', 'paginated', {
          enabled: canEdit,
          title: 'Insert Paginated report placeholder',
          onclick: () => act.newVisual('paginatedReportVisual'),
        }),
        button('power-apps', 'Power Apps', 'powerApps', {
          enabled: canEdit,
          title: 'Insert Power Apps placeholder',
          onclick: () => act.newVisual('powerApps'),
        }),
        button('power-automate', 'Power Automate', 'powerAutomate', {
          enabled: canEdit,
          title: 'Insert Power Automate placeholder',
          onclick: () => act.newVisual('powerAutomate'),
        }),
      ),
      group(
        'elements',
        'Elements',
        button('text-box', 'Text box', 'textBox', {
          enabled: canEdit,
          title: 'Insert a text box',
          onclick: () => act.newVisual('textbox'),
        }),
        button('buttons', 'Buttons', 'buttons', {
          enabled: canEdit,
          title: 'Insert a button or navigator',
          menu: BUTTON_PRESETS.map((b) => ({
            label: b.label,
            enabled: canEdit,
            onclick: () => act.insertButton(b.visualType, b.buttonType),
          })),
        }),
        button('shapes', 'Shapes', 'shapes', {
          enabled: canEdit,
          title: 'Insert a shape',
          menu: SHAPE_PRESETS.map((s) => ({
            label: s.label,
            enabled: canEdit,
            onclick: () => act.insertShape(s.shapeType),
          })),
        }),
        button('image', 'Image', 'image', {
          enabled: canEdit,
          title: 'Insert an image from file',
          onclick: act.insertImage,
        }),
      ),
      group(
        'sparklines',
        'Sparklines',
        button('add-sparkline', 'Add', 'sparklines', {
          enabled:
            ctx.hasReport &&
            (ctx.selectedVisualCount ?? (ctx.selectedVisual ? 1 : 0)) === 1 &&
            Boolean(ctx.selectedVisual) &&
            ['tableEx', 'table', 'pivotTable', 'matrix', 'accessibleTable'].includes(
              ctx.selectedVisual?.visualType ?? '',
            ),
          title: 'Add a sparkline column to the selected table or matrix visual',
          onclick: () => act.openSparklineDialog?.(),
        }),
      ),
    ],
  }
}

function modelingTab(ctx: RibbonContext): RibbonTab {
  const canCreate = ctx.localModel && ctx.hasBackend
  const { target: targetTable, hasExplicit } = defaultSelectedTable(ctx)
  const canCreateColumn = canCreate && (hasExplicit || ctx.modelTables.length === 1)
  return {
    id: 'modeling',
    label: 'Modeling',
    groups: [
      group('relationships', 'Relationships', manageRelationships(ctx)),
      group(
        'calculations',
        'Calculations',
        button('new-measure', 'New measure', 'newMeasure', {
          enabled: canCreate,
          title: canCreate ? 'Create a new DAX measure' : 'Needs a local model',
          onclick: () => ctx.act.newMeasure(targetTable),
        }),
        button('quick-measure', 'Quick measure', 'quickMeasure', {
          enabled: canCreate,
          title: canCreate ? 'Create a quick measure from 30 DAX templates' : 'Needs a local model',
          onclick: () => ctx.act.openQuickMeasure?.(),
        }),
        button('new-column', 'New column', 'newColumn', {
          enabled: canCreateColumn,
          title: canCreateColumn
            ? 'Create a new calculated column'
            : 'Select a table in the Data pane (or open a single-table model)',
          onclick: () => ctx.act.newColumn(targetTable),
        }),
        button('new-table', 'New table', 'newTable', {
          enabled: canCreate,
          title: canCreate ? 'Create a new calculated table' : 'Needs a local model',
          onclick: ctx.act.newTable,
        }),
        button('calculation-group', 'Calculation group', 'calcGroup', {
          enabled: canCreate,
          title: canCreate ? 'Create or edit a calculation group' : 'Needs a local model',
          onclick: () => ctx.act.openCalcGroup?.(),
        }),
      ),
      aiGroup(ctx, selectedMeasure(ctx)),
      group(
        'parameters',
        'Parameters',
        button('new-parameter', 'New parameter', 'newParameter', {
          enabled: canCreate,
          title: canCreate ? 'Create a numeric range or fields parameter' : 'Needs a local model',
          onclick: () => ctx.act.openNewParameter?.(),
        }),
      ),
      group(
        'page-refresh',
        'Page refresh',
        button('change-detection', 'Change detection', 'pageRefresh', {
          enabled: canCreate,
          title: canCreate ? 'Configure page change detection and sensitivity' : 'Needs a local model',
          onclick: () => ctx.act.openSensitivity?.(),
        }),
      ),
      security(ctx),
      group(
        'qna',
        'Q&A',
        button('qna-setup', 'Q&A setup', 'qnaSetup', {
          enabled: canCreate,
          title: canCreate ? 'Configure Q&A synonyms and linguistic schema' : 'Needs a local model',
          onclick: () => ctx.act.openQnaSetup?.('synonyms'),
        }),
        stack(
          'qna-stack',
          small('language', 'Language', 'language', {
            enabled: canCreate,
            title: 'Select Q&A language / culture',
            onclick: () => ctx.act.openQnaSetup?.('language'),
          }),
          small('linguistic-schema', 'Linguistic schema', 'linguisticSchema', {
            enabled: canCreate,
            title: 'Import or export Q&A YAML linguistic schema',
            onclick: () => ctx.act.openQnaSetup?.('yaml'),
          }),
        ),
      ),
    ],
  }
}

function designTab(ctx: RibbonContext): RibbonTab {
  const canEdit = ctx.hasReport && ctx.hasBackend
  const { act } = ctx
  return {
    id: 'design',
    label: 'Design',
    groups: [
      group(
        'themes',
        'Themes',
        { kind: 'themes', id: 'theme-gallery-view', theme: ctx.theme },
        button('theme-gallery', 'Theme gallery', 'themeGallery', {
          enabled: canEdit,
          title: 'Browse and apply built-in Power BI themes (CY26SU08 + 23 themes)',
          onclick: act.openThemeGallery,
        }),
        stack(
          'theme-stack',
          small('customize-theme', 'Customize theme', 'customizeTheme', {
            enabled: canEdit,
            title: 'Customize current theme colors and text classes',
            onclick: act.customizeTheme,
          }),
          small('download-theme', 'Download theme', 'downloadTheme', {
            enabled: canEdit,
            title: 'Export the active report theme JSON',
            onclick: act.downloadTheme,
          }),
          small('import-theme', 'Import theme', 'importTheme', {
            enabled: canEdit,
            title: 'Browse for a custom theme JSON file',
            onclick: act.importTheme,
          }),
        ),
      ),
      group(
        'customize-page',
        'Customize page',
        button('page-size', 'Page size', 'pageSize', {
          enabled: canEdit,
          title: 'Set page canvas size (16:9, 4:3, Letter, Tooltip, Custom)',
          menu: [
            { label: '16:9 (1280 × 720)', onclick: () => act.setPageCanvasSize?.('16:9') },
            { label: '4:3 (960 × 720)', onclick: () => act.setPageCanvasSize?.('4:3') },
            { label: 'Letter (816 × 1056)', onclick: () => act.setPageCanvasSize?.('letter') },
            { label: 'Tooltip (320 × 240)', onclick: () => act.setPageCanvasSize?.('tooltip') },
            { separator: true, label: '' },
            { label: 'Custom…', onclick: () => act.openPageCanvasDialog?.('size') },
          ],
        }),
        button('page-background', 'Page background', 'pageBackground', {
          enabled: canEdit,
          title: 'Configure page background color and transparency',
          onclick: () => act.openPageCanvasDialog?.('background'),
        }),
        button('wallpaper', 'Wallpaper', 'wallpaper', {
          enabled: canEdit,
          title: 'Configure page wallpaper (outspace) color and transparency',
          onclick: () => act.openPageCanvasDialog?.('wallpaper'),
        }),
      ),
      group('design-help', 'Help', off('theme-help', 'How to create a theme', 'help')),
    ],
  }
}

function viewTab(ctx: RibbonContext): RibbonTab {
  const { act } = ctx
  const mode = (m: ZoomMode, label: string): MenuItem => ({ label, checked: ctx.zoomMode === m, enabled: ctx.hasReport, onclick: () => act.setZoomMode(m) })
  return {
    id: 'view',
    label: 'View',
    groups: [
      group(
        'scale',
        'Scale to fit',
        button('page-view', 'Page view', 'pageView', {
          enabled: ctx.hasReport,
          title: 'Page view: Fit to page, Fit to width, Actual size',
          menu: [mode('fitPage', 'Fit to page'), mode('fitWidth', 'Fit to width'), mode('actual', 'Actual size')],
        }),
      ),
      group(
        'mobile',
        'Mobile',
        button('mobile-layout', 'Mobile layout', 'mobileLayout', {
          enabled: ctx.hasReport,
          pressed: Boolean(ctx.mobileLayoutMode),
          title: 'Switch to 9:16 Mobile layout editor',
          onclick: () => act.toggleMobileLayout?.(),
        }),
      ),
      group(
        'page-options',
        'Page options',
        stack(
          'page-options-stack',
          small('gridlines', 'Gridlines', 'gridlines', {
            enabled: ctx.hasReport,
            pressed: ctx.pageOptions?.gridlines ?? false,
            title: 'Show or hide canvas gridlines',
            onclick: act.toggleGridlines,
          }),
          small('snap-to-grid', 'Snap to grid', 'snapToGrid', {
            enabled: ctx.hasReport,
            pressed: ctx.pageOptions?.snapToGrid ?? false,
            title: 'Snap visuals to 8px grid when moving or resizing',
            onclick: act.toggleSnapToGrid,
          }),
          small('lock-objects', 'Lock objects', 'lockObjects', {
            enabled: ctx.hasReport,
            pressed: ctx.pageOptions?.lockObjects ?? false,
            title: 'Lock visual positions and sizes on the canvas',
            onclick: act.toggleLockObjects,
          }),
        ),
      ),
      group(
        'show-panes',
        'Show panes',
        button('pane-filters', 'Filters', 'filter', { enabled: ctx.hasReport, pressed: ctx.panes.filters, title: 'Show or hide the Filters pane', onclick: () => act.togglePane('filters') }),
        button('pane-bookmarks', 'Bookmarks', 'bookmarks', { enabled: ctx.hasReport, pressed: ctx.panes.bookmarks, title: 'Show or hide the Bookmarks pane', onclick: () => act.togglePane('bookmarks') }),
        button('pane-selection', 'Selection', 'selection', { enabled: ctx.hasReport, pressed: ctx.panes.selection, title: 'Show or hide the Selection pane', onclick: () => act.togglePane('selection') }),
        button('pane-performance', 'Performance analyzer', 'performance', {
          enabled: ctx.hasReport,
          pressed: Boolean(ctx.panes.performanceAnalyzer),
          title: 'Show or hide the Performance analyzer pane',
          onclick: () => act.togglePane('performanceAnalyzer'),
        }),
        button('pane-sync-slicers', 'Sync slicers', 'syncSlicers', { enabled: ctx.hasReport, pressed: Boolean(ctx.panes.syncSlicers), title: 'Show or hide the Sync slicers pane', onclick: () => act.togglePane('syncSlicers') }),
        button('mobile-layout', 'Mobile layout', 'mobileLayout', { enabled: ctx.hasReport, pressed: Boolean(ctx.mobileLayoutMode), title: 'Switch to 9:16 Mobile layout editor', onclick: () => act.toggleMobileLayout?.() }),
      ),
      group(
        'dashcraft-canvas',
        'DashCraft',
        button('pane-properties', 'Properties', 'settings', {
          enabled: ctx.hasDoc,
          pressed: ctx.panes.properties,
          title: 'DashCraft: show the Properties pane (everything about the selected object: properties, DAX / M / JSON, source file)',
          onclick: () => act.togglePane('properties'),
        }),
        button('reset-default', 'Reset to default', 'undo', {
          enabled: ctx.hasReport && ctx.canReset,
          title: ctx.canReset
            ? 'Reset to default: the slicer selections saved in the report, no cross-filter, scroll positions reset'
            : 'Reset to default: the page already shows the report’s saved state',
          onclick: act.resetToDefault,
        }),
        button('canvas-outline', 'Outline', 'hierarchy', {
          enabled: ctx.hasReport,
          pressed: ctx.canvasMode === 'outline',
          title: 'DashCraft: show the page as a table of visuals (position, fields, filters) instead of the canvas',
          onclick: () => act.setCanvasMode(ctx.canvasMode === 'outline' ? 'wireframe' : 'outline'),
        }),
      ),
    ],
  }
}

function optimizeTab(ctx: RibbonContext): RibbonTab {
  const act = ctx.act
  const preset = ctx.optimizationPreset ?? 'interactivity'
  return {
    id: 'optimize',
    label: 'Optimize',
    groups: [
      group(
        'optimize-queries',
        'Queries',
        button('pause-visuals', 'Pause visuals', 'pause', {
          enabled: ctx.hasReport && ctx.hasBackend,
          pressed: !!ctx.visualsPaused,
          title: ctx.visualsPaused
            ? 'Resume visual queries on the report canvas'
            : 'Pause visual queries while editing the report',
          onclick: () => act.togglePauseVisuals?.(),
        }),
        button('refresh-visuals', 'Refresh visuals', 'refresh', {
          enabled: ctx.hasReport && ctx.hasBackend,
          title: 'Refresh all visuals on the current page (even when paused)',
          onclick: () => act.refreshVisuals?.(),
        }),
      ),
      group(
        'optimize-report',
        'Report',
        button('optimization-presets', 'Optimization presets', 'optimizationPresets', {
          enabled: ctx.hasReport && ctx.hasBackend,
          title: 'Choose query reduction or interactivity presets',
          menu: [
            {
              label: 'Query reduction',
              checked: preset === 'queryReduction',
              title: 'Disable default cross-highlighting and add Apply buttons to slicers/filters',
              onclick: () => act.setOptimizationPreset?.('queryReduction'),
            },
            {
              label: 'Interactivity',
              checked: preset === 'interactivity',
              title: 'Default interactive cross-highlighting and immediate slicers/filters',
              onclick: () => act.setOptimizationPreset?.('interactivity'),
            },
            {
              label: 'Customize',
              checked: preset === 'customize',
              title: 'Keep custom slowDataSourceSettings flags',
              onclick: () => act.setOptimizationPreset?.('customize'),
            },
          ],
        }),
      ),
      group(
        'review',
        'Review',
        button('performance-analyzer', 'Performance analyzer', 'performance', {
          enabled: ctx.hasReport,
          pressed: !!ctx.panes.performanceAnalyzer,
          title: 'Show or hide the Performance analyzer pane',
          onclick: () => act.togglePane('performanceAnalyzer'),
        }),
      ),
      group(
        'apply',
        'Apply',
        button('apply-all-slicers', 'Apply all slicers button', 'applySlicers', {
          enabled: ctx.hasReport && ctx.hasBackend,
          title: 'Insert an Apply all slicers button onto the current page',
          onclick: () => act.insertButton('actionButton', 'ApplyAllSlicers'),
        }),
      ),
    ],
  }
}

function helpTab(ctx: RibbonContext): RibbonTab {
  const { openHelp } = ctx.act
  return {
    id: 'help',
    label: 'Help',
    groups: [
      group(
        'info',
        'Info',
        button('about', 'About', 'about', { enabled: true, title: 'About DashCraft: version, licenses, notices', onclick: ctx.act.about }),
      ),
      group(
        'help',
        'Help',
        button('guided-learning', 'Guided learning', 'guidedLearning', { enabled: true, title: 'Interactive guide to DashCraft views and workflows', onclick: () => openHelp('guidedLearning') }),
        button('training-videos', 'Training videos', 'training', { enabled: true, title: 'Offline walkthroughs and training links', onclick: () => openHelp('trainingVideos') }),
        button('documentation', 'Documentation', 'documentation', { enabled: true, title: 'DAX, Power Query (M), TMDL, and keyboard shortcut reference', onclick: () => openHelp('documentation') }),
        button('support', 'Support', 'support', { enabled: true, title: 'Session diagnostics and support resources', onclick: () => openHelp('support') }),
      ),
      group(
        'community',
        'Community',
        button('blog', 'Blog', 'blog', { enabled: true, title: 'DashCraft release notes and updates', onclick: () => openHelp('blog') }),
        button('community', 'Community', 'community', { enabled: true, title: 'Community forums and resources', onclick: () => openHelp('community') }),
        button('developers', 'Developers', 'parameter', { enabled: true, title: 'Architecture, CLI, MCP, and LSP developer guide', onclick: () => openHelp('developers') }),
        button('submit-idea', 'Submit an idea', 'idea', { enabled: true, title: 'Feature request template and issue tracker link', onclick: () => openHelp('submitIdea') }),
        button('external-tools', 'External tools', 'moreVisuals', { enabled: true, title: 'Built-in MCP, LSP, and CLI integrations', onclick: () => openHelp('externalTools') }),
      ),
      group(
        'resources',
        'Resources',
        button('sample-reports', 'Sample reports', 'report', { enabled: true, title: 'Open Acme Outfitters and MIT Microsoft sample reports', onclick: () => openHelp('sampleReports') }),
        button('community-galleries', 'Community galleries', 'bookmarks', { enabled: true, title: 'Example reports and community galleries', onclick: () => openHelp('communityGalleries') }),
        button('partner-showcase', 'Partner showcase', 'viewAs', { enabled: true, title: 'Partner BI solutions and interoperability', onclick: () => openHelp('partnerShowcase') }),
        button('consulting-services', 'Consulting services', 'qnaSetup', { enabled: true, title: 'BI architecture and training resources', onclick: () => openHelp('consultingServices') }),
      ),
    ],
  }
}

const DATA_TYPE_OPTIONS = [
  { value: 'string', label: 'Text' },
  { value: 'int64', label: 'Whole number' },
  { value: 'double', label: 'Decimal number' },
  { value: 'decimal', label: 'Fixed decimal number' },
  { value: 'dateTime', label: 'Date/time' },
  { value: 'boolean', label: 'True/false' },
]

const FORMAT_OPTIONS = [
  { value: 'General', label: 'General' },
  { value: '$#,0.00;($#,0.00);$#,0.00', label: 'Currency' },
  { value: '0.00%;-0.00%;0.00%', label: 'Percentage' },
  { value: '#,0', label: 'Whole number (comma)' },
  { value: '#,0.00', label: 'Decimal number (comma)' },
  { value: 'Short Date', label: 'Short Date' },
]

const SUMMARIZATION_OPTIONS = [
  { value: 'default', label: 'Default' },
  { value: 'none', label: "Don't summarize" },
  { value: 'sum', label: 'Sum' },
  { value: 'average', label: 'Average' },
  { value: 'min', label: 'Minimum' },
  { value: 'max', label: 'Maximum' },
  { value: 'count', label: 'Count' },
  { value: 'distinctCount', label: 'Count (Distinct)' },
]

const COLUMN_DATA_CATEGORIES = [
  { value: '', label: 'Uncategorized' },
  { value: 'Address', label: 'Address' },
  { value: 'City', label: 'City' },
  { value: 'Continent', label: 'Continent' },
  { value: 'Country', label: 'Country' },
  { value: 'County', label: 'County' },
  { value: 'PostalCode', label: 'Postal code' },
  { value: 'StateOrProvince', label: 'State or Province' },
  { value: 'WebUrl', label: 'Web URL' },
  { value: 'ImageUrl', label: 'Image URL' },
  { value: 'Barcode', label: 'Barcode' },
]

const MEASURE_DATA_CATEGORIES = [
  { value: '', label: 'Uncategorized' },
  { value: 'WebUrl', label: 'Web URL' },
  { value: 'ImageUrl', label: 'Image URL' },
  { value: 'Barcode', label: 'Barcode' },
]

const DECIMAL_DIGITS_OPTIONS = [0, 1, 2, 3, 4, 5, 6].map((d) => ({
  value: String(d),
  label: `${d} decimal${d === 1 ? '' : 's'}`,
}))

function currentFormatOption(formatString: string | null): { options: { value: string; label: string }[]; value: string } {
  const val = formatString ?? 'General'
  const known = FORMAT_OPTIONS.some((o) => o.value === val)
  return {
    options: known ? FORMAT_OPTIONS : [{ value: val, label: val }, ...FORMAT_OPTIONS],
    value: val,
  }
}

function currentDecimals(formatString: string | null): string {
  if (!formatString) return '2'
  const m = formatString.split(';')[0]?.match(/\.([0#]+)/)
  return m ? String(Math.min(6, m[1].length)) : '0'
}

function formatControls(
  ctx: RibbonContext,
  objectId: number | null,
  formatString: string | null,
): [ReturnType<typeof field>, ReturnType<typeof stack>, ReturnType<typeof field>] {
  const canEdit = ctx.localModel && ctx.hasBackend && objectId !== null
  const fmt = currentFormatOption(formatString)
  return [
    field('format', 'Format', fmt.value, {
      width: 150,
      editable: canEdit,
      disabled: !canEdit,
      options: fmt.options,
      title: 'Format string',
      onchange: (v) => {
        if (objectId === null) return
        if (v === 'General') ctx.act.setObjectFormat(objectId, { kind: 'general' })
        else ctx.act.setObjectFormat(objectId, { kind: 'custom', formatString: v })
      },
    }),
    stack(
      'format-quick',
      small('format-currency', 'Currency', 'newMeasure', {
        enabled: canEdit,
        title: 'Format as currency',
        onclick: () => objectId !== null && ctx.act.setObjectFormat(objectId, { kind: 'currency' }),
      }),
      small('format-percent', 'Percentage', 'newMeasure', {
        enabled: canEdit,
        title: 'Format as percentage',
        onclick: () => objectId !== null && ctx.act.setObjectFormat(objectId, { kind: 'percentage' }),
      }),
      small('format-comma', 'Comma style', 'newMeasure', {
        enabled: canEdit,
        title: 'Format with thousands separator',
        onclick: () => objectId !== null && ctx.act.setObjectFormat(objectId, { kind: 'comma' }),
      }),
    ),
    field('decimal-digits', 'Decimals', currentDecimals(formatString), {
      width: 110,
      editable: canEdit,
      disabled: !canEdit,
      options: DECIMAL_DIGITS_OPTIONS,
      title: 'Decimal places',
      onchange: (v) => {
        if (objectId === null) return
        ctx.act.setObjectFormat(objectId, {
          kind: 'decimalDigits',
          decimals: Number(v) || 0,
          preserveStyle: true,
        })
      },
    }),
  ]
}

function measureTools(ctx: RibbonContext, m: MeasureDto, t: TableDto): RibbonTab {
  const canEdit = ctx.localModel && ctx.hasBackend
  const tableOptions = (ctx.modelTables.length > 0 ? ctx.modelTables : [t]).map((tbl) => ({
    value: tbl.name,
    label: tbl.name,
  }))
  return {
    id: 'measure-tools',
    label: 'Measure tools',
    contextual: true,
    groups: [
      group(
        'structure',
        'Structure',
        field('name', 'Name', m.name, {
          icon: 'tag',
          width: 170,
          editable: canEdit,
          disabled: !canEdit,
          title: 'Measure name',
          oninput: (v) => ctx.act.renameModelObject(m.id, v, false),
          onchange: (v) => ctx.act.renameModelObject(m.id, v, true),
        }),
        field('home-table', 'Home table', t.name, {
          icon: 'table',
          width: 170,
          editable: canEdit,
          disabled: !canEdit,
          options: tableOptions,
          title: 'Move measure to another home table',
          onchange: (v) => ctx.act.moveMeasure(m.id, v),
        }),
      ),
      group('formatting', 'Formatting', ...formatControls(ctx, m.id, m.formatString)),
      group(
        'properties',
        'Properties',
        field('data-category', 'Data category', '', {
          width: 130,
          editable: canEdit,
          disabled: !canEdit,
          options: MEASURE_DATA_CATEGORIES,
          title: 'Measure data category',
          onchange: (v) => ctx.act.setObjectDataCategory(m.id, v || null),
        }),
      ),
      calculations(ctx, false, t),
      group(
        'ai',
        'AI',
        button('ai-explain', 'Explain with AI', 'ai', {
          enabled: ctx.ai.ready && ctx.localModel,
          title: ctx.ai.ready ? (ctx.localModel ? `Explain ${m.name} with AI` : 'Needs a document with a local model') : (ctx.ai.reason ?? undefined),
          onclick: () => ctx.act.explainMeasure(m, t),
        }),
      ),
    ],
  }
}

function columnTools(
  ctx: RibbonContext,
  c: {
    id?: number
    name: string
    dataType: string
    kind?: string
    formatString: string | null
    summarizeBy?: string | null
    dataCategory?: string | null
    sortByColumn?: string | null
    derived?: boolean
  },
  parentTable?: TableDto,
): RibbonTab {
  const canEdit = ctx.localModel && ctx.hasBackend && c.id != null && !c.derived
  const colId = c.id ?? null
  const sortOptions = [
    { value: '', label: 'None' },
    ...(parentTable?.columns
      .filter((other) => other.name !== c.name)
      .map((other) => ({ value: other.name, label: other.name })) ?? []),
  ]
  const dtOptions = DATA_TYPE_OPTIONS.some((o) => o.value === c.dataType)
    ? DATA_TYPE_OPTIONS
    : [{ value: c.dataType, label: dataTypeLabel(c.dataType) }, ...DATA_TYPE_OPTIONS]

  const groups: RibbonGroup[] = [
    group(
      'structure',
      'Structure',
      field('name', 'Name', c.name, {
        icon: 'tag',
        width: 160,
        editable: canEdit,
        disabled: !canEdit,
        title: 'Column name',
        oninput: (v) => colId !== null && ctx.act.renameModelObject(colId, v, false),
        onchange: (v) => colId !== null && ctx.act.renameModelObject(colId, v, true),
      }),
      field('data-type', 'Data type', c.dataType, {
        width: 160,
        editable: canEdit,
        disabled: !canEdit,
        options: dtOptions,
        title: 'Column data type',
        onchange: (v) => colId !== null && ctx.act.setColumnDataType(colId, v),
      }),
    ),
    group('formatting', 'Formatting', ...formatControls(ctx, colId, c.formatString)),
    group(
      'properties',
      'Properties',
      field('summarization', 'Summarization', c.summarizeBy ?? 'default', {
        width: 130,
        editable: canEdit,
        disabled: !canEdit,
        options: SUMMARIZATION_OPTIONS,
        title: 'Default summarization',
        onchange: (v) => colId !== null && ctx.act.setColumnSummarizeBy(colId, v || null),
      }),
      field('data-category', 'Data category', c.dataCategory ?? '', {
        width: 130,
        editable: canEdit,
        disabled: !canEdit,
        options: COLUMN_DATA_CATEGORIES,
        title: 'Data category',
        onchange: (v) => colId !== null && ctx.act.setObjectDataCategory(colId, v || null),
      }),
    ),
    group(
      'sort',
      'Sort',
      field('sort-by-column', 'Sort by column', c.sortByColumn ?? '', {
        icon: 'sortByColumn',
        width: 150,
        editable: canEdit,
        disabled: !canEdit,
        options: sortOptions,
        title: 'Sort this column by another column in the same table',
        onchange: (v) => colId !== null && ctx.act.setSortByColumn(colId, v || null),
      }),
    ),
    group(
      'groups',
      'Groups',
      button('data-groups-new', 'New data group', 'dataGroups', {
        enabled: canEdit && parentTable !== undefined,
        title: canEdit ? 'Create binned or list data groups from this column' : 'Needs an editable model column',
        onclick: () => {
          const fullCol = parentTable?.columns.find((col) => col.name === c.name)
          if (parentTable && fullCol) ctx.act.openDataGroupDialog(parentTable, fullCol, false)
        },
      }),
      button('data-groups-edit', 'Edit data groups', 'dataGroups', {
        enabled: canEdit && c.kind === 'calculated' && parentTable !== undefined,
        title: c.kind === 'calculated' ? 'Edit this data group' : 'Select a grouped calculated column to edit',
        onclick: () => {
          const fullCol = parentTable?.columns.find((col) => col.name === c.name)
          if (parentTable && fullCol) ctx.act.openDataGroupDialog(parentTable, fullCol, true)
        },
      }),
    ),
    group('relationships', 'Relationships', manageRelationships(ctx)),
    group(
      'calculations',
      'Calculations',
      button('new-column', 'New column', 'newColumn', {
        enabled: ctx.localModel && ctx.hasBackend,
        title: 'Create a new calculated column',
        onclick: () => ctx.act.newColumn(parentTable),
      }),
    ),
  ]
  if (ctx.view === 'table') {
    const text = c.dataType === 'string' && !c.derived
    groups.push(
      group(
        'dashcraft-analyze',
        'DashCraft',
        button('column-stats', 'Column statistics', 'stats', { enabled: true, title: 'Rows, blanks, distinct values, min and max of this column', onclick: () => ctx.act.columnStats(c.name) }),
        button('parse-people', 'Parse people field', 'people', {
          enabled: text && ctx.hasBackend,
          title: text ? 'Add a session-only "(parsed)" column with the people as First Last; …' : 'Needs a text column',
          onclick: () => ctx.act.parsePeople(c.name),
        }),
      ),
    )
  }
  return { id: 'column-tools', label: 'Column tools', contextual: true, groups }
}

function tableTools(ctx: RibbonContext, t: TableDto): RibbonTab {
  const canEdit = ctx.localModel && ctx.hasBackend
  const groups: RibbonGroup[] = [
    group(
      'structure',
      'Structure',
      field('name', 'Name', t.name, {
        icon: 'tag',
        width: 170,
        editable: canEdit,
        disabled: !canEdit,
        title: 'Table name',
        oninput: (v) => ctx.act.renameModelObject(t.id, v, false),
        onchange: (v) => ctx.act.renameModelObject(t.id, v, true),
      }),
    ),
    group(
      'calendars',
      'Calendars',
      button('mark-date-table', 'Mark as date table', 'markDateTable', {
        enabled: canEdit,
        pressed: t.dataCategory === 'Time',
        title: 'Mark or unmark this table as a date table',
        onclick: () => ctx.act.openDateTableDialog(t, false),
      }),
      button('calendar-options', 'Calendar options', 'markDateTable', {
        enabled: canEdit,
        title: 'Configure calendar options for this table',
        onclick: () => ctx.act.openDateTableDialog(t, true),
      }),
    ),
    group('relationships', 'Relationships', manageRelationships(ctx)),
    calculations(ctx, true, t),
  ]
  if (ctx.view === 'table') {
    const remote = t.kind === 'remote'
    groups.push(
      group(
        'dashcraft-data',
        'DashCraft',
        button('refresh-table', 'Refresh table', 'refresh', {
          enabled: !remote && ctx.canRefresh && !ctx.refreshing,
          title: 'Refresh this table and what depends on it (offline)',
          onclick: () => ctx.act.refreshTable(t.name),
        }),
        button('load-csv', 'Load CSV…', 'csv', {
          enabled: ctx.tableCanLoadCsv && ctx.hasBackend && !ctx.refreshing,
          title: ctx.tableCanLoadCsv ? "Replace this table's data with a local CSV" : 'Calculated tables cannot load a CSV',
          onclick: () => ctx.act.loadCsv(t.name),
        }),
        stack(
          'table-mode',
          small('mode-rows', 'Rows', 'data', { enabled: true, pressed: ctx.tableMode === 'grid', title: 'Show the rows (data grid)', onclick: () => ctx.act.setTableMode('grid') }),
          small('mode-schema', 'Schema', 'column', { enabled: true, pressed: ctx.tableMode === 'schema', title: 'Show the columns: type, kind, source, format', onclick: () => ctx.act.setTableMode('schema') }),
        ),
      ),
    )
  }
  return { id: 'table-tools', label: 'Table tools', contextual: true, groups }
}

function visualFormattingTab(ctx: RibbonContext): RibbonTab {
  const { act } = ctx
  const count = ctx.selectedVisualCount ?? (ctx.selectedVisual ? 1 : 0)
  const isGroup = Boolean(ctx.selectedVisual?.isGroup)
  return {
    id: 'visualFormatting',
    label: 'Format',
    contextual: true,
    groups: [
      group(
        'visualInteractionsGroup',
        'Interactions',
        button('edit-interactions', 'Edit interactions', 'filter', {
          enabled: ctx.hasReport && count === 1,
          pressed: Boolean(ctx.editInteractionsMode),
          title: 'Toggle visual-to-visual interaction edit mode',
          onclick: () => act.toggleEditInteractions?.(),
        }),
        button('drill-filters-other-visuals', 'Drilling filters other visuals', 'chevronDown', {
          enabled: ctx.hasReport && count === 1,
          pressed: Boolean(ctx.selectedVisual?.drillFilterOtherVisuals),
          title: 'Toggle whether drilling filters other visuals on this page',
          onclick: () => act.setDrillFilterOtherVisuals?.(!ctx.selectedVisual?.drillFilterOtherVisuals),
        }),
      ),
      group(
        'arrangeGroup',
        'Arrange',
        button('bring-forward', 'Bring forward', 'chevronUp', {
          enabled: ctx.hasReport && count >= 1,
          menu: [
            { label: 'Bring forward', onclick: () => act.reorderVisualZ?.('forward') },
            { label: 'Bring to front', onclick: () => act.reorderVisualZ?.('front') },
          ],
        }),
        button('send-backward', 'Send backward', 'chevronDown', {
          enabled: ctx.hasReport && count >= 1,
          menu: [
            { label: 'Send backward', onclick: () => act.reorderVisualZ?.('backward') },
            { label: 'Send to back', onclick: () => act.reorderVisualZ?.('back') },
          ],
        }),
        button('align-visuals', 'Align', 'selection', {
          enabled: ctx.hasReport && count >= 1,
          menu: [
            { label: 'Align left', onclick: () => act.alignVisuals?.('left') },
            { label: 'Align center', onclick: () => act.alignVisuals?.('center') },
            { label: 'Align right', onclick: () => act.alignVisuals?.('right') },
            { separator: true, label: '' },
            { label: 'Align top', onclick: () => act.alignVisuals?.('top') },
            { label: 'Align middle', onclick: () => act.alignVisuals?.('middle') },
            { label: 'Align bottom', onclick: () => act.alignVisuals?.('bottom') },
            { separator: true, label: '' },
            { label: 'Distribute horizontally', enabled: count >= 3, onclick: () => act.distributeVisuals?.('horizontal') },
            { label: 'Distribute vertically', enabled: count >= 3, onclick: () => act.distributeVisuals?.('vertical') },
          ],
        }),
        button('group-visuals', 'Group', 'dataGroups', {
          enabled: ctx.hasReport && (count >= 2 || isGroup),
          menu: [
            { label: 'Group', enabled: count >= 2, onclick: () => act.groupVisuals?.() },
            { label: 'Ungroup', enabled: isGroup, onclick: () => act.ungroupVisuals?.() },
            { label: 'Merge', enabled: count >= 2, onclick: () => act.mergeVisualGroups?.() },
          ],
        }),
      ),
    ],
  }
}

function visualDataDrillTab(ctx: RibbonContext): RibbonTab {
  const { act } = ctx
  const hasOne = ctx.hasReport && Boolean(ctx.selectedVisual)
  return {
    id: 'visualDataDrill',
    label: 'Data / Drill',
    contextual: true,
    groups: [
      group(
        'showVisualDataGroup',
        'Show',
        button('see-visual-data', 'Visual table', 'table', {
          enabled: hasOne,
          title: 'Show the data in this visual as a table',
          onclick: () => act.seeVisualData?.(),
        }),
        button('new-visual-calc-drill', 'New visual calculation', 'newMeasure', {
          enabled: hasOne,
          title: 'Add or edit a visual calculation on the selected visual',
          onclick: () => act.openVisualCalc?.(),
        }),
        button('drill-to-details', 'Data point table', 'data', {
          enabled: hasOne,
          title: 'See a table of the data used to calculate a data point',
          onclick: () => act.drillToDetails?.(),
        }),
      ),
      group(
        'drillInteractionsGroup',
        'Interactions',
        button('drill-filters-other-2', 'Drilling filters other visuals', 'filter', {
          enabled: hasOne,
          pressed: Boolean(ctx.selectedVisual?.drillFilterOtherVisuals),
          title: 'Toggle whether drilling filters other visuals on this page',
          onclick: () => act.setDrillFilterOtherVisuals?.(!ctx.selectedVisual?.drillFilterOtherVisuals),
        }),
      ),
      group(
        'drillActionsGroup',
        'Drill',
        stack(
          'drill-stack',
          small('drill-up', 'Drill up', 'chevronUp', { enabled: hasOne, onclick: () => act.drillUp?.() }),
          small('drill-down', 'Drill down', 'chevronDown', { enabled: hasOne, onclick: () => act.drillDown?.() }),
        ),
        stack(
          'drill-level-stack',
          small('next-level', 'Go to next level', 'chevronDown', { enabled: hasOne, onclick: () => act.switchToNextLevel?.() }),
          small('expand-next-level', 'Expand all down', 'hierarchy', { enabled: hasOne, onclick: () => act.expandNextLevel?.() }),
        ),
      ),
      group(
        'visualDataGroupsGroup',
        'Groups',
        off('visual-data-group-new', 'New data group', 'dataGroups'),
        off('visual-data-group-edit', 'Edit data groups', 'transformData'),
      ),
      group(
        'analyzeGroup',
        'Analyze',
        button('find-anomalies', 'Find anomalies', 'analytics', {
          enabled: hasOne && ctx.hasBackend,
          title: 'Detect anomalies in the selected visual (Analytics)',
          onclick: () => act.toggleVisualAnalytics?.('anomalies'),
        }),
        button('forecast', 'Forecast', 'vLine', {
          enabled: hasOne && ctx.hasBackend,
          title: 'Add or configure forecast on the selected visual (Analytics)',
          onclick: () => act.toggleVisualAnalytics?.('forecast'),
        }),
      ),
    ],
  }
}

/** The ribbon tabs for the current view and selection (File is rendered by the ribbon). */
export function buildRibbon(ctx: RibbonContext): RibbonTab[] {
  const tabs: RibbonTab[] = [homeTab(ctx)]
  if (ctx.view === 'report') tabs.push(insertTab(ctx), modelingTab(ctx), designTab(ctx), viewTab(ctx), optimizeTab(ctx))
  tabs.push(helpTab(ctx))
  if (ctx.view === 'report' && ctx.selectedVisual) {
    tabs.push(visualFormattingTab(ctx), visualDataDrillTab(ctx))
  }
  const sel = ctx.selection
  if (ctx.view === 'report' && sel) {
    if (sel.kind === 'measure') tabs.push(measureTools(ctx, sel.measure, sel.table))
    else if (sel.kind === 'column') tabs.push(columnTools(ctx, sel.column, sel.table))
    else tabs.push(tableTools(ctx, sel.table))
  }
  if (ctx.view === 'table' && ctx.table) {
    tabs.push(tableTools(ctx, ctx.table))
    if (ctx.column) {
      const model = ctx.table.columns.find((c) => c.name === ctx.column?.name)
      tabs.push(
        columnTools(
          ctx,
          {
            id: model?.id,
            name: ctx.column.name,
            dataType: ctx.column.dataType,
            kind: model?.kind,
            formatString: ctx.column.formatString,
            summarizeBy: model?.summarizeBy,
            dataCategory: model?.dataCategory,
            sortByColumn: model?.sortByColumn,
            derived: ctx.column.derived,
          },
          ctx.table,
        ),
      )
    }
  }
  return tabs
}
