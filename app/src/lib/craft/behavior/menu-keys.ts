// Keyboard navigation for menus and submenus, ported from `src/components/shell/Menu.svelte`.

import { findTypeaheadMatch } from './typeahead'

const DEFAULT_MENU_ITEM_SELECTOR = '[role="menuitem"]:not([disabled]):not([aria-disabled="true"]), [role="menuitemcheckbox"]:not([disabled]):not([aria-disabled="true"]), [role="menuitemradio"]:not([disabled]):not([aria-disabled="true"])'

/** Returns enabled menu item elements inside `menu`. */
export function getMenuItems(menu: HTMLElement, selector = DEFAULT_MENU_ITEM_SELECTOR): HTMLElement[] {
  return [...menu.querySelectorAll<HTMLElement>(selector)].filter((el) => el.getClientRects().length > 0)
}

/** Computes next menu item index with circular wrap. */
export function nextMenuIndex(count: number, current: number, delta: 1 | -1): number {
  if (count <= 0) return -1
  if (current < 0 || current >= count) return delta > 0 ? 0 : count - 1
  return (current + delta + count) % count
}

export interface MenuKeysOptions {
  onClose: () => void
  onSubmenuOpen?: (item: HTMLElement) => void
  onSubmenuClose?: () => void
  itemSelector?: string
}

/**
 * Svelte action handling ArrowUp/ArrowDown, Home/End, ArrowLeft/ArrowRight, Escape,
 * and single-character typeahead inside a `role="menu"` container.
 */
export function menuKeys(node: HTMLElement, initialOptions: MenuKeysOptions) {
  let options = initialOptions

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      options.onClose()
      return
    }

    const items = getMenuItems(node, options.itemSelector)
    if (items.length === 0) return

    const active = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const current = active ? items.indexOf(active) : -1

    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      const next = nextMenuIndex(items.length, current, event.key === 'ArrowDown' ? 1 : -1)
      items[next]?.focus()
      return
    }

    if (event.key === 'Home') {
      event.preventDefault()
      items[0]?.focus()
      return
    }

    if (event.key === 'End') {
      event.preventDefault()
      items[items.length - 1]?.focus()
      return
    }

    if (event.key === 'ArrowRight' && active && active.getAttribute('aria-haspopup') === 'menu') {
      event.preventDefault()
      options.onSubmenuOpen?.(active)
      return
    }

    if (event.key === 'ArrowLeft' && options.onSubmenuClose) {
      event.preventDefault()
      options.onSubmenuClose()
      return
    }

    if (event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey) {
      const idx = findTypeaheadMatch(items, (el) => el.textContent ?? '', event.key, current + 1)
      if (idx >= 0) {
        event.preventDefault()
        items[idx]?.focus()
      }
    }
  }

  node.addEventListener('keydown', keydown)

  return {
    update(nextOptions: MenuKeysOptions) {
      options = nextOptions
    },
    destroy() {
      node.removeEventListener('keydown', keydown)
    },
  }
}
