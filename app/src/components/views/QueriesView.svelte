<script lang="ts">
  import CodeView from '../CodeView.svelte'
  import { EmptyState, ListRow, SearchField, Text, Tooltip, type IconName } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { QUERY_SECTIONS, queryItems, type QueryItem, type SelectedId } from '../../lib/model'

  // Read-only M queries, parameters and DAX expressions. M evaluation (pbi-m) arrives in M2.
  let {
    tree,
    selected,
    onselect,
  }: { tree: ModelTreeDto | null; selected: SelectedId; onselect: (id: number) => void } = $props()

  const items = $derived(tree ? queryItems(tree) : [])
  const sections = $derived(
    QUERY_SECTIONS.map((section) => ({ section, items: items.filter((i) => i.section === section) })).filter(
      (s) => s.items.length > 0,
    ),
  )
  let filter = $state('')
  const q = $derived(filter.trim().toLowerCase())
  const visible = (item: QueryItem) => !q || item.name.toLowerCase().includes(q) || item.code.toLowerCase().includes(q)
  const current = $derived(items.find((i) => i.id === selected) ?? items[0] ?? null)

  const ICONS: Record<QueryItem['section'], IconName> = {
    'M queries': 'query',
    Parameters: 'parameter',
    'Measures (DAX)': 'measure',
    'Calculated columns (DAX)': 'calcColumn',
    'Calculated tables (DAX)': 'calcTable',
    Other: 'queries',
  }
</script>

<div class="queries-view">
  <nav class="query-list" aria-label="Queries and expressions">
    <div class="search-box">
      <SearchField size="sm" placeholder="Filter by name or text" bind:value={filter} ariaLabel="Filter queries" />
    </div>
    {#if items.length === 0}
      <EmptyState icon="queries" title={tree ? 'No M queries or DAX expressions.' : 'Open a file to see its queries.'} />
    {/if}
    {#each sections as { section, items: sectionItems } (section)}
      {@const shown = sectionItems.filter(visible)}
      {#if shown.length > 0}
        <h3 class="section-heading">
          <Text role="body-strong">{section}</Text>
          <Text role="label" shade="muted">[{shown.length}]</Text>
        </h3>
        {#each shown as item (item.id)}
          <Tooltip text={item.subtitle} placement="right">
            <ListRow selected={current?.id === item.id} icon={ICONS[item.section]} onclick={() => onselect(item.id)}>
              {item.name}
            </ListRow>
          </Tooltip>
        {/each}
      {/if}
    {/each}
  </nav>
  <section class="query-body">
    {#if current}
      <header>
        <h3><Text role="heading">{current.name}</Text></h3>
        <Text role="label" shade="muted">{current.subtitle}</Text>
      </header>
      <div class="code">
        {#key current.id}
          <CodeView text={current.code} language={current.language} />
        {/key}
      </div>
    {:else}
      <EmptyState icon="queries" title="Nothing selected." />
    {/if}
  </section>
</div>

<style>
  .queries-view {
    --dc-const-queries-nav-w: 250px; /* const: largura da coluna de consultas e expressões */
    display: grid;
    grid-template-columns: var(--dc-const-queries-nav-w) minmax(0, 1fr);
    height: 100%;
    background: var(--dc-surface-panel);
  }

  .query-list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding-bottom: var(--dc-space-gap-section);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-chrome);
    overflow: auto;
  }

  .query-list :global(.dc-tooltip-trigger) {
    display: block;
    width: 100%;
  }

  .search-box {
    margin: var(--dc-space-pad-segment) var(--dc-space-pad-segment) var(--dc-space-pad-chip);
  }

  .section-heading {
    margin: 0;
    padding: var(--dc-space-pad-segment) var(--dc-space-gap-section) var(--dc-space-pad-chip);
    display: flex;
    align-items: baseline;
    gap: var(--dc-space-gap-inline);
  }

  .query-body {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .query-body header {
    padding: var(--dc-space-pad-chip) var(--dc-space-gap-section) var(--dc-space-pad-regular);
  }

  .query-body header h3 {
    margin: 0;
    padding: var(--dc-space-pad-control) 0 var(--dc-space-gap-tight);
  }

  .code {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    margin: 0 var(--dc-space-gap-section) var(--dc-space-gap-section);
  }
</style>
