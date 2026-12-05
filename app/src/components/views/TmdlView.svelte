<script lang="ts">
  import { Button, EmptyState, Icon, ListRow, Notice, SearchField, Text, TextField, Tooltip } from '../../lib/craft'
  import type { TmdlViewDto } from '../../lib/bindings'
  import { ops } from '../../lib/ops'

  // TMDL view: the semantic model as editable TMDL scripts.
  // Edits are kept per-path until Apply commits them atomically via `tmdl.apply`.
  let {
    docId = null,
    tmdl,
    error,
    loading,
    path = $bindable(),
    onapplied,
  }: {
    docId?: string | null
    tmdl: TmdlViewDto | null
    error: string | null
    loading: boolean
    /** Path of the open script (`tables/Sales.tmdl`). */
    path: string | null
    onapplied?: () => Promise<void>
  } = $props()

  let filter = $state('')
  let drafts = $state<Record<string, string>>({})
  let applying = $state(false)
  let applyError = $state<string | null>(null)
  let applyInfo = $state<string | null>(null)

  let findOpen = $state(false)
  let replaceOpen = $state(false)
  let findQuery = $state('')
  let replaceQuery = $state('')
  let editorEl = $state<HTMLTextAreaElement | null>(null)

  const q = $derived(filter.trim().toLowerCase())
  const files = $derived((tmdl?.files ?? []).filter((f) => !q || f.path.toLowerCase().includes(q) || f.text.toLowerCase().includes(q)))
  const current = $derived(tmdl?.files.find((f) => f.path === path) ?? tmdl?.files.find((f) => f.path === 'model.tmdl') ?? tmdl?.files[0] ?? null)
  const currentText = $derived(current ? (drafts[current.path] ?? current.text) : '')
  const dirtyCount = $derived(
    (tmdl?.files ?? []).filter((f) => drafts[f.path] !== undefined && drafts[f.path] !== f.text).length,
  )

  const folders = $derived.by(() => {
    const groups = new Map<string, typeof files>()
    for (const f of files) {
      const i = f.path.lastIndexOf('/')
      const folder = i < 0 ? '' : f.path.slice(0, i)
      groups.set(folder, [...(groups.get(folder) ?? []), f])
    }
    return [...groups.entries()]
  })

  function setCurrentText(next: string) {
    if (!current) return
    applyError = null
    applyInfo = null
    drafts = { ...drafts, [current.path]: next }
  }

  function revertDrafts() {
    drafts = {}
    applyError = null
    applyInfo = null
  }

  export async function format() {
    if (!current) return
    const res = await ops.tmdlFormat({ text: currentText })
    if (res.ok && res.value.ok) {
      setCurrentText(res.value.text)
    } else if (res.ok && res.value.diagnostic) {
      applyError = res.value.diagnostic.message
    } else if (!res.ok) {
      applyError = res.error
    }
  }

  export function openFind() {
    findOpen = true
    replaceOpen = false
  }

  export function openReplace() {
    findOpen = true
    replaceOpen = true
  }

  function findNext() {
    if (!editorEl || !findQuery) return
    const hay = currentText.toLowerCase()
    const needle = findQuery.toLowerCase()
    const start = editorEl.selectionEnd ?? 0
    let idx = hay.indexOf(needle, start)
    if (idx < 0) idx = hay.indexOf(needle, 0)
    if (idx >= 0) {
      editorEl.focus()
      editorEl.setSelectionRange(idx, idx + findQuery.length)
    }
  }

  function replaceAll() {
    if (!findQuery || !current) return
    const escaped = findQuery.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    setCurrentText(currentText.replace(new RegExp(escaped, 'gi'), replaceQuery))
  }

  async function applyChanges() {
    if (!docId || !tmdl || dirtyCount === 0) return
    applying = true
    applyError = null
    applyInfo = null
    try {
      const changedFiles = tmdl.files
        .filter((f) => drafts[f.path] !== undefined && drafts[f.path] !== f.text)
        .map((f) => ({ path: f.path, text: drafts[f.path] }))
      const res = await ops.tmdlApply({ docId, files: changedFiles })
      if (!res.ok) {
        applyError = res.error
        return
      }
      drafts = {}
      applyInfo = `Applied ${changedFiles.length} TMDL file${changedFiles.length === 1 ? '' : 's'}.`
      await onapplied?.()
    } finally {
      applying = false
    }
  }

  /** Returns selected TMDL text if any, else the current TMDL script text. */
  export function getCopyPayload(): { text: string; label: string } | null {
    if (editorEl && editorEl.selectionStart !== editorEl.selectionEnd) {
      return { text: currentText.slice(editorEl.selectionStart, editorEl.selectionEnd), label: 'selected TMDL text' }
    }
    if (current) return { text: currentText, label: current.path }
    return null
  }
