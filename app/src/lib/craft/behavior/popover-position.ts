// Pure viewport-aware positioning for popovers, menus, selects, and tooltips.

export type PopoverPlacement =
  | 'bottom'
  | 'bottom-start'
  | 'bottom-end'
  | 'top'
  | 'top-start'
  | 'top-end'
  | 'right'
  | 'right-start'
  | 'left'
  | 'left-start'

export interface AnchorPoint {
  x: number
  y: number
  width?: number
  height?: number
}

export type PopoverAnchor = DOMRect | AnchorPoint

export interface ComputePopoverInput {
  anchor: PopoverAnchor
  floating: { width: number; height: number }
  viewport: { width: number; height: number }
  placement?: PopoverPlacement
  offset?: number
  margin?: number
  matchWidth?: boolean
}

export interface PopoverPositionResult {
  left: number
  top: number
  placement: PopoverPlacement
  minWidth?: number
}

function toRect(anchor: PopoverAnchor): { left: number; top: number; right: number; bottom: number; width: number; height: number } {
  if ('left' in anchor) {
    return {
      left: anchor.left,
      top: anchor.top,
      right: anchor.right,
      bottom: anchor.bottom,
      width: anchor.width,
      height: anchor.height,
    }
  }
  const w = anchor.width ?? 0
  const h = anchor.height ?? 0
  return {
    left: anchor.x,
    top: anchor.y,
    right: anchor.x + w,
    bottom: anchor.y + h,
    width: w,
    height: h,
  }
}

/**
 * Computes `{ left, top }` for a floating surface anchored to either a DOMRect or an `{ x, y }` point,
 * flipping along the primary axis if needed and clamping within `[margin, viewport - size - margin]`.
 */
export function computePopoverPosition(input: ComputePopoverInput): PopoverPositionResult {
  const rect = toRect(input.anchor)
  const { width: fw, height: fh } = input.floating
  const { width: vw, height: vh } = input.viewport
  const offset = input.offset ?? 4
  const margin = input.margin ?? 4
  let placement: PopoverPlacement = input.placement ?? 'bottom-start'

  const fitsBottom = rect.bottom + offset + fh <= vh - margin
  const fitsTop = rect.top - offset - fh >= margin
  const fitsRight = rect.right + offset + fw <= vw - margin
  const fitsLeft = rect.left - offset - fw >= margin

  if (placement === 'bottom' && !fitsBottom && fitsTop) placement = 'top'
  else if (placement === 'bottom-start' && !fitsBottom && fitsTop) placement = 'top-start'
  else if (placement === 'bottom-end' && !fitsBottom && fitsTop) placement = 'top-end'
  else if (placement === 'top' && !fitsTop && fitsBottom) placement = 'bottom'
  else if (placement === 'top-start' && !fitsTop && fitsBottom) placement = 'bottom-start'
  else if (placement === 'top-end' && !fitsTop && fitsBottom) placement = 'bottom-end'
  else if (placement === 'right' && !fitsRight && fitsLeft) placement = 'left'
  else if (placement === 'right-start' && !fitsRight && fitsLeft) placement = 'left-start'
  else if (placement === 'left' && !fitsLeft && fitsRight) placement = 'right'
  else if (placement === 'left-start' && !fitsLeft && fitsRight) placement = 'right-start'

  let rawLeft = rect.left
  let rawTop = rect.bottom + offset

  switch (placement) {
    case 'bottom':
      rawLeft = rect.left + (rect.width - fw) / 2
      rawTop = rect.bottom + offset
      break
    case 'bottom-start':
      rawLeft = rect.left
      rawTop = rect.bottom + offset
      break
    case 'bottom-end':
      rawLeft = rect.right - fw
      rawTop = rect.bottom + offset
      break
    case 'top':
      rawLeft = rect.left + (rect.width - fw) / 2
      rawTop = rect.top - offset - fh
      break
    case 'top-start':
      rawLeft = rect.left
      rawTop = rect.top - offset - fh
      break
    case 'top-end':
      rawLeft = rect.right - fw
      rawTop = rect.top - offset - fh
      break
    case 'right':
      rawLeft = rect.right + offset
      rawTop = rect.top + (rect.height - fh) / 2
      break
    case 'right-start':
      rawLeft = rect.right + offset
      rawTop = rect.top
      break
    case 'left':
      rawLeft = rect.left - offset - fw
      rawTop = rect.top + (rect.height - fh) / 2
      break
    case 'left-start':
      rawLeft = rect.left - offset - fw
      rawTop = rect.top
      break
  }

  const maxLeft = Math.max(margin, vw - fw - margin)
  const maxTop = Math.max(margin, vh - fh - margin)
  const left = Math.max(margin, Math.min(rawLeft, maxLeft))
  const top = Math.max(margin, Math.min(rawTop, maxTop))

  return {
    left,
    top,
    placement,
    ...(input.matchWidth && rect.width > 0 ? { minWidth: rect.width } : {}),
  }
}
