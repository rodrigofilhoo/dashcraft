/* eslint-disable */
// Generated from the app's command registry (pbi-ops + pbi-ai, `pbi_ai::catalog()`) by
// `npm run gen:ops` (crates/pbi-ai/tests/registry.rs, `ops_typescript_is_up_to_date`).
// Do not edit: change the Rust command types and regenerate. See docs/COMMANDS.md and
// docs/AI.md.

/** Any JSON value (`serde_json::Value`). */
export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue }

/** Aggregation function for column projections. */
export type AggregationParam = 'sum' | 'avg' | 'distinctCount' | 'min' | 'max' | 'countNonNull' | 'median' | 'stdDev' | 'var'

export type AiAssistMode = 'local'

export interface AiAssistOut {
  docId: string
  mode: AiAssistMode
  answer: string
  matchedVerifiedAnswer?: VerifiedAnswer | null
  suggestedVisual?: AiSuggestedVisual | null
  suggestedMeasure?: AiSuggestedMeasure | null
  usedTables: string[]
}

export interface AiAssistParams {
  docId: string
  prompt: string
  mode?: AiAssistMode
  pageName?: string | null
}

export interface AiPrepGetParams {
  docId: string
}

export interface AiPrepOut {
  docId: string
  instructions: string
  allowedTables: string[]
  excludedTables: string[]
  availableTables: string[]
  revision?: number | null
}

export interface AiPrepSetParams {
  docId: string
  instructions?: string
  allowedTables?: string[]
  excludedTables?: string[]
}

export interface AiPreviewOut {
  capability: Capability
  /** What the request contains. */
  exposure: DataExposure
  /** The exposure class for people. */
  exposureDescription: string
  /** AI is enabled. */
  enabled: boolean
  /** The provider it would go to (`null` when none is configured). */
  provider?: ProviderStatus | null
  consent?: ConsentCheck | null
  /** Prompt templates used. */
  promptVersion: string
  /** Characters of the prompt messages. */
  inputChars: number
  maxInputChars: number
  /** The exact HTTP request (key redacted); `null` without a provider. */
  request?: HttpPreview | null
  /**
   * The prompt messages, when there is no provider (otherwise they are in
   * `request.body`).
   */
  messages?: ChatMessage[] | null
  /** It would be sent now. */
  wouldSend: boolean
  /** Why it would not be sent. */
  blockers: string[]
}

export interface AiPreviewParams {
  /** `dax.explain` or `dax.generate` (the others are not implemented). */
  capability: Capability
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** `dax.explain`: the measure (`Name`, `[Name]` or `Table[Name]`). */
  measure?: string | null
  /** `dax.explain`: the measure's table; `dax.generate`: the target table. */
  table?: string | null
  /** `dax.generate`: what the measure should compute. */
  prompt?: string | null
  /** Provider id (default: the default provider). */
  provider?: string | null
  /** `dax.generate`: include this many sample rows of `table`. */
  sampleRows?: number | null
}

/** The AI settings file (`ai.json`). */
export interface AiSettings {
  /** Format version (1). */
  version: number
  /** Master switch (default `false`): nothing is sent while off. */
  enabled: boolean
  /** Provider used when a command names none (default: the first). */
  defaultProvider?: string | null
  providers: ProviderSettings[]
  /** Per-capability limits, keyed by capability id. */
  limits?: { [key: string]: CapabilityLimits }
  /**
   * Most sample rows a request may include (default 0: none; at most
   * 100). Sample rows also need a `sample` consent.
   */
  sampleRows: number
  /** Recorded consents (changed only through `ai.consent.*`). */
  consents: Consent[]
}

export interface AiStatusOut {
  /** AI features are on. Off by default; nothing is sent while off. */
  enabled: boolean
  /** The settings file (`null` if no location could be determined). */
  settingsPath?: string | null
  /** The settings file could not be read (AI then stays off). */
  settingsError?: string | null
  providers: ProviderStatus[]
  /** Recorded consents. */
  consents: Consent[]
  /** The capability contract and what is implemented. */
  capabilities: CapabilityInfo[]
  /** Most sample rows a request may include (0 = none). */
  sampleRows: number
  /** Effective limits per capability. */
  limits: { [key: string]: EffectiveLimits }
  /**
   * The settings as stored (defaults when the file is missing or unreadable). Never holds
   * keys. A settings page edits these and sends them back with `ai.settings.set`.
   */
  settings: AiSettings
}

export interface AiSuggestedField {
  role: string
  table: string
  field: string
  isMeasure: boolean
}

export interface AiSuggestedMeasure {
  table: string
  name: string
  expression: string
}

export interface AiSuggestedVisual {
  visualType: string
  title: string
  fields: AiSuggestedField[]
}

export type AlignDirectionParam = 'left' | 'center' | 'right' | 'top' | 'middle' | 'bottom'

export interface AnalyticsItemOut {
  id: string
  config: { [key: string]: never }
}

export type AnalyticsKindParam = 'constant' | 'min' | 'max' | 'average' | 'median' | 'percentile' | 'trend' | 'errorBars' | 'forecast' | 'anomalies'

export interface AnalyticsLineOut {
  id: string
  kind: AnalyticsKindParam
  config: { [key: string]: never }
}

export interface ApiKeyClearParams {
  /** Provider id. */
  provider: string
}

export interface ApiKeyOut {
  provider: string
  /** A key was stored (`set`) or removed (`clear`). */
  changed: boolean
  /** `keychain` (or the host's store). */
  store: string
  /** Keychain service and account. */
  service: string
  account: string
}

export interface ApiKeySetParams {
  /** Provider id. */
  provider: string
  /** The API key. Only accepted from the desktop app. */
  key: string
}

export interface ApplyEditsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Edits applied atomically and undone as one history step. Names are
   * resolved against the document before the first edit.
   */
  edits: EditOperation[]
  /**
   * The history step's label (`doc.history` `undoLabel` and `redoLabel`,
   * at most 200 characters); default `Apply document edits`.
   */
  label?: string | null
}

/** Result of a document edit or history operation. */
export interface AutoBindFieldOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  visualId: number
  visualName: string
  visualType: string
  role: string
}

export interface AutoBindFieldParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  table: string
  field: string
  /** `"column"` or `"measure"`. */
  fieldKind: string
  /** Optional drop coordinates when creating a new visual on the empty canvas. */
  position?: DropPositionParam | null
}

/** One step of a batch. */
export interface BatchStep {
  /** Command id. */
  id: string
  /**
   * Parameters; strings may reference earlier results as
   * `${name.field}`.
   */
  params?: JsonValue
  /** Name this step's result for later steps. */
  as?: string | null
}

/** Result of one step. */
export interface BatchStepResult {
  /** 0-based position in the batch. */
  index: number
  id: string
  as?: string | null
  /**
   * The command succeeded (its result may still report data problems,
   * e.g. `"ok": false`).
   */
  ok: boolean
  result?: JsonValue
  error?: OpError | null
}

export interface BookmarkCreateParams {
  docId: string
  report?: string | null
  displayName?: string | null
  page?: string | null
  selectedVisuals?: string[] | null
  options?: JsonValue
  explorationState?: JsonValue
}

export interface BookmarkDeleteParams {
  docId: string
  report?: string | null
  bookmark: string
}

export interface BookmarkGroupParams {
  docId: string
  report?: string | null
  groupName: string
  bookmarks: string[]
}

/** A bookmark of a report. */
export interface BookmarkOut {
  /** Internal name (bookmark buttons and `canvas.applyBookmark` use it). */
  name: string
  displayName: string
  /** Display name of its group, if any. */
  group?: string | null
  /** Internal name of its group, if any. */
  groupId?: string | null
  /** Internal name of the page it shows (none: it keeps the current page). */
  page?: string | null
  pageDisplayName?: string | null
  /** It applies the selections and filters ("Data"). */
  data: boolean
  /** It applies visibility, sort and drill state ("Display"). */
  display: boolean
  /** It navigates to the captured page ("Current page"). */
  currentPage: boolean
  /** It applies only to `targetVisuals` ("Selected visuals"). */
  applyOnlyToTargetVisuals: boolean
  /** Visuals it applies to ("Selected visuals"); empty: all visuals. */
  targetVisuals: string[]
}

export interface BookmarkRenameParams {
  docId: string
  report?: string | null
  bookmark: string
  newName: string
}

export interface BookmarkReorderParams {
  docId: string
  report?: string | null
  orderedIds: string[]
  groupId?: string | null
}

export interface BookmarkSetOptionsParams {
  docId: string
  report?: string | null
  bookmark: string
  captureData?: boolean | null
  captureDisplay?: boolean | null
  captureCurrentPage?: boolean | null
  targetVisuals?: BookmarkTargetVisualsParam | null
}

export type BookmarkTargetVisualsParam = 'all' | {
  selected: string[]
}

export interface BookmarkUngroupParams {
  docId: string
  report?: string | null
  groupId: string
}

export interface BookmarkUpdateParams {
  docId: string
  report?: string | null
  bookmark: string
  page?: string | null
  selectedVisuals?: string[] | null
  options?: JsonValue
  explorationState?: JsonValue
}

/** Schema summary of a PBIP local data cache (`.pbi/cache.abf`). */
export interface CacheAbfOut {
  /** Path relative to the opened folder. */
  path: string
  size: number
  /** Visible tables in the cache. */
  tableCount: number
  tables: string[]
  /** `true`/`false` when compared with the model definition. */
  matchesDefinition?: boolean | null
  /** `sqlite` or `xml`. */
  metadataFormat?: string | null
  compatibilityLevel?: number | null
}

/** The PBIP local data cache. */
export interface CacheOut {
  /** Entry in the opened folder, e.g. `X.SemanticModel/.pbi/cache.abf`. */
  entry: string
  size: number
  /** Last modification (Power BI Desktop's last refresh), RFC 3339. */
  modified?: string | null
}

export interface CalcItemIn {
  name: string
  expression: string
  ordinal?: number | null
  formatStringDefinition?: string | null
}

/** Calendar options (`model.table.markAsDateTable`, `createDateTable`, `updateDateTable`). */
export interface CalendarOptionsParam {
  calendarType?: string | null
  startMonth?: number | null
}

/** What was called (part of every capability result). */
export interface CallInfo {
  capability: Capability
  /** Provider id. */
  provider: string
  kind: ProviderKind
  /** The model that answered (as reported, else as configured). */
  model?: string | null
  /** `host[:port]` the request went to. */
  endpointHost: string
  /** The endpoint is this machine. */
  local: boolean
  /** What the request contained. */
  exposure: DataExposure
  /** Prompt templates used (`system@1+dax.explain@1`). */
  promptVersion: string
  durationMs: number
  usage: Usage
  finishReason?: string | null
}

/** What a click on an action button asks the caller to do. */
export type CanvasAction = {
  kind: 'back'
} | {
  kind: 'navigate'
  page: string
  displayName: string
} | {
  kind: 'webUrl'
  url: string
} | {
  kind: 'bookmark'
  name: string
  displayName: string
  page?: string | null
  pageDisplayName?: string | null
  /** Parts of the bookmark DashCraft does not apply yet. */
  notApplied?: string[]
} | {
  kind: 'drillthrough'
  page: string
  displayName: string
  report?: string | null
  /** Parts of the source's filter context not kept. */
  notApplied?: string[]
} | {
  kind: 'notAvailable'
  message: string
}

export interface CanvasApplySlicersParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /**
   * The slicer whose pending selection to apply (its Apply button);
   * absent: every slicer of the page ("Apply all slicers").
   */
  visual?: string | null
}

/** Result of `canvas.applyBookmark`. */
export interface CanvasBookmarkOut {
  /** Internal name of the bookmark. */
  bookmark: string
  displayName: string
  /** The bookmark shows another page than `page` (`rendered.page`). */
  navigated: boolean
  /**
   * Pages whose slicer or cross-filter state the bookmark changed
   * (internal names).
   */
  changedPages: string[]
  /**
   * Parts of the bookmark DashCraft does not apply yet (Top N filter
   * changes, focus mode, matrix expansion, cross-highlights,
   * formatting, …).
   */
  notApplied: string[]
  /** The page the bookmark shows (else `page`), rendered. */
  rendered: CanvasPageOut
}

export interface CanvasBookmarkParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /**
   * Bookmark: internal name, else display name (case-insensitive); see
   * `report.bookmarks`.
   */
  bookmark: string
  /**
   * The page shown now, rendered when the bookmark does not change the
   * page (internal name, display name, 1-based index or a unique part).
   * Default: the active page.
   */
  page?: string | null
}

/** Result of a state change. */
export interface CanvasChangeOut {
  /** The interaction or view state changed. */
  changed: boolean
  /**
   * The re-rendered page (also when unchanged, unless
   * `renderUnchanged` is `false`).
   */
  page: CanvasPageOut | null
  /** What a clicked button asks the caller to do. */
  action?: CanvasAction | null
  /** Currently selected data points across visuals after the click. */
  selectedPoints?: SelectedPointOut[]
}

export interface CanvasClearParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /**
   * A slicer (clears its selection) or the cross-filter source; absent:
   * clears the cross-filter and closes the dropdowns.
   */
  visual?: string | null
}

export interface CanvasClickParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /**
   * A hit id from the last render (`hitRegions[].id`); `null` clicks the
   * empty canvas (clears the cross-filter, closes dropdowns).
   */
  hitId?: string | null
  /** Ctrl (⌘) held: add to / remove from the selection. */
  ctrl?: boolean
  /** Alias for `ctrl` (`Ctrl+Click` / `Cmd+Click` multi-point additive selection). */
  additive?: boolean
  shift?: boolean
  /**
   * When `true`, plain clicks on action buttons select them for editing; only `Ctrl+Click`
   * executes the button action (matching Power BI Desktop edit mode).
   */
  editMode?: boolean
  /** Return the page even when nothing changed (default `true`). */
  renderUnchanged?: boolean
}

export interface CanvasClosePopupsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** Return the page even when nothing changed (default `true`). */
  renderUnchanged?: boolean
}

export interface CanvasDrillParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report (default: the first). */
  report?: string | null
  /** Page (default: the active page). */
  page?: string | null
  /** Visual: internal name or title (default: the visual of `hitId`). */
  visual?: string | null
  action: DrillActionParam
  /** A data point hit id from the last render (required for `down`). */
  hitId?: string | null
}

/** Result of `canvas.drillthrough`. */
export interface CanvasDrillthroughOut {
  /** Internal name of the drillthrough page. */
  page: string
  displayName: string
  /** The report of the drillthrough page, when it is another report. */
  report?: string | null
  /** Parts of the source's filter context not kept (Top N filters, …). */
  notApplied: string[]
  /** The drillthrough page, filtered and rendered. */
  rendered: CanvasPageOut
}

export interface CanvasDrillthroughParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** The source page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /**
   * A data point hit id from the last render of the source page.
   * Default: the page's selected data points.
   */
  hitId?: string | null
  /** The drillthrough page (see `canvas.drillthroughTargets`). */
  target: string
  /**
   * The report of the drillthrough page, for a cross-report
   * drillthrough (`report` of the target). Default: the source's report.
   */
  targetReport?: string | null
}

export interface CanvasFocusParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual to show in focus mode; absent: back to the report. */
  visual?: string | null
  /**
   * Also show the visual's data as a table below it ("Show as a
   * table").
   */
  showAsTable?: boolean
}

export interface CanvasHitParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** A hit id from the last render. */
  hitId: string
}

/** Interactive geometry of a slicer, table or matrix. */
export interface CanvasInteractionOut {
  visual: string
  /** `slicer`, `table` or `matrix`. */
  kind: string
  scroll: ScrollOut | null
  /** Slicers: `dropdown`, `list`, `tile`, `range` or `relative`. */
  slicerMode: string | null
  /** Slicer header band. */
  header: RectOut | null
  /** Collapsed dropdown box. */
  dropdown: RectOut | null
  /** The open dropdown popup (in the overlay), `null` when closed. */
  popup: RectOut | null
  /** Search box, when the slicer has one. */
  search: RectOut | null
  dropdownOpen: boolean
  searchText: string
  /** The slicer shows a selection (not "All"; pending or applied). */
  hasSelection: boolean
  /**
   * The slicer has a selection that is not applied yet
   * (`canvas.applySlicers` applies it).
   */
  pending: boolean
  /**
   * The report adds an Apply button to each slicer (query reduction):
   * selections stay pending until applied.
   */
  applyButton: boolean
  /** Range slicers: value boxes, slider and bounds. */
  range?: RangeOut | null
  /** Relative date / time slicers: controls and setting. */
  relative?: RelativeOut | null
}

/** A rendered page of the interactive canvas. */
export interface CanvasPageOut {
  docId: string
  /** Report name. */
  report: string
  /** Page internal name. */
  page: string
  pageDisplayName: string
  /** Render number of this page (increasing): drop older responses. */
  generation: number
  /**
   * The semantic document revision the report, the page and its data
   * were read at (one revision, even while edits commit).
   */
  documentRevision: number
  /**
   * The page as a standalone SVG document (deterministic; `data-hit`
   * attributes on interactive groups).
   */
  svg: string
  /**
   * Open slicer dropdown popups, drawn above the page; `null` when none
   * is open.
   */
  overlaySvg: string | null
  width: number
  height: number
  /** Hit regions in paint order (hit-test from the end). */
  hitRegions: HitRegionOut[]
  /** Hit regions of the overlay (above every page region). */
  overlayHitRegions: HitRegionOut[]
  /** Every visual of the page (hidden ones included), in page order. */
  visuals: CanvasVisualOut[]
  interactions: CanvasInteractionOut[]
  /** Slicer selections and the cross-filter. */
  selections: SelectionOut[]
  /**
   * Report + page filters + selections as a filter spec (what cards are
   * evaluated in, ignoring per-visual interactions).
   */
  effectiveFilters: FilterSpecOut
  /** The state equals the report's saved state. */
  isDefault: boolean
  /** Unreadable saved slicer selections. */
  warnings: string[]
  /** Query + render wall time. */
  durationMs: number
  /** The visual in focus mode (`canvas.focus`). */
  focus?: FocusOut | null
  /** The spotlighted visual (`canvas.setSpotlight`, bookmarks). */
  spotlight?: string | null
  /** Whether visual queries are paused on this report (`Optimize → Pause visuals`). */
  paused: boolean
  /** Active optimization preset (`interactivity`, `queryReduction`, `customize`). */
  optimizationPreset: string
}

/** The page of a canvas command. */
export interface CanvasPageParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report (default: the first). */
  report?: string | null
  /** Page (default: the active page). */
  page?: string | null
}

export interface CanvasRenderParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** Fit the page into this viewport (kept for later renders). */
  viewport?: ViewportParam | null
}

export interface CanvasScrollParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The table, matrix or slicer to scroll. */
  visual: string
  /** Horizontal delta in page units. */
  dx?: number
  /** Vertical delta in page units (positive scrolls down). */
  dy?: number
  /** Return the page even when nothing changed (default `true`). */
  renderUnchanged?: boolean
}

export interface CanvasSearchParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The slicer. */
  visual: string
  /** Search text (at most 256 characters; empty clears it). */
  text: string
}

export interface CanvasSetPausedOut {
  paused: boolean
}

export interface CanvasSetPausedParams {
  docId: string
  report?: string | null
  paused: boolean
}

export interface CanvasSetRangeParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The slicer's visual name… */
  visual?: string | null
  /** …or its field (display name, column, `Table[Column]`). */
  field?: string | null
  /**
   * Lower bound (inclusive): a number, or for dates `YYYY-MM-DD` or an
   * OADate day number. Absent: open.
   */
  low?: RangeBound | null
  /**
   * Upper bound (inclusive; a date includes the whole day). Absent:
   * open. Both absent clear the slicer.
   */
  high?: RangeBound | null
}

export interface CanvasSetRelativeDateParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The slicer's visual name… */
  visual?: string | null
  /** …or its field (display name, column, `Table[Column]`). */
  field?: string | null
  /** `last`, `next` or `this`; absent clears the slicer. */
  anchor?: RelativeAnchorArg | null
  /** Number of periods (not for `this`). Default 1. */
  duration?: number
  /**
   * `minutes`, `hours`, `days`, `weeks`, `calendarWeeks`, `months`,
   * `calendarMonths`, `years` or `calendarYears`. Default `days`.
   */
  period?: RelativePeriodArg
  /**
   * Count today as one of the days (non-calendar date periods). Default
   * `true`.
   */
  includeToday?: boolean
}

export interface CanvasSetSlicerParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The slicer's visual name… */
  visual?: string | null
  /** …or its field (display name, column, `Table[Column]`). */
  field?: string | null
  /**
   * Values to select (`null` = BLANK); empty without `invert` selects
   * all.
   */
  values?: JsonValue[]
  /** Select everything except `values`. */
  invert?: boolean
}

export interface CanvasSortVisualParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name. */
  visual: string
  /**
   * Field to sort by: `queryRef`, display name or `Table[Column]`;
   * absent: `direction` applies to the current sort, or (without
   * `direction`) the saved sort returns.
   */
  field?: string | null
  /** Default: descending for values, ascending for categories. */
  direction?: SortOrder | null
}

export interface CanvasStateOut {
  /** Slicer selections and selected data points (`InteractionState`). */
  interaction: JsonValue
  /** Scroll, expansion and dropdown state per visual (`PageViewState`). */
  view: JsonValue
  /** The interaction state equals the report's saved state. */
  isDefault: boolean
}

/** Result of `canvas.tooltipPage`. */
export interface CanvasTooltipPageOut {
  /**
   * The rendered report-page tooltip; absent when the visual shows none
   * for this hit.
   */
  tooltip?: TooltipPageOut | null
}

/** One visual of a rendered page. */
export interface CanvasVisualOut {
  /** Internal name, the `visual` part of hit ids. */
  name: string
  visualType: string
  /** Title text, else the automatic title, else the visual type. */
  title: string | null
  /** Container rectangle (`null` for hidden visuals). */
  rect: RectOut | null
  hidden: boolean
  /** Query error (`⚠ field: message`). */
  error: string | null
  /** Hover text: the error with its DAX, or a button's tooltip. */
  tooltip: string | null
  /** Filters and interactions not applied (or only approximately). */
  warnings: string[]
  /** The data was cut at the query limits. */
  truncated: boolean
  /** A button whose click does something (`canvas.click` returns it). */
  hasAction: boolean
  /**
   * Drill levels and options (`canvas.drill`); absent when the visual
   * has fewer than two levels to drill on.
   */
  drill?: DrillOut | null
  /**
   * The fields the visual can be sorted by and its current sort
   * (`canvas.sortVisual`); absent for visuals that do not sort.
   */
  sort?: VisualSortOut | null
  /** Query wall time in microseconds (Performance Analyzer). */
  queryMicros: number
  /** Render wall time in microseconds (Performance Analyzer). */
  renderMicros: number
  /** Whether the visual header toolbar should be shown on hover (`visualHeader.show`, default `true`). */
  showHeader: boolean
  /** Human-readable summaries of active filters affecting this visual (for the visual header filter icon). */
  activeFilters?: string[]
  /** Small Multiples pagination/scroll info when the visual has a `Rows` facet field. */
  smallMultiples?: SmallMultiplesPaginationOut | null
}

export interface CanvasVisualParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name; absent: ends the mode. */
  visual?: string | null
}

/** An AI capability. The id (`dax.explain`, …) is stable. */
export type Capability = 'dax.explain' | 'dax.generate' | 'm.generate' | 'report.lint' | 'chart.suggest'

/** Description of a capability (`ai.status`). */
export interface CapabilityInfo {
  id: Capability
  title: string
  /** Exposure class of a request without sample rows. */
  exposure: DataExposure
  /** The most a request may expose. */
  maxExposure: DataExposure
  /** Implemented in this version. */
  implemented: boolean
  /** The registry command that runs it, when implemented. */
  command?: string | null
}

/** Limits of one capability (unset fields take the defaults). */
export interface CapabilityLimits {
  /** Most tokens the model may answer (default 2000, at most 32768). */
  maxTokens?: number | null
  /** Sampling temperature, 0–2 (default 0.2). */
  temperature?: number | null
  /** Request timeout in seconds, 1–600 (default 120). */
  timeoutSecs?: number | null
  /** Largest prompt in characters (default 60000, at most 1000000). */
  maxInputChars?: number | null
}

/** One end of a relationship. */
export type CardinalityParam = 'one' | 'many'

/** What a command is about; groups the catalog. */
export type Category = 'meta' | 'workspace' | 'inspect' | 'lint' | 'data' | 'dax' | 'm' | 'tmdl' | 'render' | 'canvas' | 'export' | 'convert' | 'transform' | 'edit' | 'ai' | 'net'

export interface CellLoadErrorOut {
  rowIndex: number
  column: string
  reason: string
  message: string
}

/** One chat message. */
export interface ChatMessage {
  role: Role
  content: string
}

export interface ClipboardCopyOut {
  /** Names of all copied visuals (groups expand to include their members). */
  visuals: string[]
  /** Structured clipboard payload (`dashcraft.visuals` v1). */
  payload: ClipboardPayload
}

export interface ClipboardCutOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** Names of all cut visuals (groups expand to include their members). */
  visuals: string[]
  /** Structured clipboard payload (`dashcraft.visuals` v1). */
  payload: ClipboardPayload
}

export interface ClipboardPasteOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** Names assigned to the newly pasted visuals, in order. */
  visuals: string[]
  /** Field reference warnings against the target semantic model, if any. */
  warnings?: string[]
}

/** Structured clipboard payload for copied or cut report visuals. */
export interface ClipboardPayload {
  /** Always [`CLIPBOARD_FORMAT`] (`"dashcraft.visuals"`). */
  format: string
  /** Schema version ([`CLIPBOARD_VERSION`], currently `1`). */
  version: number
  /** Document id (`d1`, …) the visuals were copied from. */
  sourceDocId: string
  /** Report display name the visuals were copied from. */
  sourceReport: string
  /** Internal page name the visuals were copied from. */
  sourcePage: string
  /** Number of consecutive pastes performed on the same source page. */
  pasteCount: number
  /** Copied visuals (in page order; groups include all nested members). */
  visuals: JsonValue[]
  /**
   * Internal `visualInteractions` whose `source` and `target` are both in
   * `visuals`.
   */
  interactions: VisualInteractionSchema[]
  /**
   * Optional raw `LegacyVisualContainerJson` entries when copied from a
   * PBIR-Legacy / PBIX / PBIT layout, for legacy-to-legacy fidelity.
   */
  legacyContainers?: JsonValue[] | null
}

export interface CloseAndApplyTableErrorOut {
  table: string
  message: string
}

/** Result of `model.column.create`. */
export interface ColumnCreateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  columnId: number
  table: string
  name: string
  /** `string`, `int64`, `double`, `decimal`, `dateTime` or `boolean`. */
  dataType: string
  /**
   * Whether the data type was inferred from the values (no `dataType`
   * given).
   */
  dataTypeInferred: boolean
}

export interface ColumnExampleParam {
  rowIndex: number
  expected: string
}

/** An applied column filter. */
export interface ColumnFilterOut {
  table: string
  column: string
  /** Values (`null` = BLANK). */
  values: JsonValue[]
  /** `NOT IN` instead of `IN`. */
  exclude: boolean
}

/** `table[column] IN values` (or `NOT IN` with `exclude`). Parameter form. */
export interface ColumnFilterParam {
  /** Table name (case-insensitive). */
  table: string
  /** Column name (case-insensitive). */
  column: string
  /**
   * Values: strings, numbers, booleans or `null` (BLANK); converted to
   * the column type (`"42"` matches an integer column, ISO text a date).
   */
  values: JsonValue[]
  /** Keep the rows whose value is *not* in `values`. */
  exclude?: boolean
}

export interface ColumnOut {
  name: string
  /** `string`, `int64`, `double`, `decimal`, `dateTime`, `boolean`, … */
  dataType: string
  /** `data`, `calculated`, `calculatedTableColumn` or `rowNumber`. */
  kind: string
  isHidden: boolean
  isKey: boolean
  description?: string | null
  sourceColumn?: string | null
  /** DAX of a calculated column (omitted with `--no-expressions`). */
  expression?: string | null
  formatString?: string | null
  summarizeBy?: string | null
  sortByColumn?: string | null
  displayFolder?: string | null
  dataCategory?: string | null
}

/** A column named by table and column (case-insensitive). */
export interface ColumnParam {
  table: string
  column: string
}

export interface ColumnParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  /** Column name (case-insensitive). */
  column: string
}

export interface ColumnRefOut {
  table: string
  column: string
}

/** A recomputed calculated column. */
export interface ColumnRefreshOut {
  name: string
  durationMs: number
  status: StatusOut
}

export interface ColumnStatsOut {
  /** Table name (model spelling). */
  table: string
  /** Column name (model spelling). */
  column: string
  dataType?: string | null
  rows: number
  /** Non-blank values. */
  count: number
  blanks: number
  /** Distinct non-blank values (text compared case-insensitively). */
  distinct: number
  /** Smallest non-blank value (`null` if none). */
  min: JsonValue
  max: JsonValue
  minFormatted: string
  maxFormatted: string
}

/** Result of `model.column.update`. */
export interface ColumnUpdateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  columnId: number
  table: string
  name: string
  /**
   * The data type after the edit: `string`, `int64`, `double`,
   * `decimal`, `dateTime` or `boolean`.
   */
  dataType: string
  /**
   * Whether the data type was inferred from the values of the new
   * expression (no `dataType` given).
   */
  dataTypeInferred: boolean
  /**
   * The column and what depends on it, recomputed over the loaded data,
   * in order (absent when none); a failed one has no values until an
   * edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
}

/**
 * Serializable description of a command (`commands.list`,
 * `commands.describe`, `dashcraft commands --json`).
 */
export interface CommandInfo {
  /** Stable dotted id (`doc.open`); the JSON-RPC method name. */
  id: string
  title: string
  /** One line: what it does and returns. */
  summary: string
  category: Category
  /**
   * Changes the in-memory state of an open document (ordered per
   * document).
   */
  mutatesDocument: boolean
  /** Reports progress and can take a while. */
  longRunning: boolean
  /** Offered to AI agents (MCP) by default. */
  agentSafe: boolean
  /** Writes files (checked by the path policy). */
  writesFiles: boolean
  /** Version that added it. */
  since: string
  examples: ExampleInfo[]
  /** JSON Schema of the parameters (with `schemas`). */
  paramsSchema?: JsonValue
  /** JSON Schema of the result (with `schemas`). */
  outputSchema?: JsonValue
}

export interface CommandsBatchOut {
  /** Every step ran and succeeded. */
  ok: boolean
  /** One entry per step that ran, in order. */
  results: BatchStepResult[]
}

export interface CommandsBatchParams {
  /** Steps, run in order on the same workspace. */
  steps: BatchStep[]
  /**
   * Stop at the first failing step (default `true`). Batches are not
   * atomic: earlier steps stay applied.
   */
  stopOnError?: boolean
}

export interface CommandsDescribeParams {
  /** Command id, e.g. `doc.open`. */
  id: string
}

export interface CommandsListOut {
  count: number
  commands: CommandInfo[]
}

export interface CommandsListParams {
  /** Include each command's parameter and result JSON Schemas. */
  schemas?: boolean
  /** Only this category. */
  category?: Category | null
  /** Only the commands offered to agents. */
  agentSafe?: boolean
}

/** Parquet compression. */
export type CompressionParam = 'zstd' | 'snappy' | 'none'

export interface ConditionalClauseParam {
  column: string
  operator: string
  value: string
  valueIsColumn?: boolean
  output: string
  outputIsColumn?: boolean
}

export type ConditionalModeParam = 'gradient' | 'rules' | 'fieldValue' | 'dataBars' | 'icons' | 'webUrl' | 'textExpression'

export interface ConditionalRuleCaseParam {
  operator: string
  value: JsonValue
  color?: string | null
  icon?: string | null
}

export interface ConnectorMemberOut {
  name: string
  shared: boolean
  dataSourceKind?: string | null
  publish?: string | null
}

export interface ConnectorOut {
  files: string[]
  signed: boolean
  sources: ConnectorSourceOut[]
}

export interface ConnectorSourceOut {
  path: string
  section?: string | null
  members: ConnectorMemberOut[]
  error?: string | null
}

/**
 * A recorded permission to send one capability's data of an exposure class
 * to one provider endpoint.
 */
export interface Consent {
  /** Provider id. */
  provider: string
  /**
   * `host[:port]` the consent was granted for; a changed endpoint needs
   * a new consent.
   */
  endpointHost: string
  capability: Capability
  /** The most the provider may receive for this capability. */
  exposure: DataExposure
  /** The endpoint is this machine (data does not leave it). */
  local: boolean
  /** When it was granted (RFC 3339, UTC). */
  grantedAt: string
  /** Who granted it (`cli`, `app`, `rpc`). */
  grantedBy?: string | null
}

/** The consent a request needs and whether it is recorded. */
export interface ConsentCheck {
  granted: boolean
  provider: string
  endpointHost: string
  capability: Capability
  exposure: DataExposure
  /** The endpoint is this machine. */
  local: boolean
  /** The recorded consent that covers it. */
  consent?: Consent | null
}

export interface ConsentGrantOut {
  consent: Consent
  /** What was allowed, for people. */
  note: string
  settingsPath?: string | null
}

export interface ConsentGrantParams {
  /** Provider id. */
  provider: string
  capability: Capability
  /** The most that may be sent (default `metadata`; `full` is refused). */
  exposure?: DataExposure
}

export interface ConsentRevokeOut {
  /** Consents removed. */
  removed: number
  /** Consents left. */
  consents: Consent[]
}

export interface ConsentRevokeParams {
  /** Provider id. */
  provider: string
  /** Only this capability (default: all of the provider's consents). */
  capability?: Capability | null
}

/** What a data point's context menu offers. */
export interface ContextMenuOut {
  /** The visual (a data table's source visual). */
  visual: string
  /** "Copy value": the value under the pointer. */
  copyValue?: string | null
  /**
   * "Copy selection": the point's fields and values as tab-separated
   * header and value rows.
   */
  copySelection?: string | null
}

export type ControlKindOut = {
  kind: 'color'
} | {
  kind: 'enum'
  options: EnumOptionOut[]
} | {
  kind: 'font'
} | {
  kind: 'slider'
  min: number
  max: number
  step: number
} | {
  kind: 'image'
} | {
  kind: 'toggle'
} | {
  kind: 'number'
} | {
  kind: 'text'
} | {
  kind: 'fxColor'
} | {
  kind: 'fxText'
} | {
  kind: 'fxIcon'
} | {
  kind: 'fxUrl'
}

export interface ConvertPbipOut {
  outDir: string
  /** Files written, relative to `outDir`. */
  files: string[]
  bytes: number
}

export interface ConvertPbipParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Output folder (created if missing; must be empty unless
   * `overwrite`).
   */
  outDir: string
  /**
   * Write into a non-empty folder (files with the same paths are
   * replaced).
   */
  overwrite?: boolean
}

export interface ConvertPbitOut {
  outPath: string
  /** The report written. */
  report: string
  /** Reports left out (a PBIT holds one). */
  omittedReports: string[]
  bytes: number
}

export interface ConvertPbitParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Output `.pbit` file. */
  outPath: string
  /**
   * The report to include (a PBIT holds one; exact name, default the
   * first).
   */
  report?: string | null
  /** Replace an existing file. */
  overwrite?: boolean
}

export interface CopyVisualsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** Names of the visuals (or visual groups) to copy. */
  visuals: string[]
}

/** Totals over `model`, `extraModels` and `reports`. */
export interface Counts {
  tables: number
  columns: number
  calculatedColumns: number
  calculatedTables: number
  measures: number
  relationships: number
  expressions: number
  parameters: number
  reports: number
  pages: number
  visuals: number
  /** Report-, page- and visual-level filters. */
  filters: number
  errors: number
  warnings: number
  infos: number
}

export interface CreateColumnParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The column's table. */
  table: string
  /** The column name: not a column or measure of `table`. */
  name: string
  /** The DAX expression, evaluated per row of `table`. */
  expression: string
  /**
   * The data type; inferred from the values when omitted (after the
   * automatic first load; required when the table has no rows loaded or
   * every value is blank).
   */
  dataType?: DataTypeParam | null
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
}

export interface CreateHierarchyParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The hierarchy's table. */
  table: string
  /** The hierarchy name: not a column, measure or hierarchy of `table`. */
  name: string
  /** The levels, top level first: different columns of `table`. */
  levels: LevelParam[]
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
}

export interface CreateMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The measure's home table. */
  table: string
  /** The measure name: unique across the model and not a column of `table`. */
  name: string
  /** The DAX expression. */
  expression: string
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
}

export interface CreateRelationshipParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The from column (TOM `fromColumn`, usually the many side). */
  from: ColumnParam
  /** The to column (TOM `toColumn`, usually the one side). */
  to: ColumnParam
  /** Default `many`. */
  fromCardinality?: CardinalityParam | null
  /** Default `one`. */
  toCardinality?: CardinalityParam | null
  /** Default `oneDirection`. */
  crossFilteringBehavior?: CrossFilterParam | null
  /** Default `true`. Two tables have at most one active relationship. */
  isActive?: boolean | null
  /**
   * Unique among relationships; a new GUID by default, as Power BI
   * Desktop names them.
   */
  name?: string | null
}

