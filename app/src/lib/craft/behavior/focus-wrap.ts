// Pure tab-wrapping rule for focus traps (shared between DOM focusTrap and Node unit tests).

/**
 * Computes where Tab (or Shift+Tab when `back` is true) should move from `from`.
 * Returns `null` when the browser's own focus traversal stays inside `items`.
 */
export function wrapFocus<T>(items: readonly T[], from: T | null, back: boolean): T | null {
  const first = items[0] ?? null
  const last = items[items.length - 1] ?? null
  const i = from === null ? -1 : items.indexOf(from)
  if (i < 0) return back ? last : first
  if (back && i === 0) return last
  if (!back && i === items.length - 1) return first
  return null
}
