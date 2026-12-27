<script lang="ts">
  import { Button, EmptyState, Icon, IconButton, Menu, Tab, TabStrip, Text, TextField, Tooltip, TreeRow, type MenuEntry } from '../../lib/craft'
  import type { PageDto, VisualDto } from '../../lib/bindings'
  import { visualKind } from '../../lib/visuals'

  let {
    page,
    selectedId,
    canEdit = false,
    onselect,
    onsetvisibility,
    onrename,
    onsetzorder,
    onsettaborder,
    onmoveintree,
    ongroup,
    onungroup,
    onmergegroups,
    ondeletevisual,
  }: {
    page: PageDto | null
    selectedId: number | null
    canEdit?: boolean
    onselect: (id: number) => void
    onsetvisibility?: (visualIds: number[], hidden: boolean) => Promise<void> | void
    onrename?: (visualId: number, displayName: string) => Promise<void> | void
    onsetzorder?: (orderedVisualIds: number[]) => Promise<void> | void
    onsettaborder?: (opts: { orderedVisualIds?: number[]; entries?: { visualId: number; tabOrder: number }[]; resetByPosition?: boolean }) => Promise<void> | void
    onmoveintree?: (visualIds: number[], targetGroupId: number | null, merge?: boolean) => Promise<void> | void
    ongroup?: (visualIds: number[]) => Promise<void> | void
    onungroup?: (groupId: number) => Promise<void> | void
    onmergegroups?: (visualIds: number[]) => Promise<void> | void
    ondeletevisual?: (visualId: number) => Promise<void> | void
  } = $props()

  let order = $state<'layer' | 'tab'>('layer')
  let multiSelected = $state<number[]>([])
  let renamingId = $state<number | null>(null)
  let renameValue = $state('')
  let dragId = $state<number | null>(null)
  let menu = $state<{ items: MenuEntry[]; x: number; y: number } | null>(null)

  const label = (v: VisualDto) => v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label

  const activeSelection = $derived.by(() => {
    const set = new Set(multiSelected)
    if (selectedId != null) set.add(selectedId)
    return Array.from(set)
  })

  interface Row {
    visual: VisualDto
    depth: number
  }

  const rows = $derived.by((): Row[] => {
    if (!page) return []
    const sorted = [...page.visuals].sort((a, b) => {
      if (order === 'layer') return b.position.z - a.position.z
      const ta = a.tabOrder ?? Number.MAX_SAFE_INTEGER
      const tb = b.tabOrder ?? Number.MAX_SAFE_INTEGER
      return ta - tb || a.position.y - b.position.y || a.position.x - b.position.x
    })
    if (order === 'tab') {
      return sorted.filter((v) => !v.isGroup).map((v) => ({ visual: v, depth: 0 }))
    }
    const byGroup = new Map<string, VisualDto[]>()
    for (const v of sorted) if (v.parentGroup) byGroup.set(v.parentGroup, [...(byGroup.get(v.parentGroup) ?? []), v])
    const out: Row[] = []
    const seen = new Set<number>()
    const add = (v: VisualDto, depth: number) => {
      if (seen.has(v.id) || depth > 16) return
      seen.add(v.id)
      out.push({ visual: v, depth })
      if (v.isGroup) for (const child of byGroup.get(v.name) ?? []) add(child, depth + 1)
    }
    const names = new Set(page.visuals.map((v) => v.name))
    for (const v of sorted) if (!v.parentGroup || !names.has(v.parentGroup)) add(v, 0)
    for (const v of sorted) add(v, 0)
    return out
  })

  function handleRowClick(e: MouseEvent, v: VisualDto) {
    if (e.metaKey || e.ctrlKey) {
      const exists = activeSelection.includes(v.id)
      multiSelected = exists ? activeSelection.filter((id) => id !== v.id) : [...activeSelection, v.id]
    } else {
      multiSelected = [v.id]
      onselect(v.id)
    }
  }

  function startRename(v: VisualDto) {
    if (!canEdit) return
    renamingId = v.id
    renameValue = label(v)
  }

  function commitRename(v: VisualDto) {
    const next = renameValue.trim()
    renamingId = null
    if (next && next !== label(v)) void onrename?.(v.id, next)
  }

  function moveRow(v: VisualDto, delta: -1 | 1) {
    if (!page) return
    const ids = rows.map((r) => r.visual.id)
    const idx = ids.indexOf(v.id)
    const target = idx + delta
    if (idx < 0 || target < 0 || target >= ids.length) return
    const next = [...ids]
    const [moved] = next.splice(idx, 1)
    next.splice(target, 0, moved)
    if (order === 'layer') void onsetzorder?.(next)
    else void onsettaborder?.({ orderedVisualIds: next })
  }

  function handleDrop(e: DragEvent, target: VisualDto) {
    e.preventDefault()
    if (!canEdit || dragId == null || dragId === target.id || !page) {
      dragId = null
      return
    }
    const sourceId = dragId
    dragId = null
    if (order === 'layer' && target.isGroup) {
      void onmoveintree?.([sourceId], target.id, false)
      return
    }
    const ids = rows.map((r) => r.visual.id)
    const fromIdx = ids.indexOf(sourceId)
    const toIdx = ids.indexOf(target.id)
    if (fromIdx < 0 || toIdx < 0) return
    const next = [...ids]
    const [moved] = next.splice(fromIdx, 1)
    next.splice(toIdx, 0, moved)
    if (order === 'layer') void onsetzorder?.(next)
    else void onsettaborder?.({ orderedVisualIds: next })
  }

  function toggleSkipTab(v: VisualDto) {
    const skipped = (v.tabOrder ?? 0) < 0
    const nextTab = skipped ? rows.findIndex((r) => r.visual.id === v.id) * 5 : -1
    void onsettaborder?.({ entries: [{ visualId: v.id, tabOrder: nextTab }] })
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (!canEdit || !page) return
    const mod = e.ctrlKey || e.metaKey
    if (e.key === 'F2' && selectedId != null) {
      const v = page.visuals.find((x) => x.id === selectedId)
      if (v) {
        e.preventDefault()
        startRename(v)
      }
    } else if (mod && e.shiftKey && e.key.toLowerCase() === 'g' && selectedId != null) {
      const v = page.visuals.find((x) => x.id === selectedId)
      if (v?.isGroup) {
        e.preventDefault()
        void onungroup?.(v.id)
      }
    } else if (mod && e.key.toLowerCase() === 'g' && activeSelection.length >= 2) {
      e.preventDefault()
      void ongroup?.(activeSelection)
    } else if (mod && e.key.toLowerCase() === 'm' && activeSelection.length >= 2) {
      e.preventDefault()
      void onmergegroups?.(activeSelection)
    } else if (e.key === 'Delete' && selectedId != null && renamingId == null) {
      e.preventDefault()
      void ondeletevisual?.(selectedId)
    }
  }

  function openContextMenu(e: MouseEvent, v: VisualDto) {
    if (!canEdit) return
    e.preventDefault()
    const sel = activeSelection.includes(v.id) ? activeSelection : [v.id]
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: 'Group', icon: 'dataGroups', shortcut: 'Ctrl+G', enabled: sel.length >= 2, onclick: () => void ongroup?.(sel) },
        { label: 'Ungroup', icon: 'dataGroups', shortcut: 'Ctrl+Shift+G', enabled: v.isGroup, onclick: () => void onungroup?.(v.id) },
        { label: 'Merge groups', icon: 'dataGroups', shortcut: 'Ctrl+M', enabled: sel.length >= 2, onclick: () => void onmergegroups?.(sel) },
        ...(v.parentGroup ? [{ label: 'Move out of group', onclick: () => void onmoveintree?.([v.id], null, false) }] : []),
        { separator: true, label: '' },
        { label: v.hidden ? 'Show' : 'Hide', icon: v.hidden ? 'eye' : 'hidden', onclick: () => void onsetvisibility?.([v.id], !v.hidden) },
        { label: 'Bring forward', icon: 'chevronUp', onclick: () => moveRow(v, -1) },
        { label: 'Send backward', icon: 'chevronDown', onclick: () => moveRow(v, 1) },
        { separator: true, label: '' },
        { label: 'Rename', shortcut: 'F2', onclick: () => startRename(v) },
        { label: 'Delete', icon: 'close', shortcut: 'Del', onclick: () => void ondeletevisual?.(v.id) },
      ],
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="selection" role="region" aria-label="Selection pane" onkeydown={handleKeyDown}>
  <div class="subtabs">
    <TabStrip ariaLabel="Selection order">
      <Tab selected={order === 'layer'} onclick={() => (order = 'layer')}>Layer order</Tab>
      <Tab selected={order === 'tab'} onclick={() => (order = 'tab')}>Tab order</Tab>
    </TabStrip>
  </div>

  {#if page && page.visuals.length > 0 && canEdit}
    <div class="toolbar">
      {#if order === 'layer'}
        <Button size="sm" variant="subtle" onclick={() => void onsetvisibility?.(page.visuals.map((v) => v.id), false)}>Show all</Button>
        <Button size="sm" variant="subtle" onclick={() => void onsetvisibility?.(page.visuals.map((v) => v.id), true)}>Hide all</Button>
      {:else}
        <Button size="sm" variant="secondary" onclick={() => void onsettaborder?.({ resetByPosition: true })}>Order by position</Button>
      {/if}
    </div>
  {/if}

  {#if rows.length === 0}
    <EmptyState title={page ? 'No visuals on this page.' : 'No page.'} />
  {/if}

  <ul role="tree" aria-label="Visuals">
    {#each rows as { visual: v, depth }, idx (v.id)}
      {@const skippedTab = (v.tabOrder ?? 0) < 0}
      {@const groupHidden = v.effectivelyHidden && !v.hidden}
      <li
        draggable={canEdit}
        ondragstart={() => (dragId = v.id)}
        ondragover={(e) => { if (dragId != null && dragId !== v.id) e.preventDefault() }}
        ondrop={(e) => handleDrop(e, v)}
        oncontextmenu={(e) => openContextMenu(e, v)}
      >
        {#if renamingId === v.id}
          <div class="rename-row">
            <TextField
              size="sm"
              ariaLabel="Rename visual"
              bind:value={renameValue}
              onkeydown={(e) => {
                if (e.key === 'Enter') commitRename(v)
                else if (e.key === 'Escape') (renamingId = null)
              }}
              onblur={() => commitRename(v)}
            />
          </div>
        {:else}
          <Tooltip text={`${label(v)} (${v.visualType})${groupHidden ? ' — Hidden by group' : ''}`} placement="left">
            <TreeRow
              level={depth}
              icon={visualKind(v.visualType).icon}
              selected={activeSelection.includes(v.id)}
              onclick={(e) => handleRowClick(e, v)}
              ondblclick={() => startRename(v)}
            >
              <Text shade={v.effectivelyHidden || (order === 'tab' && skippedTab) ? 'faint' : 'normal'} truncate>
                {label(v)}
              </Text>
              {#snippet trailing()}
                <span class="row-actions">
                  {#if canEdit}
                    <IconButton icon="chevronUp" label="Move up" size="sm" disabled={idx === 0} onclick={(e) => { e.stopPropagation(); moveRow(v, -1) }} />
                    <IconButton icon="chevronDown" label="Move down" size="sm" disabled={idx === rows.length - 1} onclick={(e) => { e.stopPropagation(); moveRow(v, 1) }} />
                    {#if order === 'tab'}
                      <Tooltip text={skippedTab ? 'Skipped from tab order (click to include)' : 'Included in tab order (click to skip)'}>
                        <IconButton
                          icon={skippedTab ? 'hidden' : 'eye'}
                          label={skippedTab ? 'Include in tab order' : 'Skip from tab order'}
                          size="sm"
                          pressed={skippedTab}
                          onclick={(e) => { e.stopPropagation(); toggleSkipTab(v) }}
                        />
                      </Tooltip>
                    {:else}
                      <Tooltip text={v.hidden ? 'Hidden (click to show)' : groupHidden ? 'Hidden by parent group' : 'Visible (click to hide)'}>
                        <IconButton
                          icon={v.hidden || groupHidden ? 'hidden' : 'eye'}
                          label={v.hidden ? `Show ${label(v)}` : `Hide ${label(v)}`}
                          size="sm"
                          pressed={v.hidden}
                          onclick={(e) => { e.stopPropagation(); void onsetvisibility?.([v.id], !v.hidden) }}
                        />
                      </Tooltip>
                    {/if}
                  {:else}
                    <Tooltip text={v.hidden ? 'Hidden' : groupHidden ? 'Hidden by group' : 'Visible'}>
                      <span class="eye"><Icon name={v.hidden || groupHidden ? 'hidden' : 'eye'} size="sm" /></span>
                    </Tooltip>
                  {/if}
                </span>
              {/snippet}
            </TreeRow>
          </Tooltip>
        {/if}
      </li>
    {/each}
  </ul>

  {#if menu}
    <Menu items={menu.items} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
  {/if}
</div>

<style>
  .selection {
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .subtabs {
    padding: 0 var(--dc-space-pad-regular);
  }

  .toolbar {
    display: flex;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular) 0;
  }

  ul {
    margin: var(--dc-space-gap-inline) 0 0;
    padding: 0;
    list-style: none;
  }

  .selection ul :global(.dc-tooltip-trigger),
  .selection ul :global(.dc-tree-row) {
    width: 100%;
  }

  .rename-row {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-regular);
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .eye {
    display: inline-flex;
    color: var(--dc-text-muted);
  }
</style>