export interface CreateTableParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The table name: not used by another table. */
  name: string
  /** The DAX table expression; its result's columns become the table's. */
  expression: string
  description?: string | null
  isHidden?: boolean
}

/**
 * A column of a table created or changed by `model.table.create` or
 * `model.table.update`.
 */
export interface CreatedTableColumnOut {
  columnId: number
  name: string
  /** `string`, `int64`, `double`, `decimal`, `dateTime` or `boolean`. */
  dataType: string
  /**
   * Where the values come from: in a calculated table's expression
   * result, as Power BI Desktop writes it, `Web Sessions[Device]` (the
   * table unquoted) or `[Total]`; the query's column for a data column;
   * empty for a calculated column.
   */
  sourceColumn: string
}

/** Which way filters cross a relationship. */
export type CrossFilterParam = 'oneDirection' | 'bothDirections'

/** CSV reading options. */
export interface CsvParams {
  /** Field delimiter, one ASCII character (default `,`). */
  delimiter?: string | null
  /** The first record holds column names (default `true`). */
  hasHeader?: boolean | null
  /**
   * Encoding: WHATWG label (`utf-8`, `windows-1252`, …) or code page
   * (`65001`, `1252`). Default: BOM, else UTF-8, else Windows-1252.
   */
  encoding?: string | null
}

export interface CustomVisualOut {
  name?: string | null
  displayName?: string | null
  guid?: string | null
  version?: string | null
  description?: string | null
  author?: string | null
  apiVersion?: string | null
  supportUrl?: string | null
  dataRoles: VisualDataRoleOut[]
  objects: string[]
  privileges: string[]
  scriptBytes: number
}

export interface DataAddDerivedColumnParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  /** New column name (unique in the table). */
  name: string
  kind: DerivedKindParam
}

/**
 * What kind of data a request contains. Ordered: a consent for a class
 * covers the classes below it.
 */
export type DataExposure = 'metadata' | 'sample' | 'full'

/** A named bucket of values in a list data group. */
export interface DataGroupBucketParam {
  name: string
  values: string[]
}

/** Data group specification (`model.dataGroup.create`, `model.dataGroup.update`). */
export type DataGroupSpecParam = {
  kind: 'list'
  groups: DataGroupBucketParam[]
  otherLabel?: string | null
} | {
  kind: 'bins'
  binSize: number
  binCount?: number | null
  unit?: string | null
}

export interface DataLoadCsvParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  /** The CSV file. */
  path: string
  options?: CsvParams
}

export interface DataPageOut {
  /** Table name (model spelling). */
  table: string
  offset: number
  /** Rows passing the filter. */
  totalRows: number
  columns: ResultColumnOut[]
  /**
   * Row-major cells: raw values (numbers, strings, booleans, ISO dates,
   * `null` for BLANK) or formatted text.
   */
  rows: JsonValue[][]
}

export interface DataPageParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  /** First row (0-based, after sorting and filtering). */
  offset?: number
  /** Rows to return (default 100, at most 5000). */
  limit?: number
  sort?: SortParam | null
  /**
   * SQL boolean expression over the table's columns, e.g.
   * `"Status" = 'Completed'` (quote names with spaces).
   */
  filter?: string | null
  /**
   * Cells as text formatted with each column's format string instead of
   * raw values.
   */
  formatted?: boolean
  /**
   * With `formatted`, BLANK cells are `null` instead of `""` (tells an
   * empty text from BLANK).
   */
  blankAsNull?: boolean
}

export interface DataRefreshParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Tables to refresh (what depends on them is recomputed too). Default:
   * every table.
   */
  tables?: string[] | null
  /** Data source (default: the one given to `doc.open`). */
  source?: SourceParam | null
  /** Triple refresh mode: `schemaAndData`, `schemaOnly`, or `dataOnly`. */
  mode?: RefreshModeParam | null
}

/** Data status of one table. */
export interface DataTableOut {
  name: string
  /** `regular`, `calculatedTable`, `calculationGroup`, `remote`. */
  kind: string
  hidden: boolean
  rows: number
  /** Columns stored (data, calculated and derived). */
  columns: number
  loaded: boolean
  /**
   * `data.loadCsv` can replace its data (every table of a PBIX; tables
   * other than calculated tables otherwise).
   */
  canLoadCsv: boolean
  /** Result of the last refresh or CSV load of this table. */
  lastRefresh?: TableRefreshOut | null
}

export interface DataTablesOut {
  tables: DataTableOut[]
  /** Session derived columns. */
  derived: DerivedColumnOut[]
  cache?: CacheOut | null
  /** Data generation. */
  generation: number
}

/** A column data type. */
export type DataTypeParam = 'string' | 'int64' | 'double' | 'decimal' | 'dateTime' | 'boolean'

export interface DataflowEntityOut {
  name: string
  entityType?: string | null
  attributes: number
  partitions: DataflowPartitionOut[]
}

export interface DataflowPartitionOut {
  name: string
  /** Secret parameters masked. */
  location?: string | null
  refreshTime?: string | null
}

export interface DatasetReferenceOut {
  /** `byPath`, `byConnection` (remote), `embedded` (PBIX/PBIT) or `none`. */
  kind: string
  /** `byPath`: model folder relative to the report folder. */
  path?: string | null
  /** `byConnection`: connection string (secrets masked). */
  connectionString?: string | null
  modelId?: string | null
  databaseName?: string | null
}

/** Letter case `dax.format` gives keywords or function names. */
export type DaxCasing = 'upper' | 'lower' | 'keep'

/** How a DAX text was checked. */
export type DaxCheckedKind = 'expression' | 'query'

export interface DaxCompleteOut {
  /** The document revision whose model was used (with `docId`). */
  documentRevision?: number | null
  /**
   * Start of the text a chosen item replaces (the name being typed; the
   * cursor when nothing is typed yet).
   */
  start: TextPositionOut
  /** End (exclusive) of the replaced text. */
  end: TextPositionOut
  /** The typed text the items match (`Tot` in `[Tot`). */
  prefix: string
  /**
   * Best match first: the same name, then names that start with the
   * prefix, then a word that does, then names that contain it. Empty
   * inside a comment, string or number, and after `VAR`.
   */
  items: DaxCompletionItemOut[]
  /** More items matched than `maxItems`. */
  incomplete: boolean
}

export interface DaxCompleteParams {
  /**
   * Suggest the tables, columns and measures of this document's model and
   * its report-level measures (`d1`, …). Without it only functions,
   * keywords, variables and the query's own definitions are suggested.
   */
  docId?: string | null
  /** The DAX text. */
  text: string
  /** The cursor. */
  position: TextPositionIn
  /** Most items returned, best first (default 100, at most 1000). */
  maxItems?: number
}

/** One suggestion. */
export interface DaxCompletionItemOut {
  /**
   * What a list shows: `SUM`, `Sales`, `'Product Category'[Category]`,
   * `[Total Sales]`, a variable, `ORDER BY`.
   */
  label: string
  kind: DaxCompletionKind
  /**
   * The text that replaces `start`..`end`: `SUM(`, `PI()`, `SUM` when a
   * `(` already follows, the label for anything else.
   */
  insertText: string
  /**
   * `SUM(column) → number`, `column (string)`, `measure`, `table`,
   * `variable`, `parameter` (of a user-defined function), `keyword`,
   * `user-defined function`.
   */
  detail: string
  /** The home table of a column or measure. */
  table?: string | null
  /** A function's or keyword's description, or the model description. */
  description?: string | null
}

/** What a completion item inserts. */
export type DaxCompletionKind = 'function' | 'table' | 'column' | 'measure' | 'variable' | 'keyword' | 'userFunction'

/** One problem in the text. */
export interface DaxDiagnosticOut {
  /** `error` or `warning` (a function DashCraft cannot evaluate yet). */
  severity: string
  /**
   * `syntax`, `unknownTable`, `unknownColumn`, `unknownMeasure`,
   * `argumentCount` or `unsupportedFunction`.
   */
  code: string
  message: string
  /** Start of the text the problem covers. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** A "did you mean …" correction. */
  suggestion?: string | null
}

export interface DaxDiagnosticsOut {
  /** The document revision whose model names were used (with `docId`). */
  documentRevision?: number | null
  /** How the text was checked. */
  kind: DaxCheckedKind
  /** No errors (warnings allowed). */
  ok: boolean
  /** In source order, at most 1000. */
  diagnostics: DaxDiagnosticOut[]
}

export interface DaxDiagnosticsParams {
  /**
   * Check names against this document's model and report-level measures
   * (`d1`, …). Without it only syntax and functions are checked.
   */
  docId?: string | null
  /** The DAX text. */
  text: string
  /** `auto` (default), `expression` or `query`. */
  kind?: DaxTextKind
}

export interface DaxFormatOut {
  /** How the text was parsed. */
  kind: DaxCheckedKind
  /**
   * The text parses (else `text` is the input unchanged and `diagnostic`
   * says why).
   */
  ok: boolean
  /** The formatted text: `\n` line breaks, no trailing line break. */
  text: string
  /** `text` differs from the input. */
  changed: boolean
  /** The syntax error when `ok` is false. */
  diagnostic?: DaxDiagnosticOut | null
}

export interface DaxFormatParams {
  /** The DAX text. */
  text: string
  /** `auto` (default), `expression` or `query`. */
  kind?: DaxTextKind
  /**
   * Preferred maximum line length in characters (default 80, at most
   * 10000). Only a single long token, comment or unbreakable run makes a
   * line longer.
   */
  maxWidth?: number
  /**
   * Spaces per indentation level (default 4, at most 16), or the width a
   * tab counts for with `useTabs`.
   */
  indentWidth?: number
  /** Indent with tabs instead of spaces. */
  useTabs?: boolean
  /**
   * Case of keywords (`VAR`, `RETURN`, `IN`, `TRUE`, `EVALUATE`, `DESC`,
   * parameter types, …): `upper` (default), `lower` or `keep`.
   */
  keywordCase?: DaxCasing
  /**
   * Case of built-in function names: `upper` (default), `lower` or
   * `keep`. User-defined functions, tables, columns, measures and
   * variables always keep their spelling.
   */
  functionCase?: DaxCasing
}

/** The name under the cursor. */
export interface DaxHoverInfo {
  kind: DaxHoverKind
  /**
   * The name as DAX: `SUM`, `Sales`, `'Product Category'[Category]`,
   * `[Total Sales]`, a variable, `VAR`.
   */
  name: string
  /** The home table of a column or measure. */
  table?: string | null
  /** Start of the hovered name in the text. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** Everything below as Markdown (code in `dax` fences). */
  markdown: string
  /** A function's signature, `SUM(column)`. */
  signature?: string | null
  /** A function's return type. */
  returns?: string | null
  /** A function's or keyword's description, or the model description. */
  description?: string | null
  /** For a function: whether DashCraft can evaluate it. */
  supported?: boolean | null
  /** A column's data type (`string`, `int64`, `dateTime`, …). */
  dataType?: string | null
  /** The DAX of a measure, calculated column or variable. */
  expression?: string | null
  formatString?: string | null
  hidden?: boolean
  /** A table's column count. */
  columnCount?: number | null
  /** A table's measure count. */
  measureCount?: number | null
}

/** What a hover describes. */
export type DaxHoverKind = 'function' | 'table' | 'column' | 'measure' | 'variable' | 'keyword' | 'userFunction'

export interface DaxHoverOut {
  /** The document revision whose model was used (with `docId`). */
  documentRevision?: number | null
  /** Absent when there is nothing to describe at the cursor. */
  hover?: DaxHoverInfo | null
}

export interface DaxHoverParams {
  /**
   * Describe tables, columns and measures of this document's model and
   * report-level measures (`d1`, …). Without it only functions,
   * keywords, variables and the query's own definitions are described.
   */
  docId?: string | null
  /** The DAX text. */
  text: string
  /** The cursor. */
  position: TextPositionIn
}

/** One parameter of a signature. */
export interface DaxParameterOut {
  name: string
  /** May be left out. */
  optional: boolean
  /** Part of a group that may repeat. */
  repeating: boolean
  /**
   * Start of the name in `signature` (the signature is ASCII, so bytes,
   * characters and UTF-16 units agree).
   */
  labelStart: number
  /** End of the name in `signature` (exclusive). */
  labelEnd: number
}

export interface DaxQueryOut {
  /** Semantic document revision captured with the query engine snapshot. */
  documentRevision: number
  /** One table per `EVALUATE`. */
  tables: DaxTableOut[]
  durationMs: number
}

export interface DaxQueryParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** A DAX query: `EVALUATE …`, with `DEFINE` / `ORDER BY`. */
  query: string
  /** Rows returned per result table (default 1000, at most 5000). */
  maxRows?: number
  /** Outer filter context (`table[column] IN values`, combined with AND). */
  filters?: ColumnFilterParam[]
  /** Cells as formatted text instead of raw values. */
  formatted?: boolean
  /** With `formatted`, BLANK cells are `null` instead of `""`. */
  blankAsNull?: boolean
}

/** A span of the text. */
export interface DaxRangeOut {
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
}

/** One occurrence of the symbol. */
export interface DaxReferenceOut {
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** The text declares the symbol here. */
  declaration?: boolean
}

export interface DaxReferencesOut {
  /** The document revision whose model was used (with `docId`). */
  documentRevision?: number | null
  /**
   * Absent when the cursor is not on a name (a keyword, literal,
   * comment or operator).
   */
  symbol?: DaxSymbolOut | null
  /**
   * Where the text declares the symbol (a `VAR`, a function parameter,
   * a query `DEFINE`); absent for model objects and DAX functions.
   */
  definition?: DaxRangeOut | null
  /** Every occurrence in source order, the declaration included. */
  references: DaxReferenceOut[]
}

export interface DaxReferencesParams {
  /**
   * Resolve names against this document's model and report-level
   * measures (`d1`, …), and name model objects by `objectId`.
   */
  docId?: string | null
  /** The DAX text. */
  text: string
  /** The cursor. */
  position: TextPositionIn
}

/** One DAX expression a rename rewrites. */
export interface DaxRewriteOut {
  /**
   * The object holding the expression, with the names after the rename
   * (e.g. `measure 'Orders'[Total Sales]`).
   */
  location: string
  /** `expression`, `formatStringDefinition`, `filterExpression`, … */
  property: string
  before: string
  after: string
}

export interface DaxSignatureHelpOut {
  /** Absent outside a call of a known DAX function (or in a comment). */
  signature?: DaxSignatureOut | null
}

export interface DaxSignatureHelpParams {
  /** The DAX text. */
  text: string
  /** The cursor. */
  position: TextPositionIn
}

/** The function call around the cursor. */
export interface DaxSignatureOut {
  /** Upper-case name (`SUM`). */
  function: string
  /** `IF(logicalTest, valueIfTrue, [valueIfFalse])`. */
  signature: string
  /** The signature with its return type, `SUM(column) → number`. */
  label: string
  /**
   * `any`, `boolean`, `currency`, `datetime`, `integer`, `number`,
   * `table` or `text`.
   */
  returns: string
  /** The function family (`Text`, `Time intelligence`, …). */
  category: string
  /** One sentence. */
  description: string
  /** Whether DashCraft can evaluate it. */
  supported: boolean
  minArgs: number
  /** Absent when unlimited. */
  maxArgs?: number | null
  parameters: DaxParameterOut[]
  /** 0-based index of the argument the cursor is in. */
  argument: number
  /**
   * The parameter that argument fills (repeating groups cycle); absent
   * past the last parameter.
   */
  activeParameter?: number | null
  /** Start of the function name in the text. */
  nameStart: TextPositionOut
  /** End of the function name (exclusive). */
  nameEnd: TextPositionOut
}

/** What a symbol is. */
export type DaxSymbolKind = 'function' | 'table' | 'column' | 'measure' | 'variable' | 'userFunction' | 'parameter'

/** The symbol at the cursor. */
export interface DaxSymbolOut {
  kind: DaxSymbolKind
  /**
   * The name as DAX, spelled as in the model, else as declared, else as
   * first written: `SUM`, `Sales`, `'Product Category'[Category]`,
   * `[Total Sales]`, a variable.
   */
  name: string
  /** The home table of a column or measure, when known. */
  table?: string | null
  /**
   * The model's table, column or measure of that name (with `docId`;
   * the `objectId` of `model.*` edit commands). A query `DEFINE` of the
   * same name overrides it within the text.
   */
  objectId?: number | null
}

/** One result table of a DAX query. */
export interface DaxTableOut {
  columns: ResultColumnOut[]
  /** Row-major cells (raw values, `null` for BLANK; or formatted text). */
  rows: JsonValue[][]
  totalRows: number
  /** More rows than `maxRows`. */
  truncated: boolean
}

/** What a DAX text is. */
export type DaxTextKind = 'auto' | 'expression' | 'query'

/** What a token is. */
export type DaxTokenKind = 'function' | 'table' | 'column' | 'measure' | 'variable' | 'string' | 'number' | 'comment' | 'operator' | 'keyword' | 'userFunction' | 'parameter' | 'queryParameter' | 'dateTime'

/** One token. */
export interface DaxTokenOut {
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  kind: DaxTokenKind
  /**
   * The text declares the name here: a `VAR`, a function parameter, a
   * query `DEFINE`.
   */
  declaration?: boolean
  /** A name the document's model and the text do not have. */
  unresolved?: boolean
}

export interface DaxTokensOut {
  /** The document revision whose model was used (with `docId`). */
  documentRevision?: number | null
  /** In source order, without whitespace and punctuation. */
  tokens: DaxTokenOut[]
}

export interface DaxTokensParams {
  /**
   * Resolve names against this document's model and report-level
   * measures (`d1`, …). Without it names keep their syntactic kind and
   * none is unresolved.
   */
  docId?: string | null
  /** The DAX text. */
  text: string
}

export interface DeleteColumnParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The column's id (instead of `table` and `column`). */
  columnId?: number | null
  /** The column's table. */
  table?: string | null
  /** The column's name. */
  column?: string | null
  /**
   * Only check the delete and list what refers to the column; the
   * document is unchanged.
   */
  dryRun?: boolean
}

export interface DeleteHierarchyParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The hierarchy's id (instead of `table` and `hierarchy`). */
  hierarchyId?: number | null
  /** The hierarchy's table. */
  table?: string | null
  /** The hierarchy's name. */
  hierarchy?: string | null
  /**
   * Only list the report fields that use the hierarchy; the document is
   * unchanged.
   */
  dryRun?: boolean
}

export interface DeleteMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The measure's id (instead of `table` and `measure`). */
  measureId?: number | null
  /** The measure's table. */
  table?: string | null
  /** The measure's name. */
  measure?: string | null
  /** Only list what refers to the measure; the document is unchanged. */
  dryRun?: boolean
}

export interface DeleteRelationshipParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The relationship's id from `model.relationships` (instead of `name`). */
  relationshipId?: number | null
  /** The relationship's name (case-insensitive). */
  name?: string | null
  /** Only list what uses the relationship; the document is unchanged. */
  dryRun?: boolean
}

export interface DeleteTableParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The table's id (instead of `table`). */
  tableId?: number | null
  /** The table's name. */
  table?: string | null
  /**
   * Only list what refers to the table and what goes with it; the
   * document is unchanged.
   */
  dryRun?: boolean
}

export interface DeleteVisualsOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** Names of all deleted visuals (groups expand to include their members). */
  deleted: string[]
}

export interface DeleteVisualsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** Names of the visuals (or visual groups) to delete. */
  visuals: string[]
}

/** Result of `model.dependencies`. */
export interface DependenciesOut {
  objectId: number
  /** `table`, `column`, `measure` or `relationship`. */
  kind: string
  /**
   * The table, or the table of the column or measure (the from table of
   * a relationship).
   */
  table: string
  name: string
  /** The document revision the list was computed on. */
  revision: number
  /**
   * What refers to the object: DAX expressions, relationships, hierarchy
   * levels, sort-by columns, role permissions, report, page and visual
   * fields and filters.
   */
  dependents: DependentOut[]
  /**
   * References that cannot be confirmed (DAX that does not parse,
   * ambiguous unqualified names, M queries naming a table).
   */
  warnings: string[]
}

export interface DependenciesParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * The object's id (instead of `table`): also a relationship's id from
   * `model.relationships`.
   */
  objectId?: number | null
  /** The table, or the table of `column` / `measure`. */
  table?: string | null
  /** A column of `table`. */
  column?: string | null
  /** A measure of `table`. */
  measure?: string | null
}

/** A note about one dependency. */
export interface DependencyNote {
  /** `[Measure]`, `Table[Column]` or `Table`. */
  name: string
  /** Its role in the calculation. */
  note: string
}

/** An object property that refers to another object. */
export interface DependentOut {
  /**
   * E.g. `measure 'Orders'[Twice]` or `visual 'card1' (card) on page
   * 'Overview' of report 'Sales'`.
   */
  location: string
  /** E.g. `expression`, `fields`, `filters`, `filterExpression`. */
  property: string
}

/** A session derived column. */
export interface DerivedColumnOut {
  table: string
  name: string
  /** `people`, `expression` or `array`. */
  kind: string
  /** The parsed text column (`people`). */
  sourceColumn?: string | null
  /** The DAX expression (`expression`). */
  dax?: string | null
  /** Model data type of the values (`string`, `int64`, …). */
  dataType: string
  /** The column is in the table data now. */
  active: boolean
  status: StatusOut
}

/** How a derived column is computed. */
export type DerivedKindParam = {
  people: {
    sourceColumn: string
  }
} | {
  dax: {
    expression: string
  }
}

export interface DerivedRefParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  name: string
}

/** `detect --json` output. */
export interface DetectOut {
  schemaVersion: number
  /** The path as given. */
  path: string
  /** The `source.format` `inspect` reports for this input. */
  sourceFormat: string
  detection: DetectionOut
  items: ItemsOut
}

export interface DetectedRelationshipOut {
  fromTable: string
  fromColumn: string
  toTable: string
  toColumn: string
  alreadyExists: boolean
  created: boolean
}

export interface DetectionOut {
  /**
   * Detected format kind: `pbip`, `pbipSemanticModelFolder`,
   * `pbipReportFolder`, `pbix`, `pbit`, `bim`, `tmdlFolder`, …,
   * `unknown`.
   */
  format: string
  /** Human-readable label, e.g. `PBIP project`. */
  label: string
  /** `noSignal`, `extensionOnly`, `likely` or `certain`. */
  confidence: string
  /** Why the format was recognised, in detection order. */
  signals: string[]
}

/** Counts of diagnostics. */
export interface DiagnosticCounts {
  errors: number
  warnings: number
  infos: number
}

export interface DiagnosticOut {
  /** `error`, `warning` or `info`. */
  severity: string
  /** Stable code, e.g. `CORE004`, `TMDL001`. */
  code: string
  message: string
  origin?: OriginOut | null
}

/** What a document was compared with. */
export type DiffAgainst = 'disk' | 'document' | 'path'

/** How an object differs. */
export type DiffChangeOut = 'added' | 'removed' | 'changed'

/** The kind of a compared object. */
export type DiffKindOut = 'model' | 'database' | 'table' | 'column' | 'measure' | 'partition' | 'hierarchy' | 'calculationItem' | 'relationship' | 'expression' | 'queryGroup' | 'role' | 'culture' | 'perspective' | 'report' | 'reportMeasure' | 'page' | 'visual'

export type DistributeAxisParam = 'horizontal' | 'vertical'

export interface DocCloseOut {
  /** The document id. */
  docId: string
  closed: boolean
}

export interface DocCloseParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Explicitly discard unsaved in-memory edits. */
  discardChanges?: boolean
}

export interface DocDiffOut {
  /** The document id. */
  docId: string
  /** The compared revision of the document. */
  revision: number
  against: DiffAgainst
  /**
   * The other document's id or the path compared with (for `disk`, the
   * document's path).
   */
  againstName: string
  /** No object differs. */
  identical: boolean
  added: number
  removed: number
  changed: number
  /**
   * The objects that differ, in document order (model, tables with
   * their columns, measures, hierarchies, partitions and calculation
   * items, relationships, expressions, …, then reports with their
   * measures, pages and visuals).
   */
  objects: ObjectDiffOut[]
}

export interface DocDiffParams {
  /**
   * The document id (`d1`, …): its current revision, unsaved edits
   * included, is the "after" side.
   */
  docId: string
  /**
   * Compare with another open document's current revision instead of
   * the document's own files on disk.
   */
  againstDocId?: string | null
  /**
   * Compare with a file or folder instead of the document's own files
   * on disk (read with the document's reader options).
   */
  againstPath?: string | null
}

export interface DocExternalChangesOut {
  /** The document id. */
  docId: string
  /**
   * Project files are tracked (PBIP projects); other documents report
   * no changes.
   */
  tracked: boolean
  /**
   * Files added, changed or removed on disk by another program since
   * the open or last save, by path.
   */
  changes: FileChangeOut[]
  /**
   * `doc.save` without `overwrite` would refuse these changes as a
   * conflict.
   */
  conflict: boolean
}

export interface DocInspectParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Include DAX, M and query text (default `true`); `false` gives an
   * outline that is safe to share.
   */
  includeExpressions?: boolean | null
}

export interface DocLintParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Leave out findings below this severity (default `info`: all). */
  minSeverity?: SeverityParam | null
  /** Rules to skip, e.g. `["LINT016"]`. */
  disable?: string[]
  /** Run the layout rules LINT015/LINT016 (default `true`). */
  layout?: boolean | null
  /**
   * `ok` is `false` for findings at or above this severity (default
   * `error`), as `dashcraft lint --deny`.
   */
  deny?: SeverityParam | null
}

export interface DocListOut {
  documents: DocSummary[]
}

export interface DocNewOut {
  /** The new document id (`d1`, …). */
  docId: string
  /** Initial document revision. */
  revision: number
  /** Always `true` until saved via `doc.saveAs`. */
  dirty: boolean
  /** Report display name. */
  reportName: string
  /** Internal name of the initial page (`ReportSection1`). */
  pageId: string
  /** Display name of the initial page (`Page 1`). */
  pageName: string
}

export interface DocNewParams {
  /** Optional report / project name (defaults to `Untitled` / `Untitled (N)`). */
  name?: string | null
  /** Optional built-in theme id (defaults to base theme `CY26SU08`). */
  themeId?: string | null
  /** Optional first page width in page units (default `1280`). */
  pageWidth?: number | null
  /** Optional first page height in page units (default `720`). */
  pageHeight?: number | null
}

export interface DocOpenParams {
  /**
   * File or folder: `.pbip`, `.pbix`, `.pbit`, `*.SemanticModel`,
   * `model.bim`, a TMDL folder, … (see FORMATS.md).
   */
  path: string
  /**
   * Offline `AzureStorage.Blobs` mapping (`blob-map.json`: blob URLs →
   * local files). Default: the workspace's blob map.
   */
  blobMap?: string | null
  /** Default data source of refreshes (default `auto`). */
  source?: SourceParam | null
  /**
   * Decompress the PBIX `DataModel` / PBIP cache to read the model schema
   * (default `true`).
   */
  loadPbixSchema?: boolean | null
  /** Keep internal VertiPaq tables (`H$`, `R$`, `U$`) (default `false`). */
  includeSystemTables?: boolean
  /**
   * Data commands load the data on first use when nothing was loaded
   * (default `true`). Turn off to see empty tables until `data.refresh`.
   */
  autoRefresh?: boolean | null
  /**
   * The time M sees as "now" (RFC 3339), for reproducible "last refreshed"
   * values. Default: the system clock.
   */
  now?: string | null
}

/** Parameters of commands that only need a document. */
export interface DocParams {
  /** The document id returned by `doc.open` (`d1`, …). */
  docId: string
}

export interface DocReloadOut {
  /** The document id (unchanged). */
  docId: string
  /** The new revision: a saved state, newer than any before. */
  revision: number
  /** Unsaved edits were discarded. */
  discardedEdits: boolean
  /**
   * Loaded data was dropped: data commands load it again on first use
   * (`autoRefresh`), or refresh with `data.refresh`.
   */
  dataUnloaded: boolean
  /** The reloaded document. */
  summary: DocSummary
}

export interface DocReloadParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Explicitly discard unsaved in-memory edits. */
  discardChanges?: boolean
}

/** The state of an open document. */
export interface DocStatusOut {
  /** The document id. */
  docId: string
  /** The path as given (moved by a Save As). */
  path: string
  /** Source format (`pbip`, `pbix`, …). */
  format: string
  /** The document revision. */
  revision: number
  /** The document has unsaved edits. */
  dirty: boolean
  canUndo: boolean
  canRedo: boolean
  /**
   * `doc.save` can save in place (a PBIP project opened from a folder);
   * otherwise use `doc.saveAs`.
   */
  canSave: boolean
  /** Project files are tracked for external changes (PBIP projects). */
  tracksExternalChanges: boolean
  /**
   * Project files added, changed or removed on disk by another program
   * since the open or last save: `doc.save` refuses them as a conflict
   * without `overwrite`; `doc.reload` rereads them.
   */
  externalChanges: FileChangeOut[]
  /** Data was loaded. */
  loaded: boolean
  /** Data generation (changes after every data change and reload). */
  generation: number
}

/** Summary of an open document. */
export interface DocSummary {
  /** The id to pass to other commands. */
  docId: string
  /** The path as given. */
  path: string
  /** Source format (`pbip`, `pbix`, `pbit`, `bim`, `tmdl`, …). */
  format: string
  /** Detected format, for people. */
  formatLabel: string
  hasModel: boolean
  modelName?: string | null
  /** Data comes from embedded VertiPaq storage (PBIX, ABF). */
  embeddedData: boolean
  /** A PBIP local data cache (`.pbi/cache.abf`) is available. */
  hasCache: boolean
  /** A blob map is configured. */
  blobMap: boolean
  /** Default refresh source: `auto`, `query` or `cache`. */
  source: string
  autoRefresh: boolean
  /** Data was loaded. */
  loaded: boolean
  /** Data generation (changes after every data change). */
  generation: number
  tables: number
  measures: number
  relationships: number
  reports: ReportBrief[]
  /** Reader diagnostics. */
  diagnostics: DiagnosticCounts
  /** `true` when backed by a file or folder on disk (`false` for an unsaved `doc.new`). */
  hasDiskPath: boolean
}

/** Result of a document edit or history operation. */
export interface DocumentEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
}

export interface DocumentHistoryOut {
  revision: number
  dirty: boolean
  canUndo: boolean
  canRedo: boolean
  undoLabel?: string | null
  redoLabel?: string | null
}

export interface DocumentParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
}

export interface DocumentSaveAsOut {
  /** The new project folder. */
  projectDir: string
  /** The project's `.pbip` file, relative to `projectDir`. */
  pbipFile: string
  /** Files written, relative to `projectDir`. */
  files: string[]
  bytes: number
  /** The format the document had before (`pbix`, `pbit`, `pbip`, …). */
  previousFormat: string
  /** The revision saved. */
  revision: number
  /** Whether the document has edits after the save (always `false`). */
  dirty: boolean
  /**
   * What the new project does not carry over (imported data, a local
   * data cache).
   */
  warnings: string[]
}

export interface DocumentSaveAsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * The new project folder (created if missing; must be empty unless
   * `overwrite`).
   */
  outDir: string
  /**
   * Write into a non-empty folder (files with the same paths are
   * replaced, others kept).
   */
  overwrite?: boolean
}

export interface DocumentSaveOut {
  /** The project folder. */
  projectDir: string
  /** Files written, relative to the project folder. */
  written: string[]
  /** Files deleted (e.g. the `.tmdl` file of a renamed table). */
  deleted: string[]
  /**
   * Files changed on disk since the open or last save (only with
   * `overwrite`).
   */
  overwritten: FileChangeOut[]
  /** The revision saved. */
  revision: number
  /** Whether the document has edits after the save (always `false`). */
  dirty: boolean
}

export interface DocumentSaveParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Save even if project files changed on disk since the open or last
   * save: files DashCraft writes get the document's version, other
   * files are kept. Without it such a save fails with `conflict`.
   */
  overwrite?: boolean
}

/** What `canvas.drill` does. */
export type DrillActionParam = 'down' | 'up' | 'next' | 'expand'

/**
 * The drill levels of a visual (an axis, or a matrix's rows, with two or
 * more fields) and what `canvas.drill` can do with them.
 */
export interface DrillOut {
  /** The data role whose fields are the levels (`Category`, `Rows`, …). */
  role: string
  /** Level display names, top first. */
  levels: string[]
  /** First shown level (0-based). */
  first: number
  /** Last shown level (above `first`: expanded). */
  last: number
  /** The drilled values, `Level = value`, top first. */
  path: string[]
  canDrillUp: boolean
  /** A level below the shown ones exists (down, next, expand). */
  canDrillDown: boolean
}

/** A drillthrough page a data point can go to. */
export interface DrillthroughTargetOut {
  /** Internal page name. */
  page: string
  displayName: string
  /** The page's drillthrough fields (`Table[Column]`). */
  fields: string[]
  /** "Keep all filters": the source's filter context goes along. */
  keepAllFilters: boolean
  /**
   * The report of the page, when it is another report (cross-report
   * drillthrough).
   */
  report?: string | null
}

/** Result of `canvas.drillthroughTargets`. */
export interface DrillthroughTargetsOut {
  /**
   * Pages whose drillthrough fields the data point all has, in page
   * order; empty for other hits.
   */
  targets: DrillthroughTargetOut[]
}

export interface DropPositionParam {
  x: number
  y: number
}

/** One reversible edit accepted by `doc.applyEdits`. */
export type EditOperation = {
  type: 'setMeasureExpression'
  measureId: number
  expression: string
} | {
  type: 'setDescription'
  objectId: number
  /** `null` clears the description. */
  text?: string | null
} | {
  type: 'renameObject'
  objectId?: number | null
  table?: string | null
  column?: string | null
  measure?: string | null
  expression?: string | null
  newName: string
} | {
  type: 'setVisualPosition'
  report?: string | null
  page?: string | null
  visual: string
  x?: number | null
  y?: number | null
  width?: number | null
  height?: number | null
} | {
  type: 'createMeasure'
  table: string
  name: string
  expression: string
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
} | {
  type: 'updateMeasure'
  measureId?: number | null
  table?: string | null
  measure?: string | null
  expression?: string | null
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean | null
} | {
  type: 'deleteMeasure'
  measureId?: number | null
  table?: string | null
  measure?: string | null
} | {
  type: 'createRelationship'
  from: ColumnParam
  to: ColumnParam
  fromCardinality?: CardinalityParam | null
  toCardinality?: CardinalityParam | null
  crossFilteringBehavior?: CrossFilterParam | null
  isActive?: boolean | null
  name?: string | null
} | {
  type: 'updateRelationship'
  relationshipId?: number | null
  name?: string | null
  fromCardinality?: CardinalityParam | null
  toCardinality?: CardinalityParam | null
  crossFilteringBehavior?: CrossFilterParam | null
  securityFilteringBehavior?: SecurityFilterParam | null
  isActive?: boolean | null
} | {
  type: 'deleteRelationship'
  relationshipId?: number | null
  name?: string | null
} | {
  type: 'createColumn'
  table: string
  name: string
  expression: string
  dataType?: DataTypeParam | null
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
} | {
  type: 'updateColumn'
  columnId?: number | null
  table?: string | null
  column?: string | null
  expression?: string | null
  dataType?: DataTypeParam | null
  formatString?: string | null
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean | null
} | {
  type: 'deleteColumn'
  columnId?: number | null
  table?: string | null
  column?: string | null
} | {
  type: 'createTable'
  name: string
  expression: string
  description?: string | null
  isHidden?: boolean
} | {
  type: 'updateTable'
  tableId?: number | null
  table?: string | null
  expression?: string | null
  description?: string | null
  isHidden?: boolean | null
} | {
  type: 'deleteTable'
  tableId?: number | null
  table?: string | null
} | {
  type: 'createHierarchy'
  table: string
  name: string
  levels: LevelParam[]
  displayFolder?: string | null
  description?: string | null
  isHidden?: boolean
} | {
  type: 'deleteHierarchy'
  hierarchyId?: number | null
  table?: string | null
  hierarchy?: string | null
}

/** [`CapabilityLimits`] with the defaults applied. */
export interface EffectiveLimits {
  maxTokens: number
  temperature: number
  timeoutSecs: number
  maxInputChars: number
}

export interface EmptyParams {
  docId?: string | null
}

export interface EnterDataColumnParam {
  name: string
  dataType?: string | null
}

export interface EnumOptionOut {
  value: string
  label: string
}

export interface EvaluateMeasureOut {
  /** Semantic document revision captured with the query engine snapshot. */
  documentRevision: number
  measure: MeasureValueOut
  /** The filters applied, and those that could not be. */
  filters: FilterSpecOut
}

export interface EvaluateMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** `Name`, `[Name]` or `Table[Name]`. */
  measure: string
  /** Apply this report's report-level filters. */
  report?: string | null
  /** Also apply this page's filters (of `report`, default the first). */
  page?: string | null
  /** Extra column filters (AND). */
  filters?: ColumnFilterParam[]
}

/** One example of a command. */
export interface ExampleInfo {
  title: string
  /** Example parameters. */
  params: JsonValue
}

export interface ExplainMeasureOut {
  measure: string
  table: string
  /** The measure's DAX. */
  expression: string
  formatString?: string | null
  /** One or two sentences. */
  summary: string
  /** The explanation (Markdown). */
  explanation: string
  /** Filter context and context-transition notes. */
  filterContext: string[]
  /** The model's note per dependency. */
  dependencies: DependencyNote[]
  caveats: string[]
  /** What the measure references (computed locally). */
  references: MeasureReferences
  /** Everything above as one Markdown document. */
  markdown: string
  call: CallInfo
}

