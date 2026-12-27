<script lang="ts">
  import type { Snippet } from 'svelte'
  import { focusTrap } from '../behavior/focus-trap'
  import IconButton from '../controls/IconButton.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import Text from '../primitives/Text.svelte'

  let {
    title,
    size = 'wrap',
    width,
    draggableTitle = true,
    closeOnBackdrop = true,
    onclose,
    children,
    footer,
  }: {
    title: string
    size?: 'least' | 'wrap' | 'wide'
    width?: number
    draggableTitle?: boolean
    closeOnBackdrop?: boolean
    onclose: () => void
    children: Snippet
    footer?: Snippet
  } = $props()

  let dialogEl = $state<HTMLDivElement | null>(null)
  let pointerDownOnBackdrop = false
  let offset = $state({ x: 0, y: 0 })
  let dragging = $state<{
    startX: number
    startY: number
    origX: number
    origY: number
    minX: number
    maxX: number
    minY: number
    maxY: number
  } | null>(null)

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      onclose()
    }
  }

  function clamp(val: number, min: number, max: number): number {
    return min <= max ? Math.max(min, Math.min(max, val)) : val
  }

  function startDrag(event: MouseEvent) {
    if (!draggableTitle || event.button !== 0) return
    if ((event.target as HTMLElement | null)?.closest('button')) return

    let minX = -Infinity
    let maxX = Infinity
    let minY = -Infinity
    let maxY = Infinity

    if (dialogEl) {
      const rect = dialogEl.getBoundingClientRect()
      const baseLeft = rect.left - offset.x
      const baseTop = rect.top - offset.y
      const vw = window.innerWidth
      const vh = window.innerHeight
      const keepVisibleX = Math.min(100, Math.max(48, rect.width * 0.25))
      const headerHeight = 44
      const topMargin = 8

      minX = keepVisibleX - rect.width - baseLeft
      maxX = vw - keepVisibleX - baseLeft
      minY = topMargin - baseTop
      maxY = vh - headerHeight - baseTop
    }

    dragging = {
      startX: event.clientX,
      startY: event.clientY,
      origX: offset.x,
      origY: offset.y,
      minX,
      maxX,
      minY,
      maxY,
    }
  }

  function onMouseMove(event: MouseEvent) {
    if (!dragging) return
    offset = {
      x: clamp(dragging.origX + (event.clientX - dragging.startX), dragging.minX, dragging.maxX),
      y: clamp(dragging.origY + (event.clientY - dragging.startY), dragging.minY, dragging.maxY),
    }
  }

  function stopDrag() {
    dragging = null
  }
</script>

<svelte:window onmousemove={onMouseMove} onmouseup={stopDrag} />

<div
  class="dc-dialog-backdrop"
  role="presentation"
  onmousedown={(e) => {
    pointerDownOnBackdrop = e.target === e.currentTarget
  }}
  onclick={(e) => {
    if (closeOnBackdrop && pointerDownOnBackdrop && e.target === e.currentTarget) onclose()
    pointerDownOnBackdrop = false
  }}
>
  <div
    bind:this={dialogEl}
    class="dc-dialog"
    use:focusTrap
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    data-size={width === undefined ? size : undefined}
    style:width={width !== undefined ? `min(${width}px, calc(100vw - var(--dc-size-window-cascade)))` : undefined}
    style:transform={draggableTitle && (offset.x !== 0 || offset.y !== 0)
      ? `translate(${offset.x}px, ${offset.y}px)`
      : undefined}
    onkeydown={keydown}
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header class="dc-dialog-header" data-draggable={draggableTitle ? 'true' : undefined} onmousedown={startDrag}>
      <div class="dc-dialog-title">
        <Text role="heading" as="h2" truncate>{title}</Text>
      </div>
      <Tooltip text="Close (Esc)">
        <IconButton icon="close" label="Close" size="sm" onclick={onclose} />
      </Tooltip>
    </header>
    <div class="dc-dialog-body">
      {@render children()}
    </div>
    {#if footer}
      <footer class="dc-dialog-footer">
        {@render footer()}
      </footer>
    {/if}
  </div>
</div>

<style>
  .dc-dialog-backdrop {
    position: fixed;
    inset: 0;
    z-index: var(--dc-layer-dialog);
    display: grid;
    place-items: center;
    background-color: var(--dc-surface-scrim);
  }

  .dc-dialog {
    display: flex;
    flex-direction: column;
    min-width: min(var(--dc-size-dialog-least), calc(100vw - var(--dc-size-window-cascade)));
    max-width: calc(100vw - var(--dc-size-window-cascade));
    max-height: calc(100vh - var(--dc-size-window-cascade) * 2);
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-radius: var(--dc-radius-window);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    box-shadow: var(--dc-shadow-floating);
    outline: none;
  }

  .dc-dialog[data-size='least'] {
    width: var(--dc-size-dialog-least);
  }

  .dc-dialog[data-size='wrap'] {
    width: fit-content;
  }

  .dc-dialog[data-size='wide'] {
    width: var(--dc-size-page-column);
  }

  .dc-dialog-header {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-regular) var(--dc-space-pad-control)
      var(--dc-space-pad-roomy);
  }

  .dc-dialog-header[data-draggable='true'] {
    cursor: move;
    user-select: none;
  }

  .dc-dialog-title {
    flex: 1 1 auto;
    min-width: 0;
  }

  .dc-dialog-body {
    flex: 1 1 auto;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-roomy) var(--dc-space-pad-regular);
  }

  .dc-dialog-footer {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-roomy);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .dc-dialog-footer :global(.dc-button) {
    min-width: var(--dc-size-dialog-button);
    height: var(--dc-size-dialog-button-height);
  }
</style>
