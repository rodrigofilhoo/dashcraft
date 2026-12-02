<script lang="ts">
  import { Divider, DocumentTabs, IconButton, Tooltip, type DocumentTabItem } from '../../lib/craft'
  import type { PageDto } from '../../lib/bindings'
  import { NOT_AVAILABLE } from '../../lib/shell'

  // Page navigator under the report canvas: layout switch (desktop / mobile), previous / next
  // page, one tab per page in report order (hidden pages greyed with the hidden icon, as in
  // Desktop's editing view) and the disabled "New page" button.
  let { pages, activeId, onselect }: { pages: PageDto[]; activeId: number | null; onselect: (id: number) => void } = $props()

  const index = $derived(pages.findIndex((p) => p.id === activeId))

  const items = $derived<DocumentTabItem[]>(
    pages.map((p) => ({
      id: p.id,
      label: p.displayName,
      hidden: p.hidden,
      detail: `${p.displayName}${p.hidden ? ' (hidden in reading view)' : ''}\n${Math.round(p.width)} × ${Math.round(p.height)} · ${p.visuals.length} visual${p.visuals.length === 1 ? '' : 's'}`,
    })),
  )

  function go(delta: number) {
    const next = pages[index + delta]
    if (next) onselect(next.id)
  }
</script>

<DocumentTabs {items} {activeId} onselect={(id) => onselect(Number(id))}>
  {#snippet leading()}
    <Tooltip text="Desktop layout" placement="top">
      <IconButton icon="desktop" label="Desktop layout" size="sm" iconSize="md" pressed={true} />
    </Tooltip>
    <Tooltip text={`Mobile layout — ${NOT_AVAILABLE}`} placement="top">
      <IconButton icon="mobileLayout" label="Mobile layout" size="sm" iconSize="md" disabled />
    </Tooltip>
    <Divider orientation="vertical" inset />
    <Tooltip text="Previous page (Ctrl+Page Up)" placement="top">
      <IconButton icon="chevronLeft" label="Previous page" size="sm" iconSize="sm" disabled={index <= 0} onclick={() => go(-1)} />
    </Tooltip>
    <Tooltip text="Next page (Ctrl+Page Down)" placement="top">
      <IconButton icon="chevron" label="Next page" size="sm" iconSize="sm" disabled={index < 0 || index >= pages.length - 1} onclick={() => go(1)} />
    </Tooltip>
  {/snippet}

  {#snippet trailing()}
    <Tooltip text={`New page — ${NOT_AVAILABLE}`} placement="top">
      <IconButton icon="add" label="New page" size="sm" iconSize="md" disabled />
    </Tooltip>
  {/snippet}
</DocumentTabs>
