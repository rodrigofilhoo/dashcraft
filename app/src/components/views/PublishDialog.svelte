<script lang="ts">
  import { Button, Dialog, Text, TextField } from '../../lib/craft'
  import { netOps, type NetPublishPreviewOut } from '../../lib/net'

  let {
    open = $bindable(false),
    docId,
  }: {
    open?: boolean
    docId: string
  } = $props()

  let workspaceName = $state('My Workspace')
  let endpoint = $state('https://api.powerbi.com/v1.0/myorg/imports')
  let preview = $state<NetPublishPreviewOut | null>(null)
  let loading = $state(false)
  let error = $state<string | null>(null)
  let resultMsg = $state<string | null>(null)

  $effect(() => {
    if (open && docId) {
      error = null
      resultMsg = null
      void refreshPreview()
    }
  })

  async function refreshPreview() {
    loading = true
    error = null
    try {
      preview = await netOps.previewPublish({
        docId,
        workspaceName: workspaceName.trim() || 'My Workspace',
        endpoint: endpoint.trim() || undefined,
      })
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function grantPublishConsent() {
    if (!preview) return
    loading = true
    error = null
    try {
      await netOps.setSettings({ enabled: true })
      await netOps.grantConsent('publish', preview.endpointHost)
      await refreshPreview()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function executePublish() {
    loading = true
    error = null
    resultMsg = null
    try {
      const out = await netOps.executePublish({
        docId,
        workspaceName: workspaceName.trim() || 'My Workspace',
        endpoint: endpoint.trim() || undefined,
      })
      resultMsg = `Published to ${out.workspaceName} (${out.endpointHost}) — HTTP ${out.status}`
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }
</script>

{#if open}
<Dialog title="Publish to Power BI / Fabric (Opt-in)" onclose={() => { open = false }}>
  <div class="pub-body">
    <Text role="caption" shade="muted">
      Review the package summary and grant explicit consent before any data leaves this machine.
    </Text>

    <div class="pub-fields">
      <label class="pub-field">
        <Text role="label">Destination workspace</Text>
        <TextField bind:value={workspaceName} ariaLabel="Destination workspace" />
      </label>
      <label class="pub-field">
        <Text role="label">Publish endpoint</Text>
        <TextField bind:value={endpoint} ariaLabel="Publish endpoint" />
      </label>
    </div>

    {#if preview}
      <div class="pub-card">
        <div class="pub-row"><span>Model</span><strong>{preview.modelName}</strong></div>
        <div class="pub-row"><span>Tables / Measures</span><strong>{preview.tableCount} / {preview.measureCount}</strong></div>
        <div class="pub-row"><span>Reports</span><strong>{preview.reportCount}</strong></div>
        <div class="pub-row"><span>Sensitivity label</span><strong>{preview.sensitivityLabel ?? 'None'}</strong></div>
        <div class="pub-row"><span>Payload size</span><strong>{preview.payloadBytes} bytes</strong></div>
        <div class="pub-row"><span>Status</span><strong>{preview.enabled && preview.consented ? 'Ready' : 'Consent required'}</strong></div>
      </div>

      {#if preview.blockers.length > 0}
        <div class="pub-blockers">
          {#each preview.blockers as b (b)}
            <Text role="caption" shade="muted">• {b}</Text>
          {/each}
          <Button size="sm" variant="secondary" disabled={loading} onclick={grantPublishConsent}>
            Enable & Grant Publish Consent
          </Button>
        </div>
      {/if}
    {/if}

    {#if resultMsg}
      <Text role="label" tone="good">{resultMsg}</Text>
    {/if}
    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <div class="pub-actions">
      <Button variant="secondary" onclick={() => { open = false }}>Close</Button>
      <Button variant="secondary" disabled={loading} onclick={refreshPreview}>Refresh Preview</Button>
      <Button
        variant="primary"
        disabled={loading || !preview?.enabled || !preview?.consented}
        onclick={executePublish}
      >
        Publish
      </Button>
    </div>
  </div>
</Dialog>
{/if}

<style>
  .pub-body {
    --dc-const-pub-w: 520px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-pub-w), 88vw);
  }
  .pub-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }
  .pub-field {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .pub-card {
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
    background: var(--dc-surface-panel);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    font-size: var(--dc-type-body-size);
  }
  .pub-row {
    display: flex;
    justify-content: space-between;
  }
  .pub-blockers {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    align-items: flex-start;
  }
  .pub-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
  }
</style>
