<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    EmptyState,
    Select,
    Text,
    TextField,
  } from '../../../lib/craft'
  import { netOps, type CredentialScheme } from '../../../lib/net'
  import { runOp } from '../../../lib/pqHelpers'
  import type { PrivacySourceOut } from '../../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    onupdated,
  }: {
    open?: boolean
    docId: string
    onupdated?: () => void
  } = $props()

  let globalMode = $state('usePackage')
  let sources = $state<PrivacySourceOut[]>([])
  let loading = $state(false)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let credStatus = $state<string | null>(null)
  let credConnector = $state('sqlServer')
  let credSourceKey = $state('')
  let credScheme = $state<CredentialScheme>('database')
  let credUsername = $state('')
  let credSecret = $state('')

  const CONNECTOR_OPTIONS = [
    { value: 'sqlServer', label: 'SQL Server' },
    { value: 'postgreSql', label: 'PostgreSQL' },
    { value: 'mySql', label: 'MySQL' },
    { value: 'snowflake', label: 'Snowflake' },
    { value: 'databricks', label: 'Azure Databricks' },
    { value: 'bigQuery', label: 'Google BigQuery' },
    { value: 'googleSheets', label: 'Google Sheets' },
    { value: 'sharePoint', label: 'SharePoint Online' },
    { value: 'azureStorage', label: 'Azure Storage / ADLS' },
    { value: 'odata', label: 'OData feed' },
    { value: 'web', label: 'Web / REST' },
    { value: 'dataverse', label: 'Dataverse' },
    { value: 'analysisServices', label: 'Analysis Services' },
    { value: 'onelake', label: 'OneLake catalog' },
    { value: 'dataflows', label: 'Dataflows' },
  ]

  const SCHEME_OPTIONS = [
    { value: 'anonymous', label: 'Anonymous' },
    { value: 'database', label: 'Database (SQL username / password)' },
    { value: 'basic', label: 'Basic (username / password)' },
    { value: 'windows', label: 'Windows (Integrated Auth)' },
    { value: 'apiKey', label: 'API Key' },
    { value: 'oauth2', label: 'OAuth 2.0 Bearer Token' },
  ]

  const GLOBAL_OPTIONS = [
    { value: 'enabled', label: 'Always combine data according to your Privacy Level settings' },
    { value: 'usePackage', label: 'Combine data according to each file’s Privacy Level settings' },
    { value: 'disabled', label: 'Always ignore Privacy Level settings (Formula Firewall disabled)' },
  ]

  const LEVEL_OPTIONS = [
    { value: 'none', label: 'None' },
    { value: 'public', label: 'Public' },
    { value: 'organizational', label: 'Organizational' },
    { value: 'private', label: 'Private' },
  ]

  $effect(() => {
    if (open && docId) {
      void loadPrivacy()
    }
  })

  async function loadPrivacy() {
    loading = true
    error = null
    try {
      const res = await runOp('query.privacy.list', { docId })
      globalMode = res.globalMode
      sources = res.sources
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function updateGlobal(nextMode: string) {
    saving = true
    error = null
    try {
      const res = await runOp('query.privacy.set', {
        docId,
        globalMode: nextMode,
      })
      globalMode = res.globalMode
      sources = res.sources
      onupdated?.()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }

  async function updateSourceLevel(sourceKey: string, level: string) {
    saving = true
    error = null
    try {
      const res = await runOp('query.privacy.set', {
        docId,
        sourceKey,
        level,
      })
      globalMode = res.globalMode
      sources = res.sources
      onupdated?.()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }
  async function saveStructuredCred() {
    saving = true
    error = null
    credStatus = null
    try {
      await netOps.setStructuredCredential({
        connectorId: credConnector,
        sourceKey: credSourceKey.trim() || undefined,
        scheme: credScheme,
        username: credUsername.trim() || undefined,
        password: credScheme === 'database' || credScheme === 'basic' ? credSecret : undefined,
        apiKey: credScheme === 'apiKey' ? credSecret : undefined,
        accessToken: credScheme === 'oauth2' ? credSecret : undefined,
      })
      credSecret = ''
      credStatus = 'Credential stored securely in OS keychain.'
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }

  async function clearStructuredCred() {
    saving = true
    error = null
    credStatus = null
    try {
      await netOps.clearCredential(credConnector, credSourceKey.trim() || undefined)
      credStatus = `Cleared keychain credential for ${credConnector}.`
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }
</script>

{#if open}
<Dialog title="Data Source Settings & Privacy Levels" width={680} onclose={() => (open = false)}>
  <div class="priv-dlg">
    <label class="field-col">
      <Text role="body-strong">Formula Firewall mode</Text>
      <Select
        size="sm"
        ariaLabel="Formula Firewall mode"
        options={GLOBAL_OPTIONS}
        value={globalMode}
        disabled={loading || saving}
        onchange={(v) => void updateGlobal(v)}
      />
    </label>

    <div class="src-list">
      {#if loading}
        <div class="msg-pad"><Text role="body" shade="muted">Inspecting data sources…</Text></div>
      {:else if sources.length === 0}
        <EmptyState icon="data" title="No external data sources detected in this document." />
      {:else}
        {#each sources as src (src.sourceKey)}
          <div class="src-row">
            <div class="src-info">
              <Text role="body-strong">{src.displayName}</Text>
              <Text role="caption" shade="muted">{src.kind} · {src.sourceKey}</Text>
            </div>
            <div class="src-level">
              <Select
                size="sm"
                ariaLabel={`Privacy level for ${src.displayName}`}
                options={LEVEL_OPTIONS}
                value={src.level}
                disabled={saving}
                onchange={(v) => void updateSourceLevel(src.sourceKey, v)}
              />
            </div>
          </div>
        {/each}
      {/if}
    </div>

    <div class="cred-box">
      <Text role="body-strong">Connector Credentials (OS Keychain)</Text>
      <div class="cred-grid">
        <Select
          size="sm"
          ariaLabel="Connector"
          options={CONNECTOR_OPTIONS}
          value={credConnector}
          disabled={saving}
          onchange={(v) => { credConnector = v }}
        />
        <Select
          size="sm"
          ariaLabel="Credential scheme"
          options={SCHEME_OPTIONS}
          value={credScheme}
          disabled={saving}
          onchange={(v) => { credScheme = v as CredentialScheme }}
        />
        <TextField
          size="sm"
          bind:value={credSourceKey}
          ariaLabel="Source key or server"
          placeholder="Scope (e.g. server;db or https://api.example.com/)"
        />
        {#if credScheme === 'database' || credScheme === 'basic'}
          <TextField
            size="sm"
            bind:value={credUsername}
            ariaLabel="Username"
            placeholder="Username"
          />
        {/if}
        {#if credScheme !== 'anonymous' && credScheme !== 'windows'}
          <TextField
            size="sm"
            type="password"
            bind:value={credSecret}
            ariaLabel="Secret"
            placeholder="Password / API key / Token (never logged)"
          />
        {/if}
      </div>
      <div class="cred-actions">
        <Button size="sm" variant="secondary" disabled={saving} onclick={() => void saveStructuredCred()}>
          Save Credential
        </Button>
        <Button size="sm" variant="subtle" disabled={saving} onclick={() => void clearStructuredCred()}>
          Clear
        </Button>
        {#if credStatus}
          <Text role="caption" tone="good">{credStatus}</Text>
        {/if}
      </div>
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <DialogFooter>
      <Button variant="primary" onclick={() => (open = false)}>Close</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .priv-dlg {
    --dc-const-priv-w: 640px; /* const: largura do diálogo Data Source Settings */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-priv-w), 92vw);
  }

  .field-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .src-list {
    --dc-const-src-h: 280px; /* const: altura máxima da lista de fontes de dados */
    max-height: var(--dc-const-src-h);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }

  .msg-pad {
    padding: var(--dc-space-pad-regular);
  }

  .src-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
    border: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .src-info {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    flex: 1;
  }

  .src-level {
    --dc-const-lvl-w: 150px; /* const: largura do seletor de privacidade */
    width: var(--dc-const-lvl-w);
    flex: none;
  }

  .cred-box {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }

  .cred-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-tight);
  }

  .cred-actions {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
</style>
