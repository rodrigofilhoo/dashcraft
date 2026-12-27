<script lang="ts">
  import {
    Divider,
    DocumentTabs,
    IconButton,
    Menu,
    Tooltip,
    type DocumentTabItem,
    type MenuEntry,
  } from '../../lib/craft'
  import type { PageDto } from '../../lib/bindings'
  import { NOT_AVAILABLE } from '../../lib/shell'

  // Page navigator under the report canvas: layout switch (desktop / mobile), previous / next
  // page, one tab per page in report order (hidden pages greyed with the hidden icon, as in
  // Desktop's editing view), right-click page context menu, and the "New page" button.
  let {
    pages,
    activeId,
    canEdit = false,
    mobileLayoutMode = false,
    ontogglelayout,
    onselect,
    oncreate,
    onduplicate,
    onrename,
    ondelete,
    onreorder,
    onsetvisibility,
  }: {
    pages: PageDto[]
    activeId: number | null
    canEdit?: boolean
    mobileLayoutMode?: boolean
    ontogglelayout?: (mobile: boolean) => void
    onselect: (id: number) => void
    oncreate?: () => void
    onduplicate?: (pageId: number) => void
    onrename?: (pageId: number, displayName: string) => void
    ondelete?: (pageId: number) => void
    onreorder?: (pageOrder: number[]) => void
    onsetvisibility?: (pageId: number, hidden: boolean) => void
  } = $props()

  const index = $derived(pages.findIndex((p) => p.id === activeId))

  const items = $derived<DocumentTabItem[]>(
    pages.map((p) => ({
      id: p.id,
      label: p.displayName,
      hidden: p.hidden,
      detail: `${p.displayName}${p.hidden ? ' (hidden in reading view)' : ''}\n${Math.round(p.width)} × ${Math.round(p.height)} · ${p.visuals.length} visual${p.visuals.length === 1 ? '' : 's'}`,
    })),
  )

  let menuOpen = $state(false)
  let menuPoint = $state({ x: 0, y: 0 })
  let menuPage = $state<PageDto | null>(null)
  let editingId = $state<number | null>(null)

  // Desktop's page tab menu: Rename / Duplicate / Hide / Delete Page, plus reordering.
  const menuItems = $derived.by<MenuEntry[]>(() => {
    const p = menuPage
    if (!p || !canEdit) return []
    const idx = pages.findIndex((x) => x.id === p.id)
    return [
      { label: 'Rename Page', onclick: () => (editingId = p.id) },
      { label: 'Duplicate Page', onclick: () => onduplicate?.(p.id) },
      { label: 'Hide Page', checked: p.hidden, onclick: () => onsetvisibility?.(p.id, !p.hidden) },
      {
        label: 'Delete Page',
        enabled: pages.length > 1,
        title: pages.length > 1 ? undefined : 'A report needs at least one page',
        onclick: () => ondelete?.(p.id),
      },
      { label: '', separator: true },
      {
        label: 'Move left',
        enabled: idx > 0,
        onclick: () => {
          if (idx <= 0) return
          const order = pages.map((x) => x.id)
          ;[order[idx - 1], order[idx]] = [order[idx], order[idx - 1]]
          onreorder?.(order)
        },
      },
      {
        label: 'Move right',
        enabled: idx >= 0 && idx < pages.length - 1,
        onclick: () => {
          if (idx < 0 || idx >= pages.length - 1) return
          const order = pages.map((x) => x.id)
          ;[order[idx], order[idx + 1]] = [order[idx + 1], order[idx]]
          onreorder?.(order)
        },
      },
    ]
  })

  function go(delta: number) {
    const next = pages[index + delta]
    if (next) onselect(next.id)
  }

  function handleContextMenu(id: string | number, event: MouseEvent) {
    if (!canEdit) return
    const p = pages.find((x) => x.id === Number(id))
    if (!p) return
    menuPage = p
    menuPoint = { x: event.clientX, y: event.clientY }
    menuOpen = true
  }

  function commitRename(id: string | number, value: string) {
    editingId = null
    const p = pages.find((x) => x.id === Number(id))
    const trimmed = value.trim()
    // An empty name is not accepted: the tab keeps its previous name, as in Desktop.
    if (p && trimmed && trimmed !== p.displayName) onrename?.(p.id, trimmed)
  }
</script>

<DocumentTabs
  {items}
  {activeId}
  onselect={(id) => onselect(Number(id))}
  oncontextmenu={handleContextMenu}
  {editingId}
  ondblclick={(id) => {
    if (canEdit) editingId = Number(id)
  }}
  onrenamecommit={commitRename}
  onrenamecancel={() => (editingId = null)}
>
  {#snippet leading()}
    <Tooltip text="Desktop layout" placement="top">
      <IconButton
        icon="desktop"
        label="Desktop layout"
        size="sm"
        iconSize="md"
        pressed={!mobileLayoutMode}
        onclick={() => ontogglelayout?.(false)}
      />
    </Tooltip>
    <Tooltip text="Mobile layout (9:16)" placement="top">
      <IconButton
        icon="mobileLayout"
        label="Mobile layout"
        size="sm"
        iconSize="md"
        pressed={mobileLayoutMode}
        onclick={() => ontogglelayout?.(true)}
      />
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
    <Tooltip text={canEdit ? 'New page' : `New page — ${NOT_AVAILABLE}`} placement="top">
      <IconButton icon="add" label="New page" size="sm" iconSize="md" disabled={!canEdit} onclick={() => oncreate?.()} />
    </Tooltip>
  {/snippet}
</DocumentTabs>

{#if menuOpen && menuItems.length > 0}
  <Menu items={menuItems} x={menuPoint.x} y={menuPoint.y} label="Page" onclose={() => (menuOpen = false)} />
{/if}