export interface ExplainMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** `Name`, `[Name]` or `Table[Name]`. */
  measure: string
  /** The measure's table (when names repeat). */
  table?: string | null
  /** Provider id (default: the default provider). */
  provider?: string | null
}

export interface ExportModelOut {
  format: ModelFormat
  /** The written file. */
  path?: string | null
  /** Size of the documentation. */
  bytes: number
  /** The model doc (inline JSON; shape in docs/CLI.md, `export --model`). */
  json?: JsonValue
  /** The data dictionary (inline Markdown). */
  markdown?: string | null
}

export interface ExportModelParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  format: ModelFormat
  /** Write to this file; without it the documentation is returned inline. */
  path?: string | null
  /** Include DAX and M (default `true`). */
  includeExpressions?: boolean | null
  /** Include hidden objects (default `true`). */
  includeHidden?: boolean | null
  /** Markdown title (default: the file or project name). */
  title?: string | null
  /** Replace an existing file. */
  overwrite?: boolean
}

export interface ExportPdfOut {
  outputPath: string
  pageCount: number
  bytesWritten: number
  warnings?: string[]
}

export interface ExportPdfParams {
  docId: string
  report?: string | null
  outputPath: string
  overwrite?: boolean
  pages?: string[] | null
  includeHidden?: boolean
  useCurrentState?: boolean
  /** Place the active page first before remaining visible pages (default `true`). */
  currentPageFirst?: boolean
  /** Active page name or display name used when `currentPageFirst` is `true`. */
  activePage?: string | null
  /** Optional fixed RFC3339 timestamp for deterministic `/CreationDate`. */
  now?: string | null
  dpi?: number | null
  layout?: LayoutMode
}

export interface ExportPptxOut {
  outputPath: string
  slideCount: number
  bytesWritten: number
  warnings?: string[]
}

export interface ExportPptxParams {
  docId: string
  report?: string | null
  outputPath: string
  overwrite?: boolean
  pages?: string[] | null
  includeHidden?: boolean
  useCurrentState?: boolean
  /** Place the active page first before remaining visible pages (default `true`). */
  currentPageFirst?: boolean
  /** Active page name or display name used when `currentPageFirst` is `true`. */
  activePage?: string | null
  /** Prepend a cover slide with report title and export timestamp. */
  coverSlide?: boolean
  /** Optional fixed RFC3339 timestamp for deterministic `docProps/core.xml` and cover slide. */
  now?: string | null
  dpi?: number | null
  layout?: LayoutMode
}

export interface ExportPrintOut {
  outputPath: string
  printJobDir: string
  pageCount: number
  bytesWritten: number
  opened: boolean
  warnings?: string[]
}

export interface ExportPrintParams {
  docId: string
  report?: string | null
  /** Parent directory where `print-job-<id>/<report>.pdf` is written (defaults to `target/tmp`). */
  outputDir?: string | null
  pages?: string[] | null
  includeHidden?: boolean
  useCurrentState?: boolean
  /** Place the active page first before remaining visible pages (default `true`). */
  currentPageFirst?: boolean
  /** Active page name or display name used when `currentPageFirst` is `true`. */
  activePage?: string | null
  dpi?: number | null
  layout?: LayoutMode
  /** Open the generated PDF in the OS default viewer after 500 ms. */
  openAfterExport?: boolean
}

export interface ExportTableOut {
  /** Table name (model spelling). */
  table: string
  format: TableFormat
  path: string
  /** Data rows (without a CSV header). */
  rows: number
  columns: number
  /** File size. */
  bytes: number
}

export interface ExportTableParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  format: TableFormat
  /** The output file. */
  path: string
  /**
   * CSV: values formatted with each column's format string (as Power BI
   * shows them) instead of raw values.
   */
  formatted?: boolean
  /**
   * CSV: prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR
   * with `'` (spreadsheet formula-injection guard).
   */
  excelSafe?: boolean
  /** CSV: start with a UTF-8 BOM. */
  bom?: boolean
  /** CSV: field delimiter (default `,`). */
  delimiter?: string | null
  /** Parquet: compression (default `zstd`). */
  compression?: CompressionParam
  /** Replace an existing file. */
  overwrite?: boolean
}

export interface ExportVisualDataOut {
  mode: VisualDataMode
  /** Column headers. */
  columns: string[]
  /** Data rows (without the header). */
  rows: number
  /** The rows were cut at the row limit (30 000). */
  truncated: boolean
  /** Filters not applied, columns left out. */
  warnings: string[]
  /** The written file. */
  path?: string | null
  /** The CSV, when no `path` was given. */
  csv?: string | null
}

export interface ExportVisualDataParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name. */
  visual: string
  mode?: VisualDataMode
  /** The CSV file to write; absent: the CSV is returned inline. */
  path?: string | null
  /** Values formatted as the visual shows them instead of raw values. */
  formatted?: boolean
  /**
   * Prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR with
   * `'` (spreadsheet formula-injection guard).
   */
  excelSafe?: boolean
  /** Replace an existing file. */
  overwrite?: boolean
}

export interface ExpressionOut {
  name: string
  /** `m` or `dax`. */
  kind: string
  /** Power Query parameter (`IsParameterQuery=true`). */
  isParameter: boolean
  /** Parameter type from the metadata record (`Text`, `Number`, …). */
  parameterType?: string | null
  description?: string | null
  queryGroup?: string | null
  /**
   * Expression text without the `meta [...]` record; for parameters the
   * value (omitted with `--no-expressions`).
   */
  expression?: string | null
}

/** A field bound to a visual data role. */
export interface FieldOut {
  /** Data role, e.g. `Values`, `Category`, `Y`. */
  role: string
  /**
   * `column`, `measure`, `aggregation`, `hierarchyLevel`, `literal` or
   * `unknown`.
   */
  kind: string
  /** Table (for aggregations, of the aggregated field). */
  table?: string | null
  /** Column, measure or hierarchy-level name. */
  name?: string | null
  /**
   * `aggregation`: `sum`, `avg`, `distinctCount`, `min`, `max`,
   * `countNonNull`, … (or the PBIR code as text).
   */
  aggregation?: string | null
  /** `hierarchyLevel`: the hierarchy name. */
  hierarchy?: string | null
  /**
   * DAX-style reference, e.g. `'Web Sessions'[Device]`,
   * `Sum(Orders[Quantity])`.
   */
  ref: string
  queryRef: string
  nativeQueryRef?: string | null
  /** User-renamed label shown instead of the field name. */
  displayName?: string | null
}

export interface FieldParamItemIn {
  table: string
  field: string
  label?: string | null
}

export interface FieldRefIn {
  table: string
  field: string
  aggregation?: string | null
}

/** A field reference (column, measure, aggregation, hierarchy level, …). */
export interface FieldRefOut {
  /**
   * `column`, `measure`, `aggregation`, `hierarchyLevel`, `literal` or
   * `unknown`.
   */
  kind: string
  /** Table (for aggregations, of the aggregated field). */
  table?: string | null
  /** Column, measure or hierarchy-level name. */
  name?: string | null
  /**
   * `aggregation`: `sum`, `avg`, `distinctCount`, `min`, `max`,
   * `countNonNull`, … (or the PBIR code as text).
   */
  aggregation?: string | null
  /** `hierarchyLevel`: the hierarchy name. */
  hierarchy?: string | null
  /**
   * DAX-style reference, e.g. `'Web Sessions'[Device]`,
   * `Sum(Orders[Quantity])`.
   */
  ref: string
}

/** How a project file changed on disk. */
export type FileChangeKind = 'added' | 'modified' | 'removed'

/** A project file changed on disk by another program. */
export interface FileChangeOut {
  /** Path relative to the project folder. */
  path: string
  change: FileChangeKind
}

export interface FilterClearAllParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
}

/** Result of a document edit or history operation. */
export interface FilterCreateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  filterName: string
}

export interface FilterCreateParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  table: string
  field: string
  fieldKind?: FilterFieldKindParam
  filterType: FilterTypeParam
  config?: JsonValue
  displayName?: string | null
  isLocked?: boolean
  isHidden?: boolean
  requireSingleSelection?: boolean
  isInvertedSelectionMode?: boolean
  howCreated?: string | null
}

export interface FilterDeleteParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  filterName: string
}

/** Kind of model field targeted by a filter card. */
export type FilterFieldKindParam = 'column' | 'measure' | 'hierarchyLevel'

export interface FilterOut {
  name: string
  displayName?: string | null
  /** Filter type: `Categorical`, `Advanced`, `TopN`, `RelativeDate`, … */
  kind: string
  /** The field shown in the filter pane. */
  field?: FieldRefOut | null
  /**
   * Condition summary, e.g. `Stores[Channel] IN ('Retail')`;
   * omitted when the filter card is not filtering.
   */
  condition?: string | null
  isHiddenInViewMode: boolean
  isLockedInViewMode: boolean
  howCreated?: string | null
}

export interface FilterReorderParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  orderedNames: string[]
}

/** Filter container scope. */
export type FilterScopeParam = 'report' | 'page' | 'visual'

export interface FilterSetSortOrderParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  sortOrder: FilterSortOrderParam
}

/** Filter pane sort order for a scope. */
export type FilterSortOrderParam = 'ascending' | 'descending' | 'custom'

/** A filter specification: column filters (AND) plus what was not applied. */
export interface FilterSpecOut {
  filters: ColumnFilterOut[]
  unsupported: UnsupportedFilterOut[]
}

/** Filter card type. */
export type FilterTypeParam = 'categorical' | 'advanced' | 'topN' | 'relativeDate' | 'relativeTime' | 'tuple'

export interface FilterUpdateParams {
  docId: string
  report?: string | null
  scope: FilterScopeParam
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  filterName: string
  filterType?: FilterTypeParam | null
  config?: JsonValue
  clearCondition?: boolean
  displayName?: string | null
  isLocked?: boolean | null
  isHidden?: boolean | null
  requireSingleSelection?: boolean | null
  isInvertedSelectionMode?: boolean | null
}

export interface FilterValueItemOut {
  value: JsonValue
  label: string
  count: number
}

export interface FilterValuesOut {
  values: FilterValueItemOut[]
  totalDistinct: number
  hasMore: boolean
}

export interface FilterValuesParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  table: string
  column: string
  search?: string | null
  offset?: number | null
  limit?: number | null
  applyContextFilters?: boolean | null
}

/** One finding. */
export interface FindingOut {
  /** Rule id, e.g. `LINT002` (see `crates/pbi-core/src/lint/RULES.md`). */
  rule: string
  /** `error`, `warning` or `info`. */
  severity: string
  message: string
  /** Source file (container-relative) plus JSON pointer or line. */
  origin?: OriginOut | null
  /**
   * The offending object's id (visual, measure, relationship, …), as in
   * `model.dependencies` and the edit commands.
   */
  object?: number | null
  /** A fix hint. */
  suggestion?: string | null
}

/** A visual in focus mode. */
export interface FocusOut {
  visual: string
  /**
   * Its data is shown as a table below it (the table is the visual
   * named `<visual>~table`).
   */
  showAsTable: boolean
}

export interface FormatCardCatalogOut {
  name: string
  label: string
  properties: FormatPropertyCatalogOut[]
}

export interface FormatPainterApplyOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** Names of the visuals whose formatting was updated. */
  appliedTo: string[]
}

export interface FormatPainterApplyParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Source report: name or 1-based index. Default: the first report. */
  sourceReport?: string | null
  /** Source page: internal name, display name or 1-based index. Default: the active page. */
  sourcePage?: string | null
  /** Source visual name (must be a single visual, not a visual group). */
  sourceVisual: string
  /** Target report: name or 1-based index. Default: `sourceReport` (or the first report). */
  targetReport?: string | null
  /** Target page: internal name, display name or 1-based index. Default: the active page. */
  targetPage?: string | null
  /** Target visual or visual group name (a group formats all member visuals in one undo step). */
  targetVisual: string
}

export interface FormatPropertyCatalogOut {
  name: string
  label: string
  kind: string
  supportsFx: boolean
  suppressFormatPainter: boolean
  controlKind: ControlKindOut
  unit?: string | null
  defaultHint?: string | null
}

export interface GenerateMeasureOut {
  /** Suggested measure name. */
  name: string
  /** Suggested home table. */
  table: string
  /** The DAX expression. */
  expression: string
  formatString?: string | null
  /** How it works (Markdown). */
  explanation: string
  assumptions: string[]
  /** The expression parses as DAX. */
  parsed: boolean
  /** Parse errors and unknown references. */
  diagnostics: SuggestionDiagnostic[]
  /** With `evaluate`: the value (unfiltered). */
  value?: SuggestionValue | null
  /** Always `false`: suggestions are never written to the model. */
  applied: boolean
  call: CallInfo
}

export interface GenerateMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** What the measure should compute (at most 4000 characters). */
  prompt: string
  /** Home table of the new measure. */
  table?: string | null
  /** Provider id (default: the default provider). */
  provider?: string | null
  /**
   * Evaluate the suggestion locally (unfiltered) when it parses; loads the
   * data on first use. Nothing is written to the model.
   */
  evaluate?: boolean
  /**
   * Include this many rows of `table` (needs `sampleRows` in the settings
   * and a `sample` consent).
   */
  sampleRows?: number | null
}

export interface GradientStopParam {
  color: string
  value?: number | null
}

/** One header of a preview. */
export interface HeaderPreview {
  name: string
  /** The value, with keys replaced by `[redacted]`. */
  value: string
}

/** Output of `help.samples`. */
export interface HelpSamplesOut {
  referenceRoot: string | null
  samples: SampleReportItem[]
}

/** Result of `model.hierarchy.create`. */
export interface HierarchyCreateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  hierarchyId: number
  table: string
  name: string
  /** The levels' ids, top level first. */
  levelIds: number[]
}

export interface HierarchyOut {
  name: string
  isHidden: boolean
  description?: string | null
  levels: LevelOut[]
}

/** A hit region: the `data-hit` id of an SVG group and its bounding box. */
export interface HitRegionOut {
  /** Hit id, e.g. `<visual>|slicerItem|2`; pass it to `canvas.click`. */
  id: string
  rect: RectOut
}

/** An [`HttpRequest`] with its secrets redacted (`ai.preview`). */
export interface HttpPreview {
  method: string
  url: string
  headers: HeaderPreview[]
  /** The exact JSON body. */
  body: JsonValue
  /** Size of the body as sent, in bytes. */
  bodyBytes: number
}

export interface ImportLocalSourceOut {
  table: string
  rows: number
  mExpression: string
  revision: number
}

export interface ImportLocalSourceParams {
  docId: string
  kind: string
  path: string
  tableName: string
  item?: string | null
  mExpression?: string | null
}

/** Root object of `inspect --json`. */
export interface Inspect {
  schemaVersion: number
  source: SourceOut
  modelStatus: ModelStatusOut
  /** The document's semantic model; `null` if none is available locally. */
  model: ModelOut | null
  /** Other semantic models of a multi-model project. */
  extraModels: ModelOut[]
  reports: ReportOut[]
  diagnostics: DiagnosticOut[]
  counts: Counts
  /** VertiPaq Analyzer statistics (`.vpax`). */
  vpaxStats?: VpaxStatsOut | null
  /** Paginated report outline (`.rdl`). */
  paginatedReport?: PaginatedReportOut | null
  /** Power Query details (`.pq`, `.pqt`, dataflows). */
  mashup?: MashupOut | null
  /** Custom visual metadata (`.pbiviz`; never executed). */
  customVisual?: CustomVisualOut | null
  /** Custom connector listing (`.mez`/`.pqx`; never executed). */
  connector?: ConnectorOut | null
}

export type InteractionModeParam = 'filter' | 'highlight' | 'none' | 'default'

export interface InteractionsSetParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  sourceVisual: string
  targetVisual: string
  mode: InteractionModeParam
}

/**
 * Structure found while detecting (paths relative to the input folder,
 * the `.pbip` folder or the archive root).
 */
export interface ItemsOut {
  pbipFile?: string | null
  semanticModels: ModelItemOut[]
  reports: ReportItemOut[]
  otherItems: OtherItemOut[]
}

/** Where an API key came from. */
export type KeySource = 'notRequired' | 'keychain' | 'environment' | 'missing'

/** Layout mode for rendering (`desktop` or `mobile`). */
export type LayoutMode = 'desktop' | 'mobile'

export interface LevelOut {
  name: string
  column: string
}

/** A hierarchy level: a column of the hierarchy's table. */
export interface LevelParam {
  /** The level's column. */
  column: string
  /** The level name; the column name when omitted. */
  name?: string | null
}

/** The `lint --json` report (`schemaVersion` 1) plus `ok`. */
export interface LintOut {
  schemaVersion: number
  /** The document path as given. */
  path: string
  /** No finding at or above `deny` and no reader error. */
  ok: boolean
  summary: LintSummaryOut
  /** Findings sorted by file, location and rule. */
  findings: FindingOut[]
  /** Reader errors (checks that could not run). */
  readerErrors: DiagnosticOut[]
}

/** Counts per severity and rule. */
export interface LintSummaryOut {
  errors: number
  warnings: number
  infos: number
  /** Findings per rule id. */
  byRule: { [key: string]: number }
  /** Checks that were skipped and why. */
  notes?: string[]
}

export interface MCompleteOut {
  /** The document revision whose queries were used (with `docId`). */
  documentRevision?: number | null
  /**
   * Start of the text a chosen item replaces (the name being typed, a whole `#"…"` inside
   * one; the cursor when nothing is typed yet).
   */
  start: TextPositionOut
  /** End (exclusive) of the replaced text. */
  end: TextPositionOut
  /** The typed text the items match (`Sou`, `Changed` in `#"Changed`). */
  prefix: string
  /**
   * Best match first: the same name, then names that start with the prefix, then a word
   * that does, then names that contain it; among equals the text's names, then the model's,
   * then keywords and the library. Empty in a comment, text or number, where a step or field
   * name is written, and in `[…]` field access.
   */
  items: MCompletionItemOut[]
  /** More items matched than `maxItems`. */
  incomplete: boolean
}

export interface MCompleteParams {
  /**
   * Suggest this document's queries, parameters and tables (`d1`, …). Without it only the
   * text's own names, the library and keywords are suggested.
   */
  docId?: string | null
  /** The M text: a query or a section document. */
  text: string
  /** The cursor. */
  position: TextPositionIn
  /** Most items returned, best first (default 100, at most 1000). */
  maxItems?: number
}

/** One suggestion. */
export interface MCompletionItemOut {
  /** The name (`Changed Type`, `Table.AddColumn`, `#date`, `let`). */
  label: string
  kind: MNameKind
  /** The text that replaces `start`..`end`: the name as M writes it (`#"Changed Type"`). */
  insertText: string
  /**
   * A function's signature; otherwise `step`, `parameter (number)`, `query`,
   * `query parameter (Text)`, `table`, `type (number)`, `constant (number)`, `keyword`.
   */
  detail: string
  /** What a keyword or primitive type is, or the model's description. */
  description?: string | null
  /** Whether DashCraft evaluates the name. */
  supported: boolean
}

/** One problem in the text. */
export interface MDiagnosticOut {
  /**
   * `error` (Power BI Desktop rejects the query) or `warning` (valid M
   * that DashCraft cannot evaluate).
   */
  severity: string
  /**
   * `syntax`, `unknownName`, `argumentCount`, `unsupported` or
   * `extensionName`.
   */
  code: string
  /** Desktop's message for errors. */
  message: string
  /** Start of the text the problem covers. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** A "did you mean …" correction of an unknown name. */
  suggestion?: string | null
}

export interface MDiagnosticsOut {
  /** The document revision whose names were used (with `docId`). */
  documentRevision?: number | null
  /** No errors (warnings allowed). */
  ok: boolean
  /** In source order, at most 1000. */
  diagnostics: MDiagnosticOut[]
}

export interface MDiagnosticsParams {
  /**
   * Check names against this document's queries and parameters (`d1`, …).
   * Without it, a plain name that is not in the standard library may be
   * another query and is not reported.
   */
  docId?: string | null
  /**
   * The M text: a query (`let … in …`, any expression) or a section
   * document (`section Section1; …`).
   */
  text: string
}

export interface MFormatOut {
  /**
   * The text parses (else `text` is the input unchanged and `diagnostic`
   * says why).
   */
  ok: boolean
  /** The formatted text: `\n` line breaks, no trailing line break. */
  text: string
  /** `text` differs from the input. */
  changed: boolean
  /** The syntax error when `ok` is false, with Power BI Desktop's message. */
  diagnostic?: MDiagnosticOut | null
}

export interface MFormatParams {
  /**
   * The M text: a query (`let … in …`, any expression) or a section
   * document (`section Section1; …`).
   */
  text: string
  /**
   * Preferred maximum line length in characters (default 100, at most
   * 10000). Only a single long token, comment or unbreakable run makes a
   * line longer.
   */
  maxWidth?: number
  /**
   * Spaces per indentation level (default 4, at most 16), or the width a
   * tab counts for with `useTabs`.
   */
  indentWidth?: number
  /** Indent with tabs instead of spaces. */
  useTabs?: boolean
}

/** The name under the cursor. */
export interface MHoverInfo {
  kind: MNameKind
  /** The name as M writes it (`#"Changed Type"`). */
  name: string
  /** Start of the hovered name in the text. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** Everything below as Markdown (code in `powerquery` fences). */
  markdown: string
  /** A function's signature. */
  signature?: string | null
  /** A parameter's type, a library type's or constant's kind, a query parameter's type. */
  typeName?: string | null
  /** An optional function parameter. */
  optional?: boolean
  /** A library constant's value as an M literal. */
  value?: string | null
  /** The M text of a step, field, member or query (shortened past 2000 bytes). */
  expression?: string | null
  /** What a keyword or primitive type is, or the model's description. */
  description?: string | null
  /** Whether DashCraft evaluates the name. */
  supported: boolean
  /** Why DashCraft cannot evaluate it. */
  unsupported?: string | null
}

export interface MHoverOut {
  /** The document revision whose queries were used (with `docId`). */
  documentRevision?: number | null
  /** Absent when there is nothing to describe at the cursor. */
  hover?: MHoverInfo | null
}

export interface MHoverParams {
  /**
   * Describe this document's queries, parameters and tables (`d1`, …). Without it only the
   * text's own names, the library and keywords are described.
   */
  docId?: string | null
  /** The M text: a query or a section document. */
  text: string
  /** The cursor. */
  position: TextPositionIn
}

/** What an M name is. */
export type MNameKind = 'step' | 'parameter' | 'field' | 'member' | 'query' | 'queryParameter' | 'queryFunction' | 'table' | 'function' | 'type' | 'constant' | 'keyword'

/** One parameter of an M signature. */
export interface MParameterOut {
  name: string
  /** `nullable text`; `any` when the function does not say. */
  type: string
  /** May be left out. */
  optional: boolean
  /** Start of `name as type` in `label`, in UTF-16 code units. */
  labelStart: number
  /** End (exclusive), in UTF-16 code units. */
  labelEnd: number
}

/** One M expression a query rename rewrites. */
export interface MRewriteOut {
  /**
   * The object holding the expression, with the names after the rename:
   * `table 'Orders'` (`table 'Orders' partition 'P'` when the table has
   * several partitions) or `expression 'Clean Key'`.
   */
  location: string
  /** `source` (a partition) or `expression` (a shared expression). */
  property: string
  before: string
  after: string
}

export interface MSignatureHelpOut {
  /** The document revision whose queries were used (with `docId`). */
  documentRevision?: number | null
  /** Absent outside a call of a known function, or in a comment. */
  signature?: MSignatureOut | null
}

export interface MSignatureHelpParams {
  /** Resolve calls of this document's function queries (`d1`, …). */
  docId?: string | null
  /** The M text: a query or a section document. */
  text: string
  /** The cursor. */
  position: TextPositionIn
}

/** The function call around the cursor. */
export interface MSignatureOut {
  /** The called name as M writes it (`Table.AddColumn`, `#date`, `#"My Function"`). */
  name: string
  /**
   * `function` for the library and `#date`-style constructors; `step`, `parameter`,
   * `field`, `member` or `queryFunction` for functions of the text or model.
   */
  kind: MNameKind
  /** `Text.Upper(text as nullable text, optional culture as nullable text) as nullable text`. */
  label: string
  /** The return type. */
  returns: string
  /** Whether DashCraft evaluates the function. */
  supported: boolean
  parameters: MParameterOut[]
  /** 0-based index of the argument the cursor is in. */
  argument: number
  /** `argument` when the function has that many parameters; absent past the last one. */
  activeParameter?: number | null
  /** Start of the called name in the text. */
  nameStart: TextPositionOut
  /** End of the called name (exclusive). */
  nameEnd: TextPositionOut
}

export interface MashupConnectionOut {
  kind?: string | null
  path?: string | null
}

export interface MashupOut {
  /** `script`, `template`, `dataflowGen2` or `dataflowCdm`. */
  kind: string
  name?: string | null
  description?: string | null
  culture?: string | null
  section?: string | null
  queries: MashupQueryOut[]
  entities: DataflowEntityOut[]
  connections: MashupConnectionOut[]
}

export interface MashupQueryOut {
  name: string
  group?: string | null
  loadEnabled?: boolean | null
  hidden?: boolean | null
  entity: boolean
  syntaxError: boolean
}

/** A measure definition. */
export interface MeasureDefOut {
  /** Stable document object id for edits. */
  id: number
  name: string
  /** Home table. */
  table: string
  /** DAX expression. */
  expression: string
  formatString?: string | null
  description?: string | null
  displayFolder?: string | null
  isHidden: boolean
}

/**
 * Result of `model.measure.create`, `model.measure.update` and
 * `model.measure.delete`.
 */
export interface MeasureEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  measureId: number
  /** The measure's table. */
  table: string
  /** The measure's name. */
  name: string
  /**
   * `model.measure.delete` only: what refers to the measure (and breaks
   * once it is deleted).
   */
  dependents?: DependentOut[] | null
  /** `model.measure.delete` only: whether this was a dry run. */
  dryRun?: boolean | null
  /**
   * Problems that do not stop the edit (DAX that does not parse,
   * references that cannot be confirmed).
   */
  warnings: string[]
}

export interface MeasureOut {
  name: string
  /** DAX text, verbatim (omitted with `--no-expressions`). */
  expression?: string | null
  formatString?: string | null
  description?: string | null
  isHidden: boolean
  displayFolder?: string | null
}

/** What a measure references (local analysis, not the model's claims). */
export interface MeasureReferences {
  /** Measures reached, transitively (`Table[Measure]`). */
  measures: string[]
  /** Columns with their data types. */
  columns: string[]
  tables: string[]
  /** Relationships touching those tables (`from → to (cardinality, filter)`). */
  relationships: string[]
}

/** The value of one measure. */
export interface MeasureValueOut {
  /** Home table. */
  table: string
  name: string
  /**
   * Raw value: number, string, boolean, ISO date/time text, or `null`
   * (BLANK, or an error).
   */
  value: JsonValue
  /**
   * The value formatted with the format string (`""` for BLANK); absent
   * on error.
   */
  formatted?: string | null
  /** What to show: the formatted value, or `⚠ <error>`. */
  display: string
  formatString?: string | null
  /** Why the measure could not be evaluated. */
  error?: string | null
  /** The error is a DAX feature DashCraft does not implement yet. */
  unsupported: boolean
  /** The measure's DAX expression. */
  dax: string
  hidden: boolean
  displayFolder?: string | null
}

export interface MeasuresValuesOut {
  /** Semantic document revision captured with the query engine snapshot. */
  documentRevision: number
  /** Every measure evaluated without error. */
  ok: boolean
  /** Report name. */
  report?: string | null
  /** Page display name. */
  page?: string | null
  /** Filters applied, and those that could not be (Top N, relative date…). */
  filters: FilterSpecOut
  /**
   * What the values were computed on (tables loaded, failed, never
   * loaded).
   */
  data: RefreshCounts
  /**
   * Every measure, in model order; failures carry `error` and `⚠` in
   * `display`, with their DAX.
   */
  measures: MeasureValueOut[]
}

export interface MeasuresValuesParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Evaluate under this report's report-level filters. */
  report?: string | null
  /** Also apply this page's filters. */
  page?: string | null
  /** Extra column filters (AND). */
  filters?: ColumnFilterParam[]
}

/** A visual moved or resized with its group. */
export interface MemberPositionOut {
  visual: string
  position: PositionOut
}

export interface MobileRectDto {
  name: string
  x: number
  y: number
  width: number
  height: number
  z: number
  tabOrder?: number | null
  hidden: boolean
}

export interface MobileRectParam {
  name: string
  x: number
  y: number
  width: number
  height: number
  z?: number | null
  tabOrder?: number | null
  hidden?: boolean
}

export interface ModelCalcGroupCreateParams {
  docId: string
  name: string
  columnName?: string | null
  precedence?: number | null
  items?: CalcItemIn[]
}

export interface ModelCalcGroupUpdateParams {
  docId: string
  table: string
  precedence?: number | null
  noSelectionExpression?: string | null
  multipleOrEmptySelectionExpression?: string | null
  items: CalcItemIn[]
}

export interface ModelChangeDetectionGetParams {
  docId: string
}

export interface ModelChangeDetectionOut {
  docId: string
  enabled: boolean
  measure?: string | null
  refreshIntervalSeconds?: number | null
  revision?: number | null
}

export interface ModelChangeDetectionSetParams {
  docId: string
  enabled: boolean
  measure?: string | null
  refreshIntervalSeconds?: number | null
}

export interface ModelColumnSetDataTypeParams {
  docId: string
  columnId?: number | null
  table?: string | null
  column?: string | null
  dataType: DataTypeParam
}

export interface ModelColumnSetSortByColumnParams {
  docId: string
  columnId?: number | null
  table?: string | null
  column?: string | null
  /** Target column name in the same table, or `null` to clear. */
  sortByColumn?: string | null
}

export interface ModelColumnSetSummarizeByParams {
  docId: string
  columnId?: number | null
  table?: string | null
  column?: string | null
  summarizeBy?: SummarizeByParam | null
}

export interface ModelDataGroupCreateParams {
  docId: string
  columnId?: number | null
  table?: string | null
  column?: string | null
  name?: string | null
  spec: DataGroupSpecParam
}

export interface ModelDataGroupUpdateParams {
  docId: string
  columnId?: number | null
  table?: string | null
  column?: string | null
  name?: string | null
  spec: DataGroupSpecParam
}

export interface ModelEnableLocalModelingOut {
  docId: string
  hasLocalModel: boolean
  convertedReports: number
  revision: number
}

export interface ModelEnableLocalModelingParams {
  docId: string
  modelName?: string | null
  datasetPath?: string | null
}

/** Model documentation format. */
export type ModelFormat = 'json' | 'markdown'

export interface ModelItemOut {
  path: string
  /** `tmdl`, `bim` or `unknown`. */
  flavour: string
  hasCacheAbf: boolean
  displayName?: string | null
}

export interface ModelMeasureCreateQuickOut {
  expression: string
  formatString?: string | null
  edit?: DocumentEditOut | null
}

export interface ModelMeasureCreateQuickParams {
  docId: string
  templateId: string
  table: string
  name: string
  base: FieldRefIn
  category?: FieldRefIn | null
  date?: FieldRefIn | null
  second?: FieldRefIn | null
  filterValue?: string | null
  periods?: number | null
  displayFolder?: string | null
  /** When `true`, returns the generated DAX without creating the measure. */
  previewOnly?: boolean
}

export interface ModelMeasureMoveParams {
  docId: string
  measureId?: number | null
  table?: string | null
  measure?: string | null
  /** Destination home table name or `toTableId`. */
  toTable?: string | null
  toTableId?: number | null
}

export interface ModelMeasuresOut {
  measures: MeasureDefOut[]
}

export interface ModelMeasuresParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Only the measures of this table. */
  table?: string | null
}

export interface ModelObjectSetDataCategoryParams {
  docId: string
  objectId?: number | null
  table?: string | null
  column?: string | null
  measure?: string | null
  /** Data category (e.g. `WebUrl`, `City`, `Country`, `Time`) or `null` to clear. */
  dataCategory?: string | null
}

export interface ModelObjectSetFormatParams {
  docId: string
  objectId?: number | null
  table?: string | null
  column?: string | null
  measure?: string | null
  format: StructuredFormatParam
}

export interface ModelOut {
  name: string
  description?: string | null
  culture?: string | null
  compatibilityLevel?: number | null
  /** Where the model definition was read from. */
  source?: ModelSourceOut | null
  tables: TableOut[]
  relationships: RelationshipOut[]
  /** Named expressions: M queries and parameters (`isParameter`). */
  expressions: ExpressionOut[]
  roles: RoleOut[]
  /** PBIP `.pbi/cache.abf` of this model folder (schema summary). */
  cacheAbf?: CacheAbfOut | null
}

export interface ModelParameterCreateFieldsParams {
  docId: string
  name: string
  fields: FieldParamItemIn[]
  addSlicer?: boolean
  report?: string | null
  page?: string | null
}

export interface ModelParameterCreateNumericRangeParams {
  docId: string
  name: string
  dataType?: NumericParamType | null
  min: number
  max: number
  increment: number
  defaultValue?: number | null
  addSlicer?: boolean
  report?: string | null
  page?: string | null
}

export interface ModelParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Include DAX and M text (default `true`). */
  includeExpressions?: boolean | null
}

export interface ModelRelationshipAutodetectOut {
  candidates: DetectedRelationshipOut[]
  createdCount: number
  edit?: DocumentEditOut | null
}

export interface ModelRelationshipAutodetectParams {
  docId: string
  /** When `true` (default), creates the detected non-conflicting relationships. */
  apply?: boolean
}

/**
 * A relationship with its stable id (for `model.relationship.delete` and
 * `model.dependencies`).
 */
export interface ModelRelationshipOut {
  relationshipId: number
  name: string
  /** The many side (TOM `fromColumn`). */
  from: ColumnRefOut
  /** The one side (TOM `toColumn`). */
  to: ColumnRefOut
  /** `many` or `one`. */
  fromCardinality: string
  /** `many` or `one`. */
  toCardinality: string
  /** `oneDirection`, `bothDirections` or `automatic`. */
  crossFilteringBehavior: string
  isActive: boolean
  /** `oneDirection`, `bothDirections` or `none`. */
  securityFilteringBehavior: string
}

export interface ModelRelationshipsOut {
  relationships: ModelRelationshipOut[]
}

export interface ModelSensitivityGetParams {
  docId: string
}

export interface ModelSensitivityOut {
  docId: string
  labelId?: string | null
  labelName?: string | null
  description?: string | null
  revision?: number | null
}

export interface ModelSensitivitySetParams {
  docId: string
  labelId?: string | null
  labelName?: string | null
  description?: string | null
}

export interface ModelSourceOut {
  /** `tmdl`, `tmsl` or `abf`. */
  kind: string
  /** Model folder relative to the opened folder/archive (`""` = root). */
  folder: string
}

export interface ModelStatusOut {
  /** `local`, `remote` (e.g. `byConnection`) or `missing`. */
  status: string
  description?: string | null
}

export interface ModelTableCreateDateTableParams {
  docId: string
  /** Table name (default `Date`). */
  name?: string | null
  /** Inclusive start year (when omitted, uses `CALENDARAUTO`). */
  startYear?: number | null
  /** Inclusive end year (used with `startYear`). */
  endYear?: number | null
  calendarOptions?: CalendarOptionsParam | null
}

export interface ModelTableMarkAsDateTableParams {
  docId: string
  tableId?: number | null
  table?: string | null
  /** DateTime column name to mark as the date key, or `null` to unmark. */
  dateColumn?: string | null
  calendarOptions?: CalendarOptionsParam | null
}

/** A model table with its loaded data. */
export interface ModelTableOut {
  name: string
  description?: string | null
  isHidden: boolean
  /** `regular`, `calculatedTable`, `calculationGroup`, `remote`. */
  kind: string
  dataCategory?: string | null
  columns: ColumnOut[]
  /** Measure names (`model.measures` has their DAX). */
  measures: string[]
  partitions: PartitionOut[]
  hierarchies: HierarchyOut[]
  /** Rows loaded (0 before a refresh). */
  rows: number
  /** Data has been loaded. */
  loaded: boolean
}

export interface ModelTableUpdateDateTableParams {
  docId: string
  tableId?: number | null
  table?: string | null
  dateColumn?: string | null
  calendarOptions?: CalendarOptionsParam | null
}

export interface ModelTablesOut {
  tables: ModelTableOut[]
}

export interface MoveVisualParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name (see `report.visuals`). */
  visual: string
  /** New left edge (page units, as in `report.visuals`); unchanged when absent. */
  x?: number | null
  /** New top edge; unchanged when absent. */
  y?: number | null
}

export interface NavigatorItemOut {
  name: string
  kind: string
  columns: QueryColumnOut[]
  rows: JsonValue[][]
  mExpression: string
}

export type NoParams = { [key: string]: never }

export type NumericParamType = 'int64' | 'double' | 'decimal'

/**
 * Result of `model.column.delete`, `model.table.delete` and
 * `model.hierarchy.delete`.
 */
