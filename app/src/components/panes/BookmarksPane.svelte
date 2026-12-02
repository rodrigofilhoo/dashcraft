<script lang="ts">
  import { Button, EmptyState, Notice, Text, Tooltip, TreeRow } from '../../lib/craft'
  import type { BookmarkOut } from '../../lib/backend'

  // Bookmarks pane in reading view: the report's bookmarks and groups in pane order; a click
  // applies one, View starts the slideshow. Adding and updating bookmarks is authoring (M20.3).
  let {
    bookmarks,
    error = null,
    active = null,
    onapply,
    onview,
  }: {
    bookmarks: BookmarkOut[] | null
    error?: string | null
    active?: string | null
    onapply: (name: string) => void
    onview: () => void
  } = $props()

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

<style>
  .bookmarks {
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .toolbar {
    display: flex;
    gap: var(--dc-space-gap-inline);
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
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
