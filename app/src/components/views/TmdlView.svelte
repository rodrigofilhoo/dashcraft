<script lang="ts">
  import CodeView from '../CodeView.svelte'
  import { Button, EmptyState, Icon, ListRow, Notice, SearchField, Text, Tooltip } from '../../lib/craft'
  import type { TmdlViewDto } from '../../lib/bindings'
  import { NOT_AVAILABLE } from '../../lib/shell'

  // TMDL view (read-only): the semantic model as TMDL scripts — the project's .tmdl files
  // verbatim (with unsaved edits as Save writes them), or canonical TMDL generated from the
  // model. A script list on the left, the script on the right; selecting a table in the Data
  // pane opens its script.
  let {
    tmdl,
    error,
    loading,
    path = $bindable(),
  }: {
    tmdl: TmdlViewDto | null
    error: string | null
    loading: boolean
    /** Path of the open script (`tables/Sales.tmdl`). */
    path: string | null
  } = $props()

  let filter = $state('')
  let scriptEl = $state<HTMLElement | null>(null)
  const q = $derived(filter.trim().toLowerCase())
  const files = $derived((tmdl?.files ?? []).filter((f) => !q || f.path.toLowerCase().includes(q) || f.text.toLowerCase().includes(q)))
  const current = $derived(tmdl?.files.find((f) => f.path === path) ?? tmdl?.files.find((f) => f.path === 'model.tmdl') ?? tmdl?.files[0] ?? null)
  const folders = $derived.by(() => {
    const groups = new Map<string, typeof files>()
    for (const f of files) {
      const i = f.path.lastIndexOf('/')
      const folder = i < 0 ? '' : f.path.slice(0, i)
      groups.set(folder, [...(groups.get(folder) ?? []), f])
    }
    return [...groups.entries()]
  })

  function selectedScriptText(): string {
    if (!scriptEl || typeof window === 'undefined') return ''
    const sel = window.getSelection()
    if (!sel || sel.isCollapsed) return ''
    const anchor = sel.anchorNode
    const focus = sel.focusNode
    if (!anchor || !focus || (!scriptEl.contains(anchor) && !scriptEl.contains(focus))) return ''
    return sel.toString()
  }

  /** Returns selected TMDL text if any, else the current TMDL script text. */
  export function getCopyPayload(): { text: string; label: string } | null {
    const selected = selectedScriptText()
    if (selected) return { text: selected, label: 'selected TMDL text' }
    if (current) return { text: current.text, label: current.path }
    return null
  }
</script>

<div class="tmdl-view">
  <div class="command-bar">
    <Tooltip text={`Apply — ${NOT_AVAILABLE}`}>
      <Button variant="secondary" size="sm" icon="play" disabled>Apply</Button>
    </Tooltip>
    <Tooltip text={tmdl?.source === 'files' ? 'Read from the opened .tmdl files' : tmdl?.source === 'edited' ? 'The opened .tmdl files with the unsaved edits, as Save writes them' : 'Written by DashCraft from the model (pbi-tmdl)'}>
      <span class="note">
        <Icon name="info" size="sm" />
        <Text role="label" shade="muted">
          {#if loading}Loading…
          {:else if !tmdl}—
          {:else if tmdl.source === 'files'}Read-only · the project's TMDL files, verbatim ({tmdl.files.length})
          {:else if tmdl.source === 'edited'}Read-only · the project's TMDL files with unsaved edits ({tmdl.files.length})
          {:else}Read-only · TMDL generated from the model by DashCraft ({tmdl.files.length} scripts){/if}
        </Text>
      </span>
    </Tooltip>
  </div>
  {#if error}
    <div class="error-box" role="alert">
      <Notice tone="bad">{error}</Notice>
    </div>
  {:else if tmdl}
    <div class="body">
      <nav class="scripts" aria-label="TMDL scripts">
        <div class="search-box">
          <SearchField size="sm" placeholder="Filter by name or text" bind:value={filter} ariaLabel="Filter scripts" />
        </div>
        {#each folders as [folder, list] (folder)}
          {#if folder}
            <h3 class="folder-heading"><Text role="label" shade="muted">{folder}</Text></h3>
          {/if}
          {#each list as f (f.path)}
            <Tooltip text={f.path} placement="right">
              <ListRow selected={current?.path === f.path} icon={f.table ? 'table' : 'document'} onclick={() => (path = f.path)}>
                {f.path.slice(f.path.lastIndexOf('/') + 1)}
              </ListRow>
            </Tooltip>
          {/each}
        {:else}
          <EmptyState icon="document" title={`No script matches “${filter}”.`} />
        {/each}
      </nav>
      <section class="script" bind:this={scriptEl}>
        {#if current}
          {#key current.path}
            <CodeView text={current.text} language="text" languageLabel="TMDL" label={current.path} />
          {/key}
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .tmdl-view {
    --dc-const-tmdl-nav-w: 220px; /* const: largura da lista de scripts TMDL */
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--dc-surface-panel);
  }

  .command-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .note {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    color: var(--dc-text-muted);
  }

  .body {
    display: grid;
    flex: 1;
    grid-template-columns: var(--dc-const-tmdl-nav-w) minmax(0, 1fr);
    min-height: 0;
  }

  .scripts {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding-bottom: var(--dc-space-gap-section);
    overflow: auto;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-chrome);
  }

  .scripts :global(.dc-tooltip-trigger) {
    display: block;
    width: 100%;
  }

  .search-box {
    margin: var(--dc-space-pad-regular) var(--dc-space-pad-regular) var(--dc-space-pad-chip);
  }

  .folder-heading {
    margin: 0;
    padding: var(--dc-space-pad-segment) var(--dc-space-gap-section) var(--dc-space-gap-tight);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .script {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--dc-space-pad-regular);
  }

  .script :global(.code-view) {
    flex: 1;
  }

  .error-box {
    margin: var(--dc-space-inset-page-margin);
  }
</style>
