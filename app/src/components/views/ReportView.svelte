<script lang="ts">
  import { EmptyState, Icon, Link, Tooltip } from '../../lib/craft'
  import MeasuresPanel from './MeasuresPanel.svelte'
  import ReportCanvas from './ReportCanvas.svelte'
  import type { CanvasAction, FilterDto, FilterSpec, MeasureValue, PageDto, RenderedPage, ReportDto, VisualDto } from '../../lib/backend'
  import { fieldTooltip } from '../../lib/model'
  import type { ZoomMode } from '../../lib/shell'
  import { visualKind } from '../../lib/visuals'

  // Report view centre: the gray canvas surround with the page (ReportCanvas: the rendered,
  // interactive page, scaled per View → Page view or the status bar zoom), the DashCraft "Outline"
  // alternative, and the Measures panel docked at the bottom (DashCraft extra: every measure under
  // the canvas's filters, slicers and cross-filter, or the report / page filters only).
  let {
    report,
    page,
    selectedVisualId,
    onselectvisual,
    onselect,
    zoomMode,
    zoomPercent,
    onzoom,
    onzoomrequest,
    canvasMode,
    filters,
    dataVersion,
    dataLoaded,
    hasMeasures,
    onmeasures,
    canvasIncoming = null,
    canvasFilters = null,
    formatPainterActive = false,
    formatPainterSourceVisual = null,
    canPasteVisual = false,
    canEditReport = false,
    oncanvasrendered,
    oncanvasaction,
    oncanvaserror,
    onformatpainterapply,
    onformatpaintercancel,
    onvisualcontextaction,
  }: {
    report: ReportDto | null
    page: PageDto | null
    selectedVisualId: number | null
    onselectvisual: (id: number | null) => void
    /** Selects any object (Properties / formula bar). */
    onselect: (id: number) => void
    zoomMode: ZoomMode
    /** Used with `zoomMode = custom`. */
    zoomPercent: number
    /** Reports the effective zoom in percent (after fitting). */
    onzoom: (percent: number) => void
    /** Ctrl/⌘ + wheel asks for a custom zoom (percent). */
    onzoomrequest: (percent: number) => void
    canvasMode: 'wireframe' | 'outline'
    filters: FilterSpec | null
    dataVersion: number
    dataLoaded: boolean
    hasMeasures: boolean
    onmeasures: (values: MeasureValue[]) => void
    /** A canvas render made outside the canvas (Reset to default, Filters pane). */
    canvasIncoming?: RenderedPage | null
    /** The canvas's effective filters (report + page filters, slicers, cross-filter). */
    canvasFilters?: FilterSpec | null
    formatPainterActive?: boolean
    formatPainterSourceVisual?: string | null
    canPasteVisual?: boolean
    canEditReport?: boolean
    oncanvasrendered?: (page: RenderedPage) => void
    oncanvasaction?: (action: CanvasAction) => void
    oncanvaserror?: (message: string) => void
    onformatpainterapply?: (visual: VisualDto) => void
    onformatpaintercancel?: () => void
    onvisualcontextaction?: (action: 'cut' | 'copy' | 'paste' | 'formatPainter' | 'delete', visual: VisualDto | null) => void
  } = $props()

  const PAD = 24
  let viewportWidth = $state(0)
  let viewportHeight = $state(0)
  let surround = $state<HTMLDivElement | null>(null)

  const zoom = $derived.by(() => {
    if (!page || page.width <= 0 || page.height <= 0) return 1
    const w = Math.max(50, viewportWidth - 2 * PAD)
    const h = Math.max(50, viewportHeight - 2 * PAD)
    switch (zoomMode) {
      case 'fitPage':
        return Math.max(0.1, Math.min(w / page.width, h / page.height))
      case 'fitWidth':
        return Math.max(0.1, (w - 12) / page.width)
      case 'actual':
        return 1
      case 'custom':
        return Math.max(0.1, zoomPercent / 100)
    }
  })

  $effect(() => {
    if (viewportWidth > 0) onzoom(zoom * 100)
  })

  /** Ctrl/⌘ + wheel zooms the canvas, as in Desktop (a non-passive listener, to stop scrolling). */
  $effect(() => {
    const el = surround
    if (!el) return
    const wheel = (event: WheelEvent) => {
      if (!(event.ctrlKey || event.metaKey) || !page) return
      event.preventDefault()
      const factor = event.deltaY < 0 ? 1.1 : 1 / 1.1
      onzoomrequest(Math.max(10, Math.min(400, zoom * 100 * factor)))
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  })

  const outline = $derived(page ? [...page.visuals].sort((a, b) => a.position.y - b.position.y || a.position.x - b.position.x) : [])
  const label = (v: PageDto['visuals'][number]) => v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label
  const filterLabel = (f: FilterDto) => f.displayName ?? f.field ?? f.name
</script>

<div class="report-view">
  {#if !report}
    <div class="surround">
      <EmptyState
        icon="report"
        title="This file has no report pages. Use the Table, Model, DAX query or TMDL view."
      />
    </div>
  {:else if !page}
    <div class="surround">
      <EmptyState icon="report" title="The report has no pages." />
    </div>
  {:else if canvasMode === 'wireframe'}
    <div class="surround" class:fit={zoomMode === 'fitPage'} bind:clientWidth={viewportWidth} bind:clientHeight={viewportHeight} bind:this={surround}>
      <div class="pad">
        <ReportCanvas
          {report}
          {page}
          {zoom}
          {filters}
          {dataVersion}
          {selectedVisualId}
          {onselectvisual}
          incoming={canvasIncoming}
          {formatPainterActive}
          {formatPainterSourceVisual}
          {canPasteVisual}
          {canEditReport}
          onrendered={oncanvasrendered}
          onaction={oncanvasaction}
          onerror={oncanvaserror}
          {onformatpainterapply}
          {onformatpaintercancel}
          {onvisualcontextaction}
        />
      </div>
    </div>
  {:else}
    <div class="outline-scroll">
      <table class="outline">
        <thead>
          <tr><th>Visual</th><th>Position</th><th>Fields</th><th>Filters</th></tr>
        </thead>
        <tbody>
          {#each outline as v (v.id)}
            <tr class:selected={selectedVisualId === v.id} class:hidden-visual={v.hidden}>
              <td>
                <div class="visual-title-row">
                  <Tooltip text={label(v)}>
                    <span class="visual-link">
                      <Link
                        size="sm"
                        icon={visualKind(v.visualType).icon}
                        onclick={() => (formatPainterActive ? onformatpainterapply?.(v) : onselectvisual(v.id))}
                      >
                        <span class="visual-name">{label(v)}</span>
                      </Link>
                    </span>
                  </Tooltip>
                  {#if v.hidden}<Icon name="hidden" size="sm" title="Hidden" />{/if}
                </div>
                <span class="sub mono">{v.visualType}{v.parentGroup ? ' · grouped' : ''}</span>
              </td>
              <td class="mono nowrap">
                {Math.round(v.position.x)}, {Math.round(v.position.y)}
                <span class="sub muted">{Math.round(v.position.width)}×{Math.round(v.position.height)}</span>
              </td>
              <td class="fields-cell">
                {#each v.fields as f, i (i)}
                  <span class="field-row" title={fieldTooltip(f)}>
                    <span class="role">{f.role}</span>
                    <span class:renamed={f.renamed}>{f.displayName}</span>
                  </span>
                {/each}
              </td>
              <td class="filters-cell">
                {#each v.filters as f (f.id)}
                  <div class="filter-link">
                    <Tooltip text={f.summary}>
                      <Link size="sm" onclick={() => onselect(f.id)}>
                        <span class="mono">{filterLabel(f)}</span>
                      </Link>
                    </Tooltip>
                  </div>
                {/each}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="4">
                <EmptyState icon="report" title="No visuals on this page." />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  {#if hasMeasures}
    <MeasuresPanel {report} {page} version={dataVersion} loaded={dataLoaded} {onselect} onvalues={onmeasures} {canvasFilters} />
  {/if}
</div>

<style>
  .report-view {
    --dc-const-canvas-pad: 24px; /* const: preenchimento do entorno ao redor da página (alinhado com PAD) */
    --dc-const-fields-min-w: 200px; /* const: largura mínima da coluna de campos no outline */
    --dc-const-filters-min-w: 110px; /* const: largura mínima da coluna de filtros no outline */
    --dc-const-visual-max-w: 220px; /* const: largura máxima do nome do visual na tabela outline */
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--dc-surface-canvas);
  }

  .surround {
    flex: 1;
    min-height: 0;
    overflow: auto;
    background: var(--dc-surface-canvas);
  }

  .surround.fit {
    overflow: hidden;
  }

  .pad {
    display: flex;
    justify-content: center;
    align-items: flex-start;
    width: max-content;
    min-width: 100%;
    min-height: 100%;
    padding: var(--dc-const-canvas-pad);
  }

  .surround.fit .pad {
    align-items: center;
  }

  .outline-scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    background: var(--dc-surface-panel);
  }

  .outline {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-type-body-size);
  }

  .outline th,
  .outline td {
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
    vertical-align: top;
  }

  .outline th {
    position: sticky;
    top: 0;
    z-index: var(--dc-layer-sticky);
    background: var(--dc-surface-chrome);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .outline tr.selected {
    background: var(--dc-state-selected);
  }

  .hidden-visual {
    opacity: 0.6;
  }

  .visual-title-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .sub {
    display: block;
    color: var(--dc-text-faint);
    font-size: var(--dc-type-caption-size);
  }

  .muted {
    color: var(--dc-text-muted);
  }

  .fields-cell {
    min-width: var(--dc-const-fields-min-w);
  }

  .filters-cell {
    min-width: var(--dc-const-filters-min-w);
  }

  .field-row {
    display: block;
  }

  .role {
    margin-right: var(--dc-space-gap-inline);
    color: var(--dc-text-faint);
    font-size: var(--dc-type-caption-size);
  }

  .renamed {
    text-decoration: underline dotted var(--dc-text-faint);
  }

  .mono {
    font-family: var(--dc-type-mono-family);
  }

  .filter-link {
    display: block;
    font-size: var(--dc-type-caption-size);
  }

  .nowrap {
    white-space: nowrap;
  }

  .visual-link {
    display: inline-flex;
    max-width: var(--dc-const-visual-max-w);
    min-width: 0;
  }

  .visual-name {
    display: inline-block;
    max-width: var(--dc-const-visual-max-w);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
  }
</style>
