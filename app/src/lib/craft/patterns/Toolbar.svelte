<script lang="ts">
  import type { Snippet } from 'svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    orientation = 'horizontal',
    ariaLabel = 'Toolbar',
    children,
  }: {
    orientation?: 'horizontal' | 'vertical'
    ariaLabel?: string
    children: Snippet
  } = $props()
</script>

<div
  class="dc-toolbar"
  role="toolbar"
  aria-label={ariaLabel}
  aria-orientation={orientation}
  data-orientation={orientation}
  use:rovingFocus={{ orientation, selector: 'button:not([disabled])' }}
>
  {@render children()}
</div>

<style>
  .dc-toolbar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-toolbar[data-orientation='vertical'] {
    flex-direction: column;
    align-items: stretch;
  }
</style>
