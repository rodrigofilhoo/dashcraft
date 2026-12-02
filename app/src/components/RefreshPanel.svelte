<script lang="ts">
  import { Button, Disclosure, Icon, IconButton, Link, Notice, Progress, Spacer, Spinner, Text, Tooltip, type IconName } from '../lib/craft'
  import { kindLabel, runProgress, type RefreshEntry, type RefreshRun, type StepState } from '../lib/data'
  import { plural } from '../lib/format'

  // Refresh progress (per table, from `refresh-progress` events) and results: errors with their
  // hint and "Load CSV manually…" where the source can be replaced by a CSV.
  let {
    run,
    oncancel,
    onclose,
    onloadcsv,
    onselecttable,
  }: {
    run: RefreshRun
    oncancel: () => void
    onclose: () => void
    onloadcsv: (table: string, reason: string | null) => void
    onselecttable: (table: string) => void
  } = $props()

  const progress = $derived(runProgress(run))
  const failed = $derived(run.entries.filter((e) => e.state === 'error' || e.state === 'partial').length)
  const skipped = $derived(run.entries.filter((e) => e.state === 'skipped').length)
  const running = $derived(run.outcome === 'running')
  let showDiagnostics = $state(false)

  const ICON: Record<Exclude<StepState, 'running'>, { icon: IconName; label: string }> = {
    pending: { icon: 'info', label: 'Waiting' },
    notLoaded: { icon: 'info', label: 'Not loaded' },
    ok: { icon: 'check', label: 'Done' },
    partial: { icon: 'warning', label: 'Loaded, some calculated columns failed' },
    error: { icon: 'error', label: 'Failed' },
    skipped: { icon: 'warning', label: 'Skipped' },
  }

  const title = $derived.by(() => {
    switch (run.outcome) {
      case 'running':
        return run.cancelling ? 'Cancelling…' : `Refreshing… ${progress.done}/${progress.total || '?'}`
      case 'ok':
        return `Refreshed ${plural(run.entries.length, 'table')}`
      case 'failed':
        return `Refresh finished: ${plural(failed, 'table')} failed${skipped ? `, ${skipped} skipped` : ''}`
      case 'cancelled':
        return 'Refresh cancelled — the previous data is kept'
      case 'error':
        return 'Refresh failed'
    }
  })

  function seconds(ms: number | null): string {
    return ms == null ? '' : ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`
  }

  function detail(e: RefreshEntry): string {
    const parts = [e.kind ? kindLabel(e.kind) : null, e.rows != null ? `${e.rows.toLocaleString()} rows` : null, seconds(e.durationMs) || null]
    return parts.filter(Boolean).join(' · ')
  }
</script>

<section class="refresh-panel" aria-label="Refresh">
  <header>
    <Text role="title" as="strong" tone={run.outcome === 'failed' || run.outcome === 'error' ? 'bad' : 'default'}>
      {title}
    </Text>
    {#if run.durationMs != null && !running}
      <Text role="label" shade="muted">{seconds(run.durationMs)}</Text>
    {/if}
    <Spacer />
    <Tooltip text={running ? 'Hide (the refresh continues)' : 'Close'} placement="left">
      <IconButton icon="close" label="Close" size="sm" onclick={onclose} />
    </Tooltip>
  </header>
  {#if running}
    <div class="bar">
      <Progress value={progress.total ? progress.done : undefined} max={progress.total || 1} ariaLabel="Refresh progress" />
    </div>
  {/if}
  {#if run.error}
    <div class="call-error">
      <Notice tone="bad">{run.error}</Notice>
    </div>
  {/if}
  <ul>
    {#each run.entries as e (e.name)}
      <li class={e.state}>
        <span class="state" title={e.state === 'running' ? 'Running' : e.state === 'pending' && !running ? 'Not refreshed' : ICON[e.state].label}>
          {#if e.state === 'running'}
            <Spinner size="sm" />
          {:else}
            <Icon name={ICON[e.state].icon} size="sm" />
          {/if}
        </span>
        <span class="main">
          <Tooltip text="Show in the Data tab" placement="left">
            <Link size="sm" onclick={() => onselecttable(e.name)}><strong>{e.name}</strong></Link>
          </Tooltip>
          <span class="detail">
            <Text role="label" shade="muted">
              {detail(e)}{#if e.current}{detail(e) ? ' · ' : ''}computing [{e.current}]…{/if}
            </Text>
          </span>
          {#if e.message}
            <span class="message" title={e.message}>{e.message}</span>
          {/if}
          {#if e.hint}
            <span class="hint">{e.hint}</span>
          {/if}
          {#each e.columnErrors as c (c.name)}
            <span class="message column" title={c.message}>[{c.name}]: {c.message}</span>
          {/each}
        </span>
        {#if e.csvFallback && !running}
          <Tooltip text="Replace this table's data with a local CSV" placement="left">
            <Button size="sm" icon="csv" onclick={() => onloadcsv(e.name, e.message)}>Load CSV manually…</Button>
          </Tooltip>
        {/if}
      </li>
    {:else}
      <li class="pending">
        <Text role="label" shade="muted">Starting…</Text>
      </li>
    {/each}
  </ul>
  {#if run.diagnostics.length > 0}
    <div class="diag-wrap">
      <Disclosure label={plural(run.diagnostics.length, 'diagnostic')} bind:open={showDiagnostics}>
        <ul class="diagnostics">
          {#each run.diagnostics as d, i (i)}
            <li><code>{d.code}</code> {d.message}</li>
          {/each}
        </ul>
      </Disclosure>
    </div>
  {/if}
  {#if running}
    <footer>
      <Button size="sm" icon="stop" onclick={oncancel} disabled={run.cancelling}>
        {run.cancelling ? 'Cancelling…' : 'Cancel'}
      </Button>
    </footer>
  {/if}
</section>

<style>
  .refresh-panel {
    --dc-const-refresh-w: 460px; /* const: largura do painel flutuante de refresh */
    position: fixed;
    top: calc(var(--dc-layout-titlebar) + var(--dc-layout-ribbon-tabs) + var(--dc-space-gap-stack));
    right: var(--dc-space-pad-segment);
    z-index: var(--dc-layer-popup);
    display: flex;
    flex-direction: column;
    width: min(var(--dc-const-refresh-w), calc(100vw - var(--dc-space-pad-roomy)));
    max-height: calc(100vh - var(--dc-layout-titlebar) - var(--dc-layout-ribbon-tabs) - var(--dc-layout-statusbar) - var(--dc-space-pad-roomy));
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    box-shadow: var(--dc-shadow-floating);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-regular) var(--dc-space-pad-control) var(--dc-space-pad-segment);
  }

  .bar {
    margin: 0 var(--dc-space-pad-segment) var(--dc-space-gap-inline);
  }

  .call-error {
    margin: 0 var(--dc-space-pad-segment) var(--dc-space-gap-stack);
  }

  ul {
    margin: 0;
    padding: 0 0 var(--dc-space-pad-control);
    overflow: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: flex-start;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-segment);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .state {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    color: var(--dc-text-faint);
  }

  li.ok .state {
    color: var(--dc-accent-text);
  }

  li.error .state {
    color: var(--dc-status-bad-fg);
  }

  li.partial .state,
  li.skipped .state {
    color: var(--dc-status-warn-fg);
  }

  .main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--dc-stroke-thin);
    min-width: 0;
  }

  .message {
    color: var(--dc-status-bad-fg);
    overflow-wrap: anywhere;
  }

  li.skipped .message,
  .message.column {
    color: var(--dc-text-muted);
  }

  .hint {
    color: var(--dc-text-muted);
    font-style: italic;
  }

  .diag-wrap {
    padding: 0 var(--dc-space-pad-segment) var(--dc-space-gap-stack);
  }

  .diagnostics li {
    display: block;
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-segment);
    color: var(--dc-text-muted);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }
</style>
