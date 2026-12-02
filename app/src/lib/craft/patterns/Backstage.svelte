<script lang="ts">
  import type { Snippet } from 'svelte'
  import { focusTrap } from '../behavior/focus-trap'

  let {
    ariaLabel = 'File',
    onback,
    nav,
    children,
  }: {
    ariaLabel?: string
    onback: () => void
    nav: Snippet
    children: Snippet
  } = $props()

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      onback()
    }
  }
</script>

<div
  class="dc-backstage"
  role="dialog"
  aria-modal="true"
  aria-label={ariaLabel}
  tabindex="-1"
  use:focusTrap
  onkeydown={keydown}
>
  {@render nav()}
  <main class="dc-backstage-content">
    {@render children()}
  </main>
</div>

<style>
  .dc-backstage {
    position: fixed;
    inset: 0;
    z-index: var(--dc-layer-dialog);
    display: flex;
    background-color: var(--dc-surface-background);
    color: var(--dc-text-normal);
    outline: none;
  }

  .dc-backstage-content {
    flex: 1 1 auto;
    min-width: 0;
    overflow: auto;
    padding: var(--dc-space-inset-screen) var(--dc-space-pad-roomy);
  }
</style>
