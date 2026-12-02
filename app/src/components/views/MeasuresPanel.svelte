<script lang="ts">
  import {
    Badge,
    Button,
    Checkbox,
    EmptyState,
    Icon,
    Notice,
    Select,
    Spacer,
    Spinner,
    Text,
    Tooltip,
  } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { FilterSpec, MeasureValue, PageDto, ReportDto } from '../../lib/backend'
  import { filterSummary } from '../../lib/data'

  // Measures panel (DashCraft extra, docked under the report canvas, collapsed by default): every
  // model measure evaluated by pbi-dax, by default in the canvas's filter context (report and
  // page filters plus the slicer selections and the cross-filter, so the values follow the
  // cards), or under the report's (and page's) filters only, or unfiltered. The values also
  // feed the Data pane's measure tooltips (`onvalues`).
  let {
    report,
    page,
    version,
    loaded,
    onselect,
    onvalues,
    canvasFilters = null,
  }: {
    report: ReportDto | null
    page: PageDto | null
    /** Bumped whenever table data changes. */
    version: number
    /** Some table has data (otherwise every measure is blank). */
    loaded: boolean
    onselect: (id: number) => void
    onvalues?: (measures: MeasureValue[]) => void
    /** The canvas's effective filters (report + page filters, slicers, cross-filter). */
    canvasFilters?: FilterSpec | null
  } = $props()

  type Scope = 'none' | 'report' | 'page' | 'canvas'

  let scope = $state<Scope>('canvas')
  let collapsed = $state(true)
  let showHidden = $state(false)
  let measures = $state.raw<MeasureValue[] | null>(null)
  let applied = $state.raw<FilterSpec | null>(null)
  let error = $state<string | null>(null)
  let loading = $state(false)
  let seq = 0

  const shown = $derived((measures ?? []).filter((m) => showHidden || !m.hidden))
  const hiddenCount = $derived((measures ?? []).filter((m) => m.hidden).length)
  const errors = $derived((measures ?? []).filter((m) => m.error != null).length)
  const scopeOptions = $derived([
    { value: 'none', label: 'None (whole model)' },
    { value: 'report', label: 'Report filters', disabled: !report },
    { value: 'page', label: 'Report + page filters', disabled: !page },
    { value: 'canvas', label: 'As on the canvas (+ slicers, selection)', disabled: !page },
  ])

  $effect(() => {
    const s = scope
    const reportId = report?.id ?? null
    const pageId = s === 'page' || s === 'canvas' ? (page?.id ?? null) : null
    const canvas = s === 'canvas' ? canvasFilters : null
    void version
    void evaluate(s, reportId, pageId, canvas)
  })

  async function evaluate(s: Scope, reportId: number | null, pageId: number | null, canvas: FilterSpec | null) {
    const mine = ++seq
    loading = true
    let spec: FilterSpec | null = canvas
    // Until the canvas has rendered, its filters are the report + page filters.
    if (!spec && s !== 'none' && reportId != null) {
      const filters = await backend.reportFilters(reportId, s === 'report' ? null : pageId)
      if (mine !== seq) return
      if (!filters.ok) {
        loading = false
        error = filters.error
        return
      }
      spec = filters.value
    }
    const result = await backend.measures(spec)
    if (mine !== seq) return
    loading = false
    if (result.ok) {
      measures = result.value
      applied = spec
      error = null
      onvalues?.(result.value)
    } else if (result.kind !== 'cancelled') {
      error = result.error
    }
  }

  function tooltip(m: MeasureValue): string {
    const head = m.error ? `⚠ ${m.error}${m.unsupported ? ' (not supported yet)' : ''}` : `${m.name} = ${m.formatted || '(Blank)'}`
    return [head, `${m.table}[${m.name}]${m.formatString ? ` · format ${m.formatString}` : ''}`, '', m.dax].join('\n')
  }
</script>

