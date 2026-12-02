// Light-dismiss behavior for popovers, menus, and dropdowns (Escape + outside click).

export type DismissReason = 'escape' | 'outside'

export interface DismissOptions {
  enabled?: boolean
  onDismiss: (reason: DismissReason) => void
  ignoreOutside?: (target: EventTarget | null) => boolean
}

/**
 * Svelte action that invokes `onDismiss` on Escape key or pointer press outside `node`.
 * Registers the outside listener asynchronously so the click that opened the layer does not close it.
 */
export function dismissable(node: HTMLElement, initialOptions: DismissOptions) {
  let options = initialOptions
  let outsideAttached = false

  function onPointerDown(event: MouseEvent) {
    if (options.enabled === false) return
    const target = event.target
    if (target instanceof Node && node.contains(target)) return
    if (options.ignoreOutside?.(target)) return
    options.onDismiss('outside')
  }

  function onKeyDown(event: KeyboardEvent) {
    if (options.enabled === false) return
    if (event.key !== 'Escape') return
    event.stopPropagation()
    options.onDismiss('escape')
  }

  const timer = setTimeout(() => {
    window.addEventListener('mousedown', onPointerDown, true)
    outsideAttached = true
  }, 0)
  window.addEventListener('keydown', onKeyDown, true)

  return {
    update(nextOptions: DismissOptions) {
      options = nextOptions
    },
    destroy() {
      clearTimeout(timer)
      if (outsideAttached) {
        window.removeEventListener('mousedown', onPointerDown, true)
      }
      window.removeEventListener('keydown', onKeyDown, true)
    },
  }
}
