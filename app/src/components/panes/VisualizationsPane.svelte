<script lang="ts">
  import { Badge, Button, EmptyState, Icon, IconButton, Notice, SearchField, Tab, TabStrip, Text, Tooltip } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { FormatCardDto, PageDto, VisualDto, VisualFormatDto } from '../../lib/bindings'
  import { fieldTooltip } from '../../lib/model'
  import { NOT_AVAILABLE } from '../../lib/shell'
  import { GALLERY, galleryEntry, visualKind } from '../../lib/visuals'

  // Visualizations pane (read-only): "Build visual" shows the gallery with the selected visual's
  // type highlighted and its field wells (role → fields); "Format visual" shows its formatting
  // objects as cards (Visual / General); with no visual selected, the page's settings.
  let {
    visual,
    page,
    onselectfield,
  }: {
    visual: VisualDto | null
    page: PageDto | null
    /** A field chip was clicked: select the model object (by `Table[Field]`). */
    onselectfield?: (table: string | null, field: string | null) => void
  } = $props()

  let tab = $state<'build' | 'format'>('build')
  let formatTab = $state<'visual' | 'general'>('visual')
  let format = $state.raw<VisualFormatDto | null>(null)
  let formatError = $state<string | null>(null)
  let search = $state('')
  let openCards = $state<Record<string, boolean>>({})
  let seq = 0

  const entry = $derived(visual ? galleryEntry(visual.visualType) : null)
  const kind = $derived(visual ? visualKind(visual.visualType) : null)
  const roles = $derived.by(() => {
    if (!visual) return []
    const byRole = new Map<string, VisualDto['fields']>()
    for (const f of visual.fields) byRole.set(f.role, [...(byRole.get(f.role) ?? []), f])
    return [...byRole.entries()]
  })

  $effect(() => {
    const id = visual?.id ?? null
    const wanted = tab === 'format'
    if (id == null || !wanted) return
    const mine = ++seq
    formatError = null
    void backend.visualFormat(id).then((r) => {
      if (mine !== seq) return
      if (r.ok) format = r.value
      else {
        format = null
        formatError = r.error
      }
    })
  })

  const q = $derived(search.trim().toLowerCase())
  function cards(list: FormatCardDto[]): FormatCardDto[] {
    if (!q) return list
    return list
      .map((c) => ({
        ...c,
        entries: c.entries
          .map((e) => ({ ...e, properties: e.properties.filter((p) => c.label.toLowerCase().includes(q) || p.label.toLowerCase().includes(q)) }))
          .filter((e) => e.properties.length > 0),
      }))
      .filter((c) => c.entries.length > 0)
  }
  const shownCards = $derived(format ? cards(formatTab === 'visual' ? format.visual : format.general) : [])
</script>

