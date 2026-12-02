<script lang="ts">
  import type { Snippet } from 'svelte'

  export type LayoutGap = 'none' | 'tight' | 'inline' | 'row' | 'stack' | 'item' | 'section'
  export type LayoutPad = 'none' | 'control' | 'regular' | 'dialog' | 'roomy'

  let {
    gap = 'stack',
    pad = 'none',
    align = 'stretch',
    justify = 'start',
    children,
  }: {
    gap?: LayoutGap
    pad?: LayoutPad
    align?: 'stretch' | 'start' | 'center' | 'end'
    justify?: 'start' | 'center' | 'end' | 'between'
    children: Snippet
  } = $props()
</script>

<div class="dc-stack" data-gap={gap} data-pad={pad} data-align={align} data-justify={justify}>
  {@render children()}
</div>

<style>
  .dc-stack {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .dc-stack[data-gap='none'] {
    gap: 0;
  }

  .dc-stack[data-gap='tight'] {
    gap: var(--dc-space-gap-tight);
  }

  .dc-stack[data-gap='inline'] {
    gap: var(--dc-space-gap-inline);
  }

  .dc-stack[data-gap='row'] {
    gap: var(--dc-space-gap-row);
  }

  .dc-stack[data-gap='stack'] {
    gap: var(--dc-space-gap-stack);
  }

  .dc-stack[data-gap='item'] {
    gap: var(--dc-space-gap-item);
  }

  .dc-stack[data-gap='section'] {
    gap: var(--dc-space-gap-section);
  }

  .dc-stack[data-pad='none'] {
    padding: 0;
  }

  .dc-stack[data-pad='control'] {
    padding: var(--dc-space-pad-control);
  }

  .dc-stack[data-pad='regular'] {
    padding: var(--dc-space-pad-regular);
  }

  .dc-stack[data-pad='dialog'] {
    padding: var(--dc-space-pad-dialog);
  }

  .dc-stack[data-pad='roomy'] {
    padding: var(--dc-space-pad-roomy);
  }

  .dc-stack[data-align='stretch'] {
    align-items: stretch;
  }

  .dc-stack[data-align='start'] {
    align-items: flex-start;
  }

  .dc-stack[data-align='center'] {
    align-items: center;
  }

  .dc-stack[data-align='end'] {
    align-items: flex-end;
  }

  .dc-stack[data-justify='start'] {
    justify-content: flex-start;
  }

  .dc-stack[data-justify='center'] {
    justify-content: center;
  }

  .dc-stack[data-justify='end'] {
    justify-content: flex-end;
  }

  .dc-stack[data-justify='between'] {
    justify-content: space-between;
  }
</style>
