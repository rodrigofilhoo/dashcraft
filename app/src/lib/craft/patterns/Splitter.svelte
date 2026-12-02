<script lang="ts">
  let {
    orientation = 'vertical',
    ariaLabel = 'Resize',
    step = 12,
    onresize,
  }: {
    orientation?: 'vertical' | 'horizontal'
    ariaLabel?: string
    step?: number
    onresize: (delta: number) => void
  } = $props()

  let dragging = $state(false)
  let lastPos = 0

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) return
    dragging = true
    lastPos = orientation === 'vertical' ? event.clientX : event.clientY
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  }

  function onPointerMove(event: PointerEvent) {
    if (!dragging) return
    const next = orientation === 'vertical' ? event.clientX : event.clientY
    const delta = next - lastPos
    if (delta !== 0) {
      lastPos = next
      onresize(delta)
    }
  }

  function onPointerUp() {
    dragging = false
  }

  function onkeydown(event: KeyboardEvent) {
    if (orientation === 'vertical') {
      if (event.key === 'ArrowLeft') {
        event.preventDefault()
        onresize(-step)
      } else if (event.key === 'ArrowRight') {
        event.preventDefault()
        onresize(step)
      }
    } else {
      if (event.key === 'ArrowUp') {
        event.preventDefault()
        onresize(-step)
      } else if (event.key === 'ArrowDown') {
        event.preventDefault()
        onresize(step)
      }
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="dc-splitter dc-focus-ring"
  role="separator"
  tabindex="0"
  aria-orientation={orientation}
  aria-label={ariaLabel}
  data-orientation={orientation}
  data-dragging={dragging ? 'true' : undefined}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={onPointerUp}
  {onkeydown}
></div>

<style>
  .dc-splitter {
    flex: none;
    background-color: var(--dc-line-border);
    transition-property: background-color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-splitter[data-orientation='vertical'] {
    width: var(--dc-size-groove);
    height: 100%;
    cursor: col-resize;
  }

  .dc-splitter[data-orientation='horizontal'] {
    width: 100%;
    height: var(--dc-size-groove);
    cursor: row-resize;
  }

  .dc-splitter:hover,
  .dc-splitter[data-dragging='true'] {
    background-color: var(--dc-accent-border);
  }
</style>
