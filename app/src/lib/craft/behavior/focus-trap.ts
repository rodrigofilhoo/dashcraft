// Focus trap & wrapping utilities for modal dialogs and drawers (pure TS, no CSS).
// Preserves the exact tab-wrapping and opener-chain behavior of `src/lib/focus.ts` and `src/lib/modal.ts`.

import { wrapFocus } from './focus-wrap'
export { wrapFocus }

const TABBABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  'summary',
  '[tabindex]:not([tabindex="-1"])',
].join(', ')

/** Returns visible, non-inert tabbable elements inside `container`. */
export function getTabbable(container: HTMLElement): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(TABBABLE_SELECTOR)].filter(
    (el) => el.getClientRects().length > 0 && !el.closest('[inert]'),
  )
}

/** Per open modal, where focus returns: its opener, then openers of modals it replaced. */
const returnTo = new WeakMap<HTMLElement, HTMLElement[]>()
/** Opener chain of a modal closing during the current update, for a modal that replaces it. */
let closingChain: HTMLElement[] | null = null

export interface FocusTrapOptions {
  enabled?: boolean
  initialFocus?: HTMLElement | null
}

/**
 * Svelte action for an element with `role="dialog"`, `aria-modal="true"`, and `tabindex="-1"`.
 * Moves focus inside on mount, traps Tab/Shift+Tab, and restores focus on destroy.
 */
export function focusTrap(node: HTMLElement, initialOptions: FocusTrapOptions = {}) {
  let options = initialOptions
  const active = document.activeElement
  const opener = active instanceof HTMLElement && active !== document.body ? active : null
  const outer = opener?.closest<HTMLElement>('[aria-modal="true"]')
  const chain = [...(opener ? [opener] : []), ...((outer && returnTo.get(outer)) ?? closingChain ?? [])]
  returnTo.set(node, chain)

  function moveInitialFocus() {
    if (options.enabled === false) return
    if (options.initialFocus && node.contains(options.initialFocus)) {
      options.initialFocus.focus()
      return
    }
    if (!node.contains(document.activeElement)) {
      node.focus()
    }
  }

  moveInitialFocus()

  function keydown(event: KeyboardEvent) {
    if (options.enabled === false) return
    if (event.key !== 'Tab' || event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return
    const items = getTabbable(node)
    const current = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const next = wrapFocus(items, current, event.shiftKey)
    if (next || items.length === 0) event.preventDefault()
    next?.focus()
  }

  node.addEventListener('keydown', keydown)

  return {
    update(nextOptions: FocusTrapOptions = {}) {
      options = nextOptions
    },
    destroy() {
      node.removeEventListener('keydown', keydown)
      closingChain = chain
      queueMicrotask(() => {
        closingChain = null
        const now = document.activeElement
        if (now && now !== document.body) return
        chain.find((el) => el.isConnected)?.focus()
      })
    },
  }
}
