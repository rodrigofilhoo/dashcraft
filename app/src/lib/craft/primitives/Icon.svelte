<script module lang="ts">
  export type { IconName } from '../../icons'
  export type IconSize = 'sm' | 'md' | 'lg' | 'glyph-sm' | 'glyph-md'
</script>

<script lang="ts">
  // Craft icons (Lucide ISC, Phosphor MIT) and Fluent UI System Icons (MIT) inlined as SVG:
  // no icon font or external asset, so the CSP stays strict. Painted with `currentColor`.
  import { glyph, type IconName } from '../../icons'

  const ROLE_CSS_SIZE: Record<IconSize, string> = {
    sm: 'var(--dc-size-icon-sm)',
    md: 'var(--dc-size-icon-md)',
    lg: 'var(--dc-size-icon-lg)',
    'glyph-sm': 'var(--dc-size-icon-glyph-sm)',
    'glyph-md': 'var(--dc-size-icon-glyph-md)',
  }

  const ROLE_PX_HINT: Record<IconSize, number> = {
    sm: 12,
    md: 16,
    lg: 20,
    'glyph-sm': 10,
    'glyph-md': 12,
  }

  let {
    name,
    size = 'md',
    title,
  }: { name: IconName; size?: IconSize; title?: string } = $props()

  const pxHint = $derived(ROLE_PX_HINT[size])
  const cssSize = $derived(ROLE_CSS_SIZE[size])
  const g = $derived(glyph(name, pxHint))
  const isStroke = $derived(g?.kind === 'stroke')
</script>

<svg
  class="icon"
  class:stroke={isStroke}
  style:--_icon-size={cssSize}
  viewBox={g?.viewBox ?? '0 0 24 24'}
  fill={isStroke ? 'none' : 'currentColor'}
  stroke={isStroke ? 'currentColor' : undefined}
  stroke-linecap={isStroke ? 'round' : undefined}
  stroke-linejoin={isStroke ? 'round' : undefined}
  role={title ? 'img' : undefined}
  aria-hidden={title ? undefined : 'true'}
  aria-label={title}
>
  {#if title}<title>{title}</title>{/if}
  <!-- Static, vendored SVG markup (src/assets/icons), never user data. -->
  <!-- eslint-disable-next-line svelte/no-at-html-tags -->
  {@html g?.body ?? ''}
</svg>

<style>
  .icon {
    flex: none;
    display: inline-block;
    vertical-align: middle;
    width: var(--_icon-size);
    height: var(--_icon-size);
  }

  .icon.stroke {
    stroke-width: calc(var(--dc-stroke-icon) * var(--_icon-size));
  }

  .icon.stroke :global(path),
  .icon.stroke :global(circle),
  .icon.stroke :global(rect),
  .icon.stroke :global(line),
  .icon.stroke :global(polyline),
  .icon.stroke :global(polygon),
  .icon.stroke :global(ellipse) {
    vector-effect: non-scaling-stroke;
  }
</style>
