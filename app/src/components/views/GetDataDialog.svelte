<script lang="ts">
  import { open as openFileDialog } from '@tauri-apps/plugin-dialog'
  import { Button, Dialog, EmptyState, ListRow, Text, TextField, type IconName } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'
  import type { NavigatorItemOut } from '../../lib/ops.gen'

  export type LocalConnectorKind = 'csv' | 'excel' | 'json' | 'xml' | 'parquet' | 'folder' | 'blank'

  let {
    open = $bindable(false),
    docId,
    initialKind = 'csv',
    initialPath = '',
    onimported,
    ontransform,
    onblankquery,
  }: {
    open?: boolean
    docId: string
    initialKind?: LocalConnectorKind
    initialPath?: string
    onimported?: (tableName: string, rows: number) => void
    ontransform?: (tableName: string) => void
    onblankquery?: () => void
  } = $props()

  let step = $state<'pick' | 'navigator'>('pick')
  let kind = $state<LocalConnectorKind>('csv')
  let path = $state('')
  let loading = $state(false)
  let error = $state<string | null>(null)
  let items = $state<NavigatorItemOut[]>([])
  let selectedIdx = $state(0)
  let tableName = $state('')

  const CONNECTORS: { kind: LocalConnectorKind; label: string; desc: string; icon: IconName; ext?: string[] }[] = [
    { kind: 'csv', label: 'Text/CSV', desc: 'Comma or delimited text file (.csv, .tsv, .txt)', icon: 'csv', ext: ['csv', 'tsv', 'txt'] },
    { kind: 'excel', label: 'Excel workbook', desc: 'Microsoft Excel workbook (.xlsx)', icon: 'excel', ext: ['xlsx'] },
    { kind: 'json', label: 'JSON', desc: 'Structured JSON document (.json)', icon: 'queries', ext: ['json'] },
    { kind: 'xml', label: 'XML', desc: 'XML tables and nested elements (.xml)', icon: 'queries', ext: ['xml'] },
    { kind: 'parquet', label: 'Parquet', desc: 'Apache Parquet columnar file (.parquet)', icon: 'table', ext: ['parquet'] },
    { kind: 'folder', label: 'Folder', desc: 'Combine or inspect all files in a local folder', icon: 'folder' },
    { kind: 'blank', label: 'Blank query', desc: 'Open Power Query Editor with a blank M script', icon: 'query' },
  ]

  $effect(() => {
    if (open) {
      kind = initialKind
      path = initialPath
      error = null
      items = []
      selectedIdx = 0
      step = initialPath ? 'pick' : 'pick'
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
        item: kind === 'excel' || kind === 'xml' ? item.name : undefined,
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
</script>

{#if open}
<Dialog title={step === 'pick' ? 'Get Data (Local Connectors)' : 'Navigator'} onclose={() => (open = false)}>
  {#if step === 'pick'}
    <div class="getdata-pick">
      <div class="conn-grid">
        {#each CONNECTORS as c (c.kind)}
          <button
            type="button"
            class="conn-card dc-focus-ring"
            class:selected={kind === c.kind}
            onclick={() => {
              kind = c.kind
              error = null
            }}
          >
            <Text role="body-strong">{c.label}</Text>
            <Text role="label" shade="muted">{c.desc}</Text>
          </button>
        {/each}
      </div>

      {#if kind !== 'blank'}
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

      <div class="actions">
        <Button variant="secondary" onclick={() => (open = false)} disabled={loading}>Cancel</Button>
        <Button variant="primary" onclick={() => void previewSource()} disabled={loading}>
          {kind === 'blank' ? 'Open Power Query Editor' : loading ? 'Inspecting…' : 'Connect'}
        </Button>
      </div>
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
                {item.name}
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

      <div class="actions">
        <Button variant="secondary" onclick={() => (step = 'pick')} disabled={loading}>Back</Button>
        <Button variant="secondary" onclick={() => (open = false)} disabled={loading}>Cancel</Button>
        <Button variant="secondary" onclick={() => void importSelected(true)} disabled={!activeItem || loading}>
          Transform Data
        </Button>
        <Button variant="primary" onclick={() => void importSelected(false)} disabled={!activeItem || loading}>
          {loading ? 'Loading…' : 'Load'}
        </Button>
      </div>
    </div>
  {/if}
</Dialog>
{/if}

<style>
  .getdata-pick {
    --dc-const-gd-w: 620px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-gd-w), 88vw);
  }

  .conn-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
    gap: var(--dc-space-gap-inline);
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
    border-color: var(--dc-accent-primary);
    background: var(--dc-surface-selected);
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
    --dc-const-nav-w: 780px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-nav-w), 92vw);
  }

  .nav-body {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    gap: var(--dc-space-gap-section);
    height: 360px;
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
    font-size: var(--dc-font-size-body);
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

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
  }
</style>
