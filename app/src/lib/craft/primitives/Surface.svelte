<script lang="ts">
  import type { Snippet } from 'svelte'

  export type SurfaceLevel = 'background' | 'panel' | 'chrome' | 'raised' | 'sunken' | 'canvas'
  export type SurfaceElevation = 'none' | 'popup' | 'floating'
  export type SurfaceRadius = 'none' | 'control' | 'surface' | 'window' | 'panel'
  export type SurfacePad = 'none' | 'control' | 'regular' | 'dialog' | 'roomy'

  let {
    level = 'panel',
    elevation = 'none',
    radius = 'none',
    pad = 'none',
    border = false,
    as = 'div',
    children,
  }: {
    level?: SurfaceLevel
    elevation?: SurfaceElevation
    radius?: SurfaceRadius
    pad?: SurfacePad
    border?: boolean
    as?: 'div' | 'section' | 'aside' | 'article' | 'header' | 'footer' | 'main' | 'nav'
    children: Snippet
  } = $props()
</script>

<svelte:element
  this={as}
  class="dc-surface"
  data-level={level}
  data-elevation={elevation}
  data-radius={radius}
  data-pad={pad}
  data-border={border ? 'true' : undefined}
>
  {@render children()}
</svelte:element>

<style>
  .dc-surface {
    color: var(--dc-text-normal);
  }

  .dc-surface[data-level='background'] {
    background-color: var(--dc-surface-background);
  }

  .dc-surface[data-level='panel'] {
    background-color: var(--dc-surface-panel);
  }

  .dc-surface[data-level='chrome'] {
    background-color: var(--dc-surface-chrome);
  }

  .dc-surface[data-level='raised'] {
    background-color: var(--dc-surface-raised);
  }

  .dc-surface[data-level='sunken'] {
    background-color: var(--dc-surface-sunken);
  }

  .dc-surface[data-level='canvas'] {
    background-color: var(--dc-surface-canvas);
  }

  .dc-surface[data-elevation='popup'] {
    box-shadow: var(--dc-shadow-popup);
  }

  .dc-surface[data-elevation='floating'] {
    box-shadow: var(--dc-shadow-floating);
  }

  .dc-surface[data-radius='none'] {
    border-radius: 0;
  }

  .dc-surface[data-radius='control'] {
    border-radius: var(--dc-radius-control);
  }

  .dc-surface[data-radius='surface'] {
    border-radius: var(--dc-radius-surface);
  }

  .dc-surface[data-radius='window'] {
    border-radius: var(--dc-radius-window);
  }

  .dc-surface[data-radius='panel'] {
    border-radius: var(--dc-radius-panel);
  }

  .dc-surface[data-pad='control'] {
    padding: var(--dc-space-pad-control);
  }

  .dc-surface[data-pad='regular'] {
    padding: var(--dc-space-pad-regular);
  }

  .dc-surface[data-pad='dialog'] {
    padding: var(--dc-space-pad-dialog);
  }

  .dc-surface[data-pad='roomy'] {
    padding: var(--dc-space-pad-roomy);
  }

  .dc-surface[data-border='true'] {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
  }
</style>
