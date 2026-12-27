<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Button, Icon, IconButton, Menu, Tooltip, type IconName, type MenuEntry } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { CanvasAction, FilterSpec, PageDto, RenderedPage, ReportDto, SortClauseInput, TextParagraphDto, TextParagraphInput, TooltipLine, TooltipPage, VisualDto } from '../../lib/backend'
  import { FIELD_DRAG_MIME, type DragFieldPayload } from '../panes/DataPane.svelte'
  import type { CanvasInteractionOut } from '../../lib/ops'
  import { contains, parseHit, sanitizeSvg, scrollableAt, wheelPixels, type Hit } from '../../lib/canvas'
  import {
    computeSmartGuides,
    keyTransform,
    marqueeSelectIds,
    snapRect,
    toggleSelectionIds,
    type CanvasRect,
    type GuideLine,
    type NudgeDirection,
  } from '../../lib/canvasLayout'
  import { DRILL_COMMANDS, canDrill, drillMenu, drillthroughMenu } from '../../lib/drillthrough'
  import type { DrillActionParam } from '../../lib/ops'
  import type { MenuItem } from '../../lib/shell'
  import { visualKind } from '../../lib/visuals'
  import { handleX, parseRangeInput, periodFor, rangeBound, rangeText, relativePeriods, step, valueAt } from '../../lib/slicerRange'
  import type { RangeBound, RangeOut, RelativeAnchorArg, RelativeOut, RelativePeriodArg } from '../../lib/ops'

  /*
   * ReportCanvas — the report page surface of the Report view: the page rendered by the Rust
   * renderer (pbi-render → SVG, the registry's `canvas.render`), made interactive like Power BI's
   * reading view; every interaction is a `canvas.*` registry command (shared with the CLI and
   * agents).
   *
   * - The SVG is parsed with DOMParser and sanitized (no scripts / handlers / external links,
   *   ids prefixed) before insertion, then scaled to `zoom` by the page box (vector, so crisp).
   * - Hit-testing uses the SVG's `data-hit` groups: slicer items select (Ctrl+click toggles),
   *   slicer dropdown boxes open their popup (drawn in an overlay layer above the page, not
   *   clipped to it), data points cross-filter the other visuals (click again or the empty
   *   canvas to clear), action buttons report their action (`onaction`). Right-click on a data
   *   point opens its "Drill through" menu (`canvas.drillthroughTargets`, `canvas.drillthrough`).
   * - A visual with drill levels (an axis or matrix rows with several fields) shows drill buttons
   *   in its header while hovered or selected and drill items in its right-click menu
   *   (`canvas.drill`): drill up, drill mode (a click on a data point drills down), show next
   *   level, expand to next level.
   * - Every visual's header (hovered or selected) has Focus mode (`canvas.focus`; "Back to report"
   *   ends it) and "More options": Show as a table, Spotlight, Sort axis (`canvas.sortVisual`)
   *   and Export data (`export.visualData`). Right-click on a data point also copies its value
   *   or the selection (`canvas.contextMenu`).
   * - Wheel over a table, matrix, slicer list or open popup scrolls it; hovering data points
   *   shows a tooltip; Esc closes popups, then clears the cross-filter.
   * - Every render is reported with `onrendered` (selections and effective filters for the
   *   Filters pane and the Measures panel); `incoming` injects a render made elsewhere (Reset
   *   to default, Filters pane clear buttons).
   * - Update model: the newest render wins. Responses older than the shown one (by the page's
   *   render generation) are dropped, so out-of-order completions never move the page back;
   *   the SVG is parsed and swapped at most once per animation frame (renders arriving faster
   *   than the display refreshes are skipped) and only when its text changed. Wheel deltas
   *   are coalesced per visual with one scroll request in flight. The backend re-renders only
   *   the visuals whose inputs changed (pbi-render's visual cache); the page SVG is still
   *   replaced whole (see app/README.md, "Canvas update model").
   *
   * Props: `report`, `page` (the page to draw); `zoom` (1 = 100%, page units → CSS px);
   * `filters` (report + page filters, informational); `dataVersion` (bumped when table data
   * changes: re-render); `selectedVisualId` / `onselectvisual(id | null)` (selection, null =
   * the page itself). Without a backend (browser preview) the page is drawn as a wireframe.
   */
  let {
    report,
    page,
    zoom,
    filters,
    dataVersion,
    selectedVisualId,
    selectedVisualIds = [],
    onselectvisual,
    onselectvisuals,
    incoming = null,
    formatPainterActive = false,
    formatPainterSourceVisual = null,
    canPasteVisual = false,
    canEditReport = false,
    gridlines = false,
    snapToGrid = false,
    lockObjects = false,
    onrendered,
    onaction,
    onerror,
    onformatpainterapply,
    onformatpaintercancel,
    onvisualcontextaction,
    onmovevisual,
    onmovevisuals,
    onresizevisual,
    ondropfield,
    onsavetextbox,
    onpersistsort,
  }: {
    report: ReportDto
    page: PageDto
    zoom: number
    filters: FilterSpec | null
    dataVersion: number
    selectedVisualId: number | null
    selectedVisualIds?: number[]
    onselectvisual: (id: number | null, additive?: boolean) => void
    onselectvisuals?: (ids: number[]) => void
    /** A render produced outside the canvas (reset, Filters pane): shown if it is newer. */
    incoming?: RenderedPage | null
    formatPainterActive?: boolean
    formatPainterSourceVisual?: string | null
    canPasteVisual?: boolean
    canEditReport?: boolean
    gridlines?: boolean
    snapToGrid?: boolean
    lockObjects?: boolean
    onrendered?: (page: RenderedPage) => void
    onaction?: (action: CanvasAction) => void
    onerror?: (message: string) => void
    onformatpainterapply?: (visual: VisualDto) => void
    onformatpaintercancel?: () => void
    onvisualcontextaction?: (action: 'cut' | 'copy' | 'paste' | 'formatPainter' | 'delete', visual: VisualDto | null) => void
    onmovevisual?: (visualName: string, x: number, y: number) => void
    onmovevisuals?: (edits: Array<{ visualName: string; x: number; y: number; width?: number; height?: number }>, label: string) => void
    onresizevisual?: (visualName: string, x: number, y: number, width: number, height: number) => void
    ondropfield?: (payload: DragFieldPayload, pos: { x: number; y: number }) => void
    onsavetextbox?: (visualName: string, paragraphs: TextParagraphInput[]) => void
    onpersistsort?: (visualName: string, clauses: SortClauseInput[]) => void
  } = $props()

  const wireframe = !backend.hasBackend

  let rendered = $state.raw<RenderedPage | null>(null)
  let failure = $state<string | null>(null)
  let pending = $state(0)
  let slow = $state(false)
  let pageEl = $state<HTMLDivElement | null>(null)
  let svgHost = $state<HTMLDivElement | null>(null)
  let overlayHost = $state<HTMLDivElement | null>(null)
  let svgSeq = 0
  let loadSeq = 0
  let slowTimer: ReturnType<typeof setTimeout> | undefined

  const width = $derived(rendered?.width || page.width)
  const height = $derived(rendered?.height || page.height)
  const px = (v: number) => `${Math.round(v * zoom * 100) / 100}px`
  const byName = $derived(new Map(page.visuals.map((v) => [v.name, v])))
  const effectiveSelectedIds = $derived(
    selectedVisualIds.length > 0 ? selectedVisualIds : selectedVisualId != null ? [selectedVisualId] : [],
  )
  const selectedIdSet = $derived(new Set(effectiveSelectedIds))
  const selectedName = $derived(page.visuals.find((v) => v.id === selectedVisualId)?.name ?? null)

  type BoxDragMode = 'move' | 'tl' | 't' | 'tr' | 'r' | 'br' | 'b' | 'bl' | 'l'
  let boxDrag = $state<{
    visualName: string
    mode: BoxDragMode
    startX: number
    startY: number
    orig: CanvasRect
    preview: CanvasRect
    items: Array<{ visualName: string; orig: CanvasRect; preview: CanvasRect }>
  } | null>(null)

  let marquee = $state<{ startX: number; startY: number; curX: number; curY: number } | null>(null)
  let justFinishedMarquee = false
  let smartGuides = $state<GuideLine[]>([])
  let fieldDragOver = $state(false)

  interface EditingTextboxState {
    visualName: string
    rect: CanvasRect
    fontFamily: string
    fontSize: string
    color: string
    align: 'left' | 'center' | 'right'
    dynamicDaxPrompt: boolean
    dynamicDaxExpr: string
    linkPrompt: boolean
    linkUrl: string
  }
  let editingTextbox = $state<EditingTextboxState | null>(null)
  let textboxEditorEl = $state<HTMLDivElement | null>(null)

  const TB_FONTS = ['Segoe UI', 'Arial', 'Calibri', 'DIN', 'Georgia', 'Consolas']
  const TB_SIZES = ['8pt', '10pt', '11pt', '12pt', '14pt', '16pt', '18pt', '20pt', '24pt', '28pt', '36pt', '48pt']

  async function openTextboxEditor(visual: VisualDto, rect: CanvasRect) {
    const firstRun = visual.paragraphs?.[0]?.textRuns?.[0]
    const alignRaw = (visual.paragraphs?.[0]?.horizontalTextAlignment ?? 'left').toLowerCase()
    const align: 'left' | 'center' | 'right' = alignRaw === 'center' ? 'center' : alignRaw === 'right' ? 'right' : 'left'
    editingTextbox = {
      visualName: visual.name,
      rect,
      fontFamily: firstRun?.fontFamily ?? 'Segoe UI',
      fontSize: firstRun?.fontSize ?? '12pt',
      color: firstRun?.color ?? '',
      align,
      dynamicDaxPrompt: false,
      dynamicDaxExpr: '',
      linkPrompt: false,
      linkUrl: '',
    }
    await tick()
    const host = textboxEditorEl
    if (!host) return
    host.textContent = ''
    const paragraphs: TextParagraphDto[] =
      visual.paragraphs && visual.paragraphs.length > 0
        ? visual.paragraphs
        : [
            {
              textRuns: [
                {
                  value: '',
                  url: null,
                  fontFamily: null,
                  fontSize: null,
                  fontWeight: null,
                  fontStyle: null,
                  textDecoration: null,
                  color: null,
                  daxExpression: null,
                  formatString: null,
                },
              ],
              horizontalTextAlignment: null,
              listType: null,
              indentLevel: null,
            },
          ]
    for (const para of paragraphs) {
      const container =
        para.listType === 'bullet'
          ? document.createElement('ul')
          : para.listType === 'numbered'
            ? document.createElement('ol')
            : null
      const block = document.createElement(container ? 'li' : 'div')
      if (para.horizontalTextAlignment) block.style.textAlign = para.horizontalTextAlignment
      if (para.textRuns.length === 0) {
        block.appendChild(document.createElement('br'))
      } else {
        for (const run of para.textRuns) {
          if (run.daxExpression) {
            const chip = document.createElement('span')
            chip.className = 'tb-dax-chip'
            chip.contentEditable = 'false'
            chip.dataset.daxExpr = run.daxExpression
            if (run.formatString) chip.dataset.formatString = run.formatString
            chip.textContent = `fx: ${run.daxExpression}`
            block.appendChild(chip)
          } else {
            const el = document.createElement(run.url ? 'a' : 'span')
            if (run.url && el instanceof HTMLAnchorElement) {
              el.href = run.url
              el.dataset.url = run.url
            }
            if (run.fontFamily) el.style.fontFamily = run.fontFamily
            if (run.fontSize) el.style.fontSize = run.fontSize
            if (run.fontWeight) el.style.fontWeight = run.fontWeight
            if (run.fontStyle) el.style.fontStyle = run.fontStyle
            if (run.textDecoration) el.style.textDecoration = run.textDecoration
            if (run.color) el.style.color = run.color
            el.textContent = run.value
            block.appendChild(el)
          }
        }
      }
      if (container) {
        container.appendChild(block)
        host.appendChild(container)
      } else {
        host.appendChild(block)
      }
    }
    host.focus()
  }

  function rgbToHex(raw: string): string | null {
    const trimmed = raw.trim()
    if (!trimmed) return null
    if (/^#[0-9a-f]{3,8}$/i.test(trimmed)) return trimmed
    const m = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i.exec(trimmed)
    if (!m) return null
    const hex = (n: string) => Math.max(0, Math.min(255, Number(n))).toString(16).padStart(2, '0')
    return `#${hex(m[1])}${hex(m[2])}${hex(m[3])}`
  }

  function extractRunsFromNode(
    node: Node,
    inherited: {
      fontFamily?: string | null
      fontSize?: string | null
      fontWeight?: string | null
      fontStyle?: string | null
      textDecoration?: string | null
      color?: string | null
      url?: string | null
    },
    out: NonNullable<TextParagraphInput['textRuns']>,
  ) {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node.textContent ?? ''
      if (text.length > 0) {
        const hasStyle =
          inherited.fontFamily ||
          inherited.fontSize ||
          inherited.fontWeight ||
          inherited.fontStyle ||
          inherited.textDecoration ||
          inherited.color
        out.push({
          value: text,
          url: inherited.url ?? null,
          textStyle: hasStyle
            ? {
                fontFamily: inherited.fontFamily ?? null,
                fontSize: inherited.fontSize ?? null,
                fontWeight: inherited.fontWeight ?? null,
                fontStyle: inherited.fontStyle ?? null,
                textDecoration: inherited.textDecoration ?? null,
                color: inherited.color ?? null,
              }
            : null,
        })
      }
      return
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return
    const el = node as HTMLElement
    if (el.dataset.daxExpr) {
      out.push({
        value: '',
        daxExpression: el.dataset.daxExpr,
        formatString: el.dataset.formatString ?? null,
      })
      return
    }
    const tag = el.tagName
    const next = { ...inherited }
    if (tag === 'B' || tag === 'STRONG') next.fontWeight = 'bold'
    if (tag === 'I' || tag === 'EM') next.fontStyle = 'italic'
    if (tag === 'U') next.textDecoration = 'underline'
    if (tag === 'A') next.url = el.dataset.url ?? el.getAttribute('href') ?? next.url
    if (el.style.fontFamily) next.fontFamily = el.style.fontFamily.replace(/['"]/g, '')
    if (el.style.fontSize) next.fontSize = el.style.fontSize
    if (el.style.fontWeight) next.fontWeight = el.style.fontWeight
    if (el.style.fontStyle) next.fontStyle = el.style.fontStyle
    if (el.style.textDecoration) next.textDecoration = el.style.textDecoration
    if (el.style.color) next.color = rgbToHex(el.style.color) ?? el.style.color
    if (tag === 'FONT') {
      const face = el.getAttribute('face')
      const color = el.getAttribute('color')
      if (face) next.fontFamily = face
      if (color) next.color = rgbToHex(color) ?? color
    }
    for (const child of Array.from(el.childNodes)) {
      extractRunsFromNode(child, next, out)
    }
  }

  function serializeTextboxDom(root: HTMLElement): TextParagraphInput[] {
    const paragraphs: TextParagraphInput[] = []
    const pushBlock = (el: HTMLElement, listType: string | null) => {
      const runs: NonNullable<TextParagraphInput['textRuns']> = []
      extractRunsFromNode(el, {}, runs)
      const align = el.style.textAlign || null
      paragraphs.push({
        textRuns: runs.length > 0 ? runs : [{ value: '' }],
        horizontalTextAlignment: align,
        listType,
      })
    }
    for (const child of Array.from(root.childNodes)) {
      if (child.nodeType === Node.TEXT_NODE) {
        const text = child.textContent ?? ''
        if (text.length > 0) paragraphs.push({ textRuns: [{ value: text }] })
      } else if (child.nodeType === Node.ELEMENT_NODE) {
        const el = child as HTMLElement
        if (el.tagName === 'UL' || el.tagName === 'OL') {
          const lt = el.tagName === 'UL' ? 'bullet' : 'numbered'
          const items = Array.from(el.children).filter((c): c is HTMLElement => c.tagName === 'LI')
          if (items.length > 0) {
            for (const li of items) pushBlock(li, lt)
          } else {
            pushBlock(el, lt)
          }
        } else {
          pushBlock(el, null)
        }
      }
    }
    return paragraphs.length > 0 ? paragraphs : [{ textRuns: [{ value: '' }] }]
  }

  function execTextboxCmd(cmd: string, value?: string) {
    textboxEditorEl?.focus()
    try {
      document.execCommand(cmd, false, value)
    } catch {
      // ignore unsupported execCommand in stripped engines
    }
  }

  function applyTextboxFontSize(size: string) {
    if (!editingTextbox) return
    editingTextbox.fontSize = size
    const host = textboxEditorEl
    if (!host) return
    host.focus()
    const sel = window.getSelection()
    if (sel && sel.rangeCount > 0 && !sel.isCollapsed && host.contains(sel.anchorNode)) {
      const span = document.createElement('span')
      span.style.fontSize = size
      try {
        sel.getRangeAt(0).surroundContents(span)
      } catch {
        host.style.fontSize = size
      }
    } else {
      host.style.fontSize = size
    }
  }

  function insertTextboxDaxChip() {
    if (!editingTextbox || !textboxEditorEl) return
    const expr = editingTextbox.dynamicDaxExpr.trim()
    editingTextbox.dynamicDaxPrompt = false
    editingTextbox.dynamicDaxExpr = ''
    if (!expr) return
    const chip = document.createElement('span')
    chip.className = 'tb-dax-chip'
    chip.contentEditable = 'false'
    chip.dataset.daxExpr = expr
    chip.textContent = `fx: ${expr}`
    textboxEditorEl.focus()
    const sel = window.getSelection()
    if (sel && sel.rangeCount > 0 && textboxEditorEl.contains(sel.anchorNode)) {
      const range = sel.getRangeAt(0)
      range.deleteContents()
      range.insertNode(chip)
      range.setStartAfter(chip)
      range.collapse(true)
      sel.removeAllRanges()
      sel.addRange(range)
    } else {
      textboxEditorEl.appendChild(chip)
    }
  }

  function applyTextboxLink() {
    if (!editingTextbox) return
    const url = editingTextbox.linkUrl.trim()
    editingTextbox.linkPrompt = false
    editingTextbox.linkUrl = ''
    if (!url) return
    execTextboxCmd('createLink', url)
  }

  function commitTextboxEdit() {
    if (!editingTextbox || !textboxEditorEl) {
      editingTextbox = null
      return
    }
    const visualName = editingTextbox.visualName
    const paragraphs = serializeTextboxDom(textboxEditorEl)
    editingTextbox = null
    onsavetextbox?.(visualName, paragraphs)
  }

  function cancelTextboxEdit() {
    editingTextbox = null
  }

  function ondragover(e: DragEvent) {
    if (!canEditReport || !ondropfield) return
    if (e.dataTransfer?.types.includes(FIELD_DRAG_MIME)) {
      e.preventDefault()
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
      fieldDragOver = true
    }
  }

  function ondragleave(e: DragEvent) {
    if (e.currentTarget === e.target) fieldDragOver = false
  }

  function ondrop(e: DragEvent) {
    fieldDragOver = false
    if (!canEditReport || !ondropfield) return
    const raw = e.dataTransfer?.getData(FIELD_DRAG_MIME)
    if (!raw) return
    try {
      const payload = JSON.parse(raw) as DragFieldPayload
      if (payload?.table && payload?.name) {
        e.preventDefault()
        const pt = toPage(e)
        ondropfield(payload, { x: Math.round(pt.x), y: Math.round(pt.y) })
      }
    } catch {
      // ignore invalid drag payload
    }
  }

  function snapVal(v: number): number {
    return snapToGrid ? Math.round(v / 8) * 8 : Math.round(v * 10) / 10
  }

  function startBoxDrag(e: PointerEvent, mode: BoxDragMode, targetName = selectedName) {
    if (!canEditReport || lockObjects || !targetName) return
    const targetRect = visualInfo.get(targetName)?.rect ?? selectedRect
    if (!targetRect) return
    e.stopPropagation()
    e.preventDefault()
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    const items =
      mode === 'move'
        ? selectedVisualEntries.map((entry) => ({
            visualName: entry.name,
            orig: { ...entry.rect },
            preview: { ...entry.rect },
          }))
        : [{ visualName: targetName, orig: { ...targetRect }, preview: { ...targetRect } }]
    boxDrag = {
      visualName: targetName,
      mode,
      startX: e.clientX,
      startY: e.clientY,
      orig: { ...targetRect },
      preview: { ...targetRect },
      items: items.length > 0 ? items : [{ visualName: targetName, orig: { ...targetRect }, preview: { ...targetRect } }],
    }
  }

  function moveBoxDrag(e: PointerEvent) {
    if (!boxDrag) return
    const dx = (e.clientX - boxDrag.startX) / Math.max(zoom, 0.1)
    const dy = (e.clientY - boxDrag.startY) / Math.max(zoom, 0.1)
    const o = boxDrag.orig
    const minSize = 15
    const movingNames = new Set(boxDrag.items.map((i) => i.visualName))
    const siblings: CanvasRect[] = (rendered?.visuals ?? [])
      .filter((v) => !v.hidden && v.rect && !movingNames.has(v.name) && !byName.get(v.name)?.isGroup)
      .map((v) => v.rect!)

    let x = o.x
    let y = o.y
    let w = o.width
    let h = o.height

    if (boxDrag.mode === 'move') {
      const raw: CanvasRect = { x: o.x + dx, y: o.y + dy, width: o.width, height: o.height }
      const sg = computeSmartGuides(raw, siblings, { width, height }, {
        zoom,
        altHeld: e.altKey,
        multiSelection: boxDrag.items.length > 1,
        mode: 'move',
      })
      if (!e.altKey && sg.guides.length > 0) {
        smartGuides = sg.guides
        x = sg.snappedRect.x
        y = sg.snappedRect.y
      } else {
        smartGuides = []
        if (snapToGrid && !e.altKey) {
          const snapped = snapRect(raw, width, height)
          x = snapped.x
          y = snapped.y
        } else {
          x = Math.round(raw.x * 10) / 10
          y = Math.round(raw.y * 10) / 10
        }
      }
      const adx = x - o.x
      const ady = y - o.y
      boxDrag = {
        ...boxDrag,
        preview: { x, y, width: w, height: h },
        items: boxDrag.items.map((item) => ({
          ...item,
          preview: {
            x: Math.max(0, Math.min(item.orig.x + adx, width - item.orig.width)),
            y: Math.max(0, Math.min(item.orig.y + ady, height - item.orig.height)),
            width: item.orig.width,
            height: item.orig.height,
          },
        })),
      }
      return
    }

    if (boxDrag.mode.includes('l')) {
      const nx = Math.min(o.x + dx, o.x + o.width - minSize)
      w = Math.max(minSize, o.width - (nx - o.x))
      x = nx
    }
    if (boxDrag.mode.includes('r')) {
      w = Math.max(minSize, o.width + dx)
    }
    if (boxDrag.mode.includes('t')) {
      const ny = Math.min(o.y + dy, o.y + o.height - minSize)
      h = Math.max(minSize, o.height - (ny - o.y))
      y = ny
    }
    if (boxDrag.mode.includes('b')) {
      h = Math.max(minSize, o.height + dy)
    }
    const rawResize: CanvasRect = { x, y, width: w, height: h }
    const sg = computeSmartGuides(rawResize, siblings, { width, height }, {
      zoom,
      altHeld: e.altKey,
      multiSelection: false,
      mode: boxDrag.mode,
    })
    let next: CanvasRect
    if (!e.altKey && sg.guides.length > 0) {
      smartGuides = sg.guides
      next = sg.snappedRect
    } else {
      smartGuides = []
      next = snapToGrid && !e.altKey
        ? snapRect(rawResize, width, height)
        : {
            x: snapVal(x),
            y: snapVal(y),
            width: Math.max(minSize, snapVal(w)),
            height: Math.max(minSize, snapVal(h)),
          }
    }
    boxDrag = {
      ...boxDrag,
      preview: next,
      items: boxDrag.items.map((item) => (item.visualName === boxDrag?.visualName ? { ...item, preview: next } : item)),
    }
  }

  function endBoxDrag() {
    smartGuides = []
    if (!boxDrag) return
    const d = boxDrag
    boxDrag = null
    if (d.mode === 'move') {
      const changed = d.items.filter((i) => i.preview.x !== i.orig.x || i.preview.y !== i.orig.y)
      if (changed.length > 1 && onmovevisuals) {
        onmovevisuals(
          changed.map((i) => ({ visualName: i.visualName, x: i.preview.x, y: i.preview.y })),
          'Move visuals',
        )
      } else if (changed.length === 1) {
        onmovevisual?.(changed[0].visualName, changed[0].preview.x, changed[0].preview.y)
      }
    } else {
      const p = d.preview
      if (p.x !== d.orig.x || p.y !== d.orig.y || p.width !== d.orig.width || p.height !== d.orig.height) {
        onresizevisual?.(d.visualName, p.x, p.y, p.width, p.height)
      }
    }
  }
  const visualInfo = $derived(new Map((rendered?.visuals ?? []).map((v) => [v.name, v])))

  // ---------------------------------------------------------------------------------------------
  // Requests
  // ---------------------------------------------------------------------------------------------

  /** `dto` is a render of the page this canvas shows (renders name pages by report and page name). */
  const isShown = (dto: RenderedPage) => dto.report === report.name && dto.page === page.name

  /** Shows `dto` unless it is for another page or older than what is shown. */
  function accept(dto: RenderedPage | null | undefined): boolean {
    if (!dto || !isShown(dto)) return false
    if (rendered && isShown(rendered) && dto.generation < rendered.generation) return false
    rendered = dto
    failure = null
    tipCache.clear()
    onrendered?.(dto)
    return true
  }

  /** Runs a canvas command with the busy indicator; errors other than `cancelled` are reported. */
  async function run<T>(op: () => Promise<backend.Outcome<T>>, fatal = false): Promise<T | null> {
    pending += 1
    if (pending === 1) {
      clearTimeout(slowTimer)
      slowTimer = setTimeout(() => (slow = pending > 0), 250)
    }
    try {
      const result = await op()
      if (result.ok) return result.value
      if (result.kind !== 'cancelled') {
        if (fatal) failure = result.error
        else onerror?.(result.error)
      }
      return null
    } finally {
      pending -= 1
      if (pending === 0) {
        clearTimeout(slowTimer)
        slow = false
      }
    }
  }

  async function load(reportId: number, pageId: number) {
    const mine = ++loadSeq
    const dto = await run(() => backend.renderPage(reportId, pageId), true)
    if (mine === loadSeq) accept(dto)
  }

  // Render on page change and whenever table data changes.
  $effect(() => {
    const r = report.id
    const p = page.id
    void dataVersion
    if (wireframe) return
    untrack(() => {
      if (rendered && !isShown(rendered)) {
        rendered = null
        tip = null
        searchEdit = null
        scrollQueue.clear()
      }
      failure = null
      void load(r, p)
    })
  })

  $effect(() => {
    const dto = incoming
    if (dto) untrack(() => accept(dto))
  })

  // ---------------------------------------------------------------------------------------------
  // SVG insertion
  // ---------------------------------------------------------------------------------------------

  function insert(host: HTMLDivElement | null, text: string | null | undefined, label: string) {
    if (!host) return
    const el = text ? sanitizeSvg(text, `pbi${++svgSeq}-`) : null
    if (el) {
      el.setAttribute('width', '100%')
      el.setAttribute('height', '100%')
      el.setAttribute('aria-label', label)
      el.setAttribute('role', 'img')
      host.replaceChildren(el)
    } else {
      host.replaceChildren()
      if (text) failure = 'The renderer returned an unreadable SVG.'
    }
  }

  /** What each layer shows (host element and SVG text), to skip re-parsing identical SVG. */
  const shown = new Map<string, { host: HTMLDivElement | null; text: string | null }>()
  let insertFrame = 0

  function update(layer: string, host: HTMLDivElement | null, text: string | null, label: string) {
    const prev = shown.get(layer)
    if (prev && prev.host === host && prev.text === text) return
    insert(host, text, label)
    shown.set(layer, { host, text })
  }

  /** Inserts the newest render's SVGs (once per animation frame). */
  function flushInsert() {
    insertFrame = 0
    const dto = rendered
    update('page', svgHost, dto?.svg ?? null, `${report.name} › ${page.displayName}`)
    update('overlay', overlayHost, dto?.overlaySvg ?? null, 'Slicer dropdown')
  }

  $effect(() => {
    void rendered
    void svgHost
    void overlayHost
    if (!insertFrame) insertFrame = requestAnimationFrame(flushInsert)
  })

  $effect(() => () => cancelAnimationFrame(insertFrame))

  // ---------------------------------------------------------------------------------------------
  // Hit-testing
  // ---------------------------------------------------------------------------------------------

  /** Pointer position in page units. */
  function toPage(event: MouseEvent): { x: number; y: number } {
    const box = pageEl?.getBoundingClientRect()
    if (!box || box.width <= 0 || box.height <= 0) return { x: -1, y: -1 }
    return { x: ((event.clientX - box.left) * width) / box.width, y: ((event.clientY - box.top) * height) / box.height }
  }

  function hitOf(event: Event): Hit | null {
    const target = event.target as Element | null
    const el = target?.closest?.('[data-hit]')
    if (!el || !pageEl?.contains(el)) return null
    return parseHit(el.getAttribute('data-hit') ?? '')
  }

  const inOverlay = (event: Event) => !!(event.target as Element | null)?.closest?.('.overlay-layer')
  const modifiers = (event: MouseEvent | KeyboardEvent) => ({ ctrl: event.ctrlKey || event.metaKey, shift: event.shiftKey })

  function selectVisual(name: string | null, additive = false) {
    const v = name ? byName.get(name) : undefined
    onselectvisual(v ? v.id : null, additive)
  }

  async function click(hitId: string | null, mods: { ctrl: boolean; shift: boolean }) {
    if (!rendered) return
    const { id: reportId } = report
    const { id: pageId } = page
    const result = await run(() => backend.canvasClick(reportId, pageId, hitId, { ...mods, editMode: canEditReport }))
    if (!result) return
    accept(result.page)
    if (result.action) onaction?.(result.action)
  }

  function onclick(event: MouseEvent) {
    if (justFinishedMarquee) {
      justFinishedMarquee = false
      return
    }
    if (!rendered || wireframe) return
    if (formatPainterActive) {
      const hit = hitOf(event)
      if (!hit && inOverlay(event)) return
      tip = null
      const target = hit ? byName.get(hit.visual) : undefined
      if (target) onformatpainterapply?.(target)
      else onformatpaintercancel?.()
      return
    }
    const point = toPage(event)
    const search = rendered.interactions.find((i) => contains(i.search, point.x, point.y))
    if (search) {
      void openSearch(search)
      return
    }
    const hit = hitOf(event)
    if (!hit && inOverlay(event)) return
    tip = null
    if (hit?.kind === 'dataPoint' && (event.target as Element).closest('.pbi-expander')) {
      void toggleRow(hit.id)
      return
    }
    const additive = event.ctrlKey || event.metaKey || event.shiftKey
    selectVisual(hit?.visual ?? null, additive)
    if (hit?.kind === 'dataPoint' && drillMode.includes(hit.visual) && visualInfo.get(hit.visual)?.drill?.canDrillDown) {
      void drillAct(report.id, page.id, hit.visual, 'down', hit.id)
      return
    }
    void click(hit?.id ?? null, modifiers(event))
  }

  let menu = $state<{ items: MenuItem[]; x: number; y: number; label: string } | null>(null)

  const SEPARATOR: MenuItem = { label: '', separator: true }

  /** Joins menu sections with separators, dropping empty ones. */
  const sections = (...parts: MenuItem[][]): MenuItem[] => parts.filter((p) => p.length > 0).flatMap((p, i) => (i > 0 ? [SEPARATOR, ...p] : p))

  async function oncontextmenu(event: MouseEvent) {
    if (!rendered || wireframe) return
    const hit = hitOf(event)
    if (!hit) {
      if (inOverlay(event) || !canEditReport) return
      event.preventDefault()
      tip = null
      menu = {
        x: event.clientX,
        y: event.clientY,
        label: 'Page',
        items: [{ label: 'Paste', icon: 'paste', enabled: canPasteVisual, onclick: () => onvisualcontextaction?.('paste', null) }],
      }
      return
    }
    const visualDto = byName.get(hit.visual) ?? null
    if (visualDto) selectVisual(visualDto.name)
    const onPoint = hit.kind === 'dataPoint'
    const levels = visualInfo.get(hit.visual)?.drill
    const options = visualOptions(hit.visual)
    const clipboardItems: MenuItem[] =
      visualDto && canEditReport
        ? [
            { label: 'Cut', icon: 'cut', onclick: () => onvisualcontextaction?.('cut', visualDto) },
            { label: 'Copy', icon: 'copy', onclick: () => onvisualcontextaction?.('copy', visualDto) },
            { label: 'Paste', icon: 'paste', enabled: canPasteVisual, onclick: () => onvisualcontextaction?.('paste', visualDto) },
            {
              label: 'Format painter',
              icon: 'formatPainter',
              enabled: !visualDto.isGroup,
              title: visualDto.isGroup ? 'Select a single visual (not a group) as the Format Painter source' : undefined,
              onclick: () => onvisualcontextaction?.('formatPainter', visualDto),
            },
            { label: 'Delete', icon: 'close', onclick: () => onvisualcontextaction?.('delete', visualDto) },
          ]
        : []
    if (!onPoint && !levels && options.length === 0 && clipboardItems.length === 0) return
    event.preventDefault()
    tip = null
    const { id: reportId } = report
    const { id: pageId } = page
    const at = { x: event.clientX, y: event.clientY }
    const drillItems: MenuItem[] = drillMenu(levels, onPoint, (a) => void drillAct(reportId, pageId, hit.visual, a, onPoint ? hit.id : null))
    if (!onPoint) {
      menu = { ...at, label: 'Visual', items: sections(clipboardItems, drillItems, options) }
      return
    }
    const [targets, copy] = await Promise.all([
      run(() => backend.drillthroughTargets(reportId, pageId, hit.id)),
      run(() => backend.contextMenu(reportId, pageId, hit.id)),
    ])
    if (!targets || report.id !== reportId || page.id !== pageId) return
    const copyItems: MenuItem[] = [
      { label: 'Copy value', icon: 'copy', enabled: copy?.copyValue != null, onclick: () => void copyText(copy?.copyValue) },
      { label: 'Copy selection', enabled: copy?.copySelection != null, onclick: () => void copyText(copy?.copySelection) },
    ]
    menu = {
      ...at,
      label: 'Data point',
      items: sections(
        copyItems,
        clipboardItems,
        drillItems,
        drillthroughMenu(targets, (t) => void drill(reportId, pageId, hit.id, t.page, t.report ?? null)),
        options,
      ),
    }
  }

  async function copyText(text: string | null | undefined) {
    if (text == null) return
    try {
      await navigator.clipboard.writeText(text)
    } catch (e) {
      onerror?.(`Copy failed: ${e instanceof Error ? e.message : String(e)}`)
    }
  }

  // ---------------------------------------------------------------------------------------------
  // Visual header: focus mode, spotlight, sort, show as a table, export data (M9.8)
  // ---------------------------------------------------------------------------------------------

  /** The visual has a header: shown, not a group, not the data table of focus mode, and visualHeader.show != false. */
  function hasHeader(name: string | null): boolean {
    const info = name ? visualInfo.get(name) : undefined
    return !!info?.rect && !info.hidden && info.showHeader !== false && !byName.get(info.name)?.isGroup && !info.name.endsWith('~table')
  }

  /** The "More options" items of `visual` (empty when it has no header). */
  function visualOptions(visual: string): MenuItem[] {
    if (!rendered || !hasHeader(visual)) return []
    const info = visualInfo.get(visual)
    const { id: reportId } = report
    const { id: pageId } = page
    const focus = rendered.focus
    const tableShown = focus?.visual === visual && focus.showAsTable
    const items: MenuItem[] = [
      {
        label: tableShown ? 'Show as a visual' : 'Show as a table',
        icon: 'table',
        onclick: () => void pageOp(() => backend.focusVisual(reportId, pageId, visual, !tableShown)),
      },
      {
        label: 'Spotlight',
        checked: rendered.spotlight === visual,
        onclick: () => void pageOp(() => backend.setSpotlight(reportId, pageId, rendered?.spotlight === visual ? null : visual)),
      },
    ]
    const sort = info?.sort
    if (sort && sort.fields.length > 0) {
      const current = sort.current[0]
      items.push(
        SEPARATOR,
        { label: 'Sort axis', header: true },
        {
          label: 'Sort descending',
          icon: 'sortDesc',
          checked: current?.direction === 'descending',
          enabled: !!current,
          onclick: () => void pageOp(() => backend.sortVisual(reportId, pageId, visual, null, 'descending')),
        },
        {
          label: 'Sort ascending',
          icon: 'sortAsc',
          checked: current?.direction === 'ascending',
          enabled: !!current,
          onclick: () => void pageOp(() => backend.sortVisual(reportId, pageId, visual, null, 'ascending')),
        },
        ...sort.fields.map(
          (f): MenuItem => ({
            label: f.label,
            checked: current?.queryRef === f.queryRef,
            onclick: () => void pageOp(() => backend.sortVisual(reportId, pageId, visual, f.queryRef, null)),
          }),
        ),
      )
      if (sort.changed) items.push({ label: 'Reset to saved sort', onclick: () => void pageOp(() => backend.sortVisual(reportId, pageId, visual, null, null)) })
      if (canEditReport && onpersistsort && current) {
        items.push({
          label: 'Save as default sort',
          onclick: () => {
            const v = byName.get(visual)
            const matched = v?.fields.find(
              (f) =>
                (f.table && f.field && `${f.table}.${f.field}` === current.queryRef) ||
                f.displayName === current.queryRef ||
                f.field === current.queryRef,
            )
            let table = matched?.table ?? ''
            let field = matched?.field ?? ''
            if (!table || !field) {
              const qref = current.queryRef ?? ''
              const dot = qref.indexOf('.')
              if (dot > 0) {
                table = qref.slice(0, dot)
                field = qref.slice(dot + 1)
              }
            }
            if (table && field) {
              onpersistsort(visual, [
                {
                  table,
                  field,
                  fieldKind: matched?.kind === 'measure' ? 'measure' : 'column',
                  direction: current.direction,
                },
              ])
            }
          },
        })
      }
    }
    items.push(
      SEPARATOR,
      { label: 'Export data (summarized)', icon: 'export', onclick: () => void exportData(visual, 'summarized') },
      { label: 'Export data (underlying)', onclick: () => void exportData(visual, 'underlying') },
    )
    if (canEditReport) {
      const dto = byName.get(visual)
      if (dto) {
        items.push(SEPARATOR, { label: 'Remove', icon: 'close', onclick: () => onvisualcontextaction?.('delete', dto) })
      }
    }
    return items
  }

  async function pageOp(op: () => Promise<backend.Outcome<RenderedPage>>) {
    if (!rendered) return
    tip = null
    accept(await run(op))
  }

  async function exportData(visual: string, mode: 'summarized' | 'underlying') {
    const { id: reportId } = report
    const { id: pageId } = page
    const name = visualInfo.get(visual)?.title || visual
    const path = await backend.pickSavePath('Export data', `${name.replace(/[\\/:*?"<>|]/g, '_')}.csv`, [{ name: 'CSV', extensions: ['csv'] }])
    if (!path) return
    const out = await run(() => backend.exportVisualData(reportId, pageId, visual, mode, path))
    if (out?.truncated) onerror?.(`Exported the first ${out.rows} rows of ${name}; the rest was cut at the row limit.`)
  }

  function openOptions(event: MouseEvent, visual: string) {
    event.stopPropagation()
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
    tip = null
    menu = { x: r.left, y: r.bottom, label: 'More options', items: visualOptions(visual) }
  }

  function toggleFocus(visual: string) {
    const { id: reportId } = report
    const { id: pageId } = page
    const on = rendered?.focus?.visual === visual
    void pageOp(() => backend.focusVisual(reportId, pageId, on ? null : visual))
  }

  /** Visuals in drill mode: a click on a data point drills down. */
  let drillMode = $state<string[]>([])

  async function drillAct(reportId: number, pageId: number, visual: string, action: DrillActionParam, hitId: string | null = null) {
    if (!rendered) return
    accept(await run(() => backend.drillVisual(reportId, pageId, visual, action, hitId)))
  }

  /**
   * The header of the hovered (else selected) visual, top right of its box: drill buttons for
   * visuals with drill levels, then Focus mode and More options.
   */
  const header = $derived.by(() => {
    for (const name of [hoverVisual, selectedName]) {
      const info = name ? visualInfo.get(name) : undefined
      if (!info?.rect || !hasHeader(info.name)) continue
      const activeFilters = info.activeFilters ?? []
      const w = ((info.drill ? DRILL_BUTTONS.length : 0) + (activeFilters.length > 0 ? 1 : 0) + 2) * 22
      return {
        visual: info.name,
        drill: info.drill ?? null,
        activeFilters,
        x: info.rect.x + info.rect.width - w - 4,
        y: info.rect.y + 2,
      }
    }
    return null
  })

  const DRILL_BUTTONS: { action: DrillActionParam | 'mode'; icon: IconName; label: string }[] = [
    { action: 'up', icon: 'chevronUp', label: 'Drill up' },
    { action: 'mode', icon: 'chevronDown', label: 'Drill mode: a click on a data point drills down' },
    { action: 'next', icon: 'chevronDoubleRight', label: DRILL_COMMANDS[2].label },
    { action: 'expand', icon: 'hierarchy', label: DRILL_COMMANDS[3].label },
  ]

  function toggleDrillMode(visual: string) {
    drillMode = drillMode.includes(visual) ? drillMode.filter((v) => v !== visual) : [...drillMode, visual]
  }

  async function drill(reportId: number, pageId: number, hitId: string, target: string, targetReport: string | null) {
    const action = await run(() => backend.drillthrough(reportId, pageId, hitId, target, targetReport))
    if (action) onaction?.(action)
  }

  function ondblclick(event: MouseEvent) {
    const hit = hitOf(event)
    if (canEditReport && onsavetextbox && hit) {
      const dto = byName.get(hit.visual)
      const rect = visualInfo.get(hit.visual)?.rect ?? dto?.position
      if (dto && dto.visualType === 'textbox' && rect) {
        event.stopPropagation()
        void openTextboxEditor(dto, rect)
        return
      }
    }
    const type = hit ? visualInfo.get(hit.visual)?.visualType : undefined
    if (hit?.kind === 'dataPoint' && (type === 'pivotTable' || type === 'matrix') && !(event.target as Element).closest('.pbi-expander')) void toggleRow(hit.id)
  }

  async function toggleRow(hitId: string) {
    if (!rendered) return
    const { id: reportId } = report
    const { id: pageId } = page
    accept(await run(() => backend.toggleMatrixRow(reportId, pageId, hitId)))
  }

  // ---------------------------------------------------------------------------------------------
  // Wheel scrolling (tables, matrices, slicer lists, open popups)
  // ---------------------------------------------------------------------------------------------

  const scrollQueue = new Map<string, { dx: number; dy: number }>()
  let scrolling = false

  async function flushScroll() {
    if (scrolling) return
    scrolling = true
    try {
      while (scrollQueue.size > 0 && rendered) {
        const [visual, delta] = scrollQueue.entries().next().value as [string, { dx: number; dy: number }]
        scrollQueue.delete(visual)
        const { id: reportId } = report
        const { id: pageId } = page
        const dto = await run(() => backend.canvasScroll(reportId, pageId, visual, delta.dx, delta.dy))
        accept(dto)
      }
    } finally {
      scrolling = false
    }
  }

  function canScroll(it: CanvasInteractionOut, dx: number, dy: number): { x: boolean; y: boolean } {
    const s = it.scroll
    if (!s) return { x: false, y: false }
    return {
      x: (dx > 0 && s.x < s.maxX - 0.5) || (dx < 0 && s.x > 0.5),
      y: (dy > 0 && s.y < s.maxY - 0.5) || (dy < 0 && s.y > 0.5),
    }
  }

  $effect(() => {
    const el = pageEl
    if (!el || wireframe) return
    const wheel = (event: WheelEvent) => {
      // Ctrl/⌘ + wheel zooms the canvas (ReportView).
      if (event.ctrlKey || event.metaKey || !rendered) return
      const point = toPage(event)
      const it = scrollableAt(rendered.interactions, point.x, point.y)
      if (!it) return
      const { dx, dy } = wheelPixels(event)
      const can = canScroll(it, dx, dy)
      const queued = scrollQueue.has(it.visual)
      if (!can.x && !can.y && !queued) return
      event.preventDefault()
      const scale = zoom > 0 ? zoom : 1
      const prev = scrollQueue.get(it.visual) ?? { dx: 0, dy: 0 }
      scrollQueue.set(it.visual, { dx: prev.dx + dx / scale, dy: prev.dy + dy / scale })
      void flushScroll()
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })

  // ---------------------------------------------------------------------------------------------
  // Tooltips
  // ---------------------------------------------------------------------------------------------

  interface Tip {
    x: number
    y: number
    lines: TooltipLine[]
    text: string | null
    code: string | null
    warn: boolean
    /** A report-page tooltip shown instead of the lines. */
    page?: TooltipPage | null
  }

  let tip = $state<Tip | null>(null)
  let tipPageHost = $state<HTMLDivElement | null>(null)
  let hoverId: string | null = null
  let hoverVisual = $state<string | null>(null)
  let tipTimer: ReturnType<typeof setTimeout> | undefined
  const tipCache = new Map<string, TooltipLine[]>()
  /** Report-page tooltips by hit (`null`: the visual has none), for the current render. */
  const tipPageCache = new Map<string, TooltipPage | null>()
  let tipCacheGeneration = -1

  /** Visual-level tooltip text: the query error with its DAX, or a button's tooltip. */
  function visualTip(hit: Hit): Omit<Tip, 'x' | 'y'> | null {
    const info = visualInfo.get(hit.visual)
    if (!info) return null
    if (info.error) {
      const full = info.tooltip ?? info.error
      const cut = full.indexOf('\n\n')
      return { lines: [], text: cut >= 0 ? full.slice(0, cut) : full, code: cut >= 0 ? full.slice(cut + 2) : null, warn: true }
    }
    if (hit.kind === 'button' && info.tooltip) return { lines: [], text: info.tooltip, code: null, warn: false }
    if (info.truncated && hit.kind === 'visual') return { lines: [], text: 'Not all data is shown: the query was cut at the row limit.', code: null, warn: false }
    return null
  }

  async function showTip(hit: Hit, x: number, y: number) {
    const local = visualTip(hit)
    if (local) {
      tip = { ...local, x, y }
      return
    }
    if (hit.kind !== 'dataPoint' || !rendered) return
    const { generation } = rendered
    const { id: reportId } = report
    const { id: pageId } = page
    if (tipCacheGeneration !== generation) {
      tipCacheGeneration = generation
      tipPageCache.clear()
    }
    let tipPage = tipPageCache.get(hit.id)
    if (tipPage === undefined) {
      const result = await backend.tooltipPage(reportId, pageId, hit.id)
      if (hoverId !== hit.id || rendered?.generation !== generation) return
      tipPage = result.ok ? result.value : null
      tipPageCache.set(hit.id, tipPage)
    }
    if (tipPage) {
      tip = { lines: [], text: null, code: null, warn: false, page: tipPage, x, y }
      return
    }
    let lines = tipCache.get(hit.id)
    if (!lines) {
      const result = await backend.visualTooltip(reportId, pageId, hit.id)
      if (!result.ok || hoverId !== hit.id || rendered?.generation !== generation) return
      lines = result.value.lines
      tipCache.set(hit.id, lines)
    }
    if (lines.length > 0 && hoverId === hit.id) tip = { lines, text: null, code: null, warn: false, x, y }
  }

  function onpointerdown(event: PointerEvent) {
    if (event.button !== 0 || !rendered || wireframe || formatPainterActive) return
    if ((event.target as Element | null)?.closest?.('.chrome-control, .selected-outline, .overlay-layer')) return
    if (hitOf(event)) return
    const pt = toPage(event)
    marquee = { startX: pt.x, startY: pt.y, curX: pt.x, curY: pt.y }
    pageEl?.setPointerCapture(event.pointerId)
  }

  function onpointermove(event: PointerEvent) {
    if (marquee) {
      const pt = toPage(event)
      marquee = { ...marquee, curX: pt.x, curY: pt.y }
      return
    }
    if (!rendered || (event.target as Element | null)?.closest?.('.chrome-control')) return
    const hit = hitOf(event)
    hoverVisual = hit?.visual ?? null
    const key = hit?.id ?? null
    if (key !== hoverId) {
      hoverId = key
      clearTimeout(tipTimer)
      tip = null
      if (hit) {
        const { clientX, clientY } = event
        tipTimer = setTimeout(() => void showTip(hit, clientX, clientY), hit.kind === 'dataPoint' ? 250 : 500)
      }
    } else if (tip) {
      tip = { ...tip, x: event.clientX, y: event.clientY }
    }
  }

  function onpointerup(event: PointerEvent) {
    if (!marquee) return
    const m = marquee
    marquee = null
    const rect: CanvasRect = {
      x: Math.min(m.startX, m.curX),
      y: Math.min(m.startY, m.curY),
      width: Math.abs(m.curX - m.startX),
      height: Math.abs(m.curY - m.startY),
    }
    if (rect.width < 2 && rect.height < 2) return
    justFinishedMarquee = true
    const candidates = page.visuals.map((v) => ({
      id: v.id,
      rect: visualInfo.get(v.name)?.rect ?? v.position,
      isGroup: v.isGroup,
      hidden: v.hidden,
    }))
    const hits = marqueeSelectIds(candidates, rect)
    const additive = event.ctrlKey || event.metaKey || event.shiftKey
    let nextIds = hits
    if (additive) {
      nextIds = [...effectiveSelectedIds]
      for (const id of hits) {
        if (!nextIds.includes(id)) nextIds = toggleSelectionIds(nextIds, id, true)
      }
    }
    if (onselectvisuals) {
      onselectvisuals(nextIds)
    } else {
      onselectvisual(nextIds[0] ?? null)
    }
  }

  function onpointerleave() {
    hoverId = null
    hoverVisual = null
    clearTimeout(tipTimer)
    tip = null
  }

  const tipWidth = $derived(tip?.page ? tip.page.width + 2 : 300)
  const tipHeight = $derived(tip?.page ? tip.page.height + 2 : 160)
  const tipLeft = $derived(tip ? (tip.x + tipWidth > window.innerWidth ? Math.max(4, tip.x - tipWidth) : tip.x + 14) : 0)
  const tipTop = $derived(tip ? (tip.y + tipHeight > window.innerHeight ? Math.max(4, tip.y - tipHeight) : tip.y + 16) : 0)

  $effect(() => {
    const p = tip?.page
    if (!tipPageHost || !p) return
    const el = sanitizeSvg(p.svg, `pbi${++svgSeq}-`)
    if (el) {
      el.setAttribute('width', '100%')
      el.setAttribute('height', '100%')
      el.setAttribute('aria-label', `Tooltip: ${p.displayName}`)
      el.setAttribute('role', 'img')
    }
    tipPageHost.replaceChildren(...(el ? [el] : []))
  })

  // ---------------------------------------------------------------------------------------------
  // Slicer search box and "Clear selections"
  // ---------------------------------------------------------------------------------------------

  let searchEdit = $state<{ visual: string; text: string } | null>(null)
  let searchInput = $state<HTMLInputElement | null>(null)
  let searchTimer: ReturnType<typeof setTimeout> | undefined
  const searchRect = $derived(searchEdit ? (rendered?.interactions.find((i) => i.visual === searchEdit?.visual)?.search ?? null) : null)

  async function openSearch(it: CanvasInteractionOut) {
    searchEdit = { visual: it.visual, text: it.searchText }
    await tick()
    searchInput?.focus()
    searchInput?.select()
  }

  function applySearch(delay: number) {
    const edit = searchEdit
    if (!edit || !rendered) return
    clearTimeout(searchTimer)
    const { id: reportId } = report
    const { id: pageId } = page
    searchTimer = setTimeout(() => {
      void run(() => backend.setSlicerSearch(reportId, pageId, edit.visual, edit.text)).then(accept)
    }, delay)
  }

  function searchKeydown(event: KeyboardEvent) {
    if (!searchEdit) return
    if (event.key === 'Escape') {
      event.stopPropagation()
      if (searchEdit.text) {
        searchEdit.text = ''
        applySearch(0)
      } else searchEdit = null
    } else if (event.key === 'Enter') {
      applySearch(0)
    }
  }

  /** The hovered slicer's "Clear selections" eraser (right end of its header). */
  const eraser = $derived.by(() => {
    const it = rendered?.interactions.find((i) => i.visual === hoverVisual && i.kind === 'slicer' && i.hasSelection)
    return it?.header ? { visual: it.visual, x: it.header.x + it.header.width - 22, y: it.header.y + 1 } : null
  })

  /** "Apply" buttons of slicers with a pending selection (query reduction: one per slicer). */
  const applyButtons = $derived(
    (rendered?.interactions ?? [])
      .filter((i) => i.kind === 'slicer' && i.applyButton && i.pending)
      .flatMap((i) => {
        const r = visualInfo.get(i.visual)?.rect
        return r ? [{ visual: i.visual, x: r.x + r.width - 52, y: r.y + r.height - 26 }] : []
      }),
  )

  async function applySlicer(visual: string) {
    if (!rendered) return
    const { id: reportId } = report
    const { id: pageId } = page
    accept(await run(() => backend.applySlicers(reportId, pageId, visual)))
  }

  async function clearSlicer(visual: string) {
    if (!rendered) return
    const { id: reportId } = report
    const { id: pageId } = page
    accept(await run(() => backend.clearSelections(reportId, pageId, visual)))
  }

  // ---------------------------------------------------------------------------------------------
  // Range ("Between") and relative date slicers
  // ---------------------------------------------------------------------------------------------

  const rangeSlicers = $derived((rendered?.interactions ?? []).flatMap((i) => (i.range ? [{ visual: i.visual, range: i.range }] : [])))
  const relativeSlicers = $derived((rendered?.interactions ?? []).flatMap((i) => (i.relative ? [{ visual: i.visual, rel: i.relative }] : [])))
  /** A handle being dragged (or stepped with the keyboard) and its value. */
  let drag = $state<{ visual: string; which: 'low' | 'high'; value: number } | null>(null)

  const bound = (r: RangeOut, which: 'low' | 'high') => (which === 'low' ? (r.low ?? r.min) : (r.high ?? r.max))
  const handleValue = (visual: string, r: RangeOut, which: 'low' | 'high') => (drag?.visual === visual && drag.which === which ? drag.value : bound(r, which))

  async function setRange(visual: string, low: RangeBound | null, high: RangeBound | null) {
    if (!rendered) return
    const { id: reportId } = report
    const { id: pageId } = page
    accept(await run(() => backend.setRange(reportId, pageId, visual, low, high)))
  }

  function commitRange(visual: string, r: RangeOut, which: 'low' | 'high', value: number) {
    const other = which === 'low' ? r.high : r.low
    const otherBound = other == null ? null : rangeBound(r, other)
    const v = rangeBound(r, value)
    void setRange(visual, which === 'low' ? v : otherBound, which === 'low' ? otherBound : v)
  }

  /** The value of a dragged handle, kept between the other handle and the data range. */
  function clampHandle(r: RangeOut, which: 'low' | 'high', v: number): number {
    const lo = which === 'low' ? (r.min ?? v) : (bound(r, 'low') ?? r.min ?? v)
    const hi = which === 'high' ? (r.max ?? v) : (bound(r, 'high') ?? r.max ?? v)
    return Math.min(hi, Math.max(lo, v))
  }

  function handleDown(event: PointerEvent, visual: string, which: 'low' | 'high', r: RangeOut) {
    event.stopPropagation()
    const value = bound(r, which)
    if (value == null) return
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
    drag = { visual, which, value }
  }

  function handleMove(event: PointerEvent, r: RangeOut) {
    if (!drag) return
    event.stopPropagation()
    const v = valueAt(r, toPage(event).x)
    if (v != null) drag.value = clampHandle(r, drag.which, v)
  }

  function handleUp(event: PointerEvent, r: RangeOut) {
    const d = drag
    drag = null
    if (!d) return
    event.stopPropagation()
    if (d.value !== bound(r, d.which)) commitRange(d.visual, r, d.which, d.value)
  }

  function handleKey(event: KeyboardEvent, visual: string, which: 'low' | 'high', r: RangeOut) {
    const value = bound(r, which)
    if (value == null) return
    const delta = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key]
    let next: number | undefined
    if (delta) next = value + delta * step(r)
    else if (event.key === 'Home') next = r.min ?? undefined
    else if (event.key === 'End') next = r.max ?? undefined
    if (next == null) return
    event.preventDefault()
    event.stopPropagation()
    next = clampHandle(r, which, next)
    if (next !== value) commitRange(visual, r, which, next)
  }

  function boxChange(event: Event, visual: string, which: 'low' | 'high', r: RangeOut) {
    const input = event.currentTarget as HTMLInputElement
    const text = input.value.trim()
    const v = text === '' ? null : parseRangeInput(r, text)
    if (text !== '' && v == null) {
      input.value = which === 'low' ? r.lowText : r.highText
      return
    }
    const other = which === 'low' ? r.high : r.low
    const otherBound = other == null ? null : rangeBound(r, other)
    void setRange(visual, which === 'low' ? v : otherBound, which === 'low' ? otherBound : v)
  }

  async function setRelative(visual: string, rel: RelativeOut, change: { anchor?: RelativeAnchorArg; duration?: number; period?: RelativePeriodArg }) {
    if (!rendered) return
    const anchor = change.anchor ?? rel.anchor
    const duration = Math.max(1, Math.min(100_000, Math.round(change.duration ?? rel.duration ?? 1)))
    const period = periodFor(anchor, rel.time, change.period ?? rel.period)
    const { id: reportId } = report
    const { id: pageId } = page
    accept(await run(() => backend.setRelativeDate(reportId, pageId, visual, { anchor, duration, period, includeToday: rel.includeToday })))
  }

  // ---------------------------------------------------------------------------------------------
  // Keyboard
  // ---------------------------------------------------------------------------------------------

  async function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || !rendered || menu) return
    const target = event.target as HTMLElement | null
    if (target && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))) return
    if (document.querySelector('[aria-modal="true"]')) return

    if (canEditReport && !lockObjects && selectedVisualEntries.length > 0) {
      const dirMap: Record<string, NudgeDirection | undefined> = {
        ArrowUp: 'up',
        ArrowDown: 'down',
        ArrowLeft: 'left',
        ArrowRight: 'right',
      }
      const dir = dirMap[event.key]
      if (dir) {
        event.preventDefault()
        const ctrl = event.ctrlKey || event.metaKey
        const isResize = ctrl && event.shiftKey
        const changes: Array<{ visualName: string; x: number; y: number; width?: number; height?: number }> = []
        for (const entry of selectedVisualEntries) {
          const next = keyTransform(entry.rect, dir, event.shiftKey, ctrl, snapToGrid, width, height)
          if (
            next.x !== entry.rect.x ||
            next.y !== entry.rect.y ||
            next.width !== entry.rect.width ||
            next.height !== entry.rect.height
          ) {
            changes.push(
              isResize
                ? { visualName: entry.name, x: next.x, y: next.y, width: next.width, height: next.height }
                : { visualName: entry.name, x: next.x, y: next.y },
            )
          }
        }
        if (changes.length > 0) {
          if (changes.length === 1 && !isResize && onmovevisual) {
            onmovevisual(changes[0].visualName, changes[0].x, changes[0].y)
          } else if (changes.length === 1 && isResize && onresizevisual) {
            onresizevisual(changes[0].visualName, changes[0].x, changes[0].y, changes[0].width!, changes[0].height!)
          } else if (onmovevisuals) {
            onmovevisuals(changes, isResize ? 'Resize visuals' : 'Move visuals')
          }
        }
        return
      }
    }

    // An open context menu takes Esc for itself (its window listener is registered after this one).
    if (event.key !== 'Escape') return
    tip = null
    const { id: reportId } = report
    const { id: pageId } = page
    if (rendered.interactions.some((i) => i.dropdownOpen)) {
      accept(await run(() => backend.closePopups(reportId, pageId)))
    } else if (formatPainterActive) {
      event.preventDefault()
      onformatpaintercancel?.()
    } else if (rendered.selections.some((s) => s.kind === 'crossFilter')) {
      accept(await run(() => backend.clearSelections(reportId, pageId, null)))
    }
  }

  function focusKey(event: KeyboardEvent, v: VisualDto) {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      if (formatPainterActive) onformatpainterapply?.(v)
      else onselectvisual(v.id)
    }
  }

  // Focusable visuals (keyboard navigation): visible, non-group, in tab order.
  const focusables = $derived(
    (rendered?.visuals ?? [])
      .filter((v) => !v.hidden && v.rect && v.rect.width > 0 && !byName.get(v.name)?.isGroup)
      .map((v) => ({ info: v, dto: byName.get(v.name) }))
      .filter((v): v is { info: (typeof v)['info']; dto: VisualDto } => !!v.dto),
  )
  const selectedVisualEntries = $derived(
    effectiveSelectedIds
      .map((id) => page.visuals.find((v) => v.id === id))
      .filter((v): v is VisualDto => !!v)
      .map((v) => ({ id: v.id, name: v.name, rect: visualInfo.get(v.name)?.rect ?? null }))
      .filter((e): e is { id: number; name: string; rect: CanvasRect } => !!e.rect),
  )
  const selectedRect = $derived(selectedName ? (visualInfo.get(selectedName)?.rect ?? null) : null)
  const painterTargetRect = $derived(
    formatPainterActive && hoverVisual && hoverVisual !== formatPainterSourceVisual
      ? (visualInfo.get(hoverVisual)?.rect ?? null)
      : null,
  )

  // Wireframe (browser preview without the Rust backend).
  const label = (v: VisualDto) => v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label