<section class="kpis" class:collapsed aria-label="Measures">
  <header>
    <Tooltip text={collapsed ? 'Show measures' : 'Hide measures'}>
      <Button variant="subtle" size="sm" ariaExpanded={!collapsed} onclick={() => (collapsed = !collapsed)}>
        <span class="chev" class:open={!collapsed}><Icon name="chevron" size="sm" /></span>
        <Icon name="measure" size="sm" />
        <Text role="body-strong">Measures</Text>
        {#if measures}<Text role="label" shade="muted">{shown.length}</Text>{/if}
      </Button>
    </Tooltip>
    {#if errors > 0}
      <Tooltip text={`${errors} measure(s) failed`}>
        <Badge tone="warn" size="sm">
          <Icon name="warning" size="sm" />
          <span>{errors}</span>
        </Badge>
      </Tooltip>
    {/if}
    <div class="scope">
      <Text role="label" shade="muted">Filter</Text>
      <Select
        size="sm"
        ariaLabel="Filter context of the measures"
        options={scopeOptions}
        value={scope}
        onchange={(v) => (scope = v as Scope)}
      />
    </div>
    {#if applied}
      <span class="applied">
        {#each applied.filters as f, i (i)}
          <Tooltip text={filterSummary(f)}>
            <Badge tone="neutral" size="sm">
              <code class="filter-code">{filterSummary(f)}</code>
            </Badge>
          </Tooltip>
        {:else}
          <Text role="label" shade="muted">no translatable filters</Text>
        {/each}
        {#each applied.unsupported as u, i (i)}
          <Tooltip text={`${u.kind} filter${u.field ? ` on ${u.field}` : ''} not applied: ${u.reason}`}>
            <Badge tone="warn" size="sm">
              <Icon name="warning" size="sm" />
              <span>{u.field ?? u.name}</span>
            </Badge>
          </Tooltip>
        {/each}
      </span>
    {/if}
    <Spacer />
    {#if loading}<Spinner size="sm" label="Evaluating" />{/if}
    {#if hiddenCount > 0}
      <Checkbox bind:checked={showHidden}>Hidden ({hiddenCount})</Checkbox>
    {/if}
  </header>
  {#if !collapsed}
    <div class="cards" class:stale={loading}>
      {#if error}
        <div class="state-row" role="alert">
          <Notice tone="bad">{error}</Notice>
        </div>
      {:else if measures && measures.length === 0}
        <div class="state-row">
          <EmptyState icon="measure" title="The model has no measures." />
        </div>
      {:else}
        {#if measures && !loaded}
          <div class="state-row">
            <Notice tone="info">No data loaded yet: use <strong>Refresh</strong> to compute the values.</Notice>
          </div>
        {/if}
        {#each shown as m (`${m.table}[${m.name}]`)}
          <Tooltip text={tooltip(m)}>
            <div class="card" class:failed={m.error != null} class:hidden-measure={m.hidden}>
              <Button variant="secondary" onclick={() => m.id != null && onselect(m.id)}>
                <span class="name">{m.name}</span>
                {#if m.error}
                  <span class="value warn"><Icon name="warning" size="sm" /> {m.unsupported ? 'Unsupported' : 'Error'}</span>
                {:else if !m.formatted}
                  <span class="value blank">(Blank)</span>
                {:else}
                  <span class="value">{m.formatted}</span>
                {/if}
              </Button>
            </div>
          </Tooltip>
        {/each}
      {/if}
    </div>
  {/if}
</section>

<style>
  .kpis {
    --dc-const-header-min-h: 32px; /* const: altura mínima da barra de medidas */
    --dc-const-cards-max-h: 168px; /* const: altura máxima do painel expansível de cartões */
    --dc-const-card-min-w: 120px; /* const: largura mínima do cartão de medida */
    --dc-const-card-max-w: 220px; /* const: largura máxima do cartão de medida */
    --dc-const-filter-max-w: 280px; /* const: largura máxima do badge de filtro aplicado */
    flex: none;
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-panel);
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    min-height: var(--dc-const-header-min-h);
    padding: var(--dc-space-gap-tight) var(--dc-space-gap-section);
    font-size: var(--dc-type-body-size);
  }

  .chev {
    display: inline-flex;
  }

  .chev :global(svg) {
    transition: transform var(--dc-motion-outline) var(--dc-motion-outline-ease);
  }

  .chev.open :global(svg) {
    transform: rotate(90deg);
  }

  .scope {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
  }

  .applied {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
  }

  .filter-code {
    max-width: var(--dc-const-filter-max-w);
    overflow: hidden;
    font-family: var(--dc-type-mono-family);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-item);
    max-height: var(--dc-const-cards-max-h);
    overflow: auto;
    padding: var(--dc-space-pad-chip) var(--dc-space-gap-section) var(--dc-space-pad-segment);
  }

  .cards.stale {
    opacity: 0.6;
  }

  .state-row {
    width: 100%;
  }

  .card :global(.dc-button) {
    flex-direction: column;
    align-items: flex-start;
    gap: var(--dc-space-gap-tight);
    min-width: var(--dc-const-card-min-w);
    max-width: var(--dc-const-card-max-w);
    height: auto;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-left: var(--dc-stroke-heavy) solid var(--dc-brand-yellow);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-panel);
    text-align: left;
  }

  .card :global(.dc-button:hover:not(:disabled)) {
    background: var(--dc-state-hover);
  }

  .card.failed :global(.dc-button) {
    border-left-color: var(--dc-status-bad-fg);
  }

  .card.hidden-measure {
    opacity: 0.6;
  }

  .name {
    max-width: 100%;
    overflow: hidden;
    color: var(--dc-text-muted);
    font-size: var(--dc-type-label-size);
    font-weight: var(--dc-type-label-weight);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value {
    max-width: 100%;
    overflow: hidden;
    font-size: var(--dc-type-heading-size);
    line-height: var(--dc-type-heading-line);
    font-weight: var(--dc-type-heading-weight);
    font-variant-numeric: tabular-nums;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value.warn {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    color: var(--dc-status-bad-fg);
    font-size: var(--dc-type-title-size);
    line-height: var(--dc-type-title-line);
  }

  .value.blank {
    color: var(--dc-text-faint);
    font-size: var(--dc-type-title-size);
    line-height: var(--dc-type-title-line);
    font-style: italic;
    font-weight: var(--dc-type-body-weight);
  }
</style>
