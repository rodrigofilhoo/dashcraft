import assert from 'node:assert/strict'
import test from 'node:test'
import {
  clampDuration,
  durationMax,
  friendlyFilterSummary,
  inferDataKind,
  normalizeFilterType,
  operatorsForKind,
  parsePastedValues,
  relativeRangePreview,
} from '../src/lib/filters.ts'
import type { FilterDto } from '../src/lib/bindings.ts'

test('durationMax and clampDuration enforce 1000 vs 100 limits', () => {
  assert.equal(durationMax('day'), 1000)
  assert.equal(durationMax('week'), 1000)
  assert.equal(durationMax('calendarWeek'), 1000)
  assert.equal(durationMax('minute'), 1000)
  assert.equal(durationMax('hour'), 1000)
  assert.equal(durationMax('month'), 100)
  assert.equal(durationMax('calendarMonth'), 100)
  assert.equal(durationMax('year'), 100)
  assert.equal(durationMax('calendarYear'), 100)

  assert.equal(clampDuration('day', 0), 1)
  assert.equal(clampDuration('day', 1500), 1000)
  assert.equal(clampDuration('month', 250), 100)
  assert.equal(clampDuration('year', 42.9), 42)
})

test('operatorsForKind filters operators by column data kind', () => {
  const textOps = operatorsForKind('text').map((o) => o.value)
  assert.ok(textOps.includes('contains'))
  assert.ok(textOps.includes('isEmptyString'))
  assert.ok(!textOps.includes('lessThan'))

  const numOps = operatorsForKind('number').map((o) => o.value)
  assert.ok(numOps.includes('lessThan'))
  assert.ok(!numOps.includes('contains'))

  assert.equal(inferDataKind('DateTime'), 'date')
  assert.equal(inferDataKind('Int64'), 'number')
  assert.equal(inferDataKind('String'), 'text')
})

test('parsePastedValues deduplicates and caps at 2000 lines', () => {
  const lines = Array.from({ length: 2100 }, (_, i) => `val-${i}`)
  lines.splice(5, 0, 'val-0', '   ', '\t')
  const parsed = parsePastedValues(lines.join('\n'))
  assert.equal(parsed.length, 2000)
  assert.equal(parsed[0], 'val-0')
  assert.equal(parsed[1999], 'val-1999')
})

test('relativeRangePreview computes deterministic UTC day and calendarWeek ranges', () => {
  const now = new Date('2026-03-11T12:00:00Z') // Wednesday
  assert.equal(relativeRangePreview('last', 3, 'day', false, now), '2026-03-08 – 2026-03-10')
  assert.equal(relativeRangePreview('last', 3, 'day', true, now), '2026-03-09 – 2026-03-11')
  assert.equal(relativeRangePreview('this', 1, 'calendarWeek', false, now), '2026-03-08 – 2026-03-14')
})

test('normalizeFilterType and friendlyFilterSummary handle all filter kinds', () => {
  assert.equal(normalizeFilterType('VisualTopN'), 'topN')
  assert.equal(normalizeFilterType('RelativeDate'), 'relativeDate')
  assert.equal(normalizeFilterType('RelativeTime'), 'relativeTime')
  assert.equal(normalizeFilterType('Advanced'), 'advanced')
  assert.equal(normalizeFilterType('Categorical'), 'categorical')

  const f: FilterDto = {
    id: 1,
    name: 'f1',
    scope: 'page',
    displayName: null,
    field: 'Stores[Channel]',
    table: 'Stores',
    fieldName: 'Channel',
    fieldKind: 'column',
    filterType: 'Categorical',
    summary: 'Stores[Channel] IN {"Retail", "Online"}',
    hidden: false,
    locked: false,
    ordinal: 0,
    requireSingleSelect: false,
    isInvertedSelectionMode: false,
    config: null,
  }
  assert.equal(friendlyFilterSummary(f), 'is Retail or Online')
})