</script>

<svelte:window {onkeydown} />

<!-- Keyboard: the focusable visual targets below and Esc (window). -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div
  class="page"
  class:busy={slow}
  class:format-painter={formatPainterActive}
  class:field-drag-over={fieldDragOver}
  bind:this={pageEl}
  style:width={px(width)}
  style:height={px(height)}
  role="region"
  aria-label={`${report.name} › ${page.displayName}`}
  aria-busy={pending > 0}
  data-page-id={page.id}
  data-data-version={dataVersion}
  data-filter-count={filters?.filters.length ?? 0}
  {onclick}
  {ondblclick}
  {oncontextmenu}
  {onpointerdown}
  {onpointermove}
  {onpointerup}
  {ondragover}
  {ondragleave}
  {ondrop}
  onpointerleave={onpointerleave}
>
  {#if wireframe}
    {#each page.visuals.filter((v) => !v.isGroup && !v.hidden) as v (v.id)}
      <div
        class="wire"
        class:selected={selectedIdSet.has(v.id)}
        style:left={px(v.position.x)}
        style:top={px(v.position.y)}
        style:width={px(v.position.width)}
        style:height={px(v.position.height)}
      >
        <Tooltip text={`${label(v)} (${visualKind(v.visualType).label})`}>
          <Button
            variant="subtle"
            size="sm"
            onclick={(e) => {
              e.stopPropagation()
              if (formatPainterActive) onformatpainterapply?.(v)
              else onselectvisual(v.id, e.ctrlKey || e.metaKey || e.shiftKey)
            }}
          >
            <Icon name={visualKind(v.visualType).icon} size="sm" />
            <span>{label(v)}</span>
          </Button>
        </Tooltip>
      </div>
    {/each}
  {:else}
    <div class="svg-layer" bind:this={svgHost}></div>
    {#if gridlines}
      <div
        class="gridlines-layer"
        aria-hidden="true"
        style:background-size={`${px(16)} ${px(16)}`}
      ></div>
    {/if}
    <div class="overlay-layer" bind:this={overlayHost}></div>

    <div class="chrome-layer">
      {#each selectedVisualEntries as entry (entry.id)}
        {@const dragItem = boxDrag?.items.find((i) => i.visualName === entry.name)}
        {@const activeRect = dragItem?.preview ?? entry.rect}
        {@const isPrimary = entry.id === selectedVisualId}
        <div
          class="selected-outline"
          class:editable={canEditReport && !lockObjects}
          role="group"
          aria-label={`Selected visual ${entry.name}`}
          style:left={px(activeRect.x)}
          style:top={px(activeRect.y)}
          style:width={px(activeRect.width)}
          style:height={px(activeRect.height)}
          onpointerdown={(e) => startBoxDrag(e, 'move', entry.name)}
          onpointermove={moveBoxDrag}
          onpointerup={endBoxDrag}
          onpointercancel={() => {
            boxDrag = null
            smartGuides = []
          }}
        >
          {#if isPrimary && effectiveSelectedIds.length === 1 && canEditReport && !lockObjects}
            {#each ['tl', 't', 'tr', 'r', 'br', 'b', 'bl', 'l'] as const as h (h)}
              <span
                class={`handle ${h}`}
                role="presentation"
                onpointerdown={(e) => startBoxDrag(e, h, entry.name)}
                onpointermove={moveBoxDrag}
                onpointerup={endBoxDrag}
                onpointercancel={() => {
                  boxDrag = null
                  smartGuides = []
                }}
              ></span>
            {/each}
          {:else}
            <span class="handle tl"></span><span class="handle tr"></span><span class="handle bl"></span><span class="handle br"></span>
          {/if}
        </div>
      {/each}
      {#if smartGuides.length > 0}
        <div class="smart-guides" aria-hidden="true">
          {#each smartGuides as g, idx (idx)}
            {#if g.vertical}
              <div
                class="smart-guide vertical"
                class:spacing={g.kind === 'spacing'}
                style:left={px(g.pos)}
                style:top={px(g.from)}
                style:height={px(Math.max(1, g.to - g.from))}
              ></div>
            {:else}
              <div
                class="smart-guide horizontal"
                class:spacing={g.kind === 'spacing'}
                style:left={px(g.from)}
                style:top={px(g.pos)}
                style:width={px(Math.max(1, g.to - g.from))}
              ></div>
            {/if}
          {/each}
        </div>
      {/if}
      {#if marquee}
        <div
          class="marquee-box"
          style:left={px(Math.min(marquee.startX, marquee.curX))}
          style:top={px(Math.min(marquee.startY, marquee.curY))}
          style:width={px(Math.abs(marquee.curX - marquee.startX))}
          style:height={px(Math.abs(marquee.curY - marquee.startY))}
        ></div>
      {/if}
      {#if painterTargetRect}
        <div
          class="painter-target"
          aria-hidden="true"
          style:left={px(painterTargetRect.x)}
          style:top={px(painterTargetRect.y)}
          style:width={px(painterTargetRect.width)}
          style:height={px(painterTargetRect.height)}
        ></div>
      {/if}
      {#each focusables as { info, dto } (info.name)}
        {#if info.rect}
          <div
            class="focus-target"
            tabindex="0"
            role="button"
            aria-label={`${info.title ?? visualKind(info.visualType).label} (${visualKind(info.visualType).label})${info.error ? ' — error' : ''}`}
            style:left={px(info.rect.x)}
            style:top={px(info.rect.y)}
            style:width={px(info.rect.width)}
            style:height={px(info.rect.height)}
            onkeydown={(e) => focusKey(e, dto)}
          ></div>
        {/if}
      {/each}
      <!-- design: allow-start(primitive/bypass, controles HTML de slicer sobre o relatório com aparência fixa do Power BI) -->
      {#if eraser}
        <Tooltip text="Clear selections">
          <button
            class="chrome-control eraser"
            style:left={px(eraser.x)}
            style:top={px(eraser.y)}
            aria-label="Clear selections"
            onclick={(e) => {
              e.stopPropagation()
              void clearSlicer(eraser.visual)
            }}
          >
            <Icon name="close" size="sm" />
          </button>
        </Tooltip>
      {/if}
      {#each applyButtons as b (b.visual)}
        <Tooltip text="Apply the pending selection">
          <button
            class="chrome-control apply-slicer"
            style:left={px(b.x)}
            style:top={px(b.y)}
            onclick={(e) => {
              e.stopPropagation()
              void applySlicer(b.visual)
            }}
          >
            Apply
          </button>
        </Tooltip>
      {/each}
      <!-- design: allow-end -->
      {#if header}
        {@const h = header}
        {@const focused = rendered?.focus?.visual === h.visual}
        <div class="chrome-control drill-header" role="toolbar" aria-label="Visual header" style:left={px(h.x)} style:top={px(h.y)}>
          {#if h.drill}
            {@const levels = h.drill}
            {#each DRILL_BUTTONS as b (b.action)}
              {@const on = b.action === 'mode' && drillMode.includes(h.visual)}
              <Tooltip text={b.label}>
                <IconButton
                  icon={b.icon}
                  label={b.label}
                  size="sm"
                  iconSize="sm"
                  pressed={b.action === 'mode' ? on : undefined}
                  disabled={b.action === 'mode' ? !levels.canDrillDown && !on : !canDrill(levels, b.action, false)}
                  onclick={(e) => {
                    e.stopPropagation()
                    if (b.action === 'mode') toggleDrillMode(h.visual)
                    else void drillAct(report.id, page.id, h.visual, b.action)
                  }}
                />
              </Tooltip>
            {/each}
          {/if}
          {#if h.activeFilters.length > 0}
            <Tooltip text={`Filters on this visual (${h.activeFilters.length}):\n${h.activeFilters.join('\n')}`}>
              <IconButton
                icon="filter"
                label={`Filters on this visual (${h.activeFilters.length})`}
                size="sm"
                iconSize="sm"
                onclick={(e) => e.stopPropagation()}
              />
            </Tooltip>
          {/if}
          <Tooltip text={focused ? 'Back to report' : 'Focus mode'}>
            <IconButton
              icon="fitPage"
              label={focused ? 'Back to report' : 'Focus mode'}
              size="sm"
              iconSize="sm"
              pressed={focused}
              onclick={(e) => {
                e.stopPropagation()
                toggleFocus(h.visual)
              }}
            />
          </Tooltip>
          <Tooltip text="More options">
            <IconButton
              icon="more"
              label="More options"
              size="sm"
              iconSize="sm"
              onclick={(e) => openOptions(e, h.visual)}
            />
          </Tooltip>
        </div>
      {/if}
      {#if editingTextbox}
        {@const tb = editingTextbox}
        <!-- design: allow-start(primitive/bypass, editor inline de caixa de texto com barra flutuante estilo Power BI Desktop) -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="chrome-control tb-overlay"
          style:left={px(tb.rect.x)}
          style:top={px(tb.rect.y)}
          style:width={px(tb.rect.width)}
          style:height={px(tb.rect.height)}
          onclick={(e) => e.stopPropagation()}
          onpointerdown={(e) => e.stopPropagation()}
        >
          <div class="tb-toolbar" role="toolbar" aria-label="Text formatting">
            <select
              class="tb-select"
              aria-label="Font family"
              value={tb.fontFamily}
              onchange={(e) => {
                const v = (e.currentTarget as HTMLSelectElement).value
                tb.fontFamily = v
                execTextboxCmd('fontName', v)
              }}
            >
              {#each TB_FONTS as f (f)}<option value={f}>{f}</option>{/each}
            </select>
            <select
              class="tb-select tb-size"
              aria-label="Font size"
              value={tb.fontSize}
              onchange={(e) => applyTextboxFontSize((e.currentTarget as HTMLSelectElement).value)}
            >
              {#each TB_SIZES as s (s)}<option value={s}>{s}</option>{/each}
            </select>
            <button type="button" class="tb-btn" aria-label="Bold" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('bold')}><strong>B</strong></button>
            <button type="button" class="tb-btn" aria-label="Italic" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('italic')}><em>I</em></button>
            <button type="button" class="tb-btn" aria-label="Underline" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('underline')}><u>U</u></button>
            <input
              type="color"
              class="tb-color"
              aria-label="Font color"
              value={tb.color}
              oninput={(e) => {
                const c = (e.currentTarget as HTMLInputElement).value
                tb.color = c
                execTextboxCmd('foreColor', c)
              }}
            />
            <button type="button" class="tb-btn" aria-label="Align left" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('justifyLeft')}>L</button>
            <button type="button" class="tb-btn" aria-label="Align center" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('justifyCenter')}>C</button>
            <button type="button" class="tb-btn" aria-label="Align right" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('justifyRight')}>R</button>
            <button type="button" class="tb-btn" aria-label="Bulleted list" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('insertUnorderedList')}>•</button>
            <button type="button" class="tb-btn" aria-label="Numbered list" onmousedown={(e) => e.preventDefault()} onclick={() => execTextboxCmd('insertOrderedList')}>1.</button>
            <button type="button" class="tb-btn" aria-label="Insert link" onmousedown={(e) => e.preventDefault()} onclick={() => (tb.linkPrompt = !tb.linkPrompt)}>Link</button>
            <button type="button" class="tb-btn tb-value" aria-label="Insert dynamic DAX value" onmousedown={(e) => e.preventDefault()} onclick={() => (tb.dynamicDaxPrompt = !tb.dynamicDaxPrompt)}>+ Value</button>
            <button type="button" class="tb-btn tb-done" aria-label="Done (Ctrl+Enter)" onclick={commitTextboxEdit}>Done</button>
            <button type="button" class="tb-btn" aria-label="Cancel (Esc)" onclick={cancelTextboxEdit}>✕</button>
          </div>
          {#if tb.dynamicDaxPrompt}
            <div class="tb-subbar">
              <input
                type="text"
                class="tb-input"
                placeholder="DAX expression (e.g. SUM(Sales[Revenue]))"
                bind:value={tb.dynamicDaxExpr}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    insertTextboxDaxChip()
                  }
                }}
              />
              <button type="button" class="tb-btn tb-done" onclick={insertTextboxDaxChip}>Insert</button>
            </div>
          {/if}
          {#if tb.linkPrompt}
            <div class="tb-subbar">
              <input
                type="url"
                class="tb-input"
                placeholder="https://example.com"
                bind:value={tb.linkUrl}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    applyTextboxLink()
                  }
                }}
              />
              <button type="button" class="tb-btn tb-done" onclick={applyTextboxLink}>Apply</button>
            </div>
          {/if}
          <div
            class="tb-editor"
            contenteditable="true"
            role="textbox"
            tabindex="0"
            aria-multiline="true"
            aria-label="Edit text box"
            bind:this={textboxEditorEl}
            onkeydown={(e) => {
              if (e.key === 'Escape') {
                e.preventDefault()
                e.stopPropagation()
                cancelTextboxEdit()
              } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
                e.preventDefault()
                e.stopPropagation()
                commitTextboxEdit()
              }
            }}
          ></div>
        </div>
        <!-- design: allow-end -->
      {/if}
      {#if rendered?.focus}
        <div class="chrome-control back-to-report" style:left={px(4)} style:top={px(2)}>
          <Button
            variant="secondary"
            size="sm"
            icon="back"
            onclick={(e) => {
              e.stopPropagation()
              void pageOp(() => backend.focusVisual(report.id, page.id, null))
            }}
          >
            Back to report
          </Button>
        </div>
      {/if}
      <!-- design: allow-start(primitive/bypass, campos de entrada de slicer posicionados exatamente sobre o SVG do relatório) -->
      {#if searchEdit && searchRect}
        <input
          class="chrome-control slicer-search"
          bind:this={searchInput}
          type="search"
          placeholder="Search"
          aria-label="Search the slicer"
          style:left={px(searchRect.x)}
          style:top={px(searchRect.y)}
          style:width={px(searchRect.width)}
          style:height={px(searchRect.height)}
          style:font-size={px(12)}
          bind:value={searchEdit.text}
          oninput={() => applySearch(200)}
          onkeydown={searchKeydown}
          onblur={() => (searchEdit = null)}
          onclick={(e) => e.stopPropagation()}
        />
      {/if}
      {#each rangeSlicers as { visual, range: r } (visual)}
        {#each [['low', r.lowBox], ['high', r.highBox]] as const as [which, box] (which)}
          {#if box}
            {@const v = handleValue(visual, r, which)}
            <input
              class="chrome-control range-box"
              type="text"
              aria-label={which === 'low' ? 'Start of the range' : 'End of the range'}
              style:left={px(box.x)}
              style:top={px(box.y)}
              style:width={px(box.width)}
              style:height={px(box.height)}
              value={drag?.visual === visual && drag.which === which && v != null ? rangeText(r, v) : which === 'low' ? r.lowText : r.highText}
              onchange={(e) => boxChange(e, visual, which, r)}
              onkeydown={(e) => {
                if (e.key === 'Enter') (e.currentTarget as HTMLInputElement).blur()
              }}
              onclick={(e) => e.stopPropagation()}
            />
            {@const t = r.track}
            {#if t && v != null && r.min != null && r.max != null}
              <div
                class="chrome-control range-handle"
                class:dragging={drag?.visual === visual && drag.which === which}
                role="slider"
                tabindex="0"
                aria-label={which === 'low' ? 'Range start' : 'Range end'}
                aria-valuemin={r.min}
                aria-valuemax={r.max}
                aria-valuenow={v}
                aria-valuetext={rangeText(r, v)}
                style:left={px(handleX(r, v) - 7)}
                style:top={px(t.y + t.height / 2 - 7)}
                onpointerdown={(e) => handleDown(e, visual, which, r)}
                onpointermove={(e) => handleMove(e, r)}
                onpointerup={(e) => handleUp(e, r)}
                onpointercancel={() => (drag = null)}
                onkeydown={(e) => handleKey(e, visual, which, r)}
                onclick={(e) => e.stopPropagation()}
              ></div>
            {/if}
          {/if}
        {/each}
      {/each}
      {#each relativeSlicers as { visual, rel } (visual)}
        <select
          class="chrome-control relative-box"
          aria-label="Relative date anchor"
          style:left={px(rel.anchorBox.x)}
          style:top={px(rel.anchorBox.y)}
          style:width={px(rel.anchorBox.width)}
          style:height={px(rel.anchorBox.height)}
          value={rel.anchor}
          onchange={(e) => void setRelative(visual, rel, { anchor: (e.currentTarget as HTMLSelectElement).value as RelativeAnchorArg })}
          onclick={(e) => e.stopPropagation()}
        >
          <option value="last">Last</option>
          <option value="next">Next</option>
          <option value="this">This</option>
        </select>
        {#if rel.durationBox}
          <input
            class="chrome-control relative-box"
            type="number"
            min="1"
            max="100000"
            aria-label="Number of periods"
            style:left={px(rel.durationBox.x)}
            style:top={px(rel.durationBox.y)}
            style:width={px(rel.durationBox.width)}
            style:height={px(rel.durationBox.height)}
            value={rel.duration ?? ''}
            onchange={(e) => {
              const n = Number((e.currentTarget as HTMLInputElement).value)
              if (Number.isFinite(n) && n >= 1) void setRelative(visual, rel, { duration: n })
            }}
            onclick={(e) => e.stopPropagation()}
          />
        {/if}
        <select
          class="chrome-control relative-box"
          aria-label="Relative date period"
          style:left={px(rel.periodBox.x)}
          style:top={px(rel.periodBox.y)}
          style:width={px(rel.periodBox.width)}
          style:height={px(rel.periodBox.height)}
          value={periodFor(rel.anchor, rel.time, rel.period)}
          onchange={(e) => void setRelative(visual, rel, { period: (e.currentTarget as HTMLSelectElement).value as RelativePeriodArg })}
          onclick={(e) => e.stopPropagation()}
        >
          {#each relativePeriods(rel.anchor, rel.time) as o (o.value)}
            <option value={o.value}>{o.label}</option>
          {/each}
        </select>
      {/each}
      <!-- design: allow-end -->
    </div>

    {#if !rendered && pending > 0}
      <div class="shimmer" aria-hidden="true"></div>
    {/if}
    {#if slow && rendered}
      <div class="progress" aria-hidden="true"></div>
    {/if}
    {#if failure && !rendered}
      <div class="failure" role="alert">
        <Icon name="warning" size="lg" />
        <p>The page could not be rendered.</p>
        <p class="detail">{failure}</p>
        <Button
          variant="secondary"
          size="sm"
          onclick={(e) => {
            e.stopPropagation()
            void load(report.id, page.id)
          }}
        >
          Try again
        </Button>
      </div>
    {/if}
  {/if}
</div>

{#if tip}
  <div
    class="tooltip"
    class:diag={tip.warn || tip.code != null}
    class:warn={tip.warn}
    class:page-tip={!!tip.page}
    role="tooltip"
    style:left={`${tipLeft}px`}
    style:top={`${tipTop}px`}
  >
    {#if tip.page}
      <div class="tip-page" bind:this={tipPageHost} style:width={`${tip.page.width}px`} style:height={`${tip.page.height}px`}></div>
    {/if}
    {#if tip.text}
      <p class="tip-text">{#if tip.warn}<Icon name="warning" size="sm" />{/if}{tip.text}</p>
    {/if}
    {#if tip.code}<pre>{tip.code}</pre>{/if}
    {#each tip.lines as l, i (i)}
      <div class="tip-line"><span class="tip-label">{l.label}</span><span class="tip-value">{l.value}</span></div>
    {/each}
  </div>
{/if}

{#if menu}
  <Menu items={menu.items as readonly MenuEntry[]} x={menu.x} y={menu.y} label={menu.label} onclose={() => (menu = null)} />
{/if}

<style>
  .page {
    --dc-const-handle-offset: -4px; /* const: deslocamento das alças de seleção sobre a borda */
    --dc-const-slicer-btn: 20px; /* const: tamanho fixo do botão de limpar seleção do slicer */
    --dc-const-apply-w: 48px; /* const: largura fixa do botão Apply do slicer */
    --dc-const-apply-h: 22px; /* const: altura fixa do botão Apply do slicer */
    --dc-const-slicer-search-pad-l: 24px; /* const: recuo à esquerda sobre ícone SVG de busca do slicer */
    --dc-const-range-handle: 14px; /* const: diâmetro fixo da alça circular do slicer de intervalo */
    --dc-const-progress-h: 2px; /* const: altura da barra de progresso no topo da página */
    position: relative;
    flex: none;
    background: var(--dc-report-page-bg);
    box-shadow: var(--dc-report-page-shadow);
    user-select: none;
  }

  .svg-layer,
  .overlay-layer,
  .chrome-layer {
    position: absolute;
    inset: 0;
  }

  .svg-layer :global(svg) {
    display: block;
  }

  /* Popups overflow the page; only the popup itself takes pointer events. */
  .overlay-layer {
    z-index: var(--dc-layer-sticky);
    pointer-events: none;
  }

  .overlay-layer :global(svg) {
    display: block;
    overflow: visible;
    pointer-events: none;
  }

  .overlay-layer :global(.pbi-slicer-popup) {
    pointer-events: auto;
  }

  .page :global([data-hit*='|dataPoint|']),
  .page :global([data-hit*='|slicerItem|']),
  .page :global([data-hit$='|button']),
  .page :global([data-hit*='|navItem|']),
  .page :global(.pbi-expander) {
    cursor: pointer;
  }

  .chrome-layer {
    z-index: var(--dc-layer-overlay);
    pointer-events: none;
  }

  .selected-outline {
    position: absolute;
    border: var(--dc-stroke-thin) solid var(--dc-line-outline);
    pointer-events: none;
  }

  .marquee-box {
    position: absolute;
    border: var(--dc-stroke-thin) dashed var(--dc-line-outline);
    background: color-mix(in srgb, var(--dc-line-outline) 10%, transparent);
    box-sizing: border-box;
    pointer-events: none;
  }

  .page.format-painter,
  .page.format-painter :global([data-hit]) {
    cursor: crosshair;
  }

  .painter-target {
    position: absolute;
    box-sizing: border-box;
    border: var(--dc-stroke-thick) dashed var(--dc-accent-border);
    background: var(--dc-overlay-trail);
    pointer-events: none;
    transition: border-color var(--dc-motion-outline) var(--dc-motion-outline-ease);
  }

  .handle {
    position: absolute;
    width: var(--dc-size-handle-sm);
    height: var(--dc-size-handle-sm);
    border: var(--dc-stroke-thin) solid var(--dc-overlay-handle-stroke);
    background: var(--dc-overlay-handle-fill);
  }

  .tl {
    top: var(--dc-const-handle-offset);
    left: var(--dc-const-handle-offset);
  }

  .tr {
    top: var(--dc-const-handle-offset);
    right: var(--dc-const-handle-offset);
  }

  .bl {
    bottom: var(--dc-const-handle-offset);
    left: var(--dc-const-handle-offset);
  }

  .br {
    right: var(--dc-const-handle-offset);
    bottom: var(--dc-const-handle-offset);
    cursor: nwse-resize;
  }

  .t {
    top: var(--dc-const-handle-offset);
    left: 50%;
    transform: translateX(-50%);
    cursor: ns-resize;
  }

  .b {
    bottom: var(--dc-const-handle-offset);
    left: 50%;
    transform: translateX(-50%);
    cursor: ns-resize;
  }

  .l {
    top: 50%;
    left: var(--dc-const-handle-offset);
    transform: translateY(-50%);
    cursor: ew-resize;
  }

  .r {
    top: 50%;
    right: var(--dc-const-handle-offset);
    transform: translateY(-50%);
    cursor: ew-resize;
  }

  .selected-outline.editable {
    pointer-events: auto;
    cursor: move;
  }

  .selected-outline.editable .handle {
    pointer-events: auto;
  }

  .selected-outline.editable .tl {
    cursor: nwse-resize;
  }

  .selected-outline.editable .tr {
    cursor: nesw-resize;
  }

  .selected-outline.editable .bl {
    cursor: nesw-resize;
  }

  .gridlines-layer {
    --dc-const-grid-line: 1px; /* const: espessura da linha da grade do canvas */
    --dc-const-grid-bg:
      linear-gradient(to right, var(--dc-line-border) var(--dc-const-grid-line), transparent var(--dc-const-grid-line)),
      linear-gradient(to bottom, var(--dc-line-border) var(--dc-const-grid-line), transparent var(--dc-const-grid-line));
    position: absolute;
    inset: 0;
    pointer-events: none;
    background-image: var(--dc-const-grid-bg);
    opacity: 0.45;
  }

  /* Keyboard focus only (reading view shows no outline on click). */
  .focus-target {
    position: absolute;
    pointer-events: none;
  }

  .focus-target:focus {
    outline: none;
  }

  .focus-target:focus-visible {
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: var(--dc-stroke-thin);
  }

  .chrome-control {
    position: absolute;
    pointer-events: auto;
  }

  .eraser {
    display: grid;
    place-items: center;
    width: var(--dc-const-slicer-btn);
    height: var(--dc-const-slicer-btn);
    padding: 0;
    border: none;
    border-radius: var(--dc-radius-sm);
    background: var(--dc-report-surface-overlay);
    color: var(--dc-report-text-muted);
    cursor: pointer;
  }

  .eraser:hover {
    background: var(--dc-report-surface-hover);
    color: var(--dc-report-text);
  }

  .apply-slicer {
    width: var(--dc-const-apply-w);
    height: var(--dc-const-apply-h);
    padding: 0;
    border: none;
    border-radius: var(--dc-radius-sm);
    background: var(--dc-report-accent);
    color: var(--dc-report-on-accent);
    font: inherit;
    font-size: var(--dc-type-body-size);
    cursor: pointer;
  }

  .apply-slicer:hover {
    background: var(--dc-report-accent-hover);
  }

  .drill-header {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .drill-header :global(.dc-icon-button:not([aria-pressed='true'])) {
    background: var(--dc-surface-panel);
    color: var(--dc-text-muted);
  }

  .drill-header :global(.dc-icon-button:hover:not(:disabled):not([aria-pressed='true'])) {
    background: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .slicer-search {
    box-sizing: border-box;
    padding: 0 var(--dc-space-pad-control) 0 var(--dc-const-slicer-search-pad-l);
    border: var(--dc-stroke-thin) solid var(--dc-report-accent);
    border-radius: 0;
    outline: none;
    background: var(--dc-report-surface);
    color: var(--dc-report-text);
    font-family: var(--dc-font-ui);
  }

  .range-box,
  .relative-box {
    box-sizing: border-box;
    padding: 0 var(--dc-space-gap-inline);
    border: var(--dc-stroke-thin) solid var(--dc-report-border);
    border-radius: 0;
    background: var(--dc-report-surface);
    color: var(--dc-report-text);
    font-family: var(--dc-font-ui);
    font-size: var(--dc-type-body-size);
  }

  .range-box:focus,
  .relative-box:focus {
    border-color: var(--dc-report-accent);
    outline: none;
  }

  .range-handle {
    box-sizing: border-box;
    width: var(--dc-const-range-handle);
    height: var(--dc-const-range-handle);
    border: var(--dc-stroke-thin) solid var(--dc-report-border-strong);
    border-radius: 50%;
    background: var(--dc-report-surface);
    cursor: grab;
    touch-action: none;
  }

  .range-handle.dragging {
    cursor: grabbing;
  }

  .range-handle:focus-visible {
    outline: var(--dc-stroke-focus) solid var(--dc-report-accent);
    outline-offset: var(--dc-stroke-thin);
  }

  .shimmer {
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, var(--dc-surface-sunken) 30%, var(--dc-surface-chrome) 50%, var(--dc-surface-sunken) 70%);
    background-size: 300% 100%;
    animation: shimmer calc(var(--dc-motion-open) * 8) linear infinite;
  }

  @keyframes shimmer {
    from {
      background-position: 100% 0;
    }
    to {
      background-position: 0 0;
    }
  }

  .progress {
    position: absolute;
    top: 0;
    left: 0;
    z-index: var(--dc-layer-popup);
    width: 100%;
    height: var(--dc-const-progress-h);
    overflow: hidden;
    background: linear-gradient(90deg, transparent, var(--dc-accent-strong), transparent);
    background-size: 40% 100%;
    background-repeat: no-repeat;
    animation: progress calc(var(--dc-motion-open) * 7) var(--dc-motion-move-ease) infinite;
  }

  @keyframes progress {
    from {
      background-position: -40% 0;
    }
    to {
      background-position: 140% 0;
    }
  }

  :global([data-motion='reduced']) .shimmer,
  :global([data-motion='reduced']) .progress {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .shimmer,
    .progress {
      animation: none;
    }
  }

  .failure {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-inset-page-margin);
    color: var(--dc-text-muted);
    text-align: center;
  }

  .failure p {
    margin: 0;
  }

  .failure .detail {
    max-width: 60ch;
    font-size: var(--dc-type-body-size);
    word-break: break-word;
  }

  /* Report data tooltips keep fixed Power BI styling; `.diag` follows Craft UI theme tokens. */
  .tooltip {
    --dc-const-tip-max-w: 320px; /* const: largura máxima do tooltip do relatório */
    --dc-const-tip-warn-max-w: 420px; /* const: largura máxima do tooltip de diagnóstico */
    --dc-const-tip-pre-max-h: 200px; /* const: altura máxima do trecho DAX no tooltip */
    --dc-const-tip-line-h: 18px; /* const: altura de linha fixa do tooltip do Power BI */
    position: fixed;
    z-index: var(--dc-layer-tooltip);
    max-width: var(--dc-const-tip-max-w);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid var(--dc-report-border-subtle);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-report-surface);
    box-shadow: var(--dc-report-tooltip-shadow);
    color: var(--dc-report-text);
    font-family: var(--dc-font-ui);
    font-size: var(--dc-type-body-size);
    pointer-events: none;
  }

  .tooltip.diag {
    border-color: var(--dc-line-border);
    background: var(--dc-surface-raised);
    box-shadow: var(--dc-shadow-popup);
    color: var(--dc-text-normal);
  }

  .tooltip.warn {
    max-width: var(--dc-const-tip-warn-max-w);
  }

  /* A report-page tooltip: the page at its own size. */
  .tooltip.page-tip {
    max-width: none;
    padding: 0;
  }

  .tip-page :global(svg) {
    display: block;
  }

  .tip-line {
    display: flex;
    gap: var(--dc-space-gap-section);
    justify-content: space-between;
    line-height: var(--dc-const-tip-line-h);
  }

  .tip-label {
    color: var(--dc-report-text-muted);
  }

  .tooltip.diag .tip-label {
    color: var(--dc-text-muted);
  }

  .tip-value {
    font-weight: var(--dc-type-body-strong-weight);
    text-align: right;
    overflow-wrap: anywhere;
  }

  .tip-text {
    display: flex;
    align-items: flex-start;
    gap: var(--dc-space-gap-stack);
    margin: 0;
    white-space: pre-wrap;
  }

  .warn .tip-text :global(svg) {
    flex: none;
    color: var(--dc-status-bad-fg);
  }

  .tooltip pre {
    max-height: var(--dc-const-tip-pre-max-h);
    margin: var(--dc-space-gap-stack) 0 0;
    padding: var(--dc-space-pad-control);
    overflow: hidden;
    background: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-caption-size);
    white-space: pre-wrap;
  }

  /* Wireframe (browser preview). */
  .wire {
    position: absolute;
    display: flex;
    overflow: hidden;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-raised);
  }

  .wire :global(.dc-tooltip-trigger) {
    display: block;
    width: 100%;
    height: 100%;
  }

  .wire :global(.dc-button) {
    width: 100%;
    height: 100%;
    align-items: flex-start;
    justify-content: flex-start;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border-radius: 0;
    color: var(--dc-text-muted);
    font-size: var(--dc-type-body-size);
    text-align: left;
  }

  .wire.selected {
    border-color: var(--dc-accent-border);
  }

  .page.field-drag-over {
    outline: var(--dc-stroke-focus) dashed var(--dc-accent-border);
    outline-offset: calc(-1 * var(--dc-stroke-focus));
  }

  .smart-guides {
    position: absolute;
    inset: 0;
    z-index: var(--dc-layer-popup);
    pointer-events: none;
  }

  .smart-guide {
    position: absolute;
    pointer-events: none;
  }

  .smart-guide.vertical {
    border-left: var(--dc-stroke-thin) dashed var(--dc-status-bad-fg);
  }

  .smart-guide.horizontal {
    border-top: var(--dc-stroke-thin) dashed var(--dc-status-bad-fg);
  }

  .smart-guide.spacing.vertical {
    border-left-style: solid;
    border-left-color: var(--dc-accent-strong);
  }

  .smart-guide.spacing.horizontal {
    border-top-style: solid;
    border-top-color: var(--dc-accent-strong);
  }

  .tb-overlay {
    z-index: var(--dc-layer-popup);
    display: flex;
    flex-direction: column;
    border: var(--dc-stroke-focus) solid var(--dc-accent-border);
    background: var(--dc-report-surface);
    color: var(--dc-report-text);
  }

  .tb-toolbar {
    position: absolute;
    bottom: calc(100% + var(--dc-space-gap-tight));
    left: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-raised);
    box-shadow: var(--dc-shadow-popup);
    color: var(--dc-text-normal);
    white-space: nowrap;
  }

  .tb-subbar {
    --dc-const-tb-subbar-off: 36px; /* const: deslocamento vertical da sub-barra do editor inline */
    position: absolute;
    bottom: calc(100% + var(--dc-const-tb-subbar-off));
    left: 0;
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-raised);
    box-shadow: var(--dc-shadow-popup);
  }

  .tb-select,
  .tb-input {
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-gap-inline);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-font-ui);
    font-size: var(--dc-type-caption-size);
  }

  .tb-size {
    --dc-const-tb-size-w: 58px; /* const: largura do seletor de tamanho de fonte do editor inline */
    width: var(--dc-const-tb-size-w);
  }

  .tb-color {
    width: var(--dc-size-control-sm);
    height: var(--dc-size-control-sm);
    padding: 0;
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background: transparent;
    cursor: pointer;
  }

  .tb-btn {
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-gap-inline);
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-sm);
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-font-ui);
    font-size: var(--dc-type-caption-size);
    cursor: pointer;
  }

  .tb-btn:hover {
    background: var(--dc-state-hover);
  }

  .tb-btn.tb-value {
    border-color: var(--dc-accent-border);
    color: var(--dc-accent-text);
  }

  .tb-btn.tb-done {
    background: var(--dc-accent-strong);
    color: var(--dc-report-on-accent);
  }

  .tb-editor {
    flex: 1;
    width: 100%;
    height: 100%;
    padding: var(--dc-space-pad-control);
    overflow: auto;
    outline: none;
    font-family: var(--dc-font-ui);
    font-size: var(--dc-type-body-size);
    box-sizing: border-box;
  }

  .tb-editor :global(.tb-dax-chip) {
    display: inline-block;
    padding: 0 var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-accent-border);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-accent-soft);
    color: var(--dc-accent-text);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-caption-size);
  }
</style>
