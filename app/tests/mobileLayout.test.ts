import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  CELL_H,
  CELL_W,
  GRID_COLS,
  GRID_ROWS,
  MIN_SIZE,
  PHONE_HEIGHT,
  PHONE_VIEWPORT_HEIGHT,
  PHONE_WIDTH,
  clampMobileRect,
  dropRect,
  firstFreeSlot,
  nextZ,
  renderedPhoneHeight,
  roundLength,
  roundOrigin,
  snapMove,
  snapResize,
} from '../src/lib/mobileLayout.ts'

describe('mobileLayout helpers (Spec 04 18x180 grid)', () => {
  it('defines 18x180 grid of 18x20 cells on 324x3600 canvas', () => {
    assert.equal(PHONE_WIDTH, 324)
    assert.equal(PHONE_HEIGHT, 3600)
    assert.equal(PHONE_VIEWPORT_HEIGHT, 558)
    assert.equal(GRID_COLS, 18)
    assert.equal(GRID_ROWS, 180)
    assert.equal(CELL_W, 18)
    assert.equal(CELL_H, 20)
  })

  it('rounds origins and lengths to grid cells (grid_vectors)', () => {
    assert.equal(roundOrigin(0, CELL_W), 0)
    assert.equal(roundOrigin(9, CELL_W), 0)
    assert.equal(roundOrigin(10, CELL_W), 18)
    assert.equal(roundLength(1, CELL_W), 18)
    assert.equal(roundLength(26, CELL_W), 18)
    assert.equal(roundLength(27, CELL_W), 36)
  })

  it('clamps rectangles inside the 324x3600 mobile canvas with MIN_SIZE=15', () => {
    const clamped = clampMobileRect({
      name: 'v1',
      x: 300,
      y: -10,
      width: 200,
      height: 10,
      z: 0,
      hidden: false,
    })
    assert.equal(clamped.width, 200)
    assert.equal(clamped.x, PHONE_WIDTH - 200)
    assert.equal(clamped.y, 0)
    assert.equal(clamped.height, MIN_SIZE)
  })

  it('snaps move and resize to 18x20 grid', () => {
    const moved = snapMove({ x: 20, y: 31, width: 108, height: 120 })
    assert.deepEqual(moved, { x: 18, y: 40, width: 108, height: 120 })

    const resized = snapResize({ x: 10, y: 12, width: 95, height: 105 })
    assert.deepEqual(resized, { x: 18, y: 20, width: 90, height: 100 })
  })

  it('computes 6x6 dropRect both snapped and unsnapped', () => {
    const snapped = dropRect(54, 60, true)
    assert.equal(snapped.width, 108)
    assert.equal(snapped.height, 120)
    assert.equal(snapped.x % CELL_W, 0)
    assert.equal(snapped.y % CELL_H, 0)

    const free = dropRect(10, 10, false)
    assert.equal(free.x, 0)
    assert.equal(free.y, 0)
    assert.equal(free.width, 108)
    assert.equal(free.height, 120)
  })

  it('finds firstFreeSlot without overlapping placed visuals', () => {
    const first = firstFreeSlot([])
    assert.deepEqual(first, { x: 0, y: 0, width: 108, height: 120 })

    const second = firstFreeSlot([{ name: 'v1', ...first, z: 0, hidden: false }])
    assert.deepEqual(second, { x: 108, y: 0, width: 108, height: 120 })
  })

  it('computes renderedPhoneHeight and nextZ', () => {
    assert.equal(renderedPhoneHeight([]), PHONE_VIEWPORT_HEIGHT)
    assert.equal(
      renderedPhoneHeight([{ name: 'v1', x: 0, y: 500, width: 108, height: 120, z: 0, hidden: false }]),
      628,
    )
    assert.equal(nextZ([]), 0)
    assert.equal(
      nextZ([
        { name: 'v1', x: 0, y: 0, width: 108, height: 120, z: 0, hidden: false },
        { name: 'v2', x: 108, y: 0, width: 108, height: 120, z: 1000, hidden: false },
      ]),
      2000,
    )
  })
})
