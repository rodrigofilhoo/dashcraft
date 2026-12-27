/**
 * Canvas dot-grid snap (8 px), keyboard nudge/resize, and multi-selection helpers.
 * Ported from Power BI Desktop's LayoutInsertionHelper / DotGridLayoutStrategyService /
 * TransformElement rules.
 */

export const GRID_UNIT_LENGTH = 96
export const GRID_UNIT_DIVISIONS = 12
export const GRID_STEP = GRID_UNIT_LENGTH / GRID_UNIT_DIVISIONS // 8 px
export const MIN_VISUAL_SIZE = 15
export const NUDGE_SMALL = 1
export const NUDGE_BIG = 10

export interface CanvasRect {
  x: number
  y: number
  width: number
  height: number
}

export type NudgeDirection = 'up' | 'down' | 'left' | 'right'

/**
 * `DotGridLayoutStrategyService.applyNudge`:
 * `step = big ? GRID_UNIT_LENGTH : GRID_UNIT_LENGTH / divisions`;
 * floors (backwards) or ceils (forwards) to the step, and if already on it,
 * advances one full step.
 */
export function applyNudge(
  value: number,
  divisions = GRID_UNIT_DIVISIONS,
  backwards = false,
  big = false,
): number {
  const v = Math.round(value)
  const step = big ? GRID_UNIT_LENGTH : GRID_UNIT_LENGTH / divisions
  let r = step * (backwards ? Math.floor(v / step) : Math.ceil(v / step))
  if (r === v) {
    r += backwards ? -step : step
  }
  return r
}

/**
 * `getNearestUnscaledGridRect`: rounds both corners to the nearest 8 px grid point
 * (`round(t / 8) * 8`) and shifts the rectangle back inside `[0, pageWidth] x [0, pageHeight]`.
 */
export function snapRect(r: CanvasRect, pageWidth = 1280, pageHeight = 720): CanvasRect {
  const g = GRID_STEP
  const snap = (v: number) => Math.round(v / g) * g
  let x0 = snap(r.x)
  let y0 = snap(r.y)
  let x1 = snap(r.x + r.width)
  let y1 = snap(r.y + r.height)
  if (x1 - x0 < g) x1 = x0 + g
  if (y1 - y0 < g) y1 = y0 + g

  const adj = (a: number, b: number, lo: number, len: number) =>
    a < lo ? lo - a : b > lo + len ? lo + len - b : 0
  const dx = adj(x0, x1, 0, pageWidth)
  const dy = adj(y0, y1, 0, pageHeight)
  x0 += dx
  x1 += dx
  y0 += dy
  y1 += dy
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
}

/**
 * `TransformElement.attachKeyHandlers`:
 * - `Ctrl+Shift+Arrow` (or `Meta+Shift+Arrow`): resizes by 1 px keeping centred
 *   (origin shifts by 1 px when new length is even on shrink, or odd on grow).
 * - `Ctrl+Arrow` alone: no-op.
 * - `Arrow` / `Shift+Arrow`: moves by 1 px / 10 px, or with `snap`: `applyNudge` (8 px / 96 px).
 * Clamped to `[0, pageWidth] x [0, pageHeight]` and `MIN_VISUAL_SIZE`.
 */
export function keyTransform(
  rect: CanvasRect,
  dir: NudgeDirection,
  shift: boolean,
  ctrl: boolean,
  snap: boolean,
  pageWidth = 1280,
  pageHeight = 720,
): CanvasRect {
  const r: CanvasRect = { ...rect }
  const even = (v: number) => v / 2 === Math.round(v / 2)

  if (shift && ctrl) {
    if (dir === 'down') {
      if (r.height - 1 >= MIN_VISUAL_SIZE) {
        r.height -= 1
        if (even(r.height)) r.y += 1
      }
    } else if (dir === 'up') {
      r.height += 1
      if (!even(r.height)) r.y -= 1
    } else if (dir === 'left') {
      if (r.width - 1 >= MIN_VISUAL_SIZE) {
        r.width -= 1
        if (even(r.width)) r.x += 1
      }
    } else if (dir === 'right') {
      r.width += 1
      if (!even(r.width)) r.x -= 1
    }
  } else if (ctrl) {
    return r
  } else if (snap) {
    if (dir === 'left') r.x = applyNudge(r.x, GRID_UNIT_DIVISIONS, true, shift)
    else if (dir === 'right') r.x = applyNudge(r.x, GRID_UNIT_DIVISIONS, false, shift)
    else if (dir === 'up') r.y = applyNudge(r.y, GRID_UNIT_DIVISIONS, true, shift)
    else if (dir === 'down') r.y = applyNudge(r.y, GRID_UNIT_DIVISIONS, false, shift)
  } else {
    const step = shift ? NUDGE_BIG : NUDGE_SMALL
    if (dir === 'left') r.x -= step
    else if (dir === 'right') r.x += step
    else if (dir === 'up') r.y -= step
    else if (dir === 'down') r.y += step
  }

  r.width = Math.min(r.width, pageWidth)
  r.height = Math.min(r.height, pageHeight)
  r.x = Math.max(0, Math.min(r.x, pageWidth - r.width))
  r.y = Math.max(0, Math.min(r.y, pageHeight - r.height))
  return r
}

