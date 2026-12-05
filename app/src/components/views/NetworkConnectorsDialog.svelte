<script lang="ts">
  import { Button, Checkbox, Dialog, EmptyState, ListRow, Text, TextField, type IconName } from '../../lib/craft'
  import {
    netOps,
    type NetConnectorKind,
    type NetConnectorPreviewOut,
    type OneLakeCategory,
    type OneLakeItem,
  } from '../../lib/net'

  let {
    open = $bindable(false),
    docId,
    initialKind = 'onelake',
    onimported,
  }: {
    open?: boolean
    docId: string
    initialKind?: NetConnectorKind
    onimported?: (tableName: string, rows: number) => void
  } = $props()

  const CONNECTORS: { kind: NetConnectorKind; label: string; desc: string; icon: IconName }[] = [
    { kind: 'onelake', label: 'OneLake catalog', desc: 'Datasets, Datamarts, Lakehouses, Warehouses, KQL, SQL DB, Snapshots', icon: 'onelake' },
    { kind: 'sqlServer', label: 'SQL Server', desc: 'Azure SQL / SQL Server database or custom SQL query', icon: 'sqlServer' },
    { kind: 'dataverse', label: 'Dataverse', desc: 'Microsoft Dataverse / Common Data Service environment', icon: 'dataverse' },
    { kind: 'analysisServices', label: 'Analysis Services', desc: 'SSAS / Azure Analysis Services tabular or multidimensional model', icon: 'model' },
    { kind: 'odata', label: 'OData feed', desc: 'OData v3/v4 REST feed endpoint (https://)', icon: 'getData' },
    { kind: 'web', label: 'Web', desc: 'JSON/REST web API endpoint (https://)', icon: 'getData' },
    { kind: 'dataflows', label: 'Dataflows', desc: 'Power BI / Power Platform Dataflows workspace', icon: 'queries' },
  ]

  const ONELAKE_CATEGORIES: { id: OneLakeCategory; label: string }[] = [
    { id: 'all', label: 'All' },
    { id: 'datasets', label: 'Datasets' },
    { id: 'datamarts', label: 'Datamarts' },
    { id: 'lakehouses', label: 'Lakehouses' },
    { id: 'warehouses', label: 'Warehouses' },
    { id: 'kql', label: 'KQL' },
    { id: 'sqlDb', label: 'SQL DB' },
    { id: 'warehouseSnapshots', label: 'Warehouse snapshots' },
  ]

  let kind = $state<NetConnectorKind>('onelake')
  let endpoint = $state('')
  let database = $state('')
  let item = $state('')
  let query = $state('')
  let tableName = $state('')
  let fetchLive = $state(false)
  let secretInput = $state('')
  let oneLakeCategory = $state<OneLakeCategory>('all')
  let oneLakeItems = $state<OneLakeItem[]>([])
  let preview = $state<NetConnectorPreviewOut | null>(null)
  let loading = $state(false)
  let error = $state<string | null>(null)
  let statusMsg = $state<string | null>(null)

  $effect(() => {
    if (open) {
      kind = initialKind
      error = null
      statusMsg = null
      preview = null
      oneLakeItems = []
      if (!endpoint) {
        endpoint = defaultEndpoint(initialKind)
      }
      if (!tableName) {
        tableName = defaultTableName(initialKind)
      }
    }
  })

  function defaultEndpoint(k: NetConnectorKind): string {
    switch (k) {
      case 'onelake':
        return 'https://api.fabric.microsoft.com/v1/workspaces'
      case 'web':
        return 'https://api.example.com/data.json'
      case 'odata':
        return 'https://services.odata.org/V4/Northwind/Northwind.svc'
      case 'sqlServer':
        return 'sql.example.com'
      case 'dataverse':
        return 'org.crm.dynamics.com'
      case 'analysisServices':
        return 'asazure://region.asazure.windows.net/server'
      case 'dataflows':
        return 'api.powerbi.com'
    }
  }

  function defaultTableName(k: NetConnectorKind): string {
    switch (k) {
      case 'onelake':
        return 'OneLakeTable'
      case 'sqlServer':
        return 'SqlSales'
      case 'dataverse':
        return 'Accounts'
      case 'analysisServices':
        return 'SemanticCube'
      case 'odata':
        return 'ODataFeed'
      case 'web':
        return 'WebData'
      case 'dataflows':
        return 'DataflowTable'
    }
  }

  function selectConnector(k: NetConnectorKind) {
    kind = k
    endpoint = defaultEndpoint(k)
    tableName = defaultTableName(k)
    preview = null
    oneLakeItems = []
    error = null
    statusMsg = null
  }

  async function runPreview() {
    loading = true
    error = null
    statusMsg = null
    try {
      preview = await netOps.previewConnector({
        kind,
        endpoint: endpoint.trim(),
        database: database.trim() || undefined,
        item: item.trim() || undefined,
        query: query.trim() || undefined,
      })
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function enableAndGrantConsent() {
    if (!preview) return
    loading = true
    error = null
    try {
      await netOps.setSettings({ enabled: true })
      await netOps.grantConsent(preview.connector, preview.endpointHost)
      statusMsg = `Enabled network access and granted consent for ${preview.endpointHost}.`
      await runPreview()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function saveKeychainSecret() {
    if (!secretInput.trim()) return
    loading = true
    error = null
    try {
      await netOps.setCredential(kind, secretInput.trim())
      secretInput = ''
      statusMsg = 'Credential saved in OS keychain.'
      await runPreview()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function browseOneLake() {
    loading = true
    error = null
    try {
      const res = await netOps.browseOneLake({
        endpoint: endpoint.trim() || undefined,
        category: oneLakeCategory,
      })
      oneLakeItems = res.items
      statusMsg = `Found ${res.items.length} OneLake item(s) on ${res.endpointHost}.`
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function importTable() {
    if (!docId || !tableName.trim()) return
    loading = true
    error = null
    try {
      const out = await netOps.importConnector({
        docId,
        tableName: tableName.trim(),
        target: {
          kind,
          endpoint: endpoint.trim(),
          database: database.trim() || undefined,
          item: item.trim() || undefined,
          query: query.trim() || undefined,
        },
        fetchLive,
      })
      onimported?.(out.tableName, out.rowsFetched)
      open = false
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }
</script>

{#if open}
<Dialog title="Cloud & Network Connectors (Opt-in)" onclose={() => { open = false }}>
  <div class="nc-shell">
    <div class="nc-sidebar">
      {#each CONNECTORS as c (c.kind)}
        <ListRow
          icon={c.icon}
          selected={kind === c.kind}
          onclick={() => selectConnector(c.kind)}
        >
          <div class="nc-item">
            <Text role="label">{c.label}</Text>
            <Text role="caption" shade="muted">{c.desc}</Text>
          </div>
        </ListRow>
      {/each}
    </div>

    <div class="nc-main">
      <Text role="caption" shade="muted">
        Opt-in only (off by default). Credentials are stored in the OS keychain and never written to project files.
      </Text>

      <div class="nc-fields">
        <label class="nc-field">
          <Text role="label">Endpoint / Server URL</Text>
          <TextField bind:value={endpoint} ariaLabel="Endpoint / Server URL" placeholder="https://..." />
        </label>
        <label class="nc-field">
          <Text role="label">Target table name</Text>
          <TextField bind:value={tableName} ariaLabel="Target table name" placeholder="Table1" />
        </label>
        {#if kind === 'sqlServer' || kind === 'analysisServices' || kind === 'dataflows'}
          <label class="nc-field">
            <Text role="label">Database / Workspace</Text>
            <TextField bind:value={database} ariaLabel="Database / Workspace" placeholder="Optional" />
          </label>
        {/if}
        {#if kind === 'sqlServer' || kind === 'dataverse' || kind === 'dataflows'}
          <label class="nc-field">
            <Text role="label">Table / Entity / Dataflow</Text>
            <TextField bind:value={item} ariaLabel="Table / Entity / Dataflow" placeholder="Optional" />
          </label>
        {/if}
        {#if kind === 'sqlServer' || kind === 'analysisServices'}
          <label class="nc-field">
            <Text role="label">Query (SQL / DAX)</Text>
            <TextField bind:value={query} ariaLabel="Query (SQL / DAX)" placeholder="Optional" />
          </label>
        {/if}
      </div>

      {#if kind === 'onelake'}
        <div class="nc-chips" role="tablist" aria-label="OneLake categories">
          {#each ONELAKE_CATEGORIES as cat (cat.id)}
            <Button
              size="sm"
              variant={oneLakeCategory === cat.id ? 'primary' : 'secondary'}
              onclick={() => { oneLakeCategory = cat.id }}
            >
              {cat.label}
            </Button>
          {/each}
          <Button size="sm" variant="secondary" disabled={loading} onclick={browseOneLake}>
            Browse catalog
          </Button>
        </div>
        {#if oneLakeItems.length > 0}
          <div class="nc-list">
            {#each oneLakeItems as entry (entry.id)}
              <ListRow
                onclick={() => {
                  endpoint = entry.endpoint
                  tableName = entry.name
                }}
              >
                <div class="nc-item">
                  <Text role="label">{entry.name}</Text>
                  <Text role="caption" shade="muted">{entry.workspace} · {entry.category}</Text>
                </div>
              </ListRow>
            {/each}
          </div>
        {/if}
      {/if}

      {#if kind === 'web' || kind === 'odata'}
        <Checkbox bind:checked={fetchLive} label="Fetch live JSON rows on import (requires opt-in + consent)" />
      {/if}

      <div class="nc-keychain">
        <label class="nc-field nc-grow">
          <Text role="label">Bearer token / Credential (OS Keychain)</Text>
          <TextField
            type="password"
            bind:value={secretInput}
            ariaLabel="Bearer token / Credential (OS Keychain)"
            placeholder="Stored only in OS keychain"
          />
        </label>
        <Button size="sm" variant="secondary" disabled={loading || !secretInput.trim()} onclick={saveKeychainSecret}>
          Save to Keychain
        </Button>
      </div>

      {#if preview}
        <div class="nc-preview">
          <div class="nc-preview-head">
            <Text role="label">{preview.label} · {preview.endpointHost}</Text>
            <Text role="caption" shade="muted">
              {preview.enabled ? 'Enabled' : 'Disabled'} · {preview.consented ? 'Consented' : 'Consent required'} · {preview.hasCredential ? 'Keychain OK' : 'No credential'}
            </Text>
          </div>
          <pre class="nc-code">{preview.mExpression}</pre>
          {#if preview.blockers.length > 0}
            <div class="nc-blockers">
              {#each preview.blockers as b (b)}
                <Text role="caption" shade="muted">• {b}</Text>
              {/each}
              <Button size="sm" variant="primary" disabled={loading} onclick={enableAndGrantConsent}>
                Enable & Grant Consent for {preview.endpointHost}
              </Button>
            </div>
          {/if}
        </div>
      {:else}
        <EmptyState
          icon="getData"
          title="Click Preview to inspect the generated M expression, host, and consent status."
        />
      {/if}

      {#if statusMsg}
        <Text role="caption" tone="good">{statusMsg}</Text>
      {/if}
      {#if error}
        <Text role="label" tone="bad">{error}</Text>
      {/if}

      <div class="nc-actions">
        <Button variant="secondary" onclick={() => { open = false }}>Cancel</Button>
        <Button variant="secondary" disabled={loading || !endpoint.trim()} onclick={runPreview}>Preview</Button>
        <Button
          variant="primary"
          disabled={loading || !docId || !tableName.trim() || !endpoint.trim()}
          onclick={importTable}
        >
          Import Table
        </Button>
      </div>
    </div>
  </div>
</Dialog>
{/if}

<style>
  .nc-shell {
    --dc-const-nc-w: 780px;
    --dc-const-nc-side: 230px;
    --dc-const-nc-h: 360px;
    display: grid;
    grid-template-columns: var(--dc-const-nc-side) 1fr;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-nc-w), 92vw);
    min-height: var(--dc-const-nc-h);
  }
  .nc-sidebar {
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    padding-right: var(--dc-space-pad-regular);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .nc-item {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .nc-main {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }
  .nc-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }
  .nc-field {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .nc-grow {
    flex: 1;
  }
  .nc-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
    align-items: center;
  }
  .nc-list {
    --dc-const-nc-list-h: 140px;
    max-height: var(--dc-const-nc-list-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }
  .nc-keychain {
    display: flex;
    align-items: flex-end;
    gap: var(--dc-space-gap-inline);
  }
  .nc-preview {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
    background: var(--dc-surface-panel);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }
  .nc-preview-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
  .nc-code {
    --dc-const-nc-code-h: 110px;
    margin: 0;
    padding: var(--dc-space-pad-regular);
    background: var(--dc-surface-canvas);
    border-radius: var(--dc-radius-control);
    font-family: var(--dc-font-mono);
    font-size: var(--dc-type-caption-size);
    overflow-x: auto;
    max-height: var(--dc-const-nc-code-h);
  }
  .nc-blockers {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    align-items: flex-start;
  }
  .nc-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
    margin-top: auto;
  }
</style>
