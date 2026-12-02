<script lang="ts">
  import type { Snippet } from 'svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    orientation = 'horizontal',
    variant = 'underline',
    ariaLabel,
    children,
  }: {
    orientation?: 'horizontal' | 'vertical'
    variant?: 'underline' | 'pill'
    ariaLabel?: string
    children: Snippet
  } = $props()
</script>

<div
  class="dc-tab-strip"
  role="tablist"
  aria-label={ariaLabel}
  aria-orientation={orientation}
  data-orientation={orientation}
  data-variant={variant}
  use:rovingFocus={{ orientation, selector: '[role="tab"]' }}
>
  {@render children()}
</div>

<style>
  .dc-tab-strip {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-tab-strip[data-orientation='horizontal'] {
    flex-direction: row;
    height: var(--dc-size-bar-tab);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .dc-tab-strip[data-orientation='vertical'] {
    flex-direction: column;
    align-items: stretch;
  }

  .dc-tab-strip[data-variant='pill'] {
    height: auto;
    border-bottom: 0;
  }
</style>
