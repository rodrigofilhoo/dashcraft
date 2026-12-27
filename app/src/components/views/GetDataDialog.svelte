<script lang="ts">
  import { open as openFileDialog } from '@tauri-apps/plugin-dialog'
  import { Button, Dialog, DialogFooter, EmptyState, ListRow, Text, TextField, type IconName } from '../../lib/craft'
  import { netOps, type ConnectorCatalogEntry, type NetConnectorKind } from '../../lib/net'
  import { runOp } from '../../lib/pqHelpers'
  import type { NavigatorItemOut } from '../../lib/ops.gen'

  export type LocalConnectorKind = 'csv' | 'excel' | 'json' | 'xml' | 'parquet' | 'pdf' | 'folder' | 'blank'
  type GetDataCategory =
    | 'All'
    | 'File'
    | 'Database'
    | 'Microsoft Fabric'
    | 'Power Platform'
    | 'Azure'
    | 'Online Services'
    | 'Other'

  const CATEGORIES: GetDataCategory[] = [
    'All',
    'File',
    'Database',
    'Microsoft Fabric',
    'Power Platform',
    'Azure',
    'Online Services',
    'Other',
  ]

  let {
    open = $bindable(false),
    docId,
    initialKind = 'csv',
    initialPath = '',
    onimported,
    ontransform,
    onblankquery,
    onselectnetwork,
  }: {
    open?: boolean
    docId: string
    initialKind?: LocalConnectorKind
    initialPath?: string
    onimported?: (tableName: string, rows: number) => void
    ontransform?: (tableName: string) => void
    onblankquery?: () => void
    onselectnetwork?: (kind: NetConnectorKind) => void
  } = $props()

  let step = $state<'pick' | 'navigator'>('pick')
  let category = $state<GetDataCategory>('All')
  let searchQuery = $state('')
  let kind = $state<LocalConnectorKind>('csv')
  let selectedSource = $state<'local' | 'network'>('local')
  let selectedNetKind = $state<NetConnectorKind | null>(null)
  let networkCatalog = $state<ConnectorCatalogEntry[]>([])
  let path = $state('')
  let loading = $state(false)
  let error = $state<string | null>(null)
  let items = $state<NavigatorItemOut[]>([])
  let selectedIdx = $state(0)
  let tableName = $state('')

  const CONNECTORS: {
    kind: LocalConnectorKind
    label: string
    desc: string
    category: GetDataCategory
    icon: IconName
    ext?: string[]
  }[] = [
    { kind: 'csv', label: 'Text/CSV', desc: 'Comma or delimited text file (.csv, .tsv, .txt)', category: 'File', icon: 'csv', ext: ['csv', 'tsv', 'txt'] },
    { kind: 'excel', label: 'Excel workbook', desc: 'Microsoft Excel workbook (.xlsx, .xls, .xlsb)', category: 'File', icon: 'excel', ext: ['xlsx', 'xls', 'xlsb'] },
    { kind: 'json', label: 'JSON', desc: 'Structured JSON document (.json)', category: 'File', icon: 'queries', ext: ['json'] },
    { kind: 'xml', label: 'XML', desc: 'XML tables and nested elements (.xml)', category: 'File', icon: 'queries', ext: ['xml'] },
    { kind: 'parquet', label: 'Parquet', desc: 'Apache Parquet columnar file (.parquet)', category: 'File', icon: 'table', ext: ['parquet'] },
    { kind: 'pdf', label: 'PDF', desc: 'Tables and pages from a PDF document (.pdf)', category: 'File', icon: 'document', ext: ['pdf'] },
    { kind: 'folder', label: 'Folder', desc: 'Combine or inspect all files in a local folder', category: 'File', icon: 'folder' },
    { kind: 'blank', label: 'Blank query', desc: 'Open Power Query Editor with a blank M script', category: 'Other', icon: 'query' },
  ]

  type UnifiedCard =
    | { id: string; source: 'local'; kind: LocalConnectorKind; label: string; desc: string; category: string; badge?: string }
    | { id: string; source: 'network'; kind: NetConnectorKind; label: string; desc: string; category: string; badge?: string }

  const unifiedConnectors = $derived.by<UnifiedCard[]>(() => {
    const localCards: UnifiedCard[] = CONNECTORS.map((c) => ({
      id: `local:${c.kind}`,
      source: 'local',
      kind: c.kind,
      label: c.label,
      desc: c.desc,
      category: c.category,
    }))
    const netCards: UnifiedCard[] = networkCatalog.map((c) => ({
      id: `net:${c.id}`,
      source: 'network',
      kind: c.kind,
      label: c.name,
      desc: c.description,
      category: c.category,
      badge: c.capabilities.supportsFolding ? 'Folding' : undefined,
    }))
    const all = [...localCards, ...netCards]
    const q = searchQuery.trim().toLowerCase()
    return all.filter((item) => {
      if (category !== 'All' && item.category !== category) return false
      if (q && !item.label.toLowerCase().includes(q) && !item.desc.toLowerCase().includes(q) && !item.category.toLowerCase().includes(q)) {
        return false
      }
      return true
    })
  })

  $effect(() => {
    if (open) {
      kind = initialKind
      selectedSource = 'local'
      selectedNetKind = null
      category = 'All'
      searchQuery = ''
      path = initialPath
      error = null
      items = []
      selectedIdx = 0
      step = 'pick'
      void netOps
        .catalog()
        .then((res) => {
          networkCatalog = res.connectors
        })
        .catch(() => {
          networkCatalog = []
        })
      if (initialPath && initialKind !== 'blank') {
        void previewSource()
      }
    }
  })

  const activeItem = $derived(items[selectedIdx] ?? null)

  async function browsePath() {
    error = null
    try {
      const cfg = CONNECTORS.find((c) => c.kind === kind)
      const picked = await openFileDialog({
        directory: kind === 'folder',
        multiple: false,
        filters: cfg?.ext ? [{ name: cfg.label, extensions: cfg.ext }] : undefined,
      })
      if (typeof picked === 'string' && picked.length > 0) {
        path = picked
      }
    } catch {
      // Browser/mock fallback: user types path directly.
    }
  }

  async function previewSource() {
    if (kind === 'blank') {
      open = false
      onblankquery?.()
      return
    }
    const p = path.trim()
    if (!p) {
      error = 'Please choose or enter a file/folder path.'
      return
    }
    loading = true
    error = null
    try {
      const res = await runOp('data.previewLocalSource', {
        docId,
        kind,
        path: p,
        maxRows: 50,
      })
      items = res.items
      selectedIdx = 0
      tableName = res.items[0]?.name ?? 'Query1'
      step = 'navigator'
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function importSelected(openEditorAfter: boolean) {
    const item = activeItem
    if (!item) return
    const name = tableName.trim() || item.name
    loading = true
    error = null
    try {
      const res = await runOp('data.importLocalSource', {
        docId,
        kind,
        path: path.trim(),
        tableName: name,
        item: kind === 'excel' || kind === 'xml' || kind === 'pdf' ? item.name : undefined,
        mExpression: item.mExpression,
      })
      open = false
      onimported?.(res.table, res.rows)
      if (openEditorAfter) ontransform?.(res.table)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }
  function handleConnect() {
    if (selectedSource === 'network' && selectedNetKind) {
      open = false
      onselectnetwork?.(selectedNetKind)
      return
    }
    void previewSource()
  }
</script>

{#if open}
<Dialog
  title={step === 'pick' ? 'Get Data' : 'Navigator'}
  width={step === 'pick' ? 760 : 840}
  onclose={() => (open = false)}
>
  {#if step === 'pick'}
    <div class="getdata-pick">
      <div class="getdata-search">
        <TextField placeholder="Search connectors (SQL Server, PostgreSQL, Google Sheets, CSV…)" bind:value={searchQuery} ariaLabel="Search connectors" />
      </div>

      <div class="getdata-layout">
        <div class="cat-rail" role="tablist" aria-label="Connector categories">
          {#each CATEGORIES as cat (cat)}
            <ListRow
              selected={category === cat}
              onclick={() => {
                category = cat
              }}
            >
              {cat}
            </ListRow>
          {/each}
        </div>

        <div class="conn-grid">
          {#if unifiedConnectors.length === 0}
            <EmptyState icon="queries" title="No connectors match your filter." />
          {:else}
            {#each unifiedConnectors as c (c.id)}
              <!-- design: allow(primitive/bypass, cartão de seleção de conector com título e descrição) -->
              <button
                type="button"
                class="conn-card dc-focus-ring"
                class:selected={c.source === selectedSource && (c.source === 'local' ? c.kind === kind : c.kind === selectedNetKind)}
                onclick={() => {
                  error = null
                  if (c.source === 'local') {
                    selectedSource = 'local'
                    kind = c.kind
                    selectedNetKind = null
                  } else {
                    selectedSource = 'network'
                    selectedNetKind = c.kind
                  }
                }}
                ondblclick={() => {
                  if (c.source === 'network') {
                    open = false
                    onselectnetwork?.(c.kind)
                  }
                }}
              >
                <div class="conn-card-head">
                  <Text role="body-strong">{c.label}</Text>
                  <Text role="caption" shade="muted">{c.category}</Text>
                </div>
                <Text role="label" shade="muted">{c.desc}</Text>
              </button>
            {/each}
          {/if}
        </div>
      </div>

      {#if selectedSource === 'local' && kind !== 'blank'}
        <div class="path-row">
          <label class="path-field">
            <Text role="label">{kind === 'folder' ? 'Folder path' : 'File path'}</Text>
            <TextField
              placeholder={kind === 'folder' ? '/path/to/folder' : '/path/to/file'}
              bind:value={path}
              ariaLabel={kind === 'folder' ? 'Folder path' : 'File path'}
            />
          </label>
          <Button variant="secondary" onclick={() => void browsePath()} disabled={loading}>Browse…</Button>
        </div>
      {/if}

      {#if error}
        <Text role="label" tone="bad">{error}</Text>
      {/if}
    </div>
  {:else}
    <div class="navigator">
      <div class="nav-body">
        <div class="nav-list">
          <Text role="label" shade="muted">Display Options ({items.length})</Text>
          {#if items.length === 0}
            <EmptyState icon="table" title="No tables or sheets found." />
          {:else}
            {#each items as item, idx (item.name)}
              <ListRow
                selected={selectedIdx === idx}
                icon="table"
                onclick={() => {
                  selectedIdx = idx
                  tableName = item.name
                }}
              >
                {item.kind ? `${item.name} (${item.kind})` : item.name}
              </ListRow>
            {/each}
          {/if}
        </div>

        <div class="nav-preview">
          {#if activeItem}
            <div class="nav-head">
              <label class="field-lbl">
                <Text role="label">Target table name</Text>
                <TextField bind:value={tableName} ariaLabel="Target table name" />
              </label>
              <Text role="label" shade="muted">
                {activeItem.columns.length} columns · previewing {activeItem.rows.length} rows
              </Text>
            </div>
            <div class="preview-scroll">
              <table class="preview-table">
                <thead>
                  <tr>
                    {#each activeItem.columns as col (col.name)}
                      <th>{col.name}</th>
                    {/each}
                  </tr>
                </thead>
                <tbody>
                  {#each activeItem.rows as row, rIdx (rIdx)}
                    <tr>
                      {#each row as cell, cIdx (cIdx)}
                        <td>{cell === null ? '' : String(cell)}</td>
                      {/each}
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {:else}
            <EmptyState icon="table" title="Select an item to preview." />
          {/if}
        </div>
      </div>

      {#if error}
        <Text role="label" tone="bad">{error}</Text>
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    <DialogFooter>
      {#if step === 'pick'}
        <Button variant="secondary" onclick={() => (open = false)} disabled={loading}>Cancel</Button>
        <Button variant="primary" onclick={handleConnect} disabled={loading}>
          {selectedSource === 'local' && kind === 'blank' ? 'Open Power Query Editor' : loading ? 'Inspecting…' : 'Connect'}
        </Button>
      {:else}
        <Button variant="secondary" onclick={() => (step = 'pick')} disabled={loading}>Back</Button>
        <Button variant="secondary" onclick={() => (open = false)} disabled={loading}>Cancel</Button>
        <Button variant="secondary" onclick={() => void importSelected(true)} disabled={!activeItem || loading}>
          Transform Data
        </Button>
        <Button variant="primary" onclick={() => void importSelected(false)} disabled={!activeItem || loading}>
          {loading ? 'Loading…' : 'Load'}
        </Button>
      {/if}
    </DialogFooter>
  {/snippet}
</Dialog>
{/if}

<style>
  .getdata-pick {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .getdata-search {
    width: 100%;
  }

  .getdata-layout {
    --dc-const-cat-rail-w: 168px; /* const: largura da barra de categorias */
    --dc-const-getdata-h: 340px; /* const: altura do grid unificado de conectores */
    display: grid;
    grid-template-columns: var(--dc-const-cat-rail-w) minmax(0, 1fr);
    gap: var(--dc-space-gap-section);
    height: var(--dc-const-getdata-h);
  }

  .cat-rail {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-control);
    background: var(--dc-surface-chrome);
    overflow: auto;
  }

  .conn-grid {
    --dc-const-conn-min-w: 175px; /* const: largura mínima de cada cartão de conector */
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--dc-const-conn-min-w), 1fr));
    gap: var(--dc-space-gap-inline);
    align-content: start;
    overflow: auto;
    padding-right: var(--dc-space-gap-tight);
  }

  .conn-card-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
    width: 100%;
  }

  .conn-card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
    cursor: pointer;
  }

  .conn-card.selected {
    border-color: var(--dc-accent-strong);
    background: var(--dc-accent-soft);
  }

  .path-row {
    display: flex;
    align-items: flex-end;
    gap: var(--dc-space-gap-inline);
  }

  .path-field {
    flex: 1;
  }

  .navigator {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .nav-body {
    --dc-const-nav-list-w: 210px; /* const: largura da coluna de tabelas do navegador */
    --dc-const-nav-body-h: 360px; /* const: altura do corpo do navegador */
    display: grid;
    grid-template-columns: var(--dc-const-nav-list-w) minmax(0, 1fr);
    gap: var(--dc-space-gap-section);
    height: var(--dc-const-nav-body-h);
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-control);
    background: var(--dc-surface-chrome);
    overflow: auto;
  }

  .nav-preview {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    min-width: 0;
    min-height: 0;
  }

  .nav-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .preview-scroll {
    flex: 1;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .preview-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-type-body-size);
  }

  .preview-table th,
  .preview-table td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    text-align: left;
    white-space: nowrap;
  }

  .preview-table th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
  }
</style>
