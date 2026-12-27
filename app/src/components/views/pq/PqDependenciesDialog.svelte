<script lang="ts">
  import {
    Badge,
    Button,
    Dialog,
    DialogFooter,
    EmptyState,
    IconButton,
    Text,
    Tooltip,
  } from '../../../lib/craft'
  import { runOp } from '../../../lib/pqHelpers'
  import type { QueryDepEdgeOut, QueryDepNodeOut } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
  }: {
    open?: boolean
    docId: string
  } = $props()

  let nodes = $state<QueryDepNodeOut[]>([])
  let edges = $state<QueryDepEdgeOut[]>([])
  let selectedId = $state<string | null>(null)
  let zoom = $state(1)
  let loading = $state(false)
  let error = $state<string | null>(null)

  $effect(() => {
    if (open && docId) {
      void loadDeps()
    }
  })

  async function loadDeps() {
    loading = true
    error = null
    try {
      const res = await runOp('query.dependencies', { docId })
      nodes = res.nodes
      edges = res.edges
      selectedId = res.nodes[0]?.id ?? null
      zoom = 1
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  const LAYER_ORDER: Record<string, number> = {
    dataSource: 0,
    parameter: 1,
    function: 1,
    expression: 2,
    table: 3,
  }

  interface PositionedNode extends QueryDepNodeOut {
    x: number
    y: number
  }

  const layout = $derived.by(() => {
    const colW = 220
    const rowH = 74
    const nodeW = 176
    const nodeH = 48
    const padX = 28
    const padY = 28

    const buckets: QueryDepNodeOut[][] = [[], [], [], []]
    for (const n of nodes) {
      const col = LAYER_ORDER[n.kind] ?? (n.loadEnabled ? 3 : 2)
      buckets[col]!.push(n)
    }

    const placed: PositionedNode[] = []
    const posMap = new Map<string, PositionedNode>()
    let maxRows = 1
    buckets.forEach((b, colIdx) => {
      if (b.length > maxRows) maxRows = b.length
      b.forEach((n, rowIdx) => {
        const pn: PositionedNode = {
          ...n,
          x: padX + colIdx * colW,
          y: padY + rowIdx * rowH,
        }
        placed.push(pn)
        posMap.set(n.id, pn)
      })
    })

    const width = Math.max(820, padX * 2 + 4 * colW - (colW - nodeW))
    const height = Math.max(360, padY * 2 + maxRows * rowH)
    return { placed, posMap, nodeW, nodeH, width, height }
  })

  const highlightedSet = $derived.by(() => {
    const set = new Set<string>()
    if (!selectedId) return set
    set.add(selectedId)
    for (const e of edges) {
      if (e.from === selectedId) set.add(e.to)
      if (e.to === selectedId) set.add(e.from)
    }
    return set
  })

  const selectedNode = $derived(nodes.find((n) => n.id === selectedId) ?? null)
</script>

{#if open}
<Dialog title="Query Dependencies" width={960} onclose={() => (open = false)}>
  <div class="deps-dlg">
    <div class="deps-toolbar">
      <div class="legend">
        <Badge tone="info" size="sm">Data Source</Badge>
        <Badge tone="neutral" size="sm">Parameter / Function</Badge>
        <Badge tone="warn" size="sm">Staging Query</Badge>
        <Badge tone="good" size="sm">Loaded Table</Badge>
      </div>
      <div class="zoom-ctrls">
        <Tooltip text="Zoom out">
          <IconButton size="sm" icon="zoomOut" label="Zoom out" onclick={() => (zoom = Math.max(0.5, zoom - 0.15))} />
        </Tooltip>
        <Text role="label" shade="muted">{Math.round(zoom * 100)}%</Text>
        <Tooltip text="Zoom in">
          <IconButton size="sm" icon="zoomIn" label="Zoom in" onclick={() => (zoom = Math.min(2, zoom + 0.15))} />
        </Tooltip>
        <Tooltip text="Reset zoom">
          <IconButton size="sm" icon="fitPage" label="Reset zoom" onclick={() => (zoom = 1)} />
        </Tooltip>
      </div>
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <div class="graph-wrap">
      {#if loading}
        <div class="msg-pad"><Text role="body" shade="muted">Building dependency graph…</Text></div>
      {:else if nodes.length === 0}
        <EmptyState icon="queries" title="No queries or data sources in this document." />
      {:else}
        <svg
          class="deps-svg"
          width={layout.width * zoom}
          height={layout.height * zoom}
          viewBox={`0 0 ${layout.width} ${layout.height}`}
        >
          <defs>
            <marker id="pq-dep-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
              <path d="M 0 1 L 10 5 L 0 9 z" fill="currentColor" />
            </marker>
          </defs>

          {#each edges as edge (`${edge.from}->${edge.to}`)}
            {@const fromN = layout.posMap.get(edge.from)}
            {@const toN = layout.posMap.get(edge.to)}
            {#if fromN && toN}
              {@const active = selectedId === edge.from || selectedId === edge.to}
              {@const x1 = fromN.x + layout.nodeW}
              {@const y1 = fromN.y + layout.nodeH / 2}
              {@const x2 = toN.x}
              {@const y2 = toN.y + layout.nodeH / 2}
              {@const cx = (x1 + x2) / 2}
              <path
                class="dep-edge"
                class:active
                d={`M ${x1} ${y1} C ${cx} ${y1}, ${cx} ${y2}, ${x2} ${y2}`}
                marker-end="url(#pq-dep-arrow)"
              />
            {/if}
          {/each}

          {#each layout.placed as node (node.id)}
            {@const isSel = selectedId === node.id}
            {@const isLinked = highlightedSet.has(node.id)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g
              class="dep-node"
              class:selected={isSel}
              class:linked={isLinked}
              role="button"
              tabindex="0"
              onclick={() => (selectedId = node.id)}
            >
              <rect x={node.x} y={node.y} width={layout.nodeW} height={layout.nodeH} />
              <text class="node-title" x={node.x + 10} y={node.y + 20}>
                {node.id.length > 22 ? `${node.id.slice(0, 21)}…` : node.id}
              </text>
              <text class="node-sub" x={node.x + 10} y={node.y + 36}>
                {node.kind}{node.queryGroup ? ` · ${node.queryGroup}` : ''}
              </text>
            </g>
          {/each}
        </svg>
      {/if}
    </div>

    {#if selectedNode}
      <div class="node-details">
        <Text role="body-strong">{selectedNode.id}</Text>
        <Text role="label" shade="muted">
          Kind: {selectedNode.kind} · Load enabled: {selectedNode.loadEnabled ? 'Yes' : 'No'}
          {#if selectedNode.sourceKind} · Source: {selectedNode.sourceKind}{/if}
          {#if selectedNode.sourcePath} ({selectedNode.sourcePath}){/if}
        </Text>
      </div>
    {/if}

    <DialogFooter>
      <Button variant="primary" onclick={() => (open = false)}>Close</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .deps-dlg {
    --dc-const-deps-w: 900px; /* const: largura do diálogo Query Dependencies */
    --dc-const-deps-h: 560px; /* const: altura do diálogo Query Dependencies */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-deps-w), 94vw);
    height: min(var(--dc-const-deps-h), 84vh);
  }

  .deps-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .legend,
  .zoom-ctrls {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .graph-wrap {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .msg-pad {
    padding: var(--dc-space-pad-regular);
  }

  .deps-svg {
    display: block;
    color: var(--dc-text-muted);
  }

  .dep-edge {
    fill: none;
    stroke: var(--dc-line-border);
    stroke-width: 1.5;
  }

  .dep-edge.active {
    stroke: var(--dc-accent-solid);
    stroke-width: 2.25;
  }

  .dep-node {
    cursor: pointer;
  }

  .dep-node rect {
    fill: var(--dc-surface-chrome);
    stroke: var(--dc-line-border);
    stroke-width: 1.25;
    rx: var(--dc-radius-control);
  }

  .dep-node.linked rect {
    stroke: var(--dc-accent-solid);
  }

  .dep-node.selected rect {
    fill: var(--dc-state-selected);
    stroke: var(--dc-accent-solid);
    stroke-width: 2;
  }

  .node-title {
    fill: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-label-size);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .node-sub {
    fill: var(--dc-text-muted);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
  }

  .node-details {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }
</style>
