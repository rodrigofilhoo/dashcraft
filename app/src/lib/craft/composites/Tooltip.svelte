<script lang="ts">
  import type { Snippet } from 'svelte'
  import Popover from '../patterns/Popover.svelte'
  import { createTooltipController } from '../behavior/tooltip-timing'
  import type { PopoverPlacement } from '../behavior/popover-position'
  import { uid } from '../behavior/ids'

  let {
    text,
    placement = 'bottom-start',
    disabled = false,
    children,
  }: {
    text: string
    placement?: PopoverPlacement
    disabled?: boolean
    children: Snippet
  } = $props()

  let open = $state(false)
  let anchorEl = $state<HTMLSpanElement | null>(null)
  const tipId = uid('tip')
  const timing = createTooltipController()

  function show() {
    if (disabled || !text) return
    timing.scheduleOpen(() => {
      open = true
    })
  }

  function hide() {
    timing.scheduleClose(() => {
      open = false
    })
  }

  function hideNow() {
    timing.cancel()
    open = false
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span
  bind:this={anchorEl}
  class="dc-tooltip-trigger"
  aria-describedby={open ? tipId : undefined}
  onmouseenter={show}
  onmouseleave={hide}
  onfocusin={show}
  onfocusout={hideNow}
  onkeydown={(e) => {
    if (e.key === 'Escape') hideNow()
  }}
>
  {@render children()}
</span>

{#if open && text && anchorEl}
  <Popover
    id={tipId}
    open={true}
    anchor={anchorEl}
    {placement}
    zLayer="tooltip"
    pad="none"
    role="tooltip"
    closeOnDismiss={false}
  >
    <div class="dc-tooltip-body">{text}</div>
  </Popover>
{/if}

<style>
  .dc-tooltip-trigger {
    display: inline-flex;
    align-items: center;
  }

  .dc-tooltip-body {
    max-width: var(--dc-size-plot-width);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-regular);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    pointer-events: none;
  }
</style>
