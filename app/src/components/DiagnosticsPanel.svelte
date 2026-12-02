<script lang="ts">
  import { EmptyState, Icon, IconButton, Link, Tab, TabStrip, Tooltip, type IconName } from '../lib/craft'
  import type { DetectionDto, DiagnosticDto, SeverityDto } from '../lib/bindings'

  let {
    diagnostics,
    detection,
    onselect,
    onclose,
  }: {
    diagnostics: DiagnosticDto[]
    detection: DetectionDto | null
    onselect: (id: number) => void
    onclose: () => void
  } = $props()

  let tab = $state<'diagnostics' | 'detection'>('diagnostics')

  const SEVERITY: Record<SeverityDto, { icon: IconName; rank: number }> = {
    error: { icon: 'error', rank: 0 },
    warning: { icon: 'warning', rank: 1 },
    info: { icon: 'info', rank: 2 },
  }

  const sorted = $derived([...diagnostics].sort((a, b) => SEVERITY[a.severity].rank - SEVERITY[b.severity].rank))
</script>

<section class="diagnostics-panel" aria-label="Diagnostics">
  <header>
    <div class="tabs-wrap">
      <TabStrip ariaLabel="Diagnostics">
        <Tab selected={tab === 'diagnostics'} onclick={() => (tab = 'diagnostics')}>
          Diagnostics ({diagnostics.length})
        </Tab>
        <Tab selected={tab === 'detection'} onclick={() => (tab = 'detection')}>
          Detection
        </Tab>
      </TabStrip>
    </div>
    <Tooltip text="Close (Esc)" placement="left">
      <IconButton icon="close" label="Close diagnostics" size="sm" onclick={onclose} />
    </Tooltip>
  </header>

  <div class="body">
    {#if tab === 'diagnostics'}
      {#if sorted.length === 0}
        <EmptyState title="No diagnostics: the file was read without problems." />
      {:else}
        <table>
          <thead>
            <tr><th>Severity</th><th>Code</th><th>Message</th><th>Origin</th></tr>
          </thead>
          <tbody>
            {#each sorted as d, i (i)}
              <tr class={d.severity}>
                <td class="sev"><Icon name={SEVERITY[d.severity].icon} size="sm" /> {d.severity}</td>
                <td class="mono">{d.code}</td>
                <td>
                  {#if d.objectId != null}
                    {@const objectId = d.objectId}
                    <Tooltip text="Show the object in Properties">
                      <Link size="sm" onclick={() => onselect(objectId)}>{d.message}</Link>
                    </Tooltip>
                  {:else}
                    {d.message}
                  {/if}
                </td>
                <td class="mono origin" title={d.origin ?? ''}>{d.origin ?? ''}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else if detection}
      <dl class="detection">
        <dt>Format</dt>
        <dd>{detection.label} <span class="muted mono">({detection.format}, {detection.confidence})</span></dd>
        {#if detection.pbipFile}
          <dt>Project file</dt>
          <dd class="mono">{detection.pbipFile}</dd>
        {/if}
        <dt>Entries</dt>
        <dd>{detection.entryCount}</dd>
        {#each detection.semanticModels as m (m.path)}
          <dt>Semantic model</dt>
          <dd><span class="mono">{m.path || '.'}</span> <span class="muted">({m.flavour}{m.detail ? `, ${m.detail}` : ''})</span></dd>
        {/each}
        {#each detection.reports as r (r.path)}
          <dt>Report</dt>
          <dd><span class="mono">{r.path || '.'}</span> <span class="muted">({r.flavour}{r.detail ? `, ${r.detail}` : ''})</span></dd>
        {/each}
        <dt>Signals</dt>
        <dd>
          <ul>
            {#each detection.signals as s, i (i)}<li>{s}</li>{/each}
          </ul>
        </dd>
        {#if detection.parts.length > 0}
          <dt>Parts</dt>
          <dd>
            <ul>
              {#each detection.parts as p (p.path)}<li><span class="mono">{p.path}</span> <span class="muted">{p.kind}</span></li>{/each}
            </ul>
          </dd>
        {/if}
      </dl>
    {/if}
  </div>
</section>

<style>
  .diagnostics-panel {
    --dc-const-diagnostics-h: 220px; /* const: altura fixa do painel inferior de diagnósticos */
    display: flex;
    flex-direction: column;
    height: var(--dc-const-diagnostics-h);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    background-color: var(--dc-surface-panel);
  }

  header {
    display: flex;
    align-items: center;
    padding: 0 var(--dc-space-pad-control) 0 var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
  }

  .tabs-wrap {
    flex: 1;
    min-width: 0;
  }

  .tabs-wrap :global(.dc-tab-strip) {
    border-bottom: 0;
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  th,
  td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
    vertical-align: top;
  }

  th {
    position: sticky;
    top: 0;
    z-index: var(--dc-layer-sticky);
    background-color: var(--dc-surface-panel);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .sev {
    white-space: nowrap;
    text-transform: capitalize;
  }

  tr.error .sev {
    color: var(--dc-status-bad-fg);
  }

  tr.warning .sev {
    color: var(--dc-status-warn-fg);
  }

  .mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .origin {
    --dc-const-diagnostics-origin-w: 360px; /* const: largura máxima da coluna de origem */
    max-width: var(--dc-const-diagnostics-origin-w);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .muted {
    color: var(--dc-text-muted);
  }

  .detection {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-section);
    margin: 0;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .detection dt {
    color: var(--dc-text-muted);
  }

  .detection dd {
    margin: 0;
  }

  .detection ul {
    margin: 0;
    padding-left: var(--dc-space-pad-roomy);
  }
</style>
