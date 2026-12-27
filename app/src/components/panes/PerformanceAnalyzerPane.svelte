<script lang="ts">
  import { Badge, Button, EmptyState, Icon, Text } from '../../lib/craft'
  import type { RenderedPage } from '../../lib/backend'
  import type { CanvasVisualOut } from '../../lib/ops.gen'

  export interface PerfSnapshot {
    id: number
    timestamp: string
    pageName: string
    durationMs: number
    visuals: Array<{
      name: string
      title: string
      visualType: string
      queryMs: number
      renderMs: number
      totalMs: number
      error: string | null
    }>
  }

  let {
    rendered = null,
    paused = false,
    recording = false,
    ontogglerecording,
    onrefreshvisuals,
    onclear,
  }: {
    rendered?: RenderedPage | null
    paused?: boolean
    recording?: boolean
    ontogglerecording?: () => void
    onrefreshvisuals?: () => void
    onclear?: () => void
  } = $props()

  let snapshots = $state<PerfSnapshot[]>([])
  let expandedVisual = $state<string | null>(null)
  let lastGen = $state<number | null>(null)

  $effect(() => {
    if (!recording || !rendered) return
    if (rendered.generation === lastGen) return
    lastGen = rendered.generation
    const visuals = (rendered.visuals ?? [])
      .filter((v: CanvasVisualOut) => !v.hidden)
      .map((v: CanvasVisualOut) => {
        const queryMs = Math.round(((v.queryMicros ?? 0) / 1000) * 100) / 100
        const renderMs = Math.round(((v.renderMicros ?? 0) / 1000) * 100) / 100
        return {
          name: v.name,
          title: v.title || v.visualType || v.name,
          visualType: v.visualType,
          queryMs,
          renderMs,
          totalMs: Math.round((queryMs + renderMs) * 100) / 100,
          error: v.error ?? null,
        }
      })
      .sort((a, b) => b.totalMs - a.totalMs)

    snapshots = [
      {
        id: rendered.generation,
        timestamp: new Date().toLocaleTimeString(),
        pageName: rendered.pageDisplayName || rendered.page,
        durationMs: rendered.durationMs ?? 0,
        visuals,
      },
      ...snapshots.slice(0, 19),
    ]
  })

  function clearAll() {
    snapshots = []
    expandedVisual = null
    onclear?.()
  }

  function exportJson() {
    const payload = JSON.stringify({ exportedAt: new Date().toISOString(), snapshots }, null, 2)
    const blob = new Blob([payload], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `dashcraft-performance-${Date.now()}.json`
    a.click()
    URL.revokeObjectURL(url)
  }

  const latest = $derived(snapshots[0] ?? null)
</script>

<div class="perf-pane">
  <div class="toolbar">
    <Button
      size="sm"
      variant={recording ? 'primary' : 'secondary'}
      onclick={() => ontogglerecording?.()}
    >
      <Icon name={recording ? 'pause' : 'play'} size="sm" />
      {recording ? 'Stop' : 'Start recording'}
    </Button>
    <Button size="sm" variant="secondary" onclick={() => onrefreshvisuals?.()}>
      <Icon name="refresh" size="sm" />
      Refresh visuals
    </Button>
    <Button size="sm" variant="subtle" disabled={snapshots.length === 0} onclick={clearAll}>
      Clear
    </Button>
    <Button size="sm" variant="subtle" disabled={snapshots.length === 0} onclick={exportJson}>
      Export
    </Button>
  </div>

  {#if paused}
    <div class="banner">
      <Badge tone="warn">Visuals paused</Badge>
      <Text role="label" shade="muted">Click Refresh visuals to record timings.</Text>
    </div>
  {/if}

  {#if !latest}
    <EmptyState
      icon="performance"
      title={recording ? 'Interact with or refresh visuals to record timings.' : 'Click Start recording to capture DAX query and render timings.'}
    />
  {:else}
    <div class="summary">
      <Text role="label" shade="muted">
        {latest.pageName} · {latest.timestamp} · Page total: {latest.durationMs} ms
      </Text>
    </div>

    <div class="list">
      {#each latest.visuals as v (v.name)}
        {@const open = expandedVisual === v.name}
        <div class="row">
          <div class="row-head">
            <Button
              size="sm"
              variant="subtle"
              ariaExpanded={open}
              onclick={() => (expandedVisual = open ? null : v.name)}
            >
              <span class="title">
                <Icon name={open ? 'chevronDown' : 'chevron'} size="sm" />
                <Text role="body-strong" truncate>{v.title}</Text>
              </span>
            </Button>
            <span class="ms">
              <Text role="mono">{v.totalMs.toFixed(1)} ms</Text>
            </span>
          </div>
          {#if open}
            <div class="details">
              <div class="metric">
                <Text role="label" shade="muted">DAX query</Text>
                <Text role="mono">{v.queryMs.toFixed(2)} ms</Text>
              </div>
              <div class="metric">
                <Text role="label" shade="muted">Visual display</Text>
                <Text role="mono">{v.renderMs.toFixed(2)} ms</Text>
              </div>
              <div class="metric">
                <Text role="label" shade="muted">Visual type</Text>
                <Text role="mono">{v.visualType}</Text>
              </div>
              {#if v.error}
                <Text role="label" shade="muted">{v.error}</Text>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .perf-pane {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control);
    height: 100%;
    overflow: auto;
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
  .banner {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-panel);
  }
  .summary {
    padding: 0 var(--dc-space-gap-tight);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .row {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-sunken);
  }
  .row-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
  }
  .title {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    flex: 1;
  }
  .ms {
    flex-shrink: 0;
  }
  .details {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-panel);
  }
  .metric {
    display: flex;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }
</style>
