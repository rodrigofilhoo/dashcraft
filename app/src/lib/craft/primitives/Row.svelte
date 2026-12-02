<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { LayoutGap, LayoutPad } from './Stack.svelte'

  let {
    gap = 'inline',
    pad = 'none',
    align = 'center',
    justify = 'start',
    wrap = false,
    children,
  }: {
    gap?: LayoutGap
    pad?: LayoutPad
    align?: 'stretch' | 'start' | 'center' | 'end' | 'baseline'
    justify?: 'start' | 'center' | 'end' | 'between'
    wrap?: boolean
    children: Snippet
  } = $props()
</script>

<div
  class="dc-row"
  data-gap={gap}
  data-pad={pad}
  data-align={align}
  data-justify={justify}
  data-wrap={wrap ? 'true' : undefined}
>
  {@render children()}
</div>

<style>
  .dc-row {
    display: flex;
    flex-direction: row;
    min-width: 0;
  }

  .dc-row[data-wrap='true'] {
    flex-wrap: wrap;
  }

  .dc-row[data-gap='none'] {
    gap: 0;
  }

  .dc-row[data-gap='tight'] {
    gap: var(--dc-space-gap-tight);
  }

  .dc-row[data-gap='inline'] {
    gap: var(--dc-space-gap-inline);
  }

  .dc-row[data-gap='row'] {
    gap: var(--dc-space-gap-row);
  }

  .dc-row[data-gap='stack'] {
    gap: var(--dc-space-gap-stack);
  }

  .dc-row[data-gap='item'] {
    gap: var(--dc-space-gap-item);
  }

  .dc-row[data-gap='section'] {
    gap: var(--dc-space-gap-section);
  }

  .dc-row[data-pad='none'] {
    padding: 0;
  }

  .dc-row[data-pad='control'] {
    padding: var(--dc-space-pad-control);
  }

  .dc-row[data-pad='regular'] {
    padding: var(--dc-space-pad-regular);
  }

  .dc-row[data-pad='dialog'] {
    padding: var(--dc-space-pad-dialog);
  }

  .dc-row[data-pad='roomy'] {
    padding: var(--dc-space-pad-roomy);
  }

  .dc-row[data-align='stretch'] {
    align-items: stretch;
  }

  .dc-row[data-align='start'] {
    align-items: flex-start;
  }

  .dc-row[data-align='center'] {
    align-items: center;
  }

  .dc-row[data-align='end'] {
    align-items: flex-end;
  }

  .dc-row[data-align='baseline'] {
    align-items: baseline;
  }

  .dc-row[data-justify='start'] {
    justify-content: flex-start;
  }

  .dc-row[data-justify='center'] {
    justify-content: center;
  }

  .dc-row[data-justify='end'] {
    justify-content: flex-end;
  }

  .dc-row[data-justify='between'] {
    justify-content: space-between;
  }
</style>
