// 300 ms debounced queue for model-authoring edits (matching Power BI Desktop's
// `modelChangeDebounceTime = 300 ms`), restarting the timer on each edit per key.

export const MODEL_CHANGE_DEBOUNCE_MS = 300

export class ModelChangeQueue {
  private timers = new Map<string, ReturnType<typeof setTimeout>>()
  private pending = new Map<string, () => void | Promise<void>>()
  private readonly delayMs: number

  constructor(delayMs = MODEL_CHANGE_DEBOUNCE_MS) {
    this.delayMs = delayMs
  }

  /** Schedules `fn` under `key`, restarting any pending timer for `key`. */
  schedule(key: string, fn: () => void | Promise<void>): void {
    const existing = this.timers.get(key)
    if (existing !== undefined) clearTimeout(existing)
    this.pending.set(key, fn)
    const timer = setTimeout(() => {
      this.timers.delete(key)
      const task = this.pending.get(key)
      this.pending.delete(key)
      if (task) void task()
    }, this.delayMs)
    this.timers.set(key, timer)
  }

  /** Immediately executes any pending callback for `key` (or all keys if omitted). */
  flush(key?: string): void {
    if (key !== undefined) {
      const existing = this.timers.get(key)
      if (existing !== undefined) clearTimeout(existing)
      this.timers.delete(key)
      const task = this.pending.get(key)
      this.pending.delete(key)
      if (task) void task()
      return
    }
    for (const k of Array.from(this.pending.keys())) {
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