/** Updates a multi-selection list on click (`additive` = Ctrl/Cmd/Shift held). */
export function toggleSelectionIds(current: readonly number[], id: number | null, additive: boolean): number[] {
  if (id === null) {
    return additive ? [...current] : []
  }
  if (!additive) {
    return [id]
  }
  const idx = current.indexOf(id)
  if (idx >= 0) {
    return [...current.slice(0, idx), ...current.slice(idx + 1)]
  }
  return [...current, id]
}

export function rectsIntersect(a: CanvasRect, b: CanvasRect): boolean {
  return (
    a.x < b.x + b.width &&
    a.x + a.width > b.x &&
    a.y < b.y + b.height &&
    a.y + a.height > b.y
  )
}

export function marqueeSelectIds(
  visuals: readonly { id: number; rect: CanvasRect; isGroup?: boolean; hidden?: boolean }[],
  marquee: CanvasRect,
): number[] {
  if (marquee.width < 2 && marquee.height < 2) return []
  return visuals
    .filter((v) => !v.hidden && !v.isGroup && rectsIntersect(v.rect, marquee))
    .map((v) => v.id)
}

// ---------------------------------------------------------------------------
// Smart Guides — ported from Power BI Desktop SmartGuideStrategyService
// (Open BI/spec 1/app/src/mechanics/guides.rs) + equal-spacing guides
// ---------------------------------------------------------------------------

/** Power BI Desktop default snap distance in screen pixels (<= 6 px). */
export const SMART_GUIDE_SNAP_PX = 6
/** Power BI Desktop guide overhang above/below aligned elements (6 px each side). */
export const SMART_GUIDE_OVERHANG_PX = 6

const ALIGN_LEFT = 1
const ALIGN_CENTER = 2
const ALIGN_RIGHT = 4

export interface GuideLine {
  /** `true` = vertical line at fixed `pos` (X); `false` = horizontal line at fixed `pos` (Y). */
  vertical: boolean
  /** Fixed coordinate in page units. */
  pos: number
  /** Start of segment along the orthogonal axis (page units). */
  from: number
  /** End of segment along the orthogonal axis (page units). */
  to: number
  /** Whether the guide snapped to the page canvas boundary/centre. */
  canvas: boolean
  /** Alignment guide (red dashed) or equal-spacing guide between 3+ visuals. */
  kind: 'align' | 'spacing'
  /** Optional gap label (px) for equal-spacing guides. */
  gap?: number
}

export interface SmartGuideOptions {
  /** Active canvas zoom (screen px per page unit); default `1`. */
  zoom?: number
  /** Snap distance in screen pixels; default `SMART_GUIDE_SNAP_PX` (6 px, Power BI Desktop). */
  thresholdPx?: number
  /** Alt held temporarily pauses snapping & clears guides. */
  altHeld?: boolean
  /** Arrow-key nudge skips smart guides. */
  nudge?: boolean
  /** Multi-visual drag skips smart guides. */
  multiSelection?: boolean
  /** Resize handle being dragged (`'move'` or omitted = dragging). */
  mode?: 'move' | 'tl' | 't' | 'tr' | 'r' | 'br' | 'b' | 'bl' | 'l'
}

export interface SmartGuideResult {
  snappedRect: CanvasRect
  guides: GuideLine[]
}

interface InternalRect {
  x: number
  y: number
  w: number
  h: number
  isCanvas: boolean
}

interface GuideHit {
  target: number
  mask: number
}

interface GuideBucket {
  left: number
  hits: GuideHit[]
}

function roundRect(r: InternalRect): InternalRect {
  return {
    x: Math.round(r.x),
    y: Math.round(r.y),
    w: Math.round(r.w),
    h: Math.round(r.h),
    isCanvas: r.isCanvas,
  }
}

