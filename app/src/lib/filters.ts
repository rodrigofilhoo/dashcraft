import type { FilterDto } from './bindings.ts'

export type FilterTypeKey = 'categorical' | 'advanced' | 'topN' | 'relativeDate' | 'relativeTime'

export type FilterFieldDataKind = 'text' | 'number' | 'date'

export interface FilterTypeOption {
  value: FilterTypeKey
  label: string
}

export const FILTER_TYPE_OPTIONS: readonly FilterTypeOption[] = [
  { value: 'categorical', label: 'Basic filtering' },
  { value: 'advanced', label: 'Advanced filtering' },
  { value: 'topN', label: 'Top N' },
  { value: 'relativeDate', label: 'Relative date' },
  { value: 'relativeTime', label: 'Relative time' },
]

export const SORT_ORDER_OPTIONS = [
  { value: 'ascending', label: 'Ascending' },
  { value: 'descending', label: 'Descending' },
  { value: 'custom', label: 'Custom' },
] as const

export interface AdvancedOperatorOption {
  value: string
  label: string
  needsValue: boolean
  kinds: readonly FilterFieldDataKind[]
}

export const ADVANCED_OPERATORS: readonly AdvancedOperatorOption[] = [
  { value: 'contains', label: 'contains', needsValue: true, kinds: ['text'] },
  { value: 'doesNotContain', label: 'does not contain', needsValue: true, kinds: ['text'] },
  { value: 'startsWith', label: 'starts with', needsValue: true, kinds: ['text'] },
  { value: 'doesNotStartWith', label: 'does not start with', needsValue: true, kinds: ['text'] },
  { value: 'is', label: 'is', needsValue: true, kinds: ['text', 'number', 'date'] },
  { value: 'isNot', label: 'is not', needsValue: true, kinds: ['text', 'number', 'date'] },
  { value: 'lessThan', label: 'is less than', needsValue: true, kinds: ['number', 'date'] },
  { value: 'lessThanOrEqual', label: 'is less than or equal to', needsValue: true, kinds: ['number', 'date'] },
  { value: 'greaterThan', label: 'is greater than', needsValue: true, kinds: ['number', 'date'] },
  { value: 'greaterThanOrEqual', label: 'is greater than or equal to', needsValue: true, kinds: ['number', 'date'] },
  { value: 'isBlank', label: 'is blank', needsValue: false, kinds: ['text', 'number', 'date'] },
  { value: 'isNotBlank', label: 'is not blank', needsValue: false, kinds: ['text', 'number', 'date'] },
  { value: 'isEmptyString', label: 'is empty', needsValue: false, kinds: ['text'] },
  { value: 'isNotEmptyString', label: 'is not empty', needsValue: false, kinds: ['text'] },
]

export function operatorsForKind(kind: FilterFieldDataKind): AdvancedOperatorOption[] {
  return ADVANCED_OPERATORS.filter((op) => op.kinds.includes(kind))
}

export function operatorNeedsValue(op: string): boolean {
  return ADVANCED_OPERATORS.find((o) => o.value === op)?.needsValue ?? true
}

export function inferDataKind(dataType?: string | null): FilterFieldDataKind {
  const dt = (dataType ?? '').toLowerCase()
  if (dt.includes('date') || dt.includes('time')) return 'date'
  if (dt === 'int64' || dt === 'double' || dt === 'decimal' || dt === 'number' || dt === 'currency') {
    return 'number'
  }
  return 'text'
}

export const RELATIVE_QUALIFIERS = [
  { value: 'last', label: 'is in the last' },
  { value: 'this', label: 'is in this' },
  { value: 'next', label: 'is in the next' },
] as const

export const RELATIVE_DATE_UNITS = [
  { value: 'day', label: 'Days' },
  { value: 'week', label: 'Weeks' },
  { value: 'calendarWeek', label: 'Weeks (Calendar)' },
  { value: 'month', label: 'Months' },
  { value: 'calendarMonth', label: 'Months (Calendar)' },
  { value: 'year', label: 'Years' },
  { value: 'calendarYear', label: 'Years (Calendar)' },
] as const

export const RELATIVE_TIME_UNITS = [
  { value: 'minute', label: 'Minutes' },
  { value: 'hour', label: 'Hours' },
] as const

/** Matches `mechanics_spec02::duration_max`: 100 for months/years, 1000 otherwise. */
export function durationMax(unit: string): number {
  if (unit === 'month' || unit === 'calendarMonth' || unit === 'year' || unit === 'calendarYear') {
    return 100
  }
  return 1000
}

export function clampDuration(unit: string, count: number): number {
  const max = durationMax(unit)
  const n = Math.floor(Number.isFinite(count) ? count : 1)
  return Math.max(1, Math.min(max, n))
}

function fmtUtcDay(d: Date): string {
  const y = d.getUTCFullYear()
  const m = String(d.getUTCMonth() + 1).padStart(2, '0')
  const day = String(d.getUTCDate()).padStart(2, '0')
  return `${y}-${m}-${day}`
}

