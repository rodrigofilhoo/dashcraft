<script lang="ts">
  import type { Snippet } from 'svelte'
  import { PaneFrame, PaneStrip, type IconName } from '../../lib/craft'

  // A Desktop right-side pane: title + collapse chevron (»), or collapsed to a narrow strip
  // with « and the vertical title. Panes that can be hidden (Selection) also get ✕.
  let {
    title,
    icon,
    collapsed,
    ontogglecollapse,
    onclose,
    width,
    header,
    children,
  }: {
    title: string
    icon?: IconName
    collapsed: boolean
    ontogglecollapse: () => void
    onclose?: () => void
    width?: number
    /** Extra controls under the title (tabs, search). */
    header?: Snippet
    children: Snippet
  } = $props()
</script>

{#if collapsed}
  <PaneStrip {title} {icon} onexpand={ontogglecollapse} />
{:else}
  <PaneFrame {title} {width} {ontogglecollapse} {onclose} headerExtra={header} {children} />
{/if}