function cx(r: InternalRect): number {
  return Math.round(r.x + r.w / 2)
}

function swapAxes(r: InternalRect): InternalRect {
  return { x: r.y, y: r.x, w: r.h, h: r.w, isCanvas: r.isCanvas }
}

function addBucket(buckets: GuideBucket[], left: number, target: number, mask: number) {
  let b = buckets.find((x) => x.left === left)
  if (!b) {
    b = { left, hits: [] }
    buckets.push(b)
  }
  const last = b.hits[b.hits.length - 1]
  if (last && last.target === target) {
    last.mask |= mask
  } else {
    b.hits.push({ target, mask })
  }
}

function guideCandidates(m: InternalRect, targets: InternalRect[], points: number): GuideBucket[] {
  const out: GuideBucket[] = []
  const offC = cx(m) - m.x
  for (let i = 0; i < targets.length; i++) {
    const t = targets[i]
    const edges: Array<[number, number]> = [
      [t.x, ALIGN_LEFT],
      [cx(t), ALIGN_CENTER],
      [t.x + t.w, ALIGN_RIGHT],
    ]
    for (const [pos, flag] of edges) {
      if (points & ALIGN_RIGHT) addBucket(out, pos - m.w, i, flag)
      if (points & ALIGN_CENTER) addBucket(out, pos - offC, i, flag)
      if (points & ALIGN_LEFT) addBucket(out, pos, i, flag)
    }
  }
  return out
}

function nearestBucket(m: InternalRect, buckets: GuideBucket[]): { dist: number; index: number } | null {
  let best: { dist: number; index: number } | null = null
  for (let i = 0; i < buckets.length; i++) {
    const d = Math.abs(buckets[i].left - m.x)
    if (best === null || d < best.dist) {
      best = { dist: d, index: i }
    }
  }
  return best
}

function buildGuidesFor(
  m: InternalRect,
  targets: InternalRect[],
  hits: GuideHit[],
  vertical: boolean,
  overhang: number,
  scale: number,
  out: GuideLine[],
) {
  const lines: Array<{ pos: number; top: number; bottom: number; canvas: boolean }> = []
  const push = (pos: number, t: InternalRect) => {
    const existing = lines.find((l) => l.pos === pos)
    if (existing) {
      existing.top = Math.min(existing.top, t.y)
      existing.bottom = Math.max(existing.bottom, t.y + t.h)
      existing.canvas = existing.canvas || t.isCanvas
    } else {
      lines.push({
        pos,
        top: Math.min(m.y, t.y),
        bottom: Math.max(m.y + m.h, t.y + t.h),
        canvas: t.isCanvas,
      })
    }
  }
  for (const h of hits) {
    const t = targets[h.target]
    if (!t) continue
    const l = (h.mask & ALIGN_LEFT) !== 0
    const r = (h.mask & ALIGN_RIGHT) !== 0
    if (l) push(t.x, t)
    if (r) push(t.x + t.w, t)
    if (((!l && !r) || t.isCanvas) && (h.mask & ALIGN_CENTER) !== 0) {
      push(cx(t), t)
    }
  }
  for (const line of lines) {
    out.push({
      vertical,
      pos: line.pos / scale,
      from: (line.top - overhang) / scale,
      to: (line.bottom + overhang) / scale,
      canvas: line.canvas,
      kind: 'align',
    })
  }
}