export interface ObjectDeleteOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  objectId: number
  /** `column`, `table` or `hierarchy`. */
  kind: string
  /** The table, or the column's or hierarchy's table. */
  table: string
  name: string
  dryRun: boolean
  /**
   * What refers to the object and breaks once it is deleted (DAX,
   * report fields). A table's own measures, columns and expressions go
   * with it and are not listed.
   */
  dependents: DependentOut[]
  /**
   * `model.table.delete`: what is deleted with the table (relationships
   * that join it, role row filters on it).
   */
  removed: string[]
  /**
   * References that cannot be confirmed (DAX that does not parse,
   * ambiguous unqualified names, M queries naming a table).
   */
  warnings: string[]
}

/** One added, removed or changed object. */
export interface ObjectDiffOut {
  kind: DiffKindOut
  /**
   * A readable path: `Orders`, `Orders[Total Sales]`,
   * `Orders[Store ID] -> Stores[Store ID]`, `<report>/<page>`,
   * `<report>/<page>/<visual name>`, …
   */
  path: string
  change: DiffChangeOut
  /**
   * The differing properties (changed), or all of them (added, removed;
   * children included).
   */
  properties: PropertyDiffOut[]
  /** Where the object is in what the document is compared with. */
  before?: OriginOut | null
  /** Where the object is in the document's source files. */
  after?: OriginOut | null
  /**
   * The object as text on each side: TMDL for model objects (as DashCraft
   * writes them, so only content differs); for report objects of a PBIR
   * report its file (`report.json`, `page.json`, `visual.json`) as a save
   * writes it, else the JSON of its properties; a changed table, report or
   * page leaves out its children listed on their own. Each side is cut
   * after 200 lines.
   */
  snippet?: SnippetOut | null
}

/**
 * The error of a command: a stable [`code`](OpErrorCode), a user-facing
 * message and optional structured details.
 */
export interface OpError {
  code: OpErrorCode
  message: string
  /**
   * Structured details (e.g. the failing DAX, the candidates of an
   * ambiguous name).
   */
  data?: JsonValue
}

/**
 * Stable error codes. The string form (`invalidParams`, …) is part of the
 * command contract: it never changes for an existing code; new codes may
 * be added.
 */
export type OpErrorCode = 'invalidParams' | 'unknownCommand' | 'notFound' | 'noDocument' | 'unsupported' | 'pathDenied' | 'io' | 'query' | 'cancelled' | 'busy' | 'internal' | 'conflict'

/** Optimization preset mode (`Optimize → Optimization presets`). */
export type OptimizationPreset = 'interactivity' | 'queryReduction' | 'customize'

export interface OptimizationPresetOut {
  edit: DocumentEditOut
  preset: OptimizationPreset
  crossHighlightingDisabled: boolean
  slicerApplyButton: boolean
  filterApplyButton: boolean
  filterPaneApplyAll: boolean
}

export interface OriginOut {
  /** File relative to the opened folder/archive. */
  path: string
  line?: number | null
  /** JSON pointer inside the file. */
  pointer?: string | null
}

export interface OtherItemOut {
  path: string
  itemType: string
}

export interface PageBindingFieldInput {
  table: string
  field: string
  fieldKind?: string | null
  asAggregation?: boolean | null
}

export type PageBindingTypeParam = 'normal' | 'tooltip' | 'drillthrough'

export interface PageCanvasLayerParam {
  color?: string | null
  transparency?: number | null
  extra?: { [key: string]: never } | null
}

export interface PageCreateParams {
  docId: string
  report?: string | null
  displayName?: string | null
  width?: number | null
  height?: number | null
  index?: number | null
}

export interface PageDeleteParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
}

export interface PageDuplicateParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  displayName?: string | null
}

/** Result of a document edit or history operation. */
export interface PageEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  pageId: number
  pageName: string
  displayName: string
}

export interface PageFormatSetParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  card: string
  property: string
  value?: JsonValue
  isColor?: boolean
}

export interface PageGetMobileLayoutParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
}

/** A page of a report. */
export interface PageInfoOut {
  /** 1-based position. */
  index: number
  /** Internal name. */
  name: string
  displayName: string
  width: number
  height: number
  isHidden: boolean
  /** The report opens on this page. */
  active: boolean
  visuals: number
  /** Page-level filters. */
  filters: number
}

export interface PageMobileLayoutOut {
  page: string
  placed: MobileRectDto[]
  unplacedVisualIds: string[]
  canvasWidth: number
  canvasHeight: number
  viewportHeight: number
  maxCanvasHeight: number
}

export interface PageOut {
  /** Internal name (PBIR folder name / ID). */
  name: string
  displayName: string
  width: number
  height: number
  /** `FitToPage`, `FitToWidth` or `ActualSize`. */
  displayOption: string
  isHidden: boolean
  filters: FilterOut[]
  visuals: VisualOut[]
}

export interface PageParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report (default: the first). */
  report?: string | null
  /**
   * Page: internal name, display name, 1-based index or a unique part of
   * the display name. Default: the active page.
   */
  page?: string | null
}

export interface PageRenameParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  displayName: string
}

export interface PageReorderParams {
  docId: string
  report?: string | null
  pageOrder: number[]
}

export interface PageSetBindingParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  bindingType: PageBindingTypeParam
  fields?: PageBindingFieldInput[]
  crossReport?: boolean | null
  keepAllFilters?: boolean | null
}

export interface PageSetCanvasParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  preset?: PageSizePresetParam | null
  width?: number | null
  height?: number | null
  background?: PageCanvasLayerParam | null
  wallpaper?: PageCanvasLayerParam | null
}

export interface PageSetMobileLayoutParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  /** Mobile layout JSON (`{ visuals: [{ name, x, y, width, height, hidden }] }`), or null to clear. */
  layout?: JsonValue
  /** Placed mobile rectangles (alternative to `layout`). */
  placed?: MobileRectParam[] | null
  /** Automatically stack visible visuals in desktop reading order. */
  autoStack?: boolean
  /** Account for stylable visual header height during `autoStack` (default `true`). */
  stylableHeader?: boolean | null
}

export interface PageSetVisibilityParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  hidden: boolean
}

export type PageSizePresetParam = '16:9' | '4:3' | 'letter' | 'tooltip' | 'custom'

export interface PaginatedReportOut {
  /** RDL schema, e.g. `2016/01`. */
  schema?: string | null
  description?: string | null
  author?: string | null
  dataSources: RdlDataSourceOut[]
  datasets: RdlDataSetOut[]
  parameters: RdlParameterOut[]
  sections: RdlSectionOut[]
  embeddedImages: string[]
  itemCount: number
  truncated: boolean
}

export interface ParsePeopleOut {
  /**
   * `names` (a people list), `empty` (blank or an empty list) or
   * `unparsed` (not a people list; `display` is the trimmed text).
   */
  outcome: string
  /** `First Last` per person. */
  names: string[]
  /** What the "Parse people field" column shows: names joined with `; `. */
  display: string | null
}

export interface ParsePeopleParams {
  /**
   * One exported people-picker cell: a Python-style list of dicts, e.g.
   * `[{'firstName': 'Ada', 'lastName': 'Lovelace'}]`.
   */
  text: string
}

export interface PartitionOut {
  name: string
  /**
   * Source kind: `m`, `calculated`, `entity`, `query`, or another TMDL
   * source keyword.
   */
  kind: string
  /** `import`, `directQuery`, `dual`, `directLake` or `default`. */
  mode: string
  /** M, DAX or native query text (omitted with `--no-expressions`). */
  expression?: string | null
  queryGroup?: string | null
  /** Entity partitions: the remote entity name. */
  entityName?: string | null
  /** Entity partitions: the named expression holding the source. */
  expressionSource?: string | null
}

export interface PasteOffset {
  /** Horizontal offset in page units. */
  x: number
  /** Vertical offset in page units. */
  y: number
}

export interface PasteVisualsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Target report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Target page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** Optional structured clipboard payload; defaults to the workspace clipboard. */
  payload?: ClipboardPayload | null
  /** Explicit position delta (page units). Default: `+16, +16` cascade on the same source page, `0, 0` elsewhere. */
  offset?: PasteOffset | null
  /** Explicit names to assign to the pasted visuals (must match `payload.visuals.len()`). */
  names?: string[] | null
}

export interface PathParams {
  /** File or folder. */
  path: string
}

export interface PeoplePreviewOut {
  /** Table name (model spelling). */
  table: string
  /** Column name (stored spelling). */
  column: string
  /** The name `data.addDerivedColumn` should use: `<column> (parsed)`. */
  newColumn: string
  rows: number
  /** Cells parsed into names. */
  names: number
  /** Non-empty cells that are not a people list (shown trimmed). */
  unparsed: number
  /** Blank cells and empty lists. */
  empty: number
  /** Distinct non-empty values in storage order, with their parsed form. */
  samples: PeopleSampleOut[]
}

/** One distinct value of a people preview. */
export interface PeopleSampleOut {
  /** The cell text (cut at 2000 characters). */
  raw: string
  /** What the parsed column shows (`First Last; …`, or the trimmed text). */
  parsed: string | null
  /** `names` or `unparsed`. */
  outcome: string
}

/** Result of `report.state.persist`. */
export interface PersistStateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** The slicers (visual names) whose applied selection is now saved. */
  visuals: string[]
  /** The filter cards (filter names) whose condition is now saved. */
  filters: string[]
  /** Selections and filters that cannot be saved, with the reason. */
  skipped: string[]
}

export interface PersistStateParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
}

export interface PositionOut {
  x: number
  y: number
  z: number
  width: number
  height: number
  tabOrder?: number | null
}

export interface PreviewLocalSourceOut {
  kind: string
  path: string
  items: NavigatorItemOut[]
}

export interface PreviewLocalSourceParams {
  docId: string
  /** `csv`, `excel`, `json`, `xml`, `parquet`, `folder`, `pdf`. */
  kind: string
  path: string
  maxRows?: number | null
}

export interface PreviewPeopleParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Table name (case-insensitive). */
  table: string
  /** A text column of the table (case-insensitive). */
  column: string
  /** Distinct samples returned (default 50, at most 200). */
  limit?: number
}

export interface PrivacySourceOut {
  sourceKey: string
  kind: string
  displayName: string
  level: string
}

export interface ProjectionAddParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  role: string
  table: string
  field: string
  isMeasure?: boolean | null
  aggregation?: AggregationParam | null
  displayName?: string | null
  index?: number | null
}

export interface ProjectionMoveParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  fromRole: string
  fromIndex: number
  toRole: string
  toIndex?: number | null
}

export interface ProjectionRemoveParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  role: string
  index?: number | null
  queryRef?: string | null
}

export interface ProjectionRenameParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  role: string
  index: number
  displayName?: string | null
}

export interface ProjectionSetAggregationParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  role: string
  index: number
  aggregation?: AggregationParam | null
}

/**
 * One property of a compared object, as serialized by `inspect --json`
 * style outputs; a side is absent where the property (or the object) is.
 */
export interface PropertyDiffOut {
  /** camelCase property name (`expression`, `formatString`, `position`, …). */
  name: string
  /** The value in what the document is compared with. */
  before?: JsonValue
  /** The value in the document. */
  after?: JsonValue
}

/** The kind of a provider (which adapter talks to it). */
export type ProviderKind = 'openAiCompatible' | 'azureOpenAi' | 'ollama' | 'mock'

/** One configured provider. Never holds a key. */
export interface ProviderSettings {
  /**
   * Stable id (`[a-z0-9][a-z0-9_-]*`, at most 64): consents and the
   * keychain account (`ai:<id>`) refer to it.
   */
  id: string
  kind: ProviderKind
  /**
   * Base URL. Defaults: OpenAI-compatible `https://api.openai.com/v1`,
   * Ollama `http://127.0.0.1:11434`; required for Azure
   * (`https://<resource>.openai.azure.com`). Must be `https` unless the
   * host is this machine or `allowHttp` is set.
   */
  endpoint?: string | null
  /** Model name (OpenAI-compatible, Ollama). */
  model?: string | null
  /** Azure deployment name. */
  deployment?: string | null
  /** Azure `api-version` (default `2024-10-21`). */
  apiVersion?: string | null
  /** How to ask for JSON (default `jsonSchema`). */
  structuredOutput?: StructuredOutput | null
  /**
   * Allow plain `http` to a host that is not this machine (e.g. a LAN
   * vLLM server). Requests and keys then travel unencrypted.
   */
  allowHttp?: boolean
  /** Display name. */
  label?: string | null
}

/** A configured provider (never its key). */
export interface ProviderStatus {
  id: string
  kind: ProviderKind
  label?: string | null
  /** Base URL (`null` if invalid). */
  endpoint?: string | null
  /** `host[:port]`: what consents bind to. */
  endpointHost?: string | null
  /** The endpoint is this machine (data does not leave it). */
  local: boolean
  model?: string | null
  /** Where its API key would come from (never the key). */
  apiKey: KeySource
  isDefault: boolean
  /** Capabilities with a consent for this provider and endpoint. */
  consented: Capability[]
}

export interface QnaReviewedTerm {
  phrase: string
  targetTable: string
  targetField: string
}

export interface QnaSchemaExportYamlOut {
  culture: string
  yaml: string
}

export interface QnaSchemaGetParams {
  docId: string
  culture?: string | null
}

export interface QnaSchemaImportYamlParams {
  docId: string
  culture?: string | null
  yaml: string
}

export interface QnaSchemaOut {
  culture: string
  synonyms: QnaSynonymEntry[]
  reviewedTerms: QnaReviewedTerm[]
  rawMetadata?: string | null
}

export interface QnaSchemaUpdateParams {
  docId: string
  culture?: string | null
  synonyms?: QnaSynonymEntry[]
  reviewedTerms?: QnaReviewedTerm[]
}

export interface QnaSynonymEntry {
  table: string
  field?: string | null
  terms: string[]
}

export interface QueryAddConditionalColumnParams {
  docId: string
  query: string
  newColumnName: string
  clauses: ConditionalClauseParam[]
  elseValue: string
  elseIsColumn?: boolean
}

export interface QueryAddIndexColumnParams {
  docId: string
  query: string
  newColumnName?: string | null
  start?: number | null
  increment?: number | null
}

export interface QueryAppendOut {
  revision: number
  queryName: string
  stepName: string
  mExpression: string
}

export interface QueryAppendParams {
  docId: string
  queries: string[]
  asNewQuery?: string | null
}

export interface QueryApplyTransformOut {
  mExpression: string
  steps: QueryStepOut[]
}

export interface QueryApplyTransformParams {
  mExpression: string
  transform: JsonValue
}

export interface QueryCloneOut {
  revision: number
  queryName: string
}

export interface QueryCloneParams {
  docId: string
  sourceQuery: string
  newName: string
}

export interface QueryCloseAndApplyOut {
  revision: number
  refreshedTables: string[]
  totalErrorRows: number
  errors: CloseAndApplyTableErrorOut[]
}

export interface QueryCloseAndApplyParams {
  docId: string
  applyChanges: boolean
  snapshotRevision?: number | null
}

export interface QueryColumnFromExamplesInferOut {
  inferredMExpression: string
  previewValues: Array<string | null>
  confidence: number
}

export interface QueryColumnFromExamplesInferParams {
  docId: string
  query: string
  sourceColumns?: string[] | null
  examples: ColumnExampleParam[]
}

export interface QueryColumnOut {
  name: string
  dataType: string
}

export interface QueryColumnProfileOut {
  name: string
  dataType: string
  totalRows: number
  validCount: number
  errorCount: number
  emptyCount: number
  distinctCount: number
  uniqueCount: number
  min?: string | null
  max?: string | null
  average?: number | null
  topValues: QueryValueCountOut[]
}

export interface QueryCreateOut {
  id: number
  name: string
  revision: number
}

export interface QueryCreateParams {
  docId: string
  name: string
  mExpression?: string | null
  isParameter?: boolean
  parameterType?: string | null
  description?: string | null
  queryGroup?: string | null
}

export interface QueryDeleteOut {
  name: string
  revision: number
}

export interface QueryDeleteParams {
  docId: string
  name: string
}

export interface QueryDepEdgeOut {
  from: string
  to: string
}

export interface QueryDepNodeOut {
  id: string
  kind: string
  loadEnabled: boolean
  queryGroup?: string | null
  sourceKind?: string | null
  sourcePath?: string | null
}

export interface QueryDependenciesOut {
  nodes: QueryDepNodeOut[]
  edges: QueryDepEdgeOut[]
}

export interface QueryDependenciesParams {
  docId: string
}

export interface QueryEnterDataOut {
  table: string
  rows: number
  mExpression: string
  revision: number
}

export interface QueryEnterDataParams {
  docId: string
  tableName: string
  columns: EnterDataColumnParam[]
  rows: JsonValue[][]
}

export interface QueryEntryOut {
  id: number
  name: string
  /** `table` (M-partitioned table) or `expression` (shared query / parameter). */
  targetKind: string
  enableLoad: boolean
  includeInReportRefresh: boolean
  isParameter: boolean
  parameterType?: string | null
  queryGroup?: string | null
  description?: string | null
  mExpression: string
  meta?: string | null
  steps: QueryStepOut[]
}

export interface QueryErrorsListOut {
  tables: TableLoadErrorsOut[]
}

export interface QueryErrorsListParams {
  docId: string
  query?: string | null
}

export interface QueryFuzzyMergeParam {
  threshold?: number | null
  ignoreCase?: boolean | null
  ignoreSpace?: boolean | null
  numberOfMatches?: number | null
  similarityColumnName?: string | null
  culture?: string | null
  transformationTable?: string | null
}

export type QueryGroupAction = 'create' | 'rename' | 'delete'

export interface QueryGroupManageOut {
  revision: number
  groups: QueryGroupOut[]
}

export interface QueryGroupManageParams {
  docId: string
  action: QueryGroupAction
  folder: string
  newFolder?: string | null
  description?: string | null
}

export interface QueryGroupOut {
  id: number
  folder: string
  description?: string | null
}

export interface QueryListOut {
  queries: QueryEntryOut[]
  groups: QueryGroupOut[]
}

export interface QueryListParams {
  docId: string
}

export type QueryMergeJoinKindParam = 'leftOuter' | 'rightOuter' | 'fullOuter' | 'inner' | 'leftAnti' | 'rightAnti'

export interface QueryMergeOut {
  revision: number
  queryName: string
  stepName: string
  mExpression: string
}

export interface QueryMergeParams {
  docId: string
  leftQuery: string
  rightQuery: string
  leftKeys: string[]
  rightKeys: string[]
  joinKind: QueryMergeJoinKindParam
  newColumnName?: string | null
  fuzzy?: QueryFuzzyMergeParam | null
  asNewQuery?: string | null
}

export type QueryPivotAggregationParam = 'sum' | 'count' | 'min' | 'max' | 'avg' | 'median' | 'dontAggregate'

export interface QueryPivotParams {
  docId: string
  query: string
  namesColumn: string
  valuesColumn: string
  aggregation: QueryPivotAggregationParam
  pivotValues?: string[] | null
}

export interface QueryPreviewOut {
  valueKind: string
  columns: QueryColumnOut[]
  rows: JsonValue[][]
  totalRowsSeen: number
  truncated: boolean
  profiles: QueryColumnProfileOut[]
  scalarText?: string | null
  evaluatedM: string
}

export interface QueryPreviewParams {
  docId: string
  mExpression: string
  stepName?: string | null
  maxRows?: number | null
  includeProfiles?: boolean
}

export interface QueryPrivacyListParams {
  docId: string
}

export interface QueryPrivacyOut {
  revision: number
  globalMode: string
  sources: PrivacySourceOut[]
}

export interface QueryPrivacySetParams {
  docId: string
  sourceKey?: string | null
  level?: string | null
  globalMode?: string | null
}

export interface QuerySetPropertiesOut {
  revision: number
  queryName: string
  targetKind: string
  enableLoad: boolean
  includeInReportRefresh: boolean
}

export interface QuerySetPropertiesParams {
  docId: string
  query: string
  queryGroup?: string | null
  enableLoad?: boolean | null
  includeInReportRefresh?: boolean | null
  description?: string | null
}

export interface QueryStepMutationOut {
  revision: number
  stepName: string
  mExpression: string
}

export interface QueryStepOut {
  name: string
  formula: string
  index: number
}

export interface QueryStepsOut {
  steps: QueryStepOut[]
}

export interface QueryStepsParams {
  mExpression: string
}

export type QueryUnpivotModeParam = 'selected' | 'other' | 'onlySelected'

export interface QueryUnpivotParams {
  docId: string
  query: string
  mode: QueryUnpivotModeParam
  columns: string[]
  attributeName?: string | null
  valueName?: string | null
}

export interface QueryUpdateOut {
  name: string
  revision: number
}

export interface QueryUpdateParams {
  docId: string
  name: string
  mExpression: string
  meta?: string | null
  description?: string | null
  queryGroup?: string | null
}

export interface QueryValueCountOut {
  value: string
  count: number
}

export interface QuickTemplateOut {
  id: string
  category: string
  name: string
  description: string
  needsCategory: boolean
  needsDate: boolean
  needsSecond: boolean
  needsFilterValue: boolean
  needsPeriods: boolean
}

export interface QuickTemplatesOut {
  templates: QuickTemplateOut[]
}

/**
 * A bound of `canvas.setRange`: a number, or an ISO date (`2025-03-01`)
 * or OADate day number for date fields.
 */
export type RangeBound = number | string

/**
 * A range slicer's geometry and bounds; values are numbers, or OADate days
 * (days since 1899-12-30) for dates.
 */
export interface RangeOut {
  /** Lower bound box (not in "Before" mode). */
  lowBox: RectOut | null
  /** Upper bound box (not in "After" mode). */
  highBox: RectOut | null
  /** Slider track; the handles sit on its vertical middle. */
  track: RectOut | null
  /** The field's smallest and largest value. */
  min: number | null
  max: number | null
  /** The current bounds (the data range when unset). */
  low: number | null
  high: number | null
  lowText: string
  highText: string
  /** A date field: values are OADate days. */
  isDate: boolean
  /** A whole-number field. */
  integer: boolean
}

export interface RdlDataSetOut {
  name: string
  dataSource?: string | null
  commandType?: string | null
  /** Query text (omitted with `--no-expressions`). */
  commandText?: string | null
  sharedReference?: string | null
  fields: RdlFieldOut[]
  queryParameters: RdlQueryParameterOut[]
  filters: number
}

export interface RdlDataSourceOut {
  name: string
  dataProvider?: string | null
  /** Always `<redacted>` when the source embeds one. */
  connectionString?: string | null
  sharedReference?: string | null
  integratedSecurity?: boolean | null
}

export interface RdlFieldOut {
  name: string
  dataField?: string | null
  /** Calculated field expression (omitted with `--no-expressions`). */
  value?: string | null
  typeName?: string | null
}

export interface RdlItemOut {
  /** `tablix`, `textbox`, `chart`, `image`, `rectangle`, `subreport`, … */
  kind: string
  name: string
  dataset?: string | null
  /** Textbox text (omitted with `--no-expressions`). */
  value?: string | null
  reportName?: string | null
  children: RdlItemOut[]
}

export interface RdlParameterOut {
  name: string
  dataType?: string | null
  prompt?: string | null
  nullable: boolean
  allowBlank: boolean
  multiValue: boolean
  hidden: boolean
  defaultValues: string[]
  defaultDataset?: string | null
  validValuesDataset?: string | null
  validValues: number
}

export interface RdlQueryParameterOut {
  name: string
  /** Omitted with `--no-expressions`. */
  value?: string | null
}

export interface RdlSectionOut {
  pageWidth?: string | null
  pageHeight?: string | null
  body: RdlItemOut[]
  header: RdlItemOut[]
  footer: RdlItemOut[]
}

/** A calculated table or column an edit recomputed over the loaded data. */
export interface RecalculatedOut {
  /** The calculated table's or column's id. */
  objectId: number
  table: string
  /** The calculated column; absent for a calculated table. */
  column?: string | null
  durationMs: number
  /**
   * A failed one has no values (the table is empty, the column has no
   * data) until an edit or a refresh computes it again.
   */
  status: StatusOut
}

/** One persisted recent data source entry (`Home → Recent sources`). */
export interface RecentSourceEntry {
  id: string
  kind: string
  path: string
  title: string
  tooltip: string
  lastUsedRfc3339: string
  item?: string | null
}

export interface RecentSourcesClearOut {
  sources: RecentSourceEntry[]
}

export type RecentSourcesClearParams = { [key: string]: never }

export interface RecentSourcesListOut {
  sources: RecentSourceEntry[]
}

export type RecentSourcesListParams = { [key: string]: never }

export interface RecentSourcesRemoveOut {
  removed: boolean
  sources: RecentSourceEntry[]
}

export interface RecentSourcesRemoveParams {
  id: string
}

export interface RecoveryDiscardOut {
  recoveryId: string
  /** `false` when there was no such journal. */
  discarded: boolean
}

export interface RecoveryIdParams {
  /** A recovery id from `doc.recovery.list`. */
  recoveryId: string
}

/**
 * A recovery journal: the unsaved edits of a document that was not saved,
 * reloaded or closed (DashCraft stopped unexpectedly).
 */
export interface RecoveryJournalOut {
  /** The id to pass to `doc.recovery.restore` and `doc.recovery.discard`. */
  recoveryId: string
  /** The document's path. */
  path?: string | null
  /** The document still exists at `path`. */
  sourceExists: boolean
  /** When the first edit was journaled (RFC 3339, UTC). */
  created?: string | null
  /** When the last edit was journaled (RFC 3339, UTC). */
  updated?: string | null
  /** Journaled commands (edits, undos and redos). */
  edits: number
  /** What the last edit did (its undo label). */
  lastEdit?: string | null
  /** Why it cannot be restored (unreadable, written by a newer DashCraft). */
  problem?: string | null
}

export interface RecoveryListOut {
  /** Recovery is on in this workspace. */
  enabled: boolean
  /** The journal folder (in the per-user data folder, never in a project). */
  location?: string | null
  /** Journals not held by an open document, oldest first. */
  journals: RecoveryJournalOut[]
}

export interface RecoveryRestoreOut {
  recoveryId: string
  /** The reopened document with the recovered edits (unsaved). */
  docId: string
  document: DocSummary
  /** Journaled commands. */
  edits: number
  /** Commands replayed; fewer than `edits` when one failed. */
  replayed: number
  /**
   * The command that failed; the document keeps the edits before it and
   * the journal is kept (discard it explicitly).
   */
  failed?: ReplayFailureOut | null
  /** The document revision after the replay. */
  revision: number
  /** The document has unsaved edits. */
  dirty: boolean
}

/**
 * A rectangle in page units (canvas pixels at 100% zoom without a
 * viewport).
 */
export interface RectOut {
  x: number
  y: number
  width: number
  height: number
}

/** Table counts of a refresh (or of the data loaded so far). */
export interface RefreshCounts {
  /** Tables in scope. */
  tables: number
  /** Tables whose steps all succeeded. */
  ok: number
  /** Tables with a failed step (the table or a calculated column). */
  failed: number
  /** Tables not attempted (or, for data status, not loaded yet). */
  skipped: number
}

export type RefreshModeParam = 'schemaAndData' | 'schemaOnly' | 'dataOnly'

/** Result of `data.refresh` and `data.loadCsv`. */
export interface RefreshOut {
  /** Every table and calculated column in scope succeeded. */
  ok: boolean
  /**
   * The data source used: `auto`, `query` or `cache` (`manual` for CSV
   * loads).
   */
  source: string
  durationMs: number
  summary: RefreshCounts
  /** Tables in scope, in model order. */
  tables: TableRefreshOut[]
  /** Session derived columns after the run, with their status. */
  derived: DerivedColumnOut[]
  /** Refresh diagnostics (cycles, decoder notes, CSV conversion warnings). */
  diagnostics: DiagnosticOut[]
  /** The data generation after the run. */
  generation: number
}

/**
 * Result of `model.relationship.create`, `model.relationship.update` and
 * `model.relationship.delete`.
 */
export interface RelationshipEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  relationshipId: number
  /** The relationship's name (a GUID unless one was given). */
  name: string
  /** The from column (usually the many side). */
  from: ColumnParam
  /** The to column (usually the one side). */
  to: ColumnParam
  /** `many` or `one` (after the edit; before it for a delete). */
  fromCardinality: string
  /** `many` or `one`. */
  toCardinality: string
  /** `oneDirection`, `bothDirections` or `automatic`. */
  crossFilteringBehavior: string
  /** `oneDirection`, `bothDirections` or `none`. */
  securityFilteringBehavior: string
  isActive: boolean
  /**
   * `model.relationship.delete` only: the DAX whose `USERELATIONSHIP`
   * or `CROSSFILTER` calls name the relationship.
   */
  dependents?: DependentOut[] | null
  /** `model.relationship.delete` only: whether this was a dry run. */
  dryRun?: boolean | null
  /**
   * Problems that do not stop the edit: what the engine finds in the
   * loaded data (duplicate keys on the one side, differing key types,
   * ambiguous filter paths), references that cannot be confirmed.
   */
  warnings: string[]
}

export interface RelationshipOut {
  name: string
  /** The many side (TOM `fromColumn`). */
  from: ColumnRefOut
  /** The one side (TOM `toColumn`). */
  to: ColumnRefOut
  /** `many` or `one`. */
  fromCardinality: string
  /** `many` or `one`. */
  toCardinality: string
  /** `oneDirection`, `bothDirections` or `automatic`. */
  crossFilteringBehavior: string
  isActive: boolean
  /** `oneDirection`, `bothDirections` or `none`. */
  securityFilteringBehavior: string
}

/** Last, next or this period of a relative date slicer. */
export type RelativeAnchorArg = 'last' | 'next' | 'this'

/** A relative date slicer's controls and setting. */
export interface RelativeOut {
  /** The Last / Next / This box. */
  anchorBox: RectOut
  /** The number box (not for "This"). */
  durationBox: RectOut | null
  /** The period box. */
  periodBox: RectOut
  anchor: RelativeAnchorArg
  /** The number of periods, when set. */
  duration: number | null
  period: RelativePeriodArg
  includeToday: boolean
  /** Relative time: only minutes and hours. */
  time: boolean
  /** A relative condition filters the page. */
  active: boolean
}

/** The period of a relative date slicer. */
export type RelativePeriodArg = 'minutes' | 'hours' | 'days' | 'weeks' | 'calendarWeeks' | 'months' | 'calendarMonths' | 'years' | 'calendarYears'

/** Result of `model.object.rename`. */
export interface RenameObjectOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /** The renamed object's id. */
  objectId: number
  /** `table`, `column`, `measure` or `expression`. */
  kind: string
  /**
   * The renamed table's old name, or the table of the column or measure
   * (empty for an expression).
   */
  table: string
  oldName: string
  newName: string
  dryRun: boolean
  /** DAX expressions rewritten (or, with `dryRun`, to be rewritten). */
  rewrites: DaxRewriteOut[]
  /**
   * M expressions rewritten (or to be rewritten) when a query is renamed:
   * a table with an M partition or a shared expression (absent when
   * none).
   */
  mRewrites?: MRewriteOut[]
  /**
   * References left as they are that may need a manual fix (DAX or M
   * that does not parse, ambiguous unqualified names, refresh policies).
   */
  warnings: string[]
}

export interface RenameObjectParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The object's id (instead of `table`). */
  objectId?: number | null
  /** The table, or the table of `column` / `measure`. */
  table?: string | null
  /** A column of `table`. */
  column?: string | null
  /** A measure of `table`. */
  measure?: string | null
  /**
   * A shared expression (M query, parameter or function), instead of
   * `table`.
   */
  expression?: string | null
  /** The new name. */
  newName: string
  /** Only report what the rename would rewrite; the document is unchanged. */
  dryRun?: boolean
}

/** Output format. */
export type RenderFormat = 'svg' | 'png'

/** Result of `render.page` / `render.visual`. */
export interface RenderOut {
  /** No visual failed and the data loaded. */
  ok: boolean
  report: string
  page: RenderedPageInfo
  /** The rendered visual (`render.visual`). */
  visual?: string | null
  /** `svg` or `png`. */
  format: RenderFormat
  /** The SVG document (inline SVG renders). */
  svg?: string | null
  /** The PNG, base64 (inline PNG renders). */
  pngBase64?: string | null
  /** The written file (with `outputPath`). */
  outputPath?: string | null
  /** Size of the SVG or PNG in bytes. */
  bytes: number
  /** PNG size in pixels. */
  pixelWidth?: number | null
  pixelHeight?: number | null
  summary: VisualCounts
  /** Every visual of the page (or the one visual), in page order. */
  visuals: VisualStatusOut[]
  /** Slicer selections applied. */
  slicers: SlicerOut[]
  /** What the data looked like (failed or never-loaded tables). */
  data?: RefreshCounts | null
  /** Query + render + encode wall time. */
  durationMs: number
}

export interface RenderPageParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report (default: the first). */
  report?: string | null
  /**
   * Page: internal name, display name, 1-based index or a unique part of
   * the display name (default: the active page).
   */
  page?: string | null
  /** `svg` (default) or `png`. */
  format?: RenderFormat
  /** PNG pixels per page unit (default 1; greater than 0, at most 16). */
  scale?: number | null
  /** Slicer selections replacing the saved ones. */
  slicers?: SlicerParam[]
  /** Write the output to this file instead of returning it inline. */
  outputPath?: string | null
  /** Replace an existing `outputPath`. */
  overwrite?: boolean
  /** Layout mode: `desktop` (default) or `mobile` (9:16). */
  layout?: LayoutMode
}

export interface RenderVisualParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name (see `report.visuals`). */
  visual: string
  format?: RenderFormat
  scale?: number | null
  slicers?: SlicerParam[]
  outputPath?: string | null
  overwrite?: boolean
}

/** The rendered page. */
export interface RenderedPageInfo {
  /** 1-based position in the report. */
  index: number
  name: string
  displayName: string
  /** Page size in page units. */
  width: number
  height: number
}

/** The journaled command that could not be replayed. */
export interface ReplayFailureOut {
  /** Its position in the journal (0-based). */
  index: number
  command: string
  /** The error code (`invalidParams`, `notFound`, …). */
  code: string
  message: string
}

export interface ReportBookmarksOut {
  report: string
  /** Bookmarks in the Bookmarks pane's order, groups flattened. */
  bookmarks: BookmarkOut[]
}

/** A report of an open document. */
export interface ReportBrief {
  name: string
  pages: number
}

export interface ReportFiltersOut {
  report: string
  /** Page internal name, when a page was given. */
  page?: string | null
  /**
   * The filters as column filters (pass them to `measures.values` or
   * `dax.query`), and those that cannot be translated.
   */
  filters: FilterSpecOut
}

export interface ReportFiltersParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report (default: the first). */
  report?: string | null
  /**
   * Also translate this page's filters: internal name, display name,
   * 1-based index or a unique part of the display name. Default: report
   * filters only.
   */
  page?: string | null
}

/** A report of the document. */
export interface ReportInfoOut {
  /** 1-based position. */
  index: number
  name: string
  datasetReference: DatasetReferenceOut
  baseTheme?: string | null
  customTheme?: string | null
  /** Internal name of the page shown first. */
  activePage?: string | null
  pages: number
  visuals: number
  /** Report-level filters. */
  filters: FilterOut[]
}

export interface ReportItemOut {
  path: string
  /** `pbir`, `pbirLegacy`, `legacyLayout` or `unknown`. */
  flavour: string
  /** `byPath`, `byConnection` or `unknown`. */
  dataset: string
  datasetPath?: string | null
  displayName?: string | null
}

export interface ReportListOut {
  reports: ReportInfoOut[]
}

export interface ReportOut {
  name: string
  datasetReference: DatasetReferenceOut
  baseTheme?: string | null
  customTheme?: string | null
  /** Internal name of the page shown on open. */
  activePage?: string | null
  /** Report-level filters (apply to every page). */
  filters: FilterOut[]
  /** Pages in display order. */
  pages: PageOut[]
}

export interface ReportPagesOut {
  report: string
  pages: PageInfoOut[]
}

export interface ReportParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Report name (exact, case-insensitive, or a unique part; or 1-based
   * index). Default: the first report.
   */
  report?: string | null
}

export interface ReportVisualsOut {
  report: string
  /** Page internal name. */
  page: string
  pageDisplayName: string
  /** Visuals in page order: type, position, bound fields, filters. */
  visuals: VisualOut[]
}

export interface ResizeVisualParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. */
  report?: string | null
  /** Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. */
  page?: string | null
  /** The visual's name (see `report.visuals`). */
  visual: string
  /** New width (page units, > 0); unchanged when absent. */
  width?: number | null
  /** New height (> 0); unchanged when absent. */
  height?: number | null
}

/** Result of a document edit or history operation. */
export interface ResourceAddImageOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  resourceName: string
  resourcePath: string
}

export interface ResourceAddImageParams {
  docId: string
  report?: string | null
  path?: string | null
  dataBase64?: string | null
  name?: string | null
}

/** A column of a tabular result. */
export interface ResultColumnOut {
  name: string
  /**
   * Model data type (`string`, `int64`, `double`, `decimal`, `dateTime`,
   * `boolean`) or the Arrow type for computed columns.
   */
  dataType: string
  /** The model format string, when the column is a model column. */
  formatString?: string | null
}

/** Who wrote a chat message. */
export type Role = 'system' | 'user' | 'assistant'

export interface RoleOut {
  name: string
  description?: string | null
  modelPermission?: string | null
  tablePermissions: TablePermissionOut[]
}