<div class="viz">
  <div class="tabs">
    <Text role="title" as="span">{tab === 'build' ? 'Build visual' : 'Format visual'}</Text>
    <div class="icons" role="tablist" aria-label="Visualizations">
      <Tooltip text="Build visual">
        <div class="tab-icon" class:active={tab === 'build'}>
          <IconButton
            icon="build"
            label="Build visual"
            iconSize="lg"
            pressed={tab === 'build'}
            onclick={() => (tab = 'build')}
          />
        </div>
      </Tooltip>
      <Tooltip text="Format visual">
        <div class="tab-icon" class:active={tab === 'format'}>
          <IconButton
            icon="format"
            label="Format visual"
            iconSize="lg"
            pressed={tab === 'format'}
            onclick={() => (tab = 'format')}
          />
        </div>
      </Tooltip>
      <Tooltip text={`Analytics — ${NOT_AVAILABLE}`}>
        <div class="tab-icon">
          <IconButton
            icon="analytics"
            label="Analytics"
            iconSize="lg"
            disabled
          />
        </div>
      </Tooltip>
    </div>
  </div>

  {#if tab === 'build'}
    <div class="gallery" role="list" aria-label="Visual types">
      {#each GALLERY as g (g.label)}
        <Tooltip text={entry === g ? `${g.label} (selected visual)` : `${g.label} — changing the visual type is ${NOT_AVAILABLE.toLowerCase()}`}>
          <span role="listitem" class="tile" class:current={entry === g}>
            <Icon name={g.icon} size="lg" />
          </span>
        </Tooltip>
      {/each}
      <Tooltip text={`Get more visuals — ${NOT_AVAILABLE}`}>
        <span role="listitem" class="tile">
          <Icon name="more" size="lg" />
        </span>
      </Tooltip>
    </div>
    {#if visual && !entry && kind}
      <p class="other">
        <Icon name={kind.icon} size="md" />
        <Text role="label" shade="muted">
          {kind.label}{kind.label !== visual.visualType ? ` (${visual.visualType})` : ' (custom or element)'}
        </Text>
      </p>
    {/if}

    <div class="wells">
      {#if !visual}
        <EmptyState title="Select a visual on the canvas to see its fields." />
      {:else if roles.length === 0}
        <EmptyState title="This visual has no data fields." />
      {:else}
        {#each roles as [role, fields] (role)}
          <div class="well-heading">
            <Text as="h4" role="body-strong">{role}</Text>
          </div>
          <div class="well">
            {#each fields as f, i (i)}
              <div class="chip-wrap" class:measure={f.kind === 'measure'}>
                <Tooltip text={fieldTooltip(f)} placement="left">
                  <Button variant="secondary" size="sm" onclick={() => onselectfield?.(f.table, f.field)}>
                    <span class="chip-inner">
                      <span class="chip-name" class:renamed={f.renamed}>{f.displayName}</span>
                      {#if f.aggregation}<span class="agg">{f.aggregation}</span>{/if}
                    </span>
                  </Button>
                </Tooltip>
              </div>
            {/each}
          </div>
        {/each}
      {/if}
      <div class="drill-heading">
        <Text as="h4" role="body-strong">Drill through</Text>
      </div>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="toggle-row">
          <Text role="label" shade="muted">Cross-report</Text>
          <Badge size="sm" variant="outline" tone="neutral">Off</Badge>
        </div>
      </Tooltip>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="toggle-row">
          <Text role="label" shade="muted">Keep all filters</Text>
          <Badge size="sm" variant="solid" tone="neutral">On</Badge>
        </div>
      </Tooltip>
      <Tooltip text={NOT_AVAILABLE}>
        <div class="drop">
          <Text role="label" shade="faint">Add drill-through fields here</Text>
        </div>
      </Tooltip>
    </div>
  {:else}
    <div class="format">
      <SearchField size="sm" placeholder="Search" bind:value={search} ariaLabel="Search format settings" />
      {#if !visual}
        {#if page}
          <div class="page-head">
            <Text as="h4" role="body-strong">Format page</Text>
          </div>
          <dl class="props">
            <dt>Page name</dt><dd>{page.displayName}</dd>
            <dt>Canvas size</dt><dd>{Math.round(page.width)} × {Math.round(page.height)}</dd>
            <dt>Page view</dt><dd>{page.displayOption}</dd>
            <dt>Hidden</dt><dd>{page.hidden ? 'Yes' : 'No'}</dd>
            <dt>Visuals</dt><dd>{page.visuals.length}</dd>
          </dl>
        {:else}
          <EmptyState title="Select a visual on the canvas." />
        {/if}
      {:else}
        <div class="subtabs">
          <TabStrip ariaLabel="Format section">
            <Tab selected={formatTab === 'visual'} onclick={() => (formatTab = 'visual')}>Visual</Tab>
            <Tab selected={formatTab === 'general'} onclick={() => (formatTab = 'general')}>General</Tab>
          </TabStrip>
        </div>
        {#if formatError}
          <Notice tone="bad">{formatError}</Notice>
        {:else if !format}
          <EmptyState title="Loading…" />
        {:else}
          {#if formatTab === 'general'}
            <details class="card" open>
              <summary>Properties</summary>
              <dl class="props">
                {#each format.layout as p (p.label)}
                  <dt>{p.label}</dt><dd>{p.value}</dd>
                {/each}
              </dl>
            </details>
          {/if}
          {#each shownCards as c (c.name)}
            <details class="card" open={q !== '' || openCards[c.name]} ontoggle={(e) => (openCards[c.name] = (e.currentTarget as HTMLDetailsElement).open)}>
              <summary><Tooltip text={c.name}>{c.label}</Tooltip></summary>
              {#each c.entries as e, i (i)}
                {#if e.selector}<div class="selector" title="Applies to">{e.selector}</div>{/if}
                <dl class="props">
                  {#each e.properties as p, j (j)}
                    <dt title={p.tooltip ?? ''}>{p.label}</dt>
                    <dd>
                      {#if /^#[0-9A-Fa-f]{6}$/.test(p.value.replace(/^'|'$/g, ''))}<span class="swatch" style:background={p.value.replace(/^'|'$/g, '')}></span>{/if}
                      {p.value}
                    </dd>
                  {/each}
                </dl>
              {/each}
            </details>
          {:else}
            <EmptyState
              title={q
                ? 'No matching settings.'
                : formatTab === 'visual'
                  ? 'No visual formatting set: the theme defaults apply.'
                  : 'No general formatting set.'}
            />
          {/each}
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .viz {
    padding: 0 0 var(--dc-space-pad-roomy);
  }

  .tabs {
    padding: 0 var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .icons {
    display: flex;
    gap: var(--dc-space-gap-item);
    padding-top: var(--dc-space-gap-inline);
  }

  .tab-icon {
    position: relative;
  }

  .tab-icon :global(.dc-icon-button) {
    width: var(--dc-size-rail-width);
    height: var(--dc-size-bar-options);
  }

  .tab-icon.active::after {
    content: '';
    position: absolute;
    right: var(--dc-space-gap-item);
    bottom: 0;
    left: var(--dc-space-gap-item);
    height: var(--dc-stroke-heavy);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-accent-strong);
  }

  .gallery {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .gallery :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .tile {
    display: grid;
    place-items: center;
    width: 100%;
    height: var(--dc-size-rail-button);
    border-radius: var(--dc-radius-control);
    color: var(--dc-text-muted);
  }

  .tile.current {
    background-color: var(--dc-accent-soft);
    box-shadow: inset 0 0 0 var(--dc-stroke-thin) var(--dc-accent-border);
    color: var(--dc-accent-text);
  }

  .other {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    margin: var(--dc-space-gap-stack) var(--dc-space-pad-regular) 0;
  }

  .wells {
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular);
  }

  .well-heading {
    margin: var(--dc-space-gap-item) 0 var(--dc-space-gap-inline);
  }

  .drill-heading {
    margin: var(--dc-space-pad-roomy) 0 var(--dc-space-gap-inline);
  }

  .well {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .chip-wrap :global(.dc-tooltip-trigger),
  .chip-wrap :global(.dc-button) {
    width: 100%;
  }

  .chip-wrap :global(.dc-button) {
    justify-content: flex-start;
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-chrome);
    text-align: left;
  }

  .chip-wrap :global(.dc-button-label) {
    flex: 1;
    min-width: 0;
  }

  .chip-wrap.measure :global(.dc-button) {
    border-left: var(--dc-stroke-heavy) solid var(--dc-brand-yellow);
  }

  .chip-inner {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    min-width: 0;
  }

  .chip-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .renamed {
    text-decoration: underline dotted var(--dc-text-faint);
  }

  .agg {
    color: var(--dc-text-faint);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
  }

  .wells :global(.dc-tooltip-trigger):has(> .toggle-row),
  .wells :global(.dc-tooltip-trigger):has(> .drop) {
    width: 100%;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: var(--dc-space-gap-tight) 0;
  }

  .drop {
    width: 100%;
    margin-top: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) dashed var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
  }

  .format {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
  }

  .subtabs {
    margin-top: var(--dc-space-gap-inline);
  }

  .card {
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  summary {
    padding: var(--dc-space-pad-regular) var(--dc-space-gap-tight);
    font-weight: var(--dc-type-body-strong-weight);
    cursor: pointer;
  }

  .selector {
    margin: var(--dc-space-gap-tight) 0 var(--dc-space-gap-tight) var(--dc-space-gap-item);
    color: var(--dc-text-muted);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    font-style: italic;
    overflow-wrap: anywhere;
  }

  .props {
    --dc-const-viz-prop-col: 70px; /* const: largura mínima da coluna de rótulos de formatação */
    display: grid;
    grid-template-columns: minmax(var(--dc-const-viz-prop-col), max-content) 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-item);
    margin: 0;
    padding: var(--dc-space-gap-tight) var(--dc-space-gap-inline) var(--dc-space-pad-regular) var(--dc-space-gap-item);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .swatch {
    flex: none;
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
  }

  .page-head {
    margin-top: var(--dc-space-gap-inline);
  }
</style>