function equalSpacingGuides(
  moving: CanvasRect,
  siblings: readonly CanvasRect[],
  thresholdPage: number,
): { dx: number | null; dy: number | null; guides: GuideLine[] } {
  const guides: GuideLine[] = []
  let snapDx: number | null = null
  let snapDy: number | null = null

  // Horizontal equal-spacing: siblings overlapping vertically with moving
  const hRow = siblings
    .filter((s) => s.y < moving.y + moving.height && s.y + s.height > moving.y)
    .sort((a, b) => a.x - b.x)
  if (hRow.length >= 2) {
    // Case A: moving sits between two adjacent siblings (A [gap] M [gap] B)
    for (let i = 0; i < hRow.length - 1; i++) {
      const a = hRow[i]
      const b = hRow[i + 1]
      const leftGap = moving.x - (a.x + a.width)
      const rightGap = b.x - (moving.x + moving.width)
      if (leftGap >= 0 && rightGap >= 0 && Math.abs(leftGap - rightGap) <= thresholdPage * 2) {
        const targetGap = Math.round((leftGap + rightGap) / 2)
        const targetX = a.x + a.width + targetGap
        if (Math.abs(targetX - moving.x) <= thresholdPage) {
          snapDx = targetX - moving.x
          const midY = moving.y + moving.height / 2
          guides.push(
            { vertical: false, pos: midY, from: a.x + a.width, to: targetX, canvas: false, kind: 'spacing', gap: targetGap },
            { vertical: false, pos: midY, from: targetX + moving.width, to: b.x, canvas: false, kind: 'spacing', gap: targetGap },
          )
          break
        }
      }
    }
    // Case B: moving sits to the right of (A [gap] B [gap] M)
    if (snapDx === null) {
      for (let i = 0; i < hRow.length - 1; i++) {
        const a = hRow[i]
        const b = hRow[i + 1]
        const refGap = b.x - (a.x + a.width)
        if (refGap < 0) continue
        const targetX = b.x + b.width + refGap
        if (Math.abs(targetX - moving.x) <= thresholdPage) {
          snapDx = targetX - moving.x
          const midY = moving.y + moving.height / 2
          guides.push(
            { vertical: false, pos: midY, from: a.x + a.width, to: b.x, canvas: false, kind: 'spacing', gap: Math.round(refGap) },
            { vertical: false, pos: midY, from: b.x + b.width, to: targetX, canvas: false, kind: 'spacing', gap: Math.round(refGap) },
          )
          break
        }
      }
    }
  }

  // Vertical equal-spacing: siblings overlapping horizontally with moving
  const vCol = siblings
    .filter((s) => s.x < moving.x + moving.width && s.x + s.width > moving.x)
    .sort((a, b) => a.y - b.y)
  if (vCol.length >= 2) {
    for (let i = 0; i < vCol.length - 1; i++) {
      const a = vCol[i]
      const b = vCol[i + 1]
      const topGap = moving.y - (a.y + a.height)
      const botGap = b.y - (moving.y + moving.height)
      if (topGap >= 0 && botGap >= 0 && Math.abs(topGap - botGap) <= thresholdPage * 2) {
        const targetGap = Math.round((topGap + botGap) / 2)
        const targetY = a.y + a.height + targetGap
        if (Math.abs(targetY - moving.y) <= thresholdPage) {
          snapDy = targetY - moving.y
          const midX = moving.x + moving.width / 2
          guides.push(
            { vertical: true, pos: midX, from: a.y + a.height, to: targetY, canvas: false, kind: 'spacing', gap: targetGap },
            { vertical: true, pos: midX, from: targetY + moving.height, to: b.y, canvas: false, kind: 'spacing', gap: targetGap },
          )
          break
        }
      }
    }
  }

  return { dx: snapDx, dy: snapDy, guides }
}

/**
 * Computes Power BI Desktop smart guides (edge & centre snapping against sibling visuals and
 * the page canvas in screen-scaled space, 6 px threshold, ±6 px overhang, Alt-key pause,
 * plus equal-spacing detection for 3+ visuals). Runs in < 1 ms per pointermove frame.
 */
