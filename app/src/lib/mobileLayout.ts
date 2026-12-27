export const PHONE_WIDTH = 324
export const PHONE_HEIGHT = 3600
export const PHONE_VIEWPORT_HEIGHT = 558
export const GRID_COLS = 18
export const GRID_ROWS = 180
export const CELL_W = Math.floor(PHONE_WIDTH / GRID_COLS) // 18
export const CELL_H = Math.floor(PHONE_HEIGHT / GRID_ROWS) // 20
export const NEW_VISUAL_CELLS: readonly [number, number] = [6, 6]
export const MIN_SIZE = 15
export const MAX_SIZE = 10000
export const DRAG_TOLERANCE = 5
export const MOBILE_GAP = 8

export interface Rect2D {
  x: number
  y: number
  width: number
  height: number
}

export interface MobileRect {
  name: string
  x: number
  y: number
  width: number
  height: number
  z: number
  tabOrder?: number | null
  hidden: boolean
}

/** Snaps a coordinate origin `v` to the nearest grid line of step `cell`. */
export function roundOrigin(v: number, cell: number): number {
  if (!Number.isFinite(v) || !Number.isFinite(cell) || cell <= 0) return 0
  return Math.floor((v + cell / 2 - 1) / cell) * cell
}

/** Snaps a length `len` to a positive multiple of `cell`. */
export function roundLength(len: number, cell: number): number {
  if (!Number.isFinite(len) || !Number.isFinite(cell) || cell <= 0) return cell > 0 ? cell : MIN_SIZE
  return Math.max(1, Math.floor((len + cell / 2) / cell)) * cell
}

/** Keeps a rectangle inside the 324x3600 phone canvas and within [MIN_SIZE, MAX_SIZE]. */
export function clampRect(r: Rect2D): Rect2D {
  const w = Number.isFinite(r.width) ? r.width : MIN_SIZE
  const h = Number.isFinite(r.height) ? r.height : MIN_SIZE
  const width = Math.max(MIN_SIZE, Math.min(Math.min(PHONE_WIDTH, MAX_SIZE), w))
  const height = Math.max(MIN_SIZE, Math.min(Math.min(PHONE_HEIGHT, MAX_SIZE), h))
  const rawX = Number.isFinite(r.x) ? r.x : 0
  const rawY = Number.isFinite(r.y) ? r.y : 0
  const x = Math.max(0, Math.min(PHONE_WIDTH - width, rawX))
  const y = Math.max(0, Math.min(PHONE_HEIGHT - height, rawY))
  return { x, y, width, height }
}

export function clampMobileRect(r: MobileRect): MobileRect {
  const clamped = clampRect(r)
  return {
    name: r.name,
    x: clamped.x,
    y: clamped.y,
    width: clamped.width,
    height: clamped.height,
    z: Number.isFinite(r.z) ? r.z : 0,
    tabOrder: r.tabOrder ?? null,
    hidden: Boolean(r.hidden),
  }
}

/** Snaps a moved rectangle to the nearest grid slot of its own size. */
export function snapMove(r: Rect2D): Rect2D {
  const spanC = Math.ceil(r.width / CELL_W)
  const spanR = Math.ceil(r.height / CELL_H)
  const maxC = Math.max(0, GRID_COLS - spanC)
  const maxR = Math.max(0, GRID_ROWS - spanR)
  const c = Math.max(0, Math.min(maxC, Math.round(r.x / CELL_W)))
  const rr = Math.max(0, Math.min(maxR, Math.round(r.y / CELL_H)))
  return { x: c * CELL_W, y: rr * CELL_H, width: r.width, height: r.height }
}

/** Snaps a resized rectangle: origin and size rounded to grid cells. */
export function snapResize(r: Rect2D): Rect2D {
  return clampRect({
    x: roundOrigin(r.x, CELL_W),
    y: roundOrigin(r.y, CELL_H),
    width: roundLength(r.width, CELL_W),
    height: roundLength(r.height, CELL_H),
  })
}

function rectContains(r: Rect2D, px: number, py: number): boolean {
  return px >= r.x && px <= r.x + r.width && py >= r.y && py <= r.y + r.height
}

function rectsOverlap(a: Rect2D, b: Rect2D): boolean {
  return a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

/** Computes where a visual dropped from the tray at `(px, py)` lands. */
export function dropRect(px: number, py: number, snap: boolean): Rect2D {
  let [a, o] = NEW_VISUAL_CELLS
  while (true) {
    const w = a * CELL_W
    const h = o * CELL_H
    const n: Rect2D = { x: px - w / 2, y: py - h / 2, width: w, height: h }
    if (!snap) {
      return clampRect(n)
    }
    let best: { dist: number; rect: Rect2D } | null = null
    for (let row = 0; row <= GRID_ROWS - o; row++) {
      for (let col = 0; col <= GRID_COLS - a; col++) {
        const s: Rect2D = { x: col * CELL_W, y: row * CELL_H, width: w, height: h }
        if (!rectContains(s, px, py)) continue
        const dx = s.x + w / 2 - (n.x + w / 2)
        const dy = s.y + h / 2 - (n.y + h / 2)
        const dist = Math.hypot(dx, dy)
        if (!best || dist < best.dist) {
          best = { dist, rect: s }
        }
      }
    }
    if (best) return best.rect
    if (a <= 1 || o <= 1) return clampRect(n)
    a -= 1
    o -= 1
  }
}

/** Finds the first free 6x6 cell slot in row-major order, or places below the bottommost visual. */
export function firstFreeSlot(placed: readonly MobileRect[]): Rect2D {
  const [cols, rows] = NEW_VISUAL_CELLS
  const w = cols * CELL_W
  const h = rows * CELL_H
  const active = placed.filter((r) => !r.hidden)
  for (let row = 0; row <= GRID_ROWS - rows; row++) {
    for (let col = 0; col <= GRID_COLS - cols; col++) {
      const candidate: Rect2D = { x: col * CELL_W, y: row * CELL_H, width: w, height: h }
      if (!active.some((r) => rectsOverlap(candidate, r))) {
        return candidate
      }
    }
  }
  const bottom = active.reduce((acc, r) => Math.max(acc, r.y + r.height), 0)
  return clampRect({ x: 0, y: bottom + MOBILE_GAP, width: w, height: h })
}

/** Dynamic rendered phone canvas height: `min(3600, max(558, ceil(bottom + 8)))`. */
export function renderedPhoneHeight(placed: readonly MobileRect[]): number {
  let maxBottom = 0
  for (const r of placed) {
    if (!r.hidden) {
      maxBottom = Math.max(maxBottom, r.y + r.height)
    }
  }
  return Math.min(PHONE_HEIGHT, Math.max(PHONE_VIEWPORT_HEIGHT, Math.ceil(maxBottom + MOBILE_GAP)))
}

/** Next `z` layer index for a newly placed visual on the phone canvas. */
export function nextZ(placed: readonly MobileRect[]): number {
  if (placed.length === 0) return 0
  let maxZ = placed[0].z
  for (const r of placed) {
    if (Number.isFinite(r.z) && r.z > maxZ) {
      maxZ = r.z
    }
  }
  return maxZ + 1000
}