/** Table-level RLS/OLS permission for a role. */
export interface RoleTablePermissionIn {
  table: string
  filterExpression?: string | null
  /** OLS metadata permission on the table (`none` or `read`). */
  metadataPermission?: string | null
  /** OLS column permissions (`columnName` -> `none` | `read`). */
  columnPermissions?: { [key: string]: string }
}

/** A local sample report bundled or checked out with DashCraft. */
export interface SampleReportItem {
  id: string
  title: string
  description: string
  format: string
  path: string
  blobMapPath?: string | null
}

/** Scroll position and range of a table / matrix body or slicer list. */
export interface ScrollOut {
  x: number
  y: number
  maxX: number
  maxY: number
  /** The scrolling area. */
  viewport: RectOut
}

/** Which way row-level security filters cross a relationship. */
export type SecurityFilterParam = 'oneDirection' | 'none' | 'bothDirections'

export interface SecurityRoleCreateParams {
  docId: string
  name: string
  description?: string | null
  modelPermission?: string | null
  tablePermissions?: RoleTablePermissionIn[]
}

export interface SecurityRoleDeleteParams {
  docId: string
  role: string
}

/** A security role of the model. */
export interface SecurityRoleOut {
  name: string
  description?: string | null
  /**
   * `read`, `readRefresh`, `administrator`, `none`, … (absent when the
   * model does not say).
   */
  modelPermission?: string | null
  /**
   * Table permissions with their DAX row filters (rows for which the
   * filter is TRUE are visible), in model order.
   */
  tablePermissions: TablePermissionOut[]
  /**
   * Members listed in the model (absent when it lists none: members are
   * usually assigned in the Power BI service).
   */
  members?: number | null
  /**
   * A filter calls `USERPRINCIPALNAME()`, `USERNAME()`, `USEROBJECTID()`
   * or `CUSTOMDATA()`: view it with a `userName` (Desktop's "Other
   * user").
   */
  dynamic: boolean
}

export interface SecurityRoleUpdateParams {
  docId: string
  /** Current role name. */
  role: string
  name?: string | null
  description?: string | null
  modelPermission?: string | null
  tablePermissions?: RoleTablePermissionIn[] | null
}

export interface SecurityRolesOut {
  /**
   * The model's roles, in model order (empty without row-level
   * security).
   */
  roles: SecurityRoleOut[]
  /** The current "View as" state. */
  viewAs: ViewAsOut
}

export interface SecurityViewAsOut {
  /** The view now in effect. */
  viewAs: ViewAsOut
  /** Visible rows per table, in model order. */
  tables: VisibleTableOut[]
  /**
   * Data generation after the change (bumped when the view changed:
   * cached results and renders are stale).
   */
  generation: number
}

export interface SecurityViewAsParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * Roles whose row filters apply (role names, case-insensitive); a row
   * is visible if any role allows it. Empty with no `userName` and no
   * `customData`: stop viewing as (all rows again).
   */
  roles: string[]
  /**
   * The effective user ("Other user"): what `USERPRINCIPALNAME()` and
   * `USERNAME()` return, for dynamic roles. Without roles it only sets
   * the user.
   */
  userName?: string | null
  /** What `CUSTOMDATA()` returns. */
  customData?: string | null
}

/** One selected data point returned by `canvas.click`. */
export interface SelectedPointOut {
  visual: string
  fields: JsonValue[][]
}

/** Kind of a Filters pane selection card. */
export type SelectionKind = 'slicer' | 'crossFilter' | 'drillthrough'

export interface SelectionMoveInTreeParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  targetGroup?: string | null
  targetGroupId?: number | null
  merge?: boolean
}

/** A slicer selection or the cross-filter, as a Filters pane card. */
export interface SelectionOut {
  /** Slicer, or the cross-filter source visual. */
  visual: string
  kind: SelectionKind
  label: string
  /** `Table[Column]` of each field. */
  fields: string[]
  /** `is West or East`, `is not Online`, … */
  summary: string
}

export interface SelectionRenameParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  displayName: string
}

export interface SelectionSetTabOrderParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  orderedVisuals?: string[] | null
  orderedVisualIds?: number[] | null
  entries?: TabOrderEntryParam[]
  resetByPosition?: boolean
}

export interface SelectionSetVisibilityParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  hidden: boolean
  keepSelection?: boolean
}

export interface SelectionSetZOrderParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  beforeVisual?: string | null
  beforeVisualId?: number | null
  afterVisual?: string | null
  afterVisualId?: number | null
  orderedVisuals?: string[] | null
  orderedVisualIds?: number[] | null
}

export interface SetMeasureExpressionParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** Stable measure id returned by `model.measures`. */
  measureId: number
  /** The replacement DAX expression. */
  expression: string
}

export interface SetObjectDescriptionParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /**
   * The object's id (instead of `table`): any model object with a
   * description (tables, columns, measures, hierarchies, roles, …).
   */
  objectId?: number | null
  /** The table, or the table of `column` / `measure`. */
  table?: string | null
  /** A column of `table`. */
  column?: string | null
  /** A measure of `table`. */
  measure?: string | null
  /** The description; absent, `null` or empty clears it. */
  text?: string | null
}

export interface SetOptimizationPresetParams {
  docId: string
  report?: string | null
  preset: OptimizationPreset
  crossHighlightingDisabled?: boolean | null
  slicerApplyButton?: boolean | null
  filterApplyButton?: boolean | null
  filterPaneApplyAll?: boolean | null
}

export interface SettingsSetOut {
  settings: AiSettings
  /** Consents dropped because their provider or endpoint changed. */
  consentsDropped: number
  settingsPath?: string | null
}

/** Fields to change; absent fields keep their value. */
export interface SettingsSetParams {
  /** Turn AI on or off. */
  enabled?: boolean | null
  /**
   * Replace the provider list (keys are never part of it). Consents of
   * removed providers or changed endpoints are dropped.
   */
  providers?: ProviderSettings[] | null
  /** Default provider id (`""` clears it). */
  defaultProvider?: string | null
  /** Replace the per-capability limits. */
  limits?: { [key: string]: CapabilityLimits } | null
  /** Most sample rows per request (0 = none, at most 100). */
  sampleRows?: number | null
}

/** A diagnostic severity. */
export type SeverityParam = 'error' | 'warning' | 'info'

/** Result of a document edit or history operation. */
export interface SlicerApplySyncMatrixOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  createdVisuals: string[]
  updatedVisuals: string[]
}

export interface SlicerApplySyncMatrixParams {
  docId: string
  report?: string | null
  sourcePage?: string | null
  sourcePageId?: number | null
  sourceVisual?: string | null
  sourceVisualId?: number | null
  groupName: string
  fieldChanges?: boolean
  filterChanges?: boolean
  pages: SlicerSyncPageParam[]
}

export interface SlicerGetSyncMatrixParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
}

/** A slicer selection applied to the render. */
export interface SlicerOut {
  visual: string
  /** Selected values (`null` = BLANK); arrays for multi-field slicers. */
  values: JsonValue[]
  inverted: boolean
  /** A saved non-categorical condition (range, …) applies too. */
  condition: boolean
  /** `report` (saved) or `params`. */
  origin: string
}

/** A slicer selection for the render (replaces the saved selection). */
export interface SlicerParam {
  /** The slicer's visual name. */
  visual?: string | null
  /**
   * Or the slicer's field: display name, column, `Table[Column]`
   * (case-insensitive).
   */
  field?: string | null
  /**
   * Values to select (`null` = BLANK). Empty without `invert`: select
   * all (clears the slicer).
   */
  values?: JsonValue[]
  /** Select everything except `values`. */
  invert?: boolean
}

export interface SlicerSetSyncGroupParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  /** Sync group name, or null to unsync. */
  groupName?: string | null
  fieldChanges?: boolean
  filterChanges?: boolean | null
  /** Legacy alias for `filterChanges`. */
  syncFilter?: boolean
  /** Legacy parameter (ignored in PBIR 2.7.0 `syncGroup` contract). */
  syncVisible?: boolean
}

export interface SlicerSyncMatrixOut {
  groupName?: string | null
  suggestedGroupName: string
  fieldChanges: boolean
  filterChanges: boolean
  rows: SlicerSyncRowOut[]
}

export interface SlicerSyncPageParam {
  page?: string | null
  pageId?: number | null
  sync: boolean
  visible: boolean
}

export interface SlicerSyncRowOut {
  pageId: number
  pageName: string
  pageDisplayName: string
  sync: boolean
  visible: boolean
  visualName?: string | null
  disabledReason?: string | null
}

/** Small Multiples pagination/scroll state for a visual. */
export interface SmallMultiplesPaginationOut {
  page: number
  totalPages: number
  pageSize: number
  totalFacets: number
  rows: number
  columns: number
  scrollY: number
  maxScrollY: number
}

/** The language of a snippet. */
export type SnippetLanguageOut = 'tmdl' | 'json'

/**
 * An object's text on each side of a diff; a side is absent where the
 * object is.
 */
export interface SnippetOut {
  language: SnippetLanguageOut
  /** The text in what the document is compared with. */
  before?: string | null
  /** The text in the document. */
  after?: string | null
}

export interface SortClauseInput {
  table: string
  field: string
  fieldKind?: string | null
  aggregation?: AggregationParam | null
  direction: SortDirectionInput
}

export type SortDirectionInput = 'ascending' | 'descending'

/** A field a visual can be sorted by. */
export interface SortFieldOut {
  /** The projection's `queryRef` (`canvas.sortVisual`'s `field`). */
  queryRef: string
  /** Display name. */
  label: string
  /** A measure or an aggregated column (sorted descending by default). */
  isValue: boolean
}

/** One key of a visual's current sort. */
export interface SortKeyOut {
  /** `queryRef` of the field (`None` when it is not on the visual). */
  queryRef: string | null
  label: string
  direction: SortOrder
}

/** Sort direction. */
export type SortOrder = 'ascending' | 'descending'

/** Sort order of `data.page`. */
export interface SortParam {
  /** Column name (case-insensitive). */
  column: string
  /** Default `true` (BLANKs first). */
  ascending?: boolean
}

export interface SourceOut {
  /** The path as given on the command line. */
  path: string
  /**
   * Document format: `pbip`, `pbix`, `pbit`, `semanticModelFolder`,
   * `reportFolder`, `bim`, `tmdlFolder`, …
   */
  format: string
  detection: DetectionOut
  /** PBIX/PBIT `Version`, e.g. `1.32`. */
  packageVersion?: string | null
}

/** Where a document's data comes from. */
export type SourceParam = 'auto' | 'query' | 'cache'

export interface SparklineOut {
  name: string
  yField: string
  xField: string
  chartType: string
  color: string | null
}

/** A sparkline definition on a `tableEx` or `pivotTable` visual. */
export interface SparklineParam {
  name: string
  yField: string
  xField: string
  chartType?: string
  color?: string | null
}

/** Outcome of one refresh step. */
export interface StatusOut {
  /** `ok`, `error` or `skipped`. */
  state: string
  /** Error message or skip reason. */
  message?: string | null
  /** Errors: an M or DAX feature DashCraft does not implement. */
  unsupported?: boolean | null
  /** Errors: what to do about it. */
  hint?: string | null
  /** Errors: the table can be loaded from a CSV instead (`data.loadCsv`). */
  csvFallback?: boolean | null
  /**
   * Errors: blob access is offline (no blob map configured); `true` or
   * absent.
   */
  offline?: boolean | null
}

/** Structured format specification (`model.object.setFormat`). */
export type StructuredFormatParam = {
  kind: 'general'
} | {
  kind: 'currency'
  symbol?: string | null
  culture?: string | null
  decimals?: number | null
} | {
  kind: 'percentage'
  decimals?: number | null
} | {
  kind: 'comma'
  decimals?: number | null
} | {
  kind: 'decimalDigits'
  decimals: number
  preserveStyle?: boolean
} | {
  kind: 'custom'
  formatString?: string | null
}

/** How the provider is asked for JSON. */
export type StructuredOutput = 'jsonSchema' | 'jsonObject' | 'none'

/** A problem found locally in the suggestion. */
export interface SuggestionDiagnostic {
  /** `error` (does not parse) or `warning`. */
  severity: string
  message: string
  /** 1-based position in `expression`. */
  line?: number | null
  column?: number | null
  /** What the parser expected there. */
  expected?: string[]
}

/** The suggestion's value, evaluated locally. */
export interface SuggestionValue {
  /** Raw value (`null` for BLANK or on error). */
  value: JsonValue
  formatted?: string | null
  error?: string | null
}

/** Default summarization for a column (`SummarizeBy`). */
export type SummarizeByParam = 'default' | 'none' | 'sum' | 'min' | 'max' | 'count' | 'average' | 'distinctCount'

export interface TabOrderEntryParam {
  visual?: string | null
  visualId?: number | null
  tabOrder?: number | null
}

/** Result of `model.table.create`. */
export interface TableCreateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  tableId: number
  name: string
  /** The columns, in order, with the data types inferred from the values. */
  columns: CreatedTableColumnOut[]
}

/** Table export format. */
export type TableFormat = 'csv' | 'parquet'

export interface TableLoadErrorsOut {
  table: string
  errorRowCount: number
  sampleErrors: CellLoadErrorOut[]
}

export interface TableOut {
  name: string
  description?: string | null
  isHidden: boolean
  /** `regular`, `calculatedTable`, `calculationGroup` or `remote`. */
  kind: string
  dataCategory?: string | null
  columns: ColumnOut[]
  measures: MeasureOut[]
  partitions: PartitionOut[]
  hierarchies: HierarchyOut[]
}

export interface TablePermissionOut {
  table: string
  /** DAX row filter (omitted with `--no-expressions`). */
  filterExpression?: string | null
}

/** One table of a refresh. */
export interface TableRefreshOut {
  name: string
  /** `m`, `calculated`, `pbix`, `cache`, `manual` or `skipped`. */
  kind: string
  /** Rows after the step (the previous data if it failed). */
  rows: number
  durationMs: number
  status: StatusOut
  /** Calculated columns recomputed for this table. */
  columns: ColumnRefreshOut[]
}

/** Result of `model.table.update`. */
export interface TableUpdateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The table and what depends on it, recomputed over the loaded data,
   * in order (absent when none); a failed one has no values until an
   * edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  tableId: number
  name: string
  /** The columns after the edit, in order. */
  columns: CreatedTableColumnOut[]
  /** The columns the new expression added (absent when none). */
  addedColumns?: string[]
  /**
   * The columns the new expression no longer returns, removed (absent
   * when none).
   */
  removedColumns?: string[]
}

export interface TextParagraphInput {
  textRuns?: TextRunInput[]
  horizontalTextAlignment?: string | null
  listType?: string | null
  indentLevel?: number | null
}

/**
 * A cursor in a DAX text: `offset`, `utf16Offset`, or `line` with
 * `column`.
 */
export interface TextPositionIn {
  /** UTF-8 byte offset (rounded down to a character boundary). */
  offset?: number | null
  /** UTF-16 code-unit offset (JavaScript string index). */
  utf16Offset?: number | null
  /** 1-based line (lines end at `\n`); needs `column`. */
  line?: number | null
  /**
   * 1-based column in characters; past the end of the line means its
   * end.
   */
  column?: number | null
}

/** A position in the checked text. */
export interface TextPositionOut {
  /** UTF-8 byte offset. */
  offset: number
  /** UTF-16 code-unit offset (JavaScript string index). */
  utf16Offset: number
  /** 1-based line (lines end at `\n`). */
  line: number
  /** 1-based column, in characters. */
  column: number
}

export interface TextRunInput {
  value?: string
  url?: string | null
  textStyle?: TextRunStyleInput | null
  daxExpression?: string | null
  formatString?: string | null
}

export interface TextRunStyleInput {
  fontFamily?: string | null
  fontSize?: string | null
  fontWeight?: string | null
  fontStyle?: string | null
  textDecoration?: string | null
  color?: string | null
}

export interface ThemeCustomizeParams {
  docId: string
  report?: string | null
  name?: string | null
  patch: JsonValue
}

/** Result of a document edit or history operation. */
export interface ThemeEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  themeName: string
  themeJson: JsonValue
}

export interface ThemeExportOut {
  themeName: string
  themeJson: JsonValue
  writtenPath?: string | null
}

export interface ThemeExportParams {
  docId: string
  report?: string | null
  outputPath?: string | null
  overwrite?: boolean
}

export interface ThemeExportSchemaOut {
  schema: JsonValue
  writtenPath?: string | null
}

export interface ThemeExportSchemaParams {
  outputPath?: string | null
  overwrite?: boolean
}

export interface ThemeImportParams {
  docId: string
  report?: string | null
  path?: string | null
  themeJson?: JsonValue
  name?: string | null
}

export interface ThemeListBuiltInOut {
  baseTheme: JsonValue
  builtIn: JsonValue
}

export type ThemeListBuiltInParams = { [key: string]: never }

export interface ThemeSetBuiltInParams {
  docId: string
  report?: string | null
  themeId: string
}

export interface TmdlApplyParams {
  docId: string
  /**
   * Modified TMDL files (relative paths like `tables/Orders.tmdl` or `model.tmdl`).
   * Files not listed here are preserved from the current model.
   */
  files: TmdlFileIn[]
  label?: string | null
}

export interface TmdlCompleteOut {
  /** Start of the word a chosen item replaces (the cursor when nothing is typed yet). */
  start: TextPositionOut
  /** End (exclusive) of the replaced word. */
  end: TextPositionOut
  /** The typed text the items match. */
  prefix: string
  /**
   * Best match first: the same word, then words that start with the prefix, then a word
   * part that does, then words that contain it. Keywords are those of the object the line
   * belongs to, accepted at the database's compatibility level, without properties already
   * set or properties after a child object; after `keyword:` the values of its type; after
   * a reference keyword the objects it may name. Empty inside expressions.
   */
  items: TmdlCompletionItemOut[]
  /** More items matched than `maxItems`. */
  incomplete: boolean
}

export interface TmdlCompleteParams {
  /** The TMDL text being edited. */
  text: string
  /** The cursor. */
  position: TextPositionIn
  /**
   * The text's path relative to the `definition` folder; the file of `files` with this path
   * is replaced by `text`.
   */
  path?: string | null
  /**
   * The other files of the model's `definition` folder: their tables, columns, measures and
   * other objects are suggested where a reference names one, and their `database` sets the
   * compatibility level.
   */
  files?: TmdlFileIn[]
  /** Most items returned, best first (default 100, at most 1000). */
  maxItems?: number
}

/** One suggestion. */
export interface TmdlCompletionItemOut {
  /** What is shown (`dataType`, `'Order Lines'.Quantity`). */
  label: string
  kind: TmdlItemKind
  /**
   * The text that replaces `start`..`end`: a keyword with `: `, ` ` or ` = ` after it on an
   * otherwise empty line, a name quoted as TMDL writes it.
   */
  insertText: string
  /** A keyword's forms (`dataType: <value>`), a value's enumeration, what a name is. */
  detail: string
  /** What a keyword takes and needs, or a declared object's `///` description. */
  description?: string | null
}

/** Where a referenced object is declared. */
export interface TmdlDeclarationOut {
  /** The file's `path`; `path` of the parameters (or absent) for the text itself. */
  path?: string | null
  /** 1-based line of the declaration. */
  line: number
}

/** One problem in a file. */
export interface TmdlDiagnosticOut {
  /** The file's `path`. */
  path: string
  /** `error` (Microsoft's TMDL reader rejects the files) or `warning`. */
  severity: string
  /**
   * `TMDL101` unknown keyword, `TMDL102` keyword of another object, `TMDL103` wrong form,
   * `TMDL104` above the compatibility level, `TMDL105` invalid value, `TMDL106` duplicate
   * property, `TMDL107` conflicting declarations, `TMDL108` unresolved reference, `TMDL109`
   * property after a child object, `TMDL110` syntax, `TMDL111` lines under a property,
   * `TMDL112` invalid `ref`, `TMDL113` second model; warnings: `TMDL120` `ref` to an
   * undeclared object, the parser's `TMDL006` (orphan `///`) and `TMDL007` (mixed
   * indentation).
   */
  code: string
  message: string
  /** Start of the text the problem covers. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /** A replacement for the range: the closest keyword, value or name. */
  suggestion?: string | null
}

export interface TmdlDiagnosticsOut {
  /** No errors (warnings allowed). */
  ok: boolean
  /** By file (in input order), then position; at most 1000. */
  diagnostics: TmdlDiagnosticOut[]
}

export interface TmdlDiagnosticsParams {
  /**
   * The files to check: a whole `definition` folder (references between files are then
   * resolved) or single files (only their own structure and values are checked).
   */
  files: TmdlFileIn[]
}

/** One TMDL file. */
export interface TmdlFileIn {
  /**
   * The path relative to the model's `definition` folder (`tables/Orders.tmdl`); it names
   * the file in diagnostics.
   */
  path: string
  /** The file's text. */
  text: string
}

export interface TmdlFormatOut {
  /** The text parses (else `text` is the input unchanged and `diagnostic` says why). */
  ok: boolean
  /** The formatted text; every line ends with a line ending. */
  text: string
  /** `text` differs from the input. */
  changed: boolean
  /** The syntax error (`TMDL110`) when `ok` is false. */
  diagnostic?: TmdlDiagnosticOut | null
}

export interface TmdlFormatParams {
  /** One `.tmdl` file's text. */
  text: string
  /**
   * Indent with this many spaces per level (1 to 16); absent: with tabs, as Power BI
   * Desktop does.
   */
  indentWidth?: number | null
  /** The line ending of every line; absent: the text's first one (`lf` when it has none). */
  lineEnding?: TmdlLineEnding | null
}

/** The word under the cursor. */
export interface TmdlHoverInfo {
  kind: TmdlItemKind
  /** The keyword, the value, or the object's name (`'Order Lines'.Quantity`). */
  name: string
  /** Start of the hovered word. */
  start: TextPositionOut
  /** End (exclusive). */
  end: TextPositionOut
  /**
   * A keyword's forms, value type and compatibility level; an enumeration's values; a
   * referenced object's `///` description and declaration line, as Markdown.
   */
  markdown: string
  /** Where the object a reference names is declared. */
  declaration?: TmdlDeclarationOut | null
}

export interface TmdlHoverOut {
  /** Absent when there is nothing to describe at the cursor. */
  hover?: TmdlHoverInfo | null
}

export interface TmdlHoverParams {
  /** The TMDL text. */
  text: string
  /** The cursor. */
  position: TextPositionIn
  /**
   * The text's path relative to the `definition` folder; the file of `files` with this path
   * is replaced by `text`.
   */
  path?: string | null
  /**
   * The other files of the model's `definition` folder, where referenced objects are
   * declared.
   */
  files?: TmdlFileIn[]
}

/** What a suggestion or a hovered word is. */
export type TmdlItemKind = 'table' | 'column' | 'measure' | 'hierarchy' | 'object' | 'property' | 'value' | 'objectType' | 'name'

/** A line ending. */
export type TmdlLineEnding = 'lf' | 'crlf'

/** One line of a data point tooltip. */
export interface TooltipLineOut {
  label: string
  value: string
}

export interface TooltipOut {
  /** Label/value lines; empty when the hit has no tooltip. */
  lines: TooltipLineOut[]
}

/** A report-page tooltip rendered for a hovered data point. */
export interface TooltipPageOut {
  /** Internal name of the tooltip page. */
  page: string
  displayName: string
  /** Page size (page units). */
  width: number
  height: number
  /** The rendered page. */
  svg: string
  /** Parts of the hovered point's filter context not applied. */
  notApplied?: string[]
  /** Visuals of the tooltip page that failed, as `visual: message`. */
  errors?: string[]
  durationMs: number
}

/** A filter that could not be applied. */
export interface UnsupportedFilterOut {
  name: string
  /** `Categorical`, `Advanced`, `TopN`, `Slicer`, `CrossFilter`, … */
  kind: string
  field?: string | null
  /** Why it was not applied. */
  reason: string
}

export interface UpdateColumnParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The column's id (instead of `table` and `column`). */
  columnId?: number | null
  /** The column's table. */
  table?: string | null
  /** The column's name. */
  column?: string | null
  /**
   * A calculated column's new DAX expression. Without `dataType` the data
   * type is inferred again from its values (after the automatic first
   * load; kept when the table has no rows loaded or every value is
   * blank).
   */
  expression?: string | null
  /** A calculated column's data type. */
  dataType?: DataTypeParam | null
  /** The format string; empty clears it. */
  formatString?: string | null
  /** The display folder; empty clears it. */
  displayFolder?: string | null
  /** The description; empty clears it. */
  description?: string | null
  isHidden?: boolean | null
}

export interface UpdateMeasureParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The measure's id (instead of `table` and `measure`). */
  measureId?: number | null
  /** The measure's table. */
  table?: string | null
  /** The measure's name. */
  measure?: string | null
  /** The new DAX expression. */
  expression?: string | null
  /** The static format string; empty clears it. */
  formatString?: string | null
  /** The display folder; empty clears it. */
  displayFolder?: string | null
  /** The description; empty clears it. */
  description?: string | null
  isHidden?: boolean | null
}

export interface UpdateRelationshipParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The relationship's id from `model.relationships` (instead of `name`). */
  relationshipId?: number | null
  /** The relationship's name (case-insensitive). */
  name?: string | null
  fromCardinality?: CardinalityParam | null
  toCardinality?: CardinalityParam | null
  crossFilteringBehavior?: CrossFilterParam | null
  /**
   * How row-level security filters cross it; `bothDirections` needs
   * `crossFilteringBehavior: bothDirections`.
   */
  securityFilteringBehavior?: SecurityFilterParam | null
  /**
   * Two tables have at most one active relationship: deactivate the
   * other one first (both in one `doc.applyEdits` for one undo step).
   */
  isActive?: boolean | null
}

export interface UpdateTableParams {
  /** The document id from `doc.open` (`d1`, …). */
  docId: string
  /** The table's id (instead of `table`). */
  tableId?: number | null
  /** The table's name. */
  table?: string | null
  /**
   * A calculated table's new DAX expression. A column its result still
   * has (the same source column, else the same name) keeps its ID, name
   * and properties; the result's other columns are added and the ones
   * it no longer has are removed (refused while a relationship,
   * hierarchy or sort order uses one).
   */
  expression?: string | null
  /** The description; empty clears it. */
  description?: string | null
  isHidden?: boolean | null
}

/** Token counts reported by the provider. */
export interface Usage {
  promptTokens?: number | null
  completionTokens?: number | null
}

export interface VerifiedAnswer {
  id: string
  phrases: string[]
  table?: string | null
  measure?: string | null
  pageName?: string | null
  visualId?: string | null
  answer?: string | null
}

export interface VerifiedAnswersListParams {
  docId: string
}

export interface VerifiedAnswersOut {
  docId: string
  answers: VerifiedAnswer[]
  revision?: number | null
}

export interface VerifiedAnswersRemoveParams {
  docId: string
  id: string
}

export interface VerifiedAnswersUpsertParams {
  docId: string
  answer: VerifiedAnswer
}

/** The "View as" state of a document. */
export interface ViewAsOut {
  /**
   * A view is applied: queries see only the rows `roles` allow, as
   * `userName`.
   */
  active: boolean
  /** The roles applied (model spelling); empty when only a user is set. */
  roles: string[]
  /** What `USERPRINCIPALNAME()` and `USERNAME()` return. */
  userName?: string | null
  /** What `CUSTOMDATA()` returns. */
  customData?: string | null
  /**
   * Why the view shows no rows at all: its role filters could not be
   * re-applied after a refresh or a derived column change (it fails
   * closed).
   */
  error?: string | null
}

/** A viewport in CSS pixels. */
export interface ViewportParam {
  width: number
  height: number
}

/** Rows of one table under the view. */
export interface VisibleTableOut {
  name: string
  /** Rows visible under the view (all rows when no view is active). */
  rows: number
  /**
   * Rows loaded by the last refresh or CSV load, before row-level
   * security (absent before the first load).
   */
  totalRows?: number | null
  /** Data has been loaded. */
  loaded: boolean
}

export interface VisualActionSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  enabled: boolean
  /**
   * Action type: `Back`, `Bookmark`, `Drillthrough`, `PageNavigation`, `Qna`, `WebUrl`,
   * `ApplyAllSlicers`, or `ClearAllSlicers`.
   */
  actionType: string
  targetPage?: string | null
  bookmarkId?: string | null
  webUrl?: string | null
  tooltip?: string | null
}

export interface VisualAlignParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  direction: AlignDirectionParam
}

export interface VisualAnalyticsDeleteParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  kind: AnalyticsKindParam
  id?: string | null
}

export interface VisualAnalyticsListOut {
  supportedKinds: AnalyticsKindParam[]
  lines: AnalyticsLineOut[]
  errorBars?: AnalyticsItemOut | null
  forecast?: AnalyticsItemOut | null
  anomalies?: AnalyticsItemOut | null
}

export interface VisualAnalyticsListParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
}

export interface VisualAnalyticsUpsertOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  itemId: string
}

export interface VisualAnalyticsUpsertParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  kind: AnalyticsKindParam
  id?: string | null
  config?: { [key: string]: never }
}

export interface VisualCalcItemOut {
  name: string
  expression: string
  formatString: string | null
  hidden: boolean
}

/** A visual calculation definition on a visual. */
export interface VisualCalcItemParam {
  name: string
  expression: string
  formatString?: string | null
  hidden?: boolean
}

export interface VisualCalcSetOut {
  edit: DocumentEditOut
  visual: string
  calculations: VisualCalcItemOut[]
}

export interface VisualCalcSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual: string
  /** Full ordered list of visual calculations for this visual. */
  calculations: VisualCalcItemParam[]
}

export interface VisualCapabilitiesOut {
  visuals: JsonValue
}

export interface VisualCapabilitiesParams {
  visualType?: string | null
}

/** Visual counts of a render. */
export interface VisualCounts {
  visuals: number
  ok: number
  /** Rendered with filters not applied (or applied approximately). */
  warnings: number
  errors: number
  hidden: number
  /** Data cut at the query limits. */
  truncated: number
}

/** Result of a document edit or history operation. */
export interface VisualCreateOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  visualId: number
  visualName: string
  visualType: string
}

export interface VisualCreateParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visualType?: string | null
  x?: number | null
  y?: number | null
  width?: number | null
  height?: number | null
  displayName?: string | null
  buttonType?: string | null
  shapeType?: string | null
  text?: string | null
  resourceName?: string | null
  pbivizPath?: string | null
  objects?: JsonValue
}

/** What `export.visualData` exports. */
export type VisualDataMode = 'summarized' | 'underlying'

export interface VisualDataRoleOut {
  name: string
  displayName?: string | null
  kind?: string | null
}

export interface VisualDistributeParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  axis: DistributeAxisParam
}

export interface VisualFormatCatalogOut {
  visualType: string
  visual: FormatCardCatalogOut[]
  general: FormatCardCatalogOut[]
  page: FormatCardCatalogOut[]
}

export interface VisualFormatCatalogParams {
  /** Visual type id (e.g. `"clusteredBarChart"`, `"tableEx"`). */
  visualType: string
}

export interface VisualFormatResetParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  container?: boolean
  card: string
  property: string
  selectorMetadata?: string | null
}

export interface VisualFormatSetConditionalParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  container?: boolean
  card: string
  property: string
  selectorMetadata?: string | null
  mode: ConditionalModeParam
  /** Table name for field/measure reference. */
  table?: string | null
  /** Field or measure name. */
  field?: string | null
  isMeasure?: boolean
  min?: GradientStopParam | null
  mid?: GradientStopParam | null
  max?: GradientStopParam | null
  nullStrategy?: string | null
  nullColor?: string | null
  cases?: ConditionalRuleCaseParam[]
  defaultValue?: string | null
  positiveColor?: string | null
  negativeColor?: string | null
  axisColor?: string | null
  reverseDirection?: boolean
  hideText?: boolean
  minValue?: number | null
  maxValue?: number | null
  iconLayout?: string | null
  iconAlignment?: string | null
  iconRules?: ConditionalRuleCaseParam[]
  urlField?: string | null
  textField?: string | null
  seriesSelector?: string | null
  scopeId?: JsonValue
}

export interface VisualFormatSetParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  /** True for `containerObjects` (General tab), false for `objects` (Visual tab). */
  container?: boolean
  card: string
  property: string
  selectorMetadata?: string | null
  /** New property value (scalar, PBIR expr, or null to reset). */
  value?: JsonValue
  /** Hint that string values should be wrapped as PBIR solid colors. */
  isColor?: boolean
}

export interface VisualGroupParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  groupName?: string | null
}

/**
 * Schema stand-in for [`VisualInteraction`] (`pbi-model` has no `schemars`
 * dependency).
 */
export interface VisualInteractionSchema {
  source: string
  target: string
  kind: string
}

export interface VisualMergeGroupsParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  groups?: string[]
  groupIds?: number[]
}

export interface VisualOut {
  /** Internal name (PBIR folder name / ID). */
  name: string
  /** E.g. `cardVisual`, `slicer`, `tableEx`; `group` for visual groups. */
  visualType: string
  isGroup: boolean
  /** Group display name. */
  displayName?: string | null
  isHidden: boolean
  parentGroupName?: string | null
  position: PositionOut
  /** Bound fields (`queryState` projections), in role order. */
  fields: FieldOut[]
  /** Visual-level filters. */
  filters: FilterOut[]
}

/** Result of `report.visual.move` and `report.visual.resize`. */
export interface VisualPositionOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /** The visual's name. */
  visual: string
  /**
   * The visual's position after the edit (page units, as in
   * `report.visuals`).
   */
  position: PositionOut
  /**
   * For a visual group: the visuals in it whose position changed with
   * it, with their new positions (as in `report.visuals`: stored relative
   * to their group when the file does so).
   */
  members: MemberPositionOut[]
}

/** Result of a document edit or history operation. */
export interface VisualProjectionEditOut {
  changed: boolean
  revision: number
  dirty: boolean
  changedObjectIds: number[]
  /**
   * The calculated tables and columns the edit recomputed over the
   * loaded data, in order (absent when none); a failed one has no values
   * until an edit or a refresh computes it again.
   */
  recalculated?: RecalculatedOut[]
  /**
   * `doc.applyEdits`: problems that did not stop the edits (a measure's
   * DAX that does not parse); absent when none.
   */
  warnings?: string[]
  visualId: number
  visualType: string
  projectionCount: number
  activeMapping?: string | null
}

export interface VisualReorderZParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visuals?: string[]
  visualIds?: number[]
  mode: ZOrderModeParam
}

export interface VisualSetDrillFilterParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  visual?: string | null
  visualId?: number | null
  enabled: boolean
}

export interface VisualSetTypeParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  visualType: string
}

/** The sort of a visual (the visual header's "Sort axis"). */
export interface VisualSortOut {
  fields: SortFieldOut[]
  /** Current sort keys, first first (empty: the visual's default order). */
  current: SortKeyOut[]
  /**
   * Sorted differently from the saved report (by `canvas.sortVisual` or
   * a bookmark).
   */
  changed: boolean
}

export interface VisualSortSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  clauses: SortClauseInput[]
  isDefaultSort?: boolean | null
}

export interface VisualSparklineSetOut {
  edit: DocumentEditOut
  visual: string
  sparklines: SparklineOut[]
}

export interface VisualSparklineSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual: string
  /** Full ordered list of sparklines on this table or matrix visual. */
  sparklines: SparklineParam[]
}

/** Status of one visual. */
export interface VisualStatusOut {
  name: string
  visualType: string
  /** `ok`, `warning`, `error` or `hidden`. */
  status: string
  /** The query error (the visual shows ⚠). */
  error?: string | null
  warnings?: string[]
  truncated: boolean
  queryMicros: number
  renderMicros: number
}

export interface VisualTextboxSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  paragraphs: TextParagraphInput[]
}

export type VisualTooltipModeParam = 'default' | 'reportPage' | 'off'

export interface VisualTooltipSetParams {
  docId: string
  report?: string | null
  page?: string | null
  visual?: string | null
  visualId?: number | null
  mode: VisualTooltipModeParam
  tooltipPage?: string | null
}

export interface VisualUngroupParams {
  docId: string
  report?: string | null
  page?: string | null
  pageId?: number | null
  group?: string | null
  groupId?: number | null
}

export interface VpaxColumnOut {
  name: string
  dataType?: string | null
  /** `HASH` or `VALUE`. */
  encoding?: string | null
  cardinality: number
  dataSize: number
  dictionarySize: number
  hierarchiesSize: number
  totalSize: number
  segments: number
  isHidden: boolean
}

export interface VpaxRelationshipOut {
  from: ColumnRefOut
  to: ColumnRefOut
  usedSize: number
  missingKeys: number
  invalidRows: number
}

export interface VpaxStatsOut {
  /** `DaxModel.json` or `DaxVpaView.json`. */
  source: string
  modelName?: string | null
  compatibilityLevel?: number | null
  extractor?: string | null
  extractionDate?: string | null
  lastDataRefresh?: string | null
  /** Bytes. */
  totalSize: number
  tables: VpaxTableOut[]
  relationships: VpaxRelationshipOut[]
}

export interface VpaxTableOut {
  name: string
  rowsCount: number
  columnsSize: number
  userHierarchiesSize: number
  relationshipsSize: number
  tableSize: number
  isHidden: boolean
  columns: VpaxColumnOut[]
}

export type ZOrderModeParam = 'forward' | 'front' | 'backward' | 'back'