export function computeSmartGuides(
  movingRect: CanvasRect,
  siblingRects: readonly CanvasRect[],
  pageBounds: { width: number; height: number },
  opts: SmartGuideOptions = {},
): SmartGuideResult {
  const {
    zoom = 1,
    thresholdPx = SMART_GUIDE_SNAP_PX,
    altHeld = false,
    nudge = false,
    multiSelection = false,
    mode = 'move',
  } = opts

  if (altHeld || nudge || multiSelection) {
    return { snappedRect: { ...movingRect }, guides: [] }
  }

  const scale = Math.max(zoom, 0.1)
  const toScaled = (r: CanvasRect, isCanvas = false): InternalRect =>
    roundRect({
      x: r.x * scale,
      y: r.y * scale,
      w: r.width * scale,
      h: r.height * scale,
      isCanvas,
    })

  const targets: InternalRect[] = siblingRects.map((r) => toScaled(r, false))
  targets.push(toScaled({ x: 0, y: 0, width: pageBounds.width, height: pageBounds.height }, true))

  const m = toScaled(movingRect, false)
  const guides: GuideLine[] = []

  if (mode === 'move') {
    const all = ALIGN_LEFT | ALIGN_CENTER | ALIGN_RIGHT
    const hb = guideCandidates(m, targets, all)
    let hHitIndex: number | null = null
    const bestH = nearestBucket(m, hb)
    if (bestH && bestH.dist <= thresholdPx) {
      m.x = hb[bestH.index].left
      hHitIndex = bestH.index
    }

    const mt = swapAxes(m)
    const tt = targets.map(swapAxes)
    const vb = guideCandidates(mt, tt, all)
    let snappedV = false
    const bestV = nearestBucket(mt, vb)
    if (bestV && bestV.dist <= thresholdPx) {
      m.y = vb[bestV.index].left
      snappedV = true
      const mt2 = { ...mt, x: vb[bestV.index].left }
      buildGuidesFor(mt2, tt, vb[bestV.index].hits, false, SMART_GUIDE_OVERHANG_PX, scale, guides)
    }

    if (hHitIndex !== null) {
      buildGuidesFor(m, targets, hb[hHitIndex].hits, true, SMART_GUIDE_OVERHANG_PX, scale, guides)
    }

    const resultRect: CanvasRect = {
      x: Math.round((m.x / scale) * 10) / 10,
      y: Math.round((m.y / scale) * 10) / 10,
      width: movingRect.width,
      height: movingRect.height,
    }

    // Equal-spacing pass on axes that didn't already snap to an edge/centre.
    const spacing = equalSpacingGuides(resultRect, siblingRects, thresholdPx / scale)
    if (hHitIndex === null && spacing.dx !== null) {
      resultRect.x = Math.round((resultRect.x + spacing.dx) * 10) / 10
      guides.push(...spacing.guides.filter((g) => !g.vertical))
    }
    if (!snappedV && spacing.dy !== null) {
      resultRect.y = Math.round((resultRect.y + spacing.dy) * 10) / 10
      guides.push(...spacing.guides.filter((g) => g.vertical))
    }

    return { snappedRect: resultRect, guides }
  }

  // Resize mode: only align the edge(s) being dragged.
  let hSnapHits: GuideHit[] | null = null
  if (mode.includes('l')) {
    const hb = guideCandidates(m, targets, ALIGN_LEFT)
    const best = nearestBucket(m, hb)
    if (best && best.dist <= thresholdPx) {
      const delta = hb[best.index].left - m.x
      m.x = hb[best.index].left
      m.w = Math.max(MIN_VISUAL_SIZE * scale, m.w - delta)
      hSnapHits = hb[best.index].hits
    }
  } else if (mode.includes('r')) {
    const hb = guideCandidates(m, targets, ALIGN_RIGHT)
    const best = nearestBucket(m, hb)
    if (best && best.dist <= thresholdPx) {
      const delta = hb[best.index].left - m.x
      m.w = Math.max(MIN_VISUAL_SIZE * scale, m.w + delta)
      hSnapHits = hb[best.index].hits
    }
  }

  const tt = targets.map(swapAxes)
  if (mode.includes('t')) {
    const mt = swapAxes(m)
    const vb = guideCandidates(mt, tt, ALIGN_LEFT)
    const best = nearestBucket(mt, vb)
    if (best && best.dist <= thresholdPx) {
      const delta = vb[best.index].left - mt.x
      m.y = vb[best.index].left
      m.h = Math.max(MIN_VISUAL_SIZE * scale, m.h - delta)
      buildGuidesFor({ ...mt, x: m.y, w: m.h }, tt, vb[best.index].hits, false, SMART_GUIDE_OVERHANG_PX, scale, guides)
    }
  } else if (mode.includes('b')) {
    const mt = swapAxes(m)
    const vb = guideCandidates(mt, tt, ALIGN_RIGHT)
    const best = nearestBucket(mt, vb)
    if (best && best.dist <= thresholdPx) {
      const delta = vb[best.index].left - mt.x
      m.h = Math.max(MIN_VISUAL_SIZE * scale, m.h + delta)
      buildGuidesFor({ ...mt, w: m.h }, tt, vb[best.index].hits, false, SMART_GUIDE_OVERHANG_PX, scale, guides)
    }
  }

  if (hSnapHits) {
    buildGuidesFor(m, targets, hSnapHits, true, SMART_GUIDE_OVERHANG_PX, scale, guides)
  }

  return {
    snappedRect: {
      x: Math.round((m.x / scale) * 10) / 10,
      y: Math.round((m.y / scale) * 10) / 10,
      width: Math.max(MIN_VISUAL_SIZE, Math.round((m.w / scale) * 10) / 10),
      height: Math.max(MIN_VISUAL_SIZE, Math.round((m.h / scale) * 10) / 10),
    },
    guides,
  }
}
