<script module lang="ts">
  export interface StatusZoom {
    /** Percent (100 = actual size). */
    percent: number
    min?: number
    max?: number
    onzoom: (percent: number) => void
    onfit: () => void
    fitTitle: string
  }

  export interface DataStatus {
    label: string
    title: string
    tone: 'ok' | 'warn' | 'error' | 'none'
    onclick?: () => void
  }
</script>

<script lang="ts">
  import { Icon, IconButton, Slider, StatusBar as CraftStatusBar, StatusItem, Text, Tooltip } from '../../lib/craft'
  import type { DocumentSummary } from '../../lib/bindings'
  import { plural } from '../../lib/format'

  // Desktop status bar: view-specific text on the left ("Page 1 of 2", "Table: …"), then
  // DashCraft's extras (status message, data state, diagnostics) kept unobtrusive, and the zoom
  // slider with the percentage and "Fit to page" on the right.
  let {
    text,
    message,
    isError = false,
    summary,
    data,
    zoom,
    version,
    hasBackend,
    diagnosticsOpen,
    ontoggleDiagnostics,
  }: {
    text: string
    message: string
    isError?: boolean
    summary: DocumentSummary | null
    data: DataStatus | null
    zoom: StatusZoom | null
    version: string
    hasBackend: boolean
    diagnosticsOpen: boolean
    ontoggleDiagnostics: () => void
  } = $props()

  const diag = $derived(summary?.diagnostics)
  const diagTotal = $derived(diag ? diag.errors + diag.warnings + diag.infos : 0)

  const STEPS = [10, 25, 50, 75, 100, 125, 150, 200, 300, 400]

  function step(dir: 1 | -1) {
    if (!zoom) return
    const p = Math.round(zoom.percent)
    const next = dir > 0 ? STEPS.find((s) => s > p) : [...STEPS].reverse().find((s) => s < p)
    zoom.onzoom(next ?? p)
  }
</script>

<CraftStatusBar>
  {#if text}
    <span class="text"><Text role="label" truncate>{text}</Text></span>
  {/if}
  <span class="message" class:error={isError} role="status" aria-live="polite" title={message}>
    {message}
  </span>
  {#if data}
    <Tooltip text={data.title} placement="top">
      <StatusItem
        tone={data.tone === 'error' ? 'bad' : data.tone === 'ok' ? 'good' : data.tone === 'warn' ? 'warn' : 'neutral'}
        onclick={data.onclick}
      >
        <span class="dot {data.tone}" aria-hidden="true"></span>
        {data.label}
      </StatusItem>
    </Tooltip>
  {/if}
  {#if summary && diag}
    <Tooltip
      text={`${summary.formatLabel} · ${summary.fileName}\n${plural(diagTotal, 'diagnostic')}: ${plural(diag.errors, 'error')}, ${plural(diag.warnings, 'warning')}, ${diag.infos} info — click to ${diagnosticsOpen ? 'hide' : 'show'}`}
      placement="top"
    >
      <StatusItem active={diagnosticsOpen} ariaPressed={diagnosticsOpen} onclick={ontoggleDiagnostics}>
        <span class="diag-count" class:err={diag.errors > 0}><Icon name="error" size="sm" /> {diag.errors}</span>
        <span class="diag-count" class:warn={diag.warnings > 0}><Icon name="warning" size="sm" /> {diag.warnings}</span>
        <span class="diag-count"><Icon name="info" size="sm" /> {diag.infos}</span>
      </StatusItem>
    </Tooltip>
  {/if}
  {#if !hasBackend}
    <Tooltip text="Running in a plain browser: IPC, dialogs and drag-and-drop are disabled." placement="top">
      <StatusItem tone="warn">Browser preview</StatusItem>
    </Tooltip>
  {/if}
  {#if zoom}
    <span class="zoom">
      <Tooltip text="Zoom out" placement="top">
        <IconButton icon="subtract" label="Zoom out" size="sm" onclick={() => step(-1)} />
      </Tooltip>
      <div class="zoom-slider">
        <Slider
          min={zoom.min ?? 10}
          max={zoom.max ?? 400}
          step={1}
          value={Math.round(zoom.percent)}
          oninput={(v) => zoom?.onzoom(v)}
          ariaLabel="Zoom"
        />
      </div>
      <Tooltip text="Zoom in" placement="top">
        <IconButton icon="add" label="Zoom in" size="sm" onclick={() => step(1)} />
      </Tooltip>
      <span class="pct">{Math.round(zoom.percent)}%</span>
      <Tooltip text={zoom.fitTitle} placement="top">
        <IconButton icon="fitPage" label={zoom.fitTitle} size="sm" onclick={zoom.onfit} />
      </Tooltip>
    </span>
  {:else}
    <span class="version"><Text role="label" shade="faint">DashCraft {version}</Text></span>
  {/if}
</CraftStatusBar>

<style>
  .text {
    flex: none;
    max-width: 50%;
    margin-right: var(--dc-space-gap-section);
    overflow: hidden;
  }

  .message {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    color: var(--dc-text-muted);
    text-overflow: ellipsis;
  }

  .message.error {
    color: var(--dc-status-bad-fg);
  }

  .dot {
    width: var(--dc-size-handle-md);
    height: var(--dc-size-handle-md);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-text-disabled);
  }

  .dot.ok {
    background-color: var(--dc-accent-strong);
  }

  .dot.warn {
    background-color: var(--dc-brand-yellow);
  }

  .dot.error {
    background-color: var(--dc-status-bad-solid);
  }

  .diag-count {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .err {
    color: var(--dc-status-bad-fg);
  }

  .warn {
    color: var(--dc-status-warn-fg);
  }

  .zoom {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    margin-left: var(--dc-space-gap-section);
  }

  .zoom-slider {
    width: var(--dc-size-length-track);
  }

  .pct {
    --dc-const-zoom-pct-w: 40px; /* const: largura fixa para porcentagem de zoom tabular */
    min-width: var(--dc-const-zoom-pct-w);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .version {
    margin-left: var(--dc-space-gap-item);
  }
</style>
