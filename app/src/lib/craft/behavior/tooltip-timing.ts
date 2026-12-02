// Shared tooltip open/close timing with warm-up window for adjacent controls.

export interface TooltipTimingOptions {
  openDelayMs?: number
  closeDelayMs?: number
  warmWindowMs?: number
}

export interface TooltipController {
  scheduleOpen(show: () => void): void
  scheduleClose(hide: () => void): void
  cancel(): void
}

let lastClosedAt = 0

/** Creates a timer controller for a single Tooltip instance. */
export function createTooltipController(options: TooltipTimingOptions = {}): TooltipController {
  const openDelayMs = options.openDelayMs ?? 450
  const closeDelayMs = options.closeDelayMs ?? 80
  const warmWindowMs = options.warmWindowMs ?? 300
  let timer: ReturnType<typeof setTimeout> | null = null

  function cancel() {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }

  function scheduleOpen(show: () => void) {
    cancel()
    const warm = Date.now() - lastClosedAt < warmWindowMs
    if (warm) {
      show()
      return
    }
    timer = setTimeout(() => {
      timer = null
      show()
    }, openDelayMs)
  }

  function scheduleClose(hide: () => void) {
    cancel()
    timer = setTimeout(() => {
      timer = null
      lastClosedAt = Date.now()
      hide()
    }, closeDelayMs)
  }

  return { scheduleOpen, scheduleClose, cancel }
}
