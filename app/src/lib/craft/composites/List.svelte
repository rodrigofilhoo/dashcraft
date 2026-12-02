<script lang="ts">
  import type { Snippet } from 'svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    density = 'control',
    multiselectable = false,
    ariaLabel,
    children,
  }: {
    density?: 'text' | 'control'
    multiselectable?: boolean
    ariaLabel?: string
    children: Snippet
  } = $props()
</script>

<div
  class="dc-list"
  role="listbox"
  aria-label={ariaLabel}
  aria-multiselectable={multiselectable ? 'true' : undefined}
  data-density={density}
  use:rovingFocus={{ orientation: 'vertical', selector: '[role="option"]' }}
>
  {@render children()}
</div>

<style>
  .dc-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }
</style>
