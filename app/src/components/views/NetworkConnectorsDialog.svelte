<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    Disclosure,
    EmptyState,
    ListRow,
    Select,
    Text,
    TextField,
  } from '../../lib/craft'
  import {
    netOps,
    type CredentialScheme,
    type NavNodeDto,
    type NetConnectorKind,
    type NetConnectorPreviewOut,
    type NetCredentialStatusOut,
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

  interface ConnectorSpec {
    title: string
    width: number
    description: string
  }

  type AuthModeOption =
    | 'googleOAuth'
    | 'apiKey'
    | 'oauth2'
    | 'database'
    | 'basic'
    | 'sas'
    | 'anonymous'

  const CONNECTOR_SPECS: Record<NetConnectorKind, ConnectorSpec> = {
    sqlServer: {
      title: 'SQL Server database',
      width: 640,
      description: 'Connect to SQL Server or Azure SQL via native TDS with query folding and DirectQuery.',
    },
    postgreSql: {
      title: 'PostgreSQL database',
      width: 640,
      description: 'Connect to PostgreSQL via wire protocol with query folding and DirectQuery.',
    },
    mySql: {
      title: 'MySQL database',
      width: 640,
      description: 'Connect to MySQL or MariaDB via wire protocol with query folding and DirectQuery.',
    },
    snowflake: {
      title: 'Snowflake',
      width: 640,
      description: 'Connect to Snowflake Cloud Data Warehouse via SQL REST API v2 with query folding.',
    },
    databricks: {
      title: 'Azure Databricks',
      width: 640,
      description: 'Connect to Databricks SQL Warehouses via Statement Execution API with query folding.',
    },
    bigQuery: {
      title: 'Google BigQuery',
      width: 640,
      description: 'Connect to Google BigQuery via REST API v2 with Standard SQL query folding.',
    },
    googleSheets: {
      title: 'Google Sheets',
      width: 620,
      description: 'Connect to a Google Sheets spreadsheet (sheets and named ranges via API v4).',
    },
    sharePoint: {
      title: 'SharePoint Online',
      width: 620,
      description: 'Connect to SharePoint Online lists and document libraries via REST API.',
    },
    azureStorage: {
      title: 'Azure Storage / ADLS Gen2',
      width: 620,
      description: 'Connect to Azure Blob Storage, ADLS Gen2, or OneLake containers.',
    },
    onelake: {
      title: 'OneLake catalog',
      width: 680,
      description: 'Connect to Fabric Datasets, Datamarts, Lakehouses, Warehouses, KQL, and SQL DB items.',
    },
    dataverse: {
      title: 'Dataverse',
      width: 600,
      description: 'Connect to a Microsoft Dataverse environment.',
    },
    analysisServices: {
      title: 'SQL Server Analysis Services database',
      width: 600,
      description: 'Connect to an SSAS or Azure Analysis Services tabular or multidimensional model.',
    },
    odata: {
      title: 'OData feed',
      width: 600,
      description: 'Enter an OData v3/v4 REST feed URL.',
    },
    web: {
      title: 'From Web',
      width: 600,
      description: 'Enter a JSON or REST web API URL.',
    },
    dataflows: {
      title: 'Power BI dataflows',
      width: 600,
      description: 'Connect to a Power BI or Power Platform Dataflows workspace.',
    },
  }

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

  function authOptionsForKind(k: NetConnectorKind): { value: AuthModeOption; label: string }[] {
    switch (k) {
      case 'googleSheets':
        return [
          { value: 'googleOAuth', label: 'Google Account (OAuth 2.0)' },
          { value: 'apiKey', label: 'API Key (public / link-shared sheets)' },
          { value: 'oauth2', label: 'Access Token (manual)' },
        ]
      case 'sqlServer':
        return [
          { value: 'database', label: 'Database (Username / Password)' },
          { value: 'oauth2', label: 'OAuth / Entra Token' },
        ]
      case 'postgreSql':
      case 'mySql':
        return [
          { value: 'database', label: 'Database (Username / Password)' },
        ]
      case 'snowflake':
        return [
          { value: 'oauth2', label: 'OAuth / Bearer Token' },
          { value: 'apiKey', label: 'Key / PAT Token' },
          { value: 'basic', label: 'Basic (Username / Password)' },
        ]
      case 'databricks':
        return [
          { value: 'apiKey', label: 'Personal Access Token (PAT)' },
          { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
        ]
      case 'bigQuery':
      case 'dataverse':
      case 'sharePoint':
      case 'onelake':
      case 'dataflows':
        return [
          { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
          { value: 'anonymous', label: 'Anonymous' },
        ]
      case 'analysisServices':
        return [
          { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
          { value: 'basic', label: 'Basic (Username / Password)' },
        ]
      case 'azureStorage':
        return [
          { value: 'sas', label: 'SAS Token / Account Key' },
          { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
          { value: 'anonymous', label: 'Anonymous (public container)' },
        ]
      case 'odata':
      case 'web':
        return [
          { value: 'anonymous', label: 'Anonymous' },
          { value: 'basic', label: 'Basic (Username / Password)' },
          { value: 'apiKey', label: 'API Key' },
          { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
        ]
    }
  }

  function hasEngineDriver(k: NetConnectorKind): boolean {
    return k !== 'onelake' && k !== 'dataflows'
  }

  function supportsSqlQuery(k: NetConnectorKind): boolean {
    return (
      k === 'sqlServer' ||
      k === 'postgreSql' ||
      k === 'mySql' ||
      k === 'snowflake' ||
      k === 'databricks' ||
      k === 'bigQuery' ||
      k === 'analysisServices'
    )
  }

  let kind = $state<NetConnectorKind>('onelake')
  let endpoint = $state('')
  let database = $state('')
  let warehouse = $state('')
  let httpPath = $state('')
  let item = $state('')
  let query = $state('')
  let tableName = $state('')
  let fetchLive = $state(false)
  let storageMode = $state<'import' | 'directQuery'>('import')
  let navNodes = $state<NavNodeDto[]>([])
  let navPath = $state<string[]>([])
  let authMode = $state<AuthModeOption>('anonymous')
  let authUsername = $state('')
  let authSecret = $state('')
  let oauthClientId = $state('')
  let oauthClientSecret = $state('')
  let saveOAuthClient = $state(true)
  let showOAuthClientFields = $state(false)
  let authHighlight = $state(false)
  let credStatus = $state<NetCredentialStatusOut | null>(null)
  let oneLakeCategory = $state<OneLakeCategory>('all')
  let oneLakeItems = $state<OneLakeItem[]>([])
  let preview = $state<NetConnectorPreviewOut | null>(null)
  let advancedOpen = $state(false)
  let loading = $state(false)
  let oauthBusy = $state(false)
  let error = $state<string | null>(null)
  let statusMsg = $state<string | null>(null)
  let wasOpen = false

  const spec = $derived(CONNECTOR_SPECS[kind])
  const authOptions = $derived(authOptionsForKind(kind))

  $effect(() => {
    if (open && (!wasOpen || kind !== initialKind)) {
      kind = initialKind
      endpoint = ''
      tableName = defaultTableName(initialKind)
      database = ''
      warehouse = ''
      httpPath = ''
      item = ''
      query = ''
      fetchLive = false
      storageMode = 'import'
      navNodes = []
      navPath = []
      authMode = authOptionsForKind(initialKind)[0]?.value ?? 'anonymous'
      authUsername = ''
      authSecret = ''
      oauthClientId = ''
      oauthClientSecret = ''
      saveOAuthClient = true
      showOAuthClientFields = false
      authHighlight = false
      credStatus = null
      oneLakeCategory = 'all'
      oneLakeItems = []
      preview = null
      advancedOpen = false
      error = null
      statusMsg = null
      void refreshCredentialStatus(initialKind)
    }
    wasOpen = open
  })

  function buildTarget() {
    return {
      kind,
      endpoint: endpoint.trim(),
      database: database.trim() || undefined,
      warehouse: warehouse.trim() || undefined,
      httpPath: httpPath.trim() || undefined,
      item: item.trim() || undefined,
      query: query.trim() || undefined,
    }
  }

  function endpointPlaceholder(k: NetConnectorKind): string {
    switch (k) {
      case 'onelake':
        return 'https://api.fabric.microsoft.com/v1/workspaces'
      case 'web':
        return 'https://api.example.com/data.json'
      case 'odata':
        return 'https://services.odata.org/V4/Northwind/Northwind.svc'
      case 'sqlServer':
        return 'sql.example.com,1433'
      case 'postgreSql':
        return 'localhost:5432'
      case 'mySql':
        return 'localhost:3306'
      case 'snowflake':
        return 'xy12345.us-east-1.snowflakecomputing.com'
      case 'databricks':
        return 'adb-123456.7.azuredatabricks.net'
      case 'bigQuery':
        return 'my-gcp-project'
      case 'googleSheets':
        return 'https://docs.google.com/spreadsheets/d/SPREADSHEET_ID'
      case 'sharePoint':
        return 'https://contoso.sharepoint.com/sites/analytics'
      case 'azureStorage':
        return 'https://myaccount.blob.core.windows.net/mycontainer'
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
      case 'postgreSql':
        return 'PgTable'
      case 'mySql':
        return 'MySqlTable'
      case 'snowflake':
        return 'SnowflakeTable'
      case 'databricks':
        return 'DatabricksTable'
      case 'bigQuery':
        return 'BigQueryTable'
      case 'googleSheets':
        return 'Sheet1'
      case 'sharePoint':
        return 'SharePointList'
      case 'azureStorage':
        return 'AzureBlobs'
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

  function formatCredentialBadge(st: NetCredentialStatusOut | null): string {
    if (!st || !st.configured) return 'Not signed in'
    switch (st.scheme) {
      case 'oauth2':
        if (st.needsRefresh) return 'Signed in (OAuth 2.0 · token refresh needed)'
        return 'Signed in (OAuth 2.0)'
      case 'apiKey':
        return 'API key / token configured'
      case 'database':
        return 'Database credentials configured'
      case 'anonymous':
        return 'Anonymous access configured'
      case 'windows':
        return 'Windows auth configured'
      default:
        return 'Credential configured'
    }
  }

  function isCredentialError(msg: string): boolean {
    return /credential|sign in|oauth|401|403|unauthorized|forbidden|authentication/i.test(msg)
  }

  async function refreshCredentialStatus(k: NetConnectorKind = kind) {
    try {
      credStatus = await netOps.credentialStatus(k, endpoint.trim() || undefined)
    } catch {
      credStatus = null
    }
  }

  async function saveAuthCredential() {
    loading = true
    error = null
    statusMsg = null
    try {
      let scheme: CredentialScheme
      switch (authMode) {
        case 'apiKey':
          scheme = 'apiKey'
          break
        case 'sas':
          scheme = 'sas'
          break
        case 'oauth2':
        case 'googleOAuth':
          scheme = 'oauth2'
          break
        case 'database':
          scheme = 'database'
          break
        case 'basic':
          scheme = 'basic'
          break
        case 'anonymous':
          scheme = 'anonymous'
          break
      }
      await netOps.setStructuredCredential({
        connectorId: kind,
        sourceKey: endpoint.trim() || undefined,
        scheme,
        username: scheme === 'database' || scheme === 'basic' ? authUsername.trim() : undefined,
        password: scheme === 'database' || scheme === 'basic' ? authSecret : undefined,
        apiKey: scheme === 'apiKey' || scheme === 'sas' ? authSecret.trim() : undefined,
        accessToken: scheme === 'oauth2' ? authSecret.trim() : undefined,
      })
      authSecret = ''
      authHighlight = false
      statusMsg = 'Authentication saved in OS keychain.'
      await refreshCredentialStatus()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function signOutCredential() {
    loading = true
    error = null
    statusMsg = null
    try {
      await netOps.clearCredential(kind, endpoint.trim() || undefined)
      statusMsg = 'Credential removed from OS keychain.'
      await refreshCredentialStatus()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function signInWithGoogle() {
    oauthBusy = true
    loading = true
    error = null
    statusMsg = 'Waiting for Google sign-in in your browser…'
    try {
      const res = await netOps.googleOAuthLogin({
        clientId: oauthClientId.trim() || undefined,
        clientSecret: oauthClientSecret.trim() || undefined,
        saveClient: saveOAuthClient,
        timeoutSeconds: 180,
        targetUrl: endpoint.trim() || undefined,
      })
      if (res.signedIn) {
        authHighlight = false
        showOAuthClientFields = false
        oauthClientSecret = ''
        statusMsg = 'Signed in with Google. Tokens saved in OS keychain.'
        await refreshCredentialStatus()
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      statusMsg = null
      if (/client id|DASHCRAFT_GOOGLE_CLIENT_ID|OPENBI_GOOGLE_CLIENT_ID/i.test(msg)) {
        showOAuthClientFields = true
      }
    } finally {
      oauthBusy = false
      loading = false
    }
  }

  async function runPreview(live = false) {
    loading = true
    error = null
    statusMsg = null
    try {
      preview = await netOps.previewConnector(buildTarget(), live)
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      if (isCredentialError(msg)) authHighlight = true
    } finally {
      loading = false
    }
  }

  async function ensureHostConsent(): Promise<void> {
    const prev = await netOps.previewConnector(buildTarget(), false)
    if (prev.enabled && !prev.consented) {
      await netOps.grantConsent(prev.connector, prev.endpointHost)
    }
  }

  async function runTestConnection() {
    loading = true
    error = null
    statusMsg = null
    try {
      await ensureHostConsent()
      const res = await netOps.testConnector(buildTarget())
      if (res.ok) {
        authHighlight = false
        statusMsg = `Connection succeeded (${res.latencyMs} ms).`
      } else {
        const msg = res.error ?? 'Connection test failed.'
        error = msg
        if (isCredentialError(msg)) authHighlight = true
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      if (isCredentialError(msg)) authHighlight = true
    } finally {
      loading = false
    }
  }

  async function runNavigate(nextPath: string[] = []) {
    loading = true
    error = null
    statusMsg = null
    try {
      await ensureHostConsent()
      const res = await netOps.navigateConnector(buildTarget(), nextPath)
      navPath = nextPath
      navNodes = res.nodes
      authHighlight = false
      statusMsg = `Found ${res.nodes.length} item(s).`
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      if (isCredentialError(msg)) authHighlight = true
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
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      if (isCredentialError(msg)) authHighlight = true
    } finally {
      loading = false
    }
  }

  async function importTable() {
    if (!docId || !tableName.trim() || !endpoint.trim()) return
    loading = true
    error = null
    try {
      const out = await netOps.importConnector({
        docId,
        tableName: tableName.trim(),
        target: buildTarget(),
        fetchLive,
        storageMode: kind === 'sqlServer' ? storageMode : undefined,
      })
      onimported?.(out.tableName, out.rowsFetched)
      open = false
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e)
      error = msg
      if (isCredentialError(msg)) authHighlight = true
      if (/consent|opt-in|disabled|network/i.test(msg)) {
        advancedOpen = true
        if (!preview) {
          try {
            preview = await netOps.previewConnector(buildTarget())
          } catch {
            // keep original error message
          }
        }
      }
    } finally {
      loading = false
    }
  }
</script>

{#if open}
  <Dialog title={spec.title} width={spec.width} onclose={() => { open = false }}>
    <div class="nc-body">
      <Text role="caption" shade="muted">{spec.description}</Text>

      <div class="nc-essential">
        {#if kind === 'sqlServer'}
          <label class="nc-field">
            <Text role="label">Server</Text>
            <TextField bind:value={endpoint} ariaLabel="Server" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">Database (optional)</Text>
            <TextField bind:value={database} ariaLabel="Database (optional)" placeholder="Optional" />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant={storageMode === 'import' ? 'primary' : 'secondary'} onclick={() => { storageMode = 'import' }}>
              Import
            </Button>
            <Button size="sm" variant={storageMode === 'directQuery' ? 'primary' : 'secondary'} onclick={() => { storageMode = 'directQuery' }}>
              DirectQuery
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
        {:else if kind === 'postgreSql' || kind === 'mySql'}
          <label class="nc-field">
            <Text role="label">Server (host:port)</Text>
            <TextField bind:value={endpoint} ariaLabel="Server" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">Database</Text>
            <TextField bind:value={database} ariaLabel="Database" placeholder={kind === 'postgreSql' ? 'postgres' : 'mydb'} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'snowflake'}
          <label class="nc-field">
            <Text role="label">Server</Text>
            <TextField bind:value={endpoint} ariaLabel="Server" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">Warehouse</Text>
            <TextField bind:value={warehouse} ariaLabel="Warehouse" placeholder="COMPUTE_WH" />
          </label>
          <label class="nc-field">
            <Text role="label">Database (optional)</Text>
            <TextField bind:value={database} ariaLabel="Database (optional)" placeholder="Optional" />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'databricks'}
          <label class="nc-field">
            <Text role="label">Server Hostname</Text>
            <TextField bind:value={endpoint} ariaLabel="Server Hostname" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">HTTP Path</Text>
            <TextField bind:value={httpPath} ariaLabel="HTTP Path" placeholder="/sql/1.0/warehouses/..." />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'bigQuery'}
          <label class="nc-field">
            <Text role="label">Billing Project ID</Text>
            <TextField bind:value={endpoint} ariaLabel="Billing Project ID" placeholder={endpointPlaceholder(kind)} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'googleSheets'}
          <label class="nc-field">
            <Text role="label">Spreadsheet URL</Text>
            <TextField bind:value={endpoint} ariaLabel="Spreadsheet URL" placeholder={endpointPlaceholder(kind)} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Browse Sheets
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'sharePoint'}
          <label class="nc-field">
            <Text role="label">Site URL</Text>
            <TextField bind:value={endpoint} ariaLabel="Site URL" placeholder={endpointPlaceholder(kind)} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Browse Lists
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'azureStorage'}
          <label class="nc-field">
            <Text role="label">Account / Container / OneLake DFS URL</Text>
            <TextField bind:value={endpoint} ariaLabel="Storage URL" placeholder={endpointPlaceholder(kind)} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Browse Blobs
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'onelake'}
          <Text role="caption" shade="muted">
            Note: OneLake live connection testing and navigation do not have a full driver yet; catalog browsing uses the Fabric REST endpoint.
          </Text>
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
                  selected={endpoint === entry.endpoint}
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
          <label class="nc-field">
            <Text role="label">Endpoint URL</Text>
            <TextField bind:value={endpoint} ariaLabel="Endpoint URL" placeholder={endpointPlaceholder(kind)} />
          </label>
        {:else if kind === 'dataverse'}
          <label class="nc-field">
            <Text role="label">Environment domain</Text>
            <TextField bind:value={endpoint} ariaLabel="Environment domain" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">Table / Entity (optional)</Text>
            <TextField bind:value={item} ariaLabel="Table / Entity" placeholder="Optional" />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'analysisServices'}
          <label class="nc-field">
            <Text role="label">Server</Text>
            <TextField bind:value={endpoint} ariaLabel="Server" placeholder={endpointPlaceholder(kind)} />
          </label>
          <label class="nc-field">
            <Text role="label">Database (optional)</Text>
            <TextField bind:value={database} ariaLabel="Database (optional)" placeholder="Optional" />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
        {:else if kind === 'odata' || kind === 'web'}
          <label class="nc-field">
            <Text role="label">URL</Text>
            <TextField bind:value={endpoint} ariaLabel="URL" placeholder={endpointPlaceholder(kind)} />
          </label>
          <div class="nc-chips">
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={runTestConnection}>
              Test Connection
            </Button>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runNavigate([])}>
              Navigate
            </Button>
          </div>
          <Checkbox bind:checked={fetchLive} label="Fetch live rows on import" />
        {:else if kind === 'dataflows'}
          <Text role="caption" shade="muted">
            Note: Power BI Dataflows live connection testing and navigation do not have a full driver yet.
          </Text>
          <label class="nc-field">
            <Text role="label">Workspace</Text>
            <TextField bind:value={database} ariaLabel="Workspace" placeholder="Optional" />
          </label>
          <label class="nc-field">
            <Text role="label">Dataflow</Text>
            <TextField bind:value={item} ariaLabel="Dataflow" placeholder="Optional" />
          </label>
          <label class="nc-field">
            <Text role="label">Endpoint</Text>
            <TextField bind:value={endpoint} ariaLabel="Endpoint" placeholder={endpointPlaceholder(kind)} />
          </label>
        {/if}

        {#if navNodes.length > 0}
          <div class="nc-list">
            {#if navPath.length > 0}
              <ListRow onclick={() => void runNavigate(navPath.slice(0, -1))}>
                <Text role="caption" shade="muted">← Up ({navPath.join(' / ')})</Text>
              </ListRow>
            {/if}
            {#each navNodes as node (node.itemPath.join('/'))}
              <ListRow
                selected={
                  kind === 'googleSheets'
                    ? item === (node.itemPath[0] === 'DefinedName' ? node.itemPath.join(':') : node.name)
                    : item === node.itemPath.join('.')
                }
                onclick={() => {
                  if (node.isLeaf) {
                    if (kind === 'googleSheets') {
                      item = node.itemPath[0] === 'DefinedName' ? node.itemPath.join(':') : node.name
                    } else {
                      item = node.itemPath.join('.')
                    }
                    tableName = node.name
                  } else {
                    void runNavigate(node.itemPath)
                  }
                }}
              >
                <div class="nc-item">
                  <Text role="label">{node.name}</Text>
                  <Text role="caption" shade="muted">{node.kind}{node.isLeaf ? '' : ' ›'}</Text>
                </div>
              </ListRow>
            {/each}
          </div>
        {/if}
      </div>

      <section class="nc-auth" class:nc-auth-alert={authHighlight} aria-label="Authentication">
        <div class="nc-auth-head">
          <Text role="label">Authentication</Text>
          <div class="nc-auth-status">
            <Text role="caption" tone={credStatus?.configured ? 'good' : undefined} shade={credStatus?.configured ? undefined : 'muted'}>
              {formatCredentialBadge(credStatus)}
            </Text>
            {#if credStatus?.configured}
              <Button size="sm" variant="subtle" disabled={loading} onclick={signOutCredential}>
                Sign out / Clear
              </Button>
            {/if}
          </div>
        </div>

        <label class="nc-field">
          <Text role="caption" shade="muted">Method</Text>
          <Select
            size="sm"
            ariaLabel="Authentication method"
            options={authOptions}
            value={authMode}
            disabled={loading}
            onchange={(v) => { authMode = v as AuthModeOption }}
          />
        </label>

        {#if kind === 'googleSheets' && authMode === 'googleOAuth'}
          <div class="nc-chips">
            <Button size="sm" variant="primary" disabled={loading || oauthBusy} onclick={signInWithGoogle}>
              {oauthBusy ? 'Waiting for browser…' : 'Sign in with Google'}
            </Button>
            <Button size="sm" variant="subtle" disabled={loading} onclick={() => { showOAuthClientFields = !showOAuthClientFields }}>
              {showOAuthClientFields ? 'Hide OAuth Client ID' : 'Configure OAuth Client ID'}
            </Button>
          </div>
          {#if !credStatus?.googleOAuthClientConfigured || showOAuthClientFields}
            <div class="nc-auth-grid">
              <label class="nc-field">
                <Text role="caption" shade="muted">Google OAuth Client ID (Desktop app)</Text>
                <TextField
                  size="sm"
                  bind:value={oauthClientId}
                  ariaLabel="Google OAuth Client ID"
                  placeholder="123456-abc.apps.googleusercontent.com"
                />
              </label>
              <label class="nc-field">
                <Text role="caption" shade="muted">Client Secret (optional)</Text>
                <TextField
                  size="sm"
                  type="password"
                  bind:value={oauthClientSecret}
                  ariaLabel="Google OAuth Client Secret"
                  placeholder="Stored only in OS keychain"
                />
              </label>
            </div>
            <Checkbox bind:checked={saveOAuthClient} label="Save Client ID in OS keychain for automatic token refresh" />
          {/if}
          <Text role="caption" shade="muted">
            Uses PKCE with loopback redirect (127.0.0.1). For public/link-shared sheets, switch Method to API Key.
          </Text>
        {:else if authMode === 'database' || authMode === 'basic'}
          <div class="nc-auth-grid">
            <label class="nc-field">
              <Text role="caption" shade="muted">Username</Text>
              <TextField size="sm" bind:value={authUsername} ariaLabel="Username" placeholder="Username" />
            </label>
            <label class="nc-field">
              <Text role="caption" shade="muted">Password</Text>
              <TextField size="sm" type="password" bind:value={authSecret} ariaLabel="Password" placeholder="Stored only in OS keychain" />
            </label>
          </div>
          <div class="nc-chips">
            <Button
              size="sm"
              variant="secondary"
              disabled={loading || !authUsername.trim()}
              onclick={saveAuthCredential}
            >
              Save Credentials
            </Button>
          </div>
        {:else if authMode === 'apiKey' || authMode === 'sas' || authMode === 'oauth2'}
          <div class="nc-keychain">
            <label class="nc-field nc-grow">
              <Text role="caption" shade="muted">
                {authMode === 'apiKey'
                  ? 'API Key'
                  : authMode === 'sas'
                    ? 'SAS Token / Account Key'
                    : 'Bearer / Access Token'}
              </Text>
              <TextField
                size="sm"
                type="password"
                bind:value={authSecret}
                ariaLabel="Credential secret"
                placeholder="Stored only in OS keychain"
              />
            </label>
            <Button
              size="sm"
              variant="secondary"
              disabled={loading || !authSecret.trim()}
              onclick={saveAuthCredential}
            >
              {authMode === 'apiKey' ? 'Save Key' : authMode === 'sas' ? 'Save SAS' : 'Save Token'}
            </Button>
          </div>
        {:else if authMode === 'anonymous'}
          <div class="nc-chips">
            <Text role="caption" shade="muted">No credentials required for public endpoints.</Text>
            <Button size="sm" variant="subtle" disabled={loading} onclick={saveAuthCredential}>
              Save Anonymous
            </Button>
          </div>
        {/if}
      </section>

      <Disclosure bind:open={advancedOpen} label="Advanced options">
        <div class="nc-advanced">
          {#if supportsSqlQuery(kind)}
            <label class="nc-field">
              <Text role="label">{kind === 'analysisServices' ? 'MDX or DAX query (optional)' : 'SQL statement (optional)'}</Text>
              <TextField
                bind:value={query}
                ariaLabel="Native query"
                placeholder={kind === 'analysisServices' ? 'EVALUATE ...' : 'SELECT * FROM ...'}
              />
            </label>
            <label class="nc-field">
              <Text role="label">Table / View (optional)</Text>
              <TextField bind:value={item} ariaLabel="Table / View" placeholder="dbo.Sales" />
            </label>
          {/if}

          <label class="nc-field">
            <Text role="label">Target table name</Text>
            <TextField bind:value={tableName} ariaLabel="Target table name" placeholder="Table1" />
          </label>

          <div class="nc-preview-bar">
            <Text role="caption" shade="muted">
              Credentials stay in the OS keychain and are never written to project files.
            </Text>
            <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runPreview(false)}>
              Preview
            </Button>
            {#if hasEngineDriver(kind)}
              <Button size="sm" variant="secondary" disabled={loading || !endpoint.trim()} onclick={() => void runPreview(true)}>
                Live Preview
              </Button>
            {/if}
          </div>

          {#if preview}
            <div class="nc-preview">
              <div class="nc-preview-head">
                <Text role="label">{preview.label} · {preview.endpointHost}</Text>
                <Text role="caption" shade="muted">
                  {preview.enabled ? 'Enabled' : 'Disabled'} · {preview.consented ? 'Consented' : 'Consent required'} · {preview.hasCredential ? 'Keychain OK' : 'No credential'}{preview.foldable ? ' · Foldable' : ''}
                </Text>
              </div>
              <pre class="nc-code">{preview.mExpression}</pre>
              {#if preview.nativeSqlPreview}
                <Text role="caption" shade="muted">Native Query Preview:</Text>
                <pre class="nc-code">{preview.nativeSqlPreview}</pre>
              {/if}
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
        </div>
      </Disclosure>

      {#if statusMsg}
        <Text role="caption" tone="good">{statusMsg}</Text>
      {/if}
      {#if error}
        <Text role="label" tone="bad">{error}</Text>
      {/if}
    </div>

    {#snippet footer()}
      <DialogFooter>
        <Button
          variant="primary"
          disabled={loading || !docId || !tableName.trim() || !endpoint.trim()}
          onclick={importTable}
        >
          OK
        </Button>
        <Button variant="secondary" onclick={() => { open = false }}>Cancel</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

<style>
  .nc-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: 100%;
  }

  .nc-essential {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }

  .nc-auth {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .nc-auth-alert {
    border-color: var(--dc-status-bad-border);
  }

  .nc-auth-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    flex-wrap: wrap;
  }

  .nc-auth-status {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .nc-auth-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }

  .nc-advanced {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding-top: var(--dc-space-gap-tight);
  }

  .nc-field {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .nc-grow {
    flex: 1;
    min-width: 0;
  }

  .nc-chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
    align-items: center;
  }

  .nc-list {
    --dc-const-nc-list-h: 160px;
    max-height: var(--dc-const-nc-list-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .nc-item {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .nc-keychain {
    display: flex;
    align-items: flex-end;
    gap: var(--dc-space-gap-inline);
  }

  .nc-preview-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    flex-wrap: wrap;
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
    flex-wrap: wrap;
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
    overflow-y: auto;
  }

  .nc-blockers {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    align-items: flex-start;
  }
</style>
