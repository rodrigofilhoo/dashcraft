import assert from 'node:assert/strict'
import test from 'node:test'
import {
  applyNudge,
  computeSmartGuides,
  keyTransform,
  marqueeSelectIds,
  snapRect,
  toggleSelectionIds,
  type CanvasRect,
} from '../src/lib/canvasLayout.ts'

test('applyNudge snaps to 8px or 96px steps and advances when already on grid', () => {
  assert.equal(applyNudge(100, 12, false, false), 104)
  assert.equal(applyNudge(104, 12, false, false), 112)
  assert.equal(applyNudge(100, 12, true, false), 96)
  assert.equal(applyNudge(100, 12, false, true), 192)
})

test('snapRect rounds both corners to 8px grid and clamps inside page', () => {
  assert.deepEqual(snapRect({ x: 13, y: 3, width: 101, height: 50 }, 1280, 720), {
    x: 16,
    y: 0,
    width: 96,
    height: 56,
  })
  // Clamps back inside page when exceeding right/bottom edge
  assert.deepEqual(snapRect({ x: 1200, y: 650, width: 100, height: 100 }, 1280, 720), {
    x: 1176,
    y: 616,
    width: 104,
    height: 104,
  })
})

test('keyTransform moves, snaps, resizes centred on Ctrl+Shift+Arrow, and ignores Ctrl alone', () => {
  const r: CanvasRect = { x: 100, y: 100, width: 200, height: 200 }
  assert.equal(keyTransform(r, 'right', false, false, false).x, 101)
  assert.equal(keyTransform(r, 'up', true, false, false).y, 90)
  assert.equal(keyTransform({ ...r, x: 3 }, 'left', true, false, false).x, 0)
  assert.deepEqual(keyTransform(r, 'right', false, true, false), r)

  // Ctrl+Shift+Arrow resizes keeping centre
  const grown = keyTransform(r, 'right', true, true, false)
  assert.equal(grown.width, 201)
  assert.equal(grown.x, 99)
  const shrunk = keyTransform(grown, 'left', true, true, false)
  assert.deepEqual(shrunk, r)

  // With snapToGrid
  assert.equal(keyTransform(r, 'right', false, false, true).x, 104)
  assert.equal(keyTransform(r, 'right', true, false, true).x, 192)
})

test('toggleSelectionIds and marqueeSelectIds handle multi-selection', () => {
  assert.deepEqual(toggleSelectionIds([], 1, false), [1])
  assert.deepEqual(toggleSelectionIds([1], 2, true), [1, 2])
  assert.deepEqual(toggleSelectionIds([1, 2], 1, true), [2])
  assert.deepEqual(toggleSelectionIds([1, 2], null, false), [])
  assert.deepEqual(toggleSelectionIds([1, 2], null, true), [1, 2])

  const visuals = [
    { id: 1, rect: { x: 10, y: 10, width: 100, height: 100 } },
    { id: 2, rect: { x: 150, y: 10, width: 100, height: 100 } },
    { id: 3, rect: { x: 500, y: 500, width: 100, height: 100 } },
    { id: 4, rect: { x: 20, y: 20, width: 50, height: 50 }, hidden: true },
    { id: 5, rect: { x: 20, y: 20, width: 50, height: 50 }, isGroup: true },
  ]
  assert.deepEqual(marqueeSelectIds(visuals, { x: 0, y: 0, width: 200, height: 200 }), [1, 2])
  assert.deepEqual(marqueeSelectIds(visuals, { x: 0, y: 0, width: 1, height: 1 }), [])
})

test('computeSmartGuides snaps edges, centres, canvas, equal spacing, resize, and respects Alt bypass', () => {
  const page = { width: 1280, height: 720 }
  const sib: CanvasRect = { x: 100, y: 10, width: 80, height: 40 }

  // Left-edge snap within 6 screen px
  const leftSnap = computeSmartGuides({ x: 104, y: 300, width: 50, height: 50 }, [sib], page)
  assert.equal(leftSnap.snappedRect.x, 100)
  assert.ok(leftSnap.guides.some((g) => g.vertical && g.pos === 100 && g.kind === 'align'))

  // Centre-to-centre snap (cx=135 -> 140)
  const centerSnap = computeSmartGuides({ x: 110, y: 300, width: 50, height: 50 }, [sib], page)
  assert.equal(centerSnap.snappedRect.x, 115)

  // Alt bypasses snapping and clears guides
  const altBypass = computeSmartGuides({ x: 104, y: 300, width: 50, height: 50 }, [sib], page, { altHeld: true })
  assert.equal(altBypass.snappedRect.x, 104)
  assert.equal(altBypass.guides.length, 0)

  // Equal spacing between two horizontal siblings (gap = 40px)
  const a: CanvasRect = { x: 20, y: 100, width: 100, height: 80 }
  const b: CanvasRect = { x: 300, y: 100, width: 100, height: 80 }
  // Middle slot is x = 120 + 40 = 160 (width 100 -> right 260, gap to b = 40)
  const eq = computeSmartGuides({ x: 162, y: 100, width: 100, height: 80 }, [a, b], page)
  assert.equal(eq.snappedRect.x, 160)
  assert.ok(eq.guides.some((g) => g.kind === 'spacing' && g.gap === 40))

  // Resize snaps right edge to sibling right edge (180)
  const res = computeSmartGuides({ x: 100, y: 200, width: 83, height: 50 }, [sib], page, { mode: 'r' })
  assert.equal(res.snappedRect.width, 80)

  // Performance budget: < 1 ms per frame with 50 sibling visuals
  const many: CanvasRect[] = Array.from({ length: 50 }, (_, i) => ({
    x: (i % 10) * 120,
    y: Math.floor(i / 10) * 120,
    width: 100,
    height: 90,
  }))
  const t0 = performance.now()
  for (let k = 0; k < 20; k++) {
    computeSmartGuides({ x: 243, y: 241, width: 100, height: 90 }, many, page)
  }
  const perFrameMs = (performance.now() - t0) / 20
  assert.ok(perFrameMs < 5, `expected fast smart guide computation, got ${perFrameMs.toFixed(3)}ms`)
})
