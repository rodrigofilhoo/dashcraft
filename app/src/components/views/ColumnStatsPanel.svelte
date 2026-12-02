<script lang="ts">
  import { Button, Icon, IconButton, Notice, Spinner, Text, Tooltip } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { ColumnStats, GridColumn } from '../../lib/backend'
  import { dataTypeLabel } from '../../lib/data'

  // Column statistics for the selected grid column (computed by the engine on the whole table,
  // not on the filtered rows).
  let {
    table,
    column,
    version,
    onclose,
    onparsepeople,
    onstats,
  }: {
    table: string
    column: GridColumn
    version: number
    onclose: () => void
    onparsepeople: (column: string) => void
    /** The loaded statistics (status bar: "Column: X (N distinct values)"). */
    onstats?: (stats: ColumnStats | null) => void
  } = $props()

  let stats = $state.raw<ColumnStats | null>(null)
  let error = $state<string | null>(null)
  let loading = $state(false)
  let seq = 0

  $effect(() => {
    const [t, c] = [table, column.name]
    void version
    const mine = ++seq
    loading = true
    error = null
    void backend.columnStats(t, c).then((result) => {
      if (mine !== seq) return
      loading = false
      if (result.ok) {
        stats = result.value
      } else {
        stats = null
        error = result.error
      }
      onstats?.(stats)
    })
  })

  const pct = (n: number, of: number) => (of > 0 ? ` (${((100 * n) / of).toFixed(1)}%)` : '')
</script>

<aside class="stats" aria-label={`Statistics of ${column.name}`}>
  <header>
    <Icon name="stats" size="sm" />
    <h3 title={column.name}><Text role="title" truncate>{column.name}</Text></h3>
    <Tooltip text="Close statistics">
      <IconButton icon="close" label="Close statistics" size="sm" iconSize="sm" onclick={onclose} />
    </Tooltip>
  </header>
  <dl>
    <dt>Type</dt>
    <dd>{dataTypeLabel(column.dataType)} <span class="mono muted">{column.dataType}</span></dd>
    {#if column.sourceName && column.sourceName !== column.name}
      <dt>Source</dt>
      <dd class="mono">{column.sourceName}</dd>
    {/if}
    {#if column.formatString}
      <dt>Format</dt>
      <dd class="mono">{column.formatString}</dd>
    {/if}
  </dl>
  {#if error}
    <Notice tone="bad">{error}</Notice>
  {:else if stats}
    <dl class="numbers" class:stale={loading}>
      <dt>Rows</dt>
      <dd>{stats.rows.toLocaleString()}</dd>
      <dt>Count</dt>
      <dd>{stats.count.toLocaleString()}</dd>
      <dt>Blanks</dt>
      <dd>{stats.blanks.toLocaleString()}<span class="muted">{pct(stats.blanks, stats.rows)}</span></dd>
      <dt>Distinct</dt>
      <dd>{stats.distinct.toLocaleString()}</dd>
      <dt>Min</dt>
      <dd class="value" class:blank={stats.min.isBlank} title={stats.min.text}>{stats.min.isBlank ? '(Blank)' : stats.min.text}</dd>
      <dt>Max</dt>
      <dd class="value" class:blank={stats.max.isBlank} title={stats.max.text}>{stats.max.isBlank ? '(Blank)' : stats.max.text}</dd>
    </dl>
    <Text role="label" shade="muted">Whole table; the grid filter does not apply.</Text>
  {:else if loading}
    <div class="loading-row">
      <Spinner size="sm" label="Computing" />
      <Text role="label" shade="muted">Computing…</Text>
    </div>
  {/if}
  {#if column.dataType === 'string' && column.kind !== 'derived'}
    <div class="action-row">
      <Tooltip text="Preview parsing people-picker lists into “First Last; …” names">
        <Button variant="secondary" size="sm" icon="people" onclick={() => onparsepeople(column.name)}>
          Parse people field…
        </Button>
      </Tooltip>
    </div>
  {/if}
</aside>

<style>
  .stats {
    --dc-const-stats-w: 240px; /* const: largura fixa do painel de estatísticas da coluna */
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    width: var(--dc-const-stats-w);
    padding: var(--dc-space-pad-regular) var(--dc-space-gap-section) var(--dc-space-gap-section);
    overflow: auto;
    border-left: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-panel);
    font-size: var(--dc-type-body-size);
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
  }

  h3 {
    flex: 1;
    min-width: 0;
    margin: 0;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--dc-space-gap-tight) var(--dc-space-pad-segment);
    margin: 0;
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .numbers dd {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .numbers.stale {
    opacity: 0.55;
  }

  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .blank {
    color: var(--dc-text-faint);
    font-style: italic;
  }

  .mono {
    font-family: var(--dc-type-mono-family);
  }

  .muted {
    color: var(--dc-text-muted);
  }

  .loading-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
  }

  .action-row {
    display: flex;
    align-items: flex-start;
  }
</style>
