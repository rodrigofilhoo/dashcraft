<script lang="ts">
  import type { Snippet } from 'svelte'
  import { computePopoverPosition, type AnchorPoint, type PopoverPlacement } from '../behavior/popover-position'
  import { dismissable, type DismissReason } from '../behavior/dismiss'

  let {
    open = true,
    anchor,
    placement = 'bottom-start',
    offset = 4,
    matchWidth = false,
    zLayer = 'popup',
    pad = 'menu',
    role,
    ariaLabel,
    id,
    closeOnDismiss = true,
    ignoreOutside,
    ondismiss,
    children,
  }: {
    open?: boolean
    anchor: HTMLElement | AnchorPoint | null
    placement?: PopoverPlacement
    offset?: number
    matchWidth?: boolean
    zLayer?: 'popup' | 'tooltip'
    pad?: 'none' | 'menu' | 'regular'
    role?: string
    ariaLabel?: string
    id?: string
    closeOnDismiss?: boolean
    ignoreOutside?: (target: EventTarget | null) => boolean
    ondismiss?: (reason: DismissReason) => void
    children: Snippet
  } = $props()

  let floatingEl = $state<HTMLDivElement | null>(null)
  let pos = $state<{ left: number; top: number; minWidth?: number }>({ left: 0, top: 0 })

  function measureAndPosition() {
    if (!open || !anchor || !floatingEl) return
    const anchorRect = anchor instanceof HTMLElement ? anchor.getBoundingClientRect() : anchor
    const floatRect = floatingEl.getBoundingClientRect()
    const anchorWidth = anchor instanceof HTMLElement ? (anchorRect as DOMRect).width : (anchorRect.width ?? 0)
    const computed = computePopoverPosition({
      anchor: anchorRect,
      floating: {
        width: matchWidth && anchor instanceof HTMLElement ? Math.max(floatRect.width, anchorWidth) : floatRect.width,
        height: floatRect.height,
      },
      viewport: { width: window.innerWidth, height: window.innerHeight },
      placement,
      offset,
      matchWidth,
    })
    pos = { left: computed.left, top: computed.top, minWidth: computed.minWidth }
  }

  $effect(() => {
    void open
    void anchor
    void placement
    void matchWidth
    measureAndPosition()
  })
</script>

{#if open && anchor}
  <div
    {id}
    bind:this={floatingEl}
    class="dc-popover"
    {role}
    aria-label={ariaLabel}
    data-layer={zLayer}
    data-pad={pad}
    style:left={`${pos.left}px`}
    style:top={`${pos.top}px`}
    style:min-width={pos.minWidth ? `${pos.minWidth}px` : undefined}
    use:dismissable={{
      enabled: closeOnDismiss && !!ondismiss,
      onDismiss: (reason) => ondismiss?.(reason),
      ignoreOutside: (target) => {
        if (anchor instanceof HTMLElement && target instanceof Node && anchor.contains(target)) return true
        return ignoreOutside?.(target) ?? false
      },
    }}
  >
    {@render children()}
  </div>
{/if}

<style>
  .dc-popover {
    position: fixed;
    z-index: var(--dc-layer-popup);
    display: flex;
    flex-direction: column;
    min-width: var(--dc-size-popup-min);
    max-height: var(--dc-size-float-height);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    box-shadow: var(--dc-shadow-popup);
  }

  .dc-popover[data-layer='tooltip'] {
    z-index: var(--dc-layer-tooltip);
    min-width: 0;
    overflow: visible;
  }

  .dc-popover[data-pad='menu'] {
    padding: var(--dc-space-pad-chip) 0;
  }

  .dc-popover[data-pad='regular'] {
    padding: var(--dc-space-pad-regular);
  }
</style>
