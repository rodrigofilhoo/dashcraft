// Roving tabindex keyboard navigation for toolbars, tab strips, radio groups, and lists.

export type RovingOrientation = 'horizontal' | 'vertical' | 'both'

export interface RovingOptions {
  orientation?: RovingOrientation
  selector?: string
  wrap?: boolean
  homeEnd?: boolean
  onSelect?: (element: HTMLElement, index: number) => void
}

/** Computes the next index for a roving group. Returns `-1` when `count <= 0`. */
export function nextRovingIndex(count: number, current: number, delta: 1 | -1, wrap = true): number {
  if (count <= 0) return -1
  if (current < 0 || current >= count) return delta > 0 ? 0 : count - 1
  const next = current + delta
  if (wrap) return (next + count) % count
  return Math.max(0, Math.min(count - 1, next))
}

const DEFAULT_SELECTOR = '[role="tab"], [role="radio"], [role="option"], [role="menuitem"], button:not([disabled])'

/**
 * Svelte action that manages arrow-key roving focus across matching descendants.
 * Updates `tabindex` (`0` on the focused item, `-1` on siblings) and moves focus.
 */
export function rovingFocus(node: HTMLElement, initialOptions: RovingOptions = {}) {
  let options = initialOptions

  function getItems(): HTMLElement[] {
    const sel = options.selector ?? DEFAULT_SELECTOR
    return [...node.querySelectorAll<HTMLElement>(sel)].filter((el) => {
      if (el.hasAttribute('disabled') || el.getAttribute('aria-disabled') === 'true') return false
      return el.getClientRects().length > 0
    })
  }

  function syncTabIndex(items: HTMLElement[], activeEl: HTMLElement | null) {
    if (items.length === 0) return
    const target =
      (activeEl && items.includes(activeEl) ? activeEl : null) ??
      items.find((el) => el.getAttribute('aria-selected') === 'true' || el.getAttribute('aria-checked') === 'true') ??
      items[0]
    for (const el of items) {
      el.tabIndex = el === target ? 0 : -1
    }
  }

  syncTabIndex(getItems(), null)

  function keydown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return
    const orientation = options.orientation ?? 'horizontal'
    const wrap = options.wrap ?? true
    const homeEnd = options.homeEnd ?? true

    let delta: 1 | -1 | 'home' | 'end' | null = null
    if ((orientation === 'horizontal' || orientation === 'both') && event.key === 'ArrowRight') delta = 1
    else if ((orientation === 'horizontal' || orientation === 'both') && event.key === 'ArrowLeft') delta = -1
    else if ((orientation === 'vertical' || orientation === 'both') && event.key === 'ArrowDown') delta = 1
    else if ((orientation === 'vertical' || orientation === 'both') && event.key === 'ArrowUp') delta = -1
    else if (homeEnd && event.key === 'Home') delta = 'home'
    else if (homeEnd && event.key === 'End') delta = 'end'

    if (delta === null) return

    const items = getItems()
    if (items.length === 0) return

    const currentEl = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const currentIndex = currentEl ? items.indexOf(currentEl) : -1
    let nextIndex: number
    if (delta === 'home') nextIndex = 0
    else if (delta === 'end') nextIndex = items.length - 1
    else nextIndex = nextRovingIndex(items.length, currentIndex, delta, wrap)

    const target = items[nextIndex]
    if (!target) return

    event.preventDefault()
    syncTabIndex(items, target)
    target.focus()
    options.onSelect?.(target, nextIndex)
  }

  function focusin(event: FocusEvent) {
    const items = getItems()
    const target = event.target instanceof HTMLElement ? event.target : null
    if (target && items.includes(target)) {
      syncTabIndex(items, target)
    }
  }

  node.addEventListener('keydown', keydown)
  node.addEventListener('focusin', focusin)

  return {
    update(nextOptions: RovingOptions = {}) {
      options = nextOptions
      syncTabIndex(getItems(), document.activeElement instanceof HTMLElement ? document.activeElement : null)
    },
    destroy() {
      node.removeEventListener('keydown', keydown)
      node.removeEventListener('focusin', focusin)
    },
  }
}
