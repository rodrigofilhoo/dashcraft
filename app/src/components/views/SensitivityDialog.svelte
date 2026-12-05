<script lang="ts">
  import { Button, Checkbox, Dialog, ListRow, Text, TextField } from '../../lib/craft'
  import { governanceOps } from '../../lib/net'

  let {
    open = $bindable(false),
    docId,
    onupdated,
  }: {
    open?: boolean
    docId: string
    onupdated?: () => void
  } = $props()

  const LABELS = [
    { id: '', name: 'None', desc: 'Remove sensitivity label from this model' },
    { id: 'public', name: 'Public', desc: 'Business data intended for public consumption' },
    { id: 'general', name: 'General', desc: 'General business data not intended for public' },
    { id: 'confidential', name: 'Confidential', desc: 'Sensitive business data that could cause damage if shared' },
    { id: 'highly-confidential', name: 'Highly Confidential', desc: 'Very sensitive business data; strictly restricted' },
  ]

  let selectedId = $state('')
  let selectedName = $state('')
  let cdEnabled = $state(false)
  let cdMeasure = $state('')
  let cdInterval = $state('60')
  let loading = $state(false)
  let error = $state<string | null>(null)

  $effect(() => {
    if (open && docId) {
      error = null
      void load()
    }
  })

  async function load() {
    loading = true
    try {
      const [sens, cd] = await Promise.all([
        governanceOps.getSensitivity(docId),
        governanceOps.getChangeDetection(docId),
      ])
      selectedId = sens.labelId ?? ''
      selectedName = sens.labelName ?? ''
      cdEnabled = cd.enabled
      cdMeasure = cd.measure ?? ''
      cdInterval = String(cd.refreshIntervalSeconds ?? 60)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function save() {
    loading = true
    error = null
    try {
      await governanceOps.setSensitivity({
        docId,
        labelId: selectedId || undefined,
        labelName: selectedName || undefined,
      })
      const parsedInterval = Number.parseInt(cdInterval, 10)
      await governanceOps.setChangeDetection({
        docId,
        enabled: cdEnabled,
        measure: cdMeasure.trim() || undefined,
        refreshIntervalSeconds: Number.isFinite(parsedInterval) && parsedInterval > 0 ? parsedInterval : undefined,
      })
      onupdated?.()
      open = false
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }
</script>

{#if open}
<Dialog title="Sensitivity & Change Detection" onclose={() => { open = false }}>
  <div class="sens-body">
    <Text role="label">Information Protection Sensitivity Label</Text>
    <div class="sens-list">
      {#each LABELS as lbl (lbl.id)}
        <ListRow
          selected={selectedId === lbl.id}
          onclick={() => {
            selectedId = lbl.id
            selectedName = lbl.id ? lbl.name : ''
          }}
        >
          <div class="sens-item">
            <Text role="label">{lbl.name}</Text>
            <Text role="caption" shade="muted">{lbl.desc}</Text>
          </div>
        </ListRow>
      {/each}
    </div>

    <div class="sens-cd">
      <Text role="label">Automatic Page Refresh · Change Detection</Text>
      <Checkbox bind:checked={cdEnabled} label="Enable change detection on compatible DirectQuery/composite models" />
      {#if cdEnabled}
        <div class="sens-cd-fields">
          <label class="sens-field">
            <Text role="label">Change detection measure</Text>
            <TextField bind:value={cdMeasure} ariaLabel="Change detection measure" placeholder="[MaxTimestamp]" />
          </label>
          <label class="sens-field">
            <Text role="label">Poll interval (seconds)</Text>
            <TextField bind:value={cdInterval} ariaLabel="Poll interval (seconds)" />
          </label>
        </div>
      {/if}
    </div>

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}

    <div class="sens-actions">
      <Button variant="secondary" onclick={() => { open = false }}>Cancel</Button>
      <Button variant="primary" disabled={loading || !docId} onclick={save}>Save</Button>
    </div>
  </div>
</Dialog>
{/if}

<style>
  .sens-body {
    --dc-const-sens-w: 520px;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: min(var(--dc-const-sens-w), 88vw);
  }
  .sens-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
  }
  .sens-item {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .sens-cd {
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    padding-top: var(--dc-space-pad-regular);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }
  .sens-cd-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-inline);
  }
  .sens-field {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .sens-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--dc-space-gap-inline);
  }
</style>
