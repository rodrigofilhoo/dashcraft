// Incremental typeahead matching for menus, selects, and lists (pure TS).

export interface TypeaheadBuffer {
  push(char: string): string
  reset(): void
}

/** Creates a timed character buffer that resets after `timeoutMs` of inactivity. */
export function createTypeahead(timeoutMs = 500): TypeaheadBuffer {
  let query = ''
  let timer: ReturnType<typeof setTimeout> | null = null

  function reset() {
    query = ''
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }

  function push(char: string): string {
    if (timer !== null) clearTimeout(timer)
    query += char.toLowerCase()
    timer = setTimeout(reset, timeoutMs)
    return query
  }

  return { push, reset }
}

/**
 * Finds the first item starting with `query` (case-insensitive), searching forward from
 * `startIndex` and wrapping around. Returns `-1` when no item matches.
 */
export function findTypeaheadMatch<T>(
  items: readonly T[],
  getText: (item: T) => string,
  query: string,
  startIndex = 0,
): number {
  const needle = query.trim().toLowerCase()
  if (!needle || items.length === 0) return -1
  const count = items.length
  const start = ((startIndex % count) + count) % count
  for (let offset = 0; offset < count; offset++) {
    const idx = (start + offset) % count
    const text = getText(items[idx]).trim().toLowerCase()
    if (text.startsWith(needle)) return idx
  }
  return -1
}