/** Every command: its parameters and result. */
export interface OpsCommands {
  /** Lists every command with its metadata (and JSON Schemas with `schemas`). */
  'commands.list': { params: CommandsListParams; output: CommandsListOut }
  /** One command's metadata, examples and parameter/result JSON Schemas. */
  'commands.describe': { params: CommandsDescribeParams; output: CommandInfo }
  /** Runs ordered steps on the shared workspace; strings like "${d.docId}" reference earlier results named with "as". */
  'commands.batch': { params: CommandsBatchParams; output: CommandsBatchOut }
  /** Discovers the synthetic Acme Outfitters example and MIT Microsoft sample reports available locally. */
  'help.samples': { params: NoParams; output: HelpSamplesOut }
  /** Reads AI preparation instructions and table scope from the model. */
  'ai.prep.get': { params: AiPrepGetParams; output: AiPrepOut }
  /** Saves AI instructions and table allow/exclude filters to the model as a reversible edit. */
  'ai.prep.set': { params: AiPrepSetParams; output: AiPrepOut }
  /** Lists verified Q&A/AI answers stored on the model. */
  'ai.verifiedAnswers.list': { params: VerifiedAnswersListParams; output: VerifiedAnswersOut }
  /** Creates or updates a verified answer on the model as a reversible edit. */
  'ai.verifiedAnswers.upsert': { params: VerifiedAnswersUpsertParams; output: VerifiedAnswersOut }
  /** Removes a verified answer from the model as a reversible edit. */
  'ai.verifiedAnswers.remove': { params: VerifiedAnswersRemoveParams; output: VerifiedAnswersOut }
  /** Content-based format detection of a file or folder (signals, models, reports) without reading it fully. */
  'doc.detect': { params: PathParams; output: DetectOut }
  /** Creates a new in-memory blank PBIP document (empty semantic model compatibility 1600 + PBIR report with Page 1 and base theme CY26SU08). */
  'doc.new': { params: DocNewParams; output: DocNewOut }
  /** Opens a Power BI file or folder into the workspace (no data loaded yet) and returns its docId and summary. */
  'doc.open': { params: DocOpenParams; output: DocSummary }
  /** Closes an open document and frees its data; unsaved edits require explicit discardChanges. */
  'doc.close': { params: DocCloseParams; output: DocCloseOut }
  /** The open documents of the workspace with their summaries. */
  'doc.list': { params: NoParams; output: DocListOut }
  /** Revision, unsaved edits, undo/redo, whether doc.save can save in place, and the project files changed on disk by other programs since the open or last save. */
  'doc.status': { params: DocParams; output: DocStatusOut }
  /** The project files added, changed or removed on disk by other programs (Git, editors, Power BI Desktop) since the open or last save. */
  'doc.externalChanges': { params: DocParams; output: DocExternalChangesOut }
  /** Rereads an open document from its files (e.g. after external changes), keeping its docId; drops its undo history, loaded data and canvas state. Unsaved edits require explicit discardChanges. */
  'doc.reload': { params: DocReloadParams; output: DocReloadOut }
  /** Semantic diff of a document against its files on disk, another open document or a path: the objects added, removed and changed, with the differing properties. */
  'doc.diff': { params: DocDiffParams; output: DocDiffOut }
  /** The recovery journals of unsaved edits left by documents that were not saved or closed (e.g. after a crash). */
  'doc.recovery.list': { params: NoParams; output: RecoveryListOut }
  /** Reopens the document of a recovery journal and replays its unsaved edits; the result is unsaved until doc.save. */
  'doc.recovery.restore': { params: RecoveryIdParams; output: RecoveryRestoreOut }
  /** Deletes a recovery journal and the unsaved edits it holds. */
  'doc.recovery.discard': { params: RecoveryIdParams; output: RecoveryDiscardOut }
  /** The full model, reports and reader diagnostics: the `dashcraft inspect --json` schema (schemaVersion 1). */
  'doc.inspect': { params: DocInspectParams; output: Inspect }
  /** Every model table with its columns, measure names, partitions, hierarchies and loaded row count. */
  'model.tables': { params: ModelParams; output: ModelTablesOut }
  /** Every measure with its table, DAX, format string, description and display folder. */
  'model.measures': { params: ModelMeasuresParams; output: ModelMeasuresOut }
  /** Every relationship: id, from/to columns, cardinalities, cross-filter direction, active flag. */
  'model.relationships': { params: DocParams; output: ModelRelationshipsOut }
  /** The document's reports: name, dataset reference, theme, page and visual counts, report filters. */
  'report.list': { params: DocParams; output: ReportListOut }
  /** The pages of a report: names, size, visibility, visual and filter counts. */
  'report.pages': { params: ReportParams; output: ReportPagesOut }
  /** The bookmarks of a report in pane order: group, page shown, Data/Display/Current page options and target visuals. */
  'report.bookmarks': { params: ReportParams; output: ReportBookmarksOut }
  /** The visuals of a page: type, title, position, bound fields and visual filters. */
  'report.visuals': { params: PageParams; output: ReportVisualsOut }
  /** A report's filters (plus a page's) translated to column filters, with the ones that cannot be applied (Top N, relative date…). */
  'report.filters': { params: ReportFiltersParams; output: ReportFiltersOut }
  /** The model's row-level security roles (permission, DAX table filters, members, dynamic or not) and the current "View as" state. */
  'security.roles': { params: DocParams; output: SecurityRolesOut }
  /** Replaces a measure's DAX expression as one undoable document edit. */
  'model.setMeasureExpression': { params: SetMeasureExpressionParams; output: DocumentEditOut }
  /** Renames a table, column, measure or M query/parameter as one undoable edit; DAX, M and report references follow and loaded data is kept. dryRun previews it. */
  'model.object.rename': { params: RenameObjectParams; output: RenameObjectOut }
  /** Sets or clears the description of a table, column, measure or other model object as one undoable edit. */
  'model.object.setDescription': { params: SetObjectDescriptionParams; output: DocumentEditOut }
  /** Adds a DAX measure to a table as one undoable edit and returns its id. */
  'model.measure.create': { params: CreateMeasureParams; output: MeasureEditOut }
  /** Changes a measure's expression, format string, display folder, description or visibility as one undoable edit. */
  'model.measure.update': { params: UpdateMeasureParams; output: MeasureEditOut }
  /** Deletes a measure as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. */
  'model.measure.delete': { params: DeleteMeasureParams; output: MeasureEditOut }
  /** Adds a relationship between two columns as one undoable edit; filters follow it at once and warnings report what the engine finds in the loaded data. */
  'model.relationship.create': { params: CreateRelationshipParams; output: RelationshipEditOut }
  /** Changes a relationship's cardinality, cross-filter direction, security filtering or active state as one undoable edit; filters follow it at once. */
  'model.relationship.update': { params: UpdateRelationshipParams; output: RelationshipEditOut }
  /** Deletes a relationship as one undoable edit and lists the DAX that names it (USERELATIONSHIP, CROSSFILTER); dryRun only lists it. */
  'model.relationship.delete': { params: DeleteRelationshipParams; output: RelationshipEditOut }
  /** Adds a DAX calculated column to a table as one undoable edit, computes it over the loaded data and infers its data type unless dataType is given. */
  'model.column.create': { params: CreateColumnParams; output: ColumnCreateOut }
  /** Changes a calculated column's expression or data type, or a column's format, folder, description or visibility; what depends on it is recomputed over the loaded data. */
  'model.column.update': { params: UpdateColumnParams; output: ColumnUpdateOut }
  /** Deletes a calculated column as one undoable edit and lists what referred to it; refuses data columns and columns used by relationships, hierarchies or sort orders. dryRun only checks. */
  'model.column.delete': { params: DeleteColumnParams; output: ObjectDeleteOut }
  /** Adds a DAX calculated table as one undoable edit: its columns and their data types come from the expression's result over the loaded data, and it is computed at once. */
  'model.table.create': { params: CreateTableParams; output: TableCreateOut }
  /** Changes a calculated table's DAX expression, its columns following the result, or a table's description or visibility; the table and what depends on it are recomputed. */
  'model.table.update': { params: UpdateTableParams; output: TableUpdateOut }
  /** Deletes a table with its columns, measures, relationships and role row filters as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. */
  'model.table.delete': { params: DeleteTableParams; output: ObjectDeleteOut }
  /** Adds a user hierarchy over columns of a table as one undoable edit; levels are listed top first and named after their columns unless named. */
  'model.hierarchy.create': { params: CreateHierarchyParams; output: HierarchyCreateOut }
  /** Deletes a user hierarchy with its levels as one undoable edit and lists the report fields that used it; dryRun only lists them. */
  'model.hierarchy.delete': { params: DeleteHierarchyParams; output: ObjectDeleteOut }
  /** Lists what refers to a table, column, measure or relationship: DAX, relationships, hierarchies, sort-by columns, roles and report fields. */
  'model.dependencies': { params: DependenciesParams; output: DependenciesOut }
  /** Moves a measure to a different home table while preserving its ObjectId and lineageTag. */
  'model.measure.move': { params: ModelMeasureMoveParams; output: DocumentEditOut }
  /** Changes a column's data type. */
  'model.column.setDataType': { params: ModelColumnSetDataTypeParams; output: DocumentEditOut }
  /** Sets or clears a column's sort-by column, validating against cycles. */
  'model.column.setSortByColumn': { params: ModelColumnSetSortByColumnParams; output: DocumentEditOut }
  /** Applies a structured format (currency, percentage, comma, decimal digits, or custom) to a column or measure. */
  'model.object.setFormat': { params: ModelObjectSetFormatParams; output: DocumentEditOut }
  /** Sets or clears the data category of a column, measure, or table. */
  'model.object.setDataCategory': { params: ModelObjectSetDataCategoryParams; output: DocumentEditOut }
  /** Sets or clears a column's default summarization. */
  'model.column.setSummarizeBy': { params: ModelColumnSetSummarizeByParams; output: DocumentEditOut }
  /** Marks or unmarks a table as a date table with an optional date key column and calendar options. */
  'model.table.markAsDateTable': { params: ModelTableMarkAsDateTableParams; output: DocumentEditOut }
  /** Creates a calculated date table marked with dataCategory = Time. */
  'model.table.createDateTable': { params: ModelTableCreateDateTableParams; output: DocumentEditOut }
  /** Updates a date table's date key column and calendar options. */
  'model.table.updateDateTable': { params: ModelTableUpdateDateTableParams; output: DocumentEditOut }
  /** Creates a new grouped or binned calculated column from a source column. */
  'model.dataGroup.create': { params: ModelDataGroupCreateParams; output: DocumentEditOut }
  /** Updates an existing data-group calculated column's bins or list buckets. */
  'model.dataGroup.update': { params: ModelDataGroupUpdateParams; output: DocumentEditOut }
  /** Scans model tables for matching key columns and optionally creates non-conflicting relationships. */
  'model.relationship.autodetect': { params: ModelRelationshipAutodetectParams; output: ModelRelationshipAutodetectOut }
  /** Creates a What-if numeric range parameter table (GENERATESERIES), SELECTEDVALUE measure, and optional slicer. */
  'model.parameter.createNumericRange': { params: ModelParameterCreateNumericRangeParams; output: DocumentEditOut }
  /** Creates a Field Parameter calculated table using NAMEOF and ParameterMetadata. */
  'model.parameter.createFields': { params: ModelParameterCreateFieldsParams; output: DocumentEditOut }
  /** Creates a calculation group table with calculation items. */
  'model.calcGroup.create': { params: ModelCalcGroupCreateParams; output: DocumentEditOut }
  /** Updates calculation items, precedence, and selection expressions of a calculation group. */
  'model.calcGroup.update': { params: ModelCalcGroupUpdateParams; output: DocumentEditOut }
  /** Returns the catalog of 30 standardized DAX quick-measure templates. */
  'model.measure.quickTemplates': { params: EmptyParams; output: QuickTemplatesOut }
  /** Generates a standardized DAX quick measure from a template and adds it to the model. */
  'model.measure.createQuick': { params: ModelMeasureCreateQuickParams; output: ModelMeasureCreateQuickOut }
  /** Reads Q&A synonyms and reviewed terms from the model's culture linguistic metadata. */
  'qna.schema.get': { params: QnaSchemaGetParams; output: QnaSchemaOut }
  /** Updates Q&A synonyms and reviewed terms in the model's culture linguistic metadata. */
  'qna.schema.update': { params: QnaSchemaUpdateParams; output: DocumentEditOut }
  /** Parses a YAML linguistic schema (Entities & Words) and saves it to the model. */
  'qna.schema.importYaml': { params: QnaSchemaImportYamlParams; output: DocumentEditOut }
  /** Exports the model's Q&A synonyms as a YAML linguistic schema. */
  'qna.schema.exportYaml': { params: QnaSchemaGetParams; output: QnaSchemaExportYamlOut }
  /** Creates a row-level / object-level security role in the model. */
  'security.role.create': { params: SecurityRoleCreateParams; output: DocumentEditOut }
  /** Updates a security role's name, permissions, and RLS/OLS filters. */
  'security.role.update': { params: SecurityRoleUpdateParams; output: DocumentEditOut }
  /** Removes a security role from the model. */
  'security.role.delete': { params: SecurityRoleDeleteParams; output: DocumentEditOut }
  /** Reads the Microsoft Purview sensitivity label metadata from the model. */
  'model.sensitivity.get': { params: ModelSensitivityGetParams; output: ModelSensitivityOut }
  /** Assigns or clears the sensitivity label on the model as a reversible edit. */
  'model.sensitivity.set': { params: ModelSensitivitySetParams; output: ModelSensitivityOut }
  /** Reads automatic page refresh change-detection settings from the model. */
  'model.changeDetection.get': { params: ModelChangeDetectionGetParams; output: ModelChangeDetectionOut }
  /** Configures automatic change detection (DirectQuery/composite) as a reversible edit. */
  'model.changeDetection.set': { params: ModelChangeDetectionSetParams; output: ModelChangeDetectionOut }
  /** Converts a live-connected (byConnection) report into a local editable composite model. */
  'model.enableLocalModeling': { params: ModelEnableLocalModelingParams; output: ModelEnableLocalModelingOut }
  /** Moves a visual or a visual group (with the visuals in it) on its page as one undoable edit. */
  'report.visual.move': { params: MoveVisualParams; output: VisualPositionOut }
  /** Resizes a visual or a visual group (top-left corner fixed; the visuals in a group scale with it unless it scrolls) as one undoable edit. */
  'report.visual.resize': { params: ResizeVisualParams; output: VisualPositionOut }
  /** Deletes one or more visuals or visual groups (and their internal interactions) as one undoable edit. */
  'report.visual.delete': { params: DeleteVisualsParams; output: DeleteVisualsOut }
  /** Copies one or more visuals or visual groups to the workspace clipboard and returns the structured payload. */
  'report.clipboard.copy': { params: CopyVisualsParams; output: ClipboardCopyOut }
  /** Copies one or more visuals or visual groups to the clipboard and deletes them as one undoable edit. */
  'report.clipboard.cut': { params: CopyVisualsParams; output: ClipboardCutOut }
  /** Pastes visuals from the workspace clipboard or a payload onto a report page as one undoable edit. */
  'report.clipboard.paste': { params: PasteVisualsParams; output: ClipboardPasteOut }
  /** Copies formatting from a source visual onto a target visual or visual group (cascading to group members) in one undoable edit. */
  'report.formatPainter.apply': { params: FormatPainterApplyParams; output: FormatPainterApplyOut }
  /** Adds a new blank page to a report as an undoable edit. */
  'report.page.create': { params: PageCreateParams; output: PageEditOut }
  /** Duplicates an existing report page and all its visuals. */
  'report.page.duplicate': { params: PageDuplicateParams; output: PageEditOut }
  /** Renames a report page's display name. */
  'report.page.rename': { params: PageRenameParams; output: PageEditOut }
  /** Deletes a report page (refuses to delete the last remaining page). */
  'report.page.delete': { params: PageDeleteParams; output: DocumentEditOut }
  /** Reorders pages in a report using a full permutation of page IDs. */
  'report.page.reorder': { params: PageReorderParams; output: DocumentEditOut }
  /** Shows or hides a report page in reading view. */
  'report.page.setVisibility': { params: PageSetVisibilityParams; output: PageEditOut }
  /** Sets a page's binding type, target fields, cross-report scope and keep-all-filters option using Power BI's exact PBIR omission rules. */
  'report.page.setBinding': { params: PageSetBindingParams; output: DocumentEditOut }
  /** Returns typed dataRoles, conditions, mappings, and flags for built-in visuals. */
  'report.visual.capabilities': { params: VisualCapabilitiesParams; output: VisualCapabilitiesOut }
  /** Adds a visual, button, navigator, shape, textbox, image, or custom visual metadata container to a page. */
  'report.visual.create': { params: VisualCreateParams; output: VisualCreateOut }
  /** Binds a field to the first compatible role of a selected visual, or creates the Power BI recommended visual on the canvas (using autoviz scoring and default aggregation). */
  'report.visual.autoBindField': { params: AutoBindFieldParams; output: AutoBindFieldOut }
  /** Updates rich-text paragraphs, runs, styles, links, lists and dynamic DAX value runs on a textbox visual as one undoable edit. */
  'report.visual.textbox.set': { params: VisualTextboxSetParams; output: DocumentEditOut }
  /** Configures visualContainerObjects.visualLink on a button, shape or image as an undoable edit. */
  'report.visual.action.set': { params: VisualActionSetParams; output: DocumentEditOut }
  /** Persists query.sortDefinition on a visual as an undoable edit (omitted when clauses is empty). */
  'report.visual.sort.set': { params: VisualSortSetParams; output: DocumentEditOut }
  /** Configures visualContainerObjects.visualTooltip (default, reportPage with optional page section, or off). */
  'report.visual.tooltip.set': { params: VisualTooltipSetParams; output: DocumentEditOut }
  /** Adds an image asset to the report's RegisteredResources package. */
  'report.resource.addImage': { params: ResourceAddImageParams; output: ResourceAddImageOut }
  /** Changes a visual's type and migrates compatible field projections. */
  'report.visual.setType': { params: VisualSetTypeParams; output: VisualProjectionEditOut }
  /** Validates dataRole constraints and adds a column or measure projection to a visual. */
  'report.visual.projection.add': { params: ProjectionAddParams; output: VisualProjectionEditOut }
  /** Removes a projection from a visual's data role. */
  'report.visual.projection.remove': { params: ProjectionRemoveParams; output: VisualProjectionEditOut }
  /** Moves a field projection within a role or to another compatible role. */
  'report.visual.projection.move': { params: ProjectionMoveParams; output: VisualProjectionEditOut }
  /** Changes or clears the implicit aggregation of a column projection. */
  'report.visual.projection.setAggregation': { params: ProjectionSetAggregationParams; output: VisualProjectionEditOut }
  /** Sets or clears the display name of a field projection on a visual. */
  'report.visual.projection.rename': { params: ProjectionRenameParams; output: VisualProjectionEditOut }
  /** Returns the CY26SU08 base theme and all 23 built-in Power BI report themes. */
  'report.theme.listBuiltIn': { params: ThemeListBuiltInParams; output: ThemeListBuiltInOut }
  /** Applies one of the 23 built-in report themes over the CY26SU08 base theme. */
  'report.theme.setBuiltIn': { params: ThemeSetBuiltInParams; output: ThemeEditOut }
  /** Imports a Power BI theme JSON file or object into the report. */
  'report.theme.import': { params: ThemeImportParams; output: ThemeEditOut }
  /** Returns the report's active merged theme JSON and optionally writes it to disk. */
  'report.theme.export': { params: ThemeExportParams; output: ThemeExportOut }
  /** Applies a JSON patch (colors, textClasses, visualStyles) to the active report theme. */
  'report.theme.customize': { params: ThemeCustomizeParams; output: ThemeEditOut }
  /** Returns the Power BI report theme JSON Schema and optionally writes it to disk. */
  'report.theme.exportSchema': { params: ThemeExportSchemaParams; output: ThemeExportSchemaOut }
  /** Applies an Optimize tab preset (Interactivity, Query reduction, or Customize) to the report's slowDataSourceSettings. */
  'report.settings.setOptimizationPreset': { params: SetOptimizationPresetParams; output: OptimizationPresetOut }
  /** Sets the ordered list of visual calculations on a visual (newVisualCalc). */
  'report.visual.calc.set': { params: VisualCalcSetParams; output: VisualCalcSetOut }
  /** Configures sparkline columns on a table or matrix visual (insertSparklines). */
  'report.visual.sparkline.set': { params: VisualSparklineSetParams; output: VisualSparklineSetOut }
  /** Returns the typed formatting cards and properties (Visual, General, and Page) for a visual type. */
  'report.visual.format.catalog': { params: VisualFormatCatalogParams; output: VisualFormatCatalogOut }
  /** Sets or resets a formatting property on a visual's objects or containerObjects. */
  'report.visual.format.set': { params: VisualFormatSetParams; output: DocumentEditOut }
  /** Resets a formatting property on a visual back to its theme default. */
  'report.visual.format.reset': { params: VisualFormatResetParams; output: DocumentEditOut }
  /** Applies Gradient, Rules, Field Value, Data Bars, Icons, Web URL, or Text Expression conditional formatting (`fx`) to a visual property. */
  'report.visual.format.setConditional': { params: VisualFormatSetConditionalParams; output: DocumentEditOut }
  /** Removes conditional formatting (`fx`) from a visual property. */
  'report.visual.format.clearConditional': { params: VisualFormatResetParams; output: DocumentEditOut }
  /** Sets or resets a page formatting property (canvas size, background, wallpaper). */
  'report.page.format.set': { params: PageFormatSetParams; output: DocumentEditOut }
  /** Configures a page's canvas size preset/dimensions, background, and wallpaper (`outspace`). */
  'report.page.setCanvas': { params: PageSetCanvasParams; output: DocumentEditOut }
  /** Lists supported analytics features and configured reference lines, error bars, forecast, and anomaly detection for a visual. */
  'report.visual.analytics.list': { params: VisualAnalyticsListParams; output: VisualAnalyticsListOut }
  /** Creates or updates an analytics reference line, error bars, forecast, or anomaly detection configuration on a visual. */
  'report.visual.analytics.upsert': { params: VisualAnalyticsUpsertParams; output: VisualAnalyticsUpsertOut }
  /** Removes an analytics reference line, error bars, forecast, or anomaly detection entry from a visual. */
  'report.visual.analytics.delete': { params: VisualAnalyticsDeleteParams; output: DocumentEditOut }
  /** Sets or clears the cross-filter interaction mode (filter, highlight, none, default) between two visuals. */
  'report.interactions.set': { params: InteractionsSetParams; output: DocumentEditOut }
  /** Toggles whether drilling in a visual filters other visuals on the page. */
  'report.visual.setDrillFilterOtherVisuals': { params: VisualSetDrillFilterParams; output: DocumentEditOut }
  /** Brings forward, brings to front, sends backward, or sends to back selected visuals. */
  'report.visual.reorderZ': { params: VisualReorderZParams; output: DocumentEditOut }
  /** Aligns selected visuals to the page (when 1 visual) or selection bounds (when 2+ visuals). */
  'report.visual.align': { params: VisualAlignParams; output: DocumentEditOut }
  /** Evenly distributes 3 or more selected visuals horizontally or vertically. */
  'report.visual.distribute': { params: VisualDistributeParams; output: DocumentEditOut }
  /** Groups 2 or more visuals into a visual group. */
  'report.visual.group': { params: VisualGroupParams; output: DocumentEditOut }
  /** Dissolves a visual group, returning its direct children to the page. */
  'report.visual.ungroup': { params: VisualUngroupParams; output: DocumentEditOut }
  /** Merges 2 or more visual groups into the first group. */
  'report.visual.mergeGroups': { params: VisualMergeGroupsParams; output: DocumentEditOut }
  /** Returns the placed 9:16 mobile layout rectangles and unplaced visual names for a page. */
  'report.page.getMobileLayout': { params: PageGetMobileLayoutParams; output: PageMobileLayoutOut }
  /** Saves or clears the 9:16 mobile layout configuration for a report page. */
  'report.page.setMobileLayout': { params: PageSetMobileLayoutParams; output: DocumentEditOut }
  /** Adds a new bookmark to the report, capturing current canvas state if explorationState is omitted. */
  'report.bookmark.create': { params: BookmarkCreateParams; output: DocumentEditOut }
  /** Updates an existing bookmark's options or recaptures its exploration state from the canvas. */
  'report.bookmark.update': { params: BookmarkUpdateParams; output: DocumentEditOut }
  /** Renames a bookmark or bookmark group. */
  'report.bookmark.rename': { params: BookmarkRenameParams; output: DocumentEditOut }
  /** Deletes a bookmark or bookmark group from the report. */
  'report.bookmark.delete': { params: BookmarkDeleteParams; output: DocumentEditOut }
  /** Groups one or more bookmarks into a bookmark group. */
  'report.bookmark.group': { params: BookmarkGroupParams; output: DocumentEditOut }
  /** Updates Data, Display, Current page, and All/Selected visuals flags on a bookmark. */
  'report.bookmark.setOptions': { params: BookmarkSetOptionsParams; output: DocumentEditOut }
  /** Reorders bookmarks at the root level or inside a bookmark group. */
  'report.bookmark.reorder': { params: BookmarkReorderParams; output: DocumentEditOut }
  /** Ungroups a bookmark group, promoting its children to the root list. */
  'report.bookmark.ungroup': { params: BookmarkUngroupParams; output: DocumentEditOut }
  /** Assigns or clears a slicer's sync group across pages. */
  'report.slicer.setSyncGroup': { params: SlicerSetSyncGroupParams; output: DocumentEditOut }
  /** Returns the multi-page Sync Slicers matrix and group options for a slicer. */
  'report.slicer.getSyncMatrix': { params: SlicerGetSyncMatrixParams; output: SlicerSyncMatrixOut }
  /** Applies multi-page Sync Slicers matrix changes, cloning missing slicers and propagating selections. */
  'report.slicer.applySyncMatrix': { params: SlicerApplySyncMatrixParams; output: SlicerApplySyncMatrixOut }
  /** Adds a new filter card on a report, page, or visual. */
  'report.filter.create': { params: FilterCreateParams; output: FilterCreateOut }
  /** Updates an existing filter's type, condition, visibility, lock, or display name. */
  'report.filter.update': { params: FilterUpdateParams; output: DocumentEditOut }
  /** Removes a filter card from a report, page, or visual. */
  'report.filter.delete': { params: FilterDeleteParams; output: DocumentEditOut }
  /** Reorders filter cards in a scope and switches its sort order to Custom. */
  'report.filter.reorder': { params: FilterReorderParams; output: DocumentEditOut }
  /** Sets how filter cards in a scope are sorted (ascending, descending, or custom). */
  'report.filter.setSortOrder': { params: FilterSetSortOrderParams; output: DocumentEditOut }
  /** Clears all filter conditions in a scope while keeping the filter cards. */
  'report.filter.clearAll': { params: FilterClearAllParams; output: DocumentEditOut }
  /** Returns paginated distinct values with row counts for a categorical filter card. */
  'report.filter.values': { params: FilterValuesParams; output: FilterValuesOut }
  /** Shows or hides one or more visuals on a page and clears highlights when hiding. */
  'report.selection.setVisibility': { params: SelectionSetVisibilityParams; output: DocumentEditOut }
  /** Renames a visual's title or a visual group's display name in the Selection Pane. */
  'report.selection.rename': { params: SelectionRenameParams; output: DocumentEditOut }
  /** Moves a visual relative to neighbors or applies an explicit layer order using midpoint spacing. */
  'report.selection.setZOrder': { params: SelectionSetZOrderParams; output: DocumentEditOut }
  /** Sets explicit tab order values, hides visuals from tab order (<0), or resets by position. */
  'report.selection.setTabOrder': { params: SelectionSetTabOrderParams; output: DocumentEditOut }
  /** Moves visuals into a group, out to the page root, or merges them into an existing group. */
  'report.selection.moveInTree': { params: SelectionMoveInTreeParams; output: DocumentEditOut }
  /** Writes the applied slicer selections and changed filters into the report as one undoable edit, so a save keeps them; refused when persistent filters are off. */
  'report.state.persist': { params: PersistStateParams; output: PersistStateOut }
  /** Applies a group of document edits atomically as one undoable history step. */
  'doc.applyEdits': { params: ApplyEditsParams; output: DocumentEditOut }
  /** Undoes the latest document edit. */
  'doc.undo': { params: DocumentParams; output: DocumentEditOut }
  /** Reapplies the latest undone document edit. */
  'doc.redo': { params: DocumentParams; output: DocumentEditOut }
  /** Returns the document revision, dirty state and undo/redo availability. */
  'doc.history': { params: DocumentParams; output: DocumentHistoryOut }
  /** Saves the edits into the opened PBIP project, writing only changed files; files changed on disk since the open are a conflict unless overwrite. */
  'doc.save': { params: DocumentSaveParams; output: DocumentSaveOut }
  /** Saves the document, edits included, as a new PBIP project from any format and continues editing there: later doc.save writes to it; imported data is not carried over. */
  'doc.saveAs': { params: DocumentSaveAsParams; output: DocumentSaveAsOut }
  /** Broken-reference checks (visual fields, queryRefs, filters, DAX/M, relationships, layout) as the `lint --json` report. */
  'doc.lint': { params: DocLintParams; output: LintOut }
  /** Loads the data offline (PBIP cache, M partitions with the blob map, embedded PBIX data, calculated objects); per-table rows, time and status. */
  'data.refresh': { params: DataRefreshParams; output: RefreshOut }
  /** Loaded rows, columns and last refresh status of every table, the derived columns and the local data cache. */
  'data.tables': { params: DocParams; output: DataTablesOut }
  /** One page of a table's rows (sorted, SQL-filtered), raw or formatted; loads the data on first use. */
  'data.page': { params: DataPageParams; output: DataPageOut }
  /** Rows, blanks, distinct count, min and max of one column; loads the data on first use. */
  'data.columnStats': { params: ColumnParams; output: ColumnStatsOut }
  /** Replaces a table's data with a CSV ("Load CSV manually…") and recomputes what depends on it. */
  'data.loadCsv': { params: DataLoadCsvParams; output: RefreshOut }
  /** Adds a session-only column (people parsing or a DAX expression), re-applied after every refresh; never saved to the model. */
  'data.addDerivedColumn': { params: DataAddDerivedColumnParams; output: DerivedColumnOut }
  /** Removes a session derived column from the table data and the session model. */
  'data.removeDerivedColumn': { params: DerivedRefParams; output: DerivedColumnOut }
  /** Views the data as security roles and/or a user (row-level security, union of roles); empty roles and no user stop it. Visible rows per table. */
  'security.viewAs': { params: SecurityViewAsParams; output: SecurityViewAsOut }
  /** Evaluates a DAX query (EVALUATE …) and returns columns and rows per result table; loads the data on first use. */
  'dax.query': { params: DaxQueryParams; output: DaxQueryOut }
  /** One measure's value (raw and formatted, or ⚠ error with its DAX) under report/page and column filters. */
  'dax.evaluateMeasure': { params: EvaluateMeasureParams; output: EvaluateMeasureOut }
  /** Every measure's formatted value under optional report/page filters; failed measures show ⚠ and their DAX. */
  'measures.values': { params: MeasuresValuesParams; output: MeasuresValuesOut }
  /** Syntax errors, unknown tables, columns and measures (with a did-you-mean suggestion), wrong argument counts and functions DashCraft cannot evaluate, for a DAX expression or query; no data is loaded. */
  'dax.diagnostics': { params: DaxDiagnosticsParams; output: DaxDiagnosticsOut }
  /** The DAX function call around a cursor: its signature, parameters, return type, description and the parameter the cursor is in; works on text that does not parse yet. */
  'dax.signatureHelp': { params: DaxSignatureHelpParams; output: DaxSignatureHelpOut }
  /** Describes the DAX function, table, column, measure, variable or keyword at a cursor: signature and description, data type, expression, format string; no data is loaded. */
  'dax.hover': { params: DaxHoverParams; output: DaxHoverOut }
  /** The DAX functions, tables, columns, measures, variables and keywords that fit at a cursor, best match first, with the text to insert; works on text that does not parse yet. */
  'dax.complete': { params: DaxCompleteParams; output: DaxCompleteOut }
  /** What every token of a DAX text is (keyword, function, table, column, measure, variable, parameter, literal, comment) for highlighting, with declarations and unknown names marked. */
  'dax.tokens': { params: DaxTokensParams; output: DaxTokensOut }
  /** The symbol at a cursor in a DAX text, where the text declares it and every place it occurs (go to definition, find references); model objects carry their objectId. */
  'dax.references': { params: DaxReferencesParams; output: DaxReferencesOut }
  /** Lays out a DAX expression or query within a line width, keeping comments and meaning (only whitespace and keyword/function case change); idempotent, no data is loaded. */
  'dax.format': { params: DaxFormatParams; output: DaxFormatOut }
  /** Syntax errors, unknown names, wrong argument counts and unsupported names in an M query or section, with Power BI Desktop's messages. */
  'm.diagnostics': { params: MDiagnosticsParams; output: MDiagnosticsOut }
  /** Describes the M name at a cursor as Power BI Desktop binds it: step, parameter or field of the text, query, parameter or table of the model, library name or keyword. */
  'm.hover': { params: MHoverParams; output: MHoverOut }
  /** The M function call around a cursor: library function, #date-style constructor, function step or function query, its parameters and the one the cursor is in; works on unparsed text. */
  'm.signatureHelp': { params: MSignatureHelpParams; output: MSignatureHelpOut }
  /** The M names that fit at a cursor, best match first, with the text to insert: steps and parameters in scope, the model's queries, keywords, library names, or types after as. */
  'm.complete': { params: MCompleteParams; output: MCompleteOut }
  /** Lays out an M query or section within a line width, one let step per line, keeping comments and meaning (only whitespace changes); idempotent, nothing is evaluated. */
  'm.format': { params: MFormatParams; output: MFormatOut }
  /** Lists all M-partitioned tables and named M expressions/parameters with their parsed let-steps. */
  'query.list': { params: QueryListParams; output: QueryListOut }
  /** Creates a new named M query or Power Query parameter as an undoable edit. */
  'query.create': { params: QueryCreateParams; output: QueryCreateOut }
  /** Updates a table's M partition or a named M expression/parameter as an undoable edit. */
  'query.update': { params: QueryUpdateParams; output: QueryUpdateOut }
  /** Deletes a named M expression/parameter or M-partitioned table as an undoable edit. */
  'query.delete': { params: QueryDeleteParams; output: QueryDeleteOut }
  /** Parses an M expression into its top-level let-steps. */
  'query.steps': { params: QueryStepsParams; output: QueryStepsOut }
  /** Evaluates an M query (or an intermediate let-step) and returns preview rows, schema, and optional column quality/distribution profiles. */
  'query.preview': { params: QueryPreviewParams; output: QueryPreviewOut }
  /** Applies a structured Power Query transformation (promote headers, filter, sort, group, rename, replace, etc.) to an M expression. */
  'query.applyTransform': { params: QueryApplyTransformParams; output: QueryApplyTransformOut }
  /** Creates a new model table from inline grid data using Power BI Desktop's compressed Table.FromRows M pattern and loads it into the engine. */
  'query.enterData': { params: QueryEnterDataParams; output: QueryEnterDataOut }
  /** Generates Table.NestedJoin or Table.FuzzyNestedJoin across all 6 join kinds, in-place or as a new query. */
  'query.merge': { params: QueryMergeParams; output: QueryMergeOut }
  /** Generates Table.Combine across two or more queries, in-place or as a new query. */
  'query.append': { params: QueryAppendParams; output: QueryAppendOut }
  /** Appends a Table.Pivot step using the specified names, values, and aggregation function. */
  'query.pivot': { params: QueryPivotParams; output: QueryStepMutationOut }
  /** Appends a Table.Unpivot or Table.UnpivotOtherColumns step. */
  'query.unpivot': { params: QueryUnpivotParams; output: QueryStepMutationOut }
  /** Appends a Table.AddColumn step with an if/else if/else conditional expression. */
  'query.addConditionalColumn': { params: QueryAddConditionalColumnParams; output: QueryStepMutationOut }
  /** Appends a Table.AddIndexColumn step with configurable start and increment. */
  'query.addIndexColumn': { params: QueryAddIndexColumnParams; output: QueryStepMutationOut }
  /** Synthesizes an M row expression from user-provided row examples and evaluates it on preview rows. */
  'query.columnFromExamples.infer': { params: QueryColumnFromExamplesInferParams; output: QueryColumnFromExamplesInferOut }
  /** Creates a new query with an independent copy of the source query's M expression. */
  'query.duplicate': { params: QueryCloneParams; output: QueryCloneOut }
  /** Creates a new query whose Source step references the source query. */
  'query.reference': { params: QueryCloneParams; output: QueryCloneOut }
  /** Updates queryGroup, description, enableLoad (Table <-> NamedExpression), and includeInReportRefresh. */
  'query.setProperties': { params: QuerySetPropertiesParams; output: QuerySetPropertiesOut }
  /** Creates, renames, or deletes a Power Query group folder. */
  'query.group.manage': { params: QueryGroupManageParams; output: QueryGroupManageOut }
  /** Returns the dependency graph across M tables, shared expressions, parameters, functions, and external data sources. */
  'query.dependencies': { params: QueryDependenciesParams; output: QueryDependenciesOut }
  /** Lists detected data sources, their configured privacy levels, and the global Formula Firewall mode. */
  'query.privacy.list': { params: QueryPrivacyListParams; output: QueryPrivacyOut }
  /** Updates a data source's privacy level (none/public/organizational/private) or the global Formula Firewall mode. */
  'query.privacy.set': { params: QueryPrivacySetParams; output: QueryPrivacyOut }
  /** Returns cell-level errors recorded as NULL during the last refresh. */
  'query.errors.list': { params: QueryErrorsListParams; output: QueryErrorsListOut }
  /** Applies Power Query edits by refreshing loaded tables, or rolls back to snapshotRevision when applyChanges is false. */
  'query.closeAndApply': { params: QueryCloseAndApplyParams; output: QueryCloseAndApplyOut }
  /** Inspects a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source through PathPolicy and returns Navigator items with preview rows and M queries. */
  'data.previewLocalSource': { params: PreviewLocalSourceParams; output: PreviewLocalSourceOut }
  /** Imports a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source into a new model table and loads its data. */
  'data.importLocalSource': { params: ImportLocalSourceParams; output: ImportLocalSourceOut }
  /** Lists up to 15 recently used data sources with UTF-16 truncated titles (100) and tooltips (512). */
  'data.recentSources.list': { params: RecentSourcesListParams; output: RecentSourcesListOut }
  /** Removes an entry from the recent data sources list. */
  'data.recentSources.remove': { params: RecentSourcesRemoveParams; output: RecentSourcesRemoveOut }
  /** Clears all entries from the recent data sources list. */
  'data.recentSources.clear': { params: RecentSourcesClearParams; output: RecentSourcesClearOut }
  /** What Microsoft's TMDL reader rejects in TMDL files: unknown keywords, wrong forms and values, levels, duplicates and unresolved references, with the closest name. */
  'tmdl.diagnostics': { params: TmdlDiagnosticsParams; output: TmdlDiagnosticsOut }
  /** The TMDL keywords, values and object names that fit at a cursor, as Microsoft's TMDL reader accepts them there, best match first, with the text to insert. */
  'tmdl.complete': { params: TmdlCompleteParams; output: TmdlCompleteOut }
  /** Describes the TMDL word at a cursor: a keyword's forms, value and level, an enumeration value, or the object a reference names and where it is declared. */
  'tmdl.hover': { params: TmdlHoverParams; output: TmdlHoverOut }
  /** Lays out a TMDL file as Power BI Desktop writes it: indentation, spacing, blank lines, expression blocks; only white space changes, checked by reading the result back. */
  'tmdl.format': { params: TmdlFormatParams; output: TmdlFormatOut }
  /** Parses edited TMDL scripts and atomically replaces the semantic model as a single undoable transaction. */
  'tmdl.apply': { params: TmdlApplyParams; output: DocumentEditOut }
  /** Renders a report page to SVG or PNG (inline, base64 for PNG, or to outputPath) with per-visual status; loads the data on first use. */
  'render.page': { params: RenderPageParams; output: RenderOut }
  /** Renders one visual of a page, cropped to its container, to SVG or PNG (with the page's filters, slicers and interactions). */
  'render.visual': { params: RenderVisualParams; output: RenderOut }
  /** Renders a page with its current interaction state: SVG, hit regions, visuals, slicer/cross-filter selections and effective filters. */
  'canvas.render': { params: CanvasRenderParams; output: CanvasPageOut }
  /** Applies a click on a hit region (slicer item, data point, button, dropdown) and returns the re-rendered page and any button action. */
  'canvas.click': { params: CanvasClickParams; output: CanvasChangeOut }
  /** Scrolls a table, matrix or slicer list by a delta (clamped to its range) and returns the re-rendered page. */
  'canvas.scroll': { params: CanvasScrollParams; output: CanvasChangeOut }
  /** Replaces a slicer's selection by value (no hit ids needed) and returns the re-rendered page. */
  'canvas.setSlicer': { params: CanvasSetSlicerParams; output: CanvasPageOut }
  /** Filters a numeric or date range slicer to a lower and/or upper bound (a date includes the whole day) and returns the re-rendered page. */
  'canvas.setRange': { params: CanvasSetRangeParams; output: CanvasPageOut }
  /** Filters a date slicer to a relative period ("Last 3 months", "This year", "Next 2 hours") of the session clock and returns the re-rendered page. */
  'canvas.setRelativeDate': { params: CanvasSetRelativeDateParams; output: CanvasPageOut }
  /** Shows one visual filling the page (focus mode), optionally with its data as a table below it; without a visual goes back to the report. */
  'canvas.focus': { params: CanvasFocusParams; output: CanvasPageOut }
  /** Shows a visual with its data as a table below it, filling the page (focus mode); without a visual goes back to the report. */
  'canvas.showAsTable': { params: CanvasVisualParams; output: CanvasPageOut }
  /** Spotlights a visual (the other visuals fade); without a visual ends the spotlight. */
  'canvas.setSpotlight': { params: CanvasVisualParams; output: CanvasPageOut }
  /** Sorts a visual by one of its fields (the header's "Sort axis"), changes the sort direction or restores the saved sort. */
  'canvas.sortVisual': { params: CanvasSortVisualParams; output: CanvasPageOut }
  /** Clears a slicer's selection ("Clear selections") or the page's cross-filter, and returns the re-rendered page. */
  'canvas.clearSelections': { params: CanvasClearParams; output: CanvasPageOut }
  /** Applies pending slicer selections (made while the page has an "Apply all slicers" button or the report adds an Apply button to slicers), and returns the re-rendered page. */
  'canvas.applySlicers': { params: CanvasApplySlicersParams; output: CanvasPageOut }
  /** Filters a slicer's list (or open dropdown) by a search text and returns the re-rendered page. */
  'canvas.setSlicerSearch': { params: CanvasSearchParams; output: CanvasPageOut }
  /** Expands or collapses the matrix row of a cell hit and returns the re-rendered page. */
  'canvas.toggleMatrixRow': { params: CanvasHitParams; output: CanvasPageOut }
  /** Closes the open slicer dropdowns of a page. */
  'canvas.closePopups': { params: CanvasClosePopupsParams; output: CanvasChangeOut }
  /** Back to the report's saved slicer selections, no cross-filter, scroll and dropdowns reset; returns the re-rendered page. */
  'canvas.reset': { params: CanvasPageParams; output: CanvasPageOut }
  /** Applies a report bookmark to the canvas (page, slicers, filters, visibility, sort, drill and spotlight; all or only its target visuals) and renders the page it shows; lists the parts not applied yet. */
  'canvas.applyBookmark': { params: CanvasBookmarkParams; output: CanvasBookmarkOut }
  /** The hover tooltip (category, series, values) of a data point hit, from the last render. */
  'canvas.tooltip': { params: CanvasHitParams; output: TooltipOut }
  /** Renders the report-page tooltip of a data point hit, filtered by the point and the page's filters and slicers. */
  'canvas.tooltipPage': { params: CanvasHitParams; output: CanvasTooltipPageOut }
  /** What a data point's context menu can copy ("Copy value", "Copy selection"), from the last render. */
  'canvas.contextMenu': { params: CanvasHitParams; output: ContextMenuOut }
  /** Drills a visual with several axis (or matrix row) fields: down on a data point, up, to the next level or expanded one level; returns the re-rendered page. */
  'canvas.drill': { params: CanvasDrillParams; output: CanvasPageOut }
  /** The drillthrough pages a data point hit can drill through to (the "Drill through" menu). */
  'canvas.drillthroughTargets': { params: CanvasHitParams; output: DrillthroughTargetsOut }
  /** Drills through from a data point (or the page's selection) to a drillthrough page (also of another report): filters it on the point's values, keeps the source's filters if set and renders it. */
  'canvas.drillthrough': { params: CanvasDrillthroughParams; output: CanvasDrillthroughOut }
  /** The page's current interaction state (slicer selections, cross-filter) and view state, as JSON. */
  'canvas.state': { params: CanvasPageParams; output: CanvasStateOut }
  /** Pauses or resumes visual query execution on the report canvas (Optimize → Pause visuals). */
  'canvas.setPaused': { params: CanvasSetPausedParams; output: CanvasSetPausedOut }
  /** Forces a fresh query and render of every visible visual on the page, even when visuals are paused. */
  'canvas.refreshVisuals': { params: CanvasPageParams; output: CanvasPageOut }
  /** Writes one table's data as CSV or Parquet (with model metadata); loads the data on first use. */
  'export.table': { params: ExportTableParams; output: ExportTableOut }
  /** Exports a visual's summarized data or its underlying rows as CSV, with the page's filters, slicers and selections applied. */
  'export.visualData': { params: ExportVisualDataParams; output: ExportVisualDataOut }
  /** The model documentation as JSON (model doc) or a Markdown data dictionary, inline or to a file; no data needed. */
  'export.model': { params: ExportModelParams; output: ExportModelOut }
  /** Renders report pages to a deterministic multi-page PDF document. */
  'export.pdf': { params: ExportPdfParams; output: ExportPdfOut }
  /** Renders report pages into a deterministic OOXML PowerPoint (.pptx) deck. */
  'export.pptx': { params: ExportPptxParams; output: ExportPptxOut }
  /** Renders report pages to a print-job PDF and optionally opens it in the system viewer. */
  'export.print': { params: ExportPrintParams; output: ExportPrintOut }
  /** Writes the document, unsaved edits included, as a PBIP project (TMDL + PBIR) into a folder; the open document keeps its source (doc.saveAs moves it). */
  'convert.pbip': { params: ConvertPbipParams; output: ConvertPbipOut }
  /** Writes a PBIT template (model schema and one report, no data), unsaved edits included. */
  'convert.pbit': { params: ConvertPbitParams; output: ConvertPbitOut }
  /** Parses one people-picker cell (a Python-style list of dicts) into `First Last` names (the "Parse people field" transform). */
  'text.parsePeople': { params: ParsePeopleParams; output: ParsePeopleOut }
  /** Parses every cell of a text column as a people list: outcome counts and distinct samples with their parsed form (before data.addDerivedColumn). */
  'text.previewPeople': { params: PreviewPeopleParams; output: PeoplePreviewOut }
  /** Whether AI is enabled, configured providers (never keys), recorded consents, limits and which capabilities are implemented. No network. */
  'ai.status': { params: NoParams; output: AiStatusOut }
  /** The exact request an AI capability would send (key redacted), its data-exposure class and consent status. Never sends anything; works while AI is disabled. */
  'ai.preview': { params: AiPreviewParams; output: AiPreviewOut }
  /** Explains a measure with an AI model: summary, Markdown explanation, filter-context notes, dependencies, caveats. Sends model metadata only; needs AI enabled and consent. */
  'ai.explainMeasure': { params: ExplainMeasureParams; output: ExplainMeasureOut }
  /** Natural language → a DAX measure suggestion, parsed locally with diagnostics and optionally evaluated; never written to the model. Needs AI enabled and consent. */
  'ai.generateMeasure': { params: GenerateMeasureParams; output: GenerateMeasureOut }
  /** Records a person's consent to send one capability's data (metadata or sample) to one provider endpoint. Not available to agents. */
  'ai.consent.grant': { params: ConsentGrantParams; output: ConsentGrantOut }
  /** Removes recorded consents of a provider (one capability or all). Not available to agents. */
  'ai.consent.revoke': { params: ConsentRevokeParams; output: ConsentRevokeOut }
  /** Changes the AI settings (enable, providers, default provider, limits, sample rows); never holds keys. Not available to agents. */
  'ai.settings.set': { params: SettingsSetParams; output: SettingsSetOut }
  /** Stores a provider's API key in the OS keychain. Desktop app only (the key travels in the parameters); use `dashcraft ai login` on the command line. */
  'ai.apiKey.set': { params: ApiKeySetParams; output: ApiKeyOut }
  /** Deletes a provider's API key from the OS keychain (DASHCRAFT_AI_API_KEY is not affected). Not available to agents. */
  'ai.apiKey.clear': { params: ApiKeyClearParams; output: ApiKeyOut }
  /** Answers model questions and proposes visuals or DAX measures using local model metadata, AI prep scope, and verified answers (no network). */
  'ai.assist': { params: AiAssistParams; output: AiAssistOut }
}

