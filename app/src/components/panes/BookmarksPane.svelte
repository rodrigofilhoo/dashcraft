<script lang="ts">
  import { Button, Dialog, DialogFooter, EmptyState, IconButton, Menu, Notice, Text, TextField, Tooltip, TreeRow, type MenuEntry } from '../../lib/craft'
  import type { BookmarkOut } from '../../lib/backend'

  export interface BookmarkOptionsPatch {
    captureData?: boolean
    captureDisplay?: boolean
    captureCurrentPage?: boolean
    targetVisuals?: 'all' | { selected: string[] }
  }

  let {
    bookmarks,
    error = null,
    active = null,
    canEdit = false,
    selectedVisualNames = [],
    onapply,
    onview,
    oncreate,
    onupdate,
    onrename,
    ondelete,
    ongroup,
    onungroup,
    onreorder,
    onsetoptions,
  }: {
    bookmarks: BookmarkOut[] | null
    error?: string | null
    active?: string | null
    canEdit?: boolean
    selectedVisualNames?: string[]
    onapply: (name: string) => void
    onview: () => void
    oncreate?: (displayName: string) => void
    onupdate?: (bookmark: string) => void
    onrename?: (bookmark: string, newName: string) => void
    ondelete?: (bookmark: string) => void
    ongroup?: (groupName: string, bookmarks: string[]) => void
    onungroup?: (groupId: string) => void
    onreorder?: (orderedIds: string[], groupId?: string | null) => void
    onsetoptions?: (bookmarkId: string, patch: BookmarkOptionsPatch) => void
  } = $props()

  let addOpen = $state(false)
  let addName = $state('')
  let renameOpen = $state(false)
  let renameTarget = $state<string | null>(null)
  let renameVal = $state('')
  let groupOpen = $state(false)
  let groupName = $state('')
  let closed = $state<Record<string, boolean>>({})
  let dragName = $state<string | null>(null)
  let menu = $state<{ items: MenuEntry[]; x: number; y: number } | null>(null)

  interface Section {
    group: string | null
    groupId: string | null
    items: BookmarkOut[]
  }

  const sections = $derived.by((): Section[] => {
    const out: Section[] = []
    for (const b of bookmarks ?? []) {
      const group = b.group ?? null
      const groupId = (b as { groupId?: string | null }).groupId ?? group
      const last = out.at(-1)
      if (last && group != null && last.group === group) last.items.push(b)
      else out.push({ group, groupId, items: [b] })
    }
    return out
  })

  function isCurrentPage(b: BookmarkOut): boolean {
    return (b as { currentPage?: boolean }).currentPage ?? Boolean(b.pageDisplayName)
  }

  function isTargetSelected(b: BookmarkOut): boolean {
    return (b as { applyOnlyToTargetVisuals?: boolean }).applyOnlyToTargetVisuals ?? b.targetVisuals.length > 0
  }

  function detail(b: BookmarkOut): string {
    const parts = [isCurrentPage(b) ? (b.pageDisplayName ? `Shows ${b.pageDisplayName}` : 'Current page') : 'Keeps the current page']
    const kinds = [b.data ? 'Data' : null, b.display ? 'Display' : null].filter(Boolean)
    parts.push(kinds.length > 0 ? kinds.join(' and ') : 'Neither data nor display')
    if (isTargetSelected(b)) parts.push(`${b.targetVisuals.length} selected visual${b.targetVisuals.length === 1 ? '' : 's'} only`)
    return parts.join(' · ')
  }

  function openBookmarkMenu(e: MouseEvent, b: BookmarkOut) {
    e.stopPropagation()
    if (!canEdit) return
    const curPage = isCurrentPage(b)
    const selVisuals = isTargetSelected(b)
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: 'Update', onclick: () => onupdate?.(b.name) },
        {
          label: 'Rename',
          onclick: () => {
            renameTarget = b.name
            renameVal = b.displayName
            renameOpen = true
          },
        },
        { label: 'Delete', icon: 'close', onclick: () => ondelete?.(b.name) },
        ...(b.group ? [{ label: 'Move out of group', onclick: () => onreorder?.([b.name], null) }] : []),
        { separator: true, label: '' },
        { label: 'Data', checked: b.data, onclick: () => onsetoptions?.(b.name, { captureData: !b.data }) },
        { label: 'Display', checked: b.display, onclick: () => onsetoptions?.(b.name, { captureDisplay: !b.display }) },
        { label: 'Current page', checked: curPage, onclick: () => onsetoptions?.(b.name, { captureCurrentPage: !curPage }) },
        { separator: true, label: '' },
        { label: 'All visuals', checked: !selVisuals, onclick: () => onsetoptions?.(b.name, { targetVisuals: 'all' }) },
        {
          label: 'Selected visuals',
          checked: selVisuals,
          enabled: selectedVisualNames.length > 0 || b.targetVisuals.length > 0,
          onclick: () =>
            onsetoptions?.(b.name, {
              targetVisuals: { selected: selectedVisualNames.length > 0 ? selectedVisualNames : b.targetVisuals },
            }),
        },
      ],
    }
  }

  function moveBookmark(b: BookmarkOut, delta: -1 | 1) {
    if (!bookmarks || !onreorder) return
    const sameScope = bookmarks.filter((x) => (x.group ?? null) === (b.group ?? null)).map((x) => x.name)
    const idx = sameScope.indexOf(b.name)
    const target = idx + delta
    if (idx < 0 || target < 0 || target >= sameScope.length) return
    const next = [...sameScope]
    const [moved] = next.splice(idx, 1)
    next.splice(target, 0, moved)
    const gid = (b as { groupId?: string | null }).groupId ?? null
    onreorder(next, gid)
  }

  function handleDropOnBookmark(e: DragEvent, target: BookmarkOut) {
    e.preventDefault()
    if (!canEdit || !dragName || dragName === target.name || !bookmarks || !onreorder) {
      dragName = null
      return
    }
    const source = dragName
    dragName = null
    const targetGroupId = (target as { groupId?: string | null }).groupId ?? null
    const scopeIds = bookmarks.filter((x) => ((x as { groupId?: string | null }).groupId ?? null) === targetGroupId).map((x) => x.name)
    const filtered = scopeIds.filter((id) => id !== source)
    const toIdx = filtered.indexOf(target.name)
    filtered.splice(toIdx < 0 ? filtered.length : toIdx, 0, source)
    onreorder(filtered, targetGroupId)
  }
