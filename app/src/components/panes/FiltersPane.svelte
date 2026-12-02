<script lang="ts">
  import { Button, Checkbox, EmptyState, Icon, IconButton, SearchField, Stack, Text, Tooltip } from '../../lib/craft'
  import type { FilterDto, PageDto, ReportDto, VisualDto } from '../../lib/bindings'
  import type { SelectionOut } from '../../lib/ops'
  import { NOT_AVAILABLE } from '../../lib/shell'
  import type { SelectedId } from '../../lib/model'

  // Filters pane (read-only, reading view): search, then "Filters on this visual" (with a visual
  // selected), "Filters on this page" and "Filters on all pages" filter cards. Cards hidden in
  // reading view (`isHiddenInViewMode`) are not shown (a footnote can reveal them); locked
  // cards (`isLockedInViewMode`) carry a lock. Cards expand to the filter type and the DAX-like
  // condition. The canvas's slicer selections and cross-filter are listed under the page's
  // filters as "Slicer: …" / "Selection: …" cards with a clear button.
  let {
    report,
    page,
    visual,
    selected,
    onselect,
    selections = [],
    onclearselection,
    onselectvisualname,
  }: {
    report: ReportDto | null
    page: PageDto | null
    visual: VisualDto | null
    selected: SelectedId
    onselect: (id: number) => void
    /** Slicer selections and the cross-filter of the rendered page. */
    selections?: SelectionOut[]
    /** Clears a slicer's selection or the cross-filter of a visual. */
    onclearselection?: (visual: string) => void
    /** Selects a visual of the page by name. */
    onselectvisualname?: (name: string) => void
  } = $props()

  let search = $state('')
  let open = $state<Record<number, boolean>>({})
  let showHidden = $state(false)

  const visible = (f: FilterDto) => showHidden || !f.hidden
  const hiddenCount = $derived([...(visual?.filters ?? []), ...(page?.filters ?? []), ...(report?.filters ?? [])].filter((f) => f.hidden).length)

  const q = $derived(search.trim().toLowerCase())
  const shownSelections = $derived(selections.filter((s) => !q || s.label.toLowerCase().includes(q) || s.summary.toLowerCase().includes(q)))
  const title = (f: FilterDto) => f.displayName ?? f.field?.replace(/^'?([^'[]*)'?\[(.*)\]$/, '$2') ?? f.name
  const matches = (f: FilterDto) => !q || title(f).toLowerCase().includes(q) || (f.field?.toLowerCase().includes(q) ?? false)

  /** `T[C] IN {"a", "b"}` → `is a or b`; `NOT IN` → `is not …`; else the condition. */
  function friendly(f: FilterDto): string {
    const m = /^.+?\s(NOT IN|IN)\s\{(.*)\}$/s.exec(f.summary)
    if (!m) return f.summary || `${f.filterType} filter`
    const values = m[2]
      .split(/,\s*(?=(?:[^"]*"[^"]*")*[^"]*$)/)
      .map((v) => v.trim().replace(/^"(.*)"$/, '$1'))
      .filter((v) => v !== '')
    if (values.length === 0) return 'is (All)'
    const list = values.length > 3 ? `${values.slice(0, 3).join(', ')} and ${values.length - 3} more` : values.join(values.length === 2 ? ' or ' : ', ')
    return `${m[1] === 'IN' ? 'is' : 'is not'} ${list}`
  }

  const sections = $derived([
    ...(visual ? [{ id: 'visual', label: 'Filters on this visual', filters: visual.filters }] : []),
    ...(page ? [{ id: 'page', label: 'Filters on this page', filters: page.filters }] : []),
    ...(report ? [{ id: 'report', label: 'Filters on all pages', filters: report.filters }] : []),
  ])
</script>

<div class="filters-pane">
  <Stack gap="stack">
    <SearchField size="sm" placeholder="Search" bind:value={search} ariaLabel="Search filter cards" />

    {#if !report}
      <EmptyState title="No report." />
    {/if}

    {#each sections as s (s.id)}
      {@const shown = s.filters.filter((f) => visible(f) && matches(f))}
      <section>
        <div class="section-heading">
          <Text as="h3" role="title">{s.label}</Text>
        </div>
        {#if s.id === 'page'}
          {#each shownSelections as sel (`${sel.kind}:${sel.visual}`)}
            <div class="card selection-card">
              <div class="card-head">
                <div class="card-title-wrap">
                  <Tooltip text={`${sel.fields.join(', ')}\n${sel.summary}`} placement="left">
                    <Button variant="subtle" onclick={() => onselectvisualname?.(sel.visual)}>
                      <span class="card-title-inner">
                        <Text role="body-strong" truncate>{sel.kind === 'slicer' ? 'Slicer' : 'Selection'}: {sel.label}</Text>
                        <Text role="label" shade="muted" truncate>{sel.summary}</Text>
                      </span>
                    </Button>
                  </Tooltip>
                </div>
                <span class="flags">
                  <Tooltip text={sel.kind === 'slicer' ? 'Clear selections' : 'Clear the selection'}>
                    <IconButton
                      icon="close"
                      label="Clear"
                      size="sm"
                      onclick={() => onclearselection?.(sel.visual)}
                    />
                  </Tooltip>
                </span>
              </div>
            </div>
          {/each}
        {/if}
        {#each shown as f (f.id)}
          {@const expanded = open[f.id] ?? false}
          <div class="card" class:selected={selected === f.id} class:hidden-card={f.hidden}>
            <div class="card-head">
              <div class="card-title-wrap">
                <Tooltip text={`${f.field ?? f.name}\n${f.summary}`} placement="left">
                  <Button variant="subtle" onclick={() => onselect(f.id)}>
                    <span class="card-title-inner">
                      <Text role="body-strong" shade={f.hidden ? 'muted' : 'normal'} truncate>{title(f)}</Text>
                      <Text role="label" shade="muted" truncate>{friendly(f)}</Text>
                    </span>
                  </Button>
                </Tooltip>
              </div>
              <span class="flags">
                {#if f.locked}
                  <Tooltip text="Locked: report readers cannot change this filter">
                    <span class="flag-icon"><Icon name="lock" size="sm" /></span>
                  </Tooltip>
                {/if}
                {#if f.hidden}
                  <Tooltip text="Hidden: report readers do not see this filter">
                    <span class="flag-icon"><Icon name="hidden" size="sm" /></span>
                  </Tooltip>
                {/if}
                <IconButton
                  icon={expanded ? 'chevronUp' : 'chevronDown'}
                  label={expanded ? 'Collapse the filter card' : 'Expand the filter card'}
                  size="sm"
                  pressed={expanded}
                  onclick={() => (open[f.id] = !expanded)}
                />
              </span>
            </div>
            {#if expanded}
              <dl class="details">
                <dt>Filter type</dt>
                <dd>{f.filterType}</dd>
                {#if f.field}<dt>Field</dt><dd class="mono">{f.field}</dd>{/if}
                <dt>Condition</dt>
                <dd class="mono">{f.summary || '—'}</dd>
              </dl>
            {/if}
          </div>
        {:else}
          {#if q && s.filters.length > 0 && !(s.id === 'page' && shownSelections.length > 0)}
            <Text as="p" role="label" shade="faint">No matching filters.</Text>
          {/if}
        {/each}
        <Tooltip text={NOT_AVAILABLE}>
          <div class="drop">
            <Text role="label" shade="faint">Add data fields here</Text>
          </div>
        </Tooltip>
      </section>
    {/each}

    {#if hiddenCount > 0}
      <Tooltip text="Filter cards hidden in reading view (isHiddenInViewMode) still apply">
        <Checkbox bind:checked={showHidden}>
          <Text role="label" shade="muted">Show {hiddenCount} hidden filter card{hiddenCount === 1 ? '' : 's'}</Text>
        </Checkbox>
      </Tooltip>
    {/if}
  </Stack>
</div>

<style>
  .filters-pane {
    padding: 0 var(--dc-space-pad-regular) var(--dc-space-pad-roomy);
  }

  .section-heading {
    margin: var(--dc-space-gap-stack) 0 var(--dc-space-gap-stack);
  }

  .card {
    margin-bottom: var(--dc-space-gap-stack);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-raised);
  }

  .card.selected {
    border-color: var(--dc-accent-border);
    box-shadow: 0 0 0 var(--dc-stroke-thin) var(--dc-accent-border);
  }

  .selection-card {
    border-left: var(--dc-stroke-heavy) solid var(--dc-accent-strong);
  }

  .card-head {
    display: flex;
    align-items: flex-start;
  }

  .card-title-wrap {
    flex: 1;
    min-width: 0;
  }

  .card-title-wrap :global(.dc-tooltip-trigger),
  .card-title-wrap :global(.dc-button) {
    width: 100%;
  }

  .card-title-wrap :global(.dc-button) {
    height: auto;
    justify-content: flex-start;
    padding: var(--dc-space-pad-control) var(--dc-space-gap-inline) var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border-radius: var(--dc-radius-control);
    text-align: left;
  }

  .card-title-wrap :global(.dc-button-label) {
    flex: 1;
    min-width: 0;
  }

  .card-title-inner {
    display: flex;
    flex-direction: column;
    gap: var(--dc-stroke-thin);
    min-width: 0;
  }

  .flags {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-gap-inline) var(--dc-space-gap-inline) 0 0;
    color: var(--dc-text-muted);
  }

  .flag-icon {
    display: inline-flex;
    align-items: center;
  }

  .details {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--dc-space-gap-tight) var(--dc-space-gap-item);
    margin: 0;
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular) var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .mono {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
  }

  .drop {
    width: 100%;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) dashed var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
  }

  .filters-pane :global(.dc-tooltip-trigger):has(> .drop) {
    width: 100%;
  }
</style>