export type OpsId = keyof OpsCommands
export type OpsParams<K extends OpsId> = OpsCommands[K]['params']
export type OpsOutput<K extends OpsId> = OpsCommands[K]['output']

/** Catalog metadata of every command (`commands.describe` without schemas). */
export const OPS_META = {
  'commands.list': { category: 'meta', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'commands.describe': { category: 'meta', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'commands.batch': { category: 'meta', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'help.samples': { category: 'meta', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.prep.get': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.prep.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.verifiedAnswers.list': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.verifiedAnswers.upsert': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.verifiedAnswers.remove': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.detect': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.new': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.open': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.close': { category: 'workspace', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.list': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.status': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.externalChanges': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.reload': { category: 'workspace', mutatesDocument: true, longRunning: false, agentSafe: false, writesFiles: false },
  'doc.diff': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.recovery.list': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: false },
  'doc.recovery.restore': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: false },
  'doc.recovery.discard': { category: 'workspace', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'doc.inspect': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.tables': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measures': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.relationships': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.list': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.pages': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmarks': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visuals': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filters': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'security.roles': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.setMeasureExpression': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.object.rename': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.object.setDescription': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.relationship.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.relationship.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.relationship.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.hierarchy.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.hierarchy.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.dependencies': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.move': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.setDataType': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.setSortByColumn': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.object.setFormat': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.object.setDataCategory': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.column.setSummarizeBy': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.markAsDateTable': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.createDateTable': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.table.updateDateTable': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.dataGroup.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.dataGroup.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.relationship.autodetect': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.parameter.createNumericRange': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.parameter.createFields': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.calcGroup.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.calcGroup.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.quickTemplates': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.measure.createQuick': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'qna.schema.get': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'qna.schema.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'qna.schema.importYaml': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'qna.schema.exportYaml': { category: 'export', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'security.role.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'security.role.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'security.role.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.sensitivity.get': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.sensitivity.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.changeDetection.get': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'model.changeDetection.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'model.enableLocalModeling': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.move': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.resize': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.clipboard.copy': { category: 'edit', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.clipboard.cut': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.clipboard.paste': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.formatPainter.apply': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.duplicate': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.rename': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.reorder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.setVisibility': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.setBinding': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.capabilities': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.autoBindField': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.textbox.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.action.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.sort.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.tooltip.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.resource.addImage': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.setType': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.projection.add': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.projection.remove': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.projection.move': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.projection.setAggregation': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.projection.rename': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.theme.listBuiltIn': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.theme.setBuiltIn': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.theme.import': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.theme.export': { category: 'export', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: true },
  'report.theme.customize': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.theme.exportSchema': { category: 'export', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: true },
  'report.settings.setOptimizationPreset': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.calc.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.sparkline.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.format.catalog': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.format.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.format.reset': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.format.setConditional': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.format.clearConditional': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.format.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.setCanvas': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.analytics.list': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.analytics.upsert': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.analytics.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.interactions.set': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.setDrillFilterOtherVisuals': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.reorderZ': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.align': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.distribute': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.group': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.ungroup': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.visual.mergeGroups': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.getMobileLayout': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.page.setMobileLayout': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.rename': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.group': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.setOptions': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.reorder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.bookmark.ungroup': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.slicer.setSyncGroup': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.slicer.getSyncMatrix': { category: 'inspect', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.slicer.applySyncMatrix': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.create': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.update': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.delete': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.reorder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.setSortOrder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.clearAll': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.filter.values': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'report.selection.setVisibility': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.selection.rename': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.selection.setZOrder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.selection.setTabOrder': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.selection.moveInTree': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'report.state.persist': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.applyEdits': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.undo': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.redo': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.history': { category: 'edit', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'doc.save': { category: 'edit', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: true },
  'doc.saveAs': { category: 'edit', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: true },
  'doc.lint': { category: 'lint', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.refresh': { category: 'data', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'data.tables': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.page': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.columnStats': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.loadCsv': { category: 'data', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'data.addDerivedColumn': { category: 'data', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'data.removeDerivedColumn': { category: 'data', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'security.viewAs': { category: 'data', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.query': { category: 'dax', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: false },
  'dax.evaluateMeasure': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'measures.values': { category: 'dax', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: false },
  'dax.diagnostics': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.signatureHelp': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.hover': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.complete': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.tokens': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.references': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'dax.format': { category: 'dax', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'm.diagnostics': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'm.hover': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'm.signatureHelp': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'm.complete': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'm.format': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.list': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.create': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.update': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.delete': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.steps': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.preview': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.applyTransform': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.enterData': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.merge': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.append': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.pivot': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.unpivot': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.addConditionalColumn': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.addIndexColumn': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.columnFromExamples.infer': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.duplicate': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.reference': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.setProperties': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.group.manage': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'query.dependencies': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.privacy.list': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.privacy.set': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.errors.list': { category: 'm', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'query.closeAndApply': { category: 'm', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'data.previewLocalSource': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.importLocalSource': { category: 'data', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'data.recentSources.list': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.recentSources.remove': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'data.recentSources.clear': { category: 'data', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'tmdl.diagnostics': { category: 'tmdl', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'tmdl.complete': { category: 'tmdl', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'tmdl.hover': { category: 'tmdl', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'tmdl.format': { category: 'tmdl', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'tmdl.apply': { category: 'tmdl', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'render.page': { category: 'render', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'render.visual': { category: 'render', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'canvas.render': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.click': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.scroll': { category: 'canvas', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.setSlicer': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.setRange': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.setRelativeDate': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.focus': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.showAsTable': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.setSpotlight': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.sortVisual': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.clearSelections': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.applySlicers': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.setSlicerSearch': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.toggleMatrixRow': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.closePopups': { category: 'canvas', mutatesDocument: true, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.reset': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.applyBookmark': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.tooltip': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.tooltipPage': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.contextMenu': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.drill': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.drillthroughTargets': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.drillthrough': { category: 'canvas', mutatesDocument: true, longRunning: true, agentSafe: true, writesFiles: false },
  'canvas.state': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.setPaused': { category: 'canvas', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'canvas.refreshVisuals': { category: 'canvas', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: false },
  'export.table': { category: 'export', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'export.visualData': { category: 'export', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'export.model': { category: 'export', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: true },
  'export.pdf': { category: 'export', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'export.pptx': { category: 'export', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'export.print': { category: 'export', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'convert.pbip': { category: 'convert', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'convert.pbit': { category: 'convert', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: true },
  'text.parsePeople': { category: 'transform', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'text.previewPeople': { category: 'transform', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.status': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.preview': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
  'ai.explainMeasure': { category: 'ai', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: false },
  'ai.generateMeasure': { category: 'ai', mutatesDocument: false, longRunning: true, agentSafe: true, writesFiles: false },
  'ai.consent.grant': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'ai.consent.revoke': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'ai.settings.set': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'ai.apiKey.set': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'ai.apiKey.clear': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: false, writesFiles: true },
  'ai.assist': { category: 'ai', mutatesDocument: false, longRunning: false, agentSafe: true, writesFiles: false },
} as const satisfies Record<OpsId, unknown>

/** The outcome of a command: its result, or a failure with the error code (`backend`: the IPC call itself failed). */
export type OpsResult<T> = { ok: true; value: T } | { ok: false; error: string; kind: OpErrorCode | 'backend'; data?: unknown }

/** Runs command `id` (the app's `ops_execute` IPC command). */
export type OpsRunner<O> = <K extends OpsId>(id: K, params: OpsParams<K>, options?: O) => Promise<OpsResult<OpsOutput<K>>>

/** Typed wrappers over a runner: `ops.docOpen(params)`. */
export function makeOps<O = undefined>(run: OpsRunner<O>) {
  return {
    /** Lists every command with its metadata (and JSON Schemas with `schemas`). */
    commandsList: (params: CommandsListParams = {}, options?: O) => run('commands.list', params, options),
    /** One command's metadata, examples and parameter/result JSON Schemas. */
    commandsDescribe: (params: CommandsDescribeParams, options?: O) => run('commands.describe', params, options),
    /** Runs ordered steps on the shared workspace; strings like "${d.docId}" reference earlier results named with "as". */
    commandsBatch: (params: CommandsBatchParams, options?: O) => run('commands.batch', params, options),
    /** Discovers the synthetic Acme Outfitters example and MIT Microsoft sample reports available locally. */
    helpSamples: (params: NoParams = {}, options?: O) => run('help.samples', params, options),
    /** Reads AI preparation instructions and table scope from the model. */
    aiPrepGet: (params: AiPrepGetParams, options?: O) => run('ai.prep.get', params, options),
    /** Saves AI instructions and table allow/exclude filters to the model as a reversible edit. */
    aiPrepSet: (params: AiPrepSetParams, options?: O) => run('ai.prep.set', params, options),
    /** Lists verified Q&A/AI answers stored on the model. */
    aiVerifiedAnswersList: (params: VerifiedAnswersListParams, options?: O) => run('ai.verifiedAnswers.list', params, options),
    /** Creates or updates a verified answer on the model as a reversible edit. */
    aiVerifiedAnswersUpsert: (params: VerifiedAnswersUpsertParams, options?: O) => run('ai.verifiedAnswers.upsert', params, options),
    /** Removes a verified answer from the model as a reversible edit. */
    aiVerifiedAnswersRemove: (params: VerifiedAnswersRemoveParams, options?: O) => run('ai.verifiedAnswers.remove', params, options),
    /** Content-based format detection of a file or folder (signals, models, reports) without reading it fully. */
    docDetect: (params: PathParams, options?: O) => run('doc.detect', params, options),
    /** Creates a new in-memory blank PBIP document (empty semantic model compatibility 1600 + PBIR report with Page 1 and base theme CY26SU08). */
    docNew: (params: DocNewParams = {}, options?: O) => run('doc.new', params, options),
    /** Opens a Power BI file or folder into the workspace (no data loaded yet) and returns its docId and summary. */
    docOpen: (params: DocOpenParams, options?: O) => run('doc.open', params, options),
    /** Closes an open document and frees its data; unsaved edits require explicit discardChanges. */
    docClose: (params: DocCloseParams, options?: O) => run('doc.close', params, options),
    /** The open documents of the workspace with their summaries. */
    docList: (params: NoParams = {}, options?: O) => run('doc.list', params, options),
    /** Revision, unsaved edits, undo/redo, whether doc.save can save in place, and the project files changed on disk by other programs since the open or last save. */
    docStatus: (params: DocParams, options?: O) => run('doc.status', params, options),
    /** The project files added, changed or removed on disk by other programs (Git, editors, Power BI Desktop) since the open or last save. */
    docExternalChanges: (params: DocParams, options?: O) => run('doc.externalChanges', params, options),
    /** Rereads an open document from its files (e.g. after external changes), keeping its docId; drops its undo history, loaded data and canvas state. Unsaved edits require explicit discardChanges. */
    docReload: (params: DocReloadParams, options?: O) => run('doc.reload', params, options),
    /** Semantic diff of a document against its files on disk, another open document or a path: the objects added, removed and changed, with the differing properties. */
    docDiff: (params: DocDiffParams, options?: O) => run('doc.diff', params, options),
    /** The recovery journals of unsaved edits left by documents that were not saved or closed (e.g. after a crash). */
    docRecoveryList: (params: NoParams = {}, options?: O) => run('doc.recovery.list', params, options),
    /** Reopens the document of a recovery journal and replays its unsaved edits; the result is unsaved until doc.save. */
    docRecoveryRestore: (params: RecoveryIdParams, options?: O) => run('doc.recovery.restore', params, options),
    /** Deletes a recovery journal and the unsaved edits it holds. */
    docRecoveryDiscard: (params: RecoveryIdParams, options?: O) => run('doc.recovery.discard', params, options),
    /** The full model, reports and reader diagnostics: the `dashcraft inspect --json` schema (schemaVersion 1). */
    docInspect: (params: DocInspectParams, options?: O) => run('doc.inspect', params, options),
    /** Every model table with its columns, measure names, partitions, hierarchies and loaded row count. */
    modelTables: (params: ModelParams, options?: O) => run('model.tables', params, options),
    /** Every measure with its table, DAX, format string, description and display folder. */
    modelMeasures: (params: ModelMeasuresParams, options?: O) => run('model.measures', params, options),
    /** Every relationship: id, from/to columns, cardinalities, cross-filter direction, active flag. */
    modelRelationships: (params: DocParams, options?: O) => run('model.relationships', params, options),
    /** The document's reports: name, dataset reference, theme, page and visual counts, report filters. */
    reportList: (params: DocParams, options?: O) => run('report.list', params, options),
    /** The pages of a report: names, size, visibility, visual and filter counts. */
    reportPages: (params: ReportParams, options?: O) => run('report.pages', params, options),
    /** The bookmarks of a report in pane order: group, page shown, Data/Display/Current page options and target visuals. */
    reportBookmarks: (params: ReportParams, options?: O) => run('report.bookmarks', params, options),
    /** The visuals of a page: type, title, position, bound fields and visual filters. */
    reportVisuals: (params: PageParams, options?: O) => run('report.visuals', params, options),
    /** A report's filters (plus a page's) translated to column filters, with the ones that cannot be applied (Top N, relative date…). */
    reportFilters: (params: ReportFiltersParams, options?: O) => run('report.filters', params, options),
    /** The model's row-level security roles (permission, DAX table filters, members, dynamic or not) and the current "View as" state. */
    securityRoles: (params: DocParams, options?: O) => run('security.roles', params, options),
    /** Replaces a measure's DAX expression as one undoable document edit. */
    modelSetMeasureExpression: (params: SetMeasureExpressionParams, options?: O) => run('model.setMeasureExpression', params, options),
    /** Renames a table, column, measure or M query/parameter as one undoable edit; DAX, M and report references follow and loaded data is kept. dryRun previews it. */
    modelObjectRename: (params: RenameObjectParams, options?: O) => run('model.object.rename', params, options),
    /** Sets or clears the description of a table, column, measure or other model object as one undoable edit. */
    modelObjectSetDescription: (params: SetObjectDescriptionParams, options?: O) => run('model.object.setDescription', params, options),
    /** Adds a DAX measure to a table as one undoable edit and returns its id. */
    modelMeasureCreate: (params: CreateMeasureParams, options?: O) => run('model.measure.create', params, options),
    /** Changes a measure's expression, format string, display folder, description or visibility as one undoable edit. */
    modelMeasureUpdate: (params: UpdateMeasureParams, options?: O) => run('model.measure.update', params, options),
    /** Deletes a measure as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. */
    modelMeasureDelete: (params: DeleteMeasureParams, options?: O) => run('model.measure.delete', params, options),
    /** Adds a relationship between two columns as one undoable edit; filters follow it at once and warnings report what the engine finds in the loaded data. */
    modelRelationshipCreate: (params: CreateRelationshipParams, options?: O) => run('model.relationship.create', params, options),
    /** Changes a relationship's cardinality, cross-filter direction, security filtering or active state as one undoable edit; filters follow it at once. */
    modelRelationshipUpdate: (params: UpdateRelationshipParams, options?: O) => run('model.relationship.update', params, options),
    /** Deletes a relationship as one undoable edit and lists the DAX that names it (USERELATIONSHIP, CROSSFILTER); dryRun only lists it. */
    modelRelationshipDelete: (params: DeleteRelationshipParams, options?: O) => run('model.relationship.delete', params, options),
    /** Adds a DAX calculated column to a table as one undoable edit, computes it over the loaded data and infers its data type unless dataType is given. */
    modelColumnCreate: (params: CreateColumnParams, options?: O) => run('model.column.create', params, options),
    /** Changes a calculated column's expression or data type, or a column's format, folder, description or visibility; what depends on it is recomputed over the loaded data. */
    modelColumnUpdate: (params: UpdateColumnParams, options?: O) => run('model.column.update', params, options),
    /** Deletes a calculated column as one undoable edit and lists what referred to it; refuses data columns and columns used by relationships, hierarchies or sort orders. dryRun only checks. */
    modelColumnDelete: (params: DeleteColumnParams, options?: O) => run('model.column.delete', params, options),
    /** Adds a DAX calculated table as one undoable edit: its columns and their data types come from the expression's result over the loaded data, and it is computed at once. */
    modelTableCreate: (params: CreateTableParams, options?: O) => run('model.table.create', params, options),
    /** Changes a calculated table's DAX expression, its columns following the result, or a table's description or visibility; the table and what depends on it are recomputed. */
    modelTableUpdate: (params: UpdateTableParams, options?: O) => run('model.table.update', params, options),
    /** Deletes a table with its columns, measures, relationships and role row filters as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. */
    modelTableDelete: (params: DeleteTableParams, options?: O) => run('model.table.delete', params, options),
    /** Adds a user hierarchy over columns of a table as one undoable edit; levels are listed top first and named after their columns unless named. */
    modelHierarchyCreate: (params: CreateHierarchyParams, options?: O) => run('model.hierarchy.create', params, options),
    /** Deletes a user hierarchy with its levels as one undoable edit and lists the report fields that used it; dryRun only lists them. */
    modelHierarchyDelete: (params: DeleteHierarchyParams, options?: O) => run('model.hierarchy.delete', params, options),
    /** Lists what refers to a table, column, measure or relationship: DAX, relationships, hierarchies, sort-by columns, roles and report fields. */
    modelDependencies: (params: DependenciesParams, options?: O) => run('model.dependencies', params, options),
    /** Moves a measure to a different home table while preserving its ObjectId and lineageTag. */
    modelMeasureMove: (params: ModelMeasureMoveParams, options?: O) => run('model.measure.move', params, options),
    /** Changes a column's data type. */
    modelColumnSetDataType: (params: ModelColumnSetDataTypeParams, options?: O) => run('model.column.setDataType', params, options),
    /** Sets or clears a column's sort-by column, validating against cycles. */
    modelColumnSetSortByColumn: (params: ModelColumnSetSortByColumnParams, options?: O) => run('model.column.setSortByColumn', params, options),
    /** Applies a structured format (currency, percentage, comma, decimal digits, or custom) to a column or measure. */
    modelObjectSetFormat: (params: ModelObjectSetFormatParams, options?: O) => run('model.object.setFormat', params, options),
    /** Sets or clears the data category of a column, measure, or table. */
    modelObjectSetDataCategory: (params: ModelObjectSetDataCategoryParams, options?: O) => run('model.object.setDataCategory', params, options),
    /** Sets or clears a column's default summarization. */
    modelColumnSetSummarizeBy: (params: ModelColumnSetSummarizeByParams, options?: O) => run('model.column.setSummarizeBy', params, options),
    /** Marks or unmarks a table as a date table with an optional date key column and calendar options. */
    modelTableMarkAsDateTable: (params: ModelTableMarkAsDateTableParams, options?: O) => run('model.table.markAsDateTable', params, options),
    /** Creates a calculated date table marked with dataCategory = Time. */
    modelTableCreateDateTable: (params: ModelTableCreateDateTableParams, options?: O) => run('model.table.createDateTable', params, options),
    /** Updates a date table's date key column and calendar options. */
    modelTableUpdateDateTable: (params: ModelTableUpdateDateTableParams, options?: O) => run('model.table.updateDateTable', params, options),
    /** Creates a new grouped or binned calculated column from a source column. */
    modelDataGroupCreate: (params: ModelDataGroupCreateParams, options?: O) => run('model.dataGroup.create', params, options),
    /** Updates an existing data-group calculated column's bins or list buckets. */
    modelDataGroupUpdate: (params: ModelDataGroupUpdateParams, options?: O) => run('model.dataGroup.update', params, options),
    /** Scans model tables for matching key columns and optionally creates non-conflicting relationships. */
    modelRelationshipAutodetect: (params: ModelRelationshipAutodetectParams, options?: O) => run('model.relationship.autodetect', params, options),
    /** Creates a What-if numeric range parameter table (GENERATESERIES), SELECTEDVALUE measure, and optional slicer. */
    modelParameterCreateNumericRange: (params: ModelParameterCreateNumericRangeParams, options?: O) => run('model.parameter.createNumericRange', params, options),
    /** Creates a Field Parameter calculated table using NAMEOF and ParameterMetadata. */
    modelParameterCreateFields: (params: ModelParameterCreateFieldsParams, options?: O) => run('model.parameter.createFields', params, options),
    /** Creates a calculation group table with calculation items. */
    modelCalcGroupCreate: (params: ModelCalcGroupCreateParams, options?: O) => run('model.calcGroup.create', params, options),
    /** Updates calculation items, precedence, and selection expressions of a calculation group. */
    modelCalcGroupUpdate: (params: ModelCalcGroupUpdateParams, options?: O) => run('model.calcGroup.update', params, options),
    /** Returns the catalog of 30 standardized DAX quick-measure templates. */
    modelMeasureQuickTemplates: (params: EmptyParams = {}, options?: O) => run('model.measure.quickTemplates', params, options),
    /** Generates a standardized DAX quick measure from a template and adds it to the model. */
    modelMeasureCreateQuick: (params: ModelMeasureCreateQuickParams, options?: O) => run('model.measure.createQuick', params, options),
    /** Reads Q&A synonyms and reviewed terms from the model's culture linguistic metadata. */
    qnaSchemaGet: (params: QnaSchemaGetParams, options?: O) => run('qna.schema.get', params, options),
    /** Updates Q&A synonyms and reviewed terms in the model's culture linguistic metadata. */
    qnaSchemaUpdate: (params: QnaSchemaUpdateParams, options?: O) => run('qna.schema.update', params, options),
    /** Parses a YAML linguistic schema (Entities & Words) and saves it to the model. */
    qnaSchemaImportYaml: (params: QnaSchemaImportYamlParams, options?: O) => run('qna.schema.importYaml', params, options),
    /** Exports the model's Q&A synonyms as a YAML linguistic schema. */
    qnaSchemaExportYaml: (params: QnaSchemaGetParams, options?: O) => run('qna.schema.exportYaml', params, options),
    /** Creates a row-level / object-level security role in the model. */
    securityRoleCreate: (params: SecurityRoleCreateParams, options?: O) => run('security.role.create', params, options),
    /** Updates a security role's name, permissions, and RLS/OLS filters. */
    securityRoleUpdate: (params: SecurityRoleUpdateParams, options?: O) => run('security.role.update', params, options),
    /** Removes a security role from the model. */
    securityRoleDelete: (params: SecurityRoleDeleteParams, options?: O) => run('security.role.delete', params, options),
    /** Reads the Microsoft Purview sensitivity label metadata from the model. */
    modelSensitivityGet: (params: ModelSensitivityGetParams, options?: O) => run('model.sensitivity.get', params, options),
    /** Assigns or clears the sensitivity label on the model as a reversible edit. */
    modelSensitivitySet: (params: ModelSensitivitySetParams, options?: O) => run('model.sensitivity.set', params, options),
    /** Reads automatic page refresh change-detection settings from the model. */
    modelChangeDetectionGet: (params: ModelChangeDetectionGetParams, options?: O) => run('model.changeDetection.get', params, options),
    /** Configures automatic change detection (DirectQuery/composite) as a reversible edit. */
    modelChangeDetectionSet: (params: ModelChangeDetectionSetParams, options?: O) => run('model.changeDetection.set', params, options),
    /** Converts a live-connected (byConnection) report into a local editable composite model. */
    modelEnableLocalModeling: (params: ModelEnableLocalModelingParams, options?: O) => run('model.enableLocalModeling', params, options),
    /** Moves a visual or a visual group (with the visuals in it) on its page as one undoable edit. */
    reportVisualMove: (params: MoveVisualParams, options?: O) => run('report.visual.move', params, options),
    /** Resizes a visual or a visual group (top-left corner fixed; the visuals in a group scale with it unless it scrolls) as one undoable edit. */
    reportVisualResize: (params: ResizeVisualParams, options?: O) => run('report.visual.resize', params, options),
    /** Deletes one or more visuals or visual groups (and their internal interactions) as one undoable edit. */
    reportVisualDelete: (params: DeleteVisualsParams, options?: O) => run('report.visual.delete', params, options),
    /** Copies one or more visuals or visual groups to the workspace clipboard and returns the structured payload. */
    reportClipboardCopy: (params: CopyVisualsParams, options?: O) => run('report.clipboard.copy', params, options),
    /** Copies one or more visuals or visual groups to the clipboard and deletes them as one undoable edit. */
    reportClipboardCut: (params: CopyVisualsParams, options?: O) => run('report.clipboard.cut', params, options),
    /** Pastes visuals from the workspace clipboard or a payload onto a report page as one undoable edit. */
    reportClipboardPaste: (params: PasteVisualsParams, options?: O) => run('report.clipboard.paste', params, options),
    /** Copies formatting from a source visual onto a target visual or visual group (cascading to group members) in one undoable edit. */
    reportFormatPainterApply: (params: FormatPainterApplyParams, options?: O) => run('report.formatPainter.apply', params, options),
    /** Adds a new blank page to a report as an undoable edit. */
    reportPageCreate: (params: PageCreateParams, options?: O) => run('report.page.create', params, options),
    /** Duplicates an existing report page and all its visuals. */
    reportPageDuplicate: (params: PageDuplicateParams, options?: O) => run('report.page.duplicate', params, options),
    /** Renames a report page's display name. */
    reportPageRename: (params: PageRenameParams, options?: O) => run('report.page.rename', params, options),
    /** Deletes a report page (refuses to delete the last remaining page). */
    reportPageDelete: (params: PageDeleteParams, options?: O) => run('report.page.delete', params, options),
    /** Reorders pages in a report using a full permutation of page IDs. */
    reportPageReorder: (params: PageReorderParams, options?: O) => run('report.page.reorder', params, options),
    /** Shows or hides a report page in reading view. */
    reportPageSetVisibility: (params: PageSetVisibilityParams, options?: O) => run('report.page.setVisibility', params, options),
    /** Sets a page's binding type, target fields, cross-report scope and keep-all-filters option using Power BI's exact PBIR omission rules. */
    reportPageSetBinding: (params: PageSetBindingParams, options?: O) => run('report.page.setBinding', params, options),
    /** Returns typed dataRoles, conditions, mappings, and flags for built-in visuals. */
    reportVisualCapabilities: (params: VisualCapabilitiesParams = {}, options?: O) => run('report.visual.capabilities', params, options),
    /** Adds a visual, button, navigator, shape, textbox, image, or custom visual metadata container to a page. */
    reportVisualCreate: (params: VisualCreateParams, options?: O) => run('report.visual.create', params, options),
    /** Binds a field to the first compatible role of a selected visual, or creates the Power BI recommended visual on the canvas (using autoviz scoring and default aggregation). */
    reportVisualAutoBindField: (params: AutoBindFieldParams, options?: O) => run('report.visual.autoBindField', params, options),
    /** Updates rich-text paragraphs, runs, styles, links, lists and dynamic DAX value runs on a textbox visual as one undoable edit. */
    reportVisualTextboxSet: (params: VisualTextboxSetParams, options?: O) => run('report.visual.textbox.set', params, options),
    /** Configures visualContainerObjects.visualLink on a button, shape or image as an undoable edit. */
    reportVisualActionSet: (params: VisualActionSetParams, options?: O) => run('report.visual.action.set', params, options),
    /** Persists query.sortDefinition on a visual as an undoable edit (omitted when clauses is empty). */
    reportVisualSortSet: (params: VisualSortSetParams, options?: O) => run('report.visual.sort.set', params, options),
    /** Configures visualContainerObjects.visualTooltip (default, reportPage with optional page section, or off). */
    reportVisualTooltipSet: (params: VisualTooltipSetParams, options?: O) => run('report.visual.tooltip.set', params, options),
    /** Adds an image asset to the report's RegisteredResources package. */
    reportResourceAddImage: (params: ResourceAddImageParams, options?: O) => run('report.resource.addImage', params, options),
    /** Changes a visual's type and migrates compatible field projections. */
    reportVisualSetType: (params: VisualSetTypeParams, options?: O) => run('report.visual.setType', params, options),
    /** Validates dataRole constraints and adds a column or measure projection to a visual. */
    reportVisualProjectionAdd: (params: ProjectionAddParams, options?: O) => run('report.visual.projection.add', params, options),
    /** Removes a projection from a visual's data role. */
    reportVisualProjectionRemove: (params: ProjectionRemoveParams, options?: O) => run('report.visual.projection.remove', params, options),
    /** Moves a field projection within a role or to another compatible role. */
    reportVisualProjectionMove: (params: ProjectionMoveParams, options?: O) => run('report.visual.projection.move', params, options),
    /** Changes or clears the implicit aggregation of a column projection. */
    reportVisualProjectionSetAggregation: (params: ProjectionSetAggregationParams, options?: O) => run('report.visual.projection.setAggregation', params, options),
    /** Sets or clears the display name of a field projection on a visual. */
    reportVisualProjectionRename: (params: ProjectionRenameParams, options?: O) => run('report.visual.projection.rename', params, options),
    /** Returns the CY26SU08 base theme and all 23 built-in Power BI report themes. */
    reportThemeListBuiltIn: (params: ThemeListBuiltInParams = {}, options?: O) => run('report.theme.listBuiltIn', params, options),
    /** Applies one of the 23 built-in report themes over the CY26SU08 base theme. */
    reportThemeSetBuiltIn: (params: ThemeSetBuiltInParams, options?: O) => run('report.theme.setBuiltIn', params, options),
    /** Imports a Power BI theme JSON file or object into the report. */
    reportThemeImport: (params: ThemeImportParams, options?: O) => run('report.theme.import', params, options),
    /** Returns the report's active merged theme JSON and optionally writes it to disk. */
    reportThemeExport: (params: ThemeExportParams, options?: O) => run('report.theme.export', params, options),
    /** Applies a JSON patch (colors, textClasses, visualStyles) to the active report theme. */
    reportThemeCustomize: (params: ThemeCustomizeParams, options?: O) => run('report.theme.customize', params, options),
    /** Returns the Power BI report theme JSON Schema and optionally writes it to disk. */
    reportThemeExportSchema: (params: ThemeExportSchemaParams = {}, options?: O) => run('report.theme.exportSchema', params, options),
    /** Applies an Optimize tab preset (Interactivity, Query reduction, or Customize) to the report's slowDataSourceSettings. */
    reportSettingsSetOptimizationPreset: (params: SetOptimizationPresetParams, options?: O) => run('report.settings.setOptimizationPreset', params, options),
    /** Sets the ordered list of visual calculations on a visual (newVisualCalc). */
    reportVisualCalcSet: (params: VisualCalcSetParams, options?: O) => run('report.visual.calc.set', params, options),
    /** Configures sparkline columns on a table or matrix visual (insertSparklines). */
    reportVisualSparklineSet: (params: VisualSparklineSetParams, options?: O) => run('report.visual.sparkline.set', params, options),
    /** Returns the typed formatting cards and properties (Visual, General, and Page) for a visual type. */
    reportVisualFormatCatalog: (params: VisualFormatCatalogParams, options?: O) => run('report.visual.format.catalog', params, options),
    /** Sets or resets a formatting property on a visual's objects or containerObjects. */
    reportVisualFormatSet: (params: VisualFormatSetParams, options?: O) => run('report.visual.format.set', params, options),
    /** Resets a formatting property on a visual back to its theme default. */
    reportVisualFormatReset: (params: VisualFormatResetParams, options?: O) => run('report.visual.format.reset', params, options),
    /** Applies Gradient, Rules, Field Value, Data Bars, Icons, Web URL, or Text Expression conditional formatting (`fx`) to a visual property. */
    reportVisualFormatSetConditional: (params: VisualFormatSetConditionalParams, options?: O) => run('report.visual.format.setConditional', params, options),
    /** Removes conditional formatting (`fx`) from a visual property. */
    reportVisualFormatClearConditional: (params: VisualFormatResetParams, options?: O) => run('report.visual.format.clearConditional', params, options),
    /** Sets or resets a page formatting property (canvas size, background, wallpaper). */
    reportPageFormatSet: (params: PageFormatSetParams, options?: O) => run('report.page.format.set', params, options),
    /** Configures a page's canvas size preset/dimensions, background, and wallpaper (`outspace`). */
    reportPageSetCanvas: (params: PageSetCanvasParams, options?: O) => run('report.page.setCanvas', params, options),
    /** Lists supported analytics features and configured reference lines, error bars, forecast, and anomaly detection for a visual. */
    reportVisualAnalyticsList: (params: VisualAnalyticsListParams, options?: O) => run('report.visual.analytics.list', params, options),
    /** Creates or updates an analytics reference line, error bars, forecast, or anomaly detection configuration on a visual. */
    reportVisualAnalyticsUpsert: (params: VisualAnalyticsUpsertParams, options?: O) => run('report.visual.analytics.upsert', params, options),
    /** Removes an analytics reference line, error bars, forecast, or anomaly detection entry from a visual. */
    reportVisualAnalyticsDelete: (params: VisualAnalyticsDeleteParams, options?: O) => run('report.visual.analytics.delete', params, options),
    /** Sets or clears the cross-filter interaction mode (filter, highlight, none, default) between two visuals. */
    reportInteractionsSet: (params: InteractionsSetParams, options?: O) => run('report.interactions.set', params, options),
    /** Toggles whether drilling in a visual filters other visuals on the page. */
    reportVisualSetDrillFilterOtherVisuals: (params: VisualSetDrillFilterParams, options?: O) => run('report.visual.setDrillFilterOtherVisuals', params, options),
    /** Brings forward, brings to front, sends backward, or sends to back selected visuals. */
    reportVisualReorderZ: (params: VisualReorderZParams, options?: O) => run('report.visual.reorderZ', params, options),
    /** Aligns selected visuals to the page (when 1 visual) or selection bounds (when 2+ visuals). */
    reportVisualAlign: (params: VisualAlignParams, options?: O) => run('report.visual.align', params, options),
    /** Evenly distributes 3 or more selected visuals horizontally or vertically. */
    reportVisualDistribute: (params: VisualDistributeParams, options?: O) => run('report.visual.distribute', params, options),
    /** Groups 2 or more visuals into a visual group. */
    reportVisualGroup: (params: VisualGroupParams, options?: O) => run('report.visual.group', params, options),
    /** Dissolves a visual group, returning its direct children to the page. */
    reportVisualUngroup: (params: VisualUngroupParams, options?: O) => run('report.visual.ungroup', params, options),
    /** Merges 2 or more visual groups into the first group. */
    reportVisualMergeGroups: (params: VisualMergeGroupsParams, options?: O) => run('report.visual.mergeGroups', params, options),
    /** Returns the placed 9:16 mobile layout rectangles and unplaced visual names for a page. */
    reportPageGetMobileLayout: (params: PageGetMobileLayoutParams, options?: O) => run('report.page.getMobileLayout', params, options),
    /** Saves or clears the 9:16 mobile layout configuration for a report page. */
    reportPageSetMobileLayout: (params: PageSetMobileLayoutParams, options?: O) => run('report.page.setMobileLayout', params, options),
    /** Adds a new bookmark to the report, capturing current canvas state if explorationState is omitted. */
    reportBookmarkCreate: (params: BookmarkCreateParams, options?: O) => run('report.bookmark.create', params, options),
    /** Updates an existing bookmark's options or recaptures its exploration state from the canvas. */
    reportBookmarkUpdate: (params: BookmarkUpdateParams, options?: O) => run('report.bookmark.update', params, options),
    /** Renames a bookmark or bookmark group. */
    reportBookmarkRename: (params: BookmarkRenameParams, options?: O) => run('report.bookmark.rename', params, options),
    /** Deletes a bookmark or bookmark group from the report. */
    reportBookmarkDelete: (params: BookmarkDeleteParams, options?: O) => run('report.bookmark.delete', params, options),
    /** Groups one or more bookmarks into a bookmark group. */
    reportBookmarkGroup: (params: BookmarkGroupParams, options?: O) => run('report.bookmark.group', params, options),
    /** Updates Data, Display, Current page, and All/Selected visuals flags on a bookmark. */
    reportBookmarkSetOptions: (params: BookmarkSetOptionsParams, options?: O) => run('report.bookmark.setOptions', params, options),
    /** Reorders bookmarks at the root level or inside a bookmark group. */
    reportBookmarkReorder: (params: BookmarkReorderParams, options?: O) => run('report.bookmark.reorder', params, options),
    /** Ungroups a bookmark group, promoting its children to the root list. */
    reportBookmarkUngroup: (params: BookmarkUngroupParams, options?: O) => run('report.bookmark.ungroup', params, options),
    /** Assigns or clears a slicer's sync group across pages. */
    reportSlicerSetSyncGroup: (params: SlicerSetSyncGroupParams, options?: O) => run('report.slicer.setSyncGroup', params, options),
    /** Returns the multi-page Sync Slicers matrix and group options for a slicer. */
    reportSlicerGetSyncMatrix: (params: SlicerGetSyncMatrixParams, options?: O) => run('report.slicer.getSyncMatrix', params, options),
    /** Applies multi-page Sync Slicers matrix changes, cloning missing slicers and propagating selections. */
    reportSlicerApplySyncMatrix: (params: SlicerApplySyncMatrixParams, options?: O) => run('report.slicer.applySyncMatrix', params, options),
    /** Adds a new filter card on a report, page, or visual. */
    reportFilterCreate: (params: FilterCreateParams, options?: O) => run('report.filter.create', params, options),
    /** Updates an existing filter's type, condition, visibility, lock, or display name. */
    reportFilterUpdate: (params: FilterUpdateParams, options?: O) => run('report.filter.update', params, options),
    /** Removes a filter card from a report, page, or visual. */
    reportFilterDelete: (params: FilterDeleteParams, options?: O) => run('report.filter.delete', params, options),
    /** Reorders filter cards in a scope and switches its sort order to Custom. */
    reportFilterReorder: (params: FilterReorderParams, options?: O) => run('report.filter.reorder', params, options),
    /** Sets how filter cards in a scope are sorted (ascending, descending, or custom). */
    reportFilterSetSortOrder: (params: FilterSetSortOrderParams, options?: O) => run('report.filter.setSortOrder', params, options),
    /** Clears all filter conditions in a scope while keeping the filter cards. */
    reportFilterClearAll: (params: FilterClearAllParams, options?: O) => run('report.filter.clearAll', params, options),
    /** Returns paginated distinct values with row counts for a categorical filter card. */
    reportFilterValues: (params: FilterValuesParams, options?: O) => run('report.filter.values', params, options),
    /** Shows or hides one or more visuals on a page and clears highlights when hiding. */
    reportSelectionSetVisibility: (params: SelectionSetVisibilityParams, options?: O) => run('report.selection.setVisibility', params, options),
    /** Renames a visual's title or a visual group's display name in the Selection Pane. */
    reportSelectionRename: (params: SelectionRenameParams, options?: O) => run('report.selection.rename', params, options),
    /** Moves a visual relative to neighbors or applies an explicit layer order using midpoint spacing. */
    reportSelectionSetZOrder: (params: SelectionSetZOrderParams, options?: O) => run('report.selection.setZOrder', params, options),
    /** Sets explicit tab order values, hides visuals from tab order (<0), or resets by position. */
    reportSelectionSetTabOrder: (params: SelectionSetTabOrderParams, options?: O) => run('report.selection.setTabOrder', params, options),
    /** Moves visuals into a group, out to the page root, or merges them into an existing group. */
    reportSelectionMoveInTree: (params: SelectionMoveInTreeParams, options?: O) => run('report.selection.moveInTree', params, options),
    /** Writes the applied slicer selections and changed filters into the report as one undoable edit, so a save keeps them; refused when persistent filters are off. */
    reportStatePersist: (params: PersistStateParams, options?: O) => run('report.state.persist', params, options),
    /** Applies a group of document edits atomically as one undoable history step. */
    docApplyEdits: (params: ApplyEditsParams, options?: O) => run('doc.applyEdits', params, options),
    /** Undoes the latest document edit. */
    docUndo: (params: DocumentParams, options?: O) => run('doc.undo', params, options),
    /** Reapplies the latest undone document edit. */
    docRedo: (params: DocumentParams, options?: O) => run('doc.redo', params, options),
    /** Returns the document revision, dirty state and undo/redo availability. */
    docHistory: (params: DocumentParams, options?: O) => run('doc.history', params, options),
    /** Saves the edits into the opened PBIP project, writing only changed files; files changed on disk since the open are a conflict unless overwrite. */
    docSave: (params: DocumentSaveParams, options?: O) => run('doc.save', params, options),
    /** Saves the document, edits included, as a new PBIP project from any format and continues editing there: later doc.save writes to it; imported data is not carried over. */
    docSaveAs: (params: DocumentSaveAsParams, options?: O) => run('doc.saveAs', params, options),
    /** Broken-reference checks (visual fields, queryRefs, filters, DAX/M, relationships, layout) as the `lint --json` report. */
    docLint: (params: DocLintParams, options?: O) => run('doc.lint', params, options),
    /** Loads the data offline (PBIP cache, M partitions with the blob map, embedded PBIX data, calculated objects); per-table rows, time and status. */
    dataRefresh: (params: DataRefreshParams, options?: O) => run('data.refresh', params, options),
    /** Loaded rows, columns and last refresh status of every table, the derived columns and the local data cache. */
    dataTables: (params: DocParams, options?: O) => run('data.tables', params, options),
    /** One page of a table's rows (sorted, SQL-filtered), raw or formatted; loads the data on first use. */
    dataPage: (params: DataPageParams, options?: O) => run('data.page', params, options),
    /** Rows, blanks, distinct count, min and max of one column; loads the data on first use. */
    dataColumnStats: (params: ColumnParams, options?: O) => run('data.columnStats', params, options),
    /** Replaces a table's data with a CSV ("Load CSV manually…") and recomputes what depends on it. */
    dataLoadCsv: (params: DataLoadCsvParams, options?: O) => run('data.loadCsv', params, options),
    /** Adds a session-only column (people parsing or a DAX expression), re-applied after every refresh; never saved to the model. */
    dataAddDerivedColumn: (params: DataAddDerivedColumnParams, options?: O) => run('data.addDerivedColumn', params, options),
    /** Removes a session derived column from the table data and the session model. */
    dataRemoveDerivedColumn: (params: DerivedRefParams, options?: O) => run('data.removeDerivedColumn', params, options),
    /** Views the data as security roles and/or a user (row-level security, union of roles); empty roles and no user stop it. Visible rows per table. */
    securityViewAs: (params: SecurityViewAsParams, options?: O) => run('security.viewAs', params, options),
    /** Evaluates a DAX query (EVALUATE …) and returns columns and rows per result table; loads the data on first use. */
    daxQuery: (params: DaxQueryParams, options?: O) => run('dax.query', params, options),
    /** One measure's value (raw and formatted, or ⚠ error with its DAX) under report/page and column filters. */
    daxEvaluateMeasure: (params: EvaluateMeasureParams, options?: O) => run('dax.evaluateMeasure', params, options),
    /** Every measure's formatted value under optional report/page filters; failed measures show ⚠ and their DAX. */
    measuresValues: (params: MeasuresValuesParams, options?: O) => run('measures.values', params, options),
    /** Syntax errors, unknown tables, columns and measures (with a did-you-mean suggestion), wrong argument counts and functions DashCraft cannot evaluate, for a DAX expression or query; no data is loaded. */
    daxDiagnostics: (params: DaxDiagnosticsParams, options?: O) => run('dax.diagnostics', params, options),
    /** The DAX function call around a cursor: its signature, parameters, return type, description and the parameter the cursor is in; works on text that does not parse yet. */
    daxSignatureHelp: (params: DaxSignatureHelpParams, options?: O) => run('dax.signatureHelp', params, options),
    /** Describes the DAX function, table, column, measure, variable or keyword at a cursor: signature and description, data type, expression, format string; no data is loaded. */
    daxHover: (params: DaxHoverParams, options?: O) => run('dax.hover', params, options),
    /** The DAX functions, tables, columns, measures, variables and keywords that fit at a cursor, best match first, with the text to insert; works on text that does not parse yet. */
    daxComplete: (params: DaxCompleteParams, options?: O) => run('dax.complete', params, options),
    /** What every token of a DAX text is (keyword, function, table, column, measure, variable, parameter, literal, comment) for highlighting, with declarations and unknown names marked. */
    daxTokens: (params: DaxTokensParams, options?: O) => run('dax.tokens', params, options),
    /** The symbol at a cursor in a DAX text, where the text declares it and every place it occurs (go to definition, find references); model objects carry their objectId. */
    daxReferences: (params: DaxReferencesParams, options?: O) => run('dax.references', params, options),
    /** Lays out a DAX expression or query within a line width, keeping comments and meaning (only whitespace and keyword/function case change); idempotent, no data is loaded. */
    daxFormat: (params: DaxFormatParams, options?: O) => run('dax.format', params, options),
    /** Syntax errors, unknown names, wrong argument counts and unsupported names in an M query or section, with Power BI Desktop's messages. */
    mDiagnostics: (params: MDiagnosticsParams, options?: O) => run('m.diagnostics', params, options),
    /** Describes the M name at a cursor as Power BI Desktop binds it: step, parameter or field of the text, query, parameter or table of the model, library name or keyword. */
    mHover: (params: MHoverParams, options?: O) => run('m.hover', params, options),
    /** The M function call around a cursor: library function, #date-style constructor, function step or function query, its parameters and the one the cursor is in; works on unparsed text. */
    mSignatureHelp: (params: MSignatureHelpParams, options?: O) => run('m.signatureHelp', params, options),
    /** The M names that fit at a cursor, best match first, with the text to insert: steps and parameters in scope, the model's queries, keywords, library names, or types after as. */
    mComplete: (params: MCompleteParams, options?: O) => run('m.complete', params, options),
    /** Lays out an M query or section within a line width, one let step per line, keeping comments and meaning (only whitespace changes); idempotent, nothing is evaluated. */
    mFormat: (params: MFormatParams, options?: O) => run('m.format', params, options),
    /** Lists all M-partitioned tables and named M expressions/parameters with their parsed let-steps. */
    queryList: (params: QueryListParams, options?: O) => run('query.list', params, options),
    /** Creates a new named M query or Power Query parameter as an undoable edit. */
    queryCreate: (params: QueryCreateParams, options?: O) => run('query.create', params, options),
    /** Updates a table's M partition or a named M expression/parameter as an undoable edit. */
    queryUpdate: (params: QueryUpdateParams, options?: O) => run('query.update', params, options),
    /** Deletes a named M expression/parameter or M-partitioned table as an undoable edit. */
    queryDelete: (params: QueryDeleteParams, options?: O) => run('query.delete', params, options),
    /** Parses an M expression into its top-level let-steps. */
    querySteps: (params: QueryStepsParams, options?: O) => run('query.steps', params, options),
    /** Evaluates an M query (or an intermediate let-step) and returns preview rows, schema, and optional column quality/distribution profiles. */
    queryPreview: (params: QueryPreviewParams, options?: O) => run('query.preview', params, options),
    /** Applies a structured Power Query transformation (promote headers, filter, sort, group, rename, replace, etc.) to an M expression. */
    queryApplyTransform: (params: QueryApplyTransformParams, options?: O) => run('query.applyTransform', params, options),
    /** Creates a new model table from inline grid data using Power BI Desktop's compressed Table.FromRows M pattern and loads it into the engine. */
    queryEnterData: (params: QueryEnterDataParams, options?: O) => run('query.enterData', params, options),
    /** Generates Table.NestedJoin or Table.FuzzyNestedJoin across all 6 join kinds, in-place or as a new query. */
    queryMerge: (params: QueryMergeParams, options?: O) => run('query.merge', params, options),
    /** Generates Table.Combine across two or more queries, in-place or as a new query. */
    queryAppend: (params: QueryAppendParams, options?: O) => run('query.append', params, options),
    /** Appends a Table.Pivot step using the specified names, values, and aggregation function. */
    queryPivot: (params: QueryPivotParams, options?: O) => run('query.pivot', params, options),
    /** Appends a Table.Unpivot or Table.UnpivotOtherColumns step. */
    queryUnpivot: (params: QueryUnpivotParams, options?: O) => run('query.unpivot', params, options),
    /** Appends a Table.AddColumn step with an if/else if/else conditional expression. */
    queryAddConditionalColumn: (params: QueryAddConditionalColumnParams, options?: O) => run('query.addConditionalColumn', params, options),
    /** Appends a Table.AddIndexColumn step with configurable start and increment. */
    queryAddIndexColumn: (params: QueryAddIndexColumnParams, options?: O) => run('query.addIndexColumn', params, options),
    /** Synthesizes an M row expression from user-provided row examples and evaluates it on preview rows. */
    queryColumnFromExamplesInfer: (params: QueryColumnFromExamplesInferParams, options?: O) => run('query.columnFromExamples.infer', params, options),
    /** Creates a new query with an independent copy of the source query's M expression. */
    queryDuplicate: (params: QueryCloneParams, options?: O) => run('query.duplicate', params, options),
    /** Creates a new query whose Source step references the source query. */
    queryReference: (params: QueryCloneParams, options?: O) => run('query.reference', params, options),
    /** Updates queryGroup, description, enableLoad (Table <-> NamedExpression), and includeInReportRefresh. */
    querySetProperties: (params: QuerySetPropertiesParams, options?: O) => run('query.setProperties', params, options),
    /** Creates, renames, or deletes a Power Query group folder. */
    queryGroupManage: (params: QueryGroupManageParams, options?: O) => run('query.group.manage', params, options),
    /** Returns the dependency graph across M tables, shared expressions, parameters, functions, and external data sources. */
    queryDependencies: (params: QueryDependenciesParams, options?: O) => run('query.dependencies', params, options),
    /** Lists detected data sources, their configured privacy levels, and the global Formula Firewall mode. */
    queryPrivacyList: (params: QueryPrivacyListParams, options?: O) => run('query.privacy.list', params, options),
    /** Updates a data source's privacy level (none/public/organizational/private) or the global Formula Firewall mode. */
    queryPrivacySet: (params: QueryPrivacySetParams, options?: O) => run('query.privacy.set', params, options),
    /** Returns cell-level errors recorded as NULL during the last refresh. */
    queryErrorsList: (params: QueryErrorsListParams, options?: O) => run('query.errors.list', params, options),
    /** Applies Power Query edits by refreshing loaded tables, or rolls back to snapshotRevision when applyChanges is false. */
    queryCloseAndApply: (params: QueryCloseAndApplyParams, options?: O) => run('query.closeAndApply', params, options),
    /** Inspects a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source through PathPolicy and returns Navigator items with preview rows and M queries. */
    dataPreviewLocalSource: (params: PreviewLocalSourceParams, options?: O) => run('data.previewLocalSource', params, options),
    /** Imports a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source into a new model table and loads its data. */
    dataImportLocalSource: (params: ImportLocalSourceParams, options?: O) => run('data.importLocalSource', params, options),
    /** Lists up to 15 recently used data sources with UTF-16 truncated titles (100) and tooltips (512). */
    dataRecentSourcesList: (params: RecentSourcesListParams = {}, options?: O) => run('data.recentSources.list', params, options),
    /** Removes an entry from the recent data sources list. */
    dataRecentSourcesRemove: (params: RecentSourcesRemoveParams, options?: O) => run('data.recentSources.remove', params, options),
    /** Clears all entries from the recent data sources list. */
    dataRecentSourcesClear: (params: RecentSourcesClearParams = {}, options?: O) => run('data.recentSources.clear', params, options),
    /** What Microsoft's TMDL reader rejects in TMDL files: unknown keywords, wrong forms and values, levels, duplicates and unresolved references, with the closest name. */
    tmdlDiagnostics: (params: TmdlDiagnosticsParams, options?: O) => run('tmdl.diagnostics', params, options),
    /** The TMDL keywords, values and object names that fit at a cursor, as Microsoft's TMDL reader accepts them there, best match first, with the text to insert. */
    tmdlComplete: (params: TmdlCompleteParams, options?: O) => run('tmdl.complete', params, options),
    /** Describes the TMDL word at a cursor: a keyword's forms, value and level, an enumeration value, or the object a reference names and where it is declared. */
    tmdlHover: (params: TmdlHoverParams, options?: O) => run('tmdl.hover', params, options),
    /** Lays out a TMDL file as Power BI Desktop writes it: indentation, spacing, blank lines, expression blocks; only white space changes, checked by reading the result back. */
    tmdlFormat: (params: TmdlFormatParams, options?: O) => run('tmdl.format', params, options),
    /** Parses edited TMDL scripts and atomically replaces the semantic model as a single undoable transaction. */
    tmdlApply: (params: TmdlApplyParams, options?: O) => run('tmdl.apply', params, options),
    /** Renders a report page to SVG or PNG (inline, base64 for PNG, or to outputPath) with per-visual status; loads the data on first use. */
    renderPage: (params: RenderPageParams, options?: O) => run('render.page', params, options),
    /** Renders one visual of a page, cropped to its container, to SVG or PNG (with the page's filters, slicers and interactions). */
    renderVisual: (params: RenderVisualParams, options?: O) => run('render.visual', params, options),
    /** Renders a page with its current interaction state: SVG, hit regions, visuals, slicer/cross-filter selections and effective filters. */
    canvasRender: (params: CanvasRenderParams, options?: O) => run('canvas.render', params, options),
    /** Applies a click on a hit region (slicer item, data point, button, dropdown) and returns the re-rendered page and any button action. */
    canvasClick: (params: CanvasClickParams, options?: O) => run('canvas.click', params, options),
    /** Scrolls a table, matrix or slicer list by a delta (clamped to its range) and returns the re-rendered page. */
    canvasScroll: (params: CanvasScrollParams, options?: O) => run('canvas.scroll', params, options),
    /** Replaces a slicer's selection by value (no hit ids needed) and returns the re-rendered page. */
    canvasSetSlicer: (params: CanvasSetSlicerParams, options?: O) => run('canvas.setSlicer', params, options),
    /** Filters a numeric or date range slicer to a lower and/or upper bound (a date includes the whole day) and returns the re-rendered page. */
    canvasSetRange: (params: CanvasSetRangeParams, options?: O) => run('canvas.setRange', params, options),
    /** Filters a date slicer to a relative period ("Last 3 months", "This year", "Next 2 hours") of the session clock and returns the re-rendered page. */
    canvasSetRelativeDate: (params: CanvasSetRelativeDateParams, options?: O) => run('canvas.setRelativeDate', params, options),
    /** Shows one visual filling the page (focus mode), optionally with its data as a table below it; without a visual goes back to the report. */
    canvasFocus: (params: CanvasFocusParams, options?: O) => run('canvas.focus', params, options),
    /** Shows a visual with its data as a table below it, filling the page (focus mode); without a visual goes back to the report. */
    canvasShowAsTable: (params: CanvasVisualParams, options?: O) => run('canvas.showAsTable', params, options),
    /** Spotlights a visual (the other visuals fade); without a visual ends the spotlight. */
    canvasSetSpotlight: (params: CanvasVisualParams, options?: O) => run('canvas.setSpotlight', params, options),
    /** Sorts a visual by one of its fields (the header's "Sort axis"), changes the sort direction or restores the saved sort. */
    canvasSortVisual: (params: CanvasSortVisualParams, options?: O) => run('canvas.sortVisual', params, options),
    /** Clears a slicer's selection ("Clear selections") or the page's cross-filter, and returns the re-rendered page. */
    canvasClearSelections: (params: CanvasClearParams, options?: O) => run('canvas.clearSelections', params, options),
    /** Applies pending slicer selections (made while the page has an "Apply all slicers" button or the report adds an Apply button to slicers), and returns the re-rendered page. */
    canvasApplySlicers: (params: CanvasApplySlicersParams, options?: O) => run('canvas.applySlicers', params, options),
    /** Filters a slicer's list (or open dropdown) by a search text and returns the re-rendered page. */
    canvasSetSlicerSearch: (params: CanvasSearchParams, options?: O) => run('canvas.setSlicerSearch', params, options),
    /** Expands or collapses the matrix row of a cell hit and returns the re-rendered page. */
    canvasToggleMatrixRow: (params: CanvasHitParams, options?: O) => run('canvas.toggleMatrixRow', params, options),
    /** Closes the open slicer dropdowns of a page. */
    canvasClosePopups: (params: CanvasClosePopupsParams, options?: O) => run('canvas.closePopups', params, options),
    /** Back to the report's saved slicer selections, no cross-filter, scroll and dropdowns reset; returns the re-rendered page. */
    canvasReset: (params: CanvasPageParams, options?: O) => run('canvas.reset', params, options),
    /** Applies a report bookmark to the canvas (page, slicers, filters, visibility, sort, drill and spotlight; all or only its target visuals) and renders the page it shows; lists the parts not applied yet. */
    canvasApplyBookmark: (params: CanvasBookmarkParams, options?: O) => run('canvas.applyBookmark', params, options),
    /** The hover tooltip (category, series, values) of a data point hit, from the last render. */
    canvasTooltip: (params: CanvasHitParams, options?: O) => run('canvas.tooltip', params, options),
    /** Renders the report-page tooltip of a data point hit, filtered by the point and the page's filters and slicers. */
    canvasTooltipPage: (params: CanvasHitParams, options?: O) => run('canvas.tooltipPage', params, options),
    /** What a data point's context menu can copy ("Copy value", "Copy selection"), from the last render. */
    canvasContextMenu: (params: CanvasHitParams, options?: O) => run('canvas.contextMenu', params, options),
    /** Drills a visual with several axis (or matrix row) fields: down on a data point, up, to the next level or expanded one level; returns the re-rendered page. */
    canvasDrill: (params: CanvasDrillParams, options?: O) => run('canvas.drill', params, options),
    /** The drillthrough pages a data point hit can drill through to (the "Drill through" menu). */
    canvasDrillthroughTargets: (params: CanvasHitParams, options?: O) => run('canvas.drillthroughTargets', params, options),
    /** Drills through from a data point (or the page's selection) to a drillthrough page (also of another report): filters it on the point's values, keeps the source's filters if set and renders it. */
    canvasDrillthrough: (params: CanvasDrillthroughParams, options?: O) => run('canvas.drillthrough', params, options),
    /** The page's current interaction state (slicer selections, cross-filter) and view state, as JSON. */
    canvasState: (params: CanvasPageParams, options?: O) => run('canvas.state', params, options),
    /** Pauses or resumes visual query execution on the report canvas (Optimize → Pause visuals). */
    canvasSetPaused: (params: CanvasSetPausedParams, options?: O) => run('canvas.setPaused', params, options),
    /** Forces a fresh query and render of every visible visual on the page, even when visuals are paused. */
    canvasRefreshVisuals: (params: CanvasPageParams, options?: O) => run('canvas.refreshVisuals', params, options),
    /** Writes one table's data as CSV or Parquet (with model metadata); loads the data on first use. */
    exportTable: (params: ExportTableParams, options?: O) => run('export.table', params, options),
    /** Exports a visual's summarized data or its underlying rows as CSV, with the page's filters, slicers and selections applied. */
    exportVisualData: (params: ExportVisualDataParams, options?: O) => run('export.visualData', params, options),
    /** The model documentation as JSON (model doc) or a Markdown data dictionary, inline or to a file; no data needed. */
    exportModel: (params: ExportModelParams, options?: O) => run('export.model', params, options),
    /** Renders report pages to a deterministic multi-page PDF document. */
    exportPdf: (params: ExportPdfParams, options?: O) => run('export.pdf', params, options),
    /** Renders report pages into a deterministic OOXML PowerPoint (.pptx) deck. */
    exportPptx: (params: ExportPptxParams, options?: O) => run('export.pptx', params, options),
    /** Renders report pages to a print-job PDF and optionally opens it in the system viewer. */
    exportPrint: (params: ExportPrintParams, options?: O) => run('export.print', params, options),
    /** Writes the document, unsaved edits included, as a PBIP project (TMDL + PBIR) into a folder; the open document keeps its source (doc.saveAs moves it). */
    convertPbip: (params: ConvertPbipParams, options?: O) => run('convert.pbip', params, options),
    /** Writes a PBIT template (model schema and one report, no data), unsaved edits included. */
    convertPbit: (params: ConvertPbitParams, options?: O) => run('convert.pbit', params, options),
    /** Parses one people-picker cell (a Python-style list of dicts) into `First Last` names (the "Parse people field" transform). */
    textParsePeople: (params: ParsePeopleParams, options?: O) => run('text.parsePeople', params, options),
    /** Parses every cell of a text column as a people list: outcome counts and distinct samples with their parsed form (before data.addDerivedColumn). */
    textPreviewPeople: (params: PreviewPeopleParams, options?: O) => run('text.previewPeople', params, options),
    /** Whether AI is enabled, configured providers (never keys), recorded consents, limits and which capabilities are implemented. No network. */
    aiStatus: (params: NoParams = {}, options?: O) => run('ai.status', params, options),
    /** The exact request an AI capability would send (key redacted), its data-exposure class and consent status. Never sends anything; works while AI is disabled. */
    aiPreview: (params: AiPreviewParams, options?: O) => run('ai.preview', params, options),
    /** Explains a measure with an AI model: summary, Markdown explanation, filter-context notes, dependencies, caveats. Sends model metadata only; needs AI enabled and consent. */
    aiExplainMeasure: (params: ExplainMeasureParams, options?: O) => run('ai.explainMeasure', params, options),
    /** Natural language → a DAX measure suggestion, parsed locally with diagnostics and optionally evaluated; never written to the model. Needs AI enabled and consent. */
    aiGenerateMeasure: (params: GenerateMeasureParams, options?: O) => run('ai.generateMeasure', params, options),
    /** Records a person's consent to send one capability's data (metadata or sample) to one provider endpoint. Not available to agents. */
    aiConsentGrant: (params: ConsentGrantParams, options?: O) => run('ai.consent.grant', params, options),
    /** Removes recorded consents of a provider (one capability or all). Not available to agents. */
    aiConsentRevoke: (params: ConsentRevokeParams, options?: O) => run('ai.consent.revoke', params, options),
    /** Changes the AI settings (enable, providers, default provider, limits, sample rows); never holds keys. Not available to agents. */
    aiSettingsSet: (params: SettingsSetParams = {}, options?: O) => run('ai.settings.set', params, options),
    /** Stores a provider's API key in the OS keychain. Desktop app only (the key travels in the parameters); use `dashcraft ai login` on the command line. */
    aiApiKeySet: (params: ApiKeySetParams, options?: O) => run('ai.apiKey.set', params, options),
    /** Deletes a provider's API key from the OS keychain (DASHCRAFT_AI_API_KEY is not affected). Not available to agents. */
    aiApiKeyClear: (params: ApiKeyClearParams, options?: O) => run('ai.apiKey.clear', params, options),
    /** Answers model questions and proposes visuals or DAX measures using local model metadata, AI prep scope, and verified answers (no network). */
    aiAssist: (params: AiAssistParams, options?: O) => run('ai.assist', params, options),
  }
}
