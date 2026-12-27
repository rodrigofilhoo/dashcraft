// 300 ms debounced queue for model-authoring edits (matching Power BI Desktop's
// `modelChangeDebounceTime = 300 ms`), restarting the timer on each edit per key.

export const MODEL_CHANGE_DEBOUNCE_MS = 300

function isRenameKey(key: string): boolean {
  return key.startsWith('rename-') || key.startsWith('entityRename') || key.startsWith('propertyRename')
}

/**
 * Partitions a list of model change keys/items so non-rename changes run first
 * and rename operations run last, preserving relative order within each group.
 */
export function orderModelChanges<T>(items: readonly T[], isRename: (item: T) => boolean): T[] {
  const nonRenames: T[] = []
  const renames: T[] = []
  for (const item of items) {
    if (isRename(item)) renames.push(item)
    else nonRenames.push(item)
  }
  return [...nonRenames, ...renames]
}

export class ModelChangeQueue {
  private timers = new Map<string, ReturnType<typeof setTimeout>>()
  private pending = new Map<string, { fn: () => void | Promise<void>; isRename: boolean }>()
  private readonly delayMs: number

  constructor(delayMs = MODEL_CHANGE_DEBOUNCE_MS) {
    this.delayMs = delayMs
  }

  /** Schedules `fn` under `key`, restarting any pending timer for `key`. */
  schedule(key: string, fn: () => void | Promise<void>, isRename = isRenameKey(key)): void {
    const existing = this.timers.get(key)
    if (existing !== undefined) clearTimeout(existing)
    this.pending.set(key, { fn, isRename })
    const timer = setTimeout(() => {
      this.timers.delete(key)
      const entry = this.pending.get(key)
      this.pending.delete(key)
      if (entry) void entry.fn()
    }, this.delayMs)
    this.timers.set(key, timer)
  }

  /** Immediately executes any pending callback for `key` (or all keys if omitted, with renames last). */
  flush(key?: string): void {
    if (key !== undefined) {
      const existing = this.timers.get(key)
      if (existing !== undefined) clearTimeout(existing)
      this.timers.delete(key)
      const entry = this.pending.get(key)
      this.pending.delete(key)
      if (entry) void entry.fn()
      return
    }
    const ordered = orderModelChanges(Array.from(this.pending.keys()), (k) => this.pending.get(k)?.isRename ?? isRenameKey(k))
    for (const k of ordered) {
      this.flush(k)
    }
  }

  /** Cancels any pending callback for `key` (or all keys if omitted). */
  cancel(key?: string): void {
    if (key !== undefined) {
      const existing = this.timers.get(key)
      if (existing !== undefined) clearTimeout(existing)
      this.timers.delete(key)
      this.pending.delete(key)
      return
    }
    for (const timer of this.timers.values()) clearTimeout(timer)
    this.timers.clear()
    this.pending.clear()
  }

  hasPending(key?: string): boolean {
    return key !== undefined ? this.pending.has(key) : this.pending.size > 0
  }
}
