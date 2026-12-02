<script lang="ts">
  import { EmptyState, Icon, Tab, TabStrip, Text, Tooltip, TreeRow } from '../../lib/craft'
  import type { PageDto, VisualDto } from '../../lib/bindings'
  import { visualKind } from '../../lib/visuals'

  // Selection pane (read-only): the page's visuals and groups in layer order (top first), with
  // their visibility; click to select. "Tab order" lists them in reading order instead.
  let { page, selectedId, onselect }: { page: PageDto | null; selectedId: number | null; onselect: (id: number) => void } = $props()

  let order = $state<'layer' | 'tab'>('layer')

  const label = (v: VisualDto) => v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label

  interface Row {
    visual: VisualDto
    depth: number
  }

  const rows = $derived.by((): Row[] => {
    if (!page) return []
    const sorted = [...page.visuals].sort((a, b) =>
      order === 'layer' ? b.position.z - a.position.z : a.position.y - b.position.y || a.position.x - b.position.x,
    )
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
</script>

<div class="selection">
  <div class="subtabs">
    <TabStrip ariaLabel="Selection order">
      <Tab selected={order === 'layer'} onclick={() => (order = 'layer')}>Layer order</Tab>
      <Tab selected={order === 'tab'} onclick={() => (order = 'tab')}>Tab order</Tab>
    </TabStrip>
  </div>
  {#if rows.length === 0}
    <EmptyState title={page ? 'No visuals on this page.' : 'No page.'} />
  {/if}
  <ul role="tree" aria-label="Visuals">
    {#each rows as { visual: v, depth } (v.id)}
      <li>
        <Tooltip text={`${label(v)} (${v.visualType})`} placement="left">
          <TreeRow
            level={depth}
            icon={visualKind(v.visualType).icon}
            selected={selectedId === v.id}
            onclick={() => onselect(v.id)}
          >
            <Text shade={v.hidden ? 'faint' : 'normal'} truncate>{label(v)}</Text>
            {#snippet trailing()}
              <Tooltip text={v.hidden ? 'Hidden' : 'Visible'}>
                <span class="eye"><Icon name={v.hidden ? 'hidden' : 'eye'} size="sm" /></span>
              </Tooltip>
            {/snippet}
          </TreeRow>
        </Tooltip>
      </li>
    {/each}
  </ul>
</div>

<style>
  .selection {
    padding: 0 0 var(--dc-space-pad-regular);
  }

  .subtabs {
    padding: 0 var(--dc-space-pad-regular);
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

  .eye {
    display: inline-flex;
    color: var(--dc-text-muted);
  }
</style>