function fmtUtcMinute(d: Date): string {
  const hh = String(d.getUTCHours()).padStart(2, '0')
  const mm = String(d.getUTCMinutes()).padStart(2, '0')
  return `${fmtUtcDay(d)} ${hh}:${mm} UTC`
}

/** Computes a deterministic UTC interval preview matching Power BI relative date/time rules. */
export function relativeRangePreview(
  qualifier: string,
  count: number,
  unit: string,
  includeToday: boolean,
  now: Date = new Date(),
): string {
  const n = clampDuration(unit, count)
  const todayStart = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()))

  if (unit === 'minute' || unit === 'hour') {
    const msPerUnit = unit === 'minute' ? 60_000 : 3_600_000
    if (qualifier === 'this') {
      const start = new Date(now.getTime() - msPerUnit)
      return `${fmtUtcMinute(start)} – ${fmtUtcMinute(now)}`
    }
    if (qualifier === 'next') {
      const end = new Date(now.getTime() + n * msPerUnit)
      return `${fmtUtcMinute(now)} – ${fmtUtcMinute(end)}`
    }
    const start = new Date(now.getTime() - n * msPerUnit)
    return `${fmtUtcMinute(start)} – ${fmtUtcMinute(now)}`
  }

  if (unit === 'day') {
    if (qualifier === 'this') return `${fmtUtcDay(todayStart)} – ${fmtUtcDay(todayStart)}`
    if (qualifier === 'last') {
      const endOffset = includeToday ? 0 : -1
      const startOffset = includeToday ? -(n - 1) : -n
      const s = new Date(todayStart.getTime() + startOffset * 86_400_000)
      const e = new Date(todayStart.getTime() + endOffset * 86_400_000)
      return `${fmtUtcDay(s)} – ${fmtUtcDay(e)}`
    }
    const startOffset = includeToday ? 0 : 1
    const endOffset = includeToday ? n - 1 : n
    const s = new Date(todayStart.getTime() + startOffset * 86_400_000)
    const e = new Date(todayStart.getTime() + endOffset * 86_400_000)
    return `${fmtUtcDay(s)} – ${fmtUtcDay(e)}`
  }

  if (unit === 'calendarWeek') {
    const dow = todayStart.getUTCDay() // 0 = Sunday
    const thisSun = new Date(todayStart.getTime() - dow * 86_400_000)
    if (qualifier === 'this') {
      const end = new Date(thisSun.getTime() + 6 * 86_400_000)
      return `${fmtUtcDay(thisSun)} – ${fmtUtcDay(end)}`
    }
    if (qualifier === 'last') {
      const s = new Date(thisSun.getTime() - n * 7 * 86_400_000)
      const e = new Date(thisSun.getTime() - 86_400_000)
      return `${fmtUtcDay(s)} – ${fmtUtcDay(e)}`
    }
    const s = new Date(thisSun.getTime() + 7 * 86_400_000)
    const e = new Date(thisSun.getTime() + (n + 1) * 7 * 86_400_000 - 86_400_000)
    return `${fmtUtcDay(s)} – ${fmtUtcDay(e)}`
  }

  return `${qualifier} ${n} ${unit}${includeToday ? ' (incl. today)' : ''}`
}

/** Splits pasted text into up to 2,000 trimmed, non-empty unique values (`EX-FLT-013`). */
export function parsePastedValues(text: string, max = 2000): string[] {
  const seen = new Set<string>()
  const out: string[] = []
  for (const raw of text.split(/\r?\n/)) {
    const v = raw.trim()
    if (!v || seen.has(v)) continue
    seen.add(v)
    out.push(v)
    if (out.length >= max) break
  }
  return out
}

export function normalizeFilterType(raw: string): FilterTypeKey {
  switch (raw) {
    case 'Advanced':
    case 'advanced':
      return 'advanced'
    case 'TopN':
    case 'VisualTopN':
    case 'topN':
      return 'topN'
    case 'RelativeDate':
    case 'relativeDate':
      return 'relativeDate'
    case 'RelativeTime':
    case 'relativeTime':
      return 'relativeTime'
    default:
      return 'categorical'
  }
}

/** `T[C] IN {"a", "b"}` → `is a or b`; `NOT IN` → `is not …`; else the condition. */
export function friendlyFilterSummary(f: FilterDto): string {
  if (f.isInvertedSelectionMode && f.config?.values.length === 0) return 'is (All)'
  const m = /^.+?\s(NOT IN|IN)\s\{(.*)\}$/s.exec(f.summary)
  if (!m) return f.summary || `${f.filterType} filter`
  const values = m[2]
    .split(/,\s*(?=(?:[^"]*"[^"]*")*[^"]*$)/)
    .map((v) => v.trim().replace(/^"(.*)"$/, '$1'))
    .filter((v) => v !== '')
  if (values.length === 0) return 'is (All)'
  const list =
    values.length > 3
      ? `${values.slice(0, 3).join(', ')} and ${values.length - 3} more`
      : values.join(values.length === 2 ? ' or ' : ', ')
  return `${m[1] === 'IN' ? 'is' : 'is not'} ${list}`
}