</script>

<div class="bookmarks">
  <div class="toolbar">
    {#if canEdit}
      <Tooltip text="Add a new bookmark from the current report state">
        <Button size="sm" variant="secondary" onclick={() => { addName = `Bookmark ${(bookmarks?.length ?? 0) + 1}`; addOpen = true }}>Add</Button>
      </Tooltip>
      <Tooltip text="Update selected bookmark">
        <Button size="sm" variant="subtle" disabled={!active} onclick={() => active && onupdate?.(active)}>Update</Button>
      </Tooltip>
      <Tooltip text="Group bookmarks">
        <Button size="sm" variant="subtle" disabled={!bookmarks || bookmarks.length === 0} onclick={() => { groupName = 'Group 1'; groupOpen = true }}>Group</Button>
      </Tooltip>
    {/if}
    <Tooltip text="Show the bookmarks one after the other, as a slideshow">
      <Button size="sm" icon="play" onclick={onview} disabled={!bookmarks || bookmarks.length === 0}>View</Button>
    </Tooltip>
  </div>

  {#if error}
    <div class="status-pad">
      <Notice tone="bad">{error}</Notice>
    </div>
  {:else if bookmarks == null}
    <EmptyState title="Loading bookmarks…" />
  {:else if bookmarks.length === 0}
    <EmptyState title="This report has no bookmarks." />
  {/if}

  <ul role="tree" aria-label="Bookmarks">
    {#each sections as section, i (i)}
      {#if section.group != null}
        {@const key = `${i}:${section.group}`}
        <li
          ondragover={(e) => { if (dragName) e.preventDefault() }}
          ondrop={(e) => {
            e.preventDefault()
            if (dragName && section.groupId && onreorder) {
              const ids = [...section.items.map((x) => x.name).filter((id) => id !== dragName), dragName]
              onreorder(ids, section.groupId)
            }
            dragName = null
          }}
        >
          <Tooltip text={`Bookmark group ${section.group}`} placement="left">
            <TreeRow
              level={0}
              expandable
              expanded={!closed[key]}
              icon="folder"
              ontoggle={() => (closed = { ...closed, [key]: !closed[key] })}
              onclick={() => (closed = { ...closed, [key]: !closed[key] })}
            >
              <Text role="body-strong" truncate>{section.group}</Text>
              {#snippet trailing()}
                {#if canEdit && section.groupId}
                  <Tooltip text="Ungroup bookmarks">
                    <IconButton icon="close" label={`Ungroup ${section.group}`} size="sm" onclick={(e) => { e.stopPropagation(); if (section.groupId) onungroup?.(section.groupId) }} />
                  </Tooltip>
                {/if}
              {/snippet}
            </TreeRow>
          </Tooltip>
          {#if !closed[key]}
            <ul role="group" aria-label={section.group}>
              {#each section.items as b (b.name)}
                <li>{@render row(b, 1)}</li>
              {/each}
            </ul>
          {/if}
        </li>
      {:else}
        {#each section.items as b (b.name)}
          <li>{@render row(b, 0)}</li>
        {/each}
      {/if}
    {/each}
  </ul>

  {#if menu}
    <Menu items={menu.items} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
  {/if}
</div>

{#snippet row(b: BookmarkOut, depth: number)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="bm-row"
    draggable={canEdit}
    ondragstart={() => (dragName = b.name)}
    ondragover={(e) => { if (dragName && dragName !== b.name) e.preventDefault() }}
    ondrop={(e) => handleDropOnBookmark(e, b)}
  >
    <Tooltip text={detail(b)} placement="left">
      <TreeRow
        level={depth}
        icon="bookmarks"
        selected={active === b.name}
        onclick={() => onapply(b.name)}
        oncontextmenu={(e) => openBookmarkMenu(e, b)}
      >
        <Text truncate>{b.displayName}</Text>
        {#snippet trailing()}
          {#if canEdit}
            <span class="bm-row-actions">
              <IconButton icon="chevronUp" label={`Move ${b.displayName} up`} size="sm" onclick={(e) => { e.stopPropagation(); moveBookmark(b, -1) }} />
              <IconButton icon="chevronDown" label={`Move ${b.displayName} down`} size="sm" onclick={(e) => { e.stopPropagation(); moveBookmark(b, 1) }} />
              <IconButton icon="more" label={`Options for ${b.displayName}`} size="sm" onclick={(e) => openBookmarkMenu(e, b)} />
            </span>
          {/if}
        {/snippet}
      </TreeRow>
    </Tooltip>
  </div>
{/snippet}

{#if addOpen}
  <Dialog title="Add bookmark" width={460} onclose={() => (addOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); if (addName.trim()) { oncreate?.(addName.trim()); addOpen = false } }}>
      <TextField ariaLabel="Bookmark name" placeholder="Bookmark name" bind:value={addName} />
    </form>

    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (addOpen = false)}>Cancel</Button>
        <Button
          variant="primary"
          disabled={!addName.trim()}
          onclick={() => {
            if (addName.trim()) {
              oncreate?.(addName.trim())
              addOpen = false
            }
          }}
        >
          Add
        </Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

{#if renameOpen}
  <Dialog title="Rename bookmark" width={460} onclose={() => (renameOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); const t = renameTarget ?? active; if (t && renameVal.trim()) { onrename?.(t, renameVal.trim()); renameOpen = false } }}>
      <TextField ariaLabel="New name" placeholder="New name" bind:value={renameVal} />
    </form>

    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (renameOpen = false)}>Cancel</Button>
        <Button
          variant="primary"
          disabled={!renameVal.trim()}
          onclick={() => {
            const t = renameTarget ?? active
            if (t && renameVal.trim()) {
              onrename?.(t, renameVal.trim())
              renameOpen = false
            }
          }}
        >
          Rename
        </Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

{#if groupOpen}
  <Dialog title="Group bookmarks" width={460} onclose={() => (groupOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); const names = (bookmarks ?? []).filter((b) => !b.group).map((b) => b.name); if (groupName.trim() && names.length > 0) { ongroup?.(groupName.trim(), active ? [active] : names.slice(0, 2)); groupOpen = false } }}>
      <TextField ariaLabel="Group name" placeholder="Group name" bind:value={groupName} />
    </form>

    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (groupOpen = false)}>Cancel</Button>
        <Button
          variant="primary"
          disabled={!groupName.trim()}
          onclick={() => {
            const names = (bookmarks ?? []).filter((b) => !b.group).map((b) => b.name)
            if (groupName.trim() && names.length > 0) {
              ongroup?.(groupName.trim(), active ? [active] : names.slice(0, 2))
              groupOpen = false
            }
          }}
        >
          Create group
        </Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

<style>
  .bookmarks {
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-inline);
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .bm-form {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .bm-row-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .status-pad {
    padding: var(--dc-space-pad-regular);
  }

  ul {
    margin: var(--dc-space-gap-inline) 0 0;
    padding: 0;
    list-style: none;
  }

  ul ul {
    margin: 0;
  }

  .bookmarks :global(.dc-tooltip-trigger),
  .bookmarks :global(.dc-tree-row) {
    width: 100%;
  }
</style>
