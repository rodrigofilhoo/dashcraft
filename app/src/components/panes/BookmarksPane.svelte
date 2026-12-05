<script lang="ts">
  import { Button, Dialog, EmptyState, Notice, Text, TextField, Tooltip, TreeRow } from '../../lib/craft'
  import type { BookmarkOut } from '../../lib/backend'

  // Bookmarks pane: view & apply bookmarks + authoring (Add, Update, Rename, Delete, Group).
  let {
    bookmarks,
    error = null,
    active = null,
    canEdit = false,
    onapply,
    onview,
    oncreate,
    onupdate,
    onrename,
    ondelete,
    ongroup,
  }: {
    bookmarks: BookmarkOut[] | null
    error?: string | null
    active?: string | null
    canEdit?: boolean
    onapply: (name: string) => void
    onview: () => void
    oncreate?: (displayName: string) => void
    onupdate?: (bookmark: string) => void
    onrename?: (bookmark: string, newName: string) => void
    ondelete?: (bookmark: string) => void
    ongroup?: (groupName: string, bookmarks: string[]) => void
  } = $props()

  let addOpen = $state(false)
  let addName = $state('')
  let renameOpen = $state(false)
  let renameVal = $state('')
  let groupOpen = $state(false)
  let groupName = $state('')

  interface Section {
    group: string | null
    items: BookmarkOut[]
  }

  // Consecutive bookmarks of the same group form one section, as in the pane.
  const sections = $derived.by((): Section[] => {
    const out: Section[] = []
    for (const b of bookmarks ?? []) {
      const group = b.group ?? null
      const last = out.at(-1)
      if (last && group != null && last.group === group) last.items.push(b)
      else out.push({ group, items: [b] })
    }
    return out
  })

  let closed = $state<Record<string, boolean>>({})

  function detail(b: BookmarkOut): string {
    const parts = [b.pageDisplayName ? `Shows ${b.pageDisplayName}` : 'Keeps the current page']
    const kinds = [b.data ? 'Data' : null, b.display ? 'Display' : null].filter(Boolean)
    parts.push(kinds.length > 0 ? kinds.join(' and ') : 'Neither data nor display')
    if (b.targetVisuals.length > 0) parts.push(`${b.targetVisuals.length} selected visual${b.targetVisuals.length === 1 ? '' : 's'} only`)
    return parts.join(' · ')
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
      <Tooltip text="Rename selected bookmark">
        <Button size="sm" variant="subtle" disabled={!active} onclick={() => { renameVal = active ?? ''; renameOpen = true }}>Rename</Button>
      </Tooltip>
      <Tooltip text="Delete selected bookmark">
        <Button size="sm" variant="subtle" disabled={!active} onclick={() => active && ondelete?.(active)}>Delete</Button>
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
        <li>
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
</div>

{#snippet row(b: BookmarkOut, depth: number)}
  <Tooltip text={detail(b)} placement="left">
    <TreeRow
      level={depth}
      icon="bookmarks"
      selected={active === b.name}
      onclick={() => onapply(b.name)}
    >
      {b.displayName}
    </TreeRow>
  </Tooltip>
{/snippet}

{#if addOpen}
  <Dialog title="Add bookmark" onclose={() => (addOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); if (addName.trim()) { oncreate?.(addName.trim()); addOpen = false } }}>
      <TextField ariaLabel="Bookmark name" placeholder="Bookmark name" bind:value={addName} />
      <div class="bm-actions">
        <Button variant="secondary" onclick={() => (addOpen = false)}>Cancel</Button>
        <Button variant="primary" type="submit">Add</Button>
      </div>
    </form>
  </Dialog>
{/if}

{#if renameOpen}
  <Dialog title="Rename bookmark" onclose={() => (renameOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); if (active && renameVal.trim()) { onrename?.(active, renameVal.trim()); renameOpen = false } }}>
      <TextField ariaLabel="New name" placeholder="New name" bind:value={renameVal} />
      <div class="bm-actions">
        <Button variant="secondary" onclick={() => (renameOpen = false)}>Cancel</Button>
        <Button variant="primary" type="submit">Rename</Button>
      </div>
    </form>
  </Dialog>
{/if}

{#if groupOpen}
  <Dialog title="Group bookmarks" onclose={() => (groupOpen = false)}>
    <form class="bm-form" onsubmit={(e) => { e.preventDefault(); const names = (bookmarks ?? []).filter((b) => !b.group).map((b) => b.name); if (groupName.trim() && names.length > 0) { ongroup?.(groupName.trim(), active ? [active] : names.slice(0, 2)); groupOpen = false } }}>
      <TextField ariaLabel="Group name" placeholder="Group name" bind:value={groupName} />
      <div class="bm-actions">
        <Button variant="secondary" onclick={() => (groupOpen = false)}>Cancel</Button>
        <Button variant="primary" type="submit">Create group</Button>
      </div>
    </form>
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
    --dc-const-bm-min-w: 320px; /* const: largura mínima do diálogo de bookmark */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    min-width: var(--dc-const-bm-min-w);
  }

  .bm-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-item);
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
