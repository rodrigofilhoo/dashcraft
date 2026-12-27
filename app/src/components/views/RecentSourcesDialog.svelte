<script lang="ts">
  import { Button, Dialog, DialogFooter, EmptyState, SearchField, Text, Tooltip } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'
  import type { RecentSourceEntry } from '../../lib/ops.gen'

  let {
    open = $bindable(false),
    sources = [],
    onconnect,
    onupdated,
  }: {
    open?: boolean
    sources?: RecentSourceEntry[]
    onconnect?: (source: RecentSourceEntry) => void
    onupdated?: (sources: RecentSourceEntry[]) => void
  } = $props()

  let filter = $state('')
  const q = $derived(filter.trim().toLowerCase())
  const visible = $derived(
    sources.filter(
      (s) =>
        !q ||
        s.title.toLowerCase().includes(q) ||
        s.path.toLowerCase().includes(q) ||
        s.kind.toLowerCase().includes(q),
    ),
  )

  async function removeOne(id: string) {
    const res = await runOp('data.recentSources.remove', { id })
    onupdated?.(res.sources)
  }

  async function clearAll() {
    const res = await runOp('data.recentSources.clear', {})
    onupdated?.(res.sources)
  }
</script>

{#if open}
<Dialog title="Recent sources" width={620} onclose={() => (open = false)}>
  <div class="recent-dlg">
    <div class="top-bar">
      <SearchField size="sm" placeholder="Filter recent sources" bind:value={filter} ariaLabel="Filter recent sources" />
      {#if sources.length > 0}
        <Button size="sm" variant="secondary" onclick={() => void clearAll()}>Clear all</Button>
      {/if}
    </div>

    {#if visible.length === 0}
      <EmptyState icon="recent" title={sources.length === 0 ? 'No recent data sources yet.' : 'No matching sources.'} />
    {:else}
      <ul class="src-list">
        {#each visible as s (s.id)}
          <li class="src-row">
            <Tooltip text={s.tooltip} placement="top">
              <div class="src-info">
                <Text role="body-strong">{s.title}</Text>
                <Text role="label" shade="muted">{s.kind.toUpperCase()} · {s.path}</Text>
              </div>
            </Tooltip>
            <div class="src-actions">
              <Button
                size="sm"
                variant="primary"
                onclick={() => {
                  open = false
                  onconnect?.(s)
                }}
              >
                Connect
              </Button>
              <Button size="sm" variant="secondary" onclick={() => void removeOne(s.id)}>Remove</Button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </div>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)}>Close</Button>
    </DialogFooter>
  {/snippet}
</Dialog>
{/if}

<style>
  .recent-dlg {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .src-list {
    --dc-const-recent-list-h: 320px; /* const: altura máxima da lista de fontes recentes */
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: var(--dc-const-recent-list-h);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .src-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .src-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
  }

  .src-actions {
    display: flex;
    gap: var(--dc-space-gap-tight);
    flex-shrink: 0;
  }
</style>