</script>

<div class="tmdl-view">
  <div class="command-bar">
    <Tooltip text={dirtyCount > 0 ? `Apply ${dirtyCount} modified script(s) to the model` : 'Edit a TMDL script to enable Apply'}>
      <Button variant="primary" size="sm" icon="play" disabled={!docId || dirtyCount === 0 || applying} onclick={applyChanges}>
        {applying ? 'Applying…' : dirtyCount > 0 ? `Apply (${dirtyCount})` : 'Apply'}
      </Button>
    </Tooltip>
    <Button variant="secondary" size="sm" icon="format" disabled={!current} onclick={format}>Format</Button>
    {#if dirtyCount > 0}
      <Button variant="secondary" size="sm" disabled={applying} onclick={revertDrafts}>Discard</Button>
    {/if}
    <Tooltip text={tmdl?.source === 'files' ? 'Read from the opened .tmdl files' : tmdl?.source === 'edited' ? 'The opened .tmdl files with the unsaved edits, as Save writes them' : 'Written by DashCraft from the model (pbi-tmdl)'}>
      <span class="note">
        <Icon name="info" size="sm" />
        <Text role="label" shade="muted">
          {#if loading}Loading…
          {:else if !tmdl}—
          {:else if dirtyCount > 0}{dirtyCount} unsaved TMDL edit{dirtyCount === 1 ? '' : 's'}
          {:else if tmdl.source === 'files'}Editable · project TMDL files ({tmdl.files.length})
          {:else if tmdl.source === 'edited'}Editable · TMDL files with unsaved model edits ({tmdl.files.length})
          {:else}Editable · TMDL generated from model ({tmdl.files.length} scripts){/if}
        </Text>
      </span>
    </Tooltip>
  </div>

  {#if findOpen}
    <div class="find-bar">
      <TextField bind:value={findQuery} ariaLabel="Find in TMDL" placeholder="Find…" />
      <Button variant="secondary" size="sm" onclick={findNext}>Find next</Button>
      {#if replaceOpen}
        <TextField bind:value={replaceQuery} ariaLabel="Replace in TMDL" placeholder="Replace with…" />
        <Button variant="secondary" size="sm" onclick={replaceAll}>Replace all</Button>
      {/if}
      <Button variant="subtle" size="sm" onclick={() => (findOpen = false)}>Close</Button>
    </div>
  {/if}

  {#if applyError}
    <div class="error-box" role="alert"><Notice tone="bad">{applyError}</Notice></div>
  {:else if applyInfo}
    <div class="error-box"><Notice tone="good">{applyInfo}</Notice></div>
  {/if}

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
                {f.path.slice(f.path.lastIndexOf('/') + 1)}{drafts[f.path] !== undefined && drafts[f.path] !== f.text ? ' •' : ''}
              </ListRow>
            </Tooltip>
          {/each}
        {:else}
          <EmptyState icon="document" title={`No script matches “${filter}”.`} />
        {/each}
      </nav>
      <section class="script">
        {#if current}
          <!-- design: allow(primitive/bypass, editor de script TMDL em texto plano com seleção direta) -->
          <textarea
            bind:this={editorEl}
            class="tmdl-editor"
            aria-label={`TMDL editor for ${current.path}`}
            spellcheck="false"
            value={currentText}
            oninput={(e) => setCurrentText((e.currentTarget as HTMLTextAreaElement).value)}
          ></textarea>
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

  .find-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-sunken);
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

  .tmdl-editor {
    flex: 1;
    width: 100%;
    height: 100%;
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-mono-line);
    tab-size: 4;
    resize: none;
  }

  .error-box {
    margin: var(--dc-space-inset-page-margin);
  }
</style>
